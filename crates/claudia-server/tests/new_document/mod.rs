//! How every test creates a document without a window (E18.14): by its creator's name and a password.

use claudia_server::documents::{DocumentToCreate, new_text};

/// What creates a document called `document`, by the user `creator`.
pub(crate) fn new_document(creator: &str, document: &str) -> DocumentToCreate {
    DocumentToCreate {
        start: new_text(),
        name: document.to_owned(),
        user: creator.to_owned(),
        password: "Thesis-2027".to_owned(),
    }
}
