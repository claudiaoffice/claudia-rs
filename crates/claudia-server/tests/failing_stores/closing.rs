//! Closing a document host: the list of openings not closed cleanly, after failed writes and when it cannot be written.

use super::failing_store::{FailingStore, Then};
use super::{NOW, Scratch, opened, received, steps_of_a_peer};

#[test]
fn a_clean_close_takes_the_opening_off_the_list() {
    let scratch = Scratch::new("clean-close");
    let mut host = opened(&scratch, FailingStore::default());
    for step in steps_of_a_peer(&["hello"]) {
        received(&mut host, &step);
    }
    assert!(!host.close(NOW).store_failed, "no write failed");
    assert_eq!(scratch.listed(), []);
}

#[test]
fn a_close_after_failed_writes_leaves_the_opening_on_the_list() {
    let scratch = Scratch::new("failed-close");
    let mut host = opened(&scratch, FailingStore::after(1, Then::Fail));
    let opening = scratch.listed()[0];
    for step in steps_of_a_peer(&["hello", "world"]) {
        received(&mut host, &step);
    }
    assert!(host.close(NOW).store_failed, "a write failed");
    assert_eq!(scratch.listed(), [opening]);
}

#[test]
fn a_list_that_cannot_be_written_at_a_clean_close_keeps_the_opening_on_it() {
    let scratch = Scratch::new("unwritable");
    let host = opened(&scratch, FailingStore::default());
    let opening = scratch.listed()[0];
    // A folder where the list's temporary file goes: no file can be made there, on any system.
    std::fs::create_dir(scratch.0.join("openings.toml.tmp")).unwrap();
    host.close(NOW);
    assert_eq!(scratch.listed(), [opening]);
}
