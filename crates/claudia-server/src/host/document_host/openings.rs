//! The document host's core, for who opened what (D3196, D3274): the records of openings between devices, this device's own opening as
//! somebody signs in, and what can be read once it is known who made it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claudia_core::people::{People, PeopleRecord, Writers};
use claudia_core::replication::{Dot, OpeningId, ReceiveError, Received};
use claudia_core::storage::{
    Checks, DroppedForGood, EpochKeysHash, PeopleRecordId, SealedOpening, SealedRecordHash, SealedStep, Seals, Store,
};
use claudia_encrypt::{DeviceId, EpochKeys, OpeningKey, Secret, SigningKeyPair, sha256};

use super::buffer_shares::Waiting;
use super::document::Document;
use super::signing_in::SignedIn;
use super::unjudged::Meetings;
use super::{DocumentHost, HostNow, HostOutput, ShownTextChange};
use crate::Error;
use crate::host::PeopleBytes;
use crate::host::connections::{ConnectionEvent, ConnectionKey};
use crate::sealed::{
    DocumentBytes, DocumentChecks, DocumentSeals, Keyring, Openers, OwnOpening, Place, epoch_of, hash_of_line,
    read_people_record, seal_opening_of_places,
};

/// The most new openings that a locked document takes from one device until somebody signs in: a device that only has the access key could
/// fill the disk with more (D3274).
const NEW_OPENINGS: usize = 4096;

/// The most sealed bytes of what they made that it takes from one device.
const NEW_OPENINGS_BYTES: usize = 256 * 1024 * 1024;

/// The most lines with epochs' keys that no record names, as far as is known here, that are taken from one device until somebody signs in anew, and their bytes
/// together.
const NEW_LINES: (usize, usize) = (1024, 4 * 1024 * 1024);

/// The most epochs that openings were passed over for, as the record that begins them was not here, and that are waited for.
const EPOCHS_AWAITED: usize = 256;

/// How a document is sealed. A document host without it keeps everything in the clear, as in tests of what it does.
#[derive(Debug, Clone)]
pub struct Sealing {
    document: Dot,
    device: DeviceId,
    /// The key of the opening that creates the document, whose id names it; taken as its founder signs in.
    creating: Option<Arc<OpeningKey>>,
}

impl Sealing {
    /// Of the document whose creating step is `document`, on the device `device`.
    #[must_use]
    pub fn new(document: Dot, device: DeviceId) -> Self {
        Self {
            document,
            device,
            creating: None,
        }
    }

    /// This, for the document that the opening with `key` creates, which its id was made from.
    #[must_use]
    pub fn creating_with(self, key: OpeningKey) -> Self {
        Self {
            creating: Some(Arc::new(key)),
            ..self
        }
    }

    /// Somebody signed in with the key of the opening that creates the document: the next opening has its own.
    pub(super) fn creating_began(&mut self) {
        self.creating = None;
    }

    /// Where what `opening` made belongs.
    pub(super) fn place_of(&self, opening: OpeningId) -> Place {
        Place {
            document: DocumentBytes::of(self.document),
            opening: opening.to_bytes(),
        }
    }

    /// What checks its steps without reading them.
    #[must_use]
    pub fn checks(&self) -> Arc<dyn Checks> {
        Arc::new(DocumentChecks::new(self.document))
    }

    /// Whether `step` is the document's creating step, by its id, and `record` its opening's, which signed it: what a first copy begins with. That it
    /// creates something shows as somebody signs in.
    #[must_use]
    pub fn is_creating(&self, step: &SealedStep, record: &SealedOpening) -> bool {
        let mark = self.checks().opening(record);
        step.id == self.document && mark.is_some_and(|mark| self.checks().is_step_signed(step, &mark))
    }
}

/// Who is signed in to a sealed document, and what they can read of it.
#[derive(Debug)]
pub(super) struct Reading {
    sealing: Sealing,
    own: OwnOpening,
    keyring: Keyring,
    pub(super) openers: Openers,
    /// The records of openings that could not be judged yet.
    unjudged: Vec<SealedOpening>,
    /// The record of this opening that its presence brings along, and the epoch it is sealed with. Another than the one that is kept once something is
    /// written, which others need for what is written alone.
    for_places: Option<(PeopleRecordId, Vec<u8>)>,
}

impl Reading {
    /// The opening that begins as `user` signs in with `signing`, one of `people`, who has `secret` in their key slot; its key drawn now, or that of the new document they found.
    pub(super) fn begin(
        sealing: &Sealing,
        signing: Arc<SigningKeyPair>,
        secret: Secret,
        user: claudia_core::replication::AuthorId,
        people: &People,
    ) -> Result<Self, Error> {
        let drawn = || OpeningKey::draw().map(Arc::new).map_err(Error::Cryptography);
        let key = sealing.creating.clone().map_or_else(drawn, Ok)?;
        Ok(Self {
            own: OwnOpening {
                key,
                user,
                signing,
                device: sealing.device,
                knew: people.owners_heads().clone(),
                secret,
            },
            sealing: sealing.clone(),
            keyring: Keyring::default(),
            openers: Openers::default(),
            unjudged: Vec::new(),
            for_places: None,
        })
    }

    /// Judges the records of openings `new`, and those not judged before, by `people`, the people records here being `here`: the openings of which
    /// it is known now whose they are.
    pub(super) fn judge(
        &mut self,
        new: Vec<SealedOpening>,
        people: &People,
        here: &BTreeMap<PeopleRecordId, PeopleRecord>,
    ) -> Vec<OpeningId> {
        let mut records = std::mem::take(&mut self.unjudged);
        records.extend(new);
        let is_judged = |record: &SealedOpening| self.openers.judge(record, &self.keyring, people, here);
        let (judged, unjudged): (Vec<_>, Vec<_>) = records.into_iter().partition(is_judged);
        self.unjudged = unjudged;
        judged.into_iter().map(|record| record.id).collect()
    }

    /// Who opened what.
    pub(super) fn openers(&self) -> &Openers {
        &self.openers
    }

    /// The opening's key.
    pub(super) fn key(&self) -> &OpeningKey {
        &self.own.key
    }

    /// Where what the opening makes belongs.
    pub(super) fn own_place(&self) -> Place {
        self.sealing.place_of(self.opening())
    }

    /// The record of this opening sealed with `keys`, those of `epoch`; made once for each epoch.
    pub(super) fn record_for_places(&mut self, epoch: PeopleRecordId, keys: &EpochKeys) -> Option<Vec<u8>> {
        if let Some((of, record)) = &self.for_places
            && *of == epoch
        {
            return Some(record.clone());
        }
        let own = &self.own;
        let document = self.own_place().document;
        let record = seal_opening_of_places(document, (epoch, keys), &own.record(), &own.signing, &own.key);
        let record = record.ok().flatten()?;
        self.for_places = Some((epoch, record.clone()));
        Some(record)
    }

    /// The keys it opens and seals with.
    pub(super) fn keyring(&self) -> &Keyring {
        &self.keyring
    }

    /// The opening's id.
    pub(super) fn opening(&self) -> OpeningId {
        OpeningId::from_bytes(self.own.key.id())
    }

    /// What opens and seals for them now.
    pub(super) fn seals(&self) -> Arc<dyn Seals> {
        let own = Some(self.own.clone());
        Arc::new(DocumentSeals::new(
            self.sealing.document,
            self.keyring.clone(),
            self.openers.clone(),
            own,
        ))
    }
}

/// What came since somebody last signed in of openings that were not here then and that nobody could judge yet, and how much each device brought of it.
#[derive(Debug, Default)]
pub(super) struct NewOpenings {
    /// The openings, each with the device that brought its record.
    openings: BTreeMap<OpeningId, DeviceId>,
    brought: BTreeMap<DeviceId, (usize, usize)>,
    /// How many bytes of what each opening made a device brought.
    bytes: BTreeMap<(OpeningId, DeviceId), usize>,
    /// What each device brought that was dropped for good: how many people records and openings, and their bytes.
    junk: BTreeMap<DeviceId, (usize, usize)>,
    /// The ids of the people records here, once they were asked for.
    records_here: Option<BTreeSet<PeopleRecordId>>,
    /// The epochs that openings were passed over for, as the record that begins them is not here.
    epochs_awaited: BTreeSet<PeopleRecordId>,
    /// Whether the record of one of these came since the others were last asked.
    epoch_has_come: bool,
    /// The lines with epochs' keys that each device brought, but for those a record names, and how many bytes each has.
    lines: BTreeMap<DeviceId, BTreeMap<EpochKeysHash, usize>>,
    /// Whether something was passed over: it is asked for as somebody signs in.
    passed_over: bool,
}

impl NewOpenings {
    /// How many openings, and how many bytes of what they made, `device` brought.
    #[cfg(test)]
    pub(super) fn brought_by(&self, device: DeviceId) -> (usize, usize) {
        self.brought.get(&device).copied().unwrap_or_default()
    }

    /// `device` brought junk, but for `room` things that are still taken.
    #[cfg(test)]
    pub(super) fn fill_junk(&mut self, device: DeviceId, room: usize) {
        self.junk.insert(device, (NEW_LINES.0 - room, 0));
    }

    /// Whether the line `line` of `bytes` bytes with an epoch's keys is taken from `device`, `named` being those that records name: these always are. One
    /// that isn't is asked for again once a record names it, or as the two connect the next time.
    fn takes_line(
        &mut self,
        device: DeviceId,
        (line, bytes): (EpochKeysHash, usize),
        named: &BTreeSet<EpochKeysHash>,
    ) -> bool {
        if named.contains(&line) {
            return true;
        }
        let lines = self.lines.entry(device).or_default();
        lines.retain(|line, _| !named.contains(line));
        let brought: usize = lines.values().sum();
        let takes = lines.len() < NEW_LINES.0 && brought.saturating_add(bytes) <= NEW_LINES.1;
        if takes {
            lines.insert(line, bytes);
        }
        takes
    }

    /// Whether `opening`, not here yet, is taken from `device`.
    fn takes(&mut self, opening: OpeningId, device: DeviceId) -> bool {
        let (openings, _) = self.brought.entry(device).or_default();
        let takes = *openings < NEW_OPENINGS;
        if takes {
            *openings += 1;
            self.openings.insert(opening, device);
        }
        self.passed_over |= !takes;
        takes
    }

    /// Whether `bytes` sealed bytes of what `opening` made, not here yet, are taken from `device`. Whoever brought the opening's record: anybody can
    /// hand that on, and would use up somebody else's share, or have it use up theirs.
    fn takes_of(&mut self, opening: OpeningId, device: DeviceId, bytes: usize) -> bool {
        if !self.openings.contains_key(&opening) {
            return true;
        }
        let (_, brought) = self.brought.entry(device).or_default();
        let takes = brought.saturating_add(bytes) <= NEW_OPENINGS_BYTES;
        if takes {
            *brought += bytes;
            *self.bytes.entry((opening, device)).or_default() += bytes;
        }
        self.passed_over |= !takes;
        takes
    }

    /// Whose `opening` is is known now: what it made counts for no share any more.
    fn judged(&mut self, opening: OpeningId) {
        let Some(device) = self.openings.remove(&opening) else {
            return;
        };
        if let Some((openings, _)) = self.brought.get_mut(&device) {
            *openings = openings.saturating_sub(1);
        }
        let (first, last) = (DeviceId([0; 32]), DeviceId([u8::MAX; 32]));
        let brought: Vec<_> = self
            .bytes
            .range((opening, first)..=(opening, last))
            .map(|(&key, _)| key)
            .collect();
        for key in brought {
            let bytes = self.bytes.remove(&key).unwrap_or_default();
            if let Some((_, brought)) = self.brought.get_mut(&key.1) {
                *brought = brought.saturating_sub(bytes);
            }
        }
    }

    /// Whether `device` may still bring what turns out to be dropped for good: each makes the file longer until the next start.
    fn may_bring_junk(&self, device: DeviceId) -> bool {
        let (things, bytes) = self.junk.get(&device).copied().unwrap_or_default();
        things < NEW_LINES.0 && bytes < NEW_LINES.1
    }

    /// `device` brought something of `bytes` bytes that is dropped for good.
    fn brought_junk(&mut self, device: DeviceId, bytes: usize) {
        let (things, all) = self.junk.entry(device).or_default();
        *things += 1;
        *all += bytes;
    }

    /// The people record `record` is kept now.
    fn record_came(&mut self, record: PeopleRecordId) {
        if let Some(here) = &mut self.records_here {
            here.insert(record);
        }
        self.epoch_has_come |= self.epochs_awaited.remove(&record);
    }

    /// `epoch` is waited for, for whose sake an opening was passed over.
    fn awaits(&mut self, epoch: PeopleRecordId) {
        self.passed_over = true;
        if self.epochs_awaited.len() < EPOCHS_AWAITED {
            self.epochs_awaited.insert(epoch);
        }
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Takes in the records of openings `records` that `from` brought, at `now`: those whose opening signed them are kept, once the people record is here that
    /// begins their epoch. When somebody is signed in, one that is nobody's is dropped for good at once, and what waited to be known by whom it is, is read.
    pub fn take_openings(
        &mut self,
        from: Option<ConnectionKey>,
        records: Vec<SealedOpening>,
        now: HostNow,
    ) -> HostOutput {
        let mut kept = Vec::new();
        let mut nobodys = Vec::new();
        for record in records {
            if self.keeper().knows_opening(record.id) || self.keeper().is_dropped(record.id) {
                continue;
            }
            let device = from.and_then(|from| self.connections.device(from));
            match self.is_nobodys(&record) {
                Some(false) => {}
                Some(true) => {
                    if device.is_none_or(|device| self.new_openings.may_bring_junk(device)) {
                        nobodys.push(DroppedForGood::Opening(record.id));
                        if let Some(device) = device {
                            self.new_openings.brought_junk(device, record.bytes.len());
                        }
                    }
                    continue;
                }
                None => {
                    if !self.takes_unjudged(&record, from, device) {
                        continue;
                    }
                }
            }
            match self.keeper_mut().keep_opening(record.clone()) {
                Ok(true) => kept.push(record),
                Ok(false) => {}
                Err(_) => {
                    // Neither the error nor the document is logged: the error names the document's file (§6).
                    tracing::warn!("the record of an opening could not be stored; the document closes");
                    self.write_failed = true;
                    break;
                }
            }
        }
        self.drop_for_good(&nobodys);
        if kept.is_empty() {
            return HostOutput::default();
        }
        self.read_what_can_be(kept, now)
    }

    /// Whether the opening of `record` is nobody's, whatever still comes; `None` while that can't be told.
    fn is_nobodys(&self, record: &SealedOpening) -> Option<bool> {
        let signed_in = self.signed_in()?;
        let (reading, part) = (signed_in.reading.as_ref()?, signed_in.part.as_ref()?);
        // One that its opening didn't sign says nothing of it: anybody can change a copy.
        reading.sealing.checks().opening(record)?;
        let user = reading
            .openers
            .user_by(record, &reading.keyring, &signed_in.people, &part.read().records)?;
        Some(user.is_err())
    }

    /// Whether `record`, which can't be judged yet, is taken from `device`: the record that begins its epoch has to be here, and each device brings only so many.
    fn takes_unjudged(
        &mut self,
        record: &SealedOpening,
        from: Option<ConnectionKey>,
        device: Option<DeviceId>,
    ) -> bool {
        // This is a first copy, whose user accepted it from that device.
        let Some(device) = device.filter(|_| self.signed_in().is_some() || !self.is_first_copy) else {
            return true;
        };
        if let Some(sealing) = &self.sealing {
            // Made-up epochs would keep the one out that is really waited for.
            let is_signed = sealing.checks().opening(record).is_some();
            let Some(epoch) = epoch_of(&record.bytes).filter(|_| is_signed) else {
                return false;
            };
            if !self.is_people_record_here(epoch) {
                self.new_openings.awaits(epoch);
                if let Some(from) = from {
                    self.connections.asks_once_caught_up(from);
                }
                return false;
            }
        }
        self.new_openings.takes(record.id, device)
    }

    /// Whether a people record with the id `id` is here, as it says in the clear.
    pub(super) fn is_people_record_here(&mut self, id: PeopleRecordId) -> bool {
        if self.new_openings.records_here.is_none() {
            let Ok(kept) = self.store().people() else { return false };
            let ids = kept
                .records
                .iter()
                .filter_map(|record| Some(read_people_record(&record.bytes)?.id));
            self.new_openings.records_here = Some(ids.collect());
        }
        let here = self.new_openings.records_here.as_ref();
        here.is_some_and(|here| here.contains(&id))
    }

    /// The people record in `bytes` is kept now: openings may have been passed over for want of it.
    pub(super) fn people_record_came(&mut self, bytes: &[u8]) {
        if let Some(clear) = read_people_record(bytes) {
            self.new_openings.record_came(clear.id);
        }
    }

    /// Asks every connection caught up anew, if a people record came that openings were passed over for. One not caught up yet that brought such an opening is
    /// asked once it is.
    pub(super) fn ask_for_openings_passed_over(&mut self) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let has_come = std::mem::take(&mut self.new_openings.epoch_has_come);
        let caught_up: Vec<ConnectionKey> = self.connections.caught_up().filter(|_| has_come).collect();
        self.ask_anew(caught_up)
    }

    /// Whether `bytes` sealed bytes of what `opening` made, not here yet, are taken from `from`.
    pub(super) fn takes_of(&mut self, from: Option<ConnectionKey>, opening: OpeningId, bytes: usize) -> bool {
        if self.keeper().is_dropped(opening) {
            return false;
        }
        let device = from.and_then(|from| self.connections.device(from));
        device.is_none_or(|device| self.new_openings.takes_of(opening, device, bytes))
    }

    /// Those of `records`, of people, that are taken from `from`: once it brought too many that were dropped for good, none that would be too. An honest device
    /// where nobody is signed in passes junk on without knowing, so nothing else is refused.
    pub(super) fn records_taken(&self, from: ConnectionKey, mut records: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
        let device = self.connections.device(from);
        let part = self.signed_in().and_then(|signed_in| signed_in.part.as_ref());
        if let Some(part) = part
            && device.is_some_and(|device| !self.new_openings.may_bring_junk(device))
        {
            records.retain(|record| !part.would_be_dropped(record));
        }
        records
    }

    /// Drops for good what of the people records and openings here can never count (D3360), and takes it out of `news`, which `from` brought. Nobody knows while the
    /// document is locked.
    pub(super) fn drop_what_never_counts(&mut self, from: Option<ConnectionKey>, news: &mut PeopleBytes) {
        let mut to_drop = Vec::new();
        if let Some(part) = self.signed_in_mut().and_then(|signed_in| signed_in.part.as_mut()) {
            let records = part.take_to_drop().into_iter().map(SealedRecordHash);
            to_drop.extend(records.map(DroppedForGood::PeopleRecord));
        }
        let Some(signed_in) = self.signed_in() else { return };
        if let Some(reading) = &signed_in.reading {
            let creating = reading.sealing.document.opening;
            let openings = reading.openers.nobodys().into_iter();
            let openings = openings.filter(|&opening| self.keeper().knows_opening(opening) && opening != creating);
            to_drop.extend(openings.map(DroppedForGood::Opening));
        }
        let device = from.and_then(|from| self.connections.device(from));
        news.records.retain(|record| {
            let goes = to_drop.contains(&DroppedForGood::PeopleRecord(SealedRecordHash(sha256(record))));
            if let Some(device) = device.filter(|_| goes) {
                self.new_openings.brought_junk(device, record.len());
            }
            !goes
        });
        self.drop_for_good(&to_drop);
    }

    /// Drops `what` for good, and all that counts what is kept by its number follows.
    pub(super) fn drop_for_good(&mut self, what: &[DroppedForGood]) {
        if what.is_empty() || self.write_failed {
            return;
        }
        let is_here = |what: &DroppedForGood| matches!(what, DroppedForGood::Opening(opening) if self.keeper().knows_opening(*opening));
        let offered = if what.iter().any(is_here) {
            self.offered_of(what)
        } else {
            Vec::new()
        };
        let gone = match self.replica_mut() {
            Some(replica) => replica.drop_for_good(what),
            None => self.keeper_mut().drop_for_good(what),
        };
        self.close_if_not_kept(&gone);
        let Ok(gone) = gone else { return };
        self.connections.offered_fewer(&offered);
        self.buffer_shares.kept(gone.waiting.into_iter().map(Waiting::Step));
        self.buffer_shares
            .kept(gone.waiting_locks.into_iter().map(Waiting::Lock));
        if gone.steps.is_empty() {
            return;
        }
        tracing::info!(
            steps = gone.steps.len(),
            "steps that nobody of the document made were dropped"
        );
        let fewer = |number: usize| number - gone.steps.iter().filter(|&&(before, _)| before < number).count();
        let mut met = self.met.clone();
        for meeting in &mut met.unjudged {
            meeting.kept_before = fewer(meeting.kept_before);
            meeting.kept_since = fewer(meeting.kept_since);
        }
        met.together_once = met.together_once.map(fewer);
        self.keep_met_or_close(met);
        self.keep_last_entries();
    }

    /// Those of `lines`, with epochs' keys, that are taken from `from`: only so many that no record names, also while somebody is signed in, as each makes
    /// the file longer until the next start.
    pub(super) fn lines_taken(&mut self, from: ConnectionKey, lines: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
        let Some(device) = self.connections.device(from).filter(|_| !lines.is_empty()) else {
            return lines;
        };
        // This is a first copy, whose user accepted it from that device.
        if self.signed_in().is_none() && self.is_first_copy {
            return lines;
        }
        let named = self.lines_named();
        let taken = lines.into_iter().filter(|line| {
            self.new_openings
                .takes_line(device, (hash_of_line(line), line.len()), &named)
        });
        taken.collect()
    }

    /// The lines with keys that the people records name, as far as who is signed in can read them.
    pub(super) fn lines_named(&self) -> BTreeSet<EpochKeysHash> {
        let signed_in = self.signed_in();
        let part = signed_in.and_then(|signed_in| Some((signed_in.part.as_ref()?, &signed_in.people)));
        part.map_or_default(|(part, people)| part.read().named_lines(people))
    }

    /// Somebody signed in: what devices bring from now on is judged as it comes. Every connection is asked anew, if something was passed over.
    pub(super) fn no_new_openings(&mut self) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let passed_over = std::mem::take(&mut self.new_openings).passed_over;
        self.is_first_copy = false;
        let caught_up: Vec<ConnectionKey> = self.connections.caught_up().filter(|_| passed_over).collect();
        self.ask_anew(caught_up)
    }

    /// Judges the records of openings `new`, and those that could not be judged yet, by the people and with the keys as they are now, and reads what waited for that:
    /// nothing while nobody is signed in.
    pub(super) fn read_what_can_be(&mut self, new: Vec<SealedOpening>, now: HostNow) -> HostOutput {
        let Document::Unlocked(signed_in) = &mut self.document else {
            return HostOutput::default();
        };
        let SignedIn {
            replica,
            people,
            user,
            part,
            reading: Some(reading),
            ..
        } = &mut **signed_in
        else {
            return HostOutput::default();
        };
        let nothing = BTreeMap::new();
        let here = part.as_ref().map_or(&nothing, |part| &part.read().records);
        let mut judged = reading.judge(new, people, here);
        for &opening in &judged {
            self.new_openings.judged(opening);
        }
        // Something of theirs came before the keys of its epoch.
        judged.extend(reading.keyring.no_longer_lacked());
        if judged.is_empty() {
            return HostOutput::default();
        }
        let received = replica.openings_judged(&judged, &Writers::new(people, Some(*user)));
        let received = received.unwrap_or_else(|ReceiveError { received, .. }| {
            tracing::warn!("a document's store could not be read; the document closes");
            self.write_failed = true;
            received
        });
        let mut output = HostOutput::default();
        self.drop_what_never_counts(None, &mut PeopleBytes::default());
        self.keep_who_also_wrote_as_delivered(&received);
        self.follow_a_delivery(&received, &mut output, now);
        self.finish(output, now, ShownTextChange::Any { cause: None })
    }

    /// Keeps who wrote beside us, by what `received` delivered.
    pub(super) fn keep_who_also_wrote_as_delivered(&mut self, received: &Received) {
        let delivered = received.delivered.len();
        self.keep_who_also_wrote(delivered, Meetings::as_steps_come(true, self));
        self.keep_who_also_wrote_apart(delivered);
    }

    /// Does what follows from what `received` delivered, at `now`: claims that are let go now.
    pub(super) fn follow_a_delivery(&mut self, received: &Received, output: &mut HostOutput, now: HostNow) {
        self.ask_for_what_waits(false, now);
        if !received.locks_delivered.is_empty() {
            self.release_dead_claims(output, now);
            self.settle_what_waited(output, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: DeviceId = DeviceId([1; 32]);
    const STRANGER: DeviceId = DeviceId([2; 32]);

    fn opening(number: usize) -> OpeningId {
        OpeningId::from_random(number as u128)
    }

    /// Must not break: E18.9. The key risk of a device that relays while nobody is signed in: a stranger who has the access key fills its
    /// disk, or keeps out what Ana's other device brings.
    #[test]
    fn must_not_break_a_device_brings_only_so_much_while_nobody_is_signed_in_and_keeps_nobody_else_out() {
        let mut new = NewOpenings::default();
        assert!((0..NEW_OPENINGS).all(|number| new.takes(opening(number), STRANGER)));
        assert!(!new.passed_over);
        assert!(!new.takes(opening(NEW_OPENINGS), STRANGER) && new.passed_over);
        assert!(new.takes(opening(NEW_OPENINGS + 1), ANA));

        let (one, other) = (opening(1), opening(2));
        new.passed_over = false;
        assert!(new.takes_of(one, STRANGER, NEW_OPENINGS_BYTES - 1) && new.takes_of(other, STRANGER, 1));
        assert!(!new.passed_over);
        assert!(
            !new.takes_of(one, STRANGER, 1) && !new.takes_of(other, STRANGER, 1),
            "together"
        );
        assert!(new.passed_over, "asked for later");
        // Also of an opening whose record the stranger handed on first.
        assert!(new.takes_of(one, ANA, NEW_OPENINGS_BYTES), "Ana's");
        // One that was here before anybody brought something is not counted.
        assert!(new.takes_of(opening(usize::MAX), ANA, usize::MAX));
    }

    /// What Ben wrote while his acceptance was on its way fills no share for good.
    #[test]
    fn an_opening_that_is_judged_counts_for_no_share_any_more() {
        let mut new = NewOpenings::default();
        assert!((0..NEW_OPENINGS).all(|number| new.takes(opening(number), ANA)));
        assert!(new.takes_of(opening(0), ANA, NEW_OPENINGS_BYTES - 7) && new.takes_of(opening(0), STRANGER, 5));
        assert!(new.takes_of(opening(1), ANA, 7) && !new.takes_of(opening(1), ANA, 1));
        new.judged(opening(0));
        assert_eq!(new.brought_by(ANA), (NEW_OPENINGS - 1, 7));
        assert_eq!(new.brought_by(STRANGER), (0, 0));
        assert!(new.takes(opening(NEW_OPENINGS), ANA) && !new.takes(opening(NEW_OPENINGS + 1), ANA));
        new.judged(opening(NEW_OPENINGS + 5));
        assert_eq!(new.brought_by(ANA).0, NEW_OPENINGS, "one that was here before");
    }

    #[test]
    fn a_device_brings_only_so_much_that_is_dropped_for_good() {
        let mut new = NewOpenings::default();
        for _ in 0..NEW_LINES.0 {
            assert!(new.may_bring_junk(STRANGER));
            new.brought_junk(STRANGER, 1);
        }
        assert!(!new.may_bring_junk(STRANGER) && new.may_bring_junk(ANA));
        new.brought_junk(ANA, NEW_LINES.1);
        assert!(!new.may_bring_junk(ANA));
    }

    /// Must not break: E18.9. The same of lines with keys: each makes the file longer until the next start, also while Ana is signed in. Those that a record
    /// names are not counted.
    #[test]
    fn must_not_break_a_device_brings_only_so_many_lines_that_no_record_names() {
        let mut new = NewOpenings::default();
        let (lines, bytes) = NEW_LINES;
        let line = |number: usize| {
            let mut hash = [0; 32];
            hash[..8].copy_from_slice(&(number as u64).to_be_bytes());
            EpochKeysHash(hash)
        };
        let nothing = BTreeSet::new();
        assert!((0..lines).all(|number| new.takes_line(STRANGER, (line(number), bytes / lines), &nothing)));
        assert!(!new.takes_line(STRANGER, (line(lines), 0), &nothing), "lines with keys");
        assert!(new.takes_line(ANA, (line(lines), bytes), &nothing));
        assert!(!new.takes_line(ANA, (line(lines + 1), 1), &nothing));
        assert!(
            new.takes_line(ANA, (line(lines + 1), 1), &[line(lines)].into()),
            "a record names the other now"
        );
        assert!(
            new.takes_line(STRANGER, (line(lines), bytes), &[line(lines)].into()),
            "one that a record names, whatever else came"
        );
        assert!(!new.takes_line(STRANGER, (line(lines + 1), 0), &nothing));
    }

    #[test]
    fn a_device_may_bring_256_mib_and_4_mib_of_lines() {
        assert_eq!(NEW_OPENINGS_BYTES, 268_435_456);
        assert_eq!(NEW_LINES, (1024, 4_194_304));
    }

    /// Anybody can name epochs that don't exist.
    #[test]
    fn only_so_many_epochs_are_waited_for() {
        let epoch = |number: usize| {
            let mut id = [0; 32];
            id[..8].copy_from_slice(&(number as u64).to_be_bytes());
            PeopleRecordId(id)
        };
        let mut new = NewOpenings::default();
        for number in 0..=EPOCHS_AWAITED {
            new.awaits(epoch(number));
        }
        new.record_came(epoch(EPOCHS_AWAITED));
        assert!(!new.epoch_has_come, "one too many");
        new.record_came(epoch(EPOCHS_AWAITED - 1));
        assert!(new.epoch_has_come);
    }
}
