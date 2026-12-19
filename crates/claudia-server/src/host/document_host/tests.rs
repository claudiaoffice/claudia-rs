use claudia_core::replication::{AllowAll, AuthorId, Branch, DotRange, Key, OpeningId, Primitive, Primitives, Replica};

use super::*;

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("text"),
        after: None,
        text: text.to_owned(),
    }])
}

#[test]
fn an_opening_with_a_claim_not_released_does_not_close_cleanly() {
    let opening = OpeningId::from_random(5);
    let mut replica = Replica::new(opening);
    let author = AuthorId(5);
    let step = replica.create(author, 0, typing("hi"), &AllowAll).unwrap().id;
    assert!(closes_cleanly(&replica, false));
    assert!(!closes_cleanly(&replica, true));
    let claim = replica
        .claim(author, 0, &Branch::Main, vec![DotRange::of(step)])
        .unwrap()
        .id;
    assert!(!closes_cleanly(&replica, false));
    replica.release(author, 0, claim).unwrap();
    assert!(closes_cleanly(&replica, false));
}

#[test]
fn a_claim_of_another_opening_does_not_keep_this_one_from_closing_cleanly() {
    let mut peer = Replica::new(OpeningId::from_random(6));
    let author = AuthorId(6);
    let step = peer.create(author, 0, typing("hi"), &AllowAll).unwrap().clone();
    let claim = peer
        .claim(author, 0, &Branch::Main, vec![DotRange::of(step.id)])
        .unwrap()
        .clone();
    let mut replica = Replica::new(OpeningId::from_random(5));
    replica.receive(step, &AllowAll).unwrap();
    replica.receive_lock(claim).unwrap();
    assert!(closes_cleanly(&replica, false));
}
