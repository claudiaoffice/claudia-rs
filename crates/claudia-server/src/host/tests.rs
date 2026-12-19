use std::collections::BTreeMap;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, LockKind, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
};

use super::*;
use crate::program::DocumentFolder;

fn insert(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after,
        text: text.to_owned(),
    }])
}

/// A window falls behind while its session is live: it is detached, its session ends, and the result and the release
/// that made come out with what is to go to the connections, not only to the windows.
#[test]
fn a_window_that_fell_behind_is_detached_and_what_ending_its_session_made_is_handed_out() {
    let path = std::env::temp_dir()
        .join("claudia-server-unit")
        .join(format!("{}-fell-behind", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut replica = Replica::new(OpeningId::from_random(3));
    let created = replica
        .create(AuthorId(3), 0, insert(None, &PARAGRAPH_BREAK.to_string()), &AllowAll)
        .expect("an empty replica creates")
        .id;
    let hi = replica
        .make(AuthorId(3), 0, insert(Some(created), "Hi"), &AllowAll)
        .expect("nothing holds it")
        .id;
    let store = replica.store().clone();
    let host = DocumentHost::open(DocumentFolder::open(&path).expect("the folder opens"), |_| Ok(store))
        .expect("the document opens");
    let mut task = HostTask {
        host,
        windows: BTreeMap::new(),
    };
    let (channels, (kept_open, mut why)) = window_channels();
    let window = task.host.attach().window;
    task.windows.insert(window, channels);
    let edit = TextEdit {
        after: Some(WindowCharId::Real(hi)),
        remove: None,
        text: "!".to_owned(),
    };
    let (done, _) = task
        .host
        .replace_text(window, RequestToken("1".to_owned()), edit, HostNow { wall_seconds: 1 });
    assert!(done.is_ok(), "{done:?}");
    let event = WindowEvent::Connected {
        connected: false,
        apart: false,
    };
    let made = task.deliver(HostOutput {
        windows: vec![(window, event); WINDOW_EVENTS + 1],
        made: Vec::new(),
    });
    assert!(task.windows.is_empty(), "the window fell behind, and is detached");
    assert_eq!(why.try_recv(), Ok(WindowGone::FellBehind), "and told so");
    assert!(
        matches!(made.as_slice(), [MadeHere::Step(_), MadeHere::Lock(release)] if matches!(release.kind, LockKind::Release { .. })),
        "{made:?}"
    );
    // The window, closed, asks to be detached once more: nothing is made.
    task.serve_window(WindowRequest::Detach(window));
    assert!(task.windows.is_empty());
    drop(kept_open);
    let _ = std::fs::remove_dir_all(&path);
}
