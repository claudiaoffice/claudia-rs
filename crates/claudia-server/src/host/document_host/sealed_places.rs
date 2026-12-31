//! Presence and previews as they travel (D3162, D3196): each is sealed for who counts and signed by its opening, whose record it brings along. A device where
//! nobody is signed in checks the signatures alone, and passes them on.

use std::collections::BTreeMap;

use claudia_core::people::{People, PeopleRecord};
use claudia_core::replication::{AuthorId, OpeningId};
use claudia_core::storage::{PeopleRecordId, SealedOpening, Store};

use claudia_encrypt::{VerifyingKey, sha256};

use super::DocumentHost;
use super::openings::Reading;
use super::peer_places::PeerPlaces;
use crate::host::ReadBody;
use crate::sealed::{SharedPlace, check_opening_of_places, check_place, open_place, split_record, with_record};

/// What a presence or preview of another device reads as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PlaceRead<T> {
    /// This, of the user who opened what made it: `None` where nothing is sealed.
    Read(T, Option<AuthorId>),
    /// Nothing now: nobody is signed in, its keys or its user are still to come, or it is of another format. It is kept and passed on.
    Unread,
    /// It is none, or nobody made it who may.
    Never,
    /// Its opening didn't sign it: whoever sent it could tell.
    Forged,
}

/// The record of an opening that came with its presence or a preview, checked: it comes along each time, and checking it takes long.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CheckedRecord {
    hash: [u8; 32],
    key: VerifyingKey,
    /// Whose the opening is, once that is known.
    user: Option<AuthorId>,
}

impl PeerPlaces {
    /// The record of `opening` whose hash is `hash`, if it was checked already.
    fn known_record(&self, opening: OpeningId, hash: [u8; 32]) -> Option<CheckedRecord> {
        self.records.get(&opening).filter(|known| known.hash == hash).cloned()
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// What `body`, which came for `what` of `opening`, reads as by `decode`.
    pub(super) fn read_place<T>(
        &mut self,
        (opening, what): (OpeningId, SharedPlace),
        body: &[u8],
        decode: impl Fn(&[u8]) -> ReadBody<T>,
    ) -> PlaceRead<T> {
        let read = |plain: &[u8], user| match decode(plain) {
            ReadBody::Read(read) => PlaceRead::Read(read, user),
            ReadBody::OtherFormat => PlaceRead::Unread,
            ReadBody::Malformed => PlaceRead::Never,
        };
        let Some(sealing) = &self.sealing else {
            return if self.signed_in().is_none() {
                PlaceRead::Unread
            } else {
                read(body, None)
            };
        };
        let Some((record, sealed)) = split_record(body) else {
            return PlaceRead::Forged;
        };
        let place = sealing.place_of(opening);
        let hash = sha256(record);
        let known = self.places.known_record(opening, hash).or_else(|| {
            let clear = check_opening_of_places(place.document, record)?;
            (clear.id == place.opening).then_some(CheckedRecord {
                hash,
                key: clear.key,
                user: None,
            })
        });
        let Some(mut known) = known else {
            return PlaceRead::Forged;
        };
        let Some(checked) = check_place(what, sealed, &place, &known.key) else {
            return PlaceRead::Forged;
        };
        self.places.records.insert(opening, known.clone());
        let Some(signed_in) = self.signed_in() else {
            return PlaceRead::Unread;
        };
        let (Some(reading), Some(part)) = (&signed_in.reading, &signed_in.part) else {
            return PlaceRead::Unread;
        };
        let record = SealedOpening {
            id: opening,
            bytes: record.to_vec(),
        };
        let here = &part.read().records;
        let user = match known.user {
            Some(user) => user,
            None => match reading.user_by(&record, &signed_in.people, here) {
                None => return PlaceRead::Unread,
                Some(Err(_)) => return PlaceRead::Never,
                Some(Ok(user)) => user,
            },
        };
        if signed_in.people.out(user).is_some() {
            return PlaceRead::Never;
        }
        let Some(keys) = reading.keyring().keys_of(checked.epoch) else {
            return PlaceRead::Unread;
        };
        let opened = open_place(what, &checked, &place, &keys);
        known.user = Some(user);
        self.places.records.insert(opening, known);
        opened.map_or(PlaceRead::Never, |plain| read(&plain, Some(user)))
    }

    /// `body` for `what` of this opening, as it goes to other devices; `None` when it can't be sealed so that nobody reads it who is out.
    pub(super) fn sealed_place(&mut self, what: SharedPlace, body: &[u8]) -> Option<Vec<u8>> {
        if self.sealing.is_none() {
            return Some(body.to_vec());
        }
        let signed_in = self.signed_in_mut()?;
        let epoch = signed_in.epochs.as_ref()?.for_places?;
        signed_in.reading.as_mut()?.seal_place(epoch, what, body)
    }

    /// Whether there is an epoch to seal presence and previews with.
    pub(super) fn can_share_places(&self) -> bool {
        let epochs = self.signed_in().and_then(|signed_in| signed_in.epochs.as_ref());
        self.sealing.is_none() || epochs.is_some_and(|epochs| epochs.for_places.is_some())
    }
}

impl Reading {
    fn user_by(
        &self,
        record: &SealedOpening,
        people: &People,
        here: &BTreeMap<PeopleRecordId, PeopleRecord>,
    ) -> Option<Result<AuthorId, crate::sealed::NobodysOpening>> {
        self.openers().user_by(record, self.keyring(), people, here)
    }

    /// `body` for `what` of this opening, sealed with the keys of `epoch`, after the opening's record, sealed with them too.
    fn seal_place(&mut self, epoch: PeopleRecordId, what: SharedPlace, body: &[u8]) -> Option<Vec<u8>> {
        let keys = self.keyring().keys_of(epoch)?;
        let record = self.record_for_places(epoch, &keys)?;
        let place = self.own_place();
        let sealed = crate::sealed::seal_place(what, body, &place, (epoch, &keys), self.key());
        with_record(&record, &sealed.ok().flatten()?)
    }
}

#[cfg(test)]
mod tests {
    use claudia_encrypt::SigningKeyPair;

    use super::*;

    /// Whoever has an opening's key could sign another record of it, which names somebody else.
    #[test]
    fn another_record_of_an_opening_is_checked_anew() {
        let opening = OpeningId::from_random(1);
        let record = CheckedRecord {
            hash: [1; 32],
            key: SigningKeyPair::draw().unwrap().public(),
            user: None,
        };
        let mut places = PeerPlaces::default();
        places.records.insert(opening, record.clone());
        assert_eq!(places.known_record(opening, [1; 32]), Some(record));
        assert_eq!(places.known_record(opening, [2; 32]), None);
    }
}
