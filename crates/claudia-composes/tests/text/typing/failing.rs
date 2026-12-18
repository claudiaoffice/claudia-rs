//! A store that fails: typing changes nothing it could not save (D3050, D3120).

use std::cell::Cell;

use claudia_composes::{TextTyping, TypingFailure};
use claudia_core::replication::{AllowAll, Dot, MakeError, Replica, Session, SessionChar, VersionVector};
use claudia_core::storage::{BlobAddress, MemoryStore, SealedLock, SealedStep, Store};

use super::{command, kept, typing};
use crate::common::{ANA, HER, compose, exchange, insert, make};

/// A store failure, injected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Failed;

impl std::fmt::Display for Failed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the disk is full")
    }
}

impl std::error::Error for Failed {}

/// A store in memory whose writes fail once `succeeding` more have worked; `None` never fails.
#[derive(Debug, Default)]
struct Failing {
    inner: MemoryStore,
    succeeding: Cell<Option<u32>>,
}

impl Failing {
    fn write(&mut self, keep: impl FnOnce(&mut MemoryStore)) -> Result<(), Failed> {
        match self.succeeding.get() {
            Some(0) => return Err(Failed),
            Some(left) => self.succeeding.set(Some(left - 1)),
            None => {}
        }
        keep(&mut self.inner);
        Ok(())
    }
}

impl Store for Failing {
    type Error = Failed;

    fn append(&mut self, step: SealedStep) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.append(step);
        })
    }

    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Failed> {
        let Ok(step) = self.inner.step(id);
        Ok(step)
    }

    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Failed> {
        let Ok(steps) = self.inner.missing_from(version_vector);
        Ok(steps)
    }

    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.put_blob(address, bytes);
        })
    }

    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Failed> {
        let Ok(blob) = self.inner.blob(address);
        Ok(blob)
    }

    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.append_lock(entry);
        })
    }

    fn locks(&self) -> Result<Vec<SealedLock>, Failed> {
        let Ok(locks) = self.inner.locks();
        Ok(locks)
    }

    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.prune_locks(pruned, floor);
        })
    }

    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Failed> {
        let Ok(floor) = self.inner.lock_floor();
        Ok(floor)
    }

    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.save_session(sealed);
        })
    }

    fn session(&self) -> Result<Option<Vec<u8>>, Failed> {
        let Ok(sealed) = self.inner.session();
        Ok(sealed)
    }

    fn clear_session(&mut self) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.clear_session();
        })
    }
}

/// Ana's "¶hello world¶second line" over a store that fails when told to.
#[expect(
    clippy::expect_used,
    reason = "a test helper: a store that works opens and keeps the steps"
)]
fn failing() -> Replica<Failing> {
    let (mut ana, mut ben) = compose();
    make(
        &mut ana,
        HER,
        vec![insert(Some(crate::common::FIRST), "hello world¶second line")],
    );
    exchange(&mut ana, &mut ben);
    let mut replica = Replica::open(super::REOPENED, Failing::default(), &AllowAll).expect("an empty store opens");
    for step in ana.history().steps().to_vec() {
        replica.receive(step, &AllowAll).expect("the store works");
    }
    replica
}

/// What `replica` would show on its own, its live session's preview: the store failing, nothing changes.
fn preview(typing: &TextTyping) -> Option<String> {
    typing.live().map(Session::preview)
}

fn is_store_failure<T: std::fmt::Debug>(result: &Result<T, Box<claudia_composes::TypingError<Failed>>>) -> bool {
    matches!(result, Err(error) if error.ended.is_none() && error.why == TypingFailure::Make(MakeError::Store(Failed)))
}

#[test]
fn a_keystroke_the_store_cannot_save_leaves_the_session_as_it_was() {
    let mut ana = failing();
    let mut typing = typing();
    let typed = typing.replace_text(&mut ana, &command(HER, Some(kept(12)), None, "!"), 1, &AllowAll);
    assert!(typed.is_ok());
    ana.store().succeeding.set(Some(0));
    let refused = typing.replace_text(
        &mut ana,
        &command(HER, Some(SessionChar::Local(1)), None, "?"),
        1,
        &AllowAll,
    );
    assert!(is_store_failure(&refused), "{refused:?}");
    assert_eq!(preview(&typing).as_deref(), Some("world!"));
}

/// A session begun and saved, whose first keystroke cannot be saved, stays live as it began.
#[test]
fn a_first_keystroke_the_store_cannot_save_leaves_the_session_as_it_began() {
    let mut ana = failing();
    let mut typing = typing();
    // The claim and the session saved as it begins work; the keystroke saved after does not.
    ana.store().succeeding.set(Some(2));
    let refused = typing.replace_text(&mut ana, &command(HER, Some(kept(12)), None, "!"), 1, &AllowAll);
    assert!(is_store_failure(&refused), "{refused:?}");
    assert_eq!(preview(&typing).as_deref(), Some("world"));
}

/// A session the store cannot end stays live, and the command that would have ended it changes nothing.
#[test]
fn a_session_the_store_cannot_end_stays_live() {
    let mut ana = failing();
    let mut typing = typing();
    let typed = typing.replace_text(&mut ana, &command(HER, Some(kept(12)), None, "!"), 1, &AllowAll);
    assert!(typed.is_ok());
    ana.store().succeeding.set(Some(0));
    let refused = typing.replace_text(&mut ana, &command(HER, Some(kept(20)), None, "X"), 2, &AllowAll);
    assert!(is_store_failure(&refused), "{refused:?}");
    assert_eq!(preview(&typing).as_deref(), Some("world!"));
    assert_eq!(
        ana.history()
            .steps()
            .iter()
            .filter(|step| step.id.opening == ANA)
            .count(),
        2
    );
}
