//! A replica: a history, the content its steps make, and the store that keeps them.

use super::{AuthorId, Content, DeviceId, Dot, History, Primitives, ReplayError, Rights, Step, VersionVector};
use crate::storage::{BlobAddress, MemoryStore, SealedStep, Store, UnsealError};

/// One device's replica of a document (glossary: replica), as far as M1 has built it: its history, the content its
/// applied steps make, and the store it keeps its steps in. Every step is stored before it is delivered, and is
/// applied when it is delivered; applying always succeeds and gives the same result on every replica (D3023).
///
/// A store failure means the step did not happen (D3050): the replica stays as it was, and the device's next step
/// takes the counter the failed one would have had.
#[derive(Debug, Clone)]
pub struct Replica<S = MemoryStore> {
    history: History<Primitives>,
    content: Content,
    store: S,
}

impl Replica {
    /// An empty replica on `device` that keeps its steps in memory only.
    #[must_use]
    pub fn new(device: DeviceId) -> Self {
        Self {
            history: History::new(device),
            content: Content::default(),
            store: MemoryStore::default(),
        }
    }
}

impl<S: Store> Replica<S> {
    /// The replica on `device` that the steps in `store` make, replayed in the order they were stored, each checked by
    /// `rights` as when it was first delivered (D3042). An empty store gives an empty replica. Opening reads every
    /// step once (core.md: opening is linear).
    ///
    /// # Errors
    ///
    /// When the store fails, or a step cannot be unsealed or replayed; the error names the step.
    pub fn open(device: DeviceId, store: S, rights: &impl Rights<Primitives>) -> Result<Self, OpenError<S::Error>> {
        let sealed = store
            .missing_from(&VersionVector::default())
            .map_err(OpenError::Store)?;
        let mut steps = Vec::with_capacity(sealed.len());
        for sealed in sealed {
            let step = sealed
                .unseal()
                .map_err(|error| OpenError::Unseal { step: sealed.id, error })?;
            steps.push(step);
        }
        let history = History::replay(device, steps, rights).map_err(OpenError::Replay)?;
        let mut replica = Self {
            history,
            content: Content::default(),
            store,
        };
        replica.apply_from(0);
        Ok(replica)
    }

    /// Makes a step of `primitives`, checked before (D3023), stores it, then delivers it as [`History::make`] does
    /// and applies it unless `rights` refuses it. Returns the step, to be sent to the others.
    ///
    /// # Errors
    ///
    /// When the store fails; then the step did not happen.
    pub fn make(
        &mut self,
        author: AuthorId,
        time: u64,
        primitives: Primitives,
        rights: &impl Rights<Primitives>,
    ) -> Result<&Step<Primitives>, S::Error> {
        let parents = self.history.heads().iter().copied().collect();
        let step = self.history.next_step(author, time, primitives, parents, |_| None);
        self.store.append(SealedStep::seal(&step))?;
        let delivered = self.history.steps().len();
        self.history.deliver_checked(step, rights);
        self.apply_from(delivered);
        Ok(&self.history.steps()[delivered])
    }

    /// Takes in a step from another replica as [`History::receive`] does, stores every step it delivers before
    /// delivering it, and applies those `rights` allows, in the order delivered. Returns the ids of the steps
    /// delivered.
    ///
    /// # Errors
    ///
    /// When the store fails: the step it failed on and those after it are not delivered and wait in the causal
    /// buffer; the steps delivered before it are delivered and applied, and named in the error.
    pub fn receive(
        &mut self,
        step: Step<Primitives>,
        rights: &impl Rights<Primitives>,
    ) -> Result<Vec<Dot>, ReceiveError<S::Error>> {
        let delivered = self.history.steps().len();
        let store = &mut self.store;
        let result = self
            .history
            .receive_persisted(step, rights, |step| store.append(SealedStep::seal(step)));
        self.apply_from(delivered);
        result.map_err(|(delivered, error)| ReceiveError { delivered, error })
    }

    /// Keeps `bytes`, such as a picture, as a blob at `address`, the hash of its sealed bytes.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), S::Error> {
        self.store.put_blob(address, bytes)
    }

    /// The history of the replica.
    #[must_use]
    pub fn history(&self) -> &History<Primitives> {
        &self.history
    }

    /// The content the applied steps make: texts, id lists and registers.
    #[must_use]
    pub fn content(&self) -> &Content {
        &self.content
    }

    /// The store the replica keeps its steps in, to read what another replica is missing, or a blob.
    #[must_use]
    pub fn store(&self) -> &S {
        &self.store
    }

    /// Applies the steps delivered from number `first` on that were not refused.
    fn apply_from(&mut self, first: usize) {
        for step in &self.history.steps()[first..] {
            if !self.history.is_refused(step.id) {
                self.content.apply(step, true);
            }
        }
    }
}

/// Why a replica could not be opened from its store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError<E> {
    /// The store failed.
    Store(E),
    /// A stored step could not be unsealed.
    Unseal {
        /// The id the step is stored under.
        step: Dot,
        /// Why.
        error: UnsealError,
    },
    /// A stored step comes before a step it follows, or twice.
    Replay(ReplayError),
}

impl<E: std::fmt::Display> std::fmt::Display for OpenError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(error) => write!(formatter, "the store failed: {error}"),
            Self::Unseal { step, error } => write!(formatter, "step {step:?} could not be unsealed: {error}"),
            Self::Replay(error) => error.fmt(formatter),
        }
    }
}

impl<E: std::error::Error> std::error::Error for OpenError<E> {}

/// The store failed while a received step was delivered. The steps delivered before the failure stay delivered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiveError<E> {
    /// The ids of the steps delivered before the store failed, in order.
    pub delivered: Vec<Dot>,
    /// Why the store failed.
    pub error: E,
}

impl<E: std::fmt::Display> std::fmt::Display for ReceiveError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the store failed while receiving a step: {}", self.error)
    }
}

impl<E: std::error::Error> std::error::Error for ReceiveError<E> {}
