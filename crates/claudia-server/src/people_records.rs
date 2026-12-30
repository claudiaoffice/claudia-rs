//! People records as their bytes (D3197, D3205): signing one, checking the signature of one, and the people a document's
//! records make. What the records say and which of them count is the kernel's (`claudia_core::people`), which knows no
//! cryptography.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::people::{Cover, People, PeopleChange, PeopleRecord, PublicKey, PublicKeys};
use claudia_core::replication::{AuthorId, Dot};
use claudia_core::storage::{PeopleRecordId, SealedPeopleRecord};
use claudia_encrypt::{PUBLIC_KEY, ReceivingKeyPair, SIGNATURE, SignedKind, SigningKeyPair, VerifyingKey, sha256};

/// The bytes of `record`, signed with `signer`: the signature, then what it signs. The record's `signer` is the public half
/// of that pair, or nobody will take it.
///
/// # Errors
///
/// When the system gives no random numbers.
pub fn signed(record: &PeopleRecord, signer: &SigningKeyPair) -> Result<Vec<u8>, claudia_encrypt::Error> {
    let body = record.to_bytes();
    let signature = signer.sign(SignedKind::PeopleRecord, &body)?;
    Ok([&signature[..], &body].concat())
}

/// The record in `bytes`; `None` when they are none this version reads, not signed with the key the record names, or make a user whose id is not
/// that of their key.
#[must_use]
pub fn read(bytes: &[u8]) -> Option<PeopleRecord> {
    let (signature, body) = bytes.split_at_checked(SIGNATURE)?;
    let record = PeopleRecord::of_bytes(body)?;
    (is_sound(&record.change) && is_signed(&record, body, signature)).then_some(record)
}

/// Whether `bytes` are a record this version knows, that whoever it names as its signer didn't sign: so no version will take it.
#[must_use]
pub fn is_falsely_signed(bytes: &[u8]) -> bool {
    bytes.split_at_checked(SIGNATURE).is_some_and(|(signature, body)| {
        PeopleRecord::of_bytes(body).is_some_and(|record| !is_signed(&record, body, signature))
    })
}

fn is_signed(record: &PeopleRecord, body: &[u8], signature: &[u8]) -> bool {
    let signer = record.signer.0.as_slice().try_into().map(VerifyingKey);
    signer.is_ok_and(|signer| signer.verifies(SignedKind::PeopleRecord, body, signature))
}

/// Whether what `change` says can be: names and keys of a length they have, a user whose id is that of their key, and one who
/// came in with a code holding that key.
fn is_sound(change: &PeopleChange) -> bool {
    match change {
        PeopleChange::Founded { user, name, keys, .. } => {
            *user == user_of(&keys.signing) && are_keys(keys) && is_a_name(name)
        }
        PeopleChange::Invited {
            name,
            compared_name,
            keys,
            ..
        } => are_keys(keys) && is_a_name(name) && *compared_name == claudia_encrypt::compared_name(name),
        PeopleChange::Accepted {
            invitation,
            user,
            keys,
            proof,
            ..
        } => {
            let holds_the_key =
                |key: [u8; PUBLIC_KEY]| VerifyingKey(key).verifies(SignedKind::Acceptance, &invitation.0, proof);
            let key = keys.signing.0.as_slice().try_into();
            *user == user_of(&keys.signing) && are_keys(keys) && key.is_ok_and(holds_the_key)
        }
        PeopleChange::CoverSet { cover, .. } => {
            let short = |words: &str, most: usize| words.chars().count() <= most;
            short(&cover.title, LONGEST_NAME)
                && short(&cover.description, LONGEST_DESCRIPTION)
                && cover.keywords.len() <= MOST_KEYWORDS
                && cover.keywords.iter().all(|word| short(word, LONGEST_NAME))
        }
        PeopleChange::DeviceNamed { receiving, .. } => receiving.0.len() == PUBLIC_KEY,
        PeopleChange::KeySlotMade { .. }
        | PeopleChange::Confirmed { .. }
        | PeopleChange::Voided { .. }
        | PeopleChange::EpochBegun { .. }
        | PeopleChange::EpochShared { .. } => true,
    }
}

/// The most characters the name of a user has.
pub const LONGEST_NAME: usize = 200;

/// The most characters a document's description has.
pub const LONGEST_DESCRIPTION: usize = 2000;

/// The most keywords a document has.
pub const MOST_KEYWORDS: usize = 50;

/// Whether somebody can be called `name` in a document.
#[must_use]
pub fn is_a_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= LONGEST_NAME
}

fn are_keys(keys: &PublicKeys) -> bool {
    [&keys.signing, &keys.receiving]
        .iter()
        .all(|key| key.0.len() == PUBLIC_KEY)
}

/// The author id of the user whose first signing key is `signing`: the first 8 bytes of its hash. An id anybody could choose
/// would let somebody come in under Ana's (D3205).
#[must_use]
pub fn user_of(signing: &PublicKey) -> AuthorId {
    let hash = sha256(&signing.0);
    AuthorId(hash.first_chunk().map_or(0, |first| u64::from_be_bytes(*first)))
}

/// The id of the record in `bytes`, by which others name it.
#[must_use]
pub fn id_of(bytes: &[u8]) -> PeopleRecordId {
    PeopleRecordId(sha256(bytes))
}

/// The people records of a document that were checked: each once, as checking a signature takes long and a connected device
/// can send thousands.
#[derive(Debug, Default)]
pub struct CheckedRecords {
    records: BTreeMap<PeopleRecordId, PeopleRecord>,
    /// Those that are not signed as they should be: passed over, as any device could have added them.
    passed_over: BTreeSet<PeopleRecordId>,
}

impl CheckedRecords {
    /// Checks those of `kept` that were not checked before, and returns how many these were.
    pub fn take_in(&mut self, kept: &[SealedPeopleRecord]) -> usize {
        let mut checked = 0;
        for sealed in kept {
            // The same until they are sealed (Taiga #1226, part 4).
            let id = PeopleRecordId(sealed.hash.0);
            if self.records.contains_key(&id) || self.passed_over.contains(&id) {
                continue;
            }
            checked += 1;
            match read(&sealed.bytes) {
                Some(record) => {
                    self.records.insert(id, record);
                }
                None => {
                    self.passed_over.insert(id);
                }
            }
        }
        checked
    }

    /// The ids of those that are signed as they should be.
    #[must_use]
    pub fn ids(&self) -> BTreeSet<PeopleRecordId> {
        self.records.keys().copied().collect()
    }

    /// The document's cover by them, `people` being those they make; `None` when nobody who counts set one.
    #[must_use]
    pub fn cover(&self, people: &People) -> Option<Cover> {
        people.cover(&self.records)
    }

    /// The people they make of the document whose first record is `first`; `None` when that one is not among them.
    #[must_use]
    pub fn people(&self, first: PeopleRecordId) -> Option<People> {
        People::of(first, &self.records)
    }
}

/// The people the records `kept` make of the document whose first record is `first`; `None` when that one is not here. As slow
/// as checking each of them.
#[must_use]
pub fn people_of(first: PeopleRecordId, kept: &[SealedPeopleRecord]) -> Option<People> {
    let mut checked = CheckedRecords::default();
    checked.take_in(kept);
    checked.people(first)
}

/// The people the records `kept` make of the document `document`, by the first record of each owner who invited somebody with a
/// code of one of `locators`. Only who knows a code knows its locator, so a stranger's records are not worked through; and of
/// owners there is one, so no more than a few are.
#[must_use]
pub fn who_invited_with(document: Dot, kept: &[SealedPeopleRecord], locators: &[[u8; 32]]) -> Vec<People> {
    let mut checked = CheckedRecords::default();
    checked.take_in(kept);
    let inviting = checked
        .records
        .values()
        .filter(|record| matches!(&record.change, PeopleChange::Invited { locator, .. } if locators.contains(locator)));
    let owners: BTreeSet<&PublicKey> = inviting.map(|record| &record.signer).collect();
    let first = checked.records.iter().filter(|(_, record)| {
        matches!(&record.change, PeopleChange::Founded { document: of, .. } if *of == document)
            && owners.contains(&record.signer)
    });
    first
        .take(FOUNDERS_TRIED)
        .filter_map(|(&first, _)| checked.people(first))
        .collect()
}

/// How many first records of a document are tried to say why a code opens nothing.
const FOUNDERS_TRIED: usize = 4;

/// The public half of `signing`, as records name it.
#[must_use]
pub fn public_key(signing: &SigningKeyPair) -> PublicKey {
    PublicKey(signing.public().0.to_vec())
}

/// The public halves of a user's two pairs, as records name them.
///
/// # Errors
///
/// When the system gives no memory.
pub fn public_keys(
    signing: &SigningKeyPair,
    receiving: &ReceivingKeyPair,
) -> Result<PublicKeys, claudia_encrypt::Error> {
    Ok(PublicKeys {
        signing: public_key(signing),
        receiving: PublicKey(receiving.public()?.0.to_vec()),
    })
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::OpeningId;
    use claudia_core::storage::SealedRecordHash;

    use super::*;

    /// A document's first record, signed with `signer`, naming `named` as the one who signed.
    fn founding(signer: &SigningKeyPair, named: &SigningKeyPair) -> SealedPeopleRecord {
        founding_as(user_of(&PublicKey(named.public().0.to_vec())), signer, named)
    }

    /// As [`founding`], of a user with the id `user`.
    fn founding_as(user: AuthorId, signer: &SigningKeyPair, named: &SigningKeyPair) -> SealedPeopleRecord {
        let keys = public_keys(named, &ReceivingKeyPair::draw().unwrap()).unwrap();
        let record = PeopleRecord {
            signer: keys.signing.clone(),
            knew: [].into(),
            change: PeopleChange::Founded {
                document: Dot {
                    opening: OpeningId::from_random(1),
                    counter: 1,
                },
                user,
                name: "Ana".to_owned(),
                keys,
            },
        };
        let bytes = signed(&record, signer).unwrap();
        SealedPeopleRecord {
            hash: SealedRecordHash(id_of(&bytes).0),
            bytes,
        }
    }

    #[test]
    fn a_record_counts_only_as_it_was_signed() {
        let ana = SigningKeyPair::draw().unwrap();
        let record = founding(&ana, &ana);
        assert!(people_of(id_of(&record.bytes), std::slice::from_ref(&record)).is_some());
        for at in [0, SIGNATURE - 1, SIGNATURE + 40, record.bytes.len() - 1] {
            let mut changed = record.bytes.clone();
            changed[at] ^= 1;
            assert_eq!(read(&changed), None, "byte {at}");
        }
        assert_eq!(read(&record.bytes[..SIGNATURE]), None);
        assert_eq!(read(&[]), None);
    }

    /// A connected device can send thousands, one at a time: each is checked as it comes, never again with the next.
    #[test]
    fn a_record_is_checked_once() {
        let ana = SigningKeyPair::draw().unwrap();
        let record = founding(&ana, &ana);
        let bad = SealedPeopleRecord {
            hash: SealedRecordHash([7; 32]),
            bytes: Vec::new(),
        };
        let mut checked = CheckedRecords::default();
        assert_eq!(checked.take_in(&[record.clone(), bad.clone()]), 2);
        assert_eq!(checked.take_in(&[record.clone(), bad]), 0);
        assert!(checked.people(id_of(&record.bytes)).is_some());
        assert_eq!(checked.people(PeopleRecordId([7; 32])), None);
        assert_eq!(checked.ids(), [id_of(&record.bytes)].into());
    }

    #[test]
    fn a_record_signed_by_another_than_it_names_is_passed_over() {
        let (ana, stranger) = (SigningKeyPair::draw().unwrap(), SigningKeyPair::draw().unwrap());
        let record = founding(&stranger, &ana);
        assert_eq!(people_of(id_of(&record.bytes), std::slice::from_ref(&record)), None);
    }

    #[test]
    fn nobody_takes_an_id_that_is_not_that_of_their_key() {
        let ana = SigningKeyPair::draw().unwrap();
        let record = founding_as(AuthorId(7), &ana, &ana);
        assert_eq!(read(&record.bytes), None);
    }

    /// `change` as a record that builds on nothing, signed with `signer`.
    fn record_of(change: PeopleChange, signer: &SigningKeyPair) -> SealedPeopleRecord {
        let record = PeopleRecord {
            signer: public_key(signer),
            knew: [].into(),
            change,
        };
        let bytes = signed(&record, signer).unwrap();
        SealedPeopleRecord {
            hash: SealedRecordHash(id_of(&bytes).0),
            bytes,
        }
    }

    fn invited_with(name: &str, compared_name: &str, keys: PublicKeys, locator: u8) -> PeopleChange {
        PeopleChange::Invited {
            name: name.to_owned(),
            compared_name: compared_name.to_owned(),
            role: claudia_core::people::Role::Editor,
            user: None,
            keys,
            key_slot: claudia_core::storage::KeySlotHash([1; 32]),
            locator: [locator; 32],
            replaces: [].into(),
            opens: [].into(),
        }
    }

    /// Whoever connects can send records that are signed as they should be, and say what can't be.
    #[test]
    fn a_record_that_says_what_can_not_be_is_passed_over() {
        let (ana, ben) = (SigningKeyPair::draw().unwrap(), SigningKeyPair::draw().unwrap());
        let keys = public_keys(&ben, &ReceivingKeyPair::draw().unwrap()).unwrap();
        let short = PublicKeys {
            receiving: PublicKey(vec![4; PUBLIC_KEY - 1]),
            ..keys.clone()
        };
        let long = "n".repeat(LONGEST_NAME + 1);
        let taken = |change| read(&record_of(change, &ana).bytes).is_some();
        assert!(taken(invited_with("Ben", "ben", keys.clone(), 1)));
        assert!(!taken(invited_with("Ben", "bob", keys.clone(), 1)));
        assert!(!taken(invited_with(&long, &long, keys.clone(), 1)));
        assert!(!taken(invited_with(" ", "", keys.clone(), 1)));
        assert!(!taken(invited_with("Ben", "ben", short.clone(), 1)));

        let invitation = PeopleRecordId([3; 32]);
        let accepted = |keys: &PublicKeys, user, signer: &SigningKeyPair| PeopleChange::Accepted {
            invitation,
            user,
            keys: keys.clone(),
            key_slot: claudia_core::storage::KeySlotHash([1; 32]),
            proof: signer.sign(SignedKind::Acceptance, &invitation.0).unwrap().to_vec(),
            own_entries: [].into(),
        };
        let user = user_of(&keys.signing);
        assert!(taken(accepted(&keys, user, &ben)));
        assert!(!taken(accepted(&keys, user, &ana)), "without the key it names");
        assert!(!taken(accepted(&keys, AuthorId(7), &ben)));
        assert!(!taken(accepted(&short, user, &ben)));
    }

    #[test]
    fn a_device_that_can_receive_no_keys_is_passed_over() {
        let ana = SigningKeyPair::draw().unwrap();
        let taken = |length: usize| {
            let change = PeopleChange::DeviceNamed {
                device: [1; 32],
                receiving: PublicKey(vec![4; length]),
            };
            read(&record_of(change, &ana).bytes).is_some()
        };
        assert_eq!(
            [PUBLIC_KEY - 1, PUBLIC_KEY, PUBLIC_KEY + 1].map(taken),
            [false, true, false]
        );
    }

    #[test]
    fn a_cover_that_is_too_long_is_passed_over() {
        let ana = SigningKeyPair::draw().unwrap();
        let taken = |title: usize, description: usize, keywords: Vec<String>| {
            let cover = claudia_core::people::Cover {
                title: "ä".repeat(title),
                description: "ä".repeat(description),
                keywords,
                app: claudia_core::people::DocumentApp::Composes,
                created: 1,
            };
            let change = PeopleChange::CoverSet {
                cover,
                replaces: [].into(),
            };
            read(&record_of(change, &ana).bytes).is_some()
        };
        let word = |length: usize| "ä".repeat(length);
        assert!(taken(0, 0, vec![]));
        assert!(taken(
            LONGEST_NAME,
            LONGEST_DESCRIPTION,
            vec![word(LONGEST_NAME); MOST_KEYWORDS]
        ));
        assert!(!taken(LONGEST_NAME + 1, 0, vec![]));
        assert!(!taken(0, LONGEST_DESCRIPTION + 1, vec![]));
        assert!(!taken(0, 0, vec![word(1); MOST_KEYWORDS + 1]));
        assert!(!taken(0, 0, vec![word(1), word(LONGEST_NAME + 1)]));
    }

    #[test]
    fn only_who_invited_with_a_code_is_asked_what_became_of_it() {
        let (ana, stranger) = (SigningKeyPair::draw().unwrap(), SigningKeyPair::draw().unwrap());
        let document = Dot {
            opening: OpeningId::from_random(1),
            counter: 1,
        };
        let keys = public_keys(&ana, &ReceivingKeyPair::draw().unwrap()).unwrap();
        let invitation = record_of(invited_with("Ben", "ben", keys, 5), &ana);
        let hers = founding(&ana, &ana);
        let kept = [hers.clone(), founding(&stranger, &stranger), invitation];
        let asked = |document, locator| -> Vec<PeopleRecordId> {
            let people = who_invited_with(document, &kept, &[[locator; 32]]);
            people.iter().map(People::first_record).collect()
        };
        assert_eq!(asked(document, 5), [PeopleRecordId(hers.hash.0)]);
        assert_eq!(asked(document, 6), []);
        let other = Dot { counter: 2, ..document };
        assert_eq!(asked(other, 5), []);
    }
}
