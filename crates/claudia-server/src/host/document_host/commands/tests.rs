//! The way of commands with made-up ones, in a made-up document of sheets, which has no text.

use claudia_core::replication::{AuthorId, Dot, DotRange, Key, OpeningId, Replica, Sequence, VersionVector};
use claudia_core::storage::{MemoryStore, SealedStep};
use claudia_exchange::{PageMargins, PageOrientation};

use super::*;
use crate::host::{HistoryLine, LineDescription, TextEdit, WindowCharId};
use crate::program::{DocumentFolder, Settings};

const NOW: HostNow = HostNow { wall_seconds: 100 };

/// What the creating step made first.
const FIRST: Dot = Dot {
    opening: OpeningId::from_random(9),
    counter: 1,
};

/// Ana's document host of a document that begins with `start`, and a window on it.
fn host(test: &str, start: Primitive) -> (DocumentHost<MemoryStore>, WindowId) {
    let folder = std::env::temp_dir()
        .join("claudia-server-tests")
        .join(format!("{}-commands-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let opened = DocumentFolder::open(&folder, folder.join("Costs.claudia")).unwrap();
    let made = crate::signed_in::open_host("Ana", opened, &Settings::default(), NOW, |_| Ok(MemoryStore::default()));
    let _ = std::fs::remove_dir_all(&folder);
    let (mut host, _) = made.unwrap();
    let mut maker = Replica::new(FIRST.opening);
    let step = maker
        .create(AuthorId(2), 0, Primitives(vec![start]), &AllowAll)
        .unwrap();
    let sealed = SealedStep::seal(step);
    let _ = host.receive(None, &sealed, NOW);
    let window = host.attach(NOW).unwrap().0.window;
    (host, window)
}

fn sheets() -> Primitive {
    Primitive::InsertIds {
        sequence: Key::of_document("sheets"),
        after: None,
        count: 2,
    }
}

fn text() -> Primitive {
    Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: format!("{}Dear", claudia_core::replication::PARAGRAPH_BREAK),
    }
}

fn token() -> RequestToken {
    RequestToken("1".to_owned())
}

#[test]
fn a_document_of_another_app_has_a_page_and_its_history_a_line_of_it() {
    let (mut host, window) = host("sheets", sheets());
    let page = PageSetup::new(
        612_000,
        792_000,
        PageOrientation::Landscape,
        PageMargins::default(),
        true,
    )
    .unwrap();
    let (done, output) = host.set_page(window, token(), &page, NOW);
    assert_eq!(done, Ok(()));
    assert!(output.windows.contains(&(window, WindowEvent::Page(page))));
    assert_eq!(host.page(), page);
    let last = host.history_lines(1).pop();
    assert!(matches!(
        last,
        Some(HistoryLine {
            description: LineDescription::ChangedPage,
            ..
        })
    ));
}

#[test]
fn a_command_sees_the_words_its_window_typed_just_before() {
    let (mut host, window) = host("words", text());
    let edit = TextEdit {
        after: Some(WindowCharId::Real(Dot { counter: 5, ..FIRST })),
        remove: None,
        text: " Ben".to_owned(),
    };
    assert!(host.replace_text(window, token(), edit, NOW).0.is_ok());
    let mut seen = String::new();
    let (done, _) = host.command(window, token(), NOW, |content| {
        seen = content
            .text(&Key::of_document("body"))
            .map_or_else(String::new, Sequence::text);
        Primitives::default()
    });
    assert_eq!(done, Ok(()));
    assert!(seen.ends_with("Dear Ben"), "{seen:?}");
}

/// Its locks and the branch it belongs on are not thought of here yet, so that such a command would do harm in silence.
#[test]
fn a_command_that_changes_more_than_a_value_of_the_document_is_not_built() {
    let (mut host, window) = host("more", text());
    let list = Key::of_document("list");
    let set = |register, value| Primitive::Set {
        register,
        value,
        replaces: Vec::new(),
    };
    let one = || vec![DotRange::of(FIRST)];
    let before: VersionVector = host.version_vector().clone();
    for more in [
        text(),
        sheets(),
        set(Key::of(FIRST, "style"), None),
        set(Key::of_document("layout"), Some(Value::Id(FIRST))),
        Primitive::Delete {
            sequence: Key::of_document("body"),
            ranges: one(),
        },
        Primitive::DeleteIds {
            sequence: list.clone(),
            ranges: one(),
        },
        Primitive::Revive {
            sequence: Key::of_document("body"),
            ranges: one(),
            of: FIRST,
        },
        Primitive::ReviveIds {
            sequence: list,
            ranges: one(),
            of: FIRST,
        },
    ] {
        let sound = set(Key::of_document("language"), Some(Value::Text("de".to_owned())));
        let primitives = Primitives(vec![sound, more]);
        let (done, _) = host.command(window, token(), NOW, |_| primitives.clone());
        assert_eq!(done, Err(EditRefusal::NotBuilt), "{primitives:?}");
    }
    assert_eq!(*host.version_vector(), before, "nothing was made");
    assert!(!host.store_failed());
}
