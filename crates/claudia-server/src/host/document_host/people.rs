//! The document host's core, for people records and key slots between devices (D3203): it keeps what is new as it came, and
//! passes it on once, also while the document is locked. Once somebody is signed in, the people of the document are worked
//! out anew from each new record.

use claudia_core::storage::{KeptPeople, KeySlotHash, Store, ToForget};
use claudia_encrypt::sha256;

use super::signing_in::SignedIn;
use super::{DocumentHost, HostNow, HostOutput};
use crate::host::connections::{ConnectionEvent, ConnectionKey, StepRefusal};
use crate::host::people::{KEY_SLOTS_LIMIT, PEOPLE_RECORDS_BYTES, PEOPLE_RECORDS_LIMIT, PeopleBytes, PeopleHave};
use crate::sealed::read_people_record;

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Which people records and key slots are here.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub fn people_have(&self) -> Result<PeopleHave, S::Error> {
        Ok(PeopleHave::of(&self.store().people()?, &self.store().dropped()?))
    }

    /// The people records and key slots the other end of `connection`, which has `theirs`, lacks, in parts. From now on the
    /// connection is sent each new one.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub fn lacking_people(
        &mut self,
        connection: ConnectionKey,
        theirs: &PeopleHave,
    ) -> Result<Vec<PeopleBytes>, S::Error> {
        let lacking = theirs.lacks(self.store().people()?);
        self.connections.subscribe_to_people(connection);
        self.connections.drops(connection, &theirs.dropped_openings);
        Ok(lacking)
    }

    /// Takes in `people` at `now`, from the other end of the connection `from`, or made here: what is new is stored and goes to
    /// every other connection subscribed. When it changes who counts, this device answers it: an owner's says who came in, the
    /// history is judged again, and the windows are told (D3195, D3197). When the store fails, what was stored before still
    /// goes out, and the document closes (D3093).
    ///
    /// # Errors
    ///
    /// When a record or a slot is larger than a device takes: then nothing is kept.
    pub fn take_people(
        &mut self,
        from: Option<ConnectionKey>,
        people: PeopleBytes,
        now: HostNow,
    ) -> Result<HostOutput, StepRefusal> {
        people.check_limits()?;
        let mut output = self.take_checked_people(from, people, now);
        // Also for records that this device made in answer.
        output.connections.extend(self.ask_for_openings_passed_over());
        Ok(output)
    }

    /// As [`take_people`](Self::take_people), of `people` within the limits.
    fn take_checked_people(
        &mut self,
        from: Option<ConnectionKey>,
        mut people: PeopleBytes,
        now: HostNow,
    ) -> HostOutput {
        if let Some(from) = from {
            people.epoch_keys = self.lines_taken(from, people.epoch_keys);
            people.records = self.records_taken(from, people.records);
        }
        let most = if from.is_some() {
            Most {
                records: PEOPLE_RECORDS_LIMIT,
                bytes: PEOPLE_RECORDS_BYTES,
                key_slots: KEY_SLOTS_LIMIT,
            }
        } else {
            Most::ANY
        };
        let before = self.people().cloned();
        let read_before = self.how_much_is_read();
        let mut news = PeopleBytes::default();
        let kept = self.keep_people(people, most, &mut news);
        self.close_if_not_kept(&kept);
        self.drop_what_never_counts(from, &mut news);
        self.ask_for_what_is_named(now);
        let mut output = HostOutput {
            connections: self.to_subscribed_to_people(from, news),
            ..HostOutput::default()
        };
        if self.people() != before.as_ref() {
            let answered = self.answer_the_people(from.is_none(), now);
            output.connections.extend(answered);
            let mut output = self.follow_the_people(before.as_ref(), output, now);
            self.read_places();
            // It may be known now who opened what.
            output.extend(self.read_what_can_be(Vec::new(), now));
            output.extend(self.recover_if_it_waited(now));
            return output;
        }
        if self.how_much_is_read() != read_before {
            self.give_keys_in_a_while(now);
            self.read_places();
            output.extend(self.read_what_can_be(Vec::new(), now));
            output.extend(self.recover_if_it_waited(now));
        }
        output
    }

    /// How many people records, and the keys of how many epochs, who is signed in can read.
    fn how_much_is_read(&self) -> Option<(usize, usize, usize)> {
        let read = self.signed_in()?.part.as_ref()?.read();
        Some((read.records.len(), read.keys.held().len(), read.keys.epochs().count()))
    }

    /// `news` for every connection subscribed to people records and key slots but `from`.
    pub(super) fn to_subscribed_to_people(
        &self,
        from: Option<ConnectionKey>,
        news: PeopleBytes,
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let parts = news.in_parts();
        let others = self.connections.subscribed_to_people().filter(|&key| Some(key) != from);
        others
            .flat_map(|key| {
                parts
                    .iter()
                    .map(move |part| (key, ConnectionEvent::People(part.clone())))
            })
            .collect()
    }

    /// Closes the document when a people record or key slot could not be `kept` (D3093).
    pub(super) fn close_if_not_kept<T>(&mut self, kept: &Result<T, S::Error>) {
        if kept.is_err() {
            // Neither the error nor the document is logged: the error names the document's file (§6).
            tracing::warn!("a people record or key slot could not be stored; the document closes");
            self.write_failed = true;
        }
    }

    /// Stores what of `people` is new, and adds it to `news`: the lines with keys first, then the records, as they name both; and no slot once the
    /// document has as many as `most` allows. What a user of the document signed, and the slots it names, are kept beyond
    /// that, so that nobody can keep them out with others (D3205).
    pub(super) fn keep_people(
        &mut self,
        people: PeopleBytes,
        most: Most,
        news: &mut PeopleBytes,
    ) -> Result<(), S::Error> {
        let kept = self.store().people()?;
        let (mut records_here, mut slots_here) = (kept.records.len(), kept.key_slots.len());
        let mut bytes_here: usize = kept.records.iter().map(|record| record.bytes.len()).sum();
        let (epoch_keys, records, key_slots) = people.named();
        for line in epoch_keys {
            let bytes = line.bytes.clone();
            if self.keeper_mut().add_epoch_keys(line)? {
                news.epoch_keys.push(bytes);
            }
        }
        for record in records {
            let has_room = records_here < most.records && bytes_here.saturating_add(record.bytes.len()) <= most.bytes;
            if !has_room && !self.is_a_users(&record.bytes) {
                tracing::warn!("a people record is passed over: the document has as many as a device keeps");
                continue;
            }
            let bytes = record.bytes.clone();
            if self.keeper_mut().add_people_record(record)? {
                records_here += 1;
                self.people_record_came(&bytes);
                bytes_here += bytes.len();
                news.records.push(bytes);
            }
        }
        if !news.epoch_keys.is_empty() || !news.records.is_empty() {
            self.work_out_the_people_anew();
            self.follow_the_cover();
        }
        for slot in key_slots {
            if slots_here >= most.key_slots && !self.names_slot(slot.hash) {
                tracing::warn!("a key slot is passed over: the document has as many as a device keeps");
                continue;
            }
            let bytes = slot.bytes.clone();
            if self.keeper_mut().add_key_slot(slot)? {
                slots_here += 1;
                news.key_slots.push(bytes);
            }
        }
        Ok(())
    }

    /// Forgets the oldest of the lines with keys that no record here names, as somebody signs in, if there are more than are kept for a record that may still be
    /// on its way: anybody connected can have sent some.
    pub(super) fn forget_unnamed_lines(&mut self) {
        if self.signed_in().is_none_or(|signed_in| signed_in.part.is_none()) {
            return;
        }
        let named = self.lines_named();
        let Ok(kept) = self.store().people() else { return };
        let unnamed: Vec<_> = kept
            .epoch_keys
            .iter()
            .filter(|line| !named.contains(&line.hash))
            .collect();
        let (mut lines, mut bytes) = (
            unnamed.len(),
            unnamed.iter().map(|line| line.bytes.len()).sum::<usize>(),
        );
        let mut to_forget = ToForget::default();
        for line in unnamed {
            if lines <= UNNAMED_LINES.0 && bytes <= UNNAMED_LINES.1 {
                break;
            }
            lines -= 1;
            bytes -= line.bytes.len();
            to_forget.epoch_keys.push(line.hash);
        }
        if to_forget.is_empty() {
            return;
        }
        tracing::warn!("lines with keys that no people record names are forgotten: there are too many");
        let forgotten = self.keeper_mut().forget_people(&to_forget);
        self.close_if_not_kept(&forgotten);
        if let Some(part) = self.signed_in_mut().and_then(|signed_in| signed_in.part.as_mut()) {
            part.forget_lines(&to_forget.epoch_keys);
        }
    }

    /// Whether a user of the document signed the people record in `bytes`, or one of the first who came with a code, or it is how a confirmed user came in, as
    /// far as is known: nobody is while it is locked.
    fn is_a_users(&self, bytes: &[u8]) -> bool {
        self.people().is_some_and(|people| {
            let part = self.signed_in().and_then(|signed_in| signed_in.part.as_ref());
            let record = part.and_then(|part| part.opens(bytes));
            let is_lacking = || {
                let clear = read_people_record(bytes);
                clear.is_some_and(|clear| people.lacking_acceptances().contains(&clear.id))
            };
            record.is_some_and(|record| people.keeps_what_is_signed_with(&record.signer) || is_lacking())
        })
    }

    /// Whether the slot whose hash is `slot` lets somebody in, by the people records.
    fn names_slot(&self, slot: KeySlotHash) -> bool {
        self.people().is_some_and(|people| people.names_slot(slot))
    }

    /// Works out the people of the document from all its records, for who is signed in, and the epochs. A store that cannot be read leaves
    /// them as they were: its next write fails too, and closes the document.
    fn work_out_the_people_anew(&mut self) {
        let Ok(kept) = self.store().people() else { return };
        let Some(SignedIn {
            part: Some(part),
            people,
            ..
        }) = self.signed_in_mut()
        else {
            return;
        };
        part.take_in(&kept);
        if let Some(anew) = part.people(people.first_record()) {
            *people = anew;
        }
        self.work_out_the_epochs_anew();
    }

    /// The people records and key slots here, for who wants to sign in.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub(crate) fn kept_people(&self) -> Result<KeptPeople, S::Error> {
        self.store().people()
    }
}

/// What of `kept` isn't what its hash says: somebody changed it in the file. It would never come again, as other devices are told that it is here.
pub(super) fn changed_in(kept: &KeptPeople) -> ToForget {
    let is_changed = |hash: &[u8; 32], bytes: &[u8]| sha256(bytes) != *hash;
    let (lines, records, slots) = (kept.epoch_keys.iter(), kept.records.iter(), kept.key_slots.iter());
    ToForget {
        epoch_keys: lines
            .filter(|line| is_changed(&line.hash.0, &line.bytes))
            .map(|line| line.hash)
            .collect(),
        records: records
            .filter(|record| is_changed(&record.hash.0, &record.bytes))
            .map(|record| record.hash)
            .collect(),
        key_slots: slots
            .filter(|slot| is_changed(&slot.hash.0, &slot.bytes))
            .map(|slot| slot.hash)
            .collect(),
    }
}

/// The most lines with epochs' keys that no people record names, and their bytes together.
const UNNAMED_LINES: (usize, usize) = (256, 4 * 1024 * 1024);

/// How many people records and key slots a document may have before more are passed over.
#[derive(Clone, Copy)]
pub(super) struct Most {
    records: usize,
    /// The bytes of all records together.
    bytes: usize,
    key_slots: usize,
}

impl Most {
    /// As many as there are, for what is made here.
    pub(super) const ANY: Self = Self {
        records: usize::MAX,
        bytes: usize::MAX,
        key_slots: usize::MAX,
    };
}

#[cfg(test)]
mod tests;
