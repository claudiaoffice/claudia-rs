//! What somebody who is signed in writes of the people and the keys of a document (D3264, D3275, D3360): records sealed for whom they are for,
//! and the lines that give an epoch's keys.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::people::{EpochForWriting, Epochs, KeyHolders, People, PeopleChange, PeopleRecord};
use claudia_core::replication::AuthorId;
use claudia_core::storage::{EpochKeysHash, PeopleRecordId};
use claudia_encrypt::{
    AccessKey, EntryMarks, EpochKeyHashes, EpochKeys, Error, KeyHolder, PUBLIC_KEY, ReceivingPublicKey, Secret,
    SigningKeyPair,
};

use super::document_keys::PeoplePart;
use super::epoch_keys::{EpochKeysLine, NewEpoch, hash_of_line};
use super::people::{EPOCHS, seal_people_record};
use super::seals::Keyring;
use crate::people_records;

/// The most epochs one new epoch follows.
const FOLLOWED: usize = EPOCHS / 2;
const _: () = assert!(FOLLOWED <= EPOCHS, "a record is sealed for all it follows");

/// A line with keys, and the record that names it: the line goes first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Given {
    /// The line.
    pub line: Vec<u8>,
    /// The record.
    pub record: Vec<u8>,
}

/// The epochs of a document as a user with their keys has them, by the people records here: worked out anew once these or the keys change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpochsNow {
    epochs: Epochs,
    held: BTreeSet<PeopleRecordId>,
    /// What the user does to write; `None` when they can't for now.
    pub to_write: Option<EpochForWriting>,
    /// The epoch that presence and previews are sealed with; `None` when somebody who is out can have the keys of all.
    pub for_places: Option<PeopleRecordId>,
    /// What the user does so that everybody who counts reads everything.
    pub to_give: Option<EpochForWriting>,
}

impl EpochsNow {
    /// Those of `part` for `user`, `people` being those it makes; `None` when these are of another document.
    #[must_use]
    pub fn of(part: &PeoplePart, people: &People, user: AuthorId) -> Option<Self> {
        let read = part.read();
        let epochs = Epochs::without_links(people, &read.records, read.keys.unopened())?;
        let held = read.keys.held();
        let to_write = epochs.for_writing(user, &held);
        let for_places = match to_write {
            Some(EpochForWriting::Use(epoch)) => Some(epoch),
            _ => epochs.newest_safe(&held),
        };
        Some(Self {
            to_write,
            for_places,
            to_give: epochs.to_give(user, &held),
            epochs,
            held,
        })
    }

    /// What is to be done now, before writing or giving keys; `None` when nothing is.
    #[must_use]
    pub fn to_do(&self) -> Option<&EpochForWriting> {
        let first = self.to_write.as_ref();
        first
            .filter(|does| !matches!(does, EpochForWriting::Use(_)))
            .or(self.to_give.as_ref())
    }

    /// Puts the keys of `part` on `keyring`, and which are written with. While somebody can't write, what their claudia still has to finish, such as
    /// the end of typing from before, is sealed as before.
    pub fn hang_on(&self, part: &PeoplePart, keyring: &Keyring) {
        let keys = &part.read().keys;
        let all = keys.epochs().filter_map(|id| Some((id, keys.of(id)?.clone())));
        let newest = || self.epochs.to_follow(&self.held).first().copied();
        let writes = match &self.to_write {
            Some(EpochForWriting::Use(epoch)) => Some(*epoch),
            _ => keyring.writes().or_else(newest),
        };
        keyring.set(all.collect(), writes);
    }

    /// The newest epochs here, with their keys: those a record made now is sealed for, but for one that gives keys.
    fn newest<'a>(&self, part: &'a PeoplePart) -> Vec<(PeopleRecordId, &'a EpochKeys)> {
        // More than a record can be sealed for come together as they are followed (`give`).
        keys_of(part, self.epochs.to_follow(&self.held).into_iter().take(EPOCHS))
    }

    /// The lines that give the keys of the newest epochs to whoever has `own` in their slot, by the epoch: for a new code, and for who comes in
    /// with one (D3360).
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn own_entries(&self, part: &PeoplePart, own: &Secret) -> Result<BTreeMap<PeopleRecordId, Vec<u8>>, Error> {
        let mut lines = BTreeMap::new();
        for (id, keys) in self.newest(part) {
            if let Some(epoch) = self.epochs.get(id) {
                let line = EpochKeysLine::for_oneself(EpochKeyHashes(epoch.key_hashes), keys, own)?;
                lines.insert(id, line.to_bytes());
            }
        }
        Ok(lines)
    }

    /// `record`, signed with `signer` and sealed for the newest epochs; `None` when there are none here, or too many.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn seal(
        &self,
        part: &PeoplePart,
        record: &PeopleRecord,
        signer: &SigningKeyPair,
    ) -> Result<Option<Vec<u8>>, Error> {
        sealed(part, record, signer, &self.newest(part))
    }

    /// What `does` says, made by who signs with `signer`, by `people`; `None` when it gives nothing, or its keys are not here.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn give(
        &self,
        does: &EpochForWriting,
        part: &PeoplePart,
        people: &People,
        signer: &SigningKeyPair,
    ) -> Result<Option<Given>, Error> {
        let marks = EntryMarks::draw()?;
        let mut sealed_for = does.clone();
        let (line, change) = match does {
            EpochForWriting::Use(_) => return Ok(None),
            EpochForWriting::Share { epoch, with } => {
                let Some(keys) = part.read().keys.of(*epoch) else {
                    return Ok(None);
                };
                let Some(line) = line_for(keys, with, &marks, None)? else {
                    return Ok(None);
                };
                let change = PeopleChange::EpochShared {
                    epoch: *epoch,
                    keys: hash_of_line(&line),
                    marks: marks.0,
                };
                (line, change)
            }
            EpochForWriting::Begin(follows) => {
                // The rest is followed by the next one: the record is sealed for all it follows, and perhaps for some more.
                let follows: BTreeSet<_> = follows.iter().copied().take(FOLLOWED).collect();
                sealed_for = EpochForWriting::Begin(follows.clone());
                let older = keys_of(part, follows.iter().copied());
                let older: Vec<&EpochKeys> = older.into_iter().map(|(_, keys)| keys).collect();
                let (keys, access_key) = (EpochKeys::draw()?, AccessKey::draw()?);
                let new = NewEpoch {
                    follows: &older,
                    access_key: &access_key,
                    // Devices are named once the access key is used (Taiga #1226, part 5).
                    devices: &[],
                };
                let line = line_for(&keys, self.epochs.key_holders(), &marks, Some(new))?;
                let (Some(line), Some(hashes)) = (line, keys.hashes()) else {
                    return Ok(None);
                };
                let change = PeopleChange::EpochBegun {
                    follows,
                    key_hashes: hashes.0,
                    access_key_hash: access_key.hash(),
                    keys: hash_of_line(&line),
                    marks: marks.0,
                };
                (line, change)
            }
        };
        let record = PeopleRecord {
            signer: people_records::public_key(signer),
            knew: people.owners_heads().clone(),
            change,
        };
        let epochs = keys_of(part, self.epochs.sealed_for(&sealed_for, &self.held));
        let record = sealed(part, &record, signer, &epochs)?;
        Ok(record.map(|record| Given { line, record }))
    }
}

/// The hashes by which a record names `lines`, by the epoch.
#[must_use]
pub fn hashes_of(lines: &BTreeMap<PeopleRecordId, Vec<u8>>) -> BTreeMap<PeopleRecordId, EpochKeysHash> {
    lines.iter().map(|(&epoch, line)| (epoch, hash_of_line(line))).collect()
}

/// `epochs` with the keys of each that is here.
fn keys_of(part: &PeoplePart, epochs: impl IntoIterator<Item = PeopleRecordId>) -> Vec<(PeopleRecordId, &EpochKeys)> {
    let keys = &part.read().keys;
    let with_keys = epochs.into_iter().filter_map(|id| Some((id, keys.of(id)?)));
    with_keys.collect()
}

fn sealed(
    part: &PeoplePart,
    record: &PeopleRecord,
    signer: &SigningKeyPair,
    epochs: &[(PeopleRecordId, &EpochKeys)],
) -> Result<Option<Vec<u8>>, Error> {
    let epochs: Vec<_> = epochs.iter().map(|&(id, keys)| (Some(id), keys)).collect();
    seal_people_record(
        part.document(),
        &people_records::signed(record, signer)?,
        &epochs,
        signer,
    )
}

/// The line that gives `keys` to `holders`. Who may only look gets all four too, until there is a view to give them (Taiga #1230).
fn line_for(
    keys: &EpochKeys,
    holders: &KeyHolders,
    marks: &EntryMarks,
    new: Option<NewEpoch<'_>>,
) -> Result<Option<Vec<u8>>, Error> {
    // Checked as the records that name them were read.
    let receiving = holders
        .keys()
        .filter_map(|keys| <[u8; PUBLIC_KEY]>::try_from(keys.receiving.0.as_slice()).ok())
        .map(ReceivingPublicKey);
    let receiving: Vec<_> = receiving.collect();
    let holders: Vec<_> = receiving.iter().map(|key| (KeyHolder::Receiving(key), keys)).collect();
    Ok(EpochKeysLine::of(keys, &holders, marks, new)?.map(|line| line.to_bytes()))
}
