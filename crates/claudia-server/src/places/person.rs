//! What this device's person does with offers (D3212): sends a document, takes it back, accepts, declines, and reads how it
//! ended.

use claudia_encrypt::DeviceId;

use super::links::ToSay;
use super::names::shown_name;
use super::offers::{OfferedFile, ReceivedState, Sent, SentState};
use super::{DeviceAddress, Places, State};
use crate::Error;
use crate::connection::wire::{Message, OfferAnswer, OfferId};
use crate::program::DocumentId;

/// Whom a document is sent to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendTo {
    /// The device at this address, whichever it is.
    Address(DeviceAddress),
    /// This place, and no other device that answers at its address.
    Place(DeviceId),
}

/// The offer is no longer in a state in which that can be done, as when the other person was faster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoLongerPossible;

impl Places {
    /// Offers `document`, shown to the other person as `file`, to the device `to`; the number of the offer, whose state the
    /// pages [show](Self::shown). An offer of it to the same device that is still open is not made twice.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers. `Ok(None)` when `to` is no place of this device.
    pub fn send(&self, document: DocumentId, file: &OfferedFile, to: &SendTo) -> Result<Option<OfferId>, Error> {
        let offer = OfferId(claudia_encrypt::random::bytes().map_err(Error::Cryptography)?);
        Ok(self.change(|state| state.send(offer, document, file, to)))
    }

    /// Takes back `offer`, which the other person has not answered.
    ///
    /// # Errors
    ///
    /// When it was answered or given up meanwhile.
    pub fn take_back(&self, offer: OfferId) -> Result<(), NoLongerPossible> {
        self.change(|state| {
            let sent = state.offers.sent(offer).filter(|sent| sent.is_open());
            let device = sent.ok_or(NoLongerPossible)?.device;
            state.offers.sent.retain(|sent| sent.offer != offer);
            if let Some(device) = device {
                state.offers.take_back(device, offer);
                state.tell_what_was_taken_back(device);
                state.go_on_with(device);
            }
            Ok(())
        })
    }

    /// Accepts `offer`, or declines it.
    ///
    /// # Errors
    ///
    /// When it was taken back, or answered in another window.
    pub fn answer(&self, offer: OfferId, accepted: bool) -> Result<(), NoLongerPossible> {
        self.change(|state| {
            let received = state.offers.received(offer);
            let asked = received.filter(|received| received.state == ReceivedState::Asked);
            let received = asked.ok_or(NoLongerPossible)?;
            received.state = if accepted {
                ReceivedState::Accepted
            } else {
                ReceivedState::Declined
            };
            let device = received.device;
            // While the other is away for a short break, it is told when it makes the offer again.
            state.say(device, Message::OfferAnswer(OfferAnswer { offer, accepted }));
            Ok(())
        })
    }

    /// The person has read how `offer`, theirs or another's, ended: no page shows it any more.
    ///
    /// # Errors
    ///
    /// When it has not ended.
    pub fn dismiss(&self, offer: OfferId) -> Result<(), NoLongerPossible> {
        self.change(|state| {
            if let Some(sent) = state.offers.sent(offer) {
                let ended = !sent.is_open();
                sent.dismissed |= ended;
                return ended.then_some(()).ok_or(NoLongerPossible);
            }
            let received = state.offers.received(offer).ok_or(NoLongerPossible)?;
            let ended = !received.is_open() && !matches!(received.state, ReceivedState::Coming(_));
            received.dismissed |= ended;
            ended.then_some(()).ok_or(NoLongerPossible)
        })
    }

    /// The device `offer` is for was not reached at its address. One reached before may come back within a short break.
    pub(crate) fn not_reached(&self, offer: OfferId) {
        self.end_connecting(offer, SentState::NotReached);
    }

    /// The device that answered at the address of `offer` is this one.
    pub(crate) fn reached_itself(&self, offer: OfferId) {
        self.end_connecting(offer, SentState::OwnDevice);
    }

    /// The device `offer` is for takes no more questions now.
    pub(crate) fn other_is_busy(&self, offer: OfferId) {
        self.change(|state| {
            if let Some(sent) = state.offers.sent(offer).filter(|sent| sent.is_open()) {
                sent.state = SentState::Busy;
            }
        });
    }

    fn end_connecting(&self, offer: OfferId, how: SentState) {
        self.change(|state| {
            if let Some(sent) = state
                .offers
                .sent(offer)
                .filter(|sent| sent.state == SentState::Connecting)
            {
                sent.state = how;
            }
        });
    }
}

impl State {
    fn send(&mut self, offer: OfferId, document: DocumentId, file: &OfferedFile, to: &SendTo) -> Option<OfferId> {
        let (address, device, device_name) = match to {
            SendTo::Address(address) => (Some(address.clone()), None, String::new()),
            SendTo::Place(device) => {
                let place = self.known.get(*device)?;
                (place.address.clone(), Some(*device), place.shown_name().to_owned())
            }
        };
        let the_same = |sent: &&Sent| {
            let same_device = device.map_or(sent.address == address, |device| sent.device == Some(device));
            sent.is_open() && sent.document == document && same_device
        };
        if let Some(sent) = self.offers.sent.iter().find(the_same) {
            return Some(sent.offer);
        }
        let connected = device.is_some_and(|device| self.links.contains_key(&device));
        self.offers.sent.push(Sent {
            offer,
            document,
            file: OfferedFile {
                name: shown_name(&file.name),
                app: file.app,
                size: file.size,
            },
            // A place that can't be dialled is there or not.
            state: match (connected, &address) {
                (true, _) => SentState::Waiting,
                (false, Some(_)) => SentState::Connecting,
                (false, None) => SentState::NotReached,
            },
            address,
            device,
            device_name,
            settled: false,
            made_place: false,
            dismissed: false,
        });
        if let (true, Some(device), Some(sent)) = (connected, device, self.offers.sent.last()) {
            let made = sent.to_wire();
            if self.offers.to_make(device, self.known.has(device)).contains(&made) {
                self.say(device, Message::Offer(made));
            }
        }
        Some(offer)
    }

    /// Tells `device`, if it is connected, which offers no longer stand.
    pub(super) fn tell_what_was_taken_back(&mut self, device: DeviceId) {
        if !self.links.contains_key(&device) {
            return;
        }
        let (its, others): (Vec<_>, _) = std::mem::take(&mut self.offers.taken_back)
            .into_iter()
            .partition(|&(of, _)| of == device);
        self.offers.taken_back = others;
        for (_, offer) in its {
            self.say(device, Message::OfferWithdrawn(offer));
        }
    }

    /// An offer to `device` ended: it is made the next one that waits for it, and a stranger for whom there is none is let
    /// go. Whoever offers closes the connection, as the other can't know whether more comes.
    pub(super) fn go_on_with(&mut self, device: DeviceId) {
        let is_place = self.known.has(device);
        if !is_place && !self.offers.has_business_with(device) {
            self.tell(device, ToSay::LetGo);
            return;
        }
        // Those made already are passed over there.
        for offer in self.offers.to_make(device, is_place) {
            self.say(device, Message::Offer(offer));
        }
    }

    /// Sends `device` `message`, if it is connected.
    pub(super) fn say(&mut self, device: DeviceId, message: Message) {
        self.tell(device, ToSay::Message(message));
    }

    /// Hands the task of the connection to `device`, if there is one, `to_say`.
    pub(super) fn tell(&mut self, device: DeviceId, to_say: ToSay) {
        if let Some(link) = self.links.get(&device) {
            // Fails only when that task is ending: what is not finished comes again on the next connection.
            let _ = link.to_say.send(to_say);
        }
    }
}
