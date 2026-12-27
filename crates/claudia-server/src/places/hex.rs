//! Bytes in hexadecimal, as the files of the places and the web page name devices and offers.

use std::fmt::Write as _;

/// `bytes` in lowercase hexadecimal.
pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut digits, byte| {
            // Writing to a string never fails.
            let _ = write!(digits, "{byte:02x}");
            digits
        })
}

/// The `N` bytes that `digits` writes in lowercase hexadecimal, if it does.
pub(crate) fn of_hex<const N: usize>(digits: &str) -> Option<[u8; N]> {
    let digits = digits.as_bytes();
    if digits.len() != N * 2 {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, pair) in bytes.iter_mut().zip(digits.as_chunks::<2>().0) {
        let [high, low] = *pair;
        *byte = digit(high)? << 4 | digit(low)?;
    }
    Some(bytes)
}

fn digit(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_come_back_and_anything_else_is_none() {
        let bytes = [0x00, 0x0f, 0xa9, 0xff];
        assert_eq!(to_hex(&bytes), "000fa9ff");
        assert_eq!(of_hex("000fa9ff"), Some(bytes));
        for no_bytes in ["000fa9f", "000fa9ff00", "000FA9FF", "000fa9g/", "00:fa9ff"] {
            assert_eq!(of_hex::<4>(no_bytes), None, "{no_bytes}");
        }
    }
}
