//! Ctrl-Z in a live session undoes inside it, a word or what was typed before a pause at a time, saved as typing is;
//! with nothing left to undo inside it, the session ends (D3028; agreed on Taiga #1012).

use claudia_core::replication::{AllowAll, Replica, SessionChar};

use super::{REOPENED, command, kept, on_failing_store, replace, shown, typing};
use crate::common::HER;

#[test]
fn ctrl_z_undoes_inside_the_session_and_ends_it_once_nothing_is_left() {
    let (mut ana, _) = on_failing_store();
    let mut typing = typing();
    replace(&mut typing, &mut ana, &command(HER, Some(kept(12)), None, "ab"), 1).expect("nothing holds it");
    replace(
        &mut typing,
        &mut ana,
        &command(HER, Some(SessionChar::Local(2)), None, "cd"),
        10,
    )
    .expect("the session holds it");
    let undone = typing.undo(&mut ana, 11, &AllowAll).expect("the store keeps it");
    assert_eq!(undone, None, "undone inside the session");
    assert_eq!(
        typing
            .live()
            .map(claudia_core::replication::Session::preview)
            .as_deref(),
        Some("worldab")
    );
    let mut reopened = Replica::open(
        claudia_core::replication::OpeningId::from_random(0xa13a),
        ana.store().clone(),
        &AllowAll,
    )
    .expect("her store opens");
    reopened
        .recover(&[REOPENED], 12, &AllowAll)
        .expect("the saved session is whole");
    assert_eq!(shown(&reopened), "¶hello worldab¶second line", "the undo was saved");
    assert_eq!(typing.undo(&mut ana, 12, &AllowAll).expect("the store keeps it"), None);
    let ended = typing
        .undo(&mut ana, 13, &AllowAll)
        .expect("the store keeps it")
        .expect("nothing left to undo: the session ends");
    assert!(ended.ended.is_some());
    assert!(matches!(ended.locks.as_slice(), [_release]));
    assert!(typing.live().is_none());
    assert_eq!(shown(&ana), "¶hello world¶second line");
}
