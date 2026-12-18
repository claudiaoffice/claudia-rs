//! Two devices typing at once next to a paragraph break (D3121's why): the lock never reaches beyond the caret's
//! paragraph, so the end of one paragraph and the start of the next can be typed in at once, and Backspace at a
//! paragraph's start may join it to a paragraph whose end someone else holds.

use claudia_core::replication::{AllowAll, Branch, Replica};

use super::{SECOND, command, kept, replace, shown, two_paragraphs, typing};
use crate::common::{HER, HIM, body, exchange};

/// Each replica receives every claim and release of the other.
fn exchange_locks(ana: &mut Replica, ben: &mut Replica) {
    for entry in ben.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        ana.receive_lock(entry).expect("the store keeps it");
    }
    for entry in ana.lock_entries().into_iter().cloned().collect::<Vec<_>>() {
        ben.receive_lock(entry).expect("the store keeps it");
    }
}

/// Every step and every lock entry, both ways.
fn meet(ana: &mut Replica, ben: &mut Replica) {
    exchange(ana, ben);
    exchange_locks(ana, ben);
}

#[test]
fn the_end_of_one_paragraph_and_the_start_of_the_next_are_typed_in_at_once() {
    let (mut ana, mut ben) = two_paragraphs();
    let (mut hers, mut his) = (typing(), typing());
    replace(&mut hers, &mut ana, &command(HER, Some(kept(12)), None, "!"), 1).expect("nothing holds it");
    replace(&mut his, &mut ben, &command(HIM, Some(kept(13)), None, "S"), 1).expect("nothing holds it");
    exchange_locks(&mut ana, &mut ben);
    assert_eq!(
        ana.claims(&Branch::Main).len(),
        2,
        "neither claim holds what the other does"
    );
    assert_eq!(ben.claims(&Branch::Main).len(), 2);
    hers.end_session(&mut ana, 2, &AllowAll).expect("the store keeps it");
    his.end_session(&mut ben, 2, &AllowAll).expect("the store keeps it");
    meet(&mut ana, &mut ben);
    assert_eq!(shown(&ana), "¶hello world!¶Ssecond line");
    assert_eq!(shown(&ben), shown(&ana));
    assert!(ana.main().pending().is_empty(), "nothing waited for a lock");
}

#[test]
fn backspace_joins_a_paragraph_to_one_whose_end_someone_else_holds() {
    let (mut ana, mut ben) = two_paragraphs();
    let mut his = typing();
    replace(&mut his, &mut ben, &command(HIM, Some(kept(12)), None, "?"), 1).expect("nothing holds it");
    exchange_locks(&mut ana, &mut ben);
    let mut hers = typing();
    let second = claudia_core::replication::SessionChar::Dot(SECOND);
    let joined = replace(
        &mut hers,
        &mut ana,
        &command(HER, Some(kept(12)), Some((second, second)), ""),
        2,
    )
    .expect("the break is not held");
    assert!(joined.step.is_some());
    meet(&mut ana, &mut ben);
    replace(
        &mut his,
        &mut ben,
        &command(HIM, Some(claudia_core::replication::SessionChar::Local(1)), None, "!"),
        3,
    )
    .expect("his session goes on");
    his.end_session(&mut ben, 4, &AllowAll).expect("the store keeps it");
    meet(&mut ana, &mut ben);
    assert_eq!(shown(&ana), "¶hello world?!second line");
    assert_eq!(shown(&ben), shown(&ana));
    assert!(ben.main().pending().is_empty(), "her step touched nothing he held");
}

/// A step turned pending behind someone else's claim is hidden on its author's replica too: the live session that
/// holds its characters still takes what is typed after them, and nothing is lost once the claim is released.
#[test]
fn a_session_types_on_after_characters_a_claim_hid() {
    let (mut ana, mut ben) = two_paragraphs();
    let mut his = typing();
    replace(&mut his, &mut ben, &command(HIM, Some(kept(12)), None, "?"), 1).expect("nothing holds it");
    let mut hers = typing();
    let enter = replace(&mut hers, &mut ana, &command(HER, Some(kept(12)), None, "¶"), 1).expect("she knows no claim");
    let new = enter.step.expect("a step of its own").id;
    let break_of_hers = claudia_core::replication::SessionChar::Dot(new);
    replace(&mut hers, &mut ana, &command(HER, Some(break_of_hers), None, "x"), 2).expect("nothing holds it");
    exchange_locks(&mut ana, &mut ben);
    assert!(!body(&ana).contains(new), "her Enter is pending behind his claim");
    let typed = replace(&mut hers, &mut ana, &command(HER, Some(break_of_hers), None, "y"), 3)
        .expect("the session holds the character before its stretch");
    assert_eq!(typed.ended, None);
    hers.end_session(&mut ana, 4, &AllowAll).expect("the store keeps it");
    his.end_session(&mut ben, 4, &AllowAll).expect("the store keeps it");
    meet(&mut ana, &mut ben);
    meet(&mut ana, &mut ben);
    assert!(
        shown(&ana).contains("?") && shown(&ana).contains("¶yx¶second line"),
        "{}",
        shown(&ana)
    );
    assert_eq!(shown(&ben), shown(&ana));
}
