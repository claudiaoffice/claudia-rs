//! The document host's words in protocol 4's, and back (Taiga #1053): pure functions the window calls, so that the
//! document host never uses `claudia-protocol` (D3080).
//!
//! A character's id on the wire is `[series, counter]` (D3013, D3135). A real id's series is its opening as 16
//! lowercase hexadecimal digits, as a document's id and `author.toml` write it (D3110); a provisional id's is its lock
//! session's `~k`, counted from 1 (D3120).

use claudia_core::replication::{Dot, OpeningId};
use claudia_protocol::command_event::RequestId;
use claudia_protocol::errors::{ErrorCode, ProtocolError};
use claudia_protocol::ids::{BranchId, StepId, StyleId, User};
use claudia_protocol::presence_events::{CaretPlace, HeldEvent, PeopleEvent};
use claudia_protocol::previews::{Preview, PreviewsEvent};
use claudia_protocol::session::{Branch, BranchKind};
use claudia_protocol::session_events::{
    ConnectedEvent, OfflineBranchEvent, OtherWaitedEvent, ReleasedEvent, WaitingEvent,
};
use claudia_protocol::text::{CharId, CharRange, ParagraphId, TextChunk, TextParagraph};
use claudia_protocol::text_events::{NamedEvent, ProvisionalSeries, TextEvent, TextEventBatch};
use claudia_protocol::text_methods::ReplaceText;

use claudia_composes::TextAnchor;

use crate::host::{
    EditDone, EditRefusal, HeldBy, HeldWords, Holder, KnownBranches, OtherWrote, PeerWindow, PlaceWindow, PreviewId,
    ProvisionalId, ProvisionalName, RequestToken, ShownChunk, ShownText, ShownTextOperation, TextEdit, TypingPreview,
    Typist, WindowCharId, WindowPlace,
};
use crate::program::DotText;

/// The style every paragraph is sent with, until paragraph styles are typed (M4): composes' text has none yet.
pub(crate) const PARAGRAPH_STYLE: &str = "body";

/// A character id a window sent that names no character of this spelling: protocol 4's `bad_request`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BadCharId;

/// `id` as protocol 4 names it.
#[must_use]
pub(crate) fn char_id(id: WindowCharId) -> CharId {
    match id {
        WindowCharId::Real(dot) => CharId(series(dot.opening), counter(dot.counter)),
        WindowCharId::Provisional(ProvisionalId { session, local }) => {
            CharId(provisional_series(session).0, counter(local))
        }
    }
}

/// The character a window names by `id`.
///
/// # Errors
///
/// When its series is neither 16 lowercase hexadecimal digits nor `~k` with k from 1, or its counter is 0.
pub(crate) fn window_char_id(id: &CharId) -> Result<WindowCharId, BadCharId> {
    let CharId(series, counter) = id;
    if *counter == 0 {
        return Err(BadCharId);
    }
    let counter = u64::from(*counter);
    if let Some(session) = series.strip_prefix('~') {
        // One spelling: no leading zero, and sessions count from 1.
        if session.starts_with('0') {
            return Err(BadCharId);
        }
        let session = digits(session, 10)?;
        return Ok(WindowCharId::Provisional(ProvisionalId {
            session,
            local: counter,
        }));
    }
    if series.len() != 16 || series.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return Err(BadCharId);
    }
    let opening = OpeningId::from_random(digits(series, 16)?);
    Ok(WindowCharId::Real(Dot { opening, counter }))
}

/// `replace_text`'s parameters as the document host's edit.
///
/// # Errors
///
/// When a character in it is of no spelling a character has.
pub(crate) fn text_edit(request: ReplaceText) -> Result<TextEdit, BadCharId> {
    let after = request.after.as_ref().map(window_char_id).transpose()?;
    let remove = match &request.remove {
        Some(CharRange { from, to }) => Some((window_char_id(from)?, window_char_id(to)?)),
        None => None,
    };
    Ok(TextEdit {
        after,
        remove,
        text: request.text,
    })
}

/// The token by which the document host names a request: its id's JSON text, so that `7` and `"7"` stay apart.
#[must_use]
pub(crate) fn request_token(id: &RequestId) -> RequestToken {
    let text = match id {
        RequestId::Number(number) => number.to_string(),
        RequestId::Text(text) => serde_json::Value::String(text.clone()).to_string(),
    };
    RequestToken(text)
}

/// The request id a token names; `None` for a token [`request_token`] did not make.
#[must_use]
pub(crate) fn request_id(token: &RequestToken) -> Option<RequestId> {
    serde_json::from_str(&token.0).ok()
}

/// `WindowEvent::Text` as protocol 4's `text` event (D3127).
#[must_use]
pub(crate) fn text_event_batch(cause: Option<&RequestToken>, operations: &[ShownTextOperation]) -> TextEventBatch {
    TextEventBatch {
        cause: cause.and_then(request_id),
        operations: operations.iter().map(text_event).collect(),
    }
}

/// `WindowEvent::Named` as protocol 4's `named` event (D3120).
#[must_use]
pub(crate) fn named_event(session: u64, names: &[ProvisionalName]) -> NamedEvent {
    NamedEvent {
        series: provisional_series(session),
        ids: names
            .iter()
            .map(|name| claudia_protocol::text_events::ProvisionalName {
                from: counter(name.from),
                to: char_id(WindowCharId::Real(name.to)),
                count: counter(name.count),
            })
            .collect(),
    }
}

/// `WindowEvent::Previews` as protocol 4's `previews` (D3133). A preview of this device's session `~k` is named by its
/// id series, and typed in another window of the device by its author, named `author`; a preview of another device is
/// named by its claim's id, as a step is (D3130), and typed by the author its presence names.
#[must_use]
pub(crate) fn previews_event(previews: &[TypingPreview], author: &str) -> PreviewsEvent {
    PreviewsEvent {
        items: previews
            .iter()
            .map(|preview| Preview {
                id: match preview.id {
                    PreviewId::Session(session) => provisional_series(session).0,
                    PreviewId::Claim(claim) => dot_id(claim),
                },
                user: match &preview.typist {
                    Typist::OwnWindow => Some(User(author.to_owned())),
                    Typist::OtherDevice(name) => name.clone().map(User),
                },
                own_window: preview.typist == Typist::OwnWindow,
                after: preview.after.map(|dot| char_id(WindowCharId::Real(dot))),
                char_range: preview.char_range.map(|(first, last)| CharRange {
                    from: char_id(WindowCharId::Real(first)),
                    to: char_id(WindowCharId::Real(last)),
                }),
                text: preview.text.clone(),
                // A stretch is a few words of one paragraph: its caret never nears 32 bits.
                caret: u32::try_from(preview.caret).unwrap_or(u32::MAX),
            })
            .collect(),
    }
}

/// The text a window is shown, as protocol 4's paragraphs.
#[must_use]
pub(crate) fn paragraphs(text: &ShownText) -> Vec<TextParagraph> {
    text.paragraphs
        .iter()
        .map(|paragraph| TextParagraph {
            id: ParagraphId(char_id(WindowCharId::Real(paragraph.id))),
            style: StyleId(PARAGRAPH_STYLE.to_owned()),
            chunks: paragraph.chunks.iter().map(text_chunk).collect(),
            language: None,
            name: None,
            description: None,
            item: None,
            label: None,
            generated: None,
            entries: None,
            fields: None,
            shown: None,
        })
        .collect()
}

/// The answer's `cursor`: the caret after the edit, or null at the head of the text (D3122).
#[must_use]
pub(crate) fn cursor(done: &EditDone) -> Option<CharId> {
    done.caret.map(char_id)
}

/// Why an edit was refused, as protocol 4's error (D3128): a `locked` one says whether the holder is the device's author,
/// named `author`, in another window, and names the holder when known (D3177).
#[must_use]
pub(crate) fn protocol_error(refusal: &EditRefusal, author: &str) -> ProtocolError {
    let (code, message, held_by, own_window) = match refusal {
        EditRefusal::NotFound => (ErrorCode::NotFound, "A character of the edit is not here.", None, None),
        EditRefusal::Locked {
            holder: Holder::OtherWindow,
        } => (
            ErrorCode::Locked,
            "You are typing here in another window.",
            Some(User(author.to_owned())),
            Some(true),
        ),
        EditRefusal::Locked {
            holder: Holder::Person { name, .. },
        } => (
            ErrorCode::Locked,
            "Someone else is typing here.",
            name.clone().map(User),
            Some(false),
        ),
        EditRefusal::NotAllowed => (ErrorCode::Forbidden, "You may only look at this document.", None, None),
        EditRefusal::NotBuilt => (
            ErrorCode::NotInThisBuild,
            "This is not in this build of claudia.",
            None,
            None,
        ),
        EditRefusal::DocumentClosing => (
            ErrorCode::NotSaved,
            "The document could not be saved and closes.",
            None,
            None,
        ),
    };
    ProtocolError {
        code,
        message: message.to_owned(),
        held_by,
        own_window,
        signed_in: None,
        retry_after: None,
    }
}

/// A dot as protocol 4's step or branch id (D3130): as D3110 writes a dot, its opening in 16 lowercase hexadecimal
/// digits, `-`, its counter in lowercase hexadecimal.
#[must_use]
pub(crate) fn dot_id(dot: Dot) -> String {
    DotText(dot).to_string()
}

/// `WindowEvent::Waiting` as protocol 4's `waiting`: neither its region nor its holder is known here yet (D3130).
#[must_use]
pub(crate) fn waiting_event(step: Dot) -> WaitingEvent {
    WaitingEvent {
        step: StepId(dot_id(step)),
        region: None,
        held_by: None,
    }
}

/// `WindowEvent::Released` as protocol 4's `released`.
#[must_use]
pub(crate) fn released_event(step: Dot) -> ReleasedEvent {
    ReleasedEvent {
        step: StepId(dot_id(step)),
    }
}

/// `WindowEvent::Held` as protocol 4's `held` (D3107): each lock session of this device's other window named by its
/// id series `~k`, as its preview is, held by the device's author named `author` in another window; each of another
/// device named by its claim's id, as its preview is, held by the author their presence names.
#[must_use]
pub(crate) fn held_event(held: &[HeldWords], author: &str) -> HeldEvent {
    HeldEvent {
        items: held
            .iter()
            .map(|held| {
                let (id, user, own_window) = match &held.holder {
                    HeldBy::OwnWindow { session, .. } => {
                        (provisional_series(*session).0, Some(User(author.to_owned())), true)
                    }
                    HeldBy::OtherDevice { claim, name } => (dot_id(*claim), name.clone().map(User), false),
                };
                claudia_protocol::presence_events::HeldWords {
                    id,
                    user,
                    own_window,
                    after: held.after.map(real_char_id),
                    char_range: held.stretch.map(|(first, last)| char_range(first, last)),
                }
            })
            .collect(),
    }
}

/// `WindowEvent::People` as protocol 4's `people` (D3107): each of this device's other windows named by its
/// connection's id, the device's author's, named `author`; each window of another device named by its opening and its
/// number there, its author named by their presence.
#[must_use]
pub(crate) fn people_event(places: &[WindowPlace], author: &str) -> PeopleEvent {
    PeopleEvent {
        items: places
            .iter()
            .map(|place| claudia_protocol::presence_events::WindowPlace {
                id: match &place.window {
                    PlaceWindow::Own(window) => super::welcome::connection_id(*window).0.to_string(),
                    PlaceWindow::OtherDevice(other) => peer_window_id(other),
                },
                user: match &place.window {
                    PlaceWindow::Own(_) => Some(User(author.to_owned())),
                    PlaceWindow::OtherDevice(other) => other.name.clone().map(User),
                },
                own_window: matches!(place.window, PlaceWindow::Own(_)),
                caret: place.caret.map(|caret| CaretPlace {
                    after: match caret {
                        TextAnchor::Start => None,
                        TextAnchor::After(dot) => Some(real_char_id(dot)),
                    },
                }),
                selection: place.selection.map(|(first, last)| char_range(first, last)),
            })
            .collect(),
    }
}

/// The id of a window of another device: its opening as D3110 writes it, `.`, its number there in decimal, so that it
/// never reads as one of this device's, which are numbers alone.
fn peer_window_id(window: &PeerWindow) -> String {
    window.id.to_string()
}

/// A window of another device as protocol 4's `Person`, in "Who is here" (D3178): named by the number the device
/// names it by, as the `people` event names its caret.
#[must_use]
pub(crate) fn peer_person(person: &crate::host::PeerPerson) -> claudia_protocol::session::Person {
    claudia_protocol::session::Person {
        id: claudia_protocol::ids::ConnectionId(person.id),
        user: User(person.name.clone()),
        color: person.colour.clone(),
    }
}

/// A window of another device that went, as protocol 4's `left` (D3178).
#[must_use]
pub(crate) fn left_event(person: &crate::host::PeerPerson) -> claudia_protocol::session_events::LeftEvent {
    claudia_protocol::session_events::LeftEvent {
        id: claudia_protocol::ids::ConnectionId(person.id),
        user: User(person.name.clone()),
    }
}

/// The character `dot` names, as protocol 4 names it.
fn real_char_id(dot: Dot) -> CharId {
    char_id(WindowCharId::Real(dot))
}

/// The characters from `first` to `last`, as protocol 4's character range.
fn char_range(first: Dot, last: Dot) -> CharRange {
    CharRange {
        from: real_char_id(first),
        to: real_char_id(last),
    }
}

/// `WindowEvent::Connected` as protocol 4's `connected` (D3164, D3129).
#[must_use]
pub(crate) fn connected_event(connected: bool, apart: bool) -> ConnectedEvent {
    ConnectedEvent { connected, apart }
}

/// `WindowEvent::OtherWaited` as protocol 4's `other_waited`.
#[must_use]
pub(crate) fn other_waited_event(step: Dot, author_name: Option<&str>) -> OtherWaitedEvent {
    OtherWaitedEvent {
        step: StepId(dot_id(step)),
        user: author_name.map(|name| User(name.to_owned())),
    }
}

/// What a note names another device's author by whose name is not known here (the design skeleton's Q7).
pub(crate) const ANOTHER_DEVICE: &str = "another device";

/// What `branches` labels main with.
pub(crate) const MAIN_LABEL: &str = "main";

/// `WindowEvent::OtherWroteApart` as protocol 4's `offline_branch` (Q7, D3130).
#[must_use]
pub(crate) fn offline_branch_event(other: &OtherWrote) -> OfflineBranchEvent {
    OfflineBranchEvent {
        branch: other_branch(other),
    }
}

/// Another device's branch written while apart, as the note names it (Q7, D3130): by its own id, labelled with their
/// name, not active; of kind main when they wrote on main (the owner, 2026-12-20), so that it is never taken for the
/// window's own main, which is `main`. Where it forked and its last step are not known here.
fn other_branch(other: &OtherWrote) -> Branch {
    Branch {
        id: BranchId(dot_id(other.branch)),
        kind: if other.on_main {
            BranchKind::Main
        } else {
            BranchKind::Offline
        },
        label: other.author_name.as_deref().unwrap_or(ANOTHER_DEVICE).to_owned(),
        active: false,
        forked_from: None,
        head: None,
        together: other.together,
    }
}

/// Protocol 4's `branches` (Taiga #1063): main, `main`, active unless the author works on a branch of their own; that
/// branch, labelled with `author_name`, active; then each branch another device wrote while apart, as its note names
/// it, so that a window that asks after each welcome keeps its notes (the owner, 2026-12-20).
#[must_use]
pub(crate) fn branches(known: &KnownBranches, author_name: &str) -> Vec<Branch> {
    let main = Branch {
        id: super::welcome::main_branch(),
        kind: BranchKind::Main,
        label: MAIN_LABEL.to_owned(),
        active: known.own.is_none(),
        forked_from: None,
        head: None,
        together: false,
    };
    let own = known.own.map(|own| Branch {
        id: BranchId(dot_id(own)),
        kind: BranchKind::Offline,
        label: author_name.to_owned(),
        active: true,
        forked_from: None,
        head: None,
        together: false,
    });
    std::iter::once(main)
        .chain(own)
        .chain(known.others.iter().map(other_branch))
        .collect()
}

fn text_event(operation: &ShownTextOperation) -> TextEvent {
    match operation {
        ShownTextOperation::Insert { after, chunk } => TextEvent::Insert {
            after: after.map(char_id),
            chunk: text_chunk(chunk),
        },
        ShownTextOperation::ParagraphBreak { after, paragraph } => TextEvent::Paragraph {
            after: after.map(char_id),
            paragraph: ParagraphId(char_id(WindowCharId::Real(*paragraph))),
            style: StyleId(PARAGRAPH_STYLE.to_owned()),
        },
        ShownTextOperation::Delete { char_ranges } => TextEvent::Delete {
            char_ranges: char_ranges
                .iter()
                .map(|&(from, to)| CharRange {
                    from: char_id(from),
                    to: char_id(to),
                })
                .collect(),
        },
    }
}

fn text_chunk(chunk: &ShownChunk) -> TextChunk {
    let CharId(series, start) = char_id(chunk.first);
    TextChunk {
        series,
        start,
        text: chunk.text.clone(),
        // Who wrote each chunk is not in the text a window is shown yet.
        author: None,
        via: None,
        language: None,
    }
}

fn series(opening: OpeningId) -> String {
    format!("{:016x}", u64::from_be_bytes(opening.to_bytes()))
}

fn provisional_series(session: u64) -> ProvisionalSeries {
    ProvisionalSeries(format!("~{session}"))
}

/// A counter on the wire, which counts in 32 bits: an opening makes far fewer characters than that. One past it is
/// clamped, which could make two characters one on the wire: said, so that it does not go unnoticed (Taiga draft in
/// #1053's report).
fn counter(counter: u64) -> u32 {
    u32::try_from(counter).unwrap_or_else(|_| {
        tracing::warn!("a counter past 32 bits is sent clamped; two characters may share an id on the wire");
        u32::MAX
    })
}

/// `text` as a number in `radix`, digits only: no sign, no space, not empty.
fn digits(text: &str, radix: u32) -> Result<u64, BadCharId> {
    if text.is_empty() || !text.chars().all(|digit| digit.is_digit(radix)) {
        return Err(BadCharId);
    }
    u64::from_str_radix(text, radix).map_err(|_| BadCharId)
}

#[cfg(test)]
mod tests;
