//! A window's selection in its document host (Taiga #1042): kept as the window last told it, for the presence others
//! are shown, and forgotten when it detaches.

mod common;

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::MemoryStore;
use claudia_server::host::{DocumentHost, HostNow, WindowCharId};
use claudia_server::program::{DataFolder, DocumentId};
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
    let folder = data
        .open_document(DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(3),
            counter: 1,
        }))
        .unwrap();
    let now = HostNow { wall_seconds: 0 };
    let (mut host, _) = DocumentHost::open(folder, data.settings(), now, |_| Ok(MemoryStore::default())).unwrap();
    let window = host.attach(HostNow { wall_seconds: 0 }).0.window;
    let other = host.attach(HostNow { wall_seconds: 0 }).0.window;
    let selection = (character(2), character(4));
    host.select(window, Some(selection), now);
    assert_eq!(host.selection(window), Some(selection));
    assert_eq!(host.selection(other), None);
    host.select(window, None, now);
    assert_eq!(host.selection(window), None);
    host.select(window, Some(selection), now);
    host.detach(window, HostNow { wall_seconds: 0 });
    assert_eq!(host.selection(window), None);
    host.select(window, Some(selection), now);
    assert_eq!(host.selection(window), None, "a window detached is passed over");
}
