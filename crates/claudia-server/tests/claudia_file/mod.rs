//! A document's claudia file in the working folder of a data folder, which the device has worked on before (D3220).

use std::error::Error;
use std::path::Path;

use claudia_document_file::JsonLinesStore;

/// The store of the document `id` in the data folder at `data`, no program running on it: its claudia file, which is made
/// if it is missing, is called as the id is. The device keeps the file's name, as of a document it made itself: one it knows
/// nothing of came from elsewhere (D3226), and its windows are told after a second that the device is apart, which on a slow
/// disk is in the middle of a test.
pub(crate) fn open(data: &Path, id: &str) -> Result<JsonLinesStore, Box<dyn Error>> {
    let (working, folder) = (data.join("Claudia"), data.join("documents").join(id));
    std::fs::create_dir_all(&working)?;
    std::fs::create_dir_all(&folder)?;
    let file = working.join(format!("{id}.claudia"));
    if !file.exists() {
        JsonLinesStore::make(
            &file,
            id.parse::<claudia_server::program::DocumentId>()?.creating_step(),
        )?;
        std::fs::write(
            folder.join("file.toml"),
            format!("format = 1\nname = \"{id}.claudia\"\n"),
        )?;
    }
    Ok(JsonLinesStore::open(file, folder.join("session"))?)
}
