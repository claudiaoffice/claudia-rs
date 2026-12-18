//! Random numbers, the program's and never the kernel's (D3074).

use crate::Error;

/// 64 random bits from the system.
pub(crate) fn draw() -> Result<u64, Error> {
    getrandom::u64().map_err(Error::NoRandomness)
}
