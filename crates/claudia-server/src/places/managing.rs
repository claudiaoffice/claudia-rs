//! What this device's person does with the places (D3215): renames one, gives it another address, connects now, removes it; and
//! renames this device. And what the diallers find at the places' addresses.

use std::collections::BTreeSet;

use claudia_encrypt::DeviceId;
use tokio::sync::oneshot;

use super::links::ToSay;
use super::names::shown_name;
use super::offers::{ReceivedState, Sent, SentState};
use super::{DeviceAddress, Places, State};
use crate::connection::wire::{Message, OfferAnswer};
use crate::program::DocumentId;

/// How far a Connect that the person pressed has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Try {
    /// It waits for the dialler, which may be in the middle of an attempt that began before.
    Asked,
    /// The dialler tries.
    Running,
    /// Nobody was reached. The dialler goes on by itself.
    NotReached,
}

/// Another device than the place, found at the place's address.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct OtherDevice {
    /// What it calls itself. Never logged (coding standards §6).
    pub(super) name: String,
    pub(super) address: DeviceAddress,
}

/// An address the person gave a place, which is dialled before it is kept.
pub(super) struct Check {
    device: DeviceId,
    address: DeviceAddress,
    /// Closed once the page that asked no longer waits, as when the person pressed Cancel: nothing is changed then.
    tell: oneshot::Sender<AddressChange>,
}

/// What became of an address the person gave a place.
#[derive(Clone, PartialEq, Eq)]
pub enum AddressChange {
    /// It is the place's from now on: the place answered there, or no claudia did.
    Kept,
    /// Not changed: a different device answered there, which calls itself so.
    OtherDevice(String),
    /// Not changed: it is this device's own.
    OwnDevice,
    /// Not changed: it was given another address meanwhile.
    Overtaken,
    /// It is no place any more.
    NoPlace,
}

/// What the person asks of a place can't be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceRefusal {
    /// It is no place of this device, or no longer.
    NoPlace,
    /// No address is known to reach it at: it connects by itself.
    NoAddress,
}

impl Places {
    /// Calls the place `device` `name` from now on, on this device only; as it calls itself when that is empty, or the same.
    ///
    /// # Errors
    ///
    /// [`PlaceRefusal::NoPlace`].
    pub fn rename(&self, device: DeviceId, name: &str) -> Result<(), PlaceRefusal> {
        let name = shown_name(name);
        self.change(|state| {
            let place = state.known.get(device).ok_or(PlaceRefusal::NoPlace)?;
            let called = (!name.is_empty() && name != place.name).then_some(name);
            state.known.change(device, |place| place.called = called);
            state.name_in_offers(device);
            Ok(())
        })
    }

    /// Gives the place `device` the address `address`, once it is known who answers there: not when that is another device, as
    /// a mistyped address must not swap one for another. What became of it. Dropping the future changes nothing any more.
    ///
    /// # Errors
    ///
    /// [`PlaceRefusal::NoPlace`].
    pub async fn move_to(&self, device: DeviceId, address: DeviceAddress) -> Result<AddressChange, PlaceRefusal> {
        let (tell, told) = oneshot::channel();
        self.change(|state| {
            let place = state.known.get(device).ok_or(PlaceRefusal::NoPlace)?;
            let is_there = place.address.as_ref() == Some(&address);
            // What is found late at an address given before says nothing of this one.
            state.end_checks(device, &AddressChange::Overtaken);
            if is_there {
                let _ = tell.send(AddressChange::Kept);
                return Ok(());
            }
            let number = state.next_check;
            state.next_check += 1;
            state.checks.insert(number, Check { device, address, tell });
            Ok(())
        })?;
        // Every check ends, also when its place is removed; only a program that stops ends none.
        Ok(told.await.unwrap_or(AddressChange::NoPlace))
    }

    /// Dials the place `device` now, instead of after the dialler's wait. The pages show how that goes.
    ///
    /// # Errors
    ///
    /// When it is no place, or can't be dialled.
    pub fn connect_now(&self, device: DeviceId) -> Result<(), PlaceRefusal> {
        self.change(|state| {
            let place = state.known.get(device).ok_or(PlaceRefusal::NoPlace)?;
            place.address.as_ref().ok_or(PlaceRefusal::NoAddress)?;
            if !state.is_online(device) {
                state.tries.insert(device, Try::Asked);
            }
            Ok(())
        })
    }

    /// Removes the place `device`: its connections end, and so does every offer between the two. The documents stay. The other
    /// device is told no more than any stranger is.
    ///
    /// # Errors
    ///
    /// [`PlaceRefusal::NoPlace`].
    pub fn remove(&self, device: DeviceId) -> Result<(), PlaceRefusal> {
        self.change(|state| {
            if !state.known.has(device) {
                return Err(PlaceRefusal::NoPlace);
            }
            state.remove(device);
            Ok(())
        })
    }

    /// Calls this device `name` from now on, also for its places, which are told if they are connected; whether it is a name.
    pub fn rename_this_device(&self, name: &str) -> bool {
        let name = shown_name(name);
        if name.is_empty() {
            return false;
        }
        self.change(|state| {
            if let Err(error) = state.this.rename(&self.data, name) {
                tracing::error!(%error, "this device's name could not be written; it holds until claudia stops");
            }
            let places: Vec<_> = state
                .links
                .keys()
                .copied()
                .filter(|&device| state.known.has(device))
                .collect();
            for device in places {
                state.tell(device, ToSay::Hello);
            }
        });
        true
    }

    /// Completes once the person wants `device` dialled now.
    pub(crate) async fn wanted_now(&self, device: DeviceId) {
        self.once(|state| (state.tries.get(&device) == Some(&Try::Asked)).then_some(()))
            .await;
    }

    /// The dialler of `device` begins an attempt: whether the person waits for it.
    pub(crate) fn attempt_begins(&self, device: DeviceId) -> bool {
        self.change(|state| {
            let asked = state.tries.get_mut(&device).filter(|tried| **tried == Try::Asked);
            asked.map(|tried| *tried = Try::Running).is_some()
        })
    }

    /// The attempt of the dialler of `device` ended, or the connection it made did.
    pub(crate) fn attempt_ended(&self, device: DeviceId) {
        self.change(|state| {
            if let Some(tried) = state.tries.get_mut(&device).filter(|tried| **tried == Try::Running) {
                *tried = Try::NotReached;
            }
        });
    }

    /// Nobody answers at `address`, where `device` was dialled: no other device does either.
    pub(crate) fn nobody_at(&self, device: DeviceId, address: &DeviceAddress) {
        self.change(|state| {
            if state.others.get(&device).is_some_and(|other| other.address == *address) {
                state.others.remove(&device);
            }
        });
    }

    /// The addresses to be dialled before they are kept, by their numbers.
    pub(crate) fn addresses_to_check(&self) -> Vec<u64> {
        self.state().checks.keys().copied().collect()
    }

    /// The address to be dialled for the check `number`, if it still waits.
    pub(crate) fn address_to_check(&self, number: u64) -> Option<DeviceAddress> {
        self.state().checks.get(&number).map(|check| check.address.clone())
    }

    /// Nobody said who they are at the address of the check `number`, if it still waits: the person may know better, and the
    /// address is kept.
    pub(crate) fn nobody_said_who(&self, number: u64) {
        self.change(|state| {
            if let Some(check) = state.checks.remove(&number) {
                state.keep_address(check);
            }
        });
    }

    /// Completes once there are documents whose last place was removed and whose document hosts were not told yet: those. One
    /// that a place has again is not among them.
    pub(crate) async fn without_place(&self) -> BTreeSet<DocumentId> {
        self.once(|state| {
            let documents = state.known.without_place();
            (!documents.is_empty()).then(|| documents.clone())
        })
        .await
    }

    /// Whether `document` is still without a place; if one has it again, its document host needs not be told any more.
    pub(crate) fn is_without_place(&self, document: DocumentId) -> bool {
        let mut state = self.state();
        if state.is_with_a_place_but(document, None) {
            state.known.told_without_place(document);
        }
        state.known.without_place().contains(&document)
    }

    /// The document host of `document` was told that no place is left that has it.
    pub(crate) fn told_without_place(&self, document: DocumentId) {
        self.state().known.told_without_place(document);
    }

    /// Completes once `device` is no place.
    pub(crate) async fn no_place_any_more(&self, device: DeviceId) {
        self.once(|state| (!state.known.has(device)).then_some(())).await;
    }
}

impl State {
    /// Whether `device` is a place that is connected, and showed that this device is one of its own.
    pub(super) fn is_online(&self, device: DeviceId) -> bool {
        self.known.has(device) && self.links.get(&device).is_some_and(|link| link.told)
    }

    fn remove(&mut self, device: DeviceId) {
        let mut had = self.documents_of(device);
        had.extend(self.known.get(device).into_iter().flat_map(|place| &place.had));
        // It came from there, though the place has not told of it yet.
        had.extend(self.offers.received.iter().filter_map(|received| match received.state {
            ReceivedState::Arrived(document) if received.device == device => Some(document),
            _ => None,
        }));
        had.retain(|&document| !self.is_with_a_place_but(document, Some(device)));
        self.known.remove(device, had);
        self.tries.remove(&device);
        self.others.remove(&device);
        self.end_checks(device, &AddressChange::NoPlace);
        // Nothing between the two goes on: what is made or answered again on a later connection would make it a place again.
        let mut taken_back = Vec::new();
        self.offers.sent.retain_mut(|sent| {
            if sent.device != Some(device) {
                return true;
            }
            sent.settled = true;
            if sent.is_open() {
                taken_back.push(sent.offer);
            }
            !sent.is_open()
        });
        for offer in taken_back {
            self.offers.take_back(device, offer);
        }
        let mut declined = Vec::new();
        for received in self
            .offers
            .received
            .iter_mut()
            .filter(|received| received.device == device)
        {
            if received.is_open() || matches!(received.state, ReceivedState::Coming(_)) {
                received.state = ReceivedState::Declined;
                declined.push(received.offer);
            }
        }
        for offer in declined {
            self.say(device, Message::OfferAnswer(OfferAnswer { offer, accepted: false }));
        }
        self.tell_what_was_taken_back(device);
        self.tell(device, ToSay::LetGo);
    }

    /// The documents the place `device` has too, as far as this device knows: as it told, or accepted and still to be told.
    fn documents_of(&self, device: DeviceId) -> BTreeSet<DocumentId> {
        let mut documents = self.known.get(device).map_or_default(|place| place.documents.clone());
        if let Some(link) = self.links.get(&device) {
            documents.extend(&link.common);
        }
        let accepted = |sent: &&Sent| sent.device == Some(device) && sent.state == SentState::Accepted && !sent.settled;
        documents.extend(self.offers.sent.iter().filter(accepted).map(|sent| sent.document));
        documents
    }

    /// Whether a place other than `but` has `document`.
    fn is_with_a_place_but(&self, document: DocumentId, but: Option<DeviceId>) -> bool {
        self.known
            .iter()
            .any(|(device, _)| Some(device) != but && self.documents_of(device).contains(&document))
    }

    /// The addresses `device` was to be given are not looked at any more: whoever waits is told `why`.
    fn end_checks(&mut self, device: DeviceId, why: &AddressChange) {
        let ended: Vec<_> = self.checks.extract_if(.., |_, check| check.device == device).collect();
        for (_, check) in ended {
            let _ = check.tell.send(why.clone());
        }
    }

    /// `device`, which calls itself `name`, is a place, reached at `address`, as an offer between the two was accepted.
    pub(super) fn meet(&mut self, device: DeviceId, name: String, address: Option<DeviceAddress>) {
        self.known.meet(device, name, address);
        // The other device was found at the address of before.
        let kept = self.known.get(device).and_then(|place| place.address.as_ref());
        if self
            .others
            .get(&device)
            .is_some_and(|other| Some(&other.address) != kept)
        {
            self.others.remove(&device);
        }
    }

    /// The device `dialled` was looked for at `address`, and another answered, which calls itself `name`.
    pub(super) fn other_answered(&mut self, dialled: DeviceId, address: &DeviceAddress, name: &str) {
        // One that ends late may have dialled an address the place no longer has.
        let is_its = self
            .known
            .get(dialled)
            .is_some_and(|place| place.address.as_ref() == Some(address));
        if is_its {
            let other = OtherDevice {
                name: name.to_owned(),
                address: address.clone(),
            };
            self.others.insert(dialled, other);
        }
    }

    /// `device` itself answered at the address of a check, or another did, which calls itself `name`: whether it was the place.
    pub(super) fn answered_check(&mut self, number: u64, device: DeviceId, name: &str) -> bool {
        let Some(check) = self.checks.remove(&number) else {
            return false;
        };
        if check.device != device {
            let _ = check.tell.send(AddressChange::OtherDevice(name.to_owned()));
            return false;
        }
        self.keep_address(check);
        true
    }

    /// Another device answered at the address of the check `number`, called `name`, which proved no id.
    pub(super) fn other_answered_check(&mut self, number: u64, name: &str) {
        if let Some(check) = self.checks.remove(&number) {
            let _ = check.tell.send(AddressChange::OtherDevice(name.to_owned()));
        }
    }

    /// This device itself answered at the address of the check `number`.
    pub(super) fn checked_itself(&mut self, number: u64) {
        if let Some(check) = self.checks.remove(&number) {
            let _ = check.tell.send(AddressChange::OwnDevice);
        }
    }

    fn keep_address(&mut self, Check { device, address, tell }: Check) {
        if tell.is_closed() {
            return;
        }
        self.known.change(device, |place| place.address = Some(address));
        self.others.remove(&device);
        self.tries.remove(&device);
        let _ = tell.send(AddressChange::Kept);
    }

    /// The offers between this device and the place `device` say what it is called now.
    pub(super) fn name_in_offers(&mut self, device: DeviceId) {
        let Some(name) = self.known.get(device).map(|place| place.shown_name().to_owned()) else {
            return;
        };
        for sent in self.offers.sent.iter_mut().filter(|sent| sent.device == Some(device)) {
            name.clone_into(&mut sent.device_name);
        }
        for received in self
            .offers
            .received
            .iter_mut()
            .filter(|received| received.device == device)
        {
            name.clone_into(&mut received.device_name);
        }
    }

    /// The device `offer` is for is a place, at whose address another answered, which calls itself `name`.
    pub(super) fn other_for_offer(&mut self, offer: crate::connection::wire::OfferId, name: &str) {
        let Some(sent) = self.offers.sent(offer) else { return };
        sent.state = SentState::OtherDevice;
        if let (Some(device), Some(address)) = (sent.device, sent.address.clone()) {
            self.other_answered(device, &address, name);
        }
    }
}
