//! Why a replica could not make, undo, receive or open.

use super::Received;
use crate::replication::{Dot, PassedOver, ReplayError};
use crate::storage::{NotSealed, OverLimit, UnsealError};

/// Why a step, a claim or a release was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MakeError<E> {
    /// Someone else holds a part it touches (P2P design, decisions 22 and 25): the claim named.
    Held {
        /// The claim that holds it.
        claim: Dot,
    },
    /// The replica has no document yet: its creating step is not here (D3055). The host waits until it arrives, or
    /// creates the document with [`Replica::create`](super::Replica::create).
    NoDocument,
    /// [`Replica::create`](super::Replica::create) on a replica that has a document already, or is receiving one: a
    /// step of it is here, delivered or waiting.
    HasDocument,
    /// The branch has not started here. A claim on a branch not started yet: nobody else can be on it until its first
    /// step is made, so a lock session there needs no claim, and its result starts the branch. A step on a branch
    /// that has no heads here, such as one named by an id none of whose steps is here: it would come after nothing.
    Unstarted,
    /// A release of a claim that is not here, or released already.
    NotHeld,
    /// The step names a character or an id that its branch does not hold, not even as a tombstone, such as one of a
    /// step hidden behind someone's claim, or a stale caret's, or replaces a set that is no applied step of its branch
    /// (Taiga #1115): a replica that received the step before the one that made it would change nothing there, or
    /// read the register otherwise. Merged branches count for a merge.
    NotFound {
        /// The first id named that is not there.
        id: Dot,
    },
    /// A lock session that claims nothing, begun on main
    /// ([`Replica::begin_unclaimed_session`](super::Replica::begin_unclaimed_session)): every session there claims
    /// (D3120); only a device apart, on its offline branch, claims nothing.
    Unclaimed,
    /// It would be over a limit of D3163, as a step of more than 4 MiB sealed or after more than 1,024 heads: no other
    /// device would take it, and every later step of the opening would wait behind it everywhere.
    Limit(OverLimit),
    /// It could not be sealed.
    NotSealed(NotSealed),
    /// The store failed.
    Store(E),
}

impl<E: std::fmt::Display> std::fmt::Display for MakeError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Held { claim } => write!(formatter, "the part is held by the claim {claim:?}"),
            Self::NoDocument => write!(formatter, "the document's creating step is not here yet"),
            Self::HasDocument => write!(formatter, "the replica has a document already"),
            Self::Unstarted => write!(formatter, "the branch has not started here"),
            Self::NotHeld => write!(formatter, "the claim is not held"),
            Self::Unclaimed => write!(formatter, "a lock session on main claims what it holds"),
            Self::NotFound { id } => write!(formatter, "the step names {id:?}, which is not in its branch"),
            Self::Limit(over) => write!(formatter, "the step is not made: {over}"),
            Self::NotSealed(error) => write!(formatter, "the step is not made: {error}"),
            Self::Store(error) => write!(formatter, "the store failed: {error}"),
        }
    }
}

impl<E: std::error::Error> std::error::Error for MakeError<E> {}

/// Why a lock session was not ended ([`Replica::end_session`](super::Replica::end_session)). The session stays saved,
/// and its result with it, for a later ending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndError<E> {
    /// It could not be sealed.
    NotSealed(NotSealed),
    /// The store failed: what was stored before stays.
    Store(E),
    /// Its result names a character or an id that its branch does not hold (Taiga #1115). The session keeps to what
    /// its branch holds before its result is made, so this is not reached: were it, the kernel's own invariant broke,
    /// and it is told apart from a session that cannot end yet.
    NotFound {
        /// The first id named that is not there.
        id: Dot,
    },
    /// Its result would be over a limit of D3163, as a paste of more than about four million characters: it is not
    /// made, and the session stays saved, its result with it.
    Limit(OverLimit),
}

/// Why a lock session was not saved: the saved session saved before stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError<E> {
    /// The store failed.
    Store(E),
    /// It could not be sealed.
    NotSealed(NotSealed),
}

impl<E> From<SaveError<E>> for MakeError<E> {
    fn from(error: SaveError<E>) -> Self {
        match error {
            SaveError::Store(error) => Self::Store(error),
            SaveError::NotSealed(error) => Self::NotSealed(error),
        }
    }
}

impl<E> From<SaveError<E>> for EndError<E> {
    fn from(error: SaveError<E>) -> Self {
        match error {
            SaveError::Store(error) => Self::Store(error),
            SaveError::NotSealed(error) => Self::NotSealed(error),
        }
    }
}

impl<E: std::fmt::Display> std::fmt::Display for EndError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotSealed(error) => write!(formatter, "the session's result is not made: {error}"),
            Self::Store(error) => write!(formatter, "the store failed: {error}"),
            Self::NotFound { id } => write!(
                formatter,
                "the session's result names {id:?}, which is not in its branch"
            ),
            Self::Limit(over) => write!(formatter, "the session's result is not made: {over}"),
        }
    }
}

impl<E: std::error::Error> std::error::Error for EndError<E> {}

/// Why an undo or a redo made no step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoError<E> {
    /// There is nothing to undo, or to redo.
    Nothing,
    /// Every unit on the stack was passed over (D3059): the reversal of each would meet steps it had not seen, a
    /// colleague's work it would overwrite or a unit above it still done.
    Refused {
        /// The units passed over, top first; never empty.
        passed_over: Vec<PassedOver>,
    },
    /// Someone else holds a part it touches (core.md, "Undo"): it waits until the release. Units passed over above the
    /// held one are not named: the undo waits for the claim first (D3071).
    Held {
        /// The claim that holds it.
        claim: Dot,
    },
    /// The reversal names a character or an id that the branch does not hold, as the revive of a delete of characters
    /// whose step is hidden behind someone's claim since (Taiga #1115): it can be made once the claim is released.
    NotFound {
        /// The first id named that is not there.
        id: Dot,
    },
    /// The reversal would be over a limit of D3163, as after more than 1,024 heads.
    Limit(OverLimit),
    /// It could not be sealed.
    NotSealed(NotSealed),
    /// The store failed.
    Store(E),
}

impl<E: std::fmt::Display> std::fmt::Display for UndoError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nothing => write!(formatter, "there is nothing to undo or redo"),
            Self::Refused { passed_over } => {
                write!(formatter, "every unit would overwrite work done since: {passed_over:?}")
            }
            Self::Held { claim } => write!(formatter, "the part is held by the claim {claim:?}"),
            Self::NotFound { id } => write!(formatter, "the undo names {id:?}, which is not in its branch"),
            Self::Limit(over) => write!(formatter, "the undo is not made: {over}"),
            Self::NotSealed(error) => write!(formatter, "the undo is not made: {error}"),
            Self::Store(error) => write!(formatter, "the store failed: {error}"),
        }
    }
}

impl<E: std::error::Error> std::error::Error for UndoError<E> {}

/// Why a replica could not be opened from its store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError<E> {
    /// The store failed.
    Store(E),
    /// A stored step or lock entry could not be unsealed.
    Unseal {
        /// The id it is stored under.
        step: Dot,
        /// Why.
        error: UnsealError,
    },
    /// The stored floor of the lock stream could not be unsealed.
    Floor(UnsealError),
    /// A stored step or lock entry comes before the one before it in its opening, or twice.
    Replay(ReplayError),
}

impl<E: std::fmt::Display> std::fmt::Display for OpenError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(error) => write!(formatter, "the store failed: {error}"),
            Self::Unseal { step, error } => write!(formatter, "step {step:?} could not be unsealed: {error}"),
            Self::Floor(error) => write!(formatter, "the floor of the lock stream could not be unsealed: {error}"),
            Self::Replay(error) => error.fmt(formatter),
        }
    }
}

impl<E: std::error::Error> std::error::Error for OpenError<E> {}

/// The store failed while a step or lock entry was taken in. What was kept and delivered before stays so; the rest waits, and is
/// tried again as the next one comes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiveError<E> {
    /// What was kept and delivered before the store failed.
    pub received: Received,
    /// Why the store failed.
    pub error: E,
}

impl<E: std::fmt::Display> std::fmt::Display for ReceiveError<E> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the store failed while receiving a step: {}", self.error)
    }
}

impl<E: std::error::Error> std::error::Error for ReceiveError<E> {}
