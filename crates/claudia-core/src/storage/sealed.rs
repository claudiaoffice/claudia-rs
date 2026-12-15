//! Sealed steps (D3025): the bytes of a step that storage and peers hold. Until M9 sealing is the identity: the bytes
//! are the step's encoding (D3051, D3052).

use crate::replication::{Dot, Primitives, Step};

/// The version of the encoding of steps that this kernel writes, the first byte of every sealed step. A newer one is
/// refused, never read as this one (coding standards §4).
pub const STEP_FORMAT: u8 = 1;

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
    #[expect(
        clippy::missing_panics_doc,
        reason = "postcard writes these types to a growing vector without failing; a panic would be a bug"
    )]
    pub fn seal(step: &Step<Primitives>) -> Self {
        let mut bytes = vec![STEP_FORMAT];
        #[expect(
            clippy::expect_used,
            reason = "postcard writes these types to a growing vector without failing"
        )]
        let encoded = postcard::to_allocvec(step).expect("a step always encodes");
        bytes.extend_from_slice(&encoded);
        Self { id: step.id, bytes }
    }

    /// The step the bytes hold.
    ///
    /// # Errors
    ///
    /// When the bytes are of a newer format, are not a step of this format, or hold a step with another id.
    pub fn unseal(&self) -> Result<Step<Primitives>, UnsealError> {
        let Some((&format, encoded)) = self.bytes.split_first() else {
            return Err(UnsealError::Malformed);
        };
        if format > STEP_FORMAT {
            return Err(UnsealError::NewerFormat { found: format });
        }
        if format < STEP_FORMAT {
            return Err(UnsealError::Malformed);
        }
        let Ok((step, rest)) = postcard::take_from_bytes::<Step<Primitives>>(encoded) else {
            return Err(UnsealError::Malformed);
        };
        if !rest.is_empty() {
            return Err(UnsealError::Malformed);
        }
        if step.id != self.id {
            return Err(UnsealError::OtherId { found: step.id });
        }
        Ok(step)
    }
}

/// Why sealed bytes could not be read as a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsealError {
    /// They were written in a newer format than this kernel reads.
    NewerFormat {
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
            Self::Malformed => write!(formatter, "the bytes are not a step"),
            Self::OtherId { found } => write!(formatter, "the bytes hold step {found:?}, not the one named"),
        }
    }
}

impl std::error::Error for UnsealError {}
