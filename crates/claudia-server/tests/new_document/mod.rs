//! How every test creates a document without a window (E18.14): by its creator's name and, once Taiga #1215 checks one,
//! a password, which then goes in here alone.

use claudia_server::host::NewDocumentNames;

/// What creates a document called `document`, by the user `creator`; empty for one who gave no name, who is called as the
/// settings say (D3098).
pub(crate) fn new_document(creator: &str, document: &str) -> NewDocumentNames {
    NewDocumentNames {
        document: document.to_owned(),
        author: creator.to_owned(),
    }
}
