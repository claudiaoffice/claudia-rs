//! The opening record (D3196): who opened a replica, and on which device. In the clear are the document, the epoch and the opening's
//! public key; the rest is sealed with the steps' key. It is signed twice, by its user inside and by its opening outside.
//!
//! | Bytes | What |
//! | --- | --- |
//! | 1 | The version |
//! | 24 | The document |
//! | 32 | The epoch |
//! | 97 | The opening's public key, which its id is made from |
//! | | Sealed: the user, the hash of the key they sign with, the device and the people records they knew, then their signature |
//! | 96 | The opening's signature |

use std::collections::BTreeSet;

use claudia_core::replication::AuthorId;
use claudia_core::storage::PeopleRecordId;
use claudia_encrypt::{
    DeviceId, EpochKeys, Error, OPENING_ID, OpeningKey, PUBLIC_KEY, SIGNATURE, SealedKind, SignedKind, SigningKeyPair,
    VerifyingKey, opening_id, sha256,
};
use serde::{Deserialize, Serialize};

use super::reading::{Reading, decoded, encoded};
use super::{DocumentBytes, VERSION};

/// Who opened a replica, as only who may read the steps can tell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningRecord {
    /// The user, who is the author of all the opening makes.
    pub user: AuthorId,
    /// The hash of the public key they signed it with, so that it shows which of their keys it was once they had several.
    pub signed_with: [u8; 32],
    /// The device.
    pub device: DeviceId,
    /// The people records they knew that no other of them names.
    pub knew: BTreeSet<PeopleRecordId>,
}

/// What everybody can read of an opening record, once its opening's signature was checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpeningClear {
    /// The opening's id, made from its key.
    pub id: [u8; OPENING_ID],
    /// The epoch it is sealed with, by the id of the people record that began it.
    pub epoch: PeopleRecordId,
    /// What the opening signs with.
    pub key: VerifyingKey,
}

/// An opening record, opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedOpening {
    /// What it says.
    pub record: OpeningRecord,
    clear: Vec<u8>,
    pub(super) signature: [u8; SIGNATURE],
}

impl OpenedOpening {
    /// Whether the user signed it whose key `key` is: otherwise anybody could open a replica as them.
    #[must_use]
    pub fn is_signed_by(&self, key: &VerifyingKey) -> bool {
        let said = [&self.clear[..], &encoded(&self.record)].concat();
        self.record.signed_with == sha256(&key.0) && key.verifies(SignedKind::OpeningUser, &said, &self.signature)
    }
}

/// How many bytes stand before what is sealed.
const CLEAR: usize = 1 + size_of::<DocumentBytes>() + 32 + PUBLIC_KEY;

/// The record `record` of the opening `opening` in `document`, sealed with `keys`, those of the epoch `epoch`, and signed by its user
/// with `user`. `None` when the keys are those of somebody who may only look.
///
/// # Errors
///
/// When the system gives no random numbers.
pub fn seal_opening(
    document: DocumentBytes,
    epoch: (PeopleRecordId, &EpochKeys),
    record: &OpeningRecord,
    user: &SigningKeyPair,
    opening: &OpeningKey,
) -> Result<Option<Vec<u8>>, Error> {
    seal(SignedKind::OpeningRecord, document, epoch, record, user, opening)
}

/// As [`seal_opening`], a record that goes along with the opening's presence and previews. It is signed as another kind: were it taken for the one that
/// is kept, whatever the opening writes would not fit it, and be passed over for good.
///
/// # Errors
///
/// When the system gives no random numbers.
pub fn seal_opening_of_places(
    document: DocumentBytes,
    epoch: (PeopleRecordId, &EpochKeys),
    record: &OpeningRecord,
    user: &SigningKeyPair,
    opening: &OpeningKey,
) -> Result<Option<Vec<u8>>, Error> {
    seal(
        SignedKind::OpeningRecordOfPlaces,
        document,
        epoch,
        record,
        user,
        opening,
    )
}

fn seal(
    kind: SignedKind,
    document: DocumentBytes,
    (epoch, keys): (PeopleRecordId, &EpochKeys),
    record: &OpeningRecord,
    user: &SigningKeyPair,
    opening: &OpeningKey,
) -> Result<Option<Vec<u8>>, Error> {
    let clear = [&[VERSION], &document.0[..], &epoch.0, &opening.public().0].concat();
    let Some(key) = keys.object_key(SealedKind::OpeningRecord, &opening.id()) else {
        return Ok(None);
    };
    let mut content = encoded(record);
    let signature = user.sign(SignedKind::OpeningUser, &[&clear[..], &content].concat())?;
    content.extend_from_slice(&signature);
    let mut bytes = clear;
    let sealed = key.seal(&bytes, &content)?;
    bytes.extend(sealed);
    bytes.extend(opening.sign(kind, &bytes)?);
    Ok(Some(bytes))
}

/// The epoch that the opening record `bytes`, which was checked before, says it is sealed with.
#[must_use]
pub fn epoch_of(bytes: &[u8]) -> Option<PeopleRecordId> {
    let after = bytes.get(1 + size_of::<DocumentBytes>()..)?;
    after.first_chunk().copied().map(PeopleRecordId)
}

/// What everybody can read of the opening record `bytes`; `None` when it is none of `document`, or its opening didn't sign it.
#[must_use]
pub fn check_opening(document: DocumentBytes, bytes: &[u8]) -> Option<OpeningClear> {
    check(SignedKind::OpeningRecord, document, bytes)
}

/// As [`check_opening`], of a record that [`seal_opening_of_places`] made.
#[must_use]
pub fn check_opening_of_places(document: DocumentBytes, bytes: &[u8]) -> Option<OpeningClear> {
    check(SignedKind::OpeningRecordOfPlaces, document, bytes)
}

fn check(kind: SignedKind, document: DocumentBytes, bytes: &[u8]) -> Option<OpeningClear> {
    let (signed, signature) = bytes.split_last_chunk::<SIGNATURE>()?;
    let mut reading = Reading(signed);
    reading.exactly(VERSION)?;
    if DocumentBytes(reading.array()?) != document {
        return None;
    }
    let epoch = reading.record_id()?;
    let key = VerifyingKey(reading.array()?);
    key.verifies(kind, signed, signature).then(|| OpeningClear {
        id: opening_id(&key),
        epoch,
        key,
    })
}

/// The opening record `bytes`, which [`check_opening`] checked, opened with `keys`, those of its epoch. `None` when they don't open
/// it: then nobody made it who had them, or they are those of somebody who may only look.
#[must_use]
pub fn open_opening(bytes: &[u8], keys: &EpochKeys) -> Option<OpenedOpening> {
    let (signed, _) = bytes.split_last_chunk::<SIGNATURE>()?;
    let (clear, sealed) = signed.split_at_checked(CLEAR)?;
    let key = VerifyingKey(*clear.last_chunk()?);
    let opened = keys
        .object_key(SealedKind::OpeningRecord, &opening_id(&key))?
        .open(clear, sealed)?;
    let (record, &signature) = opened.split_last_chunk()?;
    Some(OpenedOpening {
        record: decoded(record)?,
        clear: clear.to_vec(),
        signature,
    })
}
