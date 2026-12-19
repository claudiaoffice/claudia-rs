//! The windows (D3080): one task per browser window, at `/api/docs/{id}/ws`, which speaks protocol 4 to it. The task
//! reads the `hello`, attaches the window to the document's host, answers with the welcome, then serves the window's
//! requests and turns its document host's events into protocol 4's events and close codes (Taiga #1042). It reaches the
//! document host only through `AttachedWindow`'s channels (D3081); the document host knows nothing of protocol 4.

mod close;
mod dispatch;
mod frames;
mod handshake;
pub(crate) mod host_to_protocol;
mod methods;
mod welcome;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use claudia_core::storage::Store;
use claudia_document_file::JsonLinesStore;
use claudia_protocol::errors::ErrorCode;
use claudia_protocol::handshake::Hello;
use tokio::sync::watch;

use crate::documents::Documents;
use crate::host::AttachedWindow;
use close::Close;
use handshake::HelloRefused;

/// How long a window may take to send its hello.
const HELLO_WAIT: Duration = Duration::from_secs(5);

/// The largest frame a window may send, as protocol 3 allowed (its `limits`).
const MAX_FRAME: usize = 16 * 1024 * 1024;

/// What every window task needs: the documents, the author's name, and whether the program stops.
#[derive(Debug)]
pub(crate) struct Windows<S = JsonLinesStore> {
    documents: Arc<Documents<S>>,
    author_name: Arc<str>,
    stopping: watch::Receiver<bool>,
}

impl<S: Store + Send + 'static> Windows<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The windows on `documents`, of the author named `author_name`, which close when `stopping` is set or its
    /// sender is gone.
    pub(crate) fn new(documents: Arc<Documents<S>>, author_name: &str, stopping: watch::Receiver<bool>) -> Self {
        Self {
            documents,
            author_name: author_name.into(),
            stopping,
        }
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
                let _ = socket.send(text(frames::refusal(id.as_ref(), &refused))).await;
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
            None => while let Some(Ok(_)) = socket.recv().await {},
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
        loop {
            let served = tokio::select! {
                biased;
                () = stopped(stopping) => return Some(Close::GoingAway),
                event = window.next_event() => match event {
                    Some(event) => dispatch::event(socket, event).await,
                    None => return Some(self.gone(window).await),
                },
                message = socket.recv() => dispatch::message(socket, window, message).await,
            };
            if served.is_err() {
                return None;
            }
        }
    }

    /// Waits for the hello, then opens its document: creates one for `create`, else attaches to the document `id`.
    /// Answers with the welcome.
    async fn hello(&self, socket: &mut WebSocket, id: &str) -> Result<AttachedWindow, NotOpened> {
        let refused = |close: Close, message: &str| {
            NotOpened::Refused(HelloRefused {
                id: None,
                refused: dispatch::error(ErrorCode::BadRequest, message),
                close,
            })
        };
        // One deadline for the hello, so that pings do not put it off.
        let deadline = tokio::time::Instant::now() + HELLO_WAIT;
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
        let Hello { create, locale, .. } = hello;
        let created = create == Some(true);
        let attached = if created {
            self.documents.create().await
        } else {
            self.documents.attach_window(id).await
        };
        let window = attached.map_err(|error| NotOpened::Refused(handshake::not_opened(request.clone(), &error)))?;
        let welcome = welcome::welcome(&window, &self.author_name, locale, created);
        // A window gone before its welcome is detached as this returns.
        let _ = socket.send(text(frames::answer(&request, &welcome))).await;
        Ok(window)
    }

    /// Why the document host let `window` go, as the close that says so.
    async fn gone(&self, window: &AttachedWindow) -> Close {
        Close::of(self.documents.why_window_gone(&window.document().to_string()).await)
    }
}

impl<S> Clone for Windows<S> {
    fn clone(&self) -> Self {
        Self {
            documents: Arc::clone(&self.documents),
            author_name: Arc::clone(&self.author_name),
            stopping: self.stopping.clone(),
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

/// A text frame of `frame`.
fn text(frame: String) -> Message {
    Message::Text(frame.into())
}

/// Closes `socket` with `close`; a window already gone is not told.
async fn closing(socket: &mut WebSocket, close: Close) {
    let frame = CloseFrame {
        code: close.code(),
        reason: close.reason().into(),
    };
    let _ = socket.send(Message::Close(Some(frame))).await;
}

#[cfg(test)]
mod tests;
