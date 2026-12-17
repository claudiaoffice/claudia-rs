//! A store in memory that fails when told to, and the helpers of the tests that use it.

use std::cell::Cell;

use claudia_core::replication::{AllowAll, Dot, Key, OpeningId, Primitive, Primitives, Replica, Sequence};
use claudia_core::storage::{BlobAddress, MemoryStore, SealedLock, SealedStep, Store};

use super::document;

/// A store failure, injected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failed;

impl std::fmt::Display for Failed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the disk is full")
    }
}

impl std::error::Error for Failed {}

/// A store in memory whose appends fail once `succeeding` more have worked; `None` never fails.
#[derive(Debug, Default)]
pub(crate) struct Flaky {
    pub(crate) inner: MemoryStore,
    pub(crate) succeeding: Cell<Option<u32>>,
}

impl Flaky {
    pub(crate) fn fail_after(&self, appends: u32) {
        self.succeeding.set(Some(appends));
    }

    pub(crate) fn work(&self) {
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

pub(crate) fn text() -> Key {
    Key::of_document("text")
}

pub(crate) fn typing(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: self::text(),
        after,
        text: text.to_owned(),
    }])
}

pub(crate) fn words(replica: &Replica<impl Store>) -> String {
    replica.content().text(&text()).map_or_else(String::new, Sequence::text)
}

pub(crate) fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

/// An empty replica opened as `opening` over a store that fails when told to, with the creating step received.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where an empty store that does not open is the failure wanted"
)]
pub(crate) fn flaky(opening: OpeningId) -> Replica<Flaky> {
    let mut replica = Replica::open(opening, Flaky::default(), &AllowAll).unwrap();
    document::receive_document(&mut replica, &AllowAll);
    replica
}
