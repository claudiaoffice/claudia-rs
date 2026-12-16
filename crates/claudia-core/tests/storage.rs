//! A replica and its store (D3035, D3050): every step is stored before it is delivered, a store failure means the
//! step did not happen, and opening a replica from its store replays it to the identical state.

use std::cell::Cell;

use claudia_core::replication::{
    AllowAll, AuthorId, DeviceId, Dot, Key, OpenError, Primitive, Primitives, ReceiveError, Replica, Rights, Sequence,
    Step,
};
use claudia_core::storage::{BlobAddress, MemoryStore, SealedStep, Store, UnsealError};
use proptest::prelude::*;

const ANA: DeviceId = DeviceId::from_random(0xa11a);
const BEN: DeviceId = DeviceId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);

/// A store failure, injected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Failed;

impl std::fmt::Display for Failed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the disk is full")
    }
}

impl std::error::Error for Failed {}

/// A store in memory whose appends fail once `succeeding` more have worked; `None` never fails.
#[derive(Debug, Default)]
struct Flaky {
    inner: MemoryStore,
    succeeding: Cell<Option<u32>>,
}

impl Flaky {
    fn fail_after(&self, appends: u32) {
        self.succeeding.set(Some(appends));
    }

    fn work(&self) {
        self.succeeding.set(None);
    }

    fn is_failing(&self) -> bool {
        self.succeeding.get() == Some(0)
    }
}

impl Store for Flaky {
    type Error = Failed;

    fn append(&mut self, step: SealedStep) -> Result<(), Failed> {
        match self.succeeding.get() {
            Some(0) => return Err(Failed),
            Some(left) => self.succeeding.set(Some(left - 1)),
            None => {}
        }
        let Ok(()) = self.inner.append(step);
        Ok(())
    }

    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Failed> {
        let Ok(step) = self.inner.step(id);
        Ok(step)
    }

    fn missing_from(
        &self,
        version_vector: &claudia_core::replication::VersionVector,
    ) -> Result<Vec<SealedStep>, Failed> {
        if self.is_failing() {
            return Err(Failed);
        }
        let Ok(steps) = self.inner.missing_from(version_vector);
        Ok(steps)
    }

    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Failed> {
        let Ok(()) = self.inner.put_blob(address, bytes);
        Ok(())
    }

    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Failed> {
        let Ok(blob) = self.inner.blob(address);
        Ok(blob)
    }
}

fn text() -> Key {
    Key::of_document("text")
}

fn typing(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: self::text(),
        after,
        text: text.to_owned(),
    }])
}

fn words(replica: &Replica<impl Store>) -> String {
    replica.content().text(&text()).map_or_else(String::new, Sequence::text)
}

fn dot(device: DeviceId, counter: u64) -> Dot {
    Dot { device, counter }
}

/// Three steps Ana made, typing "abc" a letter at a time.
fn abc() -> Vec<Step<Primitives>> {
    let mut ana = Replica::new(ANA);
    let mut after = None;
    for letter in ["a", "b", "c"] {
        let Ok(step) = ana.make(AUTHOR, 0, typing(after, letter), &AllowAll);
        after = Some(step.id);
    }
    ana.history().steps().to_vec()
}

#[test]
fn a_replica_opened_from_its_store_is_the_one_that_was_stored() {
    let mut ben = Replica::open(BEN, MemoryStore::default(), &AllowAll).unwrap();
    for step in abc() {
        ben.receive(step, &AllowAll).unwrap();
    }
    ben.make(AUTHOR, 0, typing(Some(dot(ANA, 3)), "!"), &AllowAll).unwrap();
    let mut opened = Replica::open(BEN, ben.store().clone(), &AllowAll).unwrap();
    assert_eq!(words(&opened), "abc!");
    assert_eq!(opened.content(), ben.content());
    assert_eq!(opened.history().steps(), ben.history().steps());
    assert_eq!(opened.history().heads(), ben.history().heads());
    let next = opened.make(AUTHOR, 0, Primitives::default(), &AllowAll).unwrap();
    assert_eq!(next.id, dot(BEN, 2), "the device goes on after its own stored steps");
}

/// Refuses every step of Ben's.
struct RefuseBen;

impl Rights<Primitives> for RefuseBen {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.id.device != BEN
    }
}

#[test]
fn a_refused_step_is_stored_and_refused_again_when_opened() {
    let mut ben = Replica::new(BEN);
    let Ok(refused) = ben.make(AUTHOR, 0, typing(None, "no"), &RefuseBen);
    let refused = refused.id;
    let opened = Replica::open(BEN, ben.store().clone(), &RefuseBen).unwrap();
    assert!(opened.history().is_refused(refused));
    assert_eq!(words(&opened), "");
}

#[test]
fn a_step_whose_store_failed_did_not_happen() {
    let mut ana = Replica::open(ANA, Flaky::default(), &AllowAll).unwrap();
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    ana.store().fail_after(0);
    assert_eq!(ana.make(AUTHOR, 0, typing(None, "b"), &AllowAll).unwrap_err(), Failed);
    assert_eq!(words(&ana), "a");
    assert_eq!(ana.history().steps().len(), 1);
    assert!(!ana.history().version_vector().contains(dot(ANA, 2)));
    ana.store().work();
    let next = ana.make(AUTHOR, 0, typing(None, "c"), &AllowAll).unwrap();
    assert_eq!(next.id, dot(ANA, 2), "the counter of the failed step is taken again");
    let opened = Replica::open(ANA, ana.store().inner.clone(), &AllowAll).unwrap();
    assert_eq!(opened.content(), ana.content());
}

#[test]
fn a_received_step_whose_store_failed_waits_and_those_before_it_stay() {
    let [a, b, c] = <[Step<Primitives>; 3]>::try_from(abc()).unwrap();
    let mut ben = Replica::open(BEN, Flaky::default(), &AllowAll).unwrap();
    ben.receive(c, &AllowAll).unwrap();
    ben.receive(b.clone(), &AllowAll).unwrap();
    // Storing "a" works, storing "b" fails: "a" is delivered, "b" and "c" wait.
    ben.store().fail_after(1);
    let error = ben.receive(a, &AllowAll).unwrap_err();
    assert_eq!(
        error,
        ReceiveError {
            delivered: vec![dot(ANA, 1)],
            error: Failed
        }
    );
    assert!(error.to_string().contains("the disk is full"));
    assert_eq!(words(&ben), "a");
    assert_eq!(ben.history().buffered(), 2);
    // Once the store works again, the next step received, here "b" a second time, frees them.
    ben.store().work();
    assert_eq!(ben.receive(b, &AllowAll), Ok(vec![dot(ANA, 2), dot(ANA, 3)]));
    assert_eq!(words(&ben), "abc");
    let opened = Replica::open(BEN, ben.store().inner.clone(), &AllowAll).unwrap();
    assert_eq!(opened.content(), ben.content());
}

#[test]
fn opening_names_the_step_that_cannot_be_unsealed() {
    let mut store = MemoryStore::default();
    let mut sealed = SealedStep::seal(&abc()[0]);
    sealed.bytes[0] = 9;
    let Ok(()) = store.append(sealed);
    let error = Replica::open(ANA, store, &AllowAll).unwrap_err();
    assert_eq!(
        error,
        OpenError::Unseal {
            step: dot(ANA, 1),
            error: UnsealError::NewerFormat { found: 9 }
        }
    );
    assert!(error.to_string().contains("could not be unsealed"));
}

#[test]
fn opening_names_the_step_that_cannot_be_replayed() {
    let mut store = MemoryStore::default();
    for step in abc().iter().rev() {
        let Ok(()) = store.append(SealedStep::seal(step));
    }
    let error = Replica::open(ANA, store, &AllowAll).unwrap_err();
    assert_eq!(
        error,
        OpenError::Replay(claudia_core::replication::ReplayError { step: dot(ANA, 3) })
    );
    assert!(error.to_string().contains("could not be replayed"));
}

#[test]
fn opening_fails_when_the_store_does() {
    let store = Flaky::default();
    store.fail_after(0);
    let error = Replica::open(ANA, store, &AllowAll).unwrap_err();
    assert_eq!(error, OpenError::Store(Failed));
    assert!(error.to_string().contains("the disk is full"));
}

#[test]
fn a_replica_keeps_blobs_in_its_store() {
    let mut ana = Replica::new(ANA);
    let address = BlobAddress([1; 32]);
    let Ok(()) = ana.put_blob(address, b"picture");
    assert_eq!(ana.store().blob(&address), Ok(Some(b"picture".to_vec())));
    assert_eq!(ana.store().step(dot(ANA, 1)), Ok(None));
}

/// One thing a device does: type a letter after a character it has, or take in what another device has.
#[derive(Debug, Clone)]
enum Event {
    Type { device: usize, after: usize },
    Meet { from: usize, to: usize },
}

fn events() -> impl Strategy<Value = Vec<Event>> {
    let event = prop_oneof![
        (0..3_usize, any::<usize>()).prop_map(|(device, after)| Event::Type { device, after }),
        (0..3_usize, 0..3_usize).prop_map(|(from, to)| Event::Meet { from, to }),
    ];
    proptest::collection::vec(event, 1..60)
}

proptest! {
    /// Replaying the history gives the identical state (core.md, "Log and replay"): three replicas type and meet at
    /// random, and each, opened from its store, has the same content, steps, heads and version vector.
    #[test]
    fn every_replica_opened_from_its_store_is_identical(events in events()) {
        let devices = [ANA, BEN, DeviceId::from_random(0xce11)];
        let mut replicas = devices.map(Replica::new);
        for event in events {
            match event {
                Event::Type { device, after } => {
                    let dots: Vec<Dot> = replicas[device].history().steps().iter().map(|step| step.id).collect();
                    let after = (!dots.is_empty()).then(|| dots[after % dots.len()]);
                    let Ok(_) = replicas[device].make(AUTHOR, 0, typing(after, "x"), &AllowAll);
                }
                Event::Meet { from, to } => {
                    for step in replicas[from].history().steps().to_vec() {
                        let Ok(_) = replicas[to].receive(step, &AllowAll);
                    }
                }
            }
        }
        for (replica, device) in replicas.iter().zip(devices) {
            let opened = Replica::open(device, replica.store().clone(), &AllowAll).unwrap();
            prop_assert_eq!(opened.content(), replica.content());
            prop_assert_eq!(opened.history().steps(), replica.history().steps());
            prop_assert_eq!(opened.history().heads(), replica.history().heads());
            prop_assert_eq!(opened.history().version_vector(), replica.history().version_vector());
        }
    }
}
