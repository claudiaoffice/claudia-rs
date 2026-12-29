//! The keys of a document as one user has them, and its people records, opened (D3193, D3275).
//!
//! Which keys are right is said by the records, and these open only with the keys. What gets it going is that everybody has one entry
//! that opens with the secret in their own key slot, from founding the document or from coming in; a code has one from whoever invites. Its keys open the first records. The
//! record that begins an epoch opens with the keys of any epoch it follows, and names the line with the new keys. So a device gets from
//! one epoch to the next, and tries its key pair, which takes long, only on lines that a record names, and there only on its own entry.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::people::{PeopleChange, PeopleRecord};
use claudia_core::storage::{EpochKeysHash, PeopleRecordId};
use claudia_encrypt::{
    AccessKey, EntryKey, EntryMarks, EpochKeyHashes, EpochKeys, ReceivingKeyPair, Secret, VerifyingKey, sha256,
};

use super::DocumentBytes;
use super::epoch_keys::{EpochKeysLine, hash_of_line};
use super::people::{OpenedRecord, SealedRecord, open_people_record};
use crate::people_records;

/// What a user's key slot holds that opens a document's keys.
#[derive(Debug)]
pub struct OwnKeys {
    /// The secret for what is the user's own.
    pub secret: Secret,
    /// The pairs they receive keys with: their own, and until they are confirmed that of their invitation.
    pub receiving: Vec<ReceivingKeyPair>,
}

/// The people part of a document's file as it is kept, sealed.
#[derive(Debug, Clone, Copy)]
pub struct KeptBytes<'a> {
    /// The lines that give the epochs' keys.
    pub epoch_keys: &'a [Vec<u8>],
    /// The people records.
    pub records: &'a [Vec<u8>],
}

/// The keys of a document that a user has.
#[derive(Debug, Default)]
pub struct DocumentKeys {
    /// Those of each epoch, by the id of the record that began it, checked against the hashes there.
    epochs: BTreeMap<PeopleRecordId, EpochKeys>,
    access_keys: BTreeMap<PeopleRecordId, AccessKey>,
    /// What each says to follow and doesn't open, where its line is here.
    unopened: BTreeMap<PeopleRecordId, BTreeSet<PeopleRecordId>>,
}

impl DocumentKeys {
    /// The keys of the epoch `epoch`, if they are here.
    #[must_use]
    pub fn of(&self, epoch: PeopleRecordId) -> Option<&EpochKeys> {
        self.epochs.get(&epoch)
    }

    /// Every epoch whose keys are here, whether or not they open those it follows.
    pub fn epochs(&self) -> impl Iterator<Item = PeopleRecordId> + '_ {
        self.epochs.keys().copied()
    }

    /// The access key of the epoch `epoch`, if it is here.
    #[must_use]
    pub fn access_key(&self, epoch: PeopleRecordId) -> Option<&AccessKey> {
        self.access_keys.get(&epoch)
    }

    /// The epochs whose keys are here, for [`Epochs`](claudia_core::people::Epochs). Only those of which it is known whether they open what
    /// they follow, which the line with their keys says: that may still be on its way.
    #[must_use]
    pub fn held(&self) -> BTreeSet<PeopleRecordId> {
        let known = self.epochs.keys().filter(|id| self.unopened.contains_key(id));
        known.copied().collect()
    }

    /// Of each epoch [`held`](Self::held), those it says to follow and its keys don't open, for
    /// [`Epochs::without_links`](claudia_core::people::Epochs::without_links).
    #[must_use]
    pub fn unopened(&self) -> &BTreeMap<PeopleRecordId, BTreeSet<PeopleRecordId>> {
        &self.unopened
    }
}

/// The people part of a document, as far as a user can read it.
#[derive(Debug, Default)]
pub struct ReadPeople {
    /// Their keys.
    pub keys: DocumentKeys,
    /// The records, each once and its signature checked. Which of them count is for [`People`](claudia_core::people::People) to say.
    pub records: BTreeMap<PeopleRecordId, PeopleRecord>,
    /// The hashes of the bytes that are no record, whatever else comes, or one that is here already in other bytes: to be dropped for good.
    /// One that opens and that this version can't read is none of them, as a later version may.
    pub to_drop: BTreeSet<[u8; 32]>,
}

impl ReadPeople {
    /// What a user who has `own` can read of `kept`, the people part of `document`.
    #[must_use]
    pub fn of(document: DocumentBytes, own: &OwnKeys, kept: KeptBytes<'_>) -> Self {
        let mut reading = Reading::of(own, kept);
        while reading.open_records(document) | reading.open_named_lines(own) {}
        reading.end()
    }
}

/// Reading that goes on.
struct Reading {
    lines: BTreeMap<EpochKeysHash, EpochKeysLine>,
    /// All keys that opened, by their hashes. Each fits them, but only a record says that they are an epoch's.
    opened: BTreeMap<EpochKeyHashes, EpochKeys>,
    /// The hashes of the keys of each epoch, by the records.
    begun: BTreeMap<PeopleRecordId, EpochKeyHashes>,
    /// The keys that opened since the records were last gone through: those a document is founded with don't say which opens them, so each
    /// key is tried on them once.
    fresh: Vec<EpochKeyHashes>,
    /// The lines that records name and whose entries were not tried yet, and what these are marked with.
    named: BTreeMap<EpochKeysHash, EntryMarks>,
    /// The bytes not opened yet, by their hashes, so that of one record in several bytes most devices keep the same.
    waiting: BTreeMap<[u8; 32], Vec<u8>>,
    read: ReadPeople,
}

impl Reading {
    fn of(own: &OwnKeys, kept: KeptBytes<'_>) -> Self {
        let lines: BTreeMap<_, _> = kept
            .epoch_keys
            .iter()
            .filter_map(|bytes| Some((hash_of_line(bytes), EpochKeysLine::of_bytes(bytes)?)))
            .collect();
        let mut reading = Self {
            opened: BTreeMap::new(),
            begun: BTreeMap::new(),
            fresh: Vec::new(),
            named: BTreeMap::new(),
            waiting: kept
                .records
                .iter()
                .map(|bytes| (sha256(bytes), bytes.clone()))
                .collect(),
            read: ReadPeople::default(),
            lines: BTreeMap::new(),
        };
        // Trying the own secret costs next to nothing, so no record has to name the line.
        let first: Vec<_> = (lines.values())
            .filter_map(|line| Some((line.hashes.clone(), line.open(EntryKey::Own(&own.secret))?)))
            .collect();
        reading.lines = lines;
        for (hashes, keys) in first {
            reading.take_in(hashes, keys);
        }
        reading
    }

    /// Takes in `keys`, which fit `hashes`, and those of every epoch before that they open, whose own lines may still be on their way.
    fn take_in(&mut self, hashes: EpochKeyHashes, keys: EpochKeys) {
        let mut next = vec![(hashes, keys)];
        while let Some((hashes, keys)) = next.pop() {
            let had = self.opened.get(&hashes);
            // Somebody who may only look and edits now opens more of them than before.
            if had.is_some_and(|had| had.hashes().is_some() || keys.hashes().is_none()) {
                continue;
            }
            for line in self.lines.values().filter(|line| line.hashes == hashes) {
                let older = line.open_older(&keys);
                next.extend(older.map(|(hashes, older)| (hashes.clone(), older)));
            }
            self.fresh.push(hashes.clone());
            self.opened.insert(hashes, keys);
        }
    }

    /// Opens every record that the keys here open, and says whether there was one.
    fn open_records(&mut self, document: DocumentBytes) -> bool {
        let mut any = false;
        let fresh = std::mem::take(&mut self.fresh);
        for (hash, bytes) in std::mem::take(&mut self.waiting) {
            let keys_of = |epoch| self.opened.get(self.begun.get(&epoch)?);
            match open_people_record(
                document,
                &bytes,
                keys_of,
                fresh.iter().filter_map(|hashes| self.opened.get(hashes)),
            ) {
                OpenedRecord::Waits => {
                    self.waiting.insert(hash, bytes);
                }
                OpenedRecord::Broken => {
                    self.read.to_drop.insert(hash);
                }
                OpenedRecord::Record(opened) => {
                    any = true;
                    self.keep(hash, &opened);
                }
            }
        }
        any
    }

    /// Keeps the record in `opened`, whose sealed bytes have `hash`, if this version reads it and it is not here yet.
    fn keep(&mut self, hash: [u8; 32], opened: &SealedRecord) {
        let Some(record) = people_records::read(&opened.signed) else {
            if people_records::is_falsely_signed(&opened.signed) {
                self.read.to_drop.insert(hash);
            }
            return;
        };
        let signer = record.signer.0.as_slice().try_into().map(VerifyingKey);
        let id = people_records::id_of(&opened.signed);
        if !signer.is_ok_and(|signer| opened.is_sealed_by(&signer)) || self.read.records.contains_key(&id) {
            self.read.to_drop.insert(hash);
            return;
        }
        match &record.change {
            PeopleChange::EpochBegun {
                key_hashes,
                keys,
                marks,
                ..
            } => {
                self.begun.insert(id, EpochKeyHashes(*key_hashes));
                self.named.insert(*keys, EntryMarks(*marks));
            }
            PeopleChange::EpochShared { keys, marks, .. } => {
                self.named.insert(*keys, EntryMarks(*marks));
            }
            _ => {}
        }
        self.read.records.insert(id, record);
    }

    /// Tries the user's key pairs on the lines that records name, and says whether that opened keys that were not here.
    fn open_named_lines(&mut self, own: &OwnKeys) -> bool {
        let mut any = false;
        for (named, marks) in std::mem::take(&mut self.named) {
            let Some(line) = self.lines.get(&named) else {
                continue;
            };
            let had = self.opened.get(&line.hashes);
            if had.is_some_and(|had| had.hashes().is_some()) {
                continue;
            }
            let pairs = own.receiving.iter();
            let opened = pairs.filter_map(|pair| line.open(EntryKey::Receiving(pair, &marks)));
            let more = opened.max_by_key(|keys| keys.hashes().is_some());
            if let Some(keys) = more.filter(|keys| had.is_none_or(|had| had != keys)) {
                any = true;
                let hashes = line.hashes.clone();
                self.take_in(hashes, keys);
            }
        }
        any
    }

    fn end(mut self) -> ReadPeople {
        for (id, record) in &self.read.records {
            let PeopleChange::EpochBegun {
                follows,
                key_hashes,
                access_key_hash,
                keys: named,
                ..
            } = &record.change
            else {
                continue;
            };
            let hashes = EpochKeyHashes(*key_hashes);
            let Some(keys) = self.opened.get(&hashes) else {
                continue;
            };
            self.read.keys.epochs.insert(*id, keys.clone());
            let Some(line) = self.lines.get(named) else { continue };
            let opens: BTreeSet<_> = line.open_older(keys).map(|(hashes, _)| hashes).collect();
            // One that is no epoch, or not known here, is none that somebody would lack.
            let unopened = follows
                .iter()
                .filter(|&id| self.begun.get(id).is_some_and(|hashes| !opens.contains(hashes)));
            self.read.keys.unopened.insert(*id, unopened.copied().collect());
            if let Some(access_key) = line.access_key(keys).filter(|key| key.hash() == *access_key_hash) {
                self.read.keys.access_keys.insert(*id, access_key);
            }
        }
        self.read
    }
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::{Dot, OpeningId};
    use claudia_encrypt::KeyHolder;

    use super::super::epoch_keys::NewEpoch;
    use super::*;

    /// Anybody can add lines to a file. Were the keys of an older epoch taken in once for each line that gives them, every epoch would
    /// double the work, and a long-lived document would never open.
    #[test]
    fn keys_that_several_lines_give_are_taken_in_once() {
        let epochs = [(); 3].map(|()| EpochKeys::draw().unwrap());
        let secret = Secret::new([1; 32]);
        let access_key = AccessKey::draw().unwrap();
        let line = |at: usize| {
            let follows: Vec<_> = at.checked_sub(1).map(|before| &epochs[before]).into_iter().collect();
            let new = NewEpoch {
                follows: &follows,
                access_key: &access_key,
                devices: &[],
            };
            let holders = [(KeyHolder::Own(&secret), &epochs[at])];
            let line = EpochKeysLine::of(&epochs[at], &holders, &EntryMarks([6; 32]), Some(new));
            line.unwrap().unwrap().to_bytes()
        };
        // Two lines for each epoch, in the order of their bytes.
        let mut lines: Vec<_> = [0, 0, 1, 1, 2, 2].map(line).into();
        let other = Secret::new([2; 32]);
        let own = |secret: &Secret| OwnKeys {
            secret: secret.clone(),
            receiving: Vec::new(),
        };
        lines.sort();
        let kept = KeptBytes {
            epoch_keys: &lines,
            records: &[],
        };
        let reading = Reading::of(&own(&secret), kept);
        assert_eq!((reading.lines.len(), reading.opened.len()), (6, 3));
        assert_eq!(reading.fresh.len(), 3);
        assert_eq!(Reading::of(&own(&other), kept).opened.len(), 0);
    }
}
