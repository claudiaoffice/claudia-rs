//! The line of a document's file that gives an epoch's keys to those who may have them (D3193, D3275). All in it is bound to the hashes of
//! the keys. A people record names the line by the hash of its bytes, so that nobody can pass off another.
//!
//! | Bytes | What |
//! | --- | --- |
//! | 1 | The version |
//! | 128 | The hashes of the four keys. The keys are random, so nobody learns anything by them |
//! | 2, then 262 each | The entries (D3263), each after 8 bytes by which its holder finds it |
//! | 2, then 368 each | The epochs before, each the hashes of its keys and the keys, sealed with these |
//! | 1, then 60 | One and the access key, sealed with the people key; or zero |
//! | 2, then 145 each | The access key for each device |

use claudia_core::storage::EpochKeysHash;
use claudia_encrypt::{
    AccessKey, EPOCH_ENTRY, EntryKey, EntryMarks, EpochKeyHashes, EpochKeys, Error, KeyHolder, OLDER_EPOCH_KEYS,
    ReceivingKeyPair, ReceivingPublicKey, SEALED_ACCESS_KEY, SEALED_KEY, Secret, epoch_entries, open_epoch_entry,
    sha256,
};

use super::VERSION;
use super::reading::Reading;

/// The most entries, epochs before and devices of one line: more than a document has users or was ever changed at once.
const AT_MOST: usize = 4096;

/// One line, taken apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpochKeysLine {
    /// The hashes of the keys it gives.
    pub hashes: EpochKeyHashes,
    entries: Vec<[u8; EPOCH_ENTRY]>,
    older: Vec<(EpochKeyHashes, [u8; OLDER_EPOCH_KEYS])>,
    access_key: Option<[u8; SEALED_KEY]>,
    devices: Vec<[u8; SEALED_ACCESS_KEY]>,
}

/// What an epoch has that is just begun, beside its keys.
#[derive(Debug, Clone, Copy)]
pub struct NewEpoch<'a> {
    /// The keys of the epochs it follows: whoever has its own can read back.
    pub follows: &'a [&'a EpochKeys],
    /// Its access key.
    pub access_key: &'a AccessKey,
    /// What the devices receive keys with that are to have it also while the document is locked there.
    pub devices: &'a [ReceivingPublicKey],
}

/// The hash by which people records name the line of `bytes`.
#[must_use]
pub fn hash_of_line(bytes: &[u8]) -> EpochKeysHash {
    EpochKeysHash(sha256(bytes))
}

impl EpochKeysLine {
    /// The line that gives `keys` to `holders`, each the keys beside them, for an epoch just begun, or, without `new`, for one that is
    /// there and lacked them. `marks` are what the record that names the line says too. `None` when one of the keys are those of somebody who may only look, who can't give them.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn of(
        keys: &EpochKeys,
        holders: &[(KeyHolder<'_>, &EpochKeys)],
        marks: &EntryMarks,
        new: Option<NewEpoch<'_>>,
    ) -> Result<Option<Self>, Error> {
        let Some(hashes) = keys.hashes() else {
            return Ok(None);
        };
        let entries = epoch_entries(&hashes, holders, marks)?;
        let mut line = Self {
            // Each is as long as every entry is.
            entries: entries
                .iter()
                .filter_map(|entry| entry.as_slice().try_into().ok())
                .collect(),
            older: Vec::new(),
            access_key: None,
            devices: Vec::new(),
            hashes,
        };
        let Some(new) = new else {
            return Ok(Some(line));
        };
        for older in new.follows {
            let (Some(hashes), Some(sealed)) = (older.hashes(), keys.seal_older(older)?) else {
                return Ok(None);
            };
            line.older.push((hashes, sealed));
        }
        line.access_key = Some(new.access_key.seal_with(keys, &line.hashes)?);
        for device in new.devices {
            line.devices.extend(new.access_key.seal_for(device, &line.hashes)?);
        }
        // So that their order says nothing of whose they are.
        line.devices.sort_unstable();
        Ok(Some(line))
    }

    /// The line that gives `keys`, those of the epoch whose keys have `hashes`, by the secret `own` in a key slot: to whoever comes in, by
    /// themselves, also who may only look; and to a new code, by whoever invites, who gives those of a viewer if it lets in one
    /// ([`EpochKeys::for_viewer`]). So everybody begins to read without trying a key pair.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn for_oneself(hashes: EpochKeyHashes, keys: &EpochKeys, own: &Secret) -> Result<Self, Error> {
        let entries = epoch_entries(&hashes, &[(KeyHolder::Own(own), keys)], &EntryMarks::draw()?)?;
        Ok(Self {
            entries: entries
                .iter()
                .filter_map(|entry| entry.as_slice().try_into().ok())
                .collect(),
            older: Vec::new(),
            access_key: None,
            devices: Vec::new(),
            hashes,
        })
    }

    /// Its bytes.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let count = |number: usize| u16::try_from(number).unwrap_or(u16::MAX).to_be_bytes();
        let mut bytes = vec![VERSION];
        bytes.extend(self.hashes.0.as_flattened());
        bytes.extend(count(self.entries.len()));
        bytes.extend(self.entries.as_flattened());
        bytes.extend(count(self.older.len()));
        for (hashes, sealed) in &self.older {
            bytes.extend(hashes.0.as_flattened());
            bytes.extend(sealed);
        }
        bytes.push(u8::from(self.access_key.is_some()));
        bytes.extend(self.access_key.iter().flatten());
        bytes.extend(count(self.devices.len()));
        bytes.extend(self.devices.as_flattened());
        bytes
    }

    /// The line of `bytes`; `None` when they are none.
    #[must_use]
    pub fn of_bytes(bytes: &[u8]) -> Option<Self> {
        let mut reading = Reading(bytes);
        reading.exactly(VERSION)?;
        let hashes = key_hashes(&mut reading)?;
        let entries = several(&mut reading, super::reading::Reading::array)?;
        let older = several(&mut reading, |reading| Some((key_hashes(reading)?, reading.array()?)))?;
        let access_key = match reading.array()? {
            [0] => None,
            [1] => Some(reading.array()?),
            _ => return None,
        };
        let devices = several(&mut reading, super::reading::Reading::array)?;
        reading.end()?;
        Some(Self {
            hashes,
            entries,
            older,
            access_key,
            devices,
        })
    }

    /// The keys that one of its entries holds for whoever has `key`, checked against the hashes.
    #[must_use]
    pub fn open(&self, key: EntryKey<'_>) -> Option<EpochKeys> {
        open_epoch_entry(&self.entries, &self.hashes, key)
    }

    /// The keys of the epochs before, as far as `keys`, those the line gives, open them; each checked against its hashes.
    pub fn open_older(&self, keys: &EpochKeys) -> impl Iterator<Item = (&EpochKeyHashes, EpochKeys)> {
        let opened =
            move |(hashes, sealed): &'_ (EpochKeyHashes, [u8; OLDER_EPOCH_KEYS])| keys.open_older(hashes, sealed);
        self.older
            .iter()
            .filter_map(move |older| Some((&older.0, opened(older)?)))
    }

    /// The access key, as `keys`, those the line gives, open it. Whether it is the epoch's shows by the hash its record says.
    #[must_use]
    pub fn access_key(&self, keys: &EpochKeys) -> Option<AccessKey> {
        AccessKey::open_with(keys, &self.hashes, self.access_key.as_ref()?)
    }

    /// The access key, as the device that receives keys with `device` gets it while the document is locked there.
    #[must_use]
    pub fn access_key_for(&self, device: &ReceivingKeyPair) -> Option<AccessKey> {
        let mut opened = (self.devices.iter()).filter_map(|sealed| AccessKey::open(device, &self.hashes, sealed));
        opened.next()
    }
}

fn key_hashes(reading: &mut Reading<'_>) -> Option<EpochKeyHashes> {
    let hashes = [reading.array()?, reading.array()?, reading.array()?, reading.array()?];
    Some(EpochKeyHashes(hashes))
}

/// As many things as the next number says, each read by `read`.
fn several<'a, T>(reading: &mut Reading<'a>, mut read: impl FnMut(&mut Reading<'a>) -> Option<T>) -> Option<Vec<T>> {
    let count = reading.count().filter(|&count| count <= AT_MOST)?;
    (0..count).map(|_| read(reading)).collect()
}
