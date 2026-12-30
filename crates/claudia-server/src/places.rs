//! The places: this device, the other devices it knows, and what their people offer each other (E18.14, D3212). No socket
//! and no document is here: `connection` holds the connections and tells what came on them, and the pages tell what their
//! person does.
//!
//! Everything about an offer belongs to the two devices, not to a connection, so that a short break or a second connection
//! loses nothing: each new connection to a device begins with the offers that are not finished, and an answer given is
//! given again when its offer comes again.

mod address;
pub(crate) mod hex;
mod known;
mod links;
mod managing;
mod names;
mod offers;
mod person;
mod shown;
#[cfg(test)]
mod tests;
mod this_device;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use claudia_encrypt::{DeviceId, DeviceKey};
use tokio::sync::watch;
use tokio::time::Instant;

pub use address::{DEVICE_PORT, DeviceAddress, OwnAddress};
use known::KnownPlaces;
use links::CurrentLink;
pub(crate) use links::{Met, PlaceLink, Reached, ToSay};
pub use managing::{AddressChange, PlaceRefusal};
use managing::{Check, OtherDevice, Try};
use offers::Offers;
pub use offers::{OfferedFile, ReceivedState, SentState};
pub use person::{NoLongerPossible, SendTo};
pub use shown::{DeviceShown, FileShown, OtherShown, OwnDeviceShown, PlaceShown, ReceivedShown, SentShown};
pub(crate) use shown::{device_of_text, offer_of_text, offer_text};
pub use this_device::ThisDevice;

use crate::Error;
use crate::connection::refusals::Refusals;
use crate::connection::wire::OfferId;
use crate::host::OfferedAs;
use crate::program::DocumentId;

/// An offer that is not finished outlives a break this long; after a longer one it no longer stands.
pub const SHORT_BREAK: Duration = Duration::from_secs(10);

/// What other devices tell of themselves is written at most this often, so that none can keep the disk busy.
const WRITE_TOLD_EVERY: Duration = Duration::from_secs(1);

/// This device, the places it knows, its connections to them and the offers, for the whole run of the program.
#[derive(Debug)]
pub struct Places {
    /// This device's id, which stays the same.
    id: DeviceId,
    /// Its key, which proves that id to others (D3187).
    key: DeviceKey,
    /// The data folder, where this device and its places are kept.
    data: PathBuf,
    state: Mutex<State>,
    /// What the pages show, sent each time it changed.
    shown: watch::Sender<Arc<DeviceShown>>,
    /// Told at every change, for the tasks of `connection`, which look at what there is to do.
    changed: watch::Sender<()>,
}

/// What changes while the program runs.
struct State {
    this: ThisDevice,
    known: KnownPlaces,
    /// The places the person wants connected now, and how that went.
    tries: BTreeMap<DeviceId, Try>,
    /// The places at whose address another device answered.
    others: BTreeMap<DeviceId, OtherDevice>,
    /// The addresses that are dialled before they are kept, by number.
    checks: BTreeMap<u64, Check>,
    /// The number of the next of them.
    next_check: u64,
    /// The one connection to each device that counts, a stranger's too.
    links: BTreeMap<DeviceId, CurrentLink>,
    /// The number of the next connection.
    next_link: u64,
    offers: Offers,
    own_address: OwnAddress,
    /// The offers of others refused for want of room, for the log.
    refused: Refusals,
}

impl std::fmt::Debug for State {
    /// Leaves the names out, so that they reach no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("State").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for DeviceShown {
    /// Leaves the names out, so that they reach no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("DeviceShown").finish_non_exhaustive()
    }
}

impl Places {
    /// The places of the device whose data folder is `data`: its id and name, and the places kept there.
    ///
    /// # Errors
    ///
    /// When `device.toml` or `places.toml` cannot be read or written, or is not what this program writes; when the system
    /// gives no random numbers for a new device's key.
    pub fn open(data: &Path) -> Result<Self, Error> {
        let (this, key) = ThisDevice::load(data)?;
        let id = this.id;
        let state = State {
            this,
            known: KnownPlaces::load(data)?,
            tries: BTreeMap::new(),
            others: BTreeMap::new(),
            checks: BTreeMap::new(),
            next_check: 0,
            links: BTreeMap::new(),
            next_link: 0,
            offers: Offers::default(),
            own_address: OwnAddress::TurnedOff,
            refused: Refusals::default(),
        };
        let shown = watch::Sender::new(Arc::new(DeviceShown::of(&state)));
        Ok(Self {
            id,
            key,
            data: data.to_owned(),
            state: Mutex::new(state),
            shown,
            changed: watch::Sender::new(()),
        })
    }

    /// This device.
    #[must_use]
    pub fn this_device(&self) -> ThisDevice {
        self.state().this.clone()
    }

    /// This device's id, made from its key.
    #[must_use]
    pub fn device_id(&self) -> DeviceId {
        self.key.id()
    }

    /// This device's key.
    pub(crate) fn key(&self) -> &DeviceKey {
        &self.key
    }

    /// What the pages show, now and each time it changes.
    #[must_use]
    pub fn shown(&self) -> watch::Receiver<Arc<DeviceShown>> {
        self.shown.subscribe()
    }

    /// Whether `device` is a place of this one.
    #[must_use]
    pub fn is_place(&self, device: DeviceId) -> bool {
        self.state().known.has(device)
    }

    /// Others reach this device at `address` from now on.
    pub(crate) fn reached_at(&self, address: OwnAddress) {
        if self.state().own_address != address {
            self.change(|state| state.own_address = address);
        }
    }

    /// Completes with what `look` finds, once it finds something: looked for now, and after every change.
    async fn once<T>(&self, look: impl Fn(&State) -> Option<T>) -> T {
        let mut changed = self.changed.subscribe();
        loop {
            changed.mark_unchanged();
            if let Some(found) = look(&self.state()) {
                return found;
            }
            // Its sender is `self`, so the wait ends only with a change.
            let _ = changed.changed().await;
        }
    }

    /// Knows `device` as a place, reached at `address`, as after an offer was accepted.
    #[cfg(test)]
    pub(crate) fn know(&self, device: DeviceId, address: Option<&str>) {
        let address = address.and_then(DeviceAddress::typed);
        self.change(|state| state.known.meet(device, String::new(), address));
    }

    /// The connection to `device` is to say this device's tags again, as when a document was named.
    #[cfg(test)]
    pub(crate) fn tags_are_to_be_said(&self, device: DeviceId) {
        self.change(|state| state.tell(device, ToSay::Tags));
    }

    /// Told at every change from now on.
    pub(crate) fn changes(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    /// The places that can be dialled, whether they are online or not.
    pub(crate) fn to_dial(&self) -> Vec<DeviceId> {
        let state = self.state();
        let reachable = state.known.iter().filter(|(_, place)| place.address.is_some());
        reachable.map(|(device, _)| device).collect()
    }

    /// Completes once `device`, a place, is not connected: the address to dial it at; `None` once it can't be dialled any
    /// more.
    pub(crate) async fn place_away(&self, device: DeviceId) -> Option<DeviceAddress> {
        self.once(|state| {
            if state.links.contains_key(&device) {
                return None;
            }
            Some(state.known.get(device).and_then(|place| place.address.clone()))
        })
        .await
    }

    /// The offers whose device has to be looked for at its address.
    pub(crate) fn offers_to_dial(&self) -> Vec<OfferId> {
        let state = self.state();
        let to_dial = state
            .offers
            .sent
            .iter()
            .filter(|sent| state.dials_for(sent.offer).is_some());
        to_dial.map(|sent| sent.offer).collect()
    }

    /// Where the device `offer` is for is to be looked for, and which it has to be if that is known; `None` when it is
    /// connected, or the offer no longer needs it.
    pub(crate) fn dial_for(&self, offer: OfferId) -> Option<(DeviceAddress, Option<DeviceId>)> {
        self.state().dials_for(offer)
    }

    /// The documents that this device and each place connected now both have.
    pub(crate) fn common_with(&self) -> Vec<(DeviceId, BTreeSet<DocumentId>)> {
        let state = self.state();
        let connected = state.links.iter().filter(|(device, _)| state.known.has(**device));
        connected.map(|(&device, link)| (device, link.common.clone())).collect()
    }

    /// Completes once `device` is connected, has `document` too, and can be dialled: its address. `None` once it is no
    /// place.
    pub(crate) async fn place_with(&self, device: DeviceId, document: DocumentId) -> Option<DeviceAddress> {
        self.once(|state| {
            let Some(place) = state.known.get(device) else {
                return Some(None);
            };
            let link = state.links.get(&device)?;
            let common = link.common.contains(&document);
            // Where the device is now: at the address kept for it there may be another one.
            common
                .then(|| link.reached_at(place.address.as_ref()))
                .flatten()
                .map(Some)
        })
        .await
    }

    /// Completes once [`place_with`](Self::place_with) would wait: `device` is away, or lost `document`, or this one did.
    pub(crate) async fn no_longer_with(&self, device: DeviceId, document: DocumentId) {
        self.once(|state| {
            let common = state
                .links
                .get(&device)
                .is_some_and(|link| link.common.contains(&document));
            (!common).then_some(())
        })
        .await;
    }

    /// Completes once this device no longer waits for `document`: it is here, or could not be kept.
    pub(crate) async fn no_longer_coming(&self, document: DocumentId) {
        self.once(|state| {
            let mut received = state.offers.received.iter();
            let coming = received.any(|received| received.state == ReceivedState::Coming(document));
            (!coming).then_some(())
        })
        .await;
    }

    /// What the person was told of `document` as they accepted it.
    pub(crate) fn offered_as(&self, document: DocumentId) -> Option<OfferedAs> {
        let state = self.state();
        let mut received = state.offers.received.iter();
        let coming = received.find(|received| received.state == ReceivedState::Coming(document))?;
        Some(OfferedAs {
            title: coming.file.name.clone(),
            app: coming.file.app,
        })
    }

    /// The documents accepted and named, which this device is to fetch.
    pub(crate) fn documents_to_fetch(&self) -> Vec<DocumentId> {
        let state = self.state();
        let coming = state
            .offers
            .received
            .iter()
            .filter_map(|received| match received.state {
                ReceivedState::Coming(document) => Some(document),
                _ => None,
            });
        coming.collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// `document` is here, from `device`; from any, when it is `None`, as when it was here already.
    pub(crate) fn arrived(&self, document: DocumentId, device: Option<DeviceId>) {
        let is_it =
            |state, from| state == ReceivedState::Coming(document) && device.is_none_or(|device| device == from);
        let waited_for = (self.state().offers.received.iter()).any(|received| is_it(received.state, received.device));
        if waited_for {
            self.change(|state| {
                for received in &mut state.offers.received {
                    if is_it(received.state, received.device) {
                        received.state = ReceivedState::Arrived(document);
                    }
                }
            });
        }
    }

    /// `document` could not be kept here.
    pub(crate) fn could_not_keep(&self, document: DocumentId) {
        self.change(|state| {
            for received in &mut state.offers.received {
                if received.state == ReceivedState::Coming(document) {
                    received.state = ReceivedState::Failed(document);
                }
            }
        });
    }

    /// Gives up, as long as this is polled, the unanswered offers of every device that is away for longer than
    /// [`SHORT_BREAK`].
    pub(crate) async fn give_up_after_a_break(&self) -> ! {
        let mut changed = self.changed.subscribe();
        loop {
            let first = self
                .state()
                .offers
                .away
                .iter()
                .map(|&(_, since)| since + SHORT_BREAK)
                .min();
            tokio::select! {
                () = async {
                    match first {
                        Some(at) => tokio::time::sleep_until(at).await,
                        None => std::future::pending().await,
                    }
                } => self.change(State::give_up),
                _ = changed.changed() => {}
            }
        }
    }

    /// Writes, as long as this is polled, what other devices tell of themselves: at most once a second.
    pub(crate) async fn write_what_is_told(&self) -> ! {
        loop {
            self.once(|state| state.known.is_unwritten().then_some(())).await;
            self.write_told();
            tokio::time::sleep(WRITE_TOLD_EVERY).await;
        }
    }

    /// Writes what other devices told since the last time, as before the program ends.
    pub(crate) fn write_told(&self) {
        self.state().known.write_told();
    }

    /// Changes the state, and tells who follows it.
    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let mut state = self.state();
        let changed = change(&mut state);
        state.offers.forget_the_oldest();
        let shown = DeviceShown::of(&state);
        // Under the lock, so that the pages see the changes in their order.
        self.shown.send_if_modified(|before| {
            let differs = **before != shown;
            if differs {
                *before = Arc::new(shown);
            }
            differs
        });
        drop(state);
        self.changed.send_replace(());
        changed
    }

    /// The state, also after a thread panicked holding it: each change to it is whole enough to go on with.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl State {
    fn dials_for(&self, offer: OfferId) -> Option<(DeviceAddress, Option<DeviceId>)> {
        let sent = self.offers.sent.iter().find(|sent| sent.offer == offer)?;
        // Once accepted, its device is a place and dialled as one.
        let wanted = sent.is_open() && sent.device.is_none_or(|device| !self.links.contains_key(&device));
        wanted
            .then(|| {
                // A place is looked for where it is known to be now.
                let place = sent.device.and_then(|device| self.known.get(device));
                let address = place.map_or(&sent.address, |place| &place.address);
                address.clone().map(|address| (address, sent.device))
            })
            .flatten()
    }

    /// Gives up the unanswered offers of the devices that are away for too long.
    fn give_up(&mut self) {
        let now = Instant::now();
        let (gone, away) = std::mem::take(&mut self.offers.away)
            .into_iter()
            .partition(|&(_, since)| since + SHORT_BREAK <= now);
        self.offers.away = away;
        for (device, _) in gone {
            let mut given_up = Vec::new();
            for sent in self.offers.sent.iter_mut().filter(|sent| sent.device == Some(device)) {
                if sent.is_open() {
                    sent.state = SentState::NotReached;
                    given_up.push(sent.offer);
                }
            }
            for offer in given_up {
                self.offers.take_back(device, offer);
            }
            for received in self
                .offers
                .received
                .iter_mut()
                .filter(|received| received.device == device)
            {
                // Accepted, and still not told which document it is: the other makes the offer again if it comes back.
                if received.is_open() {
                    received.state = ReceivedState::Withdrawn;
                }
            }
        }
    }
}
