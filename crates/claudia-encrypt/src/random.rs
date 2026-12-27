//! Random numbers from the system.

use aws_lc_rs::rand::{SecureRandom, SystemRandom};

use crate::Error;

/// `N` random bytes from the system, as for a nonce, an id or a secret.
///
/// # Errors
///
/// When the system gives none.
pub fn bytes<const N: usize>() -> Result<[u8; N], Error> {
    let mut bytes = [0; N];
    fill(&mut bytes)?;
    Ok(bytes)
}

/// Fills `bytes` with random ones, where they are to stay: a secret's leave no copy elsewhere.
pub(crate) fn fill(bytes: &mut [u8]) -> Result<(), Error> {
    Ok(SystemRandom::new().fill(bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_bytes_are_new_every_time() {
        assert_ne!(bytes::<32>().unwrap(), bytes::<32>().unwrap());
    }
}
