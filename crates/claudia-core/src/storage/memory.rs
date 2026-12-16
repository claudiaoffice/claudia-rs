//! The store in memory: for tests, and for a replica that keeps nothing.

use std::collections::BTreeMap;
use std::convert::Infallible;

use super::{BlobAddress, SealedLock, SealedStep, Store};
use crate::replication::{Dot, VersionVector};

/// A store that keeps everything in memory and never fails. What it holds is gone when it is dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryStore {
    steps: Vec<SealedStep>,
    places: BTreeMap<Dot, usize>,
    blobs: BTreeMap<BlobAddress, Vec<u8>>,
    locks: Vec<SealedLock>,
    lock_floor: Option<Vec<u8>>,
    session: Option<Vec<u8>>,
}

impl Store for MemoryStore {
    type Error = Infallible;

    fn append(&mut self, step: SealedStep) -> Result<(), Infallible> {
        self.places.insert(step.id, self.steps.len());
        self.steps.push(step);
        Ok(())
    }

    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Infallible> {
        Ok(self.places.get(&id).map(|&place| self.steps[place].clone()))
    }

    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Infallible> {
        Ok(self
            .steps
            .iter()
            .filter(|step| !version_vector.contains(step.id))
            .cloned()
            .collect())
    }

    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Infallible> {
        self.blobs.entry(address).or_insert_with(|| bytes.to_vec());
        Ok(())
    }

    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Infallible> {
        Ok(self.blobs.get(address).cloned())
    }

    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Infallible> {
        self.locks.push(entry);
        Ok(())
    }

    fn locks(&self) -> Result<Vec<SealedLock>, Infallible> {
        Ok(self.locks.clone())
    }

    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Infallible> {
        self.locks.retain(|entry| !pruned.contains(&entry.id));
        self.lock_floor = Some(floor.to_vec());
        Ok(())
    }

    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Infallible> {
        Ok(self.lock_floor.clone())
    }

    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Infallible> {
        self.session = Some(sealed.to_vec());
        Ok(())
    }

    fn session(&self) -> Result<Option<Vec<u8>>, Infallible> {
        Ok(self.session.clone())
    }

    fn clear_session(&mut self) -> Result<(), Infallible> {
        self.session = None;
        Ok(())
    }
}
