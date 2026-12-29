//! The connections to other devices, one that counts for each, and what comes on them (D3202, D3212).

use std::collections::BTreeSet;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use claudia_encrypt::DeviceId;
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::names::shown_name;
use super::offers::{OFFERS_OF_A_PLACE, OfferedFile, ReceivedOffer, ReceivedState, SentState};
use super::{DeviceAddress, Places, State};
use crate::connection::wire::{ClosingReason, DeviceHello, Message, Offer, OfferAnswer, OfferId, OfferedDocument};
use crate::program::DocumentId;

/// How many strangers may wait for an answer at once.
pub(super) const STRANGERS_WAITING: usize = 8;

/// How many of them from one address, so that one computer can't keep all others out.
pub(super) const STRANGERS_WAITING_FROM_ONE: usize = 2;

/// The connection to a device that counts, as the state keeps it.
pub(super) struct CurrentLink {
    pub(super) number: u64,
    dialled_here: bool,
    /// Where the other end is.
    ip: IpAddr,
    /// The port it says others reach it at; 0 for none.
    port: u16,
    /// What it calls itself.
    name: String,
    /// What its task is to say.
    pub(super) to_say: mpsc::UnboundedSender<ToSay>,
    /// The documents both have, as far as told.
    pub(super) common: BTreeSet<DocumentId>,
    /// Whether the other end sent tags on it: only a device that knows this one as its place does.
    pub(super) told: bool,
    /// The offers whose document was named on it: the other's next tags show that it knows.
    named: Vec<OfferId>,
}

/// What the task of a connection is to do.
#[derive(Debug)]
pub(crate) enum ToSay {
    /// Send this.
    Message(Message),
    /// Send the tags of this device's documents: the other device is a place.
    Tags,
    /// Say again who this device is: it has another name now.
    Hello,
    /// Close: another connection to the device counts in its place.
    AnotherCounts,
    /// Close, once all before is sent: the device is no place, and nothing is open between the two.
    LetGo,
}

/// How a connection to a device came about.
#[derive(Debug, Clone)]
pub(crate) enum Reached {
    /// The other device dialled this one.
    ItDialled,
    /// This device dialled, to look for the device this offer is for.
    ForOffer(OfferId),
    /// This device dialled, to reach this place at this address.
    AsPlace(DeviceId, DeviceAddress),
    /// This device dialled an address the person gave a place, to see who answers there.
    ToCheck(u64),
}

/// The other end of a connection.
#[derive(Debug)]
pub(crate) struct Met {
    /// The device it proved to be.
    pub(crate) device: DeviceId,
    pub(crate) hello: DeviceHello,
    pub(crate) address: SocketAddr,
    pub(crate) reached: Reached,
}

/// A connection that counts, for the task that carries it, until it is dropped.
#[derive(Debug)]
pub(crate) struct PlaceLink {
    places: Arc<Places>,
    device: DeviceId,
    number: u64,
    to_say: mpsc::UnboundedReceiver<ToSay>,
}

impl Places {
    /// A connection on which the other end said its hello. It counts from now on, and the task that carries it is handed
    /// what is to be said on it.
    ///
    /// # Errors
    ///
    /// The reason to close it with: it reached this device itself, or another device than the one looked for, or another
    /// connection to the device counts.
    pub(crate) fn met(self: &Arc<Self>, met: Met) -> Result<PlaceLink, ClosingReason> {
        let device = met.device;
        if device == self.id {
            match met.reached {
                Reached::ForOffer(offer) => self.reached_itself(offer),
                Reached::ToCheck(number) => self.change(|state| state.checked_itself(number)),
                // This device has the address now that the place had.
                Reached::AsPlace(place, address) => self.change(|state| {
                    let own = state.this.name.clone();
                    state.other_answered(place, &address, &own);
                }),
                Reached::ItDialled => {}
            }
            return Err(ClosingReason::ReachedItself);
        }
        let (number, to_say) = self.change(|state| state.met(met, self.id))?;
        Ok(PlaceLink {
            places: Arc::clone(self),
            device,
            number,
            to_say,
        })
    }

    /// Whoever answered at `address`, where this device had `reached` out, showed the key of a device without having it: it is
    /// a different device than the one meant, whatever it says. It is called by its address, as nothing it says counts.
    pub(crate) fn key_not_proved(&self, reached: &Reached, address: IpAddr) {
        let name = name_or_address("", address);
        self.change(|state| match reached {
            Reached::AsPlace(place, address) => state.other_answered(*place, address, &name),
            Reached::ToCheck(number) => state.other_answered_check(*number, &name),
            Reached::ForOffer(offer) => {
                // An offer to an address, whoever is there, has no place that is meant: nobody was reached.
                if state.offers.sent(*offer).is_some_and(|sent| sent.device.is_some()) {
                    state.other_for_offer(*offer, &name);
                }
            }
            Reached::ItDialled => {}
        });
    }
}

impl PlaceLink {
    /// The next thing to do. Safe to cancel.
    pub(crate) async fn next(&mut self) -> ToSay {
        // The state keeps the other half for as long as this connection counts, and says why it no longer does.
        self.to_say.recv().await.unwrap_or(ToSay::AnotherCounts)
    }

    /// The device at the other end.
    pub(crate) fn device(&self) -> DeviceId {
        self.device
    }

    /// Whether the connection is kept: the device is a place, or an offer between the two is not finished.
    pub(crate) fn has_a_reason(&self) -> bool {
        let state = self.places.state();
        state.known.has(self.device) || state.offers.has_business_with(self.device)
    }

    /// Takes in `message`, one of those only a place connection has.
    ///
    /// # Errors
    ///
    /// The reason to close the connection with.
    pub(crate) fn came(&self, message: Message) -> Result<(), ClosingReason> {
        let device = self.device;
        self.places.change(|state| {
            if !self.counts(state) {
                return Err(ClosingReason::Twice);
            }
            match message {
                Message::DeviceHello(hello) => {
                    state.hello_again(device, &hello);
                    Ok(())
                }
                Message::Offer(offer) => state.offer_came(device, &offer),
                Message::OfferAnswer(answer) => {
                    state.answer_came(device, answer);
                    Ok(())
                }
                Message::OfferWithdrawn(offer) => {
                    state.withdrawal_came(device, offer);
                    Ok(())
                }
                Message::OfferedDocument(offered) => state.document_named(device, &offered),
                _ => Err(ClosingReason::Malformed),
            }
        })
    }

    /// The other end sent its tags, of which `common` are of documents that are here too.
    ///
    /// # Errors
    ///
    /// The reason to close the connection with: only a place, or a device about to become one, learns of documents.
    pub(crate) fn tags_came(&self, common: BTreeSet<DocumentId>) -> Result<(), ClosingReason> {
        if !self.has_a_reason() {
            return Err(ClosingReason::NoPlace);
        }
        self.has_in_common(common, true);
        Ok(())
    }

    /// The documents both have are `common` now, as this device's changed.
    pub(crate) fn own_documents_changed(&self, common: BTreeSet<DocumentId>) {
        self.has_in_common(common, false);
    }

    fn has_in_common(&self, common: BTreeSet<DocumentId>, told: bool) {
        self.places.change(|state| {
            if !self.counts(state) {
                return;
            }
            let Some(link) = state.links.get_mut(&self.device) else {
                return;
            };
            link.told |= told;
            if link.told {
                state.known.told(self.device, |place| place.has_in_common(&common));
            }
            link.common = common;
            if told {
                state.tries.remove(&self.device);
                for sent in &mut state.offers.sent {
                    // The first tags after it was named may lack it: the other device says it once it begins to fetch it.
                    if link.named.contains(&sent.offer) && link.common.contains(&sent.document) {
                        sent.settled = true;
                        link.named.retain(|&named| named != sent.offer);
                    }
                }
            }
        });
    }

    fn counts(&self, state: &State) -> bool {
        state
            .links
            .get(&self.device)
            .is_some_and(|link| link.number == self.number)
    }
}

impl Drop for PlaceLink {
    fn drop(&mut self) {
        self.places.change(|state| {
            if !self.counts(state) {
                return;
            }
            state.links.remove(&self.device);
            state.offers.away.push((self.device, Instant::now()));
        });
    }
}

impl State {
    fn met(
        &mut self,
        Met {
            device,
            hello,
            address,
            reached,
        }: Met,
        ours: DeviceId,
    ) -> Result<(u64, mpsc::UnboundedReceiver<ToSay>), ClosingReason> {
        let name = name_or_address(&hello.name, address.ip());
        let dialled_here = !matches!(reached, Reached::ItDialled);
        match reached {
            Reached::AsPlace(wanted, address) if wanted != device => {
                self.other_answered(wanted, &address, &name);
                return Err(ClosingReason::NoPlace);
            }
            Reached::AsPlace(..) => {
                self.others.remove(&device);
            }
            Reached::ToCheck(number) => {
                if !self.answered_check(number, device, &name) {
                    return Err(ClosingReason::NoPlace);
                }
            }
            Reached::ForOffer(offer) => self.bind(offer, device, &name)?,
            Reached::ItDialled => {}
        }
        if let Some(link) = self.links.get(&device)
            && !new_one_counts(link, dialled_here, ours < device)
        {
            // The offer this one was dialled for goes over the connection that counts.
            self.make_offers(device, &name);
            return Err(ClosingReason::Twice);
        }
        self.tell(device, ToSay::AnotherCounts);
        let (to_say, said) = mpsc::unbounded_channel();
        let number = self.next_link;
        self.next_link += 1;
        self.links.insert(
            device,
            CurrentLink {
                number,
                dialled_here,
                ip: address.ip(),
                port: hello.port,
                name: name.clone(),
                to_say,
                common: BTreeSet::new(),
                told: false,
                named: Vec::new(),
            },
        );
        self.offers.away.retain(|&(away, _)| away != device);
        self.name_place(device, &name);
        self.begin_with(device, &name);
        Ok((number, said))
    }

    /// Begins a new connection to `device`, called `name`: what no longer stands, the offers not finished, and then,
    /// for a place, the tags.
    fn begin_with(&mut self, device: DeviceId, name: &str) {
        self.tell_what_was_taken_back(device);
        self.make_offers(device, name);
        if self.known.has(device) {
            self.tell(device, ToSay::Tags);
        }
    }

    /// Makes `device`, connected and called `name`, the offers for it that are not finished.
    fn make_offers(&mut self, device: DeviceId, name: &str) {
        let is_place = self.known.has(device);
        let name = self
            .known
            .get(device)
            .map_or(name, |place| place.shown_name())
            .to_owned();
        for sent in self.offers.sent.iter_mut().filter(|sent| sent.device == Some(device)) {
            if sent.state == SentState::Connecting {
                sent.state = SentState::Waiting;
            }
            name.clone_into(&mut sent.device_name);
        }
        for offer in self.offers.to_make(device, is_place) {
            self.say(device, Message::Offer(offer));
        }
    }

    /// `offer` is for `device`, which answered at its address: from now on for no other.
    fn bind(&mut self, offer: OfferId, device: DeviceId, name: &str) -> Result<(), ClosingReason> {
        let place = self.known.get(device).map(|place| place.shown_name().to_owned());
        let sent = self.offers.sent(offer).filter(|sent| sent.is_open());
        // Taken back while it was looked for.
        let sent = sent.ok_or(ClosingReason::NoPlace)?;
        if sent.device.is_some_and(|wanted| wanted != device) {
            // Nothing further is said to another device than the one meant.
            self.other_for_offer(offer, name);
            return Err(ClosingReason::NoPlace);
        }
        sent.device = Some(device);
        sent.device_name = place.unwrap_or_else(|| name.to_owned());
        Ok(())
    }

    /// `device` calls itself `name` now: so does its place here.
    fn name_place(&mut self, device: DeviceId, name: &str) {
        self.known.told(device, |place| name.clone_into(&mut place.name));
        self.name_in_offers(device);
    }

    pub(super) fn hello_again(&mut self, device: DeviceId, hello: &DeviceHello) {
        let Some(link) = self.links.get_mut(&device) else {
            return;
        };
        let name = name_or_address(&hello.name, link.ip);
        link.port = hello.port;
        link.name.clone_from(&name);
        self.name_place(device, &name);
    }

    /// `device` offers a document, for the first time or again.
    fn offer_came(&mut self, device: DeviceId, offer: &Offer) -> Result<(), ClosingReason> {
        if let Some(received) = self.offers.received_from(device, offer.offer) {
            let accepted = match received.state {
                ReceivedState::Asked => return Ok(()),
                // Given up here a moment before the other came back.
                ReceivedState::Withdrawn => return self.ask_again(device, offer.offer),
                ReceivedState::Declined => false,
                ReceivedState::Accepted => true,
                // The device was a place then: not if the person removed it since.
                ReceivedState::Coming(_) | ReceivedState::Arrived(_) | ReceivedState::Failed(_) => {
                    self.known.has(device)
                }
            };
            let offer = offer.offer;
            self.say(device, Message::OfferAnswer(OfferAnswer { offer, accepted }));
            return Ok(());
        }
        let Some((from, name)) = self.links.get(&device).map(|link| (link.ip, link.name.clone())) else {
            return Ok(());
        };
        if self.offers.received(offer.offer).is_some() {
            // Another device's number: drawn at random, it comes twice only on purpose.
            return Err(ClosingReason::Malformed);
        }
        self.make_room_for(device, from)?;
        // Of the offers a device took back, the last one is said.
        let superseded =
            |received: &ReceivedOffer| received.device == device && received.state == ReceivedState::Withdrawn;
        self.offers.received.retain(|received| !superseded(received));
        let from_a_place = self.known.get(device).map(|place| place.shown_name().to_owned());
        self.offers.received.push(ReceivedOffer {
            offer: offer.offer,
            file: OfferedFile {
                name: shown_name(&offer.name),
                app: offer.app,
                size: offer.size,
            },
            device,
            from,
            from_a_place: from_a_place.is_some(),
            device_name: from_a_place.unwrap_or(name),
            state: ReceivedState::Asked,
            dismissed: false,
        });
        Ok(())
    }

    /// Asks the person again about `offer` of `device`, which was given up a moment before the device came back.
    fn ask_again(&mut self, device: DeviceId, offer: OfferId) -> Result<(), ClosingReason> {
        if let Some(from) = self.links.get(&device).map(|link| link.ip) {
            self.make_room_for(device, from)?;
        }
        if let Some(received) = self.offers.received_from(device, offer) {
            received.state = ReceivedState::Asked;
            received.dismissed = false;
        }
        Ok(())
    }

    /// Makes room for one more offer of `device`, at `from`: a stranger's takes the place of its last one, as of a run before,
    /// since it makes one at a time, and only so many strangers' are open at once (D3202, D3213).
    fn make_room_for(&mut self, device: DeviceId, from: IpAddr) -> Result<(), ClosingReason> {
        let asked = || (self.offers.received.iter()).filter(|received| received.state == ReceivedState::Asked);
        let is_place = self.known.has(device);
        let has_room = if is_place {
            asked().filter(|received| received.device == device).count() < OFFERS_OF_A_PLACE
        } else {
            let of_others = || asked().filter(|received| received.device != device);
            let of_strangers = || of_others().filter(|received| !self.known.has(received.device));
            of_strangers().count() < STRANGERS_WAITING
                && of_strangers().filter(|received| received.from == from).count() < STRANGERS_WAITING_FROM_ONE
        };
        if !has_room {
            // Not each: a stranger could fill the log.
            if let Some(count) = self.refused.one_more(Instant::now()) {
                tracing::info!(count, "offers were refused: too many wait for an answer");
            }
            return Err(ClosingReason::Limit);
        }
        if !is_place {
            let replaced =
                |received: &ReceivedOffer| received.device == device && received.state == ReceivedState::Asked;
            self.offers.received.retain(|received| !replaced(received));
        }
        Ok(())
    }

    fn answer_came(&mut self, device: DeviceId, OfferAnswer { offer, accepted }: OfferAnswer) {
        let Some(sent) = self.offers.sent_to(device, offer).filter(|sent| sent.is_to_be_made()) else {
            // Too late, or of a run before: of an answer and a withdrawal that cross, the withdrawal counts. One settled
            // needs no more.
            if self
                .offers
                .sent_to(device, offer)
                .is_none_or(|sent| sent.state != SentState::Accepted)
            {
                self.say(device, Message::OfferWithdrawn(offer));
            }
            return;
        };
        if !accepted {
            // Also one that was accepted: a long break came before the document was named, they were asked again, and
            // changed their mind. It is no place then, as this device is none of theirs.
            let made_place = std::mem::take(&mut sent.made_place);
            sent.state = SentState::Declined;
            sent.dismissed = false;
            if made_place {
                let mut to_it = self.offers.sent.iter_mut().filter(|sent| sent.device == Some(device));
                // Another that was accepted keeps it a place, from now on on its own account.
                match to_it.find(|sent| sent.state == SentState::Accepted) {
                    Some(other) => other.made_place = true,
                    None => self.known.forget(device),
                }
            }
            self.go_on_with(device);
            return;
        }
        let was_place = self.known.has(device);
        let Some(sent) = self.offers.sent_to(device, offer) else {
            return;
        };
        sent.made_place |= !was_place;
        sent.state = SentState::Accepted;
        let (document, address) = (sent.document, sent.address.clone());
        if let Some(link) = self.links.get_mut(&device) {
            link.named.push(offer);
            let name = link.name.clone();
            // The address that was typed just now is the one that works.
            let address = address.or_else(|| self.known.get(device)?.address.clone());
            self.meet(device, name, address);
        }
        let access_key = document.access_key();
        let document = document.creating_step();
        self.say(
            device,
            Message::OfferedDocument(OfferedDocument {
                offer,
                document,
                access_key,
            }),
        );
        if !was_place {
            self.became_place(device);
        }
    }

    fn withdrawal_came(&mut self, device: DeviceId, offer: OfferId) {
        if let Some(received) = self
            .offers
            .received_from(device, offer)
            .filter(|received| received.is_open())
        {
            received.state = ReceivedState::Withdrawn;
        }
    }

    /// `device` names the document of an offer the person here accepted: it is a place from now on.
    fn document_named(&mut self, device: DeviceId, offered: &OfferedDocument) -> Result<(), ClosingReason> {
        let received = self.offers.received_from(device, offered.offer);
        let received = received.ok_or(ClosingReason::Malformed)?;
        match received.state {
            ReceivedState::Accepted => {}
            // Named again after a break.
            ReceivedState::Coming(_) | ReceivedState::Arrived(_) | ReceivedState::Failed(_) => {
                if !self.known.has(device) {
                    return Err(ClosingReason::NoPlace);
                }
                self.tell(device, ToSay::Tags);
                return Ok(());
            }
            // Nobody accepted it: whoever says so wants in without being asked for.
            ReceivedState::Asked | ReceivedState::Declined | ReceivedState::Withdrawn => {
                return Err(ClosingReason::Malformed);
            }
        }
        received.state = ReceivedState::Coming(DocumentId::of_creating_step(offered.document));
        if let Some(link) = self.links.get(&device) {
            self.meet(device, link.name.clone(), link.address());
        }
        self.became_place(device);
        Ok(())
    }

    /// `device` has just become a place: it is told this device's documents, and made every offer that waited.
    fn became_place(&mut self, device: DeviceId) {
        for offer in self.offers.to_make(device, true) {
            self.say(device, Message::Offer(offer));
        }
        self.tell(device, ToSay::Tags);
    }
}

/// What a device that calls itself `name` is called here: as it is reached, at `ip`, when it has no name.
fn name_or_address(name: &str, ip: IpAddr) -> String {
    match shown_name(name) {
        name if name.is_empty() => ip.to_canonical().to_string(),
        name => name,
    }
}

impl CurrentLink {
    /// Where the other device is dialled for a document, given the address `kept` for it: there when this device reached it
    /// there, or it is on that computer; else where it connected from. A place without an address connects by itself.
    pub(super) fn reached_at(&self, kept: Option<&DeviceAddress>) -> Option<DeviceAddress> {
        let kept = kept?;
        if self.dialled_here || kept.is_on(self.ip) {
            Some(kept.clone())
        } else {
            self.address()
        }
    }

    /// Where the other device is reached: the address it connected from, at the port it says. None when it says none, or
    /// connected over IPv6, at which no claudia listens by itself.
    fn address(&self) -> Option<DeviceAddress> {
        let ip = self.ip.to_canonical();
        (self.port != 0 && ip.is_ipv4()).then(|| DeviceAddress::of(SocketAddr::new(ip, self.port)))
    }
}

/// Whether a new connection to a device counts in place of `link`, which counts now: if the same end dialled both, the
/// newer does, since that end gave the older up; otherwise the one dialled by the device with the smaller id, this one's
/// being it or not. Both ends decide alike.
fn new_one_counts(link: &CurrentLink, dialled_here: bool, ours_is_smaller: bool) -> bool {
    link.dialled_here == dialled_here || dialled_here == ours_is_smaller
}
