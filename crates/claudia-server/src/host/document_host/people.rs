//! The document host's core, for people records and key slots between devices (D3203): it keeps what is new as it came, and
//! passes it on once, also while the document is locked. Once somebody is signed in, the people of the document are worked
//! out anew from each new record.

use claudia_core::people::People;
use claudia_core::storage::{KeptPeople, KeySlotHash, Store};

use super::{DocumentHost, HostNow, HostOutput};
use crate::host::connections::{ConnectionEvent, ConnectionKey, StepRefusal};
use crate::host::people::{KEY_SLOTS_LIMIT, PEOPLE_RECORDS_LIMIT, PeopleBytes, PeopleHave};
use crate::people_records;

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
        Ok(PeopleHave::of(&self.store().people()?))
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
        let most = if from.is_some() {
            Most {
                records: PEOPLE_RECORDS_LIMIT,
                key_slots: KEY_SLOTS_LIMIT,
            }
        } else {
            Most::ANY
        };
        let before = self.people().cloned();
        let mut news = PeopleBytes::default();
        let kept = self.keep_people(people, most, &mut news);
        self.close_if_not_kept(&kept);
        let mut output = HostOutput {
            connections: self.to_subscribed_to_people(from, news),
            ..HostOutput::default()
        };
        if self.people() != before.as_ref() {
            let answered = self.answer_the_people();
            output.connections.extend(answered);
            let mut output = self.follow_the_people(before.as_ref(), output, now);
            // It may be known now who opened what.
            output.extend(self.read_what_can_be(Vec::new(), now));
            return Ok(output);
        }
        Ok(output)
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

    /// Stores what of `people` is new, and adds it to `news`: the records first, as they name the slots; and no slot once the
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
        let (records, key_slots) = people.named();
        for record in records {
            if records_here >= most.records && !self.is_a_users(&record.bytes) {
                tracing::warn!("a people record is passed over: the document has as many as a device keeps");
                continue;
            }
            let bytes = record.bytes.clone();
            if self.keeper_mut().add_people_record(record)? {
                records_here += 1;
                news.records.push(bytes);
            }
        }
        if !news.records.is_empty() {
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

    /// Whether a user of the document signed the people record in `bytes`, or one of the first who came with a code, as far as is
    /// known: nobody is while it is locked.
    fn is_a_users(&self, bytes: &[u8]) -> bool {
        self.people().is_some_and(|people| {
            people_records::read(bytes).is_some_and(|record| people.keeps_what_is_signed_with(&record.signer))
        })
    }

    /// Whether the slot whose hash is `slot` lets somebody in, by the people records.
    fn names_slot(&self, slot: KeySlotHash) -> bool {
        self.people().is_some_and(|people| people.names_slot(slot))
    }

    /// Works out the people of the document from all its records, for who is signed in. A store that cannot be read leaves
    /// them as they were: its next write fails too, and closes the document.
    fn work_out_the_people_anew(&mut self) {
        let Some(first) = self.people().map(People::first_record) else {
            return;
        };
        if let Ok(Some(people)) = self.people_since(first)
            && let Some(signed_in) = self.signed_in_mut()
        {
            signed_in.people = people;
        }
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

/// How many people records and key slots a document may have before more are passed over.
#[derive(Clone, Copy)]
pub(super) struct Most {
    records: usize,
    key_slots: usize,
}

impl Most {
    /// As many as there are, for what is made here.
    pub(super) const ANY: Self = Self {
        records: usize::MAX,
        key_slots: usize::MAX,
    };
}

#[cfg(test)]
mod tests;
