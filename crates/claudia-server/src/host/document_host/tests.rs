use claudia_core::replication::{AllowAll, AuthorId, Branch, DotRange, Key, OpeningId, Primitive, Primitives, Replica};

use super::*;

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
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
    replica.receive_lock(claim, &AllowAll).unwrap();
    assert!(closes_cleanly(&replica, false));
}

/// D3094: a command that changes the text only by what it makes is compared after it when it made something, or told
/// a window `named`, as an ending whose write failed may rename a window's characters with nothing made; else not.
#[test]
fn the_text_is_compared_after_something_made_or_a_rename_only() {
    let step = Replica::new(OpeningId::from_random(5))
        .create(AuthorId(5), 0, typing("hi"), &AllowAll)
        .unwrap()
        .clone();
    let made = HostOutput {
        made: vec![MadeHere::Step(step)],
        ..HostOutput::default()
    };
    let named = HostOutput {
        windows: vec![(
            WindowId(0),
            crate::host::WindowEvent::Named {
                session: 1,
                names: Vec::new(),
            },
        )],
        ..HostOutput::default()
    };
    let told = HostOutput {
        windows: vec![(
            WindowId(0),
            crate::host::WindowEvent::Connected {
                connected: false,
                apart: false,
            },
        )],
        ..HostOutput::default()
    };
    assert!(renames_or_made(&made));
    assert!(renames_or_made(&named));
    assert!(!renames_or_made(&told));
    assert!(!renames_or_made(&HostOutput::default()));
}
