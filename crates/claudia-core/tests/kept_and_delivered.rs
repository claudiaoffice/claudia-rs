//! Kept and delivered are two things (D3265): a step or lock entry is kept once the one before it in its opening is, whatever
//! else it follows, and delivered once that is here. The order of delivery follows from the order kept: a replica opened from
//! its store has delivered what it had delivered live, in the same order.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod document;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, LockEntry, LockKind, OpeningId, Primitive, Primitives, Received,
    Replica, Step,
};
use claudia_core::storage::{MemoryStore, SealedLock, SealedStep, Store};
use proptest::prelude::*;

const DEVICES: usize = 3;
const READER: OpeningId = OpeningId::from_random(0x9ead);

fn opening(device: usize) -> OpeningId {
    OpeningId::from_random((0xd0 + device as u64).into())
}

fn body() -> Key {
    Key::of_document("body")
}

/// Typing `text` at the start of the text, which every device can do whatever it has.
fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: body(),
        after: None,
        text: text.to_owned(),
    }])
}

/// What one of the devices does next.
#[derive(Debug, Clone)]
enum Act {
    Type(usize, String),
    Claim(usize),
    Release(usize),
    /// The first takes in all that the second has.
    Meet(usize, usize),
}

/// What came to the reader.
#[derive(Debug, Clone)]
enum Came {
    Step(Step<Primitives>),
    Lock(LockEntry),
}

fn act() -> impl Strategy<Value = Act> {
    let device = 0..DEVICES;
    prop_oneof![
        4 => (device.clone(), "[a-c]{1,3}").prop_map(|(device, text)| Act::Type(device, text)),
        2 => device.clone().prop_map(Act::Claim),
        2 => device.clone().prop_map(Act::Release),
        3 => (device.clone(), device).prop_map(|(to, from)| Act::Meet(to, from)),
    ]
}

fn everything(replica: &Replica) -> Vec<Came> {
    let steps = replica.history().steps().iter().cloned().map(Came::Step);
    steps
        .chain(replica.lock_entries().into_iter().cloned().map(Came::Lock))
        .collect()
}

fn take_in<S: Store>(replica: &mut Replica<S>, came: &Came) -> Received
where
    S::Error: std::fmt::Debug,
{
    match came {
        Came::Step(step) => replica.receive_as_it_came(step.clone(), SealedStep::seal(step), &AllowAll),
        Came::Lock(entry) => replica.receive_lock_as_it_came(entry.clone(), SealedLock::seal(entry), &AllowAll),
    }
    .expect("the store works")
}

/// Everything the devices made by `acts`, the document's creating step apart.
fn made(acts: &[Act]) -> Vec<Came> {
    let mut devices: Vec<Replica> = (0..DEVICES).map(|device| document::replica(opening(device))).collect();
    for act in acts {
        match act {
            Act::Type(device, text) => {
                // Refused where somebody else holds the place.
                let _ = devices[*device].make(AuthorId(*device as u64), 0, typing(text), &AllowAll);
            }
            Act::Claim(device) => {
                let author = AuthorId(*device as u64);
                let first = devices[*device].content().text(&body()).and_then(|text| text.id_at(0));
                if let Some(first) = first {
                    let holds = vec![DotRange::of(first)];
                    let _ = devices[*device].claim(author, 0, &Branch::Main, holds);
                }
            }
            Act::Release(device) => {
                // Also another's claim, as an owner may.
                if let Some(&claim) = devices[*device].unreleased_claims().first() {
                    let _ = devices[*device].release(AuthorId(*device as u64), 0, claim);
                }
            }
            Act::Meet(to, from) => {
                for came in everything(&devices[*from]) {
                    take_in(&mut devices[*to], &came);
                }
            }
        }
    }
    let mut together = document::replica(READER);
    for came in devices.iter().flat_map(everything) {
        take_in(&mut together, &came);
    }
    let creating = together.history().creating_step();
    everything(&together)
        .into_iter()
        .filter(|came| !matches!(came, Came::Step(step) if Some(step.id) == creating))
        .collect()
}

fn order<S: Store>(replica: &Replica<S>) -> Vec<Dot> {
    replica.history().steps().iter().map(|step| step.id).collect()
}

fn opened_again(replica: &Replica) -> Replica {
    Replica::open(READER, replica.store().clone(), &AllowAll).unwrap()
}

proptest! {
    #[test]
    fn what_came_in_any_order_is_kept_as_it_came_and_the_store_gives_the_order_of_delivery(
        (arrivals, opened) in prop::collection::vec(act(), 1..40)
            .prop_map(|acts| made(&acts))
            .prop_flat_map(|made| {
                let length = made.len();
                (Just(made).prop_shuffle(), prop::collection::vec(any::<bool>(), length))
            })
    ) {
        let mut live = document::replica(READER);
        let mut restarted = document::replica(READER);
        let mut kept = 0;
        for (came, open_again) in arrivals.iter().zip(opened) {
            let nothing_in_memory = live.keeper().waiting() == 0 && live.keeper().locks_waiting() == 0;
            let received = take_in(&mut live, came);
            kept += received.kept.len();
            // What waits for the one before it in its opening is in memory only: gone with a restart.
            if open_again && nothing_in_memory {
                restarted = opened_again(&restarted);
            }
            prop_assert_eq!(&take_in(&mut restarted, came), &received);
            let again = opened_again(&live);
            prop_assert_eq!(order(&again), order(&live));
            prop_assert_eq!(again.lock_entries(), live.lock_entries());
            prop_assert_eq!(again.keeper().steps(), live.keeper().steps());
            prop_assert_eq!(again.keeper().locks(), live.keeper().locks());
            prop_assert_eq!(again.history().buffered(), live.history().buffered());
            prop_assert_eq!(again.content(), live.content());
        }
        // Everything came: nothing waits, and all was kept once.
        prop_assert_eq!(kept, arrivals.len());
        prop_assert_eq!(live.history().buffered() + live.locks_buffered(), 0);
        prop_assert_eq!(live.history().version_vector(), live.keeper().steps());
        prop_assert_eq!(order(&restarted), order(&live));
        prop_assert_eq!(restarted.content(), live.content());
    }
}

/// Ana types, Ben has it and types after it: her step and his.
fn hers_then_his() -> (Step<Primitives>, Step<Primitives>) {
    let mut ana = document::replica(opening(0));
    let hers = ana.make(AuthorId(1), 0, typing("a"), &AllowAll).unwrap().clone();
    let mut ben = document::replica(opening(1));
    ben.receive(hers.clone(), &AllowAll).unwrap();
    let his = ben.make(AuthorId(2), 0, typing("b"), &AllowAll).unwrap().clone();
    (hers, his)
}

#[test]
fn a_step_is_kept_before_what_it_follows_is_here_and_its_bytes_stay_as_they_came() {
    let (hers, his) = hers_then_his();
    let mut reader = document::replica(READER);
    let sealed = SealedStep::seal(&his);
    let received = reader
        .receive_as_it_came(his.clone(), sealed.clone(), &AllowAll)
        .unwrap();
    assert_eq!((received.kept, received.delivered), (vec![his.id], vec![]));
    assert_eq!(reader.store().step(his.id), Ok(Some(sealed)));
    assert!(reader.keeper().steps().contains(his.id));
    assert!(!reader.history().version_vector().contains(his.id));
    assert!(reader.history().is_undelivered(his.id));
    assert!(!reader.history().is_undelivered(hers.id), "it is not here");
    assert!(reader.can_deliver(&hers));
    assert!(!reader.can_deliver(&his), "it is here, and what it follows is not");
    let received = take_in(&mut reader, &Came::Step(hers.clone()));
    assert_eq!(
        (received.kept, received.delivered),
        (vec![hers.id], vec![hers.id, his.id])
    );
}

#[test]
fn a_release_kept_before_its_claim_lets_it_go_once_both_are_here_also_when_opened_again() {
    let mut ana = document::replica(opening(0));
    let typed = ana.make(AuthorId(1), 0, typing("a"), &AllowAll).unwrap().clone();
    let claim = ana
        .claim(AuthorId(1), 0, &Branch::Main, vec![DotRange::of(typed.id)])
        .unwrap()
        .clone();
    let mut later = Replica::open(opening(1), ana.store().clone(), &AllowAll).unwrap();
    let release = later.release(AuthorId(1), 0, claim.id).unwrap().clone();
    let mut reader = document::replica(READER);
    for came in [Came::Step(typed), Came::Lock(release)] {
        take_in(&mut reader, &came);
    }
    let mut again = opened_again(&reader);
    for reader in [&mut reader, &mut again] {
        assert_eq!(reader.locks_buffered(), 1);
        take_in(reader, &Came::Lock(claim.clone()));
        assert_eq!(reader.unreleased_claims().len(), 0);
        assert_eq!(opened_again(reader).unreleased_claims().len(), 0);
    }
}

#[test]
fn what_somebody_else_made_in_ones_own_opening_does_not_take_the_id_of_the_next_step_or_claim() {
    let (_, his) = hers_then_his();
    let mut ben = document::replica(opening(1));
    assert_eq!(take_in(&mut ben, &Came::Step(his.clone())), Received::default());
    assert_eq!(ben.keeper().steps().last(opening(1)), 0);
    let claim = ben_claims(&his);
    assert_eq!(take_in(&mut ben, &Came::Lock(claim)), Received::default());
    assert_eq!(ben.keeper().locks().last(opening(1)), 0);
    let made = ben.make(AuthorId(2), 0, typing("c"), &AllowAll).unwrap().id;
    assert_eq!(made, his.id);
}

/// A claim of Ben's opening on what `his` step typed.
fn ben_claims(his: &Step<Primitives>) -> LockEntry {
    LockEntry {
        id: his.id,
        author: his.author,
        time: 0,
        parents: vec![his.id],
        lamport: 9,
        kind: LockKind::Claim {
            holds: vec![DotRange::of(his.id)],
        },
    }
}

#[test]
fn a_step_after_steps_that_never_come_waits_for_good_and_holds_up_only_its_own_opening() {
    let (hers, mut his) = hers_then_his();
    his.parents = vec![Dot {
        opening: OpeningId::from_random(0xfa15e),
        counter: 7,
    }];
    let mut store = MemoryStore::default();
    let Ok(()) = store.append(SealedStep::seal(&document::creating_step()));
    let mut reader = Replica::open(READER, store, &AllowAll).unwrap();
    take_in(&mut reader, &Came::Step(his));
    assert_eq!(take_in(&mut reader, &Came::Step(hers.clone())).delivered, [hers.id]);
    assert_eq!(reader.history().buffered(), 1);
    assert_eq!(opened_again(&reader).history().buffered(), 1);
}

#[test]
fn what_follows_a_step_or_claim_not_made_yet_here_is_passed_over() {
    let (_, his) = hers_then_his();
    let mut ana = document::replica(opening(0));
    let next = Dot {
        opening: opening(0),
        counter: 1,
    };
    let claim = LockEntry {
        parents: vec![next],
        ..ben_claims(&his)
    };
    let release = LockEntry {
        parents: ana.main().heads().iter().copied().collect(),
        kind: LockKind::Release { claim: next },
        ..ben_claims(&his)
    };
    assert_eq!(his.parents, [next]);
    for came in [Came::Step(his.clone()), Came::Lock(claim), Came::Lock(release)] {
        assert_eq!(take_in(&mut ana, &came), Received::default(), "{came:?}");
    }
    let made = ana.make(AuthorId(1), 0, typing("a"), &AllowAll).unwrap().id;
    assert_eq!(made, next);
    assert_eq!(take_in(&mut ana, &Came::Step(his.clone())).delivered, [his.id]);
}

/// A copy of this opening's own store may be behind, as when a test or a backup puts it back: what it lacks can come again.
#[test]
fn a_claim_of_ones_own_opening_that_can_be_delivered_at_once_is_taken_in() {
    let (hers, his) = hers_then_his();
    let mut ben = document::replica(opening(1));
    for step in [&hers, &his] {
        take_in(&mut ben, &Came::Step(step.clone()));
    }
    let claim = ben_claims(&his);
    let received = take_in(&mut ben, &Came::Lock(claim.clone()));
    assert_eq!(received.locks_delivered, [claim.id]);
    let mut waits = ben_claims(&his);
    waits.id.counter = 2;
    waits.parents = vec![Dot {
        opening: OpeningId::from_random(0xfa15e),
        counter: 7,
    }];
    assert_eq!(take_in(&mut ben, &Came::Lock(waits)), Received::default());
    assert_eq!(ben.keeper().locks().last(opening(1)), 1);
}

#[test]
fn the_keeper_knows_how_far_it_had_the_steps_when_fewer_were_kept_also_when_opened_again() {
    let (hers, his) = hers_then_his();
    let mut reader = document::replica(READER);
    let mut had = vec![reader.keeper().steps().clone()];
    for step in [&his, &hers] {
        take_in(&mut reader, &Came::Step(step.clone()));
        had.push(reader.keeper().steps().clone());
    }
    for keeper in [reader.keeper(), opened_again(&reader).keeper()] {
        assert_eq!(keeper.number_kept(), 3);
        assert_eq!(keeper.first_step(), Some(document::creating_step().id));
        for (more, steps) in had.iter().enumerate() {
            assert_eq!(keeper.number_kept_at(steps), more + 1);
            assert_eq!(&keeper.steps_when(more + 1), steps);
        }
        assert_eq!(keeper.steps_when(0).lasts().count(), 0);
        assert_eq!(&keeper.steps_when(9), reader.keeper().steps(), "all there are");
        assert_eq!(keeper.last_step(), Some(hers.id));
    }
}
