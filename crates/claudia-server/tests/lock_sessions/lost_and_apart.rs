//! The session ends at once when the device learns its claim lost to another device's (D3062, D3120, "A lost lock"),
//! and when the device goes apart, its result then on the offline branch and its claim released on main (D3120,
//! "Apart").

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, DotRange, LockEntry, LockKind, OpeningId, PARAGRAPH_BREAK, Replica,
};
use claudia_server::host::{EditRefusal, Holder, MadeHere, TextEdit, WindowCharId, WindowEvent};

use super::device::{Device, Event, locks, text_key, told};

pub(super) const DOG: &str = "The quick brown fox jumps over the lazy dog";
pub(super) const CARL: OpeningId = OpeningId::from_random(0xca11);

/// Carl's replica, with every step Ben has.
fn carl(ana: &Device) -> Replica {
    let mut carl = Replica::new(CARL);
    for step in ana.ben.history().steps() {
        let Ok(_) = carl.receive(step.clone(), &AllowAll);
    }
    carl
}

/// The dots of the word `word` of Ben's text.
#[expect(clippy::panic, reason = "a helper of the tests")]
fn word(ana: &Device, word: &str) -> Vec<DotRange> {
    let WindowCharId::Real(last) = ana.after(word) else {
        panic!("a real id");
    };
    let length = u64::try_from(word.chars().count()).unwrap_or(1);
    vec![DotRange {
        opening: last.opening,
        first: last.counter + 1 - length,
        last: last.counter,
    }]
}

/// Carl's claim on `holds`, made without his having seen any lock entry of Ana's.
#[expect(clippy::expect_used, reason = "a helper of the tests")]
fn claim(carl: &mut Replica, now: u64, holds: Vec<DotRange>) -> LockEntry {
    carl.claim(AuthorId(3), now, &Branch::Main, holds)
        .expect("nothing holds it at Carl's")
        .clone()
}

/// Carl's claim on "brown", whose stamp is smaller than one Ana makes after a claim and a release of her own.
pub(super) fn carl_claims_brown(ana: &Device) -> LockEntry {
    let holds = word(ana, "brown");
    claim(&mut carl(ana), ana.now, holds)
}

#[test]
fn a_session_whose_claim_lost_ends_at_once_and_its_result_waits() {
    let mut ana = Device::new("lost", &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "s");
    ana.tick(110);
    let carls = carl_claims_brown(&ana);
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let events = ana.receive_lock(&carls);
    let told = told(&events, window);
    let [WindowEvent::Named { session: 2, .. }, WindowEvent::Waiting { step }] = told.as_slice() else {
        panic!("named, then waiting: {told:?}");
    };
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Made(MadeHere::Step(made)) if made.id == *step)),
        "the result is made all the same"
    );
    assert_eq!(
        ana.deadline(),
        Some(120),
        "the session ended: only the words Carl holds wait, for his claim's longest time (D3176)"
    );
    let edit = TextEdit {
        after: Some(brown),
        remove: None,
        text: "x".to_owned(),
    };
    assert_eq!(
        ana.edit(window, edit).0,
        Err(EditRefusal::Locked {
            holder: Holder::Person {
                opening: CARL,
                name: None
            }
        }),
        "a letter typed there is refused"
    );
}

/// The late claim (D3012): Ana's result waits behind Carl's claim, which beat hers, and once Carl releases it, the
/// result is let through, and her window is told so (protocol 4's `released`).
#[test]
fn a_result_that_waited_is_told_released_when_the_claim_it_waited_behind_ends() {
    let mut ana = Device::new("released", &[DOG]);
    let (window, other) = (ana.attach(), ana.attach());
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "s");
    ana.tick(110);
    let mut carl = carl(&ana);
    let holds = word(&ana, "brown");
    let carls = claim(&mut carl, ana.now, holds);
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let Some(WindowEvent::Waiting { step }) = told(&ana.receive_lock(&carls), window).pop() else {
        panic!("the result waits");
    };
    assert!(ana.tick(111).is_empty(), "nothing is let through while Carl holds");
    let release = carl.release(AuthorId(3), ana.now, carls.id).unwrap().clone();
    let events = ana.receive_lock(&release);
    assert!(
        told(&events, window).contains(&WindowEvent::Released { step }),
        "{events:?}"
    );
    assert!(
        !told(&events, other).contains(&WindowEvent::Released { step }),
        "only the window that typed it is told"
    );
    assert!(
        !told(&ana.tick(112), window).contains(&WindowEvent::Released { step }),
        "told once"
    );
}

/// A release stamped later than the result that waited lets it through all the same: the result is then made after the
/// release (`Pending::After`), not hidden behind the claim any more.
#[test]
fn a_result_is_told_released_when_the_release_is_stamped_after_it() {
    let mut ana = Device::new("released-later", &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "s");
    ana.tick(110);
    let mut carl = carl(&ana);
    let holds = word(&ana, "brown");
    let carls = claim(&mut carl, ana.now, holds);
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let Some(WindowEvent::Waiting { step }) = told(&ana.receive_lock(&carls), window).pop() else {
        panic!("the result waits");
    };
    let lazy = claim(&mut carl, ana.now, word(&ana, "lazy"));
    let lazy_released = carl.release(AuthorId(3), ana.now, lazy.id).unwrap().clone();
    ana.receive_lock(&lazy);
    ana.receive_lock(&lazy_released);
    let release = carl.release(AuthorId(3), ana.now, carls.id).unwrap().clone();
    let events = ana.receive_lock(&release);
    assert!(
        told(&events, window).contains(&WindowEvent::Released { step }),
        "{events:?}"
    );
}

/// A result waiting on main is not let through by the device going apart: the offline branch shows it, but on main it
/// still waits behind Carl's claim.
#[test]
fn going_apart_lets_no_result_through_on_main() {
    let mut ana = Device::new("released-apart", &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "s");
    ana.tick(110);
    let carls = carl_claims_brown(&ana);
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let waits = told(&ana.receive_lock(&carls), window);
    assert!(matches!(waits.last(), Some(WindowEvent::Waiting { .. })), "{waits:?}");
    let events = ana.device_apart();
    assert!(
        !told(&events, window)
            .iter()
            .any(|event| matches!(event, WindowEvent::Released { .. })),
        "{events:?}"
    );
}

/// A window that left is told nothing when its result is let through.
#[test]
fn a_result_let_through_after_its_window_left_is_told_to_nobody() {
    let mut ana = Device::new("released-gone", &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "s");
    ana.tick(110);
    let mut carl = carl(&ana);
    let holds = word(&ana, "brown");
    let carls = claim(&mut carl, ana.now, holds);
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let waits = told(&ana.receive_lock(&carls), window);
    assert!(matches!(waits.last(), Some(WindowEvent::Waiting { .. })), "{waits:?}");
    ana.detach(window);
    let release = carl.release(AuthorId(3), ana.now, carls.id).unwrap().clone();
    assert_eq!(told(&ana.receive_lock(&release), window), []);
}

/// Carl's claim follows a step of his that Ana's device has not yet: it waits, and once the step comes, it is delivered,
/// and the session whose claim it beats ends.
#[test]
fn a_claim_delivered_by_a_step_that_came_after_it_ends_the_session_it_beats() {
    let mut ana = Device::new("lost-later", &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "s");
    ana.tick(110);
    let mut carl = carl(&ana);
    let WindowCharId::Real(s) = ana.after("dogs") else {
        panic!("a real id");
    };
    let insert = claudia_core::replication::Primitives(vec![claudia_core::replication::Primitive::Insert {
        sequence: text_key(),
        after: Some(s),
        text: "!".to_owned(),
    }]);
    let Ok(step) = carl.make(AuthorId(3), ana.now, insert, &AllowAll).cloned() else {
        panic!("nothing holds it");
    };
    let carls = claim(&mut carl, ana.now, word(&ana, "brown"));
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    assert_eq!(
        told(&ana.receive_lock(&carls), window),
        [],
        "the claim waits for Carl's step"
    );
    let events = ana.receive_step(&step);
    assert!(
        matches!(
            told(&events, window).as_slice(),
            [WindowEvent::Named { session: 2, .. }, WindowEvent::Waiting { .. }]
        ),
        "{events:?}"
    );
}

/// A session whose claim lost after Ctrl-Z undid all it typed ends with no result: nothing waits.
#[test]
fn a_lost_session_with_nothing_left_in_it_ends_and_nothing_waits() {
    let mut ana = Device::new("lost-undone", &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "s");
    ana.tick(110);
    let carls = carl_claims_brown(&ana);
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    ana.undo(window);
    assert!(ana.deadline().is_some(), "the session is live, with nothing in it");
    let events = ana.receive_lock(&carls);
    let told = told(&events, window);
    assert!(
        !told.iter().any(|event| matches!(event, WindowEvent::Waiting { .. })),
        "{told:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Made(MadeHere::Step(_)))),
        "no result: {events:?}"
    );
    assert_eq!(
        ana.deadline(),
        Some(120),
        "the session ended: only the words Carl holds wait, for his claim's longest time (D3176)"
    );
}

/// Carl claims "brown" after a claim and a release of his own, so his stamp is larger than Ana's first claim: it
/// loses, and her session goes on.
#[test]
fn a_claim_that_loses_to_the_live_sessions_ends_nothing() {
    let mut ana = Device::new("won", &[DOG]);
    let window = ana.attach();
    let mut carl = carl(&ana);
    let lazy = claim(&mut carl, ana.now, word(&ana, "lazy"));
    let Ok(release) = carl.release(AuthorId(3), ana.now, lazy.id).cloned() else {
        panic!("the claim is held");
    };
    let brown = claim(&mut carl, ana.now, word(&ana, "brown"));
    let after = ana.after("brown");
    ana.type_after(window, Some(after), " red");
    for entry in [lazy, release, brown] {
        let events = ana.receive_lock(&entry);
        assert!(told(&events, window).is_empty(), "nothing ends");
    }
    assert_eq!(ana.deadline(), Some(102), "the session goes on");
}

#[test]
fn going_apart_ends_the_session_on_the_offline_branch_and_later_sessions_claim_nothing() {
    let mut ana = Device::new("apart", &[DOG]);
    let window = ana.attach();
    let brown = ana.after("brown");
    let caret = ana.type_after(window, Some(brown), " red");
    let events = ana.device_apart();
    assert!(matches!(
        told(&events, window).as_slice(),
        [
            WindowEvent::Named { session: 1, .. },
            WindowEvent::Connected {
                connected: false,
                apart: true
            }
        ]
    ));
    assert!(matches!(locks(&events).as_slice(), [release] if matches!(release.kind, LockKind::Release { .. })));
    let Some(Event::Made(MadeHere::Step(result))) = events
        .iter()
        .find(|event| matches!(event, Event::Made(MadeHere::Step(_))))
    else {
        panic!("the result is made");
    };
    let offline = Branch::Id(result.id);
    assert_eq!(ana.ben_text(), DOG, "main keeps what it had");
    assert!(ana.ben_claims().is_empty(), "released on main");
    // The window renames " red" and types on: on the offline branch, with no claim.
    let first = result.id;
    assert!(caret.is_some());
    let red = WindowCharId::Real(claudia_core::replication::Dot {
        counter: first.counter + 3,
        ..first
    });
    let edit = TextEdit {
        after: Some(red),
        remove: None,
        text: "!".to_owned(),
    };
    let (done, events) = ana.edit(window, edit);
    assert!(done.is_ok(), "{done:?}");
    assert!(locks(&events).is_empty(), "a session while apart claims nothing");
    let events = ana.tick(200);
    assert!(locks(&events).is_empty(), "and releases nothing");
    let shown = ana
        .ben
        .branch(&offline)
        .content()
        .text(&text_key())
        .map_or_else(String::new, |text| text.text().replace(PARAGRAPH_BREAK, ""));
    assert_eq!(
        shown, "The quick brown red! fox jumps over the lazy dog",
        "both on one offline branch"
    );
}

/// The result of a lost claim is pending on main, no head of it: going apart, H takes its last dot with main's heads,
/// and nothing else of Ana's, so that the offline branch shows her words (D3120).
#[test]
fn the_offline_branch_starts_from_mains_heads_and_anas_own_pending_steps() {
    let mut ana = Device::new("apart-pending", &[DOG]);
    let window = ana.attach();
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "s");
    ana.tick(110);
    let dogs = ana.after("dogs");
    ana.type_after(window, Some(dogs), "t");
    ana.tick(120);
    let carls = carl_claims_brown(&ana);
    let brown = ana.after("brown");
    ana.type_after(window, Some(brown), " red");
    let events = ana.receive_lock(&carls);
    let Some(WindowEvent::Waiting { step: pending }) = told(&events, window).pop() else {
        panic!("the result waits: {events:?}");
    };
    let red = claudia_core::replication::Dot {
        counter: pending.counter + 3,
        ..pending
    };
    ana.device_apart();
    let quick = ana.after("quick");
    ana.type_after(window, Some(quick), "!");
    let events = ana.tick(200);
    let Some(Event::Made(MadeHere::Step(first))) = events
        .iter()
        .find(|event| matches!(event, Event::Made(MadeHere::Step(_))))
    else {
        panic!("the session's result starts the offline branch");
    };
    assert_eq!(
        first.parents,
        [red],
        "after Ana's pending result, which follows main's heads"
    );
}

/// The device is told it is apart a second time: nothing changes, and typing goes on on the offline branch it is on.
#[test]
fn going_apart_twice_changes_nothing_the_second_time() {
    let mut ana = Device::new("apart-twice", &[DOG]);
    let window = ana.attach();
    ana.device_apart();
    let dog = ana.after("dog");
    ana.type_after(window, Some(dog), "!");
    let events = ana.tick(110);
    let Some(Event::Made(MadeHere::Step(first))) = events
        .iter()
        .find(|event| matches!(event, Event::Made(MadeHere::Step(_))))
    else {
        panic!("the session's result starts the offline branch");
    };
    let first = first.clone();
    assert_eq!(ana.device_apart(), [], "already apart");
    let quick = ana.after("quick");
    ana.type_after(window, Some(quick), "?");
    let events = ana.tick(120);
    let Some(Event::Made(MadeHere::Step(second))) = events
        .iter()
        .find(|event| matches!(event, Event::Made(MadeHere::Step(_))))
    else {
        panic!("the session's result goes on the offline branch");
    };
    assert_eq!(
        second.parents,
        [first.last()],
        "after the first offline step, on the same branch"
    );
}

/// Ana's document host, with a window whose live session reaches its longest time at 3 s, its claim beating Carl's
/// claim on "brown", which came after it with a greater stamp (D3062); and the window and its caret.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a panic is the failure wanted"
)]
fn at_the_longest_time_with_carls_claim_beaten(
    scratch: &crate::common::Scratch,
) -> (
    claudia_server::host::DocumentHost<crate::failing_store::FailingStore>,
    claudia_server::host::WindowId,
    Option<WindowCharId>,
) {
    use super::device::token;
    use super::failing::{CARL, ana, at, character, typing};
    use claudia_core::replication::Primitives;
    use claudia_core::storage::SealedStep;

    let (mut host, mut carl, text) = ana(scratch, crate::failing_store::FailingStore::default());
    let window = host.attach(at(0)).unwrap().0.window;
    let caret = host
        .replace_text(window, token(), typing(Some(character(text, 4)), "X"), at(0))
        .0
        .unwrap()
        .caret;
    // Carl's clock runs ahead with steps of his own, so that his claim on "brown" has a greater stamp than Ana's, which
    // beats it while it lasts (D3062).
    for _ in 0..4 {
        let step = carl
            .make(AuthorId(7), 0, Primitives::default(), &AllowAll)
            .unwrap()
            .clone();
        assert!(host.receive(None, &SealedStep::seal(&step), at(1)).is_ok());
    }
    let brown = DotRange {
        opening: CARL,
        first: text.counter,
        last: text.counter + 4,
    };
    let carls = carl.claim(AuthorId(7), 1, &Branch::Main, vec![brown]).unwrap().clone();
    assert_eq!(host.receive_lock(&carls, at(1)).windows, [], "Ana's claim beats Carl's");
    let caret = host
        .replace_text(window, token(), typing(caret, "Y"), at(1))
        .0
        .unwrap()
        .caret;
    let caret = host
        .replace_text(window, token(), typing(caret, "Z"), at(2))
        .0
        .unwrap()
        .caret;
    assert_eq!(
        host.deadline(),
        Some(at(3)),
        "the longest time comes before the idle time"
    );

    (host, window, caret)
}

/// D3094, D3102: a session handed over at the longest time inside a `look` makes a new claim, which is born lost when
/// another device's claim, which the old one beat, covers what it claims. The new session ends in the output of that
/// same `look`, its window told `named`, and its claim released; it does not run on until the next tick.
#[test]
fn a_claim_handed_over_in_a_look_that_is_born_lost_ends_its_session_in_that_look() {
    use super::failing::at;

    let scratch = crate::common::Scratch::new("born-lost-in-a-look");
    let (mut host, window, caret) = at_the_longest_time_with_carls_claim_beaten(&scratch);

    let looked = host.look(window, caret, at(3));

    let named: Vec<u64> = looked
        .windows
        .iter()
        .filter_map(|(to, event)| match event {
            WindowEvent::Named { session, .. } if *to == window => Some(*session),
            _ => None,
        })
        .collect();
    assert_eq!(
        named,
        [1, 2],
        "the session handed over, then the one it began, ended: {looked:?}"
    );
    let kinds: Vec<&LockKind> = looked
        .made
        .iter()
        .filter_map(|made| match made {
            MadeHere::Lock(entry) => Some(&entry.kind),
            MadeHere::Step(_) => None,
        })
        .collect();
    assert!(
        matches!(
            kinds.as_slice(),
            [
                LockKind::Claim { .. },
                LockKind::Release { .. },
                LockKind::Release { .. }
            ]
        ),
        "the new claim, the old one's release, then the new one's: {kinds:?}"
    );
    assert_eq!(host.deadline(), None, "no session runs on until the next tick");
}
