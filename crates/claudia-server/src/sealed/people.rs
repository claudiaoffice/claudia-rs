//! A sealed people record (D3197, D3275). It is sealed with a key of its own, and that key with the people key of each epoch whose
//! holders may read it. So the record that begins an epoch can be read by who had one of those it follows.
//!
//! | Bytes | What |
//! | --- | --- |
//! | 1 | The version |
//! | 32 | The record's id: the hash of its signed content, by which other records name it |
//! | 2 | How many epochs follow. None for the records a document is founded with: they stand before any epoch, and the first one's keys open them |
//! | 32 each | The epochs |
//! | 60 each | The record's key, sealed for each of them; one for the first epoch |
//! | | Sealed: the length of the signed record, the record, and zeros up to a multiple of 256 |
//!
//! Whoever reads a record can seal it again, into other bytes. Its id stays the same, so that one acceptance can't be made into two.

use claudia_core::storage::PeopleRecordId;
use claudia_encrypt::{EpochKeys, Error, ObjectKey, SEALED_KEY, SealedKind, sha256};
use zeroize::Zeroizing;

use super::reading::Reading;
use super::{DocumentBytes, VERSION};

/// What is sealed is filled up to a multiple of this, so that its size says little.
const FILLED_UP_TO: usize = 256;

/// The most epochs one record is sealed for: as many as were ever begun at once, and more.
const EPOCHS: usize = 64;

/// What everybody can read of a sealed people record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeopleClear {
    /// Its id, as it says: checked as it is opened.
    pub id: PeopleRecordId,
    /// The epochs whose keys open it; none for one the document was founded with.
    pub epochs: Vec<PeopleRecordId>,
}

/// What opening a people record gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenedRecord {
    /// The signed record.
    Record(Zeroizing<Vec<u8>>),
    /// None of the keys here opens it, and one of its epochs' is lacking.
    LacksKey,
    /// It is none, whatever else comes: the keys of all its epochs are here, and none opens the record it says it is.
    Broken,
}

/// The signed people record `record` of `document`, sealed for each of `epochs`, or, as the document is founded, with the keys of the
/// first one, whose record is not made yet.
///
/// # Errors
///
/// When the system gives no random numbers.
pub fn seal_people_record(
    document: DocumentBytes,
    record: &[u8],
    epochs: &[(Option<PeopleRecordId>, &EpochKeys)],
) -> Result<Vec<u8>, Error> {
    let id = PeopleRecordId(sha256(record));
    let key = ObjectKey::draw()?;
    let named: Vec<PeopleRecordId> = epochs.iter().filter_map(|(epoch, _)| *epoch).collect();
    let mut bytes = vec![VERSION];
    bytes.extend(id.0);
    // At most `EPOCHS`, which its maker sees to: of more, nobody would take it.
    bytes.extend(u16::try_from(named.len()).unwrap_or(u16::MAX).to_be_bytes());
    for epoch in &named {
        bytes.extend(epoch.0);
    }
    let beside = [&document.0[..], &id.0].concat();
    for (_, keys) in epochs {
        if let Some(epochs_key) = keys.object_key(SealedKind::PeopleRecord, &id.0) {
            bytes.extend(epochs_key.seal_key(&beside, &key)?);
        }
    }
    let length = u32::try_from(record.len()).unwrap_or(u32::MAX);
    let mut content = Zeroizing::new([&length.to_be_bytes()[..], record].concat());
    let filled_up = content.len().next_multiple_of(FILLED_UP_TO);
    content.resize(filled_up, 0);
    bytes.extend(key.seal(&beside, &content)?);
    Ok(bytes)
}

/// The parts of a sealed record: what is in the clear, its key as each epoch has it, and what is sealed.
type Parts<'a> = (PeopleClear, Vec<[u8; SEALED_KEY]>, &'a [u8]);

fn parts(bytes: &[u8]) -> Option<Parts<'_>> {
    let mut reading = Reading(bytes);
    reading.exactly(VERSION)?;
    let id = reading.record_id()?;
    let count = reading.count().filter(|&count| count <= EPOCHS)?;
    let epochs = (0..count).map(|_| reading.record_id()).collect::<Option<_>>()?;
    let keys = (0..count.max(1)).map(|_| reading.array()).collect::<Option<_>>()?;
    Some((PeopleClear { id, epochs }, keys, reading.0))
}

/// What everybody can read of the sealed record `bytes`; `None` when they are none.
#[must_use]
pub fn read_people_record(bytes: &[u8]) -> Option<PeopleClear> {
    parts(bytes).map(|(clear, ..)| clear)
}

/// The record `bytes` of `document`, opened with the keys that `keys_of` gives for one of its epochs, or, for a record the document was
/// founded with, with one of `any`, all the keys here.
pub fn open_people_record<'k>(
    document: DocumentBytes,
    bytes: &[u8],
    keys_of: impl Fn(PeopleRecordId) -> Option<&'k EpochKeys>,
    any: impl IntoIterator<Item = &'k EpochKeys>,
) -> OpenedRecord {
    let Some((clear, sealed_keys, sealed)) = parts(bytes) else {
        return OpenedRecord::Broken;
    };
    let beside = [&document.0[..], &clear.id.0].concat();
    let open = |keys: &EpochKeys, sealed_key: &[u8]| {
        let key = keys.object_key(SealedKind::PeopleRecord, &clear.id.0)?;
        let content = key.open_key(&beside, sealed_key)?.open(&beside, sealed)?;
        record_in(&content).filter(|record| sha256(record) == clear.id.0)
    };
    if clear.epochs.is_empty() {
        // Which epoch is the first isn't known before these records are read: that one key doesn't open it says nothing.
        let mut opened = any.into_iter().filter_map(|keys| open(keys, sealed_keys.first()?));
        return opened.next().map_or(OpenedRecord::LacksKey, OpenedRecord::Record);
    }
    let mut lacks_one = false;
    for (&epoch, sealed_key) in clear.epochs.iter().zip(&sealed_keys) {
        match keys_of(epoch) {
            None => lacks_one = true,
            Some(keys) => {
                if let Some(record) = open(keys, sealed_key) {
                    return OpenedRecord::Record(record);
                }
            }
        }
    }
    // Its maker may have sealed it falsely for some epochs only: while one is lacking, it may still turn out to be right.
    if lacks_one {
        OpenedRecord::LacksKey
    } else {
        OpenedRecord::Broken
    }
}

/// The record in `content`, without what fills it up.
fn record_in(content: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let mut reading = Reading(content);
    let length = reading.length()?;
    let record = reading.bytes(length)?;
    Some(Zeroizing::new(record.to_vec()))
}
