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

/// What `replica` shows, with `¶` written for a paragraph break.
fn shown(replica: &Replica<Failing>) -> String {
    let text = replica
        .content()
        .text(&crate::common::key())
        .map(claudia_core::replication::Sequence::text);
    text.unwrap_or_default()
        .replace(claudia_core::replication::PARAGRAPH_BREAK, "¶")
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
    let refused = typing.replace_text(&mut ana, &command(HER, Some(kept(8)), None, "!"), 1, &AllowAll);
    assert!(is_store_failure(&refused), "{refused:?}");
    assert_eq!(preview(&typing).as_deref(), Some("world"));
    assert_eq!(
        typing.live().map(Session::cursor),
        Some(1),
        "after the 'w', where the command was to go"
    );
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

/// The coordinator's case: an ending whose step was made and whose release failed. The error carries the step, which
/// is delivered here and must reach the others; the session is not typed into again, and the next command finishes
/// its ending first, so its result is made once.
#[test]
fn a_session_whose_ending_failed_after_its_step_is_ended_before_anything_else() {
    let mut ana = failing();
    let mut typing = typing();
    let typed = typing.replace_text(&mut ana, &command(HER, Some(kept(12)), None, "!"), 1, &AllowAll);
    assert!(typed.is_ok());
    // The saved session naming the result's id, and the step work; the release does not.
    ana.store().succeeding.set(Some(2));
    let refused = typing
        .replace_text(&mut ana, &command(HER, Some(kept(20)), None, "X"), 2, &AllowAll)
        .map_err(|error| *error);
    let Err(error) = refused else {
        panic!("the release failed");
    };
    assert_eq!(error.why, TypingFailure::Make(MakeError::Store(Failed)));
    assert_eq!(error.ended, None, "the session did not end");
    let made = error.made.expect("the step made, to be sent");
    assert_eq!(shown(&ana), "¶hello world!¶second line");
    ana.store().succeeding.set(None);
    let typed = typing
        .replace_text(
            &mut ana,
            &command(HER, Some(SessionChar::Local(1)), None, "?"),
            3,
            &AllowAll,
        )
        .expect("the store works again");
    let ended = typed.ended.expect("the ending is finished first");
    assert_eq!(
        ended.step.as_ref().map(|step| step.id),
        Some(made.id),
        "the same result, not made again"
    );
    typing.end_session(&mut ana, 4, &AllowAll).expect("the store works");
    assert_eq!(shown(&ana), "¶hello world!?¶second line");
    assert!(
        ana.claims(&claudia_core::replication::Branch::Main).is_empty(),
        "every claim released"
    );
}

/// An ending that failed, even of a session that changed nothing, is finished by the next `end_session`.
#[test]
fn an_ending_that_failed_is_finished_by_the_next_ending() {
    let mut ana = failing();
    let mut typing = typing();
    let typed = typing.replace_text(&mut ana, &command(HER, Some(kept(12)), None, ""), 1, &AllowAll);
    assert!(typed.is_ok(), "an empty command begins a session");
    ana.store().succeeding.set(Some(0));
    let refused = typing.end_session(&mut ana, 2, &AllowAll).map_err(|error| *error);
    assert!(matches!(&refused, Err(error) if error.made.is_none()), "{refused:?}");
    assert!(typing.live().is_some(), "it stays live, its ending unfinished");
    let refused = typing.replace_text(&mut ana, &command(HER, Some(kept(11)), None, "y"), 3, &AllowAll);
    assert!(refused.is_err(), "nothing is typed into a session whose ending failed");
    ana.store().succeeding.set(None);
    let ended = typing.end_session(&mut ana, 4, &AllowAll).expect("the store works");
    assert!(ended.is_some_and(|ended| ended.step.is_none()));
    assert_eq!(
        ana.claims(&claudia_core::replication::Branch::Main),
        Vec::<&claudia_core::replication::LockEntry>::new()
    );
}

/// An ending whose release was made but whose saved session could not be forgotten: finishing it passes over the
/// release made already, and the result stays made once.
#[test]
fn an_ending_that_failed_after_its_release_is_finished_without_a_second_release() {
    let mut ana = failing();
    let mut typing = typing();
    let typed = typing.replace_text(&mut ana, &command(HER, Some(kept(12)), None, "!"), 1, &AllowAll);
    assert!(typed.is_ok());
    // The saved session naming the result's id, the step and the release work; forgetting the session does not.
    ana.store().succeeding.set(Some(3));
    let refused = typing.end_session(&mut ana, 2, &AllowAll).map_err(|error| *error);
    let made = refused.err().and_then(|error| error.made).expect("the step made");
    assert!(
        ana.claims(&claudia_core::replication::Branch::Main).is_empty(),
        "released already"
    );
    ana.store().succeeding.set(None);
    let ended = typing.end_session(&mut ana, 3, &AllowAll).expect("the store works");
    assert_eq!(ended.and_then(|ended| ended.step).map(|step| step.id), Some(made.id));
    assert_eq!(shown(&ana), "¶hello world!¶second line");
    let releases = ana
        .lock_entries()
        .into_iter()
        .filter(|entry| matches!(entry.kind, claudia_core::replication::LockKind::Release { .. }));
    assert_eq!(releases.count(), 1);
}
