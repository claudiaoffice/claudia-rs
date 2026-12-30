//! The recovery key (D3194): 256 random bits, shown once, that open a key slot of their own.

use zeroize::Zeroizing;

use crate::key_slot::KeySlotKey;
use crate::{DocumentSalt, Error, KeySlotContent, Secret};

/// The signs it is written with, five bits each: Crockford's base 32, without I, L, O and U.
const SIGNS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// How many signs it has: 260 bits, of which the last four are zero.
const LENGTH: usize = 52;

/// How many signs stand together.
const GROUP: usize = 4;

/// A document's recovery key. claudia keeps it nowhere: it is shown once, and typed by whoever forgot their password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryKey(Secret);

impl RecoveryKey {
    /// A new recovery key.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, Error> {
        Secret::draw().map(Self)
    }

    /// How it is shown: thirteen groups of four letters and digits. Never log it (coding standards §6).
    #[must_use]
    pub fn to_text(&self) -> Zeroizing<String> {
        let mut text = Zeroizing::new(String::with_capacity(LENGTH + LENGTH / GROUP));
        for sign in 0..LENGTH {
            if sign > 0 && sign.is_multiple_of(GROUP) {
                text.push('-');
            }
            let bits = (0..5).fold(0, |bits, bit| (bits << 1) | usize::from(self.bit(sign * 5 + bit)));
            text.push(char::from(SIGNS[bits]));
        }
        text
    }

    /// The bit at `at`, the first being the highest of the first byte; the four after the last byte are zero.
    fn bit(&self, at: usize) -> bool {
        let byte = self.0.bytes().get(at / 8);
        byte.is_some_and(|byte| byte & (0x80 >> (at % 8)) != 0)
    }

    /// The key somebody typed: small letters count, as do O for 0 and I or L for 1; dashes and spaces don't. `None` when it
    /// is none.
    #[must_use]
    pub fn of_text(text: &str) -> Option<Self> {
        let mut bytes = Zeroizing::new([0; 32]);
        let mut signs = 0;
        for sign in text.chars().filter(|&sign| !is_dash(sign) && !sign.is_whitespace()) {
            let bits = bits_of(sign)?;
            for bit in (0..5).filter(|bit| bits & (0x10 >> bit) != 0) {
                let at = signs * 5 + bit;
                *bytes.get_mut(at / 8)? |= 0x80 >> (at % 8);
            }
            signs += 1;
        }
        (signs == LENGTH).then(|| Self(Secret::from(bytes)))
    }

    /// A new slot that opens by this key in the document of `salt`, and holds `content`. It has no cost: 256 random bits
    /// can't be guessed.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn seal(&self, salt: DocumentSalt, content: &KeySlotContent) -> Result<Vec<u8>, Error> {
        self.key_slot_key(salt).seal(content)
    }

    /// The slot among `slots` that opens by this key in the document of `salt`: its place, and what it holds.
    #[must_use]
    pub fn open_slot(&self, slots: &[impl AsRef<[u8]>], salt: DocumentSalt) -> Option<(usize, KeySlotContent)> {
        self.key_slot_key(salt).open_one_of(slots)
    }

    fn key_slot_key(&self, salt: DocumentSalt) -> KeySlotKey {
        KeySlotKey::of_recovery_key(&self.0, salt)
    }
}

/// Whether `sign` is a dash: the one the key is written with, or one that a text program puts in its place, from the
/// hyphen to the horizontal bar, and the minus sign.
fn is_dash(sign: char) -> bool {
    matches!(sign, '-' | '\u{2010}'..='\u{2015}' | '\u{2212}')
}

/// The five bits `sign` stands for.
fn bits_of(sign: char) -> Option<usize> {
    let sign = match sign.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        sign => sign,
    };
    SIGNS.iter().position(|&known| char::from(known) == sign)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::unhex;
    use crate::{KeySlotTry, PasswordCost, ReceivingKeyPair, Secret, SigningKeyPair, open_key_slot};

    const WRITTEN: &str = "0041-0610-50R3-GG28-A1C6-0T3G-F208-H44R-M2MB-1E60-S38D-HR78-Y3W0";
    const LOCATOR: &str = "a6ca9b48e0c3f6d8548e40a807053e2db4054471e79543f7483f3839473de1ac";

    fn salt() -> DocumentSalt {
        DocumentSalt::of_document(b"Thesis")
    }

    fn content(user: u64) -> KeySlotContent {
        KeySlotContent {
            user,
            signing: SigningKeyPair::draw().unwrap(),
            receiving: ReceivingKeyPair::draw().unwrap(),
            invitation_receiving: None,
            key_records_secret: Secret::new([7; 32]),
            first_people_record: [9; 32],
        }
    }

    #[test]
    fn a_recovery_key_is_written_as_thirteen_groups_of_four() {
        let key = RecoveryKey::draw().unwrap();
        let text = key.to_text();
        let groups: Vec<_> = text.split('-').collect();
        assert_eq!(groups.len(), 13);
        assert!(groups.iter().all(|group| group.len() == 4));
        assert_eq!(RecoveryKey::of_text(&text), Some(key.clone()));
        assert_ne!(RecoveryKey::draw().unwrap(), key);
    }

    /// Worked out apart from this code, in Python.
    #[test]
    fn its_letters_and_digits_are_as_written_down() {
        let bytes: [u8; 32] = std::array::from_fn(|at| u8::try_from(at * 8).unwrap());
        let key = RecoveryKey(Secret::new(bytes));
        assert_eq!(key.to_text().as_str(), WRITTEN);
        let slot = key.seal(salt(), &content(1)).unwrap();
        assert_eq!(slot[1..13], [0; 12], "no cost, as it can't be guessed");
        assert_eq!(slot[13..45].to_vec(), unhex(LOCATOR));
    }

    /// Whoever types it from paper mixes up what looks alike, and leaves the dashes out.
    #[test]
    fn it_is_read_as_people_type_it() {
        let key = RecoveryKey::of_text(WRITTEN).unwrap();
        let typed = WRITTEN
            .to_lowercase()
            .replace('-', " ")
            .replace('0', "o")
            .replace('1', "l");
        assert_eq!(RecoveryKey::of_text(&format!("  {typed} ")), Some(key.clone()));
        assert_eq!(
            RecoveryKey::of_text(&WRITTEN.replace('1', "I").replace('0', "O")),
            Some(key)
        );
    }

    /// Text programs put longer dashes in the place of those it is written with.
    #[test]
    fn it_is_read_with_any_dash_between_its_groups() {
        let key = RecoveryKey::of_text(WRITTEN);
        assert!(key.is_some());
        for dash in [
            "\u{2010}",
            "\u{2011}",
            "\u{2012}",
            "\u{2013}",
            "\u{2014}",
            "\u{2015}",
            "\u{2212}",
            " \u{2013} ",
        ] {
            assert_eq!(RecoveryKey::of_text(&WRITTEN.replace('-', dash)), key, "{dash:?}");
        }
        for no_dash in ["\u{2009}\u{2016}", "_", "."] {
            assert_eq!(
                RecoveryKey::of_text(&WRITTEN.replace('-', no_dash)),
                None,
                "{no_dash:?}"
            );
        }
    }

    #[test]
    fn what_is_no_recovery_key_is_told() {
        let letters = WRITTEN.replace('-', "");
        for wrong in [
            String::new(),
            letters[1..].to_owned(),
            format!("{letters}0"),
            letters.replacen('0', "U", 1),
            letters.replacen('0', "ä", 1),
            // The last sign has room for four bits more than the key has: only one way to write it counts.
            format!("{}1", &letters[..51]),
        ] {
            assert_eq!(RecoveryKey::of_text(&wrong), None, "{wrong}");
        }
    }

    /// Must not break: E18.9. The key risk of the recovery key: it opens nothing, or its slot opens for another.
    #[test]
    fn must_not_break_it_opens_its_own_slot_in_its_own_document_only() {
        let (key, other) = (RecoveryKey::draw().unwrap(), RecoveryKey::draw().unwrap());
        let slots = [
            other.seal(salt(), &content(1)).unwrap(),
            key.seal(salt(), &content(2)).unwrap(),
        ];
        let (slot, held) = key.open_slot(&slots, salt()).unwrap();
        assert_eq!((slot, held.user), (1, 2));
        assert_eq!(slots[1].len(), crate::KEY_SLOT, "it looks like the others");
        assert!(RecoveryKey::draw().unwrap().open_slot(&slots, salt()).is_none());
        assert!(key.open_slot(&slots, DocumentSalt::of_document(b"Budget")).is_none());
        assert!(key.open_slot(&slots[..1], salt()).is_none());
    }

    /// A slot without a cost is the recovery key's alone: were a password's taken, anybody could try passwords fast.
    #[test]
    fn a_name_and_password_are_never_tried_without_a_cost() {
        let slots = [RecoveryKey::draw().unwrap().seal(salt(), &content(1)).unwrap()];
        let KeySlotTry::NoneOpened { locators } = open_key_slot(&slots, salt(), "Ana", "Secret123").unwrap() else {
            panic!("a password opened it")
        };
        assert_eq!(locators, [] as [[u8; 32]; 0]);
        let costly = crate::KeySlotKey::derive(salt(), "Ana", "Secret123", PasswordCost::cheap()).unwrap();
        assert!(costly.open(&slots[0]).is_none());
    }

    #[test]
    fn it_is_never_shown_by_accident() {
        assert_eq!(
            format!("{:?}", RecoveryKey::draw().unwrap()),
            "RecoveryKey(Secret { .. })"
        );
    }
}
