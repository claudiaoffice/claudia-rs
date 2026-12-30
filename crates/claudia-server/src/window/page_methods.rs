//! The page in protocol 4 (E18.10): `page`, `set_page` and the `page` event.

use axum::extract::ws::WebSocket;
use claudia_exchange::{PageMargins, PageOrientation, PageRefusal, PageSetup};
use claudia_protocol::command_event::RequestId;
use claudia_protocol::composes::{self as wire, Done, Orientation};
use claudia_protocol::errors::{ErrorCode, ProtocolError};
use claudia_protocol::text_events::PageEvent;
use claudia_protocol::text_methods::SetPage;
use serde_json::Value;

use super::dispatch::{Gone, awaiting, error};
use super::host_to_protocol;
use super::methods::{Answer, parameters, result, version_now};
use crate::host::AttachedWindow;

/// `page`: the document's page. What anybody types goes on.
pub(super) async fn page(socket: &mut WebSocket, window: &mut AttachedWindow) -> Result<Answer, Gone> {
    let page = window.page();
    Ok(match awaiting(socket, window, page).await? {
        Some(page) => result(&page_setup(&page)),
        None => Err(error(ErrorCode::Restarted, "the document closed; connect again")),
    })
}

/// `set_page`: the page for everybody on the document, answered once stored, after its events. One that can't be printed is
/// refused before anything happens.
pub(super) async fn set_page(
    socket: &mut WebSocket,
    window: &mut AttachedWindow,
    id: &RequestId,
    params: Value,
) -> Result<Answer, Gone> {
    let page = match parameters(params).and_then(|SetPage { setup }| page_of(&setup)) {
        Ok(page) => page,
        Err(refused) => return Ok(Err(refused)),
    };
    let done = window.set_page(host_to_protocol::request_token(id), page);
    if let Err(refusal) = awaiting(socket, window, done).await? {
        return Ok(Err(host_to_protocol::protocol_error(&refusal, &window.author_name())));
    }
    let version = version_now(socket, window).await?;
    Ok(result(&Done {
        version,
        waiting: false,
    }))
}

/// The page as protocol 4 has it.
pub(super) fn page_setup(page: &PageSetup) -> wire::PageSetup {
    let PageMargins {
        top,
        right,
        bottom,
        left,
    } = page.margins();
    wire::PageSetup {
        width: page.short_side(),
        height: page.long_side(),
        orientation: match page.orientation() {
            PageOrientation::Portrait => Orientation::Portrait,
            PageOrientation::Landscape => Orientation::Landscape,
        },
        margins: (top, right, bottom, left),
        page_numbers: page.has_page_numbers(),
    }
}

/// `WindowEvent::Page` as protocol 4's `page`.
pub(super) fn page_event(page: &PageSetup) -> PageEvent {
    PageEvent {
        setup: page_setup(page),
    }
}

/// The page a window asks for.
fn page_of(setup: &wire::PageSetup) -> Result<PageSetup, ProtocolError> {
    let orientation = match setup.orientation {
        Orientation::Portrait => PageOrientation::Portrait,
        Orientation::Landscape => PageOrientation::Landscape,
    };
    let (top, right, bottom, left) = setup.margins;
    let margins = PageMargins {
        top,
        right,
        bottom,
        left,
    };
    PageSetup::new(setup.width, setup.height, orientation, margins, setup.page_numbers).map_err(|refusal| {
        let code = match refusal {
            PageRefusal::PaperSize => ErrorCode::PaperSize,
            PageRefusal::NoRoom => ErrorCode::NoRoom,
        };
        error(code, refusal.to_string())
    })
}
