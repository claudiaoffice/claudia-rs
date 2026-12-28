//! What a page shows of this device, its places and the offers: all of it at once, each time something changed. It holds
//! names, which are people's own words: no log may hold it (coding standards §6).

use claudia_encrypt::DeviceId;
use serde::Serialize;

use super::hex::to_hex;
use super::known::KnownPlace;
use super::managing::Try;
use super::offers::{OfferedFile, ReceivedOffer, ReceivedState, Sent, SentState};
use super::{DeviceAddress, OwnAddress, State, ThisDevice};
use crate::connection::wire::{OfferId, OfferedApp};
use crate::program::DocumentId;

/// All a page shows of the device.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct DeviceShown {
    /// This device.
    pub device: OwnDeviceShown,
    /// The other devices it knows, by their names.
    pub places: Vec<PlaceShown>,
    /// What others want to send, the oldest first: those the person has not dealt with.
    pub received: Vec<ReceivedShown>,
    /// What this person sends, the oldest first: those they have not dealt with.
    pub sent: Vec<SentShown>,
}

/// This device, as a page shows it.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct OwnDeviceShown {
    /// What it calls itself.
    pub name: String,
    /// Where others reach it, if they do.
    pub address: Option<String>,
    /// Whether others reach it: `reachable`, `no_network` or `turned_off`.
    pub reach: &'static str,
}

/// A place, as a page shows it.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct PlaceShown {
    /// The device's id, in hexadecimal.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// Where it is reached, if it can be.
    pub address: Option<String>,
    /// `online`, `offline`, `connecting` or `not_reached` after the person pressed Connect, or `other_device`.
    pub state: &'static str,
    /// The different device that answers at its address.
    pub other: Option<OtherShown>,
    /// The ids of the documents both had when it last told; some may have gone here since.
    pub documents: Vec<String>,
}

/// A different device than the place, at the place's address.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct OtherShown {
    /// What it calls itself.
    pub name: String,
    /// Where it answers.
    pub address: String,
}

/// A document that is offered, as a page shows it.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct FileShown {
    /// What it is called; empty when it has no name.
    pub name: String,
    /// Its app; `null` for one this version doesn't know.
    pub app: Option<&'static str>,
    /// How many bytes its file has.
    pub size: u64,
}

/// An offer another person made, as a page shows it.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct ReceivedShown {
    /// The offer's number, in hexadecimal.
    pub offer: String,
    /// What the other device calls itself.
    pub from: String,
    /// The address it came from.
    pub from_address: String,
    /// Whether it was a place already.
    pub from_a_place: bool,
    /// What it offers.
    pub file: FileShown,
    /// `asked`, `coming`, `arrived`, `failed` or `withdrawn`.
    pub state: &'static str,
    /// The document's id, once it is here.
    pub document: Option<String>,
}

/// An offer this person made, as a page shows it.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct SentShown {
    /// The offer's number, in hexadecimal.
    pub offer: String,
    /// The document's id.
    pub document: String,
    /// What the other device calls itself; empty until it was reached.
    pub to: String,
    /// The address it was sent to, if one was given.
    pub to_address: Option<String>,
    /// What is offered.
    pub file: FileShown,
    /// `connecting`, `waiting`, `accepted`, `declined`, `not_reached`, `busy`, `own_device` or
    /// `other_device`.
    pub state: &'static str,
}

impl DeviceShown {
    /// What a page shows of `this` device now.
    pub(super) fn of(state: &State) -> Self {
        let mut places: Vec<PlaceShown> = (state.known.iter())
            .map(|(device, place)| PlaceShown::of(device, place, state))
            .collect();
        places.sort_by(|one, other| (&one.name, &one.id).cmp(&(&other.name, &other.id)));
        let received = state.offers.received.iter().filter(|received| !received.dismissed);
        let sent = state.offers.sent.iter().filter(|sent| !sent.dismissed);
        Self {
            device: OwnDeviceShown::of(&state.this, &state.own_address),
            places,
            received: received.filter_map(ReceivedShown::of).collect(),
            sent: sent.map(SentShown::of).collect(),
        }
    }
}

impl PlaceShown {
    fn of(device: DeviceId, place: &KnownPlace, state: &State) -> Self {
        let online = state.is_online(device);
        let other = state.others.get(&device).filter(|_| !online);
        let state = match state.tries.get(&device) {
            _ if online => "online",
            Some(Try::Asked | Try::Running) => "connecting",
            _ if other.is_some() => "other_device",
            Some(Try::NotReached) => "not_reached",
            None => "offline",
        };
        Self {
            id: to_hex(&device.0),
            name: place.shown_name().to_owned(),
            address: place.address.as_ref().map(DeviceAddress::shown),
            state,
            other: other.map(|other| OtherShown {
                name: other.name.clone(),
                address: other.address.shown(),
            }),
            documents: place.documents.iter().map(ToString::to_string).collect(),
        }
    }
}

impl OwnDeviceShown {
    fn of(this: &ThisDevice, address: &OwnAddress) -> Self {
        let (address, reach) = match address {
            OwnAddress::At(address) => (Some(address.clone()), "reachable"),
            OwnAddress::NoNetwork => (None, "no_network"),
            OwnAddress::TurnedOff => (None, "turned_off"),
        };
        Self {
            name: this.name.clone(),
            address,
            reach,
        }
    }
}

impl From<&OfferedFile> for FileShown {
    fn from(file: &OfferedFile) -> Self {
        Self {
            name: file.name.clone(),
            app: match file.app {
                OfferedApp::Composes => Some("composes"),
                OfferedApp::Computes => Some("computes"),
                OfferedApp::Creates => Some("creates"),
                OfferedApp::Unknown(_) => None,
            },
            size: file.size,
        }
    }
}

impl ReceivedShown {
    /// How a page shows `received`; `None` for one the person declined.
    fn of(received: &ReceivedOffer) -> Option<Self> {
        let (state, document) = match received.state {
            ReceivedState::Asked => ("asked", None),
            ReceivedState::Accepted | ReceivedState::Coming(_) => ("coming", None),
            ReceivedState::Arrived(document) => ("arrived", Some(document)),
            ReceivedState::Failed(_) => ("failed", None),
            ReceivedState::Withdrawn => ("withdrawn", None),
            ReceivedState::Declined => return None,
        };
        Some(Self {
            offer: offer_text(received.offer),
            from: received.device_name.clone(),
            from_address: received.from.to_canonical().to_string(),
            from_a_place: received.from_a_place,
            file: (&received.file).into(),
            state,
            document: document.map(|document: DocumentId| document.to_string()),
        })
    }
}

impl SentShown {
    fn of(sent: &Sent) -> Self {
        Self {
            offer: offer_text(sent.offer),
            document: sent.document.to_string(),
            to: sent.device_name.clone(),
            to_address: sent.address.as_ref().map(DeviceAddress::shown),
            file: (&sent.file).into(),
            state: match sent.state {
                SentState::Connecting => "connecting",
                SentState::Waiting => "waiting",
                SentState::Accepted => "accepted",
                SentState::Declined => "declined",
                SentState::NotReached => "not_reached",
                SentState::Busy => "busy",
                SentState::OwnDevice => "own_device",
                SentState::OtherDevice => "other_device",
            },
        }
    }
}

/// An offer's number as a page names it.
pub(crate) fn offer_text(offer: OfferId) -> String {
    to_hex(&offer.0)
}

/// A device's id as a page names it.
pub(crate) fn device_of_text(text: &str) -> Option<DeviceId> {
    super::hex::of_hex(text).map(DeviceId)
}

/// The offer a page names.
pub(crate) fn offer_of_text(text: &str) -> Option<OfferId> {
    super::hex::of_hex(text).map(OfferId)
}
