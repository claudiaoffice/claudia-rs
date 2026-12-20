//! The winner of a lock race is told (the design skeleton's §2.5, protocol 4's `other_waited`): a step of another
//! author that waited behind its device's claim was let through at the claim's release. Taiga #1060.

use claudia_core::replication::{AllowAll, AuthorId, OpeningId, Primitive, Primitives, Replica, Step};
use claudia_server::host::{WindowCharId, WindowEvent, WindowId};

use super::device::{Device, Event, text_key, told};

const DOG: &str = "The quick brown fox jumps over the lazy dog";
const CARL: OpeningId = OpeningId::from_random(0xca11);

/// Carl's step that types `text` after `after`, made on a replica with every step Ben has and none of Ana's lock
/// entries: it had not seen her claim.
#[expect(clippy::panic, reason = "a helper of the tests")]
fn carls_step(ana: &Device, after: WindowCharId, text: &str) -> Step<Primitives> {
    let mut carl = Replica::new(CARL);
    for step in ana.ben.history().steps() {
        let Ok(_) = carl.receive(step.clone(), &AllowAll);
    }
    let WindowCharId::Real(after) = after else {
        panic!("a real id");
    };
    let typing = Primitives(vec![Primitive::Insert {
        sequence: text_key(),
        after: Some(after),
        text: text.to_owned(),
    }]);
    let Ok(step) = carl.make(AuthorId(3), ana.now, typing, &AllowAll) else {
        panic!("Carl's replica holds nothing");
    };
    step.clone()
}

/// The `OtherWaited` events among `events`, for `window`.
fn other_waited(events: &[Event], window: WindowId) -> Vec<WindowEvent> {
    told(events, window)
        .into_iter()
        .filter(|event| matches!(event, WindowEvent::OtherWaited { .. }))
        .collect()
}

#[test]
fn every_window_is_told_once_when_another_authors_step_waited_behind_the_claim_and_is_let_through() {
    let mut ana = Device::new("other-waited", &[DOG]);
    let (window, other) = (ana.attach(), ana.attach());
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let carls = carls_step(&ana, brown, " old");
    let events = ana.receive_step(&carls);
    assert_eq!(other_waited(&events, window), [], "it waits: not let through yet");
    let events = ana.tick(ana.now + 3);
    let told = WindowEvent::OtherWaited {
        step: carls.id,
        author_name: None,
    };
    assert_eq!(other_waited(&events, window), std::slice::from_ref(&told), "{events:?}");
    assert_eq!(
        other_waited(&events, other),
        [told],
        "every window of the winner's device"
    );
    assert_eq!(other_waited(&ana.tick(ana.now + 1), window), [], "told once");
}

#[test]
fn a_step_that_did_not_wait_is_not_told() {
    let mut ana = Device::new("other-did-not-wait", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let dog = ana.after("dog");
    let carls = carls_step(&ana, dog, "s");
    let mut events = ana.receive_step(&carls);
    events.extend(ana.tick(ana.now + 3));
    assert_eq!(other_waited(&events, window), [], "{events:?}");
}

/// The loser's result can reach the winner after the winner's release: it waited all the same, and is told.
#[test]
fn a_step_that_comes_after_the_release_of_the_claim_it_waited_behind_is_told() {
    let mut ana = Device::new("other-waited-late", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let carls = carls_step(&ana, brown, " old");
    let mut events = ana.tick(ana.now + 3);
    events.extend(ana.receive_step(&carls));
    let told = WindowEvent::OtherWaited {
        step: carls.id,
        author_name: None,
    };
    assert_eq!(other_waited(&events, window), [told], "{events:?}");
}
