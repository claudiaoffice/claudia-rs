//! What makes somebody a user of a document: their keys, their key slot and the people records that say so (D3194, D3197).

use std::collections::BTreeSet;
use std::sync::Arc;

use claudia_core::people::{PeopleChange, PeopleRecord, PublicKeys};
use claudia_core::replication::AuthorId;
use claudia_core::storage::{KeySlotHash, PeopleRecordId};
use claudia_encrypt::{
    AccessKey, DocumentSalt, EntryMarks, EpochKeys, KeyHolder, KeySlotContent, KeySlotKey, PasswordCost,
    ReceivingKeyPair, Secret, SigningKeyPair, random, sha256, unused_key_slots,
};

use crate::host::{PeopleBytes, SlotHolder};
use crate::people_records;
use crate::program::DocumentId;
use crate::sealed::{DocumentBytes, EpochKeysLine, NewEpoch, OwnKeys, hash_of_line, seal_people_record};

/// The keys of somebody new in a document, or of an invitation, and what is made of them.
pub(super) struct NewKeys {
    /// The pair to sign with.
    pub(super) signing: SigningKeyPair,
    receiving: ReceivingKeyPair,
    /// The public halves.
    pub(super) public: PublicKeys,
}

impl NewKeys {
    pub(super) fn draw() -> Result<Self, claudia_encrypt::Error> {
        let (signing, receiving) = (SigningKeyPair::draw()?, ReceivingKeyPair::draw()?);
        let public = people_records::public_keys(&signing, &receiving)?;
        Ok(Self {
            signing,
            receiving,
            public,
        })
    }

    /// The id of who has them.
    pub(super) fn user(&self) -> AuthorId {
        people_records::user_of(&self.public.signing)
    }

    /// What a slot that holds them holds, in the document whose first people record is `first`; and the pair to sign with, for
    /// who goes on with it.
    pub(super) fn into_content(
        self,
        first: PeopleRecordId,
    ) -> Result<(KeySlotContent, SigningKeyPair), claudia_encrypt::Error> {
        let content = KeySlotContent {
            user: self.user().0,
            signing: SigningKeyPair::of_private(&*self.signing.private()?)?,
            receiving: self.receiving,
            invitation_receiving: None,
            key_records_secret: Secret::new(random::bytes()?),
            first_people_record: first.0,
        };
        Ok((content, self.signing))
    }
}

/// The first user of a new document, who owns it.
#[derive(Debug)]
pub struct Founder {
    /// Who they are, by what their slot holds.
    holder: SlotHolder,
    /// The slot that opens with their name and password.
    pub key_slot: KeySlotHash,
    /// The line with the keys of the document's first epoch; its first three people records, which make them the owner, name their slot and
    /// begin the epoch; and its key slots: theirs, and the unused ones that bring their number up to a multiple of 8.
    pub people: PeopleBytes,
}

impl Founder {
    /// Makes the user `name`, who opens the new document `document` with `password`, its key slots made at `cost`. Slow on
    /// purpose, as Argon2id is: run it where it holds up nothing else (coding standards §14).
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers or no memory.
    pub fn of(
        document: DocumentId,
        name: &str,
        password: &str,
        cost: PasswordCost,
    ) -> Result<Self, claudia_encrypt::Error> {
        let new = NewKeys::draw()?;
        let keys = new.public.clone();
        let of = DocumentBytes::of(document.creating_step());
        let founded = people_records::signed(
            &PeopleRecord {
                signer: keys.signing.clone(),
                knew: BTreeSet::new(),
                change: PeopleChange::Founded {
                    document: document.creating_step(),
                    user: new.user(),
                    name: name.to_owned(),
                    keys: keys.clone(),
                },
            },
            &new.signing,
        )?;
        let first = people_records::id_of(&founded);
        let (content, signing) = new.into_content(first)?;
        let slot = KeySlotKey::derive(salt_of(document), name, password, cost)?.seal(&content)?;
        let user = AuthorId(content.user);
        let (own, _) = OwnKeys::of_slot(content);
        let key_slot = KeySlotHash(sha256(&slot));
        let (epoch, begun, line) = first_epoch(&own)?;
        let mut records = vec![founded];
        for change in [PeopleChange::KeySlotMade { key_slot }, begun] {
            let record = PeopleRecord {
                signer: keys.signing.clone(),
                knew: [first].into(),
                change,
            };
            records.push(people_records::signed(&record, &signing)?);
        }
        let seal = |record: Vec<u8>| seal_people_record(of, &record, &[(None, &epoch)], &signing);
        let records = records.into_iter().filter_map(|record| seal(record).transpose());
        let records = records.collect::<Result<_, _>>()?;
        let mut key_slots = vec![slot];
        key_slots.extend(unused_key_slots(&epoch.unused_slots_secret(), cost, key_slots.len()));
        Ok(Self {
            holder: SlotHolder {
                document: document.creating_step(),
                user,
                first_people_record: first,
                signing: Arc::new(signing),
                own: Arc::new(own),
            },
            key_slot,
            people: PeopleBytes {
                epoch_keys: vec![line],
                records,
                key_slots,
            },
        })
    }

    /// Who they are, by what their slot holds.
    #[must_use]
    pub fn holder(&self) -> SlotHolder {
        self.holder.clone()
    }
}

/// The first epoch of a document, whose founder has `own`: its keys, what begins it, and the line that gives them the keys.
fn first_epoch(own: &OwnKeys) -> Result<(EpochKeys, PeopleChange, Vec<u8>), claudia_encrypt::Error> {
    let (keys, access_key, marks) = (EpochKeys::draw()?, AccessKey::draw()?, EntryMarks::draw()?);
    let new = NewEpoch {
        follows: &[],
        access_key: &access_key,
        devices: &[],
    };
    let line = EpochKeysLine::of(&keys, &[(KeyHolder::Own(&own.secret), &keys)], &marks, Some(new))?;
    // Keys just drawn are all four.
    let line = line.map_or_default(|line| line.to_bytes());
    let begun = PeopleChange::EpochBegun {
        follows: BTreeSet::new(),
        key_hashes: keys.hashes().map_or_default(|hashes| hashes.0),
        access_key_hash: access_key.hash(),
        keys: hash_of_line(&line),
        marks: marks.0,
    };
    Ok((keys, begun, line))
}

/// The salt of the document `document` (D3201).
#[must_use]
pub fn salt_of(document: DocumentId) -> DocumentSalt {
    DocumentSalt::of_document(document.to_string().as_bytes())
}

/// Whether a user may choose `password`: at least 8 characters, with a capital letter, a small letter and a digit. A
/// password somebody has already is not asked this.
#[must_use]
pub fn may_be_chosen(password: &str) -> bool {
    password.chars().count() >= LEAST_CHARACTERS
        && password.chars().any(char::is_uppercase)
        && password.chars().any(char::is_lowercase)
        && password.chars().any(char::is_numeric)
}

/// The fewest characters of a password.
const LEAST_CHARACTERS: usize = 8;

#[cfg(test)]
mod tests {
    use claudia_core::people::Role;
    use claudia_core::replication::{Dot, OpeningId};
    use claudia_core::storage::KeptPeople;
    use claudia_encrypt::{KEY_SLOT, KeySlotTry, open_key_slot};

    use super::*;
    use crate::sealed::PeoplePart;

    const THESIS: DocumentId = DocumentId::of_creating_step(Dot {
        opening: OpeningId::from_random(1),
        counter: 1,
    });

    /// Must not break: E18.14. The key risk of the people records: a document whose creator is not its owner by them, or
    /// whose slot doesn't open, is lost to her.
    #[test]
    fn must_not_break_who_founds_a_document_owns_it_and_opens_her_slot() {
        let founder = Founder::of(THESIS, "Ana", "Thesis-2027", PasswordCost::cheap()).unwrap();
        let (epoch_keys, records, _) = founder.people.clone().named();
        let kept = KeptPeople {
            epoch_keys,
            records,
            ..KeptPeople::default()
        };
        let slots = &founder.people.key_slots;
        assert_eq!((kept.records.len(), slots.len()), (3, 8));
        assert!(slots.iter().all(|slot| slot.len() == KEY_SLOT));
        let opened = open_key_slot(slots, salt_of(THESIS), "ana", "Thesis-2027").unwrap();
        let KeySlotTry::Opened { slots: mut opened, .. } = opened else {
            panic!("her name and password open none of the slots");
        };
        let (slot, content) = opened.remove(0);
        let (user, first) = (AuthorId(content.user), PeopleRecordId(content.first_people_record));
        let (own, signing) = OwnKeys::of_slot(content);
        let mut part = PeoplePart::new(DocumentBytes::of(THESIS.creating_step()), Arc::new(own));
        part.take_in(&kept);
        assert_eq!(part.read().records.len(), 3, "she reads all of them");
        let people = part.people(first).unwrap();
        let ana = people.user(user).unwrap();
        assert_eq!(people.document(), THESIS.creating_step());
        assert_eq!((ana.name.as_str(), ana.role), ("Ana", Role::Owner));
        assert_eq!(ana.keys.signing.0, signing.public().0);
        assert_eq!(ana.key_slot, Some(founder.key_slot));
        assert_eq!(founder.key_slot, KeySlotHash(sha256(&slots[slot])));
        assert_eq!(founder.holder().user, user);
    }

    #[test]
    fn documents_have_salts_of_their_own() {
        let other = |opening, counter| {
            salt_of(DocumentId::of_creating_step(Dot {
                opening: OpeningId::from_random(opening),
                counter,
            }))
        };
        assert_eq!(other(1, 1), salt_of(THESIS));
        assert_ne!(other(2, 1), salt_of(THESIS));
        assert_ne!(other(1, 2), salt_of(THESIS));
    }

    #[test]
    fn a_password_has_8_characters_a_capital_a_small_letter_and_a_digit() {
        for password in ["Thesis27", "Über das 1", "ÄÖÜß1234", " Aa1    "] {
            assert!(may_be_chosen(password), "{password}");
        }
        for password in ["", "Thesi27", "thesis27", "THESIS27", "Thesis-x", "12345678"] {
            assert!(!may_be_chosen(password), "{password}");
        }
    }
}
