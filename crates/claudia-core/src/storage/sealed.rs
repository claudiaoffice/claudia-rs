//! Sealed steps (D3025): the bytes of a step that storage and peers hold. Until M9 sealing is the identity: the bytes
//! are the step's encoding (D3051, D3052).

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::replication::{Dot, LockEntry, Primitives, Step};

/// The version of the encoding of steps that this kernel writes, the first byte of every sealed step, and of every
/// lock entry and lock floor it stores. A newer one is refused, never read as this one (coding standards §4). Format 2 has opening ids of 16 bytes, 1 had 8.
pub const STEP_FORMAT: u8 = 2;

/// The version of the encoding of the saved lock session, its first byte; a format of its own, local to the device, so
/// that it can change without the steps' (D3126). Format 1 was the steps' format, before a session's new characters
/// had local numbers; 2 has them; 3 keeps each undo and redo unit as the changes that take the locked text back, not as
/// a copy of it (D3079); 4 has opening ids of 16 bytes. An older one is told apart from a newer one ([`UnsealError::OlderFormat`]).
pub const SESSION_FORMAT: u8 = 4;

/// The format of saved sessions that are sealed (D3188): after its byte, what [`Seals::unfinished`](super::Seals::unfinished) makes of one in [`SESSION_FORMAT`].
pub const SEALED_SESSION_FORMAT: u8 = 5;

/// A step as storage and peers hold it: its id, in the clear so that it can be found, and its sealed bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedStep {
    /// The step's id.
    pub id: Dot,
    /// The sealed step: the format version, then the step encoded with `postcard`.
    pub bytes: Vec<u8>,
}

impl SealedStep {
    /// Seals `step`, as its author's device does when making it.
    #[must_use]
    pub fn seal(step: &Step<Primitives>) -> Self {
        Self {
            id: step.id,
            bytes: seal(step),
        }
    }

    /// The step the bytes hold.
    ///
    /// # Errors
    ///
    /// When the bytes are of a newer format, are not a step of this format, or hold a step with another id.
    pub fn unseal(&self) -> Result<Step<Primitives>, UnsealError> {
        let step: Step<Primitives> = unseal(&self.bytes)?;
        if step.id != self.id {
            return Err(UnsealError::OtherId { found: step.id });
        }
        Ok(step)
    }
}

/// A lock claim or release as storage and peers hold it (D3032), sealed as a step is: its id in the clear, and its
/// sealed bytes, in the format of steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedLock {
    /// The entry's id.
    pub id: Dot,
    /// The sealed entry: the format version, then the entry encoded with `postcard`.
    pub bytes: Vec<u8>,
}

impl SealedLock {
    /// Seals `entry`, as its author's device does when making it.
    #[must_use]
    pub fn seal(entry: &LockEntry) -> Self {
        Self {
            id: entry.id,
            bytes: seal(entry),
        }
    }

    /// The entry the bytes hold.
    ///
    /// # Errors
    ///
    /// As [`SealedStep::unseal`].
    pub fn unseal(&self) -> Result<LockEntry, UnsealError> {
        let entry: LockEntry = unseal(&self.bytes)?;
        if entry.id != self.id {
            return Err(UnsealError::OtherId { found: entry.id });
        }
        Ok(entry)
    }
}

/// `value` encoded after the step format's byte.
pub(crate) fn seal(value: &impl Serialize) -> Vec<u8> {
    seal_in(STEP_FORMAT, value)
}

/// The value `bytes`, sealed by [`seal`], hold.
pub(crate) fn unseal<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, UnsealError> {
    unseal_in(STEP_FORMAT, bytes)
}

/// `value` encoded after the byte of `format`.
pub(crate) fn seal_in(format: u8, value: &impl Serialize) -> Vec<u8> {
    let mut bytes = vec![format];
    #[expect(
        clippy::expect_used,
        reason = "postcard writes these types to a growing vector without failing"
    )]
    let encoded = postcard::to_allocvec(value).expect("the kernel's types always encode");
    bytes.extend_from_slice(&encoded);
    bytes
}

/// The value `bytes`, sealed by [`seal_in`] in format `reads`, hold.
pub(crate) fn unseal_in<T: DeserializeOwned>(reads: u8, bytes: &[u8]) -> Result<T, UnsealError> {
    match postcard::take_from_bytes::<T>(after_format(reads, bytes)?) {
        Ok((value, [])) => Ok(value),
        _ => Err(UnsealError::Malformed),
    }
}

/// What of `bytes` comes after the byte of the format `reads`. Format 0 was never one.
pub(crate) fn after_format(reads: u8, bytes: &[u8]) -> Result<&[u8], UnsealError> {
    let Some((&format, encoded)) = bytes.split_first() else {
        return Err(UnsealError::Malformed);
    };
    if format > reads {
        return Err(UnsealError::NewerFormat { found: format });
    }
    if format == 0 {
        return Err(UnsealError::Malformed);
    }
    if format < reads {
        return Err(UnsealError::OlderFormat { found: format });
    }
    Ok(encoded)
}

/// Why sealed bytes could not be read as a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsealError {
    /// They were written in a newer format than this kernel reads.
    NewerFormat {
        /// The format they name.
        found: u8,
    },
    /// They were written in an older format than this kernel reads, one it no longer reads.
    OlderFormat {
        /// The format they name.
        found: u8,
    },
    /// They are not a step in any format this kernel knows.
    Malformed,
    /// They hold a step whose id is not the one they are kept under.
    OtherId {
        /// The id of the step they hold.
        found: Dot,
    },
}

impl std::fmt::Display for UnsealError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NewerFormat { found } => write!(
                formatter,
                "the step is in format {found}, newer than format {STEP_FORMAT} that this version reads"
            ),
            Self::OlderFormat { found } => write!(
                formatter,
                "the bytes are in format {found}, which this version no longer reads"
            ),
            Self::Malformed => write!(formatter, "the bytes are not a step"),
            Self::OtherId { found } => write!(formatter, "the bytes hold step {found:?}, not the one named"),
        }
    }
}

impl std::error::Error for UnsealError {}
