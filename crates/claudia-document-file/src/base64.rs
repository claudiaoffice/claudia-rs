//! Base64 with the standard alphabet and padding (RFC 4648, section 4), for the sealed bytes in a document's file
//! (D3087). Decoding is strict: one text for each value, so that a changed character is never read as other bytes.

/// The 64 digits, in the order of their values.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// What [`VALUES`] gives for a byte that is no digit.
const NOT_A_DIGIT: u8 = 0xff;

/// The value of each byte as a digit, worked out when compiling.
const VALUES: [u8; 256] = {
    let mut values = [NOT_A_DIGIT; 256];
    let mut value: u8 = 0;
    while value < 64 {
        values[ALPHABET[value as usize] as usize] = value;
        value += 1;
    }
    values
};

/// `bytes` in base64.
pub(crate) fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let group = chunk.iter().enumerate().fold(0_u32, |group, (index, &byte)| {
            group | u32::from(byte) << (16 - 8 * index)
        });
        for index in 0..4 {
            if index <= chunk.len() {
                text.push(char::from(ALPHABET[(group >> (18 - 6 * index) & 0x3f) as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// The bytes `text` holds in base64, or `None` when it is not base64 as [`encode`] writes it.
pub(crate) fn decode(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let groups = text.len() / 4;
    for (number, quad) in text.chunks(4).enumerate() {
        // Padding ends the text: only the last group has it, one or two characters.
        let padding = quad.iter().rev().take_while(|&&digit| digit == b'=').count();
        if padding > 2 || (padding > 0 && number + 1 < groups) {
            return None;
        }
        let mut group = 0_u32;
        for &digit in &quad[..4 - padding] {
            let value = VALUES[usize::from(digit)];
            if value == NOT_A_DIGIT {
                return None;
            }
            group = group << 6 | u32::from(value);
        }
        group <<= 6 * padding;
        let kept = 3 - padding;
        // The bits a padded group does not use must be zero, so that each value has one text.
        if group & ((1 << (8 * padding)) - 1) != 0 {
            return None;
        }
        bytes.extend_from_slice(&group.to_be_bytes()[1..=kept]);
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    /// The test vectors of RFC 4648, section 10.
    const VECTORS: [(&str, &str); 7] = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];

    #[test]
    fn the_rfc_vectors_encode_and_decode() {
        for (bytes, text) in VECTORS {
            assert_eq!(encode(bytes.as_bytes()), text);
            assert_eq!(decode(text), Some(bytes.as_bytes().to_vec()));
        }
    }

    #[test]
    fn every_byte_value_comes_back() {
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(encode(&bytes[..3]), "AAEC");
        assert_eq!(encode(&[0xfb, 0xff]), "+/8=");
        assert_eq!(decode(&encode(&bytes)), Some(bytes));
    }

    #[test]
    fn text_that_is_not_canonical_base64_is_refused() {
        for text in [
            "Zg=", "Zg", "Zm9", "Zh==", "Zm9=", "Z===", "Zg==Zg==", "Zm9v====", "Zm 9", "Zm9-", "Zm9_", "Zg=a", "====",
        ] {
            assert_eq!(decode(text), None, "{text}");
        }
    }
}
