//! Documents the tests open, with nothing in them but their creating step, which puts in the first paragraph break, as a
//! new document has it (D3045, D3055), and the people of a new document: Ana, who founded it.

use std::path::Path;

use claudia_core::replication::{AllowAll, Key, PARAGRAPH_BREAK, Primitive, Primitives, Replica};
use claudia_server::program::DocumentId;

#[path = "../claudia_file/mod.rs"]
pub(crate) mod claudia_file;

/// Makes the document `id` in the data folder at `data`, unless it is there.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
pub(crate) fn make(data: &Path, id: DocumentId) {
    let mut store = claudia_file::open(data, &id.to_string()).unwrap();
    crate::signed_in::add_people(&mut store, id);
    let mut maker = Replica::open(id.creating_step().opening, store, &AllowAll).unwrap();
    if maker.history().steps().is_empty() {
        let first_break = Primitives(vec![Primitive::Insert {
            sequence: Key::of_document("body"),
            after: None,
            text: PARAGRAPH_BREAK.to_string(),
        }]);
        let author = crate::signed_in::founding_author(id);
        maker.create(author, 0, first_break, &AllowAll).unwrap();
    }
}
