//! Why cryptography failed.

use aws_lc_rs::error::{KeyRejected, Unspecified};

/// Why this crate could not do what it was asked. It never says more, as a detail could tell something of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The system gave no random numbers, or no memory.
    System,
    /// The bytes given are no key.
    NoKey,
    /// Argon2id is asked for a cost this build does not take (D3192).
    PasswordCost,
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::System => "the system gave no random numbers or no memory",
            Self::NoKey => "the bytes given are no key",
            Self::PasswordCost => "the cost for passwords is not one this version takes",
        })
    }
}

impl std::error::Error for Error {}

impl From<Unspecified> for Error {
    fn from(_: Unspecified) -> Self {
        Self::System
    }
}

impl From<KeyRejected> for Error {
    fn from(_: KeyRejected) -> Self {
        Self::NoKey
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_says_what_went_wrong() {
        let said = [Error::System, Error::NoKey, Error::PasswordCost].map(|error| error.to_string());
        assert!(said[0].contains("random numbers"));
        assert!(said[1].contains("no key"));
        assert!(said[2].contains("cost"));
        assert_eq!(Error::from(Unspecified), Error::System);
    }
}
