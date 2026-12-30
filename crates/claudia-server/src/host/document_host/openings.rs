//! The document host's core, for who opened what (D3196, D3274): the records of openings between devices, this device's own opening as
//! somebody signs in, and what can be read once it is known who made it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claudia_core::people::{People, Writers};
use claudia_core::replication::{Dot, OpeningId, ReceiveError, Received};
use claudia_core::storage::{Checks, EpochKeysHash, PeopleRecordId, SealedOpening, SealedStep, Seals, Store};
use claudia_encrypt::{DeviceId, EpochKeys, OpeningKey, Secret, SigningKeyPair};

use super::document::Document;
use super::signing_in::SignedIn;
use super::unjudged::Meetings;
use super::{DocumentHost, HostNow, HostOutput, ShownTextChange};
use crate::Error;
use crate::host::connections::{ConnectionEvent, ConnectionKey};
use crate::sealed::{
    DocumentBytes, DocumentChecks, DocumentSeals, Keyring, Openers, OwnOpening, Place, hash_of_line,
    seal_opening_of_places,
};

/// The most new openings that a locked document takes from one device until somebody signs in: a device that only has the access key could
/// fill the disk with more (D3274).
const NEW_OPENINGS: usize = 4096;

/// The most sealed bytes of what they made that it takes from one device.
const NEW_OPENINGS_BYTES: usize = 256 * 1024 * 1024;

/// The most lines with epochs' keys that no record names, as far as is known here, that are taken from one device until somebody signs in anew, and their bytes
/// together.
const NEW_LINES: (usize, usize) = (1024, 4 * 1024 * 1024);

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
    openers: Openers,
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
        here: &BTreeSet<PeopleRecordId>,
    ) -> Vec<OpeningId> {
        let mut records = std::mem::take(&mut self.unjudged);
        records.extend(new);
        let is_judged = |record: &SealedOpening| {
            self.openers
                .judge(record, &self.keyring, people, |id| here.contains(&id))
        };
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

/// What came since somebody last signed in of openings that were not here then, and how much each device brought of it.
#[derive(Debug, Default)]
pub(super) struct NewOpenings {
    openings: BTreeSet<OpeningId>,
    brought: BTreeMap<DeviceId, (usize, usize)>,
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
            self.openings.insert(opening);
        }
        self.passed_over |= !takes;
        takes
    }

    /// Whether `bytes` sealed bytes of what `opening` made, not here yet, are taken from `device`. Whoever brought the opening's record: anybody can
    /// hand that on, and would use up somebody else's share, or have it use up theirs.
    fn takes_of(&mut self, opening: OpeningId, device: DeviceId, bytes: usize) -> bool {
        if !self.openings.contains(&opening) {
            return true;
        }
        let (_, brought) = self.brought.entry(device).or_default();
        let takes = brought.saturating_add(bytes) <= NEW_OPENINGS_BYTES;
        if takes {
            *brought += bytes;
        }
        self.passed_over |= !takes;
        takes
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Takes in the records of openings `records` that `from` brought, at `now`: those whose opening signed them are kept. When somebody is
    /// signed in, what waited to be known by whom it is, is read.
    pub fn take_openings(
        &mut self,
        from: Option<ConnectionKey>,
        records: Vec<SealedOpening>,
        now: HostNow,
    ) -> HostOutput {
        let is_limited = self.is_limited();
        let mut kept = Vec::new();
        for record in records {
            if self.keeper().knows_opening(record.id) {
                continue;
            }
            let device = from.and_then(|from| self.connections.device(from));
            if is_limited && device.is_some_and(|device| !self.new_openings.takes(record.id, device)) {
                continue;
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
        if kept.is_empty() {
            return HostOutput::default();
        }
        self.read_what_can_be(kept, now)
    }

    /// Whether `bytes` sealed bytes of what `opening` made, not here yet, are taken from `from`.
    pub(super) fn takes_of(&mut self, from: Option<ConnectionKey>, opening: OpeningId, bytes: usize) -> bool {
        let device = from.and_then(|from| self.connections.device(from));
        !self.is_limited() || device.is_none_or(|device| self.new_openings.takes_of(opening, device, bytes))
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

    /// Whether a device can bring only so much: nobody is signed in who could tell what it is, and this is not a first copy, whose user
    /// accepted it from that device and can't sign in before it is whole.
    pub(super) fn is_limited(&self) -> bool {
        self.signed_in().is_none() && !self.is_first_copy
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
        let here = part
            .as_ref()
            .map_or_default(|part| part.read().records.keys().copied().collect());
        let mut judged = reading.judge(new, people, &here);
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
}
