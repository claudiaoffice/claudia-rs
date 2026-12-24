//! A document's claudia file in the working folder of a data folder, as claudia finds one there (D3220).

use std::error::Error;
use std::path::Path;

use claudia_document_file::JsonLinesStore;

/// The store of the document `id` in the data folder at `data`, no program running on it: its claudia file, which is made
/// if it is missing, is called as the id is.
pub(crate) fn open(data: &Path, id: &str) -> Result<JsonLinesStore, Box<dyn Error>> {
    let (working, folder) = (data.join("Claudia"), data.join("documents").join(id));
    std::fs::create_dir_all(&working)?;
    std::fs::create_dir_all(&folder)?;
    let file = working.join(format!("{id}.claudia"));
    if !file.exists() {
        JsonLinesStore::make(&file)?;
    }
    Ok(JsonLinesStore::open(file, folder.join("session"))?)
}
