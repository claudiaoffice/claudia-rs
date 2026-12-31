//! Every `OpenDocument` file of the repository: nothing of any part is lost, and each text is read to its end.
//!
//! With `CLAUDIA_ODF_CORPUS=<folder>` the same is done with the files of that folder, and what is unread most often is
//! shown: `cargo test -p claudia-odf --test odf_files corpus -- --nocapture`.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

mod folders;
mod reading;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

use claudia_odf::{DocumentContent, DocumentStyles, Manifest, NAMESPACES, OpenError, TextFile};
use claudia_office_package::conservation::{self, Finding};
use claudia_office_package::{Error, Namespace, Package, ReadLimits, UnreadKind};
use folders::folder;

const OFFICE: Namespace = Namespace::new("office", "urn:oasis:names:tc:opendocument:xmlns:office:1.0");
const MANIFEST: Namespace = Namespace::new("manifest", "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0");

/// All texts and templates under `folder`, by their endings.
fn texts(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        let entries = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
        for entry in entries {
            let path = entry.expect("an entry of a folder").path();
            if path.is_dir() {
                folders.push(path);
            } else if path
                .extension()
                .is_some_and(|ending| ending == "odt" || ending == "ott")
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The findings that are right, each with its reason.
fn is_accepted(finding: &Finding) -> bool {
    match finding {
        // Between elements, white space lays out the file (D3246).
        Finding::BlankDropped { .. } => true,
        Finding::Reordered { parent, .. } => has_no_order(&parent.local),
        Finding::Respelled { .. } | Finding::Missing { .. } | Finding::Invented { .. } => false,
    }
}

/// Elements the order of whose children says nothing.
fn has_no_order(parent: &str) -> bool {
    // Styles are found by their names, and what one says of words, paragraphs and sections is a set.
    let is_of_styles = matches!(parent, "styles" | "automatic-styles" | "style" | "default-style");
    // The title and the description of a drawing: programs write them before or after what it shows.
    let has_a_title = matches!(
        parent,
        "frame" | "custom-shape" | "rect" | "ellipse" | "circle" | "g" | "control"
    );
    // What runs a macro, and the words to click on; words that somebody put in and somebody else took out again.
    is_of_styles || has_a_title || matches!(parent, "execute-macro" | "changed-region")
}

/// What is lost of the parts that this library has types for, by the part.
fn lost(bytes: &[u8]) -> Result<Vec<String>, Error> {
    let package = Package::open(bytes, ReadLimits::default())?;
    let names: BTreeSet<_> = package.part_names().map(str::to_owned).collect();
    let mut lost = Vec::new();
    let mut note = |part: &str, findings: BTreeSet<Finding>| {
        let wrong = findings.iter().filter(|finding| !is_accepted(finding));
        lost.extend(wrong.map(|finding| format!("{part}: {finding}")));
    };
    let content = package.read_part("content.xml")?;
    let root = (&OFFICE, "document-content");
    note(
        "content.xml",
        conservation::check_streamed::<DocumentContent>(&content, root, NAMESPACES)?,
    );
    if names.contains("styles.xml") {
        let styles = package.read_part("styles.xml")?;
        let root = (&OFFICE, "document-styles");
        note(
            "styles.xml",
            conservation::check::<DocumentStyles>(&styles, root, NAMESPACES)?,
        );
    }
    if names.contains(Manifest::PART) {
        let manifest = package.read_part(Manifest::PART)?;
        let root = (&MANIFEST, "manifest");
        note(
            Manifest::PART,
            conservation::check::<Manifest>(&manifest, root, NAMESPACES)?,
        );
    }
    Ok(lost)
}

/// The golden texts, and the made ones that can be read.
fn of_the_repository() -> Vec<PathBuf> {
    let mut files = texts(&folder("tests/golden/odt"));
    assert_eq!(files.len(), 22);
    let cannot_be_read = [
        "Holiday",
        "damaged",
        "password",
        "password-of-each-part",
        "unpacks-to-very-much",
    ];
    // It has 150,000 lines like the first. `scenarios.rs` reads it to its end.
    let is_long = "too-much-text";
    let made = texts(&folder("tests/office/odt"));
    let made: Vec<_> = made
        .into_iter()
        .filter(|path| {
            let name = path.file_stem().unwrap().to_str().unwrap();
            !cannot_be_read.contains(&name) && name != is_long
        })
        .collect();
    assert_eq!(made.len(), 40);
    files.extend(made);
    files
}

/// Must not break: E18.10. The key risk of reading `OpenDocument` texts: something in one is neither read nor unread, so that
/// nobody learns of it.
#[test]
fn must_not_break_nothing_is_lost_of_any_part_of_an_opendocument_text() {
    for path in of_the_repository() {
        let lost = lost(&std::fs::read(&path).unwrap()).unwrap();
        assert!(lost.is_empty(), "{}: {lost:#?}", path.display());
    }
}

/// Must not break: E18.10. The key risk of reading `OpenDocument` texts: a whole part that nobody read is not named.
#[test]
fn must_not_break_every_part_is_read_known_or_unread() {
    for path in of_the_repository() {
        let bytes = std::fs::read(&path).unwrap();
        let read = reading::read(&bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert!(!read.lines.is_empty(), "{}", path.display());
        let package = Package::open(&bytes, ReadLimits::default()).unwrap();
        let is_unread = |name: &str| {
            let mut parts = read.unread.iter().filter(|unread| unread.kind == UnreadKind::Part);
            parts.any(|unread| unread.name.local == name)
        };
        for part in package.part_names() {
            let is_read = matches!(part, "content.xml" | "styles.xml" | "mimetype" | Manifest::PART);
            assert!(!(is_read && is_unread(part)), "{}: {part}", path.display());
            let known_by = [
                (read.beside.macros, "Basic/"),
                (read.beside.signatures, "META-INF/"),
                (read.beside.earlier_versions, "Version"),
                (read.pictures, "Pictures/"),
                (read.objects.len(), "Object"),
            ];
            let is_known = known_by
                .iter()
                .any(|(count, start)| *count > 0 && part.starts_with(start));
            assert!(is_read || is_known || is_unread(part), "{}: {part}", path.display());
        }
    }
}

#[test]
fn the_golden_files_show_what_is_in_them() {
    let read = |name: &str| {
        let path = folder("tests/golden/odt").join(name).join("source.odt");
        reading::read(&std::fs::read(path).unwrap()).unwrap()
    };
    let table = read("beyond-claudia/table");
    assert_eq!(table.tables, 1);
    let image = read("beyond-claudia/image");
    assert_eq!(image.pictures, 1);
    assert_ne!(read("boxes").boxes, [] as [std::vec::Vec<std::string::String>; 0]);
}

#[test]
fn corpus() {
    let Some(corpus) = std::env::var_os("CLAUDIA_ODF_CORPUS") else {
        return;
    };
    let mut counted = Counted::new();
    let mut all_lost = Vec::new();
    for path in texts(Path::new(&corpus)) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(&path).unwrap();
        // As much of a stack as a thread has when nobody says more.
        let read = std::thread::scope(|scope| {
            let reader = std::thread::Builder::new().stack_size(2 << 20);
            reader.spawn_scoped(scope, || reading::read(&bytes)).unwrap().join()
        });
        match read.unwrap_or_else(|_| panic!("{name}: a crash")) {
            Ok(read) => {
                println!(
                    "{name}: {} lines, {} looks, {:?}",
                    read.lines.len(),
                    read.looks,
                    read.beside
                );
                let parts = read.unread.iter().filter(|unread| unread.kind == UnreadKind::Part);
                count(parts.map(|part| format!("Part {}", part.name.local)), &mut counted);
                count(unread_in_values(&bytes).unwrap().into_iter(), &mut counted);
                all_lost.extend(lost(&bytes).unwrap().iter().map(|lost| format!("{name}: {lost}")));
            }
            Err(error) => println!("{name}: refused, {error}"),
        }
    }
    let mut most: Vec<_> = counted.iter().collect();
    most.sort_by_key(|(_, (files, times))| std::cmp::Reverse((*files, *times)));
    println!("\nunread: files, times");
    for (name, (files, times)) in &most {
        println!("{files:4} {times:6} {name}");
    }
    assert!(all_lost.is_empty(), "{all_lost:#?}");
}

/// By what is unread, in how many files, and how often.
type Counted = BTreeMap<String, (usize, usize)>;

/// Everything unread in the values of the text and of the styles, wherever it is, by its kind and name. It is found in how
/// the values show themselves, so that none is forgotten.
fn unread_in_values(bytes: &[u8]) -> Result<Vec<String>, OpenError> {
    let file = TextFile::open(bytes, ReadLimits::default())?;
    let mut shown = String::new();
    let mut body = file.read_body()?;
    while let Some(block) = body.next_block()? {
        write!(shown, "{block:?}").unwrap();
    }
    let end = body.finish()?;
    write!(shown, "{:?}{:?}", end.scripts, end.unread).unwrap();
    let styles = file.styles()?.styles;
    let mut found = names_of_unread("text", &shown);
    let of_styles = format!("{:?}{:?}{:?}", end.automatic_styles, styles.named, styles.automatic);
    found.extend(names_of_unread("styles", &of_styles));
    found.extend(names_of_unread("pages", &format!("{:?}", styles.master)));
    Ok(found)
}

fn names_of_unread(place: &str, shown: &str) -> Vec<String> {
    let after = shown.split("Unread { kind: ").skip(1);
    let names = after.filter_map(|unread| {
        let (kind, rest) = unread.split_once(',')?;
        let name = rest.split_once("local: \"")?.1.split_once('"')?.0;
        Some(format!("{place}: {kind} {name}"))
    });
    names.collect()
}

fn count(names: impl Iterator<Item = String>, counted: &mut Counted) {
    let mut in_file: BTreeMap<String, usize> = BTreeMap::new();
    for name in names {
        *in_file.entry(name).or_default() += 1;
    }
    for (name, times) in in_file {
        let (files, all) = counted.entry(name).or_default();
        *files += 1;
        *all += times;
    }
}
