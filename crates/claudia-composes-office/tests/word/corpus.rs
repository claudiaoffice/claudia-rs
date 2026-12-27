//! What the reports say of Word files that people have made, a folder that is not in the repository.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use claudia_office::LossKind;

use crate::import;

/// How many files are read at a time.
const READERS: usize = 4;

/// `CLAUDIA_WORD_CORPUS=<folder> cargo test -p claudia-composes-office --test word corpus -- --nocapture` reads every Word
/// file in the folder and says what the reports told. Files that cannot be read are counted.
#[test]
fn the_reports_of_the_local_corpus() {
    let Some(corpus) = std::env::var_os("CLAUDIA_WORD_CORPUS") else {
        return;
    };
    let files = word_files(PathBuf::from(corpus));
    let next = AtomicUsize::new(0);
    let reports = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..READERS {
            scope.spawn(|| {
                while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let report = import(&std::fs::read(path).unwrap()).map(|imported| imported.report);
                    reports.lock().unwrap().push((path, report));
                }
            });
        }
    });
    let mut files_with: BTreeMap<LossKind, Vec<String>> = BTreeMap::new();
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    let (mut read, mut lines, mut empty) = (0, 0, 0);
    for (path, report) in reports.into_inner().unwrap() {
        match report {
            Ok(report) => {
                read += 1;
                empty += usize::from(report.is_empty());
                lines += report.losses().count();
                let name = path.file_name().unwrap().to_string_lossy();
                // A kind that is gone in one place and changed in another is one kind.
                let kinds: BTreeSet<_> = report.losses().map(claudia_office::Loss::kind).collect();
                for kind in kinds {
                    files_with.entry(kind).or_default().push(name.clone().into_owned());
                }
            }
            Err(error) => *refused.entry(error.to_string()).or_default() += 1,
        }
    }
    println!("{read} read, {empty} reports without a loss, {lines} lines in all; refused: {refused:?}");
    for (kind, files) in &files_with {
        println!("{:4} {kind:?}", files.len());
    }
    // `CLAUDIA_WORD_KIND=Drawing` names the files whose reports tell of drawings.
    let asked = std::env::var("CLAUDIA_WORD_KIND").unwrap_or("SomethingUnknown".to_owned());
    for (kind, files) in files_with {
        if format!("{kind:?}") == asked {
            println!("{asked}: {files:?}");
        }
    }
}

fn word_files(folder: PathBuf) -> Vec<PathBuf> {
    let (mut files, mut folders) = (Vec::new(), vec![folder]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| {
                ["docx", "docm", "dotx", "dotm"].contains(&extension.to_string_lossy().to_lowercase().as_str())
            }) {
                files.push(path);
            }
        }
    }
    files
}
