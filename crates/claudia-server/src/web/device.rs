//! The device for claudia's pages, `/api/device` (D3214): this device's name and address, its places and the offers, all of
//! it at once each time something changed, at `/api/device/events`; and what the person does with offers and places (D3215). It
//! holds names,
//! which are people's own words: no log may hold what it sends (coding standards §6).

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use super::json;
use crate::connection::wire::{OfferId, OfferedApp};
use crate::documents::Documents;
use crate::places::{
    AddressChange, DeviceAddress, NoLongerPossible, OfferedFile, PlaceRefusal, Places, SendTo, device_of_text,
    offer_of_text, offer_text,
};
use crate::program::DocumentId;

/// How long sending the device to a page may take: one that reads nothing for that long is taken for gone.
const SEND_WAIT: Duration = Duration::from_secs(5);

/// How long the document sent may take to say what it is called, as while its long file is read.
const NAME_WITHIN: Duration = Duration::from_secs(1);

/// The most bytes a page's event socket may send, which it has no reason to.
const MAX_FRAME: usize = 1024;

/// What the routes need.
#[derive(Clone)]
pub(super) struct Device {
    pub(super) documents: Arc<Documents>,
    pub(super) places: Arc<Places>,
    /// Set as the program stops.
    pub(super) stopping: watch::Receiver<bool>,
}

/// The routes of `device`.
pub(super) fn router(device: Device) -> Router {
    Router::new()
        .route("/api/device/events", get(events))
        .route("/api/device/offers", post(send))
        .route("/api/device/offers/{offer}/{action}", post(act))
        .route("/api/device/name", post(rename_this_device))
        .route("/api/device/places/{place}", post(change_place))
        .route("/api/device/places/{place}/{action}", post(act_on_place))
        .with_state(device)
}

/// A document to send, and whom to.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sending {
    /// The document's id.
    document: String,
    to: To,
}

/// Whom a document is sent to: the device at an address as the person typed it, or a place by its id.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum To {
    Address(String),
    Place(String),
}

/// The offer made.
#[derive(Serialize)]
struct Made {
    offer: String,
}

/// Why something was not done, for the page to put into words.
#[derive(Serialize)]
struct Refused {
    error: &'static str,
}

fn refused(status: StatusCode, error: &'static str) -> Response {
    json(status, &Refused { error })
}

async fn events(State(device): State<Device>, upgrade: WebSocketUpgrade) -> Response {
    upgrade
        .max_message_size(MAX_FRAME)
        .on_upgrade(move |socket| tell(socket, device))
}

/// Sends the page on `socket` what `device` shows, now and each time it changed, until either side goes. Of several changes
/// while one is sent, the page is told the last.
async fn tell(mut socket: WebSocket, mut device: Device) {
    let mut shown = device.places.shown();
    loop {
        let now = Arc::clone(&shown.borrow_and_update());
        // Fails only for a map whose keys are not strings, which this has none of.
        let text = serde_json::to_string(&*now).unwrap_or_default();
        let sent = tokio::time::timeout(SEND_WAIT, socket.send(Message::Text(text.into()))).await;
        if !matches!(sent, Ok(Ok(()))) {
            return;
        }
        loop {
            tokio::select! {
                changed = shown.changed() => match changed {
                    Ok(()) => break,
                    Err(_) => return,
                },
                // A page says nothing: what comes is its end, or a ping, which is answered by reading.
                came = socket.recv() => if !matches!(came, Some(Ok(Message::Ping(_) | Message::Pong(_)))) {
                    return;
                },
                _ = device.stopping.wait_for(|stopping| *stopping) => return,
            }
        }
    }
}

async fn send(State(device): State<Device>, body: Bytes) -> Response {
    let Ok(sending) = serde_json::from_slice::<Sending>(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let to = match sending.to {
        To::Address(typed) => DeviceAddress::typed(&typed).map(SendTo::Address),
        To::Place(id) => device_of_text(&id).map(SendTo::Place),
    };
    let Some(to) = to else {
        return refused(StatusCode::UNPROCESSABLE_ENTITY, "no_address");
    };
    let Some((document, file)) = file_of(&device.documents, &sending.document).await else {
        return refused(StatusCode::NOT_FOUND, "no_document");
    };
    match device.places.send(document, &file, &to) {
        Ok(Some(offer)) => json(
            StatusCode::OK,
            &Made {
                offer: offer_text(offer),
            },
        ),
        Ok(None) => refused(StatusCode::NOT_FOUND, "no_place"),
        Err(error) => {
            tracing::error!(%error, "a document could not be offered");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

/// The document a page names by `id`, as another person sees it; `None` when it is not here.
async fn file_of(documents: &Documents, id: &str) -> Option<(DocumentId, OfferedFile)> {
    let id = id.parse::<DocumentId>().ok()?;
    let size = documents.file_size(id).await?;
    let overview = documents.overview(id, NAME_WITHIN).await;
    let name = overview.and_then(|overview| overview.name).unwrap_or_default();
    // The one app whose documents this program serves yet.
    let app = OfferedApp::Composes;
    Some((id, OfferedFile { name, app, size }))
}

/// What this device is to be called.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Renaming {
    name: String,
}

/// What a place is to be called on this device, as it calls itself when that is empty, and where it is reached. `null` leaves either
/// as it is.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Changing {
    name: Option<String>,
    /// As the person typed it.
    address: Option<String>,
}

/// Why an address was not changed: a different device answered there.
#[derive(Serialize)]
struct AnotherAnswered {
    error: &'static str,
    /// What it calls itself.
    device: String,
}

async fn rename_this_device(State(device): State<Device>, body: Bytes) -> Response {
    let Ok(Renaming { name }) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if device.places.rename_this_device(&name) {
        StatusCode::NO_CONTENT.into_response()
    } else {
        refused(StatusCode::UNPROCESSABLE_ENTITY, "no_name")
    }
}

/// Renames a place at once; gives it another address once it is known who answers there, unless the page goes before.
async fn change_place(State(device): State<Device>, Path(place): Path<String>, body: Bytes) -> Response {
    let Ok(Changing { name, address }) = serde_json::from_slice(&body) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(place) = device_of_text(&place).filter(|&place| device.places.is_place(place)) else {
        return cannot(PlaceRefusal::NoPlace);
    };
    if let Some(name) = name
        && let Err(refusal) = device.places.rename(place, &name)
    {
        return cannot(refusal);
    }
    let Some(address) = address else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let Some(address) = DeviceAddress::typed(&address) else {
        return refused(StatusCode::UNPROCESSABLE_ENTITY, "no_address");
    };
    match device.places.move_to(place, address).await {
        Ok(AddressChange::Kept) => StatusCode::NO_CONTENT.into_response(),
        Ok(AddressChange::OtherDevice(device)) => {
            let error = "other_device";
            json(StatusCode::CONFLICT, &AnotherAnswered { error, device })
        }
        Ok(AddressChange::OwnDevice) => refused(StatusCode::CONFLICT, "own_device"),
        Ok(AddressChange::Overtaken) => refused(StatusCode::CONFLICT, "overtaken"),
        Ok(AddressChange::NoPlace) => cannot(PlaceRefusal::NoPlace),
        Err(refusal) => cannot(refusal),
    }
}

async fn act_on_place(State(device): State<Device>, Path((place, action)): Path<(String, String)>) -> Response {
    let act = match action.as_str() {
        "connect" => Places::connect_now,
        "remove" => Places::remove,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let done = device_of_text(&place).ok_or(PlaceRefusal::NoPlace);
    match done.and_then(|place| act(&device.places, place)) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(refusal) => cannot(refusal),
    }
}

/// What the person asked of a place can't be done.
fn cannot(refusal: PlaceRefusal) -> Response {
    match refusal {
        PlaceRefusal::NoPlace => refused(StatusCode::NOT_FOUND, "no_place"),
        PlaceRefusal::NoAddress => refused(StatusCode::CONFLICT, "no_address"),
    }
}

async fn act(State(device): State<Device>, Path((offer, action)): Path<(String, String)>) -> Response {
    let places = &device.places;
    let act: fn(&Places, OfferId) -> Result<(), NoLongerPossible> = match action.as_str() {
        "accept" => |places, offer| places.answer(offer, true),
        "decline" => |places, offer| places.answer(offer, false),
        "take-back" => Places::take_back,
        "dismiss" => Places::dismiss,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let Some(offer) = offer_of_text(&offer) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match act(places, offer) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(NoLongerPossible) => refused(StatusCode::CONFLICT, "no_longer_possible"),
    }
}
