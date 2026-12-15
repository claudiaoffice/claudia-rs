//! The corpus of golden files in `tests/golden/`: one case per folder that holds a `source.<ext>`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The stem of the file a case is made of; the export has the stem `export`.
const SOURCE_STEM: &str = "source";

/// One case of the corpus: a file of the test-document library and what the Python core exported for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// The case's folder from the corpus's root, such as `docx/lists` or `odt/beyond-claudia/table`.
    pub name: String,
    /// The format, the extension of both files, such as `docx`.
    pub format: String,
    /// The file as the library has it.
    pub source: PathBuf,
    /// The file the Python core wrote for it: imported, then exported fresh in the same format.
    pub export: PathBuf,
}

/// The corpus's folder in this repository.
#[must_use]
pub fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden")
}

/// Every case under `root`, in the order of their names.
///
/// # Errors
///
/// When a folder cannot be read, or a case has no export of its format.
pub fn cases(root: &Path) -> io::Result<Vec<Case>> {
    let mut found = Vec::new();
    collect(root, root, &mut found)?;
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// Adds the case of `folder`, if it is one, and those of the folders under it.
fn collect(root: &Path, folder: &Path, found: &mut Vec<Case>) -> io::Result<()> {
    let mut source = None;
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(root, &path, found)?;
        } else if path.file_stem().is_some_and(|stem| stem == SOURCE_STEM) && source.replace(path).is_some() {
            let message = format!("the case {} has more than one source file", name_of(root, folder)?);
            return Err(io::Error::new(io::ErrorKind::InvalidData, message));
        }
    }
    if let Some(source) = source {
        found.push(case(root, folder, source)?);
    }
    Ok(())
}

/// The name of the case of `folder`: its path from `root`, with slashes on every system.
fn name_of(root: &Path, folder: &Path) -> io::Result<String> {
    let relative = folder.strip_prefix(root).map_err(io::Error::other)?;
    Ok(relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/"))
}

/// The case of `folder`, whose file is `source`; its export must be beside it.
fn case(root: &Path, folder: &Path, source: PathBuf) -> io::Result<Case> {
    let name = name_of(root, folder)?;
    let format = source
        .extension()
        .map_or_else(String::new, |e| e.to_string_lossy().into_owned());
    let export = source.with_file_name(format!("export.{format}"));
    if !export.is_file() {
        let message = format!("the case {name} has no export.{format}");
        return Err(io::Error::new(io::ErrorKind::NotFound, message));
    }
    Ok(Case {
        name,
        format,
        source,
        export,
    })
}
