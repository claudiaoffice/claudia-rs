//! The messages of a place connection (D3202): who is there, and what one device's person offers the other's.

use claudia_core::replication::Dot;
use claudia_encrypt::{AccessKey, DeviceId};
use serde::{Deserialize, Serialize};

use super::{WireError, from_body, to_body};

/// The most characters of a device's or a document's name on a connection, as many as a document's name may have.
pub const NAME_LIMIT: usize = 200;

/// Who the end of a place connection is.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceHello {
    /// The device's id. Until E18.9 it only says so: nothing proves it (D3187).
    pub device: DeviceId,
    /// What the device calls itself.
    pub name: String,
    /// The port other devices reach it at; 0 when it can't be reached.
    pub port: u16,
}

impl std::fmt::Debug for DeviceHello {
    /// Leaves the name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut shown = formatter.debug_struct("DeviceHello");
        shown.field("device", &self.device).field("port", &self.port);
        shown.finish_non_exhaustive()
    }
}

impl DeviceHello {
    pub(super) fn of_body(body: &[u8]) -> Result<Self, WireError> {
        let hello: Self = from_body(body)?;
        within_the_limit(&hello.name)?;
        Ok(hello)
    }
}

/// The random number of an offer, drawn by the device that makes it. It names the offer on every connection the two devices
/// have while it stands, and is never kept on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct OfferId(pub [u8; 16]);

/// "Ana's laptop wants to send you Thesis": what Ben has to see to decide. Not the document's id, which is told only once he
/// accepted.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    /// The offer.
    pub offer: OfferId,
    /// What the document is called.
    pub name: String,
    /// The app it belongs to.
    pub app: OfferedApp,
    /// How many bytes its file has.
    pub size: u64,
}

impl std::fmt::Debug for Offer {
    /// Leaves the document's name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut shown = formatter.debug_struct("Offer");
        shown
            .field("offer", &self.offer)
            .field("app", &self.app)
            .field("size", &self.size);
        shown.finish_non_exhaustive()
    }
}

impl Offer {
    pub(super) fn of_body(body: &[u8]) -> Result<Self, WireError> {
        let offer: Self = from_body(body)?;
        within_the_limit(&offer.name)?;
        Ok(offer)
    }
}

/// The app of a document offered, one byte on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
pub enum OfferedApp {
    /// A text.
    Composes,
    /// A table.
    Computes,
    /// Slides.
    Creates,
    /// An app this version does not know, by its byte: the offer is shown without it.
    Unknown(u8),
}

impl From<u8> for OfferedApp {
    fn from(byte: u8) -> Self {
        match byte {
            1 => Self::Composes,
            2 => Self::Computes,
            3 => Self::Creates,
            other => Self::Unknown(other),
        }
    }
}

impl From<OfferedApp> for u8 {
    fn from(app: OfferedApp) -> Self {
        match app {
            OfferedApp::Composes => 1,
            OfferedApp::Computes => 2,
            OfferedApp::Creates => 3,
            OfferedApp::Unknown(byte) => byte,
        }
    }
}

/// The answer to an offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferAnswer {
    /// The offer.
    pub offer: OfferId,
    /// Whether the person accepted it, or declined.
    pub accepted: bool,
}

/// The document of an accepted offer, which the other device then asks for on a connection of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedDocument {
    /// The offer.
    pub offer: OfferId,
    /// The document: the dot of its creating step (D3055).
    pub document: Dot,
    /// Its access key, by which the other device names it. Made from the id until E18.9, when it is one the receiving
    /// device can't work out (D3187).
    pub access_key: AccessKey,
}

/// An offered document on the wire.
#[derive(Serialize, Deserialize)]
struct WireOfferedDocument {
    offer: OfferId,
    document: Dot,
    access_key: [u8; 32],
}

impl OfferedDocument {
    pub(super) fn to_body(&self) -> Vec<u8> {
        to_body(&WireOfferedDocument {
            offer: self.offer,
            document: self.document,
            access_key: *self.access_key.bytes(),
        })
    }

    pub(super) fn of_body(body: &[u8]) -> Result<Self, WireError> {
        let offered: WireOfferedDocument = from_body(body)?;
        Ok(Self {
            offer: offered.offer,
            document: offered.document,
            access_key: AccessKey::new(offered.access_key),
        })
    }
}

/// Checks that `name` has at most [`NAME_LIMIT`] characters.
fn within_the_limit(name: &str) -> Result<(), WireError> {
    if name.chars().count() > NAME_LIMIT {
        return Err(WireError::Limit);
    }
    Ok(())
}
