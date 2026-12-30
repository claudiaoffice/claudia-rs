//! The diallers (D3161, D3164, D3212): one for each place that can be dialled, which keeps a place connection to it; one for
//! each offer whose device is looked for at an address; and one for each document this device and a place both have, while
//! the place is connected. Each dials again when its connection closes: at once, after a random wait of up to a quarter of a
//! second, then every second with a random quarter either way, each attempt giving up after a second; 30 s after a closing
//! that will not change soon.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use claudia_core::storage::Store;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};
use tracing::Instrument;

use super::caps::ListenerCaps;
use super::exchange::{Side, run};
use super::kept::{KeptConnections, KeptCounts};
use super::link::Ended;
use super::listening::listen;
use super::this_end::ThisEnd;
use super::wire::{ClosingReason, DeviceId, OfferId};
use crate::Error;
use crate::documents::{Documents, FetchEnded};
use crate::places::{DeviceAddress, OwnAddress, Places, Reached};
use crate::program::DocumentId;
use crate::program::random;

/// An attempt to dial gives up after this long without an answer (D3164).
pub(super) const ATTEMPT_WITHIN: Duration = Duration::from_secs(1);

/// An attempt to reach the device at an address a person typed gives up after this long: longer than one that is made
/// again anyway, as a network can take a moment to find a computer that slept.
const SEARCH_WITHIN: Duration = Duration::from_secs(3);

/// A dialler dials again this long after an attempt failed, a random quarter either way (D3164).
pub(super) const DIAL_AGAIN_AFTER: Duration = Duration::from_secs(1);

/// A dialler dials again within this long after a connection closed, at random (D3164).
pub(super) const DIAL_AT_ONCE_WITHIN: Duration = Duration::from_millis(250);

/// A dialler waits this long after a closing that will not change soon: "limit", "malformed", "not here", "no place", "step
/// format", or another version (D3164).
pub(super) const WAIT_AFTER_REFUSAL: Duration = Duration::from_secs(30);

/// How often this device looks at the address it is reached at.
const LOOK_AT_ADDRESS_EVERY: Duration = Duration::from_secs(3);

/// The connections of a program to other devices: its listener and its diallers. Dropping it closes every connection and
/// stops dialling.
#[derive(Debug)]
pub struct Connections {
    address: Option<SocketAddr>,
    kept: Arc<KeptConnections>,
    /// The listener and the diallers, kept for their end: dropping the set aborts them, and so every connection.
    _tasks: JoinSet<()>,
}

impl Connections {
    /// Takes the connections other devices open on `listener`, if there is one, as many as `caps` allows (D3186), and
    /// connects this device to its `places`: to each one, and for each document of `documents` that both have.
    ///
    /// # Errors
    ///
    /// When the listener's address cannot be read.
    pub fn start<S>(
        documents: Arc<Documents<S>>,
        places: Arc<Places>,
        listener: Option<TcpListener>,
        caps: ListenerCaps,
    ) -> Result<Self, Error>
    where
        S: Store + Send + Sync + 'static,
        S::Error: Send + Sync + 'static,
    {
        let address = listener.as_ref().map(TcpListener::local_addr).transpose();
        let address = address.map_err(Error::Serve)?;
        let kept = KeptConnections::new();
        let this = Arc::new(ThisEnd {
            documents,
            places: Arc::clone(&places),
            port: address.map_or(0, |address| address.port()),
            kept: Arc::clone(&kept),
            older: std::sync::Mutex::default(),
            look_every: super::place_connection::LOOK_EVERY,
        });
        let mut tasks = JoinSet::new();
        places.reached_at(OwnAddress::of(address));
        tasks.spawn(look_at_address(Arc::clone(&places), address));
        let writing = Arc::clone(&places);
        tasks.spawn(async move { writing.write_what_is_told().await });
        tasks.spawn(async move { places.give_up_after_a_break().await });
        tasks.spawn(tell_without_place(Arc::clone(&this)));
        tasks.spawn(dial_all(Arc::clone(&this)));
        if let Some(listener) = listener {
            tasks.spawn(listen(this, listener, caps));
        }
        Ok(Self {
            address,
            kept,
            _tasks: tasks,
        })
    }

    /// The address other devices dial; `None` when they can't.
    #[must_use]
    pub fn address(&self) -> Option<SocketAddr> {
        self.address
    }

    /// How many connections met and are kept, from now on (D3161).
    #[must_use]
    pub fn counts(&self) -> watch::Receiver<KeptCounts> {
        self.kept.counts()
    }
}

/// Tells `places` where others reach this device, whose listener is bound to `listening`: a laptop changes networks.
async fn look_at_address(places: Arc<Places>, listening: Option<SocketAddr>) {
    loop {
        sleep(LOOK_AT_ADDRESS_EVERY).await;
        places.reached_at(OwnAddress::of(listening));
    }
}

/// Tells the document hosts, as long as this is polled, that no place is left that has their document (D3218). One that can't take
/// it in now is told again.
async fn tell_without_place<S>(this: Arc<ThisEnd<S>>)
where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    let mut changes = this.places.changes();
    loop {
        changes.mark_unchanged();
        let mut again_after = None;
        for document in this.places.without_place().await {
            if !this.places.is_without_place(document) {
                continue;
            }
            match this.documents.no_place_left(document).await {
                Ok(true) => this.places.told_without_place(document),
                // The connection to the place that was removed is about to end.
                Ok(false) => again_after = Some(DIAL_AGAIN_AFTER),
                // Its file is away, or can't be opened.
                Err(_) => again_after = again_after.or(Some(WAIT_AFTER_REFUSAL)),
            }
        }
        if let Some(after) = again_after {
            tokio::select! {
                () = sleep(after) => {}
                _ = changes.changed() => {}
            }
        }
    }
}

/// What a dialler is for: there is one for each at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Wanted {
    Place(DeviceId),
    Offer(OfferId),
    /// An address the person gave a place, to see who answers there.
    Check(u64),
    Document(DeviceId, DocumentId),
    /// No connection, but the file of a document that comes.
    Fetch(DocumentId),
}

/// All that `places` has to be done now.
fn wanted(places: &Places) -> Vec<Wanted> {
    let both_have = places.common_with().into_iter();
    let documents = both_have.flat_map(|(device, documents)| {
        let wanted = documents
            .into_iter()
            .map(move |document| Wanted::Document(device, document));
        wanted.collect::<Vec<_>>()
    });
    (places.to_dial().into_iter().map(Wanted::Place))
        .chain(places.offers_to_dial().into_iter().map(Wanted::Offer))
        .chain(places.addresses_to_check().into_iter().map(Wanted::Check))
        .chain(places.documents_to_fetch().into_iter().map(Wanted::Fetch))
        .chain(documents)
        .collect()
}

/// Runs a dialler for everything wanted, now and later, until it is dropped, which drops them too. Each ends by itself once
/// it is wanted no more.
async fn dial_all<S>(this: Arc<ThisEnd<S>>)
where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    let mut changes = this.places.changes();
    let mut diallers = JoinSet::new();
    let mut running = HashMap::new();
    loop {
        changes.mark_unchanged();
        for wanted in wanted(&this.places) {
            if running.values().all(|running| *running != wanted) {
                let started = diallers.spawn(serve(Arc::clone(&this), wanted));
                running.insert(started.id(), wanted);
            }
        }
        tokio::select! {
            // Its sender is in `this`, so this ends only with a change.
            _ = changes.changed() => {}
            Some(ended) = diallers.join_next_with_id() => {
                let id = ended.map_or_else(|error| error.id(), |(id, ())| id);
                running.remove(&id);
            }
        }
    }
}

async fn serve<S>(this: Arc<ThisEnd<S>>, wanted: Wanted)
where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    match wanted {
        Wanted::Place(device) => dial_place(&this, device).await,
        Wanted::Offer(offer) => dial_for_offer(&this, offer).await,
        Wanted::Check(number) => check_address(&this, number).await,
        Wanted::Document(device, document) => dial_document(&this, device, document).await,
        Wanted::Fetch(document) => fetch(&this, document).await,
    }
}

/// Keeps a place connection to `device`, which either end may have dialled, until it is no place, or can't be dialled.
async fn dial_place<S>(this: &ThisEnd<S>, device: DeviceId)
where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    let mut wait = at_once(draw());
    while this.places.place_away(device).await.is_some() {
        tokio::select! {
            () = sleep(wait) => {}
            // The person pressed Connect.
            () = this.places.wanted_now(device) => {}
        }
        // It may have connected by itself meanwhile, or be known by another address.
        let Some(address) = this.places.place_away(device).await else {
            return;
        };
        let within = if this.places.attempt_begins(device) {
            SEARCH_WITHIN
        } else {
            ATTEMPT_WITHIN
        };
        wait = if let Some(stream) = attempt(&address, within).await {
            let reached = Reached::AsPlace(device, address);
            wait_after(connect(stream, this, Side::PlaceDialler { reached }).await, draw())
        } else {
            this.places.nobody_at(device, &address);
            again(draw())
        };
        this.places.attempt_ended(device);
    }
}

/// Dials the address of the check `number`, which the person gave a place: who answers decides whether it is kept. The
/// connection stays as the place's own when it is the place.
async fn check_address<S>(this: &ThisEnd<S>, number: u64)
where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    let Some(address) = this.places.address_to_check(number) else {
        return;
    };
    if let Some(stream) = attempt(&address, SEARCH_WITHIN).await {
        let reached = Reached::ToCheck(number);
        connect(stream, this, Side::PlaceDialler { reached }).await;
    }
    this.places.nobody_said_who(number);
}

/// Looks for the device of `offer` at its address, and then again after a break, until the offer needs it no more. The
/// connection stays as the device's own once its person accepted.
async fn dial_for_offer<S>(this: &ThisEnd<S>, offer: OfferId)
where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    while let Some((address, _)) = this.places.dial_for(offer) {
        if let Some(stream) = attempt(&address, SEARCH_WITHIN).await {
            let side = Side::PlaceDialler {
                reached: Reached::ForOffer(offer),
            };
            let ended = connect(stream, this, side).await;
            if let Ended::ClosedByOther(ClosingReason::Limit) = ended {
                return this.places.other_is_busy(offer);
            }
        }
        // Says so only when no device ever answered: one that did may come back within a short break.
        this.places.not_reached(offer);
        sleep(at_once(draw())).await;
        if this.places.dial_for(offer).is_some() {
            sleep(again(draw())).await;
        }
    }
}

/// Keeps a connection for `document` to `device` open while the place is connected and both have it, dialling again as
/// D3164 says, until it is no place.
async fn dial_document<S>(this: &ThisEnd<S>, device: DeviceId, document: DocumentId)
where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    let mut wait = at_once(draw());
    while let Some(address) = this.places.place_with(device, document).await {
        tokio::select! {
            () = sleep(wait) => {}
            // It went, or its file did: once it is back, it is dialled at once.
            () = this.places.no_longer_with(device, document) => {
                wait = at_once(draw());
                continue;
            }
        }
        let Some(stream) = attempt(&address, ATTEMPT_WITHIN).await else {
            wait = again(draw());
            continue;
        };
        let mut went = false;
        let mut connecting = std::pin::pin!(connect(stream, this, Side::Dialler { document, device }));
        let ended = loop {
            tokio::select! {
                biased;
                () = this.places.no_longer_with(device, document), if !went => went = true,
                ended = &mut connecting => break ended,
            }
        };
        if let Ended::Closed(ClosingReason::Twice) | Ended::ClosedByOther(ClosingReason::Twice) = ended {
            // Not while the other connection lives (D3164): once a kept one ended, at once.
            this.kept.one_ended().await;
            wait = Duration::ZERO;
            continue;
        }
        // When it went meanwhile, how this ended says nothing of the time when it is back.
        wait = if went {
            at_once(draw())
        } else {
            wait_after(ended, draw())
        };
    }
}

/// Fetches `document`, which the person accepted: opens it to come from the places that have it, and tells when it could not
/// be kept here. That it came whole, the connection that brings it tells.
async fn fetch<S>(this: &ThisEnd<S>, document: DocumentId)
where
    S: Store + Send + Sync + 'static,
    S::Error: Send + Sync + 'static,
{
    loop {
        let ended = tokio::select! {
            // Told by the connection that brought it; its document host goes on.
            () = this.places.no_longer_coming(document) => return this.documents.stop_fetching(document),
            ended = this.documents.fetch_offered(document, this.places.offered_as(document)) => ended,
        };
        match ended {
            FetchEnded::Here => return this.places.arrived(document, None),
            FetchEnded::Failed => return this.places.could_not_keep(document),
            FetchEnded::LookAgain => sleep(DIAL_AGAIN_AFTER).await,
        }
    }
}

/// A connection to `address`, if one is made `within` that time.
async fn attempt(address: &DeviceAddress, within: Duration) -> Option<TcpStream> {
    timeout(within, TcpStream::connect(address.dialled())).await.ok()?.ok()
}

/// Runs the connection on `stream` until it ends.
pub(super) async fn connect<S>(stream: TcpStream, this: &ThisEnd<S>, side: Side) -> Ended
where
    S: Store + Send + 'static,
    S::Error: Send + Sync + 'static,
{
    // So that a small frame, as a ping, is not held back to go with others (D3160).
    let _ = stream.set_nodelay(true);
    let Ok(address) = stream.peer_addr() else {
        return Ended::Broken;
    };
    // What the connection logs names the other end's address.
    let span = tracing::info_span!("device", %address);
    run(stream, address, this, side).instrument(span).await
}

/// 64 random bits for a wait; none when the system gives none, which only makes the waits the same every time.
fn draw() -> u64 {
    random::draw().unwrap_or_default()
}

/// How long a dialler waits before it dials again after a connection `ended`, `random` making the wait random (D3164).
fn wait_after(ended: Ended, random: u64) -> Duration {
    let reason = match ended {
        Ended::Closed(reason) | Ended::ClosedByOther(reason) => Some(reason),
        Ended::Broken | Ended::Dropped => None,
    };
    match reason {
        Some(
            ClosingReason::ReachedItself
            | ClosingReason::Limit
            | ClosingReason::Malformed
            | ClosingReason::NotHere
            | ClosingReason::StepFormat
            | ClosingReason::Version
            | ClosingReason::NoPlace,
        ) => WAIT_AFTER_REFUSAL,
        _ => at_once(random),
    }
}

/// A wait of up to [`DIAL_AT_ONCE_WITHIN`], made by `random`.
fn at_once(random: u64) -> Duration {
    DIAL_AT_ONCE_WITHIN.mul_f64(fraction(random))
}

/// [`DIAL_AGAIN_AFTER`], a quarter shorter or longer as `random` makes it.
fn again(random: u64) -> Duration {
    DIAL_AGAIN_AFTER.mul_f64(0.75 + fraction(random) / 2.0)
}

/// `random` as a number from 0 to 1.
fn fraction(random: u64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a random fraction for a wait: what the last bits lose does not matter"
    )]
    let fraction = random as f64 / u64::MAX as f64;
    fraction
}

#[cfg(test)]
mod tests;
