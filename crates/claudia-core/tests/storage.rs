//! A replica and its store (D3035, D3050): every step is stored before it is delivered, a store failure means the
//! step did not happen, and opening a replica from its store replays it to the identical state (also checked for
//! every replica of the convergence harness, `tests/convergence`).

mod document;

use std::cell::Cell;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, Key, MakeError, OpenError, OpeningId, Primitive, Primitives, ReceiveError,
    RecoverError, Replica, Rights, Sequence, Step, UndoError,
};
use claudia_core::storage::{BlobAddress, MemoryStore, SealedLock, SealedStep, Store, UnsealError};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
/// Ana's replica opened again after a crash, and again after a second one: each opening has an id of its own (D3074).
const SECOND: OpeningId = OpeningId::from_random(0xa12a);
const THIRD: OpeningId = OpeningId::from_random(0xa13a);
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
        self.write()?;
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

    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Failed> {
        self.write()?;
        let Ok(()) = self.inner.append_lock(entry);
        Ok(())
    }

    fn locks(&self) -> Result<Vec<SealedLock>, Failed> {
        let Ok(locks) = self.inner.locks();
        Ok(locks)
    }

    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Failed> {
        self.write()?;
        let Ok(()) = self.inner.prune_locks(pruned, floor);
        Ok(())
    }

    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Failed> {
        let Ok(floor) = self.inner.lock_floor();
        Ok(floor)
    }

    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Failed> {
        self.write()?;
        let Ok(()) = self.inner.save_session(sealed);
        Ok(())
    }

    fn session(&self) -> Result<Option<Vec<u8>>, Failed> {
        let Ok(sealed) = self.inner.session();
        Ok(sealed)
    }

    fn clear_session(&mut self) -> Result<(), Failed> {
        self.write()?;
        let Ok(()) = self.inner.clear_session();
        Ok(())
    }
}

impl Flaky {
    /// Counts a write: fails once the writes that succeed are used up.
    fn write(&self) -> Result<(), Failed> {
        match self.succeeding.get() {
            Some(0) => return Err(Failed),
            Some(left) => self.succeeding.set(Some(left - 1)),
            None => {}
        }
        Ok(())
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

fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

/// Three steps Ana made, typing "abc" a letter at a time, after the creating step.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn abc() -> Vec<Step<Primitives>> {
    let mut ana = document::replica(ANA);
    let mut after = None;
    for letter in ["a", "b", "c"] {
        let step = ana
            .make(AUTHOR, 0, typing(after, letter), &AllowAll)
            .expect("nothing holds what it touches");
        after = Some(step.id);
    }
    ana.history().steps()[1..].to_vec()
}

/// An empty replica opened as `opening` over a store that fails when told to, with the creating step received.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where an empty store that does not open is the failure wanted"
)]
fn flaky(opening: OpeningId) -> Replica<Flaky> {
    let mut replica = Replica::open(opening, Flaky::default(), &AllowAll).unwrap();
    document::receive_document(&mut replica, &AllowAll);
    replica
}

/// The replica in `store` opened again as `opening`, after a crash, over a store that fails when told to.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where a store that does not open is the failure wanted"
)]
fn reopened(opening: OpeningId, store: &Flaky) -> Replica<Flaky> {
    let store = Flaky {
        inner: store.inner.clone(),
        succeeding: Cell::new(None),
    };
    Replica::open(opening, store, &AllowAll).unwrap()
}

#[test]
fn a_new_opening_counts_from_one_after_the_stored_steps() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    let mut opened = Replica::open(SECOND, ana.store().clone(), &AllowAll).unwrap();
    let next = opened
        .make(AUTHOR, 0, typing(Some(dot(ANA, 1)), "b"), &AllowAll)
        .unwrap()
        .id;
    assert_eq!(next, dot(SECOND, 1));
    assert_eq!(words(&opened), "ab");
    assert_eq!(
        opened.stacks(&Branch::Main, AUTHOR, SECOND).undo,
        [next],
        "undo reaches back to the start of the opening only"
    );
}

#[test]
fn a_replica_opened_from_its_store_is_the_one_that_was_stored() {
    let mut ben = Replica::open(BEN, MemoryStore::default(), &AllowAll).unwrap();
    document::receive_document(&mut ben, &AllowAll);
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
    assert_eq!(
        next.id,
        dot(BEN, 2),
        "an id used before, which the host never opens with again (D3074), goes on after its stored steps"
    );
}

/// Refuses every step of Ben's.
struct RefuseBen;

impl Rights<Primitives> for RefuseBen {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.id.opening != BEN
    }
}

#[test]
fn a_refused_step_is_stored_and_refused_again_when_opened() {
    let mut ben = document::replica(BEN);
    let refused = ben
        .make(AUTHOR, 0, typing(None, "no"), &RefuseBen)
        .expect("nothing holds what it touches");
    let refused = refused.id;
    let opened = Replica::open(BEN, ben.store().clone(), &RefuseBen).unwrap();
    assert!(opened.history().is_refused(refused));
    assert_eq!(words(&opened), "");
}

#[test]
fn a_step_whose_store_failed_did_not_happen() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    ana.store().fail_after(0);
    assert_eq!(
        ana.make(AUTHOR, 0, typing(None, "b"), &AllowAll).unwrap_err(),
        MakeError::Store(Failed)
    );
    assert_eq!(words(&ana), "a");
    assert_eq!(ana.history().steps().len(), 2, "the creating step and \"a\"");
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
    let mut ben = flaky(BEN);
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
    let Ok(()) = store.append(SealedStep::seal(&document::creating_step()));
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
    let mut ana = document::replica(ANA);
    let address = BlobAddress([1; 32]);
    let Ok(()) = ana.put_blob(address, b"picture");
    assert_eq!(ana.store().blob(&address), Ok(Some(b"picture".to_vec())));
    assert_eq!(ana.store().step(dot(ANA, 1)), Ok(None));
}

#[test]
fn an_undo_whose_store_fails_did_not_happen() {
    let mut ana = flaky(ANA);
    let typed = ana.make(AUTHOR, 0, typing(None, "ab"), &AllowAll).unwrap().id;
    ana.store().fail_after(0);
    let failure = ana.undo(AUTHOR, 0, &Branch::Main, &AllowAll).unwrap_err();
    assert_eq!(failure, UndoError::Store(Failed));
    assert_eq!(failure.to_string(), "the store failed: the disk is full");
    assert_eq!(words(&ana), "ab");
    assert_eq!(ana.stacks(&Branch::Main, AUTHOR, ANA).undo, [typed]);
    ana.store().work();
    ana.undo(AUTHOR, 0, &Branch::Main, &AllowAll).unwrap();
    assert_eq!(words(&ana), "");
}

#[test]
fn a_session_ended_again_after_its_store_failed_leaves_its_result_once() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    session.type_text("!", 1);
    // The saved session naming the result and the result are kept; the release is not.
    ana.store().fail_after(2);
    assert_eq!(ana.end_session(&mut session, 2, &AllowAll), Err(Failed));
    assert_eq!(words(&ana), "hell!o");
    assert_eq!(ana.claims(&Branch::Main).len(), 1);
    ana.store().work();
    let mut opened = Replica::open(SECOND, ana.store().inner.clone(), &AllowAll).unwrap();
    let recovered = opened.recover(&[ANA], 3, &AllowAll).unwrap();
    assert_eq!(
        recovered.step.map(|step| step.id),
        Some(dot(ANA, 6)),
        "the result made in the opening before"
    );
    assert_eq!(words(&opened), "hell!o", "made once");
    assert_eq!(opened.claims(&Branch::Main).len(), 0);
    assert!(ana.end_session(&mut session, 4, &AllowAll).unwrap().is_some());
    assert_eq!(words(&ana), "hell!o");
}

#[test]
fn a_saved_session_that_cannot_be_unsealed_is_named_and_kept() {
    let mut store = MemoryStore::default();
    let Ok(()) = store.save_session(&[9, 9]);
    let mut ana = Replica::open(ANA, store, &AllowAll).unwrap();
    let error = ana.recover(&[], 0, &AllowAll).unwrap_err();
    assert_eq!(error, RecoverError::Unseal(UnsealError::NewerFormat { found: 9 }));
    assert_eq!(
        error.to_string(),
        "the saved session could not be unsealed: the step is in format 9, newer than format 1 that this version reads"
    );
    assert_eq!(ana.store().session(), Ok(Some(vec![9, 9])));
}

#[test]
fn opening_names_the_lock_entry_that_follows_a_step_not_stored() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "hi"), &AllowAll).unwrap();
    let holds = vec![claudia_core::replication::DotRange::of(dot(ANA, 1))];
    let claim = ana.claim(AUTHOR, 0, &Branch::Main, holds).unwrap().clone();
    let mut store = MemoryStore::default();
    let Ok(()) = store.append_lock(SealedLock::seal(&claim));
    let error = Replica::open(ANA, store, &AllowAll).unwrap_err();
    assert_eq!(
        error,
        OpenError::Replay(claudia_core::replication::ReplayError { step: claim.id })
    );
}

#[test]
fn a_claim_whose_store_failed_did_not_happen_and_never_comes_back() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let first = vec![claudia_core::replication::DotRange::of(dot(ANA, 1))];
    let second = vec![claudia_core::replication::DotRange::of(dot(ANA, 5))];
    ana.store().fail_after(0);
    assert_eq!(
        ana.claim(AUTHOR, 0, &Branch::Main, first).map(|_| ()),
        Err(MakeError::Store(Failed))
    );
    ana.store().work();
    let made = ana.claim(AUTHOR, 0, &Branch::Main, second.clone()).unwrap().clone();
    assert_eq!(
        made.holds(),
        second.as_slice(),
        "the claim asked for, not the one that failed"
    );
    ana.receive(abc()[0].clone(), &AllowAll).unwrap();
    assert_eq!(ana.lock_entries(), [&made]);
    assert_eq!(ana.locks_buffered(), 0);
}

#[test]
fn a_session_that_cannot_be_saved_leaves_no_claim() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    ana.store().fail_after(1);
    let failure = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).map(|_| ());
    assert_eq!(failure, Err(MakeError::Store(Failed)));
    ana.store().work();
    let recovered = ana.recover(&[ANA], 1, &AllowAll).unwrap();
    assert_eq!(recovered.step, None);
    assert_eq!(recovered.releases.len(), 1, "the claim made before the saving failed");
    assert_eq!(
        ana.claims(&Branch::Main).len(),
        0,
        "nobody is held by a session that did not begin"
    );
}

#[test]
fn a_session_ended_again_after_its_result_failed_does_not_take_another_step_as_its_result() {
    let mut ana = flaky(ANA);
    let typed = ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap().clone();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    session.type_text("!", 1);
    // The saved session naming the result is kept; the result is not.
    ana.store().fail_after(1);
    assert_eq!(ana.end_session(&mut session, 2, &AllowAll), Err(Failed));
    ana.store().work();
    ana.make(AUTHOR, 2, typing(Some(typed.last()), "?"), &AllowAll).unwrap();
    let result = ana.end_session(&mut session, 3, &AllowAll).unwrap().unwrap();
    assert_eq!(result.payload, session.result());
    assert_eq!(words(&ana), "hell!o?");
}

#[test]
fn a_session_ended_again_does_not_take_the_same_typing_of_another_author_as_its_result() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let mut session = ana.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..4, 3).unwrap();
    session.type_text("!", 1);
    ana.store().fail_after(1);
    assert_eq!(ana.end_session(&mut session, 2, &AllowAll), Err(Failed));
    ana.store().work();
    // Long after the claim, which no longer blocks him.
    ana.make(AuthorId(8), 200, session.result(), &AllowAll).unwrap();
    let mut opened = Replica::open(SECOND, ana.store().inner.clone(), &AllowAll).unwrap();
    let recovered = opened.recover(&[ANA], 201, &AllowAll).unwrap().step.unwrap();
    assert_eq!(recovered.author, AUTHOR, "the saved session names the id his step took");
    assert_eq!(words(&opened), "hell!!o");
    let result = ana.end_session(&mut session, 3, &AllowAll).unwrap().unwrap();
    assert_eq!(result.author, AUTHOR);
    assert_eq!(words(&ana), "hell!!o");
}

#[test]
fn a_crash_before_the_last_one_was_recovered_is_recovered_with_it() {
    let mut first = flaky(ANA);
    first.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let handed_over = vec![claudia_core::replication::DotRange::of(dot(ANA, 5))];
    let other = first.claim(AUTHOR, 0, &Branch::Main, handed_over).unwrap().id;
    let mut session = first.begin_session(AUTHOR, 0, &Branch::Main, text(), 1..3, 2).unwrap();
    session.type_text("!", 1);
    first.save_session(&session).unwrap();
    // The first crash. The second opening makes the result, then crashes before it releases anything.
    let mut second = reopened(SECOND, first.store());
    second.store().fail_after(2);
    assert_eq!(second.recover(&[ANA], 2, &AllowAll), Err(RecoverError::Store(Failed)));
    assert_eq!(
        words(&second),
        "hello",
        "the result is another opening's step, hidden behind the claim not released"
    );
    assert_eq!(second.claims(&Branch::Main).len(), 2, "nothing released");
    let mut third = reopened(THIRD, second.store());
    let recovered = third.recover(&[ANA, SECOND], 3, &AllowAll).unwrap();
    assert_eq!(
        recovered.step.map(|step| step.id),
        Some(dot(SECOND, 1)),
        "the result the second opening made, made once"
    );
    assert_eq!(words(&third), "hel!lo");
    assert_eq!(third.claims(&Branch::Main).len(), 0);
    let released: Vec<_> = recovered
        .releases
        .iter()
        .map(|release| (release.id.opening, release.kind.clone()))
        .collect();
    let expected =
        [session.claim().unwrap(), other].map(|claim| (THIRD, claudia_core::replication::LockKind::Release { claim }));
    assert_eq!(released, expected, "the session's claim, then the one handed over");
}
