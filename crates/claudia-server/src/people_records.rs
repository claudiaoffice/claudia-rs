//! People records as their bytes (D3197, D3205): signing one, checking the signature of one, and the people a document's
//! records make. What the records say and which of them count is the kernel's (`claudia_core::people`), which knows no
//! cryptography.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::people::{People, PeopleChange, PeopleRecord, PublicKey, PublicKeys};
use claudia_core::replication::AuthorId;
use claudia_core::storage::{PeopleRecordId, SealedPeopleRecord};
use claudia_crypto::{ReceivingKeyPair, SIGNATURE, SignedKind, SigningKeyPair, VerifyingKey, sha256};

/// The bytes of `record`, signed with `signer`: the signature, then what it signs. The record's `signer` is the public half
/// of that pair, or nobody will take it.
///
/// # Errors
///
/// When the system gives no random numbers.
pub fn signed(record: &PeopleRecord, signer: &SigningKeyPair) -> Result<Vec<u8>, claudia_crypto::Error> {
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
    let signer = VerifyingKey(record.signer.0.as_slice().try_into().ok()?);
    let ids_are_the_keys = match &record.change {
        PeopleChange::Founded { user, keys, .. } => *user == user_of(&keys.signing),
        PeopleChange::KeySlotMade { .. } => true,
    };
    (ids_are_the_keys && signer.verifies(SignedKind::PeopleRecord, body, signature)).then_some(record)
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
        let before = self.records.len() + self.passed_over.len();
        for sealed in kept {
            if self.records.contains_key(&sealed.id) || self.passed_over.contains(&sealed.id) {
                continue;
            }
            match read(&sealed.bytes) {
                Some(record) => {
                    self.records.insert(sealed.id, record);
                }
                None => {
                    self.passed_over.insert(sealed.id);
                }
            }
        }
        self.records.len() + self.passed_over.len() - before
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

/// The public halves of a user's two pairs, as records name them.
///
/// # Errors
///
/// When the system gives no memory.
pub fn public_keys(
    signing: &SigningKeyPair,
    receiving: &ReceivingKeyPair,
) -> Result<PublicKeys, claudia_crypto::Error> {
    Ok(PublicKeys {
        signing: PublicKey(signing.public().0.to_vec()),
        receiving: PublicKey(receiving.public()?.0.to_vec()),
    })
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::{Dot, OpeningId};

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
            id: id_of(&bytes),
            bytes,
        }
    }

    #[test]
    fn a_record_counts_only_as_it_was_signed() {
        let ana = SigningKeyPair::draw().unwrap();
        let record = founding(&ana, &ana);
        assert!(people_of(record.id, std::slice::from_ref(&record)).is_some());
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
            id: PeopleRecordId([7; 32]),
            bytes: Vec::new(),
        };
        let mut checked = CheckedRecords::default();
        assert_eq!(checked.take_in(&[record.clone(), bad.clone()]), 2);
        assert_eq!(checked.take_in(&[record.clone(), bad]), 0);
        assert!(checked.people(record.id).is_some());
        assert_eq!(checked.people(PeopleRecordId([7; 32])), None);
    }

    #[test]
    fn a_record_signed_by_another_than_it_names_is_passed_over() {
        let (ana, stranger) = (SigningKeyPair::draw().unwrap(), SigningKeyPair::draw().unwrap());
        let record = founding(&stranger, &ana);
        assert_eq!(people_of(record.id, &[record]), None);
    }

    #[test]
    fn nobody_takes_an_id_that_is_not_that_of_their_key() {
        let ana = SigningKeyPair::draw().unwrap();
        let record = founding_as(AuthorId(7), &ana, &ana);
        assert_eq!(read(&record.bytes), None);
    }
}
