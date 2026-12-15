//! Reads the decision log and the files that may cite decisions from a checkout of the repository.

use std::fs;
use std::io;
use std::path::Path;

use super::{DecisionFile, Finding, Source};

/// The folder of the decision log, from the repository's root.
pub const LOG_FOLDER: &str = "doc/decisions";

/// Files in the log's folder that are not decisions.
const NOT_DECISIONS: [&str; 2] = ["README.md", "ranges.md"];

/// Folders never searched for citations, from the root: generated, exempt from the standards, and this crate, whose
/// tests cite made-up decisions on purpose.
const SKIPPED_PATHS: [&str; 4] = ["target", "spikes", "design", "crates/xtask"];

/// Folders skipped wherever they are: installed packages, and hidden folders such as `.git`.
fn is_skipped_anywhere(name: &str) -> bool {
    name == "node_modules" || name.starts_with('.')
}

/// Extensions of the files searched for citations.
const SEARCHED_EXTENSIONS: [&str; 8] = ["rs", "md", "toml", "ts", "vue", "py", "yml", "yaml"];

/// Checks the decision log of the checkout at `root`.
///
/// # Errors
///
/// Fails when a file or folder cannot be read.
pub fn check(root: &Path) -> io::Result<Vec<Finding>> {
    let log = root.join(LOG_FOLDER);
    let ranges = fs::read_to_string(log.join("ranges.md"))?;
    Ok(super::check(&decision_files(&log)?, &ranges, &sources(root)?))
}

fn decision_files(log: &Path) -> io::Result<Vec<DecisionFile>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(log)? {
        let path = entry?.path();
        let name = file_name_of(&path);
        if path.is_file() && !NOT_DECISIONS.contains(&name.as_str()) {
            files.push(DecisionFile {
                text: fs::read_to_string(&path)?,
                name,
            });
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

fn sources(root: &Path) -> io::Result<Vec<Source>> {
    let mut found = Vec::new();
    collect_sources(root, root, &mut found)?;
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

fn collect_sources(root: &Path, folder: &Path, found: &mut Vec<Source>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let name = file_name_of(&path);
        if path.is_dir() {
            if !is_skipped_anywhere(&name) && !SKIPPED_PATHS.contains(&relative(root, &path).as_str()) {
                collect_sources(root, &path, found)?;
            }
        } else if is_searched(&path) {
            found.push(Source {
                path: relative(root, &path),
                text: String::from_utf8_lossy(&fs::read(&path)?).into_owned(),
            });
        }
    }
    Ok(())
}

fn is_searched(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|e| SEARCHED_EXTENSIONS.contains(&e))
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A throwaway checkout in the system's temporary folder, removed when dropped.
    struct Checkout(PathBuf);

    impl Checkout {
        fn new(test: &str) -> Self {
            let root = std::env::temp_dir().join(format!("xtask-repo-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join(LOG_FOLDER)).unwrap();
            fs::write(root.join(LOG_FOLDER).join("ranges.md"), "| D3000–D3019 | E18.0 |\n").unwrap();
            fs::write(root.join(LOG_FOLDER).join("README.md"), "Cite as D177.\n").unwrap();
            Self(root)
        }

        fn write(&self, path: &str, text: &str) -> &Self {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
            self
        }
    }

    impl Drop for Checkout {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const D3000: &str = "---\nid: D3000\nstatus: current\napplies-to: all\n---\n";

    #[test]
    fn finds_nothing_wrong_in_a_sound_checkout() {
        let checkout = Checkout::new("sound");
        checkout
            .write("doc/decisions/3000-current-all-a-decision.md", D3000)
            .write("crates/a/src/lib.rs", "// D3000");
        assert_eq!(check(&checkout.0).unwrap(), vec![]);
    }

    #[test]
    fn finds_citations_in_code_and_notes_but_not_in_skipped_folders() {
        let checkout = Checkout::new("citations");
        checkout
            .write("crates/a/src/lib.rs", "// D3001")
            .write("doc/notes/a.md", "see D3002")
            .write("target/debug/a.rs", "// D3003")
            .write("spikes/s/src/main.rs", "// D3004")
            .write(".git/a.md", "D3005")
            .write("crates/a/data.bin", "D3006");
        let cited: Vec<_> = check(&checkout.0)
            .unwrap()
            .into_iter()
            .map(|finding| match finding {
                Finding::UnknownDecision { path, number } => (path, number),
                other => panic!("unexpected {other}"),
            })
            .collect();
        assert_eq!(
            cited,
            vec![
                ("crates/a/src/lib.rs".to_owned(), 3001),
                ("doc/notes/a.md".to_owned(), 3002)
            ]
        );
    }

    #[test]
    fn skips_folders_by_their_place_not_by_their_name() {
        let checkout = Checkout::new("places");
        checkout
            .write("doc/notes/design/a.md", "D3001")
            .write("crates/render/src/out/a.rs", "// D3002")
            .write("crates/xtask/src/a.rs", "// D3003")
            .write("design/a.md", "D3004");
        let numbers: Vec<_> = check(&checkout.0)
            .unwrap()
            .into_iter()
            .filter_map(|finding| match finding {
                Finding::UnknownDecision { number, .. } => Some(number),
                _ => None,
            })
            .collect();
        assert_eq!(numbers, vec![3002, 3001]);
    }

    #[test]
    fn reads_a_file_that_is_not_utf8() {
        let checkout = Checkout::new("latin1");
        checkout.write("doc/notes/a.md", "");
        fs::write(checkout.0.join("doc/notes/a.md"), b"caf\xe9 D3001").unwrap();
        assert_eq!(check(&checkout.0).unwrap().len(), 1);
    }

    #[test]
    fn checks_every_decision_file_but_not_the_readme_or_ranges() {
        let checkout = Checkout::new("files");
        checkout.write("doc/decisions/3000-current-all.md", D3000);
        let findings = check(&checkout.0).unwrap();
        let bad_name = Finding::BadName {
            file: "3000-current-all.md".to_owned(),
            problem: super::super::file_name::NameProblem::BadDescription,
        };
        assert_eq!(findings.first(), Some(&bad_name));
        assert!(
            !findings
                .iter()
                .any(|finding| finding.to_string().starts_with("README.md"))
        );
    }

    #[test]
    fn fails_where_there_is_no_decision_log() {
        let root = std::env::temp_dir().join(format!("xtask-repo-none-{}", std::process::id()));
        assert!(check(&root).is_err());
    }
}
