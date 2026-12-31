//! Texts that `LibreOffice` saved twice, once in each format: a folder that is not in the repository.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use claudia_composes_office::{ImportedText, WordFormat, read_text};
use claudia_office::{Loss, LossEffect, LossKind};
use claudia_office_package::ReadLimits;

/// How many files are read at a time.
const READERS: usize = 4;

type Kinds = BTreeSet<(LossEffect, LossKind)>;

/// `CLAUDIA_TWIN_CORPUS=<folder> cargo test -p claudia-composes-office --test odt corpus -- --nocapture` reads every file in
/// `<folder>/odt` and the one of the same name in `<folder>/docx`, and says where the words or the kinds of losses differ.
#[test]
fn the_two_formats_of_the_local_corpus() {
    let Some(corpus) = std::env::var_os("CLAUDIA_TWIN_CORPUS").map(PathBuf::from) else {
        return;
    };
    let entries = std::fs::read_dir(corpus.join("odt")).unwrap();
    let mut files: Vec<_> = entries.map(|entry| entry.unwrap().path()).collect();
    files.sort();
    // `CLAUDIA_TWIN=n1,n2` shows two of them more closely.
    let asked = std::env::var("CLAUDIA_TWIN").ok();
    let next = AtomicUsize::new(0);
    let twins = Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..READERS {
            scope.spawn(|| {
                while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    let odt = crate::import(&std::fs::read(path).unwrap());
                    let word = std::fs::read(corpus.join("docx").join(&name).with_extension("docx"));
                    let word = word.map(|bytes| read_text::<WordFormat>(&bytes, ReadLimits::default()));
                    twins.lock().unwrap().insert(name, (odt, word));
                }
            });
        }
    });
    let mut only: BTreeMap<(&str, LossEffect, LossKind), Vec<String>> = BTreeMap::new();
    let mut files_with: BTreeMap<LossKind, usize> = BTreeMap::new();
    let mut same_page = 0;
    let (mut both, mut same_words, mut same_kinds, mut empty) = (0, 0, 0, 0);
    for (name, (odt, word)) in twins.into_inner().unwrap() {
        let (odt, word) = match (odt, word) {
            (Ok(odt), Ok(Ok(word))) => (odt, word),
            (odt, word) => {
                println!("{name}: {:?} {:?}", odt.err(), word.map(Result::err));
                continue;
            }
        };
        both += 1;
        if asked
            .as_ref()
            .is_some_and(|asked| asked.split(',').any(|one| one == name))
        {
            println!(
                "{name}\n odt: {:?}\n docx: {:?}",
                crate::told(&odt.report),
                crate::told(&word.report)
            );
            let (odt, word) = (words(&odt), words(&word));
            let others = odt.iter().zip(&word).position(|(odt, word)| odt != word);
            let from = others.unwrap_or(odt.len().min(word.len())).saturating_sub(1);
            let some = |lines: &[&str]| {
                lines
                    .iter()
                    .skip(from)
                    .take(6)
                    .map(|&line| line.to_owned())
                    .collect::<Vec<_>>()
            };
            println!(" from {from}\n odt: {:?}\n docx: {:?}", some(&odt), some(&word));
        }
        empty += usize::from(odt.report.is_empty());
        let of_odt: BTreeSet<_> = odt.report.losses().map(Loss::kind).collect();
        for kind in of_odt {
            *files_with.entry(kind).or_default() += 1;
        }
        if words(&odt) == words(&word) {
            same_words += 1;
        } else {
            println!("other words: {name}");
        }
        if odt.text.page() == word.text.page() {
            same_page += 1;
        } else {
            println!(
                "another page: {name}\n odt: {:?}\n docx: {:?}",
                odt.text.page(),
                word.text.page()
            );
        }
        let (of_odt, of_word) = (kinds(&odt), kinds(&word));
        same_kinds += usize::from(of_odt == of_word);
        for (which, some, others) in [("odt", &of_odt, &of_word), ("docx", &of_word, &of_odt)] {
            for (effect, kind) in some.difference(others) {
                only.entry((which, *effect, *kind)).or_default().push(name.clone());
            }
        }
    }
    println!(
        "{both} read twice: {same_words} with the same words, {same_page} with the same page, {same_kinds} with the same kinds; {empty} odt without a loss"
    );
    println!("told of, in how many odt files: {files_with:?}");
    for ((which, effect, kind), files) in only {
        println!("only {which}: {effect:?} {kind:?}: {} {files:?}", files.len());
    }
}

fn words(imported: &ImportedText) -> Vec<&str> {
    crate::lines(imported)
}

fn kinds(imported: &ImportedText) -> Kinds {
    let line = |loss: &Loss| (loss.effect(), loss.kind());
    imported.report.losses().map(line).collect()
}
