//! Every id a step names is created by a step in its parents' past (Taiga #1115): three devices type, in lock
//! sessions too, undo and redo, type on the branch of a device apart, claim and release, and pass on parts of what
//! they have in any order, so that steps turn pending behind claims while a session holds their characters. Every
//! step made names only what its parents had seen or it inserts itself, every session ends, a step typed after a
//! visible character is never refused for naming what is not there, and once every claim is released and everyone
//! meets, every replica shows the same text. A step a device made on a step that a late claim then hid waits with it
//! (Taiga #1116), on every replica, at every point. A session moved onto a device apart's branch is not played: no public
//! call moves one yet (D3120, #1044); `session/tests.rs` makes one.
#![expect(
    clippy::expect_used,
    reason = "the property's helpers, where a store failure is the failure wanted"
)]

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, LockEntry, MakeError, OpeningId, Pending, Primitive, Primitives,
    Replica, Sequence, Session, Step,
};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;

const DEVICES: usize = 3;

fn body() -> Key {
    Key::of_document("body")
}

/// One thing a device does, or two devices do.
#[derive(Debug, Clone)]
enum Event {
    /// Types `text` after its visible character at `position` (at the head for 0), outside any session.
    Type {
        device: usize,
        position: usize,
        text: String,
    },
    /// Begins a session on `length` visible characters from `start`, unless one is live.
    Begin { device: usize, start: usize, length: usize },
    /// Deletes `backspaces` characters before the cursor of its live session, then types `text` there.
    Keys {
        device: usize,
        backspaces: usize,
        text: String,
    },
    /// Ends its live session.
    End { device: usize },
    /// Claims `length` visible characters from `start`.
    Claim { device: usize, start: usize, length: usize },
    /// Releases its oldest claim.
    Release { device: usize },
    /// `to` receives a part of what `from` has, steps and lock entries, in an order drawn from `seed`.
    Sync { from: usize, to: usize, seed: u64 },
    /// Undoes, or redoes, its last step on main.
    Undo { device: usize, redo: bool },
    /// Types `text` after its visible character at `position` on the branch from main's heads, as a device apart does
    /// (D3120), outside any session.
    Apart {
        device: usize,
        position: usize,
        text: String,
    },
}

fn event() -> impl Strategy<Value = Event> {
    let device = 0..DEVICES;
    prop_oneof![
        2 => (device.clone(), any::<usize>(), "[a-c]{1,2}")
            .prop_map(|(device, position, text)| Event::Type { device, position, text }),
        2 => (device.clone(), any::<usize>(), 1..6_usize)
            .prop_map(|(device, start, length)| Event::Begin { device, start, length }),
        3 => (device.clone(), 0..2_usize, "[x-z]{0,2}")
            .prop_map(|(device, backspaces, text)| Event::Keys { device, backspaces, text }),
        1 => device.clone().prop_map(|device| Event::End { device }),
        2 => (device.clone(), any::<usize>(), 1..5_usize)
            .prop_map(|(device, start, length)| Event::Claim { device, start, length }),
        1 => device.clone().prop_map(|device| Event::Release { device }),
        4 => (device.clone(), device.clone(), any::<u64>()).prop_map(|(from, to, seed)| Event::Sync { from, to, seed }),
        1 => (device.clone(), any::<bool>()).prop_map(|(device, redo)| Event::Undo { device, redo }),
        1 => (device, any::<usize>(), "[a-c]{1,2}")
            .prop_map(|(device, position, text)| Event::Apart { device, position, text }),
    ]
}

/// A device: its replica, its live session, and the claims it holds outside sessions.
struct Device {
    replica: Replica,
    session: Option<Session>,
    claims: Vec<Dot>,
    author: AuthorId,
}

/// Three devices of a document holding "hello world", typed on the first.
fn devices() -> Vec<Device> {
    let opening = |number: u64| OpeningId::from_random((0xd0_0000 + number).into());
    let mut first = Replica::new(opening(0));
    first
        .create(
            AuthorId(1),
            0,
            Primitives(vec![Primitive::Insert {
                sequence: body(),
                after: None,
                text: "hello world".to_owned(),
            }]),
            &AllowAll,
        )
        .expect("an empty replica creates a document");
    let creating = first.history().steps().to_vec();
    (0..DEVICES)
        .map(|number| {
            let replica = if number == 0 {
                first.clone()
            } else {
                let mut replica = Replica::new(opening(u64::try_from(number).unwrap_or_default()));
                for step in &creating {
                    replica.receive(step.clone(), &AllowAll).expect("the store keeps it");
                }
                replica
            };
            Device {
                replica,
                session: None,
                claims: Vec::new(),
                author: AuthorId(u64::try_from(number).unwrap_or_default() + 1),
            }
        })
        .collect()
}

fn visible(replica: &Replica) -> Vec<Dot> {
    let text = replica.content().text(&body());
    let length = text.map_or(0, claudia_core::replication::Sequence::len);
    (0..length).filter_map(|position| text?.id_at(position)).collect()
}

/// Whether every id `step` names, of a sequence, is inserted by `step` or by a step in its parents' past in `history`.
fn names_only_its_past(step: &Step<Primitives>, history: &[Step<Primitives>]) -> bool {
    let by_last: BTreeMap<Dot, &Step<Primitives>> = history.iter().map(|step| (step.last(), step)).collect();
    let mut past: BTreeSet<Dot> = BTreeSet::from([step.id]);
    let mut walking: Vec<Dot> = step.parents.clone();
    while let Some(parent) = walking.pop() {
        if let Some(seen) = by_last.get(&parent).filter(|seen| past.insert(seen.id)) {
            walking.extend(seen.parents.iter().copied());
        }
    }
    let created = |dot: Dot| {
        history.iter().chain(std::iter::once(step)).any(|maker| {
            past.contains(&maker.id)
                && maker.id.opening == dot.opening
                && (maker.id.counter..=maker.last().counter).contains(&dot.counter)
        })
    };
    let all = |ranges: &[DotRange]| {
        ranges.iter().all(|range| {
            (range.first..=range.last).all(|counter| {
                created(Dot {
                    opening: range.opening,
                    counter,
                })
            })
        })
    };
    step.payload.0.iter().all(|primitive| match primitive {
        Primitive::Insert { after, .. } | Primitive::InsertIds { after, .. } => after.is_none_or(created),
        Primitive::Delete { ranges, .. }
        | Primitive::DeleteIds { ranges, .. }
        | Primitive::Revive { ranges, .. }
        | Primitive::ReviveIds { ranges, .. } => all(ranges),
        Primitive::Set { .. } => true,
    })
}

/// The ids of the visible characters `start` to `start + length` of `replica`, as ranges.
fn stretch(replica: &Replica, start: usize, length: usize) -> Vec<DotRange> {
    let dots = visible(replica);
    let start = start % dots.len().max(1);
    dots.iter()
        .skip(start)
        .take(length)
        .map(|&dot| DotRange::of(dot))
        .collect()
}

/// Plays `event`, and returns the step it made, if any.
fn play(devices: &mut [Device], event: &Event) -> Option<Step<Primitives>> {
    match *event {
        Event::Type {
            device,
            position,
            ref text,
        } => type_text(&mut devices[device], position, text),
        Event::Begin { device, start, length } => {
            begin(&mut devices[device], start, length);
            None
        }
        Event::Keys {
            device,
            backspaces,
            ref text,
        } => {
            if let Some(session) = &mut devices[device].session {
                for _ in 0..backspaces {
                    session.backspace(1);
                }
                session.type_text(text, 1);
            }
            None
        }
        Event::End { device } => end(&mut devices[device]),
        Event::Claim { device, start, length } => {
            let device = &mut devices[device];
            let holds = stretch(&device.replica, start, length);
            if let Ok(claim) = device.replica.claim(device.author, 0, &Branch::Main, holds) {
                device.claims.push(claim.id);
            }
            None
        }
        Event::Release { device } => {
            let device = &mut devices[device];
            if !device.claims.is_empty() {
                let claim = device.claims.remove(0);
                device
                    .replica
                    .release(device.author, 0, claim)
                    .expect("it holds the claim");
            }
            None
        }
        Event::Sync { from, to, seed } => {
            sync(devices, from, to, seed);
            None
        }
        Event::Undo { device, redo } => reverse(&mut devices[device], redo),
        Event::Apart {
            device,
            position,
            ref text,
        } => {
            let device = &mut devices[device];
            let apart = Branch::From(device.replica.main().heads().clone());
            type_on(device, &apart, position, text)
        }
    }
}

/// Types `text` after the visible character at `position` of `device`, at the head for 0, outside any session.
fn type_text(device: &mut Device, position: usize, text: &str) -> Option<Step<Primitives>> {
    type_on(device, &Branch::Main, position, text)
}

/// Types `text` on `branch` after the visible character at `position` of main, which the branch holds. Refused only
/// for a part someone holds: never for a character not there, since it is visible.
fn type_on(device: &mut Device, branch: &Branch, position: usize, text: &str) -> Option<Step<Primitives>> {
    let dots = visible(&device.replica);
    let after = (position % (dots.len() + 1)).checked_sub(1).map(|at| dots[at]);
    let typed = Primitives(vec![Primitive::Insert {
        sequence: body(),
        after,
        text: text.to_owned(),
    }]);
    match device.replica.make_on(device.author, 0, branch, typed, &AllowAll) {
        Ok(step) => Some(step.clone()),
        Err(MakeError::Held { .. }) => None,
        Err(error) => unreachable!("a step after a visible character is made: {error:?}"),
    }
}

/// Undoes, or redoes, the last step of `device` on main, if it may.
fn reverse(device: &mut Device, redo: bool) -> Option<Step<Primitives>> {
    let reversed = if redo {
        device.replica.redo(device.author, 0, &Branch::Main, &AllowAll)
    } else {
        device.replica.undo(device.author, 0, &Branch::Main, &AllowAll)
    };
    reversed.ok().map(|undone| undone.step.clone())
}

/// Begins a session of `device` on `length` visible characters from `start`, unless one is live.
fn begin(device: &mut Device, start: usize, length: usize) {
    if device.session.is_none() {
        let start = start % (visible(&device.replica).len() + 1);
        device.session = device
            .replica
            .begin_session(device.author, 0, &Branch::Main, body(), start..start + length, length)
            .ok();
    }
}

/// `to` receives about two thirds of what `from` has, steps and lock entries, in an order drawn from `seed`.
fn sync(devices: &mut [Device], from: usize, to: usize, seed: u64) {
    let mut steps = devices[from].replica.history().steps().to_vec();
    let mut entries: Vec<LockEntry> = devices[from].replica.lock_entries().into_iter().cloned().collect();
    let mut order = seed | 1;
    let mut next = move || {
        order ^= order << 13;
        order ^= order >> 7;
        order ^= order << 17;
        order
    };
    steps.retain(|_| next() % 3 != 0);
    entries.retain(|_| next() % 3 != 0);
    steps.sort_by_key(|_| next());
    entries.sort_by_key(|_| next());
    let to = &mut devices[to].replica;
    for step in steps {
        to.receive(step, &AllowAll).expect("the store keeps it");
    }
    for entry in entries {
        to.receive_lock(entry, &AllowAll).expect("the store keeps it");
    }
}

/// Ends the live session of `device`, if any, and returns its result.
fn end(device: &mut Device) -> Option<Step<Primitives>> {
    let mut session = device.session.take()?;
    device
        .replica
        .end_session(&mut session, 2, &AllowAll)
        .expect("the store keeps it")
        .expect("a session on main ends: main keeps its heads")
        .step
}

/// Every device receives everything every other has, in order.
fn everyone_meets(devices: &mut [Device]) {
    for from in 0..devices.len() {
        let steps = devices[from].replica.history().steps().to_vec();
        let entries: Vec<LockEntry> = devices[from].replica.lock_entries().into_iter().cloned().collect();
        for to in (0..devices.len()).filter(|&to| to != from) {
            for step in &steps {
                devices[to]
                    .replica
                    .receive(step.clone(), &AllowAll)
                    .expect("the store keeps it");
            }
            for entry in &entries {
                devices[to]
                    .replica
                    .receive_lock(entry.clone(), &AllowAll)
                    .expect("the store keeps it");
            }
        }
    }
}

/// Every step of main made with a hidden step among its parents is hidden too, and no head is hidden (Taiga #1116):
/// no head has a hidden step in its past, so no step made on main counts as having seen what was never applied.
fn waits_with_what_it_was_made_on(device: &Device) -> Result<(), TestCaseError> {
    let replica = &device.replica;
    let history = replica.history();
    let Some(main) = history.creating_step() else {
        return Ok(());
    };
    let hidden: BTreeSet<Dot> = replica
        .main()
        .pending()
        .into_iter()
        .filter(|(_, pending)| matches!(pending, Pending::Hidden { .. }))
        .map(|(id, _)| id)
        .collect();
    let hidden_last: BTreeSet<Dot> = history
        .steps()
        .iter()
        .filter(|step| hidden.contains(&step.id))
        .map(Step::last)
        .collect();
    for step in history.steps() {
        let on_main = step.branch == main && !history.is_refused(step.id);
        if on_main && step.parents.iter().any(|parent| hidden_last.contains(parent)) {
            prop_assert!(
                hidden.contains(&step.id),
                "{:?} was made on a hidden step and shows",
                step.id
            );
        }
    }
    prop_assert!(
        replica.main().heads().is_disjoint(&hidden_last),
        "a hidden step is a head"
    );
    Ok(())
}

fn check(made: Option<Step<Primitives>>, device: &Device) -> Result<(), TestCaseError> {
    if let Some(step) = made {
        prop_assert!(
            names_only_its_past(&step, device.replica.history().steps()),
            "{:?} names an id outside its parents' past",
            step
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Steps never name what their parents had not seen, sessions' results included, and replicas end identical.
    #[test]
    fn every_id_a_step_names_is_created_in_its_parents_past(events in prop::collection::vec(event(), 0..40)) {
        let mut devices = devices();
        for event in &events {
            let made = play(&mut devices, event);
            let device = match *event {
                Event::Type { device, .. }
                | Event::End { device }
                | Event::Undo { device, .. }
                | Event::Apart { device, .. } => device,
                _ => 0,
            };
            check(made, &devices[device])?;
            for device in &devices {
                waits_with_what_it_was_made_on(device)?;
            }
        }
        for device in &mut devices {
            let made = end(device);
            check(made, device)?;
            for claim in std::mem::take(&mut device.claims) {
                device.replica.release(device.author, 0, claim).expect("it holds the claim");
            }
        }
        everyone_meets(&mut devices);
        everyone_meets(&mut devices);
        let shown = |device: &Device| device.replica.content().text(&body()).map(Sequence::text);
        for device in &devices[1..] {
            prop_assert_eq!(shown(device), shown(&devices[0]));
        }
    }
}
