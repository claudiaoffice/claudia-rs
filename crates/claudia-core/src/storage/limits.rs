//! The limits on a sealed step or lock entry (D3163): constants of the peer protocol's major version, the same on
//! every device. The kernel refuses a step or lock entry over them where it would be made; the document host refuses
//! one from another device when it unseals it, and the connection checks the bytes before that.

/// The most bytes of one sealed step or lock entry (D3163): a paste of about four million characters.
pub const SEALED_LIMIT: usize = 4 * 1024 * 1024;

/// The most parents of one step or lock entry (D3163): as many heads made at once on one branch.
pub const PARENTS_LIMIT: usize = 1024;

/// How many openings and people records dropped for good a store remembers. An older one that comes again is refused once more.
pub const DROPPED_LIMIT: usize = 4096;

/// Which limit of D3163 a step or lock entry is over, and by how much it would be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverLimit {
    /// Its sealed bytes are more than [`SEALED_LIMIT`]: how many.
    Bytes(usize),
    /// Its parents are more than [`PARENTS_LIMIT`]: how many.
    Parents(usize),
}

impl OverLimit {
    /// Whether `bytes` sealed bytes are within [`SEALED_LIMIT`].
    ///
    /// # Errors
    ///
    /// [`OverLimit::Bytes`] when they are more.
    pub fn check_bytes(bytes: usize) -> Result<(), Self> {
        if bytes > SEALED_LIMIT {
            return Err(Self::Bytes(bytes));
        }
        Ok(())
    }

    /// Whether `parents` parents are within [`PARENTS_LIMIT`].
    ///
    /// # Errors
    ///
    /// [`OverLimit::Parents`] when they are more.
    pub fn check_parents(parents: usize) -> Result<(), Self> {
        if parents > PARENTS_LIMIT {
            return Err(Self::Parents(parents));
        }
        Ok(())
    }
}

impl std::fmt::Display for OverLimit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bytes(bytes) => write!(
                formatter,
                "it would be {bytes} bytes sealed, more than the {SEALED_LIMIT} other devices take"
            ),
            Self::Parents(parents) => write!(
                formatter,
                "it would have {parents} parents, more than the {PARENTS_LIMIT} other devices take"
            ),
        }
    }
}

impl std::error::Error for OverLimit {}
