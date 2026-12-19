//! A live session whose claim lost to another device's (D3062): the device learns it on receiving that claim, and its
//! document host ends the session at once (D3120, "A lost lock").

use claudia_core::replication::Replica;

use super::{command, kept, replace, two_paragraphs, typing};
use crate::common::{HER, HIM};

/// `to` receives every claim and release of `from`.
fn send_locks(from: &Replica, to: &mut Replica) {
    for entry in from.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        let Ok(_) = to.receive_lock(entry);
    }
}

#[test]
fn a_claim_that_lost_to_another_devices_is_lost_once_that_claim_is_here() {
    let (mut ana, mut ben) = two_paragraphs();
    let (mut hers, mut his) = (typing(), typing());
    replace(&mut hers, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    replace(&mut his, &mut ben, &command(HIM, Some(kept(12)), None, "?"), 1).expect("nothing holds it");
    assert!(
        !hers.claim_lost(&ana) && !his.claim_lost(&ben),
        "neither knows the other's claim"
    );
    send_locks(&ben, &mut ana);
    send_locks(&ana, &mut ben);
    assert_ne!(
        hers.claim_lost(&ana),
        his.claim_lost(&ben),
        "the smaller stamp wins, on both devices alike"
    );
}

#[test]
fn no_claim_is_lost_without_a_live_session() {
    let (ana, _) = two_paragraphs();
    assert!(!typing().claim_lost(&ana));
}
