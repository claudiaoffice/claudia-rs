//! A window's selection in its document host (Taiga #1042): kept as the window last told it, for the presence others
//! are shown, and forgotten when it detaches.

#![expect(clippy::unwrap_used, reason = "helpers of the tests, where a panic is the failure wanted")]

mod common;

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::MemoryStore;
use claudia_server::host::{DocumentHost, HostNow, WindowCharId};
use claudia_server::program::DataFolder;
use common::Scratch;

fn character(counter: u64) -> WindowCharId {
    WindowCharId::Real(Dot {
        opening: OpeningId::from_random(3),
        counter,
    })
}

#[test]
fn a_selection_is_kept_until_it_is_told_again_or_the_window_detaches() {
    let scratch = Scratch::new("window-selection");
    let data = DataFolder::lock(scratch.path()).unwrap();
    let folder = data.open_document("0000000000000003-1").unwrap();
    let mut host = DocumentHost::open(folder, |_| Ok(MemoryStore::default())).unwrap();
    let window = host.attach().window;
    let other = host.attach().window;
    let selection = (character(2), character(4));
    host.select(window, Some(selection));
    assert_eq!(host.selection(window), Some(selection));
    assert_eq!(host.selection(other), None);
    host.select(window, None);
    assert_eq!(host.selection(window), None);
    host.select(window, Some(selection));
    host.detach(window, HostNow { wall_seconds: 0 });
    assert_eq!(host.selection(window), None);
    host.select(window, Some(selection));
    assert_eq!(host.selection(window), None, "a window detached is passed over");
}
