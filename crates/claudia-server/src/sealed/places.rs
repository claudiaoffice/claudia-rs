//! Presence and previews between devices (D3162, D3196): where somebody is, and what they are typing. They are sealed with the steps'
//! key and signed by the opening, and are in no file. What they are for and their number travel beside them in the clear, by which
//! every device keeps only the latest.
//!
//! | Bytes | What |
//! | --- | --- |
//! | 1 | The version |
//! | 32 | The epoch |
//! | | Sealed: the body (D3175) |
//! | 96 | The opening's signature, over where it belongs, what it is for, its number, and the bytes before |
//!
//! Between devices the record of the opening goes before it, with its length in two bytes: who only looks has written nothing, so that their opening's
//! record is in no file, and a preview often comes before the claim it is for.

use claudia_core::storage::PeopleRecordId;
use claudia_encrypt::{EpochKeys, Error, OpeningKey, SIGNATURE, SealedKind, SignedKind, VerifyingKey};
use zeroize::Zeroizing;

use super::reading::Reading;
use super::{Place, VERSION};

/// What stands beside the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedPlace {
    /// The presence of the opening.
    Presence {
        /// Its number, which grows.
        number: u64,
    },
    /// The preview of one of the opening's claims.
    Preview {
        /// The claim's counter.
        claim: u64,
        /// Its number, which grows.
        number: u64,
    },
}

impl SharedPlace {
    fn kinds(self) -> (SealedKind, SignedKind) {
        match self {
            Self::Presence { .. } => (SealedKind::Presence, SignedKind::Presence),
            Self::Preview { .. } => (SealedKind::Preview, SignedKind::Preview),
        }
    }

    fn bytes(self) -> Vec<u8> {
        match self {
            Self::Presence { number } => number.to_be_bytes().to_vec(),
            Self::Preview { claim, number } => [claim.to_be_bytes(), number.to_be_bytes()].concat(),
        }
    }
}

/// A presence or preview as it travels, taken apart once its signature was checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SealedPlace<'a> {
    /// The epoch it is sealed with.
    pub epoch: PeopleRecordId,
    sealed: &'a [u8],
}

/// `sealed`, a presence or preview, as it goes to other devices: after `record`, that of its opening. `None` when that is no record, as it is too long.
#[must_use]
pub fn with_record(record: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    let length = u16::try_from(record.len()).ok()?.to_be_bytes();
    Some([&length[..], record, sealed].concat())
}

/// The record and the presence or preview in `bytes`, which [`with_record`] made.
#[must_use]
pub fn split_record(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = bytes.split_first_chunk()?;
    rest.split_at_checked(usize::from(u16::from_be_bytes(*length)))
}

/// `body` for `what`, sealed with `keys`, those of the epoch `epoch`, and signed by `opening`, which is at `place`. `None` when the
/// keys are those of somebody who may only look.
///
/// # Errors
///
/// When the system gives no random numbers.
pub fn seal_place(
    what: SharedPlace,
    body: &[u8],
    place: &Place,
    (epoch, keys): (PeopleRecordId, &EpochKeys),
    opening: &OpeningKey,
) -> Result<Option<Vec<u8>>, Error> {
    let (kind, signed) = what.kinds();
    let Some(key) = keys.object_key(kind, &place.opening) else {
        return Ok(None);
    };
    let beside = beside(what, place, epoch);
    let mut bytes = [&[VERSION], &epoch.0[..]].concat();
    let sealed = key.seal(&beside, body)?;
    let signature = opening.sign(signed, &[&beside[..], &sealed].concat())?;
    bytes.extend(sealed);
    bytes.extend(signature);
    Ok(Some(bytes))
}

fn beside(what: SharedPlace, place: &Place, epoch: PeopleRecordId) -> Vec<u8> {
    [&place.bytes()[..], &what.bytes(), &[VERSION], &epoch.0].concat()
}

/// The presence or preview `bytes` for `what`, if the opening at `place`, which signs with `key`, made it.
#[must_use]
pub fn check_place<'a>(
    what: SharedPlace,
    bytes: &'a [u8],
    place: &Place,
    key: &VerifyingKey,
) -> Option<SealedPlace<'a>> {
    let (said, signature) = bytes.split_last_chunk::<SIGNATURE>()?;
    let mut reading = Reading(said);
    reading.exactly(VERSION)?;
    let epoch = reading.record_id()?;
    let sealed = reading.0;
    let signed = [&beside(what, place, epoch)[..], sealed].concat();
    key.verifies(what.kinds().1, &signed, signature)
        .then_some(SealedPlace { epoch, sealed })
}

/// The body of `sealed`, for `what` at `place`, opened with `keys`, those of its epoch; `None` when they don't open it.
#[must_use]
pub fn open_place(
    what: SharedPlace,
    sealed: &SealedPlace<'_>,
    place: &Place,
    keys: &EpochKeys,
) -> Option<Zeroizing<Vec<u8>>> {
    let key = keys.object_key(what.kinds().0, &place.opening)?;
    key.open(&beside(what, place, sealed.epoch), sealed.sealed)
}
