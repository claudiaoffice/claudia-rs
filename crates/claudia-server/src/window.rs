//! The windows (D3080): one task per browser window, at `/api/docs/{id}/ws`, which speaks protocol 4 to it. The task
//! reads the `hello`, attaches the window to the document's host, answers with the welcome, then serves the window's
//! requests and turns its document host's events into protocol 4's events and close codes (Taiga #1042). It reaches the
//! document host only through `AttachedWindow`'s channels (D3081); the document host knows nothing of protocol 4.

mod close;
mod dispatch;
mod exporting;
mod frames;
mod handshake;
mod history_to_protocol;
pub(crate) mod host_to_protocol;
mod methods;
mod page_methods;
mod people_methods;
mod welcome;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use claudia_core::storage::Store;
use claudia_document_file::JsonLinesStore;
use claudia_protocol::errors::ErrorCode;
use tokio::sync::watch;

use crate::documents::{DocumentToCreate, Documents};
use crate::exports::Exports;
use crate::host::AttachedWindow;
use crate::imports::Imports;
use crate::program::DocumentId;
use close::Close;
use exporting::WindowExport;
use handshake::HelloRefused;

/// How long a window may take to send its hello.
const HELLO_WAIT: Duration = Duration::from_secs(5);

/// How long sending one frame to a window may take: a window that reads nothing for that long is taken for gone, so
/// that it holds up neither its task nor the program's stop.
const SEND_WAIT: Duration = Duration::from_secs(5);

/// How long closing a window's `WebSocket` may take, its close sent and the window's answer read.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// The largest frame a window may send, as protocol 3 allowed (its `limits`).
const MAX_FRAME: usize = 16 * 1024 * 1024;

/// What every window task needs: the documents, and whether the program stops.
#[derive(Debug)]
pub(crate) struct Windows<S = JsonLinesStore> {
    documents: Arc<Documents<S>>,
    stopping: watch::Receiver<bool>,
    /// The files read that a hello can make a document of.
    imports: Arc<Imports>,
    /// The files made for windows, which they fetch.
    exports: Arc<Exports>,
    /// How long a window may take to send its hello.
    hello_wait: Duration,
}

impl<S: Store + Send + 'static> Windows<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The windows on `documents`, which close when `stopping` is set or its sender is gone.
    pub(crate) fn new(documents: Arc<Documents<S>>, stopping: watch::Receiver<bool>) -> Self {
        Self {
            documents,
            stopping,
            imports: Arc::default(),
            exports: Arc::default(),
            hello_wait: HELLO_WAIT,
        }
    }

    /// Set as the program stops.
    pub(crate) fn stopping(&self) -> watch::Receiver<bool> {
        self.stopping.clone()
    }

    /// The files read that a hello can make a document of (D3254).
    pub(crate) fn imports(&self) -> Arc<Imports> {
        Arc::clone(&self.imports)
    }

    /// The files made for windows (D3256).
    pub(crate) fn exports(&self) -> Arc<Exports> {
        Arc::clone(&self.exports)
    }

    /// These windows, exporting with `exports`, as for tests.
    #[cfg(test)]
    pub(crate) fn with_exports(mut self, exports: Exports) -> Self {
        self.exports = Arc::new(exports);
        self
    }

    /// These windows, given `wait` to send their hello, as for tests.
    #[cfg(test)]
    fn with_hello_wait(mut self, wait: Duration) -> Self {
        self.hello_wait = wait;
        self
    }

    /// Takes the `WebSocket` of a window on the document `id`, and serves it in a task of its own.
    pub(crate) fn open(self, upgrade: WebSocketUpgrade, id: String) -> Response {
        upgrade
            .max_message_size(MAX_FRAME)
            .on_upgrade(move |socket| self.serve(socket, id))
    }

    /// Serves one window: its hello, then its requests and its events, until either side closes or the program stops.
    /// The window is detached when this returns.
    async fn serve(self, mut socket: WebSocket, id: String) {
        let mut stopping = self.stopping.clone();
        let opened = tokio::select! {
            biased;
            () = stopped(&mut stopping) => Err(NotOpened::Stopping),
            opened = self.hello(&mut socket, &id) => opened,
        };
        let mut window = match opened {
            Ok(window) => window,
            // As the program stops, the close alone: a refusal would tell the web not to come back.
            Err(
                NotOpened::Stopping
                | NotOpened::Refused(HelloRefused {
                    close: Close::GoingAway,
                    ..
                }),
            ) => {
                closing(&mut socket, Close::GoingAway).await;
                return;
            }
            Err(NotOpened::Refused(HelloRefused { id, refused, close })) => {
                let _ = send(&mut socket, frames::refusal(id.as_ref(), &refused)).await;
                closing(&mut socket, close).await;
                return;
            }
            // Nobody is left to tell.
            Err(NotOpened::Gone) => return,
        };
        let close = self.attached(&mut socket, &mut window, &mut stopping).await;
        drop(window);
        match close {
            Some(close) => closing(&mut socket, close).await,
            // The window closed: reading on sends the reply to its close, and ends once that is done.
            None => {
                let _ =
                    tokio::time::timeout(CLOSE_WAIT, async { while let Some(Ok(_)) = socket.recv().await {} }).await;
            }
        }
    }

    /// Serves `window`, welcomed, until it closes, the program stops or its document host lets it go: the close to
    /// send then, or none when the window is gone.
    async fn attached(
        &self,
        socket: &mut WebSocket,
        window: &mut AttachedWindow,
        stopping: &mut watch::Receiver<bool>,
    ) -> Option<Close> {
        let mut export = WindowExport::new(self.exports());
        loop {
            let served = tokio::select! {
                biased;
                () = stopped(stopping) => return Some(Close::GoingAway),
                event = window.next_event() => match event {
                    Some(event) => dispatch::event(socket, &window.author_name(), event).await,
                    None => return Some(Close::of(window.why_gone().await)),
                },
                answered = export.next() => dispatch::answered(socket, answered).await,
                message = socket.recv() => dispatch::message(socket, window, &mut export, &self.documents, message).await,
            };
            if served.is_err() {
                return None;
            }
        }
    }

    /// Waits for the hello, then opens its document as the user it names: creates one for `create`, else opens the document `id`,
    /// which is parsed here only, so that a URL that names no document in its one form, capitals included, is refused
    /// (D3110, D3114). Answers with the welcome.
    async fn hello(&self, socket: &mut WebSocket, id: &str) -> Result<AttachedWindow, NotOpened> {
        let refused = |close: Close, message: &str| {
            NotOpened::Refused(HelloRefused {
                id: None,
                refused: dispatch::error(ErrorCode::BadRequest, message),
                close,
            })
        };
        // One deadline for the hello, so that pings do not put it off.
        let deadline = tokio::time::Instant::now() + self.hello_wait;
        let frame = loop {
            match tokio::time::timeout_at(deadline, socket.recv()).await {
                Err(_) => return Err(refused(Close::HelloLate, Close::HelloLate.reason())),
                Ok(Some(Ok(Message::Text(frame)))) => break frame,
                Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => {}
                Ok(Some(Ok(Message::Binary(_)))) => {
                    return Err(refused(Close::BadHello, "protocol 4 sends text frames only"));
                }
                Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) => return Err(NotOpened::Gone),
            }
        };
        let (request, hello) = handshake::read(frame.as_str()).map_err(NotOpened::Refused)?;
        let created = hello.create == Some(true);
        let attached = if created {
            let wanted = handshake::document_to_create(&request, &hello).map_err(NotOpened::Refused)?;
            match &hello.import {
                Some(import) => {
                    let make = async |start| self.documents.create(DocumentToCreate { start, ..wanted }).await;
                    self.imports.held.make(import, make).await
                }
                None => self.documents.create(wanted).await,
            }
        } else {
            match id.parse::<DocumentId>() {
                Ok(id) => match &hello.one_time_code {
                    Some(code) => {
                        let (name, password) = (&hello.user.0, &hello.password);
                        self.documents.open_with_code(id, name, code, password).await
                    }
                    None => self.documents.open_as(id, &hello.user.0, &hello.password).await,
                },
                Err(not_a_document_id) => Err(not_a_document_id),
            }
        };
        let window = attached.map_err(|error| NotOpened::Refused(handshake::not_opened(request.clone(), &error)))?;
        let welcome = welcome::welcome(&window, hello.locale, created);
        // A window gone before its welcome is detached as this returns.
        let _ = send(socket, frames::answer(&request, &welcome)).await;
        // Protocol 4's welcome has no place for them: what the window is shown of the others follows it (D3107).
        for event in welcome::presence_events(&window) {
            let _ = dispatch::event(socket, &window.author_name(), event).await;
        }
        Ok(window)
    }
}

impl<S> Clone for Windows<S> {
    fn clone(&self) -> Self {
        Self {
            documents: Arc::clone(&self.documents),
            stopping: self.stopping.clone(),
            imports: Arc::clone(&self.imports),
            exports: Arc::clone(&self.exports),
            hello_wait: self.hello_wait,
        }
    }
}

/// Why a window was not welcomed.
#[derive(Debug)]
enum NotOpened {
    /// The program stops.
    Stopping,
    /// The window closed, or its `WebSocket` failed, before its hello.
    Gone,
    /// Its hello was refused, or none came in time.
    Refused(HelloRefused),
}

/// Completes once `stopping` is set, or its sender is gone: the program stops.
async fn stopped(stopping: &mut watch::Receiver<bool>) {
    // The guard it returns is dropped here, so that it is held across no await (it is not `Send`).
    let _ = stopping.wait_for(|stopping| *stopping).await;
}

/// Sends the text frame `frame` to the window, within [`SEND_WAIT`]; `Err` when the window is gone or reads nothing.
async fn send(socket: &mut WebSocket, frame: String) -> Result<(), dispatch::Gone> {
    match tokio::time::timeout(SEND_WAIT, socket.send(Message::Text(frame.into()))).await {
        Ok(Ok(())) => Ok(()),
        Ok(Err(_)) | Err(_) => Err(dispatch::Gone),
    }
}

/// Closes `socket` with `close`, and reads on until the window answers the close, within [`CLOSE_WAIT`]: a socket
/// dropped before its close is answered may be reset (Windows does), and the window then sees 1006, not `close`. A
/// window gone, or that reads nothing, is not told.
async fn closing(socket: &mut WebSocket, close: Close) {
    let frame = CloseFrame {
        code: close.code(),
        reason: close.reason().into(),
    };
    let closed = async {
        if socket.send(Message::Close(Some(frame))).await.is_ok() {
            while let Some(Ok(message)) = socket.recv().await {
                if matches!(message, Message::Close(_)) {
                    break;
                }
            }
        }
    };
    let _ = tokio::time::timeout(CLOSE_WAIT, closed).await;
}

#[cfg(test)]
mod tests;
