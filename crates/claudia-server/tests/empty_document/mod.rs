//! Documents the tests open: a document's file with nothing in it yet, made in a data folder, as the program finds
//! one (D3086, D3087). Creating a document is Taiga #1046's; attaching to an id with no document's file is refused.

use std::path::Path;

use claudia_document_file::JsonLinesStore;

/// Makes the document `id` in the data folder at `data`: its folder and its file, with no step in it.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
pub(crate) fn make(data: &Path, id: &str) {
    let folder = data.join("documents").join(id);
    drop(JsonLinesStore::open(folder.join("document.jsonl"), folder.join("session")).unwrap());
}
