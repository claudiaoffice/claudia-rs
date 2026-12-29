//! What every connection of this device shares.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::kept::KeptConnections;
use super::refusals::Refusals;
#[cfg(test)]
use super::wire::DeviceId;
use crate::documents::Documents;
use crate::places::Places;

/// What every connection of this device needs.
#[derive(Debug)]
pub(super) struct ThisEnd<S> {
    pub(super) documents: Arc<Documents<S>>,
    pub(super) places: Arc<Places>,
    /// The port other devices reach this one at; 0 when they can't.
    pub(super) port: u16,
    /// Of two connections to the same program run for one document, the one kept (D3161).
    pub(super) kept: Arc<KeptConnections>,
    /// The devices refused as their claudia is older, for the log.
    pub(super) older: Mutex<Refusals>,
    /// How often its documents are looked at for each place connection.
    pub(super) look_every: Duration,
}

#[cfg(test)]
impl ThisEnd<claudia_document_file::JsonLinesStore> {
    /// The end of the device that has `documents`, which knows the device `place`.
    pub(super) fn knowing(documents: Arc<Documents>, place: DeviceId, address: Option<&str>) -> Arc<Self> {
        let places = Arc::new(Places::open(documents.data().path()).unwrap());
        places.know(place, address);
        Arc::new(Self {
            documents,
            places,
            port: 0,
            kept: KeptConnections::new(),
            older: Mutex::default(),
            look_every: super::place_connection::LOOK_EVERY,
        })
    }
}
