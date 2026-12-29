//! Random numbers, the program's and never the kernel's (D3074).

use crate::Error;

/// 64 random bits from the system.
pub(crate) fn draw() -> Result<u64, Error> {
    getrandom::u64().map_err(Error::NoRandomness)
}

/// The 128 random bits of a new opening's id (D3074).
///
/// # Errors
///
/// When the system gives no random numbers.
pub(crate) fn draw_opening() -> Result<u128, Error> {
    let mut bits = [0; 16];
    getrandom::fill(&mut bits).map_err(Error::NoRandomness)?;
    Ok(u128::from_be_bytes(bits))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With fewer, somebody could look for a key whose opening has another's id (D3278).
    #[test]
    fn all_128_bits_of_an_openings_id_are_random() {
        let draws = [(); 64].map(|()| draw_opening().unwrap());
        assert_eq!(draws.iter().fold(0, |any, draw| any | draw), u128::MAX);
        assert_eq!(draws.iter().fold(u128::MAX, |all, draw| all & draw), 0);
    }
}
