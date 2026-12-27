//! The methods of the first P2P cut (Taiga #1042): `ping`, `replace_text`, `look`, `presence`, `paragraphs`,
//! `snapshot`, `branches` (Taiga #1063), `roster` (Taiga #1215) and `log` (D3119), each with protocol 4's parameters, checks, answer and errors.
//! A method's answer is its result or its refusal; [`Gone`] when the window went while it was served.

use axum::extract::ws::WebSocket;
use claudia_protocol::command_event::RequestId;
use claudia_protocol::composes::{AppState, ComposesState, Orientation, PageSetup};
use claudia_protocol::empty::Empty;
use claudia_protocol::errors::{ErrorCode, ProtocolError};
use claudia_protocol::handshake::App;
use claudia_protocol::ids::{User, Version};
use claudia_protocol::later::TypedLater;
use claudia_protocol::region::Region;
use claudia_protocol::session_methods::{LogLimit, Regions, RosterEntry, Snapshot, Where};
use claudia_protocol::text::TextParagraph;
use claudia_protocol::text_methods::{Look, Paragraphs, ReplaceText, Written};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::dispatch::{Gone, awaiting, error};
use super::history_to_protocol;
use super::host_to_protocol::{self, BadCharId};
use super::welcome::{MAX_TEXT, main_branch, role, version};
use crate::host::{AttachedWindow, WindowCharId};

/// A method's answer: its result, or why it was refused.
pub(super) type Answer = Result<Value, ProtocolError>;

/// The most regions one `presence` may name, as protocol 3 allowed (its `limits`).
const MAX_REGIONS: usize = 16;

/// How many entries `log` gives when it names no limit.
const LOG_ENTRIES: u32 = 200;

/// The most entries `log` gives (protocol 4, part 3c).
const MOST_LOG_ENTRIES: u32 = 5000;

/// The version of composes' state in `snapshot` (protocol 4, part 3c): the first.
const STATE_SCHEMA: u32 = 1;

/// `ping`: the version reached and the branch, and that the device answers.
pub(super) async fn ping(socket: &mut WebSocket, window: &mut AttachedWindow) -> Result<Answer, Gone> {
    let version = version_now(socket, window).await?;
    Ok(result(&Where {
        version,
        branch: main_branch(),
    }))
}

/// `replace_text` (D3120, D3122): the edit, made through the device's lock sessions and answered once saved, its
/// events first; its text event carries the request's id as its cause (D3011).
pub(super) async fn replace_text(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    id: &RequestId,
    params: Value,
) -> Result<Answer, Gone> {
    let request: ReplaceText = match parameters(params) {
        Ok(request) => request,
        Err(refused) => return Ok(Err(refused)),
    };
    if request.text.chars().count() > MAX_TEXT as usize {
        return Ok(Err(error(
            ErrorCode::BadRequest,
            format!("one request puts in {MAX_TEXT} characters at most"),
        )));
    }
    let edit = match host_to_protocol::text_edit(request) {
        Ok(edit) => edit,
        Err(BadCharId) => return Ok(Err(bad_char_id())),
    };
    let answer = window.replace_text(host_to_protocol::request_token(id), edit);
    let done = match awaiting(socket, window, answer).await? {
        Ok(done) => done,
        Err(refusal) => return Ok(Err(host_to_protocol::protocol_error(&refusal, &window.author_name()))),
    };
    let version = version_now(socket, window).await?;
    Ok(result(&Written {
        version,
        waiting: false,
        cursor: host_to_protocol::cursor(&done),
    }))
}

/// `look`: the caret is right after `at` (D3028); `words` is the device's radius, so it is not read. Answered once
/// the document host has taken it in, after the events it caused, such as `named` for a session it ended (D3005).
pub(super) async fn look(socket: &mut WebSocket, window: &mut AttachedWindow, params: Value) -> Result<Answer, Gone> {
    let look: Look = match parameters(params) {
        Ok(look) => look,
        Err(refused) => return Ok(Err(refused)),
    };
    let Ok(at) = host_to_protocol::window_char_id(&look.at) else {
        return Ok(Err(bad_char_id()));
    };
    window.look(Some(at));
    // The document host serves a window's requests in order: once this is answered, the look has been taken in.
    version_now(socket, window).await?;
    Ok(result(&Empty {}))
}

/// `presence`: the window's selection, the first text region it names; none for no text region. Regions of other
/// kinds name nothing in composes' text and are passed over.
pub(super) fn presence(window: &AttachedWindow, params: Value) -> Answer {
    let Regions { regions } = parameters(params)?;
    if regions.len() > MAX_REGIONS {
        return Err(error(
            ErrorCode::BadRequest,
            format!("presence names {MAX_REGIONS} regions at most"),
        ));
    }
    let selection = regions
        .iter()
        .find_map(|region| match region {
            Region::Text(range) => Some((&range.from, &range.to)),
            _ => None,
        })
        .map(|(from, to)| Ok::<_, BadCharId>((window_char(from)?, window_char(to)?)))
        .transpose()
        .map_err(|BadCharId| bad_char_id())?;
    window.select(selection);
    result(&Empty {})
}

/// `branches` (Taiga #1063): main, the author's own branch, and each branch another device wrote while apart, which
/// a window asks for after each welcome so that its notes survive a reload (the owner, 2026-12-20).
pub(super) async fn branches(socket: &mut WebSocket, window: &mut AttachedWindow) -> Result<Answer, Gone> {
    let known = window.branches();
    let Some(known) = awaiting(socket, window, known).await? else {
        return Ok(Err(error(ErrorCode::Restarted, "the document closed; connect again")));
    };
    Ok(result(&host_to_protocol::branches(&known, &window.author_name())))
}

/// `roster`: the users of the document, the first owner before the others, as its people records have them (D3197).
pub(super) async fn roster(socket: &mut WebSocket, window: &mut AttachedWindow) -> Result<Answer, Gone> {
    let users = window.users();
    let Some(users) = awaiting(socket, window, users).await? else {
        return Ok(Err(error(ErrorCode::Restarted, "the document closed; connect again")));
    };
    let entries = users.into_iter().map(|(name, may)| RosterEntry {
        user: User(name),
        role: role(may),
    });
    Ok(result(&entries.collect::<Vec<_>>()))
}

/// `log` (D3119): the newest lines of the history, oldest first, 200 when it names no limit. A live session goes on: what
/// is typed in it has no line yet.
pub(super) async fn log(socket: &mut WebSocket, window: &mut AttachedWindow, params: Value) -> Result<Answer, Gone> {
    let limit = match parameters(params) {
        Ok(LogLimit { limit }) => limit.unwrap_or(LOG_ENTRIES),
        Err(refused) => return Ok(Err(refused)),
    };
    if !(1..=MOST_LOG_ENTRIES).contains(&limit) {
        return Ok(Err(error(
            ErrorCode::BadRequest,
            format!("log gives 1 to {MOST_LOG_ENTRIES} entries"),
        )));
    }
    let lines = window.history_lines(limit as usize);
    let Some(lines) = awaiting(socket, window, lines).await? else {
        return Ok(Err(error(ErrorCode::Restarted, "the document closed; connect again")));
    };
    let entries: Vec<_> = lines.into_iter().map(history_to_protocol::log_entry).collect();
    Ok(result(&entries))
}

/// `paragraphs`: the text the window is shown, its live session ended first, so that it names no provisional id
/// (D3120).
pub(super) async fn paragraphs(socket: &mut WebSocket, window: &mut AttachedWindow) -> Result<Answer, Gone> {
    let (paragraphs, version) = match shown_now(socket, window).await? {
        Ok(shown) => shown,
        Err(refused) => return Ok(Err(refused)),
    };
    Ok(result(&Paragraphs {
        version,
        styles: TypedLater(json!({})),
        lists: TypedLater(json!([])),
        schemes: TypedLater(json!([])),
        paragraphs,
    }))
}

/// `snapshot`: composes' whole state as the window is shown it, as `paragraphs`; the cut has no proposals, and the
/// page is A4 with margins of an inch until pages are built (M10).
pub(super) async fn snapshot(socket: &mut WebSocket, window: &mut AttachedWindow) -> Result<Answer, Gone> {
    let (paragraphs, version) = match shown_now(socket, window).await? {
        Ok(shown) => shown,
        Err(refused) => return Ok(Err(refused)),
    };
    Ok(result(&Snapshot {
        version,
        branch: main_branch(),
        app: App::Composes,
        state_schema: STATE_SCHEMA,
        state: AppState::Composes(ComposesState {
            paragraphs,
            proposals: Vec::new(),
            page: PageSetup {
                paper: "A4".to_owned(),
                width: 595_276,
                height: 841_890,
                orientation: Orientation::Portrait,
                margins: (72_000, 72_000, 72_000, 72_000),
                page_numbers: TypedLater(json!({})),
            },
            rest: serde_json::Map::new(),
        }),
    }))
}

/// The text the window is shown now, as protocol 4's paragraphs, and the version then; refused when the document host
/// ended as it was asked.
async fn shown_now(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
) -> Result<Result<(Vec<TextParagraph>, Version), ProtocolError>, Gone> {
    let shown = window.shown_text();
    let Some(text) = awaiting(socket, window, shown).await? else {
        return Ok(Err(error(ErrorCode::Restarted, "the document closed; connect again")));
    };
    let version = version_now(socket, window).await?;
    Ok(Ok((host_to_protocol::paragraphs(&text), version)))
}

/// The version the document host has now, its events sent meanwhile; once it has ended, the one the window attached
/// at, as the window closes next.
async fn version_now(socket: &mut WebSocket, window: &mut AttachedWindow) -> Result<Version, Gone> {
    let asked = window.version_vector_now();
    let now = awaiting(socket, window, asked).await?;
    Ok(version(now.as_ref().unwrap_or_else(|| window.version_vector())))
}

/// The method's parameters, read from `params`.
fn parameters<T: DeserializeOwned>(params: Value) -> Result<T, ProtocolError> {
    serde_json::from_value(params).map_err(|reason| error(ErrorCode::BadRequest, reason.to_string()))
}

/// The character `id` names, as the document host takes it.
fn window_char(id: &claudia_protocol::text::CharId) -> Result<WindowCharId, BadCharId> {
    host_to_protocol::window_char_id(id)
}

/// A character id of no spelling a character has.
fn bad_char_id() -> ProtocolError {
    error(ErrorCode::BadRequest, "not a character's id")
}

/// `answer` as a method's result.
fn result(answer: &impl Serialize) -> Answer {
    serde_json::to_value(answer).map_err(|reason| error(ErrorCode::Internal, reason.to_string()))
}
