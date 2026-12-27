//! The offers between this device and others (E18.14, D3212): what this person sends, and what others want to send them.
//! An offer belongs to the two devices, not to a connection: it outlives a short break, and is never kept on the disk.

use std::net::IpAddr;

use claudia_encrypt::DeviceId;
use tokio::time::Instant;

use super::DeviceAddress;
use crate::connection::wire::{Offer, OfferId, OfferedApp};
use crate::program::DocumentId;

/// What is offered: a document, as the other person sees it before they decide.
#[derive(Clone, PartialEq, Eq)]
pub struct OfferedFile {
    /// What the document is called; empty when it has no name.
    pub name: String,
    /// The app it belongs to.
    pub app: OfferedApp,
    /// How many bytes its file has.
    pub size: u64,
}

impl std::fmt::Debug for OfferedFile {
    /// Leaves the document's name out, so that it reaches no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut shown = formatter.debug_struct("OfferedFile");
        shown.field("app", &self.app).field("size", &self.size);
        shown.finish_non_exhaustive()
    }
}

/// How far an offer this person made has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentState {
    /// The other device is being looked for at its address.
    Connecting,
    /// It was reached; its person has not answered.
    Waiting,
    /// They accepted.
    Accepted,
    /// They declined.
    Declined,
    /// No claudia could be reached, or it was away for longer than a short break.
    NotReached,
    /// The other device takes no more questions now.
    Busy,
    /// The address is this device's own.
    OwnDevice,
    /// It was for a place, and a different device answered at its address: nothing was offered to it.
    OtherDevice,
}

/// An offer this person made.
pub(super) struct Sent {
    pub(super) offer: OfferId,
    pub(super) document: DocumentId,
    pub(super) file: OfferedFile,
    /// Where the other device is looked for; `None` for a place that can't be reached and connects by itself.
    pub(super) address: Option<DeviceAddress>,
    /// The device it is for: known from the start for a place, else once one answered at the address.
    pub(super) device: Option<DeviceId>,
    /// What that device calls itself.
    pub(super) device_name: String,
    pub(super) state: SentState,
    /// Whether the other device has shown that it knows which document it accepted: until then the offer is made again on
    /// a new connection.
    pub(super) settled: bool,
    /// Whether its being accepted made the other device a place.
    pub(super) made_place: bool,
    /// Whether the person has read how it ended.
    pub(super) dismissed: bool,
}

impl Sent {
    /// Whether the other person may still answer it.
    pub(super) fn is_open(&self) -> bool {
        matches!(self.state, SentState::Connecting | SentState::Waiting)
    }

    /// Whether it is made on a new connection to its device: unanswered, or accepted and the document not yet named.
    pub(super) fn is_to_be_made(&self) -> bool {
        self.is_open() || (self.state == SentState::Accepted && !self.settled)
    }

    /// The offer as it is sent.
    pub(super) fn to_wire(&self) -> Offer {
        Offer {
            offer: self.offer,
            name: self.file.name.clone(),
            app: self.file.app,
            size: self.file.size,
        }
    }
}

/// How far an offer another person made has come here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceivedState {
    /// The person is asked.
    Asked,
    /// They accepted; the other device has not said yet which document it is.
    Accepted,
    /// They declined.
    Declined,
    /// The document is on its way.
    Coming(DocumentId),
    /// The document is here.
    Arrived(DocumentId),
    /// The document came, and could not be kept here.
    Failed(DocumentId),
    /// The other took it back, or was away for longer than a short break.
    Withdrawn,
}

/// An offer another person made.
pub(super) struct ReceivedOffer {
    pub(super) offer: OfferId,
    pub(super) file: OfferedFile,
    pub(super) device: DeviceId,
    /// What that device called itself as it made the offer.
    pub(super) device_name: String,
    /// The address it came from, as the person sees it.
    pub(super) from: IpAddr,
    /// Whether the device was a place already when it made the offer.
    pub(super) from_a_place: bool,
    pub(super) state: ReceivedState,
    /// Whether the person has read how it ended.
    pub(super) dismissed: bool,
}

impl ReceivedOffer {
    /// Whether something is still to come of it over the connection.
    pub(super) fn is_open(&self) -> bool {
        matches!(self.state, ReceivedState::Asked | ReceivedState::Accepted)
    }
}

/// Every offer of this run, and since when each device they concern is away.
#[derive(Default)]
pub(super) struct Offers {
    pub(super) sent: Vec<Sent>,
    pub(super) received: Vec<ReceivedOffer>,
    /// Offers taken back or given up, which the other device may not know yet: it is told on the next connection.
    pub(super) taken_back: Vec<(DeviceId, OfferId)>,
    /// Since when a device with an unanswered offer is away.
    pub(super) away: Vec<(DeviceId, Instant)>,
}

/// How many unanswered offers a place may have (D3213).
pub(super) const OFFERS_OF_A_PLACE: usize = 16;

/// How many offers that ended are remembered, the last ones.
pub(super) const ENDED_KEPT: usize = 64;

impl Offers {
    pub(super) fn sent(&mut self, offer: OfferId) -> Option<&mut Sent> {
        self.sent.iter_mut().find(|sent| sent.offer == offer)
    }

    /// The offer `offer` that `device` was made.
    pub(super) fn sent_to(&mut self, device: DeviceId, offer: OfferId) -> Option<&mut Sent> {
        self.sent(offer).filter(|sent| sent.device == Some(device))
    }

    /// The offer `offer` whose number this device shows its own pages: two devices could give two offers one number, but
    /// not by chance.
    pub(super) fn received(&mut self, offer: OfferId) -> Option<&mut ReceivedOffer> {
        self.received.iter_mut().find(|received| received.offer == offer)
    }

    /// The offer `offer` that `device` made.
    pub(super) fn received_from(&mut self, device: DeviceId, offer: OfferId) -> Option<&mut ReceivedOffer> {
        self.received(offer).filter(|received| received.device == device)
    }

    /// Whether an offer between this device and `device` is not finished, for which their connection is kept though the
    /// device is no place.
    pub(super) fn has_business_with(&self, device: DeviceId) -> bool {
        let to_be_made = |sent: &Sent| sent.device == Some(device) && sent.is_to_be_made();
        let open = |received: &ReceivedOffer| received.device == device && received.is_open();
        self.sent.iter().any(to_be_made) || self.received.iter().any(open)
    }

    /// The offers that `device` is asked now: as many as a place takes at once, and one after the other for a stranger, which
    /// this device may be to it.
    pub(super) fn to_make(&self, device: DeviceId, is_place: bool) -> Vec<Offer> {
        let for_device = |sent: &&Sent| sent.device == Some(device) && sent.is_to_be_made();
        let at_once = if is_place { OFFERS_OF_A_PLACE } else { 1 };
        let made = self.sent.iter().filter(for_device).take(at_once);
        made.map(Sent::to_wire).collect()
    }

    /// Keeps that `offer` to `device` no longer stands, to tell it.
    pub(super) fn take_back(&mut self, device: DeviceId, offer: OfferId) {
        self.taken_back.push((device, offer));
        let over = self.taken_back.len().saturating_sub(ENDED_KEPT);
        self.taken_back.drain(..over);
    }

    /// Forgets the oldest offers that ended, once there are more than are remembered: read or not, so that nobody fills
    /// the memory or the page.
    pub(super) fn forget_the_oldest(&mut self) {
        let mut over = self.sent.len().saturating_sub(ENDED_KEPT);
        self.sent.retain(|sent| {
            let forget = over > 0 && !sent.is_to_be_made();
            over -= usize::from(forget);
            !forget
        });
        let mut over = self.received.len().saturating_sub(ENDED_KEPT);
        self.received.retain(|received| {
            let ended = !received.is_open() && !matches!(received.state, ReceivedState::Coming(_));
            let forget = over > 0 && ended;
            over -= usize::from(forget);
            !forget
        });
    }
}
