//! The one-time code Ana tells Ben (D3195): 8 characters, so 40 random bits, in an alphabet that is read out without a mistake.

use zeroize::Zeroizing;

/// The digits and the capital letters without I, L, O and U: none of them is taken for another when it is read or heard.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// How many characters a code has.
const CHARACTERS: usize = 8;

/// A one-time code. It is shown once and kept nowhere: whoever drops it wipes it, and it has no `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct OneTimeCode(Zeroizing<String>);

impl OneTimeCode {
    /// A new code.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, claudia_encrypt::Error> {
        Ok(Self::of_bits(claudia_encrypt::random::bytes()?))
    }

    /// The code of 40 random bits, five for each character.
    fn of_bits(drawn: [u8; 5]) -> Self {
        let mut bytes = [0; 8];
        bytes[3..].copy_from_slice(&drawn);
        let bits = u64::from_be_bytes(bytes);
        let character = |at: usize| {
            let five = bits >> (5 * (CHARACTERS - 1 - at)) & 31;
            char::from(ALPHABET[usize::try_from(five).unwrap_or_default()])
        };
        Self(Zeroizing::new((0..CHARACTERS).map(character).collect()))
    }

    /// The code somebody typed: small letters and any space or dash are taken, and so are the letters left out for looking
    /// like a digit. `None` when it can be no code.
    #[must_use]
    pub fn typed(typed: &str) -> Option<Self> {
        let mut code = Zeroizing::new(String::with_capacity(CHARACTERS));
        for character in typed.chars().filter(|c| !c.is_whitespace() && !is_dash(*c)) {
            let character = match character.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                other => other,
            };
            if code.len() == CHARACTERS || !character.is_ascii() || !ALPHABET.contains(&(character as u8)) {
                return None;
            }
            code.push(character);
        }
        (code.len() == CHARACTERS).then_some(Self(code))
    }

    /// The code as it goes into Argon2id, as a password does (D3201).
    #[must_use]
    pub fn secret(&self) -> &str {
        &self.0
    }

    /// The code as it is shown: in two halves, which are easier to read out.
    #[must_use]
    pub fn shown(&self) -> Zeroizing<String> {
        let (first, second) = self.0.split_at(CHARACTERS / 2);
        Zeroizing::new(format!("{first}-{second}"))
    }
}

/// Whether `character` is a dash, of those a phone or a text program puts in place of the one on the keyboard too.
fn is_dash(character: char) -> bool {
    matches!(character, '-' | '\u{2010}'..='\u{2015}' | '\u{2212}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_has_all_its_bits_and_is_shown_in_two_halves() {
        for (bits, shown) in [
            ([0, 0, 0, 0, 0], "0000-0000"),
            ([255, 255, 255, 255, 255], "ZZZZ-ZZZZ"),
            ([0, 0, 0, 0, 1], "0000-0001"),
            ([0x08, 0x86, 0x42, 0x98, 0xe8], "1234-5678"),
        ] {
            assert_eq!(*OneTimeCode::of_bits(bits).shown(), shown);
        }
        let drawn = [OneTimeCode::draw().unwrap(), OneTimeCode::draw().unwrap()];
        assert_ne!(*drawn[0].shown(), *drawn[1].shown());
    }

    #[test]
    fn a_code_is_taken_however_it_is_typed() {
        let code = OneTimeCode::typed("K7QM-4PXR").unwrap();
        for typed in ["k7qm4pxr", " K7QM 4PXR ", "K7QM\u{2013}4PXR", "K-7-Q-M-4-P-X-R"] {
            assert_eq!(OneTimeCode::typed(typed).unwrap().secret(), code.secret(), "{typed}");
        }
        assert_eq!(OneTimeCode::typed("oil0-OIL0").unwrap().secret(), "01100110");
        for no_code in [
            "",
            "K7QM-4PX",
            "K7QM-4PXRR",
            "K7QM-4PXU",
            "K7QM-4PX\u{e9}",
            // Eight bytes, and the letter cut to one byte is an A.
            "K7QM-4P\u{141}",
            "Thesis-2027",
        ] {
            assert!(OneTimeCode::typed(no_code).is_none(), "{no_code}");
        }
    }

    #[test]
    fn a_code_shown_is_the_code_typed() {
        let code = OneTimeCode::draw().unwrap();
        assert!(OneTimeCode::typed(&code.shown()) == Some(code));
    }
}
