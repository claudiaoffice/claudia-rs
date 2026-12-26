//! The document host's core, for people records and key slots between devices (D3203): it keeps what is new as it came, and
//! passes it on once. Nobody judges them here: who is a user, and which slot a record drops, is Taiga #1215's.

use claudia_core::storage::{SEALED_LIMIT, Store};

use super::DocumentHost;
use crate::host::connections::{ConnectionEvent, ConnectionKey, StepRefusal};
use crate::host::people::{KEY_SLOTS_LIMIT, PeopleBytes, PeopleHave};

/// The most bytes of one key slot from another device: many times what version 1's have, which are all of one length.
const KEY_SLOT_LIMIT: usize = 4096;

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
        Ok(PeopleHave::of(&self.replica.store().people()?))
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
        let lacking = theirs.lacks(self.replica.store().people()?);
        self.connections.subscribe_to_people(connection);
        Ok(lacking)
    }

    /// Takes in `people`, from the other end of the connection `from`, or made here: what is new is stored and goes to every
    /// other connection subscribed. When the store fails, what was stored before still goes out, and the document closes
    /// (D3093).
    ///
    /// # Errors
    ///
    /// When a record or a slot is larger than a device takes: then nothing is kept.
    pub fn take_people(
        &mut self,
        from: Option<ConnectionKey>,
        people: PeopleBytes,
    ) -> Result<Vec<(ConnectionKey, ConnectionEvent)>, StepRefusal> {
        let within = |bytes: &[Vec<u8>], limit| bytes.iter().all(|bytes| bytes.len() <= limit);
        if !within(&people.records, SEALED_LIMIT) || !within(&people.key_slots, KEY_SLOT_LIMIT) {
            tracing::warn!("a people record or key slot over the limit is refused");
            return Err(StepRefusal::Limit);
        }
        let mut news = PeopleBytes::default();
        if self.keep_people(people, &mut news).is_err() {
            // Neither the error nor the document is logged: the error names the document's file (§6).
            tracing::warn!("a people record or key slot could not be stored; the document closes");
            self.write_failed = true;
        }
        if news.is_empty() {
            return Ok(Vec::new());
        }
        let others = self.connections.subscribed_to_people().filter(|&key| Some(key) != from);
        Ok(others.map(|key| (key, ConnectionEvent::People(news.clone()))).collect())
    }

    /// Stores what of `people` is new, and adds it to `news`: the records first, as they name the slots.
    fn keep_people(&mut self, people: PeopleBytes, news: &mut PeopleBytes) -> Result<(), S::Error> {
        let (records, key_slots) = people.named();
        for record in records {
            let bytes = record.bytes.clone();
            if self.replica.add_people_record(record)? {
                news.records.push(bytes);
            }
        }
        if key_slots.is_empty() {
            return Ok(());
        }
        let mut here = self.replica.store().people()?.key_slots.len();
        for slot in key_slots {
            if here >= KEY_SLOTS_LIMIT {
                tracing::warn!("a key slot is passed over: the document has as many as a device keeps");
                break;
            }
            let bytes = slot.bytes.clone();
            if self.replica.add_key_slot(slot)? {
                here += 1;
                news.key_slots.push(bytes);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
