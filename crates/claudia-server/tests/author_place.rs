//! Where this device's author works in a document (the design skeleton's Q5, agreed by the owner on 2026-12-18, Taiga
//! #1063): `place.toml` in the document's folder, beside the store and never in it, written atomically.

mod common;

use std::collections::BTreeSet;

use claudia_core::replication::{AuthorId, Dot, OpeningId};
use claudia_server::Error;
use claudia_server::program::{ApartBranch, AuthorPlace, DocumentFolder, OtherBranch, PlaceBranch};
use common::Scratch;

fn dot(opening: u64, counter: u64) -> Dot {
    Dot {
        opening: OpeningId::from_random(opening),
        counter,
    }
}

/// A folder without a place file has never met another device: its author is on main, not apart.
#[test]
fn a_new_folder_is_on_main_not_apart_and_has_met_no_one() {
    let scratch = Scratch::new("place-new");
    let folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(folder.place().unwrap(), AuthorPlace::default());
    assert_eq!(
        AuthorPlace::default(),
        AuthorPlace {
            branch: PlaceBranch::Main,
            apart: None,
            has_met: false,
            came_as_a_file: false,
            others: Vec::new(),
        }
    );
}

/// Must not break: E18.9. The key risk of the author's place: a device killed after its live session moved onto the
/// offline branch, that forgot it was apart, would type on main what the other device never saw (D3120, step 1).
#[test]
fn must_not_break_a_place_kept_is_read_again_after_a_restart() {
    let scratch = Scratch::new("place-kept");
    let mut folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    let apart = AuthorPlace {
        branch: PlaceBranch::Main,
        apart: Some(ApartBranch::FromMain {
            from: BTreeSet::from([dot(7, 3), dot(9, 12)]),
            started: Some(dot(5, 1)),
        }),
        has_met: true,
        came_as_a_file: false,
        others: Vec::new(),
    };
    folder.keep_place(&apart).unwrap();
    drop(folder);
    let again = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    assert_eq!(again.place().unwrap(), apart);
}

#[test]
fn every_place_reads_back_as_it_was_kept() {
    let scratch = Scratch::new("place-every");
    let mut folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    let places = [
        AuthorPlace {
            branch: PlaceBranch::Kept { branch: dot(5, 1) },
            apart: Some(ApartBranch::OnKept),
            has_met: true,
            came_as_a_file: true,
            others: vec![
                OtherBranch {
                    branch: dot(6, 2),
                    author: Some(AuthorId(0xab)),
                    author_name: Some("Ben".to_owned()),
                },
                OtherBranch {
                    branch: dot(7, 1),
                    author: None,
                    author_name: None,
                },
            ],
        },
        AuthorPlace {
            branch: PlaceBranch::Merging { offline: dot(5, 1) },
            apart: None,
            has_met: true,
            ..AuthorPlace::default()
        },
        AuthorPlace {
            branch: PlaceBranch::Main,
            apart: Some(ApartBranch::FromMain {
                from: BTreeSet::from([dot(7, 3)]),
                started: None,
            }),
            has_met: true,
            ..AuthorPlace::default()
        },
        AuthorPlace {
            branch: PlaceBranch::Main,
            apart: None,
            has_met: true,
            ..AuthorPlace::default()
        },
    ];
    for place in places {
        folder.keep_place(&place).unwrap();
        assert_eq!(folder.place().unwrap(), place);
    }
}

/// The file is the program's own TOML, its format first, each dot written as D3110 writes one.
#[test]
fn the_place_file_names_its_format_and_writes_dots_as_ids_do() {
    let scratch = Scratch::new("place-file");
    let mut folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    folder
        .keep_place(&AuthorPlace {
            branch: PlaceBranch::Kept {
                branch: dot(0xab, 0x1f),
            },
            apart: None,
            has_met: true,
            ..AuthorPlace::default()
        })
        .unwrap();
    let text = std::fs::read_to_string(scratch.path().join("place.toml")).unwrap();
    assert!(text.starts_with("format = 1\n"), "{text}");
    assert!(text.contains("00000000000000ab-1f"), "{text}");
    assert!(
        !scratch.path().join("Letter.claudia").exists(),
        "never in the document's file"
    );
}

#[test]
fn a_place_file_the_program_did_not_write_is_refused() {
    let scratch = Scratch::new("place-corrupt");
    let folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    for body in [
        "format = 1\nbranch = \"main\"\nhas_met = true\nextra = 1\n",
        "format = 1\nbranch = \"MAIN\"\nhas_met = true\n",
        "format = 1\nbranch = \"main\"\nhas_met = true\n[apart]\non = \"main\"\nfrom = [\"x\"]\n",
        "format = 1\nbranch = \"00000000000000ab-1f\"\nmerging = \"00000000000000ab-1f\"\nhas_met = true\n",
        "format = 1\nbranch = \"main\"\nhas_met = true\n[[others]]\nbranch = \"x\"\n",
        "format = 1\nbranch = \"main\"\nhas_met = true\n[[others]]\nbranch = \"00000000000000ab-1f\"\nauthor = \"ab\"\n",
    ] {
        std::fs::write(scratch.path().join("place.toml"), body).unwrap();
        assert!(
            matches!(folder.place(), Err(Error::Corrupt { .. })),
            "{body}: {:?}",
            folder.place()
        );
    }
}

#[test]
fn a_place_file_of_a_newer_format_is_refused() {
    let scratch = Scratch::new("place-newer");
    let folder = DocumentFolder::open(scratch.path(), scratch.path().join("Letter.claudia")).unwrap();
    std::fs::write(scratch.path().join("place.toml"), "format = 2\n").unwrap();
    assert!(matches!(folder.place(), Err(Error::NewerFormat { found: 2, .. })));
}
