//! A name and a secret, a password or a one-time code, as they go into Argon2id (D3192): the same whatever keyboard they
//! were typed on.

use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

/// `name` as names are compared: without the space around it, in the Unicode form NFC, and without regard to case. Two
/// names are one person's in a document exactly when this gives the same for both.
///
/// Case goes by lower, upper and lower again, character by character, so that "ẞ", "ß" and "SS" are the same, and "Σ",
/// "σ" and "ς" too.
#[must_use]
pub fn compared_name(name: &str) -> String {
    let lower: String = name.trim().nfc().flat_map(char::to_lowercase).collect();
    let upper: String = lower.chars().flat_map(char::to_uppercase).collect();
    upper.chars().flat_map(char::to_lowercase).nfc().collect()
}

/// `name` and `secret` in one, for Argon2id: the length of the name first, so that "ab" with "c" is not "a" with "bc".
pub(crate) fn joined(name: &str, secret: &str) -> Zeroizing<Vec<u8>> {
    let name = compared_name(name);
    let secret: Zeroizing<String> = Zeroizing::new(secret.nfc().collect());
    let mut joined = Zeroizing::new(Vec::with_capacity(8 + name.len() + secret.len()));
    joined.extend_from_slice(&(name.len() as u64).to_be_bytes());
    joined.extend_from_slice(name.as_bytes());
    joined.extend_from_slice(secret.as_bytes());
    joined
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn a_name_is_compared_without_space_around_it_case_or_how_it_was_typed() {
        for (one, other) in [
            ("Ana", " ana\t"),
            ("Ren\u{e9}", "RENE\u{301}"),
            ("Stra\u{df}er", "STRASSER"),
            ("STRA\u{1e9e}ER", "strasser"),
            ("\u{3a3}\u{391}\u{3a3}", "\u{3c3}\u{3b1}\u{3c2}"),
            ("\u{130}lker", "i\u{307}lker"),
        ] {
            assert_eq!(compared_name(one), compared_name(other), "{one} {other}");
        }
        assert_ne!(compared_name("Ana"), compared_name("Anna"));
        assert_ne!(compared_name("Ana Maria"), compared_name("AnaMaria"));
    }

    #[test]
    fn a_secret_keeps_its_case_and_its_space_but_not_how_it_was_typed() {
        assert_eq!(joined("Ana", "\u{e9}t\u{e9}"), joined("ana", "e\u{301}te\u{301}"));
        assert_ne!(joined("Ana", "Secret"), joined("Ana", "secret"));
        assert_ne!(joined("Ana", "secret "), joined("Ana", "secret"));
        assert_ne!(joined("ab", "c"), joined("a", "bc"));
        assert_eq!(*joined("A", "b"), [0, 0, 0, 0, 0, 0, 0, 1, b'a', b'b']);
    }

    proptest! {
        #[test]
        fn comparing_a_compared_name_changes_nothing(name in any::<String>()) {
            let compared = compared_name(&name);
            prop_assert_eq!(compared_name(&compared), compared);
        }
    }
}
