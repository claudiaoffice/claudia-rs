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
    Ok(u128::from(draw()?) << 64 | u128::from(draw()?))
}
