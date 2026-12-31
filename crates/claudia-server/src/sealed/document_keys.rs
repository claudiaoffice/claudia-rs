//! The keys of a document as one user has them, and its people records, opened (D3193, D3275).
//!
//! Which keys are right is said by the records, and these open only with the keys. What gets it going is that everybody has one entry
//! that opens with the secret in their own key slot, from founding the document or from coming in; a code has one from whoever invites. Its keys open the first records. The
//! record that begins an epoch opens with the keys of any epoch it follows, and names the line with the new keys. So a device gets from
//! one epoch to the next, and tries its key pair, which takes long, only on lines that a record names, and there only on its own entry.

use std::collections::{BTreeMap, BTreeSet};

use std::sync::Arc;

use claudia_core::people::{DocumentApp, People, PeopleChange, PeopleRecord};
use claudia_core::storage::{EpochKeysHash, KeptPeople, PeopleRecordId};
use claudia_encrypt::{
    AccessKey, EntryKey, EntryMarks, EpochKeyHashes, EpochKeys, KeySlotContent, ReceivingKeyPair, Secret,
    SigningKeyPair, VerifyingKey, sha256,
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

impl OwnKeys {
    /// Those in the slot that held `content`, and the pair to sign with.
    #[must_use]
    pub fn of_slot(content: KeySlotContent) -> (Self, SigningKeyPair) {
        let own = Self {
            secret: content.key_records_secret,
            receiving: std::iter::once(content.receiving)
                .chain(content.invitation_receiving)
                .collect(),
        };
        (own, content.signing)
    }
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
        reading.go_on(document, own);
        reading.read
    }

    /// The keys of the epoch the document was founded with, if they are here: the one its founder began that follows none.
    #[must_use]
    pub fn first_epoch(&self, people: &People) -> Option<&EpochKeys> {
        let founder = &people.user(people.founder())?.keys.signing;
        let mut begun = self.records.iter().filter(|(_, record)| {
            matches!(&record.change, PeopleChange::EpochBegun { follows, .. } if follows.is_empty())
                && record.signer == *founder
        });
        self.keys.of(*begun.next()?.0)
    }

    /// The lines with epochs' keys that a record names which somebody of `people` signed: anybody who has a key of the people can make others.
    #[must_use]
    pub fn named_lines(&self, people: &People) -> BTreeSet<EpochKeysHash> {
        let mut named = BTreeSet::new();
        let count = self
            .records
            .values()
            .filter(|record| people.keeps_what_is_signed_with(&record.signer));
        for record in count {
            match &record.change {
                PeopleChange::EpochBegun { keys, .. } | PeopleChange::EpochShared { keys, .. } => {
                    named.insert(*keys);
                }
                PeopleChange::Invited { opens, .. } => named.extend(opens.values()),
                PeopleChange::Accepted { own_entries, .. } => named.extend(own_entries),
                _ => {}
            }
        }
        named
    }
}

/// The people part of a document as somebody who is signed in reads it: more of it as more comes, each line and record once, as opening one
/// takes long and a connected device can send thousands.
#[derive(Debug)]
pub struct PeoplePart {
    document: DocumentBytes,
    own: Arc<OwnKeys>,
    /// The lines with keys that are here, also those this version can't read.
    lines_here: BTreeSet<EpochKeysHash>,
    reading: Reading,
}

impl PeoplePart {
    /// That of `document`, for the user who has `own`, with nothing read yet.
    #[must_use]
    pub fn new(document: DocumentBytes, own: Arc<OwnKeys>) -> Self {
        Self {
            document,
            own,
            lines_here: BTreeSet::new(),
            reading: Reading::default(),
        }
    }

    /// Reads what is new in `kept`, all the document has now.
    pub fn take_in(&mut self, kept: &KeptPeople) {
        for line in &kept.epoch_keys {
            self.lines_here.insert(line.hash);
            self.reading.add_line(&self.own, line.hash, &line.bytes);
        }
        for record in &kept.records {
            self.reading.add_record(record.hash.0, &record.bytes);
        }
        self.reading.go_on(self.document, &self.own);
    }

    /// The keys it is read with.
    #[must_use]
    pub fn own(&self) -> Arc<OwnKeys> {
        Arc::clone(&self.own)
    }

    /// The hashes of the bytes that are to be dropped for good, each only once.
    pub fn take_to_drop(&mut self) -> BTreeSet<[u8; 32]> {
        std::mem::take(&mut self.reading.read.to_drop)
    }

    /// Whether the line `line` is here.
    #[must_use]
    pub fn has_line(&self, line: EpochKeysHash) -> bool {
        self.lines_here.contains(&line)
    }

    /// Whether the people record in `bytes`, not kept yet, would be dropped for good at once: it never opens, is falsely signed, or is here in other bytes.
    #[must_use]
    pub fn would_be_dropped(&self, bytes: &[u8]) -> bool {
        let opened = &self.reading.opened;
        let keys_of = |epoch| opened.get(self.reading.begun.get(&epoch)?);
        match open_people_record(self.document, bytes, keys_of, opened.values()) {
            OpenedRecord::Waits => false,
            OpenedRecord::Broken => true,
            OpenedRecord::Record(opened) => matches!(self.reading.verdict(&opened), Verdict::Drop),
        }
    }

    /// Forgets `lines`, which no record names.
    pub fn forget_lines(&mut self, lines: &[EpochKeysHash]) {
        self.lines_here.retain(|hash| !lines.contains(hash));
        self.reading.lines.retain(|hash, _| !lines.contains(hash));
    }

    /// The document.
    #[must_use]
    pub fn document(&self) -> DocumentBytes {
        self.document
    }

    /// What was read.
    #[must_use]
    pub fn read(&self) -> &ReadPeople {
        &self.reading.read
    }

    /// The people it makes of the document whose first record is `first`; `None` when that one is not among the records.
    #[must_use]
    pub fn people(&self, first: PeopleRecordId) -> Option<People> {
        People::of(first, &self.read().records)
    }

    /// Whether the document, whose people are `people`, is of a kind this version doesn't know, by the cover that counts (D3277): not by the line in the clear, which
    /// anybody can change.
    #[must_use]
    pub fn needs_a_newer_version(&self, people: &People) -> bool {
        let cover = people.cover(&self.read().records);
        cover.is_some_and(|cover| matches!(cover.app, DocumentApp::Unknown(_)))
    }

    /// The people record in `bytes`, not kept yet, if the keys here open it.
    #[must_use]
    pub fn opens(&self, bytes: &[u8]) -> Option<PeopleRecord> {
        let opened = &self.reading.opened;
        let keys_of = |epoch| opened.get(self.reading.begun.get(&epoch)?);
        match open_people_record(self.document, bytes, keys_of, opened.values()) {
            OpenedRecord::Record(record) => people_records::read(&record.signed),
            OpenedRecord::Waits | OpenedRecord::Broken => None,
        }
    }
}

/// What is to be done with a people record that opened.
enum Verdict {
    /// It is kept, under this id.
    Keep(PeopleRecordId, Box<PeopleRecord>),
    /// Nothing: a later version may read it.
    Leave,
    /// It is dropped for good.
    Drop,
}

/// Reading that goes on.
#[derive(Debug, Default)]
struct Reading {
    lines: BTreeMap<EpochKeysHash, EpochKeysLine>,
    /// All keys that opened, by their hashes. Each fits them, but only a record says that they are an epoch's.
    opened: BTreeMap<EpochKeyHashes, EpochKeys>,
    /// The hashes of the keys of each epoch, by the records.
    begun: BTreeMap<PeopleRecordId, EpochKeyHashes>,
    /// The keys that opened since the records were last gone through: those a document is founded with don't say which opens them, so each
    /// key is tried on them once.
    fresh: Vec<EpochKeyHashes>,
    /// The lines that records name and whose entries were not tried yet, and what these are marked with: all that is said of it, as any record that opens
    /// can say something false.
    named: BTreeMap<EpochKeysHash, BTreeSet<[u8; 32]>>,
    /// Those tried already.
    tried: BTreeSet<(EpochKeysHash, [u8; 32])>,
    /// The bytes not opened yet, by their hashes, so that of one record in several bytes most devices keep the same.
    waiting: BTreeMap<[u8; 32], Vec<u8>>,
    /// Those of them that no key was tried on yet.
    untried: BTreeSet<[u8; 32]>,
    /// The hashes of the bytes of every record looked at.
    seen: BTreeSet<[u8; 32]>,
    read: ReadPeople,
}

impl Reading {
    fn of(own: &OwnKeys, kept: KeptBytes<'_>) -> Self {
        let mut reading = Self::default();
        for bytes in kept.epoch_keys {
            reading.add_line(own, hash_of_line(bytes), bytes);
        }
        for bytes in kept.records {
            reading.add_record(sha256(bytes), bytes);
        }
        reading
    }

    /// Takes in the line of `bytes`, whose hash is `hash`, if it is not here. Trying the own secret on it costs next to nothing, so no record has to
    /// name the line.
    fn add_line(&mut self, own: &OwnKeys, hash: EpochKeysHash, bytes: &[u8]) {
        if self.lines.contains_key(&hash) {
            return;
        }
        let Some(line) = EpochKeysLine::of_bytes(bytes) else {
            return;
        };
        let hashes = line.hashes.clone();
        let opened = line.open(EntryKey::Own(&own.secret));
        // Keys that are here already may open older ones it holds.
        let here = self.opened.get(&hashes).cloned();
        let older: Vec<_> = here
            .iter()
            .flat_map(|keys| line.open_older(keys).map(|(hashes, older)| (hashes.clone(), older)))
            .collect();
        self.lines.insert(hash, line);
        for (hashes, keys) in older.into_iter().chain(opened.map(|keys| (hashes, keys))) {
            self.take_in(hashes, keys);
        }
    }

    /// Takes in the record of `bytes`, whose hash is `hash`, to be opened, if it was not looked at before.
    fn add_record(&mut self, hash: [u8; 32], bytes: &[u8]) {
        if self.seen.insert(hash) {
            self.waiting.insert(hash, bytes.to_vec());
            self.untried.insert(hash);
        }
    }

    /// Reads as far as what is here goes.
    fn go_on(&mut self, document: DocumentBytes, own: &OwnKeys) {
        while self.open_records(document) | self.open_named_lines(own) {}
        self.end();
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
        let untried = std::mem::take(&mut self.untried);
        for (hash, bytes) in std::mem::take(&mut self.waiting) {
            let keys_of = |epoch| self.opened.get(self.begun.get(&epoch)?);
            let to_try = self
                .opened
                .iter()
                .filter(|(hashes, _)| untried.contains(&hash) || fresh.contains(hashes));
            match open_people_record(document, &bytes, keys_of, to_try.map(|(_, keys)| keys)) {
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
        let (id, record) = match self.verdict(opened) {
            Verdict::Leave => return,
            Verdict::Drop => {
                self.read.to_drop.insert(hash);
                return;
            }
            Verdict::Keep(id, record) => (id, *record),
        };
        match &record.change {
            PeopleChange::EpochBegun {
                key_hashes,
                keys,
                marks,
                ..
            } => {
                self.begun.insert(id, EpochKeyHashes(*key_hashes));
                self.is_named(*keys, *marks);
            }
            PeopleChange::EpochShared { keys, marks, .. } => {
                self.is_named(*keys, *marks);
            }
            _ => {}
        }
        self.read.records.insert(id, record);
    }

    /// What is to be done with the record in `opened`.
    fn verdict(&self, opened: &SealedRecord) -> Verdict {
        let Some(record) = people_records::read(&opened.signed) else {
            return if people_records::is_falsely_signed(&opened.signed) {
                Verdict::Drop
            } else {
                Verdict::Leave
            };
        };
        let signer = record.signer.0.as_slice().try_into().map(VerifyingKey);
        let id = people_records::id_of(&opened.signed);
        if !signer.is_ok_and(|signer| opened.is_sealed_by(&signer)) || self.read.records.contains_key(&id) {
            return Verdict::Drop;
        }
        Verdict::Keep(id, Box::new(record))
    }

    /// A record names `line`, its entries marked with `marks`.
    fn is_named(&mut self, line: EpochKeysHash, marks: [u8; 32]) {
        if self.tried.insert((line, marks)) {
            self.named.entry(line).or_default().insert(marks);
        }
    }

    /// Tries the user's key pairs on the lines that records name, and says whether that opened keys that were not here.
    fn open_named_lines(&mut self, own: &OwnKeys) -> bool {
        let mut any = false;
        for (named, all_marks) in std::mem::take(&mut self.named) {
            let Some(line) = self.lines.get(&named) else {
                // It is still on its way.
                self.named.insert(named, all_marks);
                continue;
            };
            let had = self.opened.get(&line.hashes);
            if had.is_some_and(|had| had.hashes().is_some()) {
                continue;
            }
            let opened = all_marks.iter().flat_map(|&marks| {
                let marks = EntryMarks(marks);
                let pairs = own.receiving.iter();
                pairs.filter_map(move |pair| line.open(EntryKey::Receiving(pair, &marks)))
            });
            let more = opened.max_by_key(|keys| keys.hashes().is_some());
            if let Some(keys) = more.filter(|keys| had.is_none_or(|had| had != keys)) {
                any = true;
                let hashes = line.hashes.clone();
                self.take_in(hashes, keys);
            }
        }
        any
    }

    /// Works out whose keys the opened ones are.
    fn end(&mut self) {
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
    }
}

#[cfg(test)]
mod tests {
    use claudia_core::storage::SealedEpochKeys;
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

    /// One that is forgotten may come again, and is then read again.
    #[test]
    fn only_the_lines_to_be_forgotten_are_forgotten() {
        let secret = Secret::new([1; 32]);
        let line = |mark| {
            let keys = EpochKeys::draw().unwrap();
            let holders = [(KeyHolder::Own(&secret), &keys)];
            let line = EpochKeysLine::of(&keys, &holders, &EntryMarks([mark; 32]), None);
            let bytes = line.unwrap().unwrap().to_bytes();
            SealedEpochKeys {
                hash: hash_of_line(&bytes),
                bytes,
            }
        };
        let (stays, goes) = (line(1), line(2));
        let own = OwnKeys {
            secret: secret.clone(),
            receiving: Vec::new(),
        };
        let mut part = PeoplePart::new(
            DocumentBytes::of(claudia_core::replication::Dot {
                opening: claudia_core::replication::OpeningId::from_random(1),
                counter: 1,
            }),
            Arc::new(own),
        );
        part.take_in(&KeptPeople {
            epoch_keys: vec![stays.clone(), goes.clone()],
            ..KeptPeople::default()
        });
        assert_eq!(part.reading.lines.len(), 2);
        part.forget_lines(&[goes.hash]);
        assert!(part.reading.lines.keys().eq([&stays.hash]));
        assert_eq!([stays.hash, goes.hash].map(|line| part.has_line(line)), [true, false]);
    }
}
