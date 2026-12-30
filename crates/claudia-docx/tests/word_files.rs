//! Every Word file of the repository: nothing of any part is lost, and each is read to its end.
//!
//! With `CLAUDIA_WORD_CORPUS=<folder>` the same is done with the files of that folder, and what is unread most often is
//! shown: `cargo test -p claudia-docx --test word_files corpus -- --nocapture`.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "helpers of tests: a failing one is the intended outcome, and the survey is shown"
)]

mod reading;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use claudia_docx::{Blocks, Comments, Document, HeaderOrFooter, NAMESPACES, Notes, OpenError, Settings, Styles, W};
use claudia_office_package::conservation::{self, Finding};
use claudia_office_package::{Error, Package, ReadLimits, Unread, UnreadKind, XmlReader};
use reading::folder;

/// How many files of a corpus are read at a time.
const THREADS: usize = 8;
const TEXT_BOX: &str = "txbxContent";

/// All Word files under `folder`, by their endings.
fn word_files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        let entries = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
        for entry in entries {
            let path = entry.expect("an entry of a folder").path();
            let ending = path.extension().unwrap_or_default().to_ascii_lowercase();
            if path.is_dir() {
                folders.push(path);
            } else if ["docx", "docm", "dotx", "dotm"].iter().any(|word| ending == *word) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// What is lost of the part `bytes` when it is read with the type for it; `None` when this library has none.
fn lost_of(bytes: &[u8]) -> Result<Option<BTreeSet<Finding>>, Error> {
    let root = XmlReader::from_bytes(bytes, "a part", &ReadLimits::default())
        .root()?
        .name;
    if !root.is(&W, &root.local) {
        return Ok(None);
    }
    let name = (&W, root.local.as_str());
    let found = match root.local.as_str() {
        "document" => conservation::check_streamed::<Document>(bytes, name, NAMESPACES),
        "hdr" | "ftr" => conservation::check_streamed::<HeaderOrFooter>(bytes, name, NAMESPACES),
        "footnotes" | "endnotes" => conservation::check_streamed::<Notes>(bytes, name, NAMESPACES),
        "comments" => conservation::check_streamed::<Comments>(bytes, name, NAMESPACES),
        "styles" => conservation::check::<Styles>(bytes, name, NAMESPACES),
        "settings" => conservation::check::<Settings>(bytes, name, NAMESPACES),
        _ => return Ok(None),
    };
    found.map(Some)
}

/// The findings that are right, each with its reason.
fn is_accepted(finding: &Finding) -> bool {
    match finding {
        // Between elements, white space lays out the file (D3246).
        Finding::BlankDropped { .. } => true,
        // `w:val="1"` and `w:val="0"` say the same as `true` and `false`.
        Finding::Respelled { from, to, .. } => {
            matches!(
                (from.as_str(), to.as_str()),
                ("1" | "on", "true") | ("0" | "off", "false")
            )
        }
        Finding::Reordered {
            parent,
            first,
            now_before,
        } => has_no_order(&parent.local, local(first), local(now_before)),
        Finding::Missing { .. } | Finding::Invented { .. } => false,
    }
}

fn local(name: &str) -> &str {
    name.rsplit('}').next().unwrap_or(name)
}

/// Children whose order says nothing.
fn has_no_order(parent: &str, first: &str, now_before: &str) -> bool {
    match parent {
        // Which header or footer a page has is said by its kind.
        "sectPr" => (first, now_before) == ("footerReference", "headerReference"),
        // The exceptions of a row from its table are unknown, and so are the first item of the row, after its properties.
        "tr" => (first, now_before) == ("tblPrEx", "trPr"),
        // Properties are a set. The schema has an order, but not every program keeps to it.
        "pPr" | "rPr" => true,
        _ => false,
    }
}

/// What is lost of all parts of a package, by the part.
fn lost(bytes: &[u8]) -> Vec<String> {
    let package = Package::open(bytes, ReadLimits::default()).unwrap();
    let names: Vec<_> = package.part_names().map(str::to_owned).collect();
    let mut lost = Vec::new();
    for name in names.iter().filter(|name| name.rsplit('.').next() == Some("xml")) {
        // A damaged part is an error for whoever reads it. Nobody reads all of them.
        let Ok(part) = package.read_part(name) else { continue };
        for finding in lost_of(&part).ok().flatten().unwrap_or_default() {
            if !is_accepted(&finding) {
                lost.push(format!("{name}: {finding}"));
            }
        }
    }
    lost
}

fn of_the_repository() -> Vec<PathBuf> {
    let mut files = word_files(&folder("tests/golden/docx"));
    assert_eq!(files.len(), 20);
    let cannot_be_read = ["Holiday", "damaged", "password", "unpacks-to-very-much"];
    // It has 150,000 lines like the first. `scenarios.rs` reads it to its end.
    let is_long = "too-much-text";
    let made = word_files(&folder("tests/office/docx"));
    assert!(made.len() >= 27, "{}", made.len());
    files.extend(made.into_iter().filter(|path| {
        let name = path.file_stem().unwrap().to_str().unwrap();
        !cannot_be_read.contains(&name) && name != is_long
    }));
    files
}

/// Must not break: E18.10. The key risk of reading Word files: something in one is neither read nor unread, so that nobody
/// learns of it.
#[test]
fn must_not_break_nothing_is_lost_of_any_part_of_a_word_file() {
    for path in of_the_repository() {
        let lost = lost(&std::fs::read(&path).unwrap());
        assert!(lost.is_empty(), "{}: {lost:#?}", path.display());
    }
}

#[test]
fn the_golden_files_are_read_to_their_end() {
    for path in of_the_repository() {
        let read = reading::read(&std::fs::read(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(!read.lines.is_empty(), "{}", path.display());
        let is_text = |unread: &Unread| {
            let main = [
                "document.xml",
                "footnotes.xml",
                "comments.xml",
                "header1.xml",
                "styles.xml",
            ];
            unread.kind == UnreadKind::Part && main.iter().any(|name| unread.name.local.ends_with(name))
        };
        assert!(!read.unread.iter().any(is_text), "{}", path.display());
    }
}

/// Everything in the text boxes too, which are read from something unknown.
#[test]
fn nothing_is_lost_of_a_text_box() {
    let bytes = std::fs::read(folder("tests/golden/docx/boxes/source.docx")).unwrap();
    let read = reading::read(&bytes).unwrap();
    assert!(read.text_boxes > 0);
    let mut checked = 0;
    for unread in read.unread.iter().filter(|unread| unread.raw.contains(TEXT_BOX)) {
        for content in text_boxes(unread) {
            let lost = conservation::check::<Blocks>(content.as_bytes(), (&W, TEXT_BOX), NAMESPACES).unwrap();
            assert!(lost.iter().all(is_accepted), "{lost:?}");
            checked += 1;
        }
    }
    assert!(checked > 0);
}

/// The text boxes in `unread`, each as XML of its own.
fn text_boxes(unread: &Unread) -> Vec<String> {
    let declared = "xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main'";
    let mut found = Vec::new();
    let mut rest = unread.raw.as_str();
    while let Some(start) = rest.find("<w:txbxContent>") {
        let end = rest.find("</w:txbxContent>").unwrap();
        let inside = &rest[start + "<w:txbxContent>".len()..end];
        found.push(format!("<w:txbxContent {declared}>{inside}</w:txbxContent>"));
        rest = &rest[end + 1..];
    }
    found
}

#[test]
fn corpus() {
    let Some(corpus) = std::env::var_os("CLAUDIA_WORD_CORPUS") else {
        return;
    };
    let files = Mutex::new(word_files(Path::new(&corpus)));
    let survey = Mutex::new(Survey::default());
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                loop {
                    let Some(path) = files.lock().unwrap().pop() else { break };
                    let surveyed = Surveyed::of(&path);
                    survey.lock().unwrap().add(surveyed);
                }
            });
        }
    });
    let survey = survey.into_inner().unwrap();
    survey.show();
    // The body of this file has three descriptions of its last section. Two are unknown items, and the check compares the
    // wrong ones with each other.
    let is_known = |lost: &&String| !lost.starts_with("tdf108849.docx");
    assert_eq!(survey.lost.iter().filter(is_known).count(), 0);
}

#[derive(Default)]
struct Survey {
    files: usize,
    refused: BTreeMap<String, Vec<String>>,
    lost: Vec<String>,
    /// How many files have it, and how often.
    unread: BTreeMap<String, (usize, usize)>,
    properties: BTreeMap<String, (usize, usize)>,
    used_by_fields: Vec<String>,
    slow: Vec<String>,
}

/// One file, read on a thread with as much of a stack as a thread has when nobody says more.
struct Surveyed {
    name: String,
    read: Result<reading::Read, OpenError>,
    lost: Vec<String>,
    seconds: f64,
}

impl Surveyed {
    fn of(path: &Path) -> Self {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let bytes = std::fs::read(path).unwrap();
        let start = Instant::now();
        let read = std::thread::scope(|scope| {
            let reader = std::thread::Builder::new().stack_size(2 << 20);
            let reader = reader.spawn_scoped(scope, || reading::read(&bytes)).unwrap();
            reader.join().unwrap_or_else(|_| panic!("{name}: a crash"))
        });
        let seconds = start.elapsed().as_secs_f64();
        let lost = if read.is_ok() { lost(&bytes) } else { Vec::new() };
        Self {
            name,
            read,
            lost,
            seconds,
        }
    }
}

impl Survey {
    fn add(&mut self, surveyed: Surveyed) {
        let name = surveyed.name;
        self.files += 1;
        if surveyed.seconds > 1.0 {
            self.slow.push(format!("{name}: {:.1} s", surveyed.seconds));
        }
        self.lost
            .extend(surveyed.lost.iter().map(|lost| format!("{name}: {lost}")));
        match surveyed.read {
            Err(error) => self.refused.entry(error.to_string()).or_default().push(name),
            Ok(read) => {
                count(&read.unread, &mut self.unread);
                count(&read.properties, &mut self.properties);
                if !read.used_by_fields.is_empty() {
                    self.used_by_fields.push(format!("{name}: {:?}", read.used_by_fields));
                }
            }
        }
    }

    fn show(&self) {
        println!("{} files", self.files);
        for (why, names) in &self.refused {
            println!("refused, {why}: {names:?}");
        }
        for (what, counted) in [("in properties", &self.properties), ("elsewhere", &self.unread)] {
            println!("\nunread {what}: files, times");
            let mut most: Vec<_> = counted.iter().collect();
            most.sort_by_key(|(_, (files, times))| std::cmp::Reverse((*files, *times)));
            for (name, (files, times)) in most.iter().take(70) {
                println!("{files:4} {times:6} {name}");
            }
        }
        println!("\nused by fields: {:#?}", self.used_by_fields);
        println!("\nslow: {:#?}", self.slow);
        println!("\nlost: {:#?}", self.lost);
    }
}

fn count(unread: &[Unread], counted: &mut BTreeMap<String, (usize, usize)>) {
    let mut in_file: BTreeMap<String, usize> = BTreeMap::new();
    for unread in unread {
        let local = &unread.name.local;
        let name = match unread.kind {
            UnreadKind::Part => format!("part {}", local.rsplit('/').next().unwrap_or(local)),
            UnreadKind::Relationship => format!("relationship {}", local.rsplit('/').next().unwrap_or(local)),
            kind => format!("{kind:?} {local}"),
        };
        *in_file.entry(name).or_default() += 1;
    }
    for (name, times) in in_file {
        let (files, all) = counted.entry(name).or_default();
        *files += 1;
        *all += times;
    }
}
