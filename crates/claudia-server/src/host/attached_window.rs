//! What a window asks of its document host beside its edits and its text (Taiga #1042): the version now, its
//! selection and caret, its events without waiting and why it was let go; and the channels a window is attached with.

use claudia_composes::ExchangeText;
use claudia_core::replication::VersionVector;
use claudia_core::storage::PeopleRecordId;
use claudia_exchange::PageSetup;
use tokio::sync::{mpsc, oneshot};

use super::{
    Attached, AttachedWindow, EditRefusal, HistoryLine, Invitee, KnownBranches, ListedPerson, MadeInvitation,
    RequestToken, ShownDocument, WINDOW_EVENTS, WindowCharId, WindowEvent, WindowGone, WindowId, WindowRequest,
};
use crate::Error;
use crate::program::DocumentId;

/// The document host's ends of a window's channels: its events, and why it was let go.
#[derive(Debug)]
pub(crate) struct WindowChannels {
    events: mpsc::Sender<WindowEvent>,
    gone: oneshot::Sender<WindowGone>,
}

/// The window's ends of the same channels.
pub(crate) type WindowEnds = (mpsc::Receiver<WindowEvent>, oneshot::Receiver<WindowGone>);

/// A window's channels: its events, bounded (D3092), and why it was let go.
pub(crate) fn window_channels() -> (WindowChannels, WindowEnds) {
    let (events, receiver) = mpsc::channel(WINDOW_EVENTS);
    let (gone, why) = oneshot::channel();
    (WindowChannels { events, gone }, (receiver, why))
}

impl WindowChannels {
    /// Sends `event` without waiting; `Err` when the window's channel is full, as it fell behind, or closed, as the
    /// window is gone: either way the document host lets it go (D3081).
    pub(super) fn send(&self, event: WindowEvent) -> Result<(), ()> {
        self.events.try_send(event).map_err(drop)
    }

    /// Tells the window why it is let go, before its channel of events closes; a window gone is told nothing.
    pub(super) fn let_go(self, why: WindowGone) {
        let _ = self.gone.send(why);
    }
}

impl AttachedWindow {
    /// The branches the window lists (protocol 4's `branches`, Taiga #1063); `None` when the document host has ended.
    /// Sent at once, the answer borrowing nothing.
    pub fn branches(&self) -> impl Future<Output = Option<KnownBranches>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let window = self.window;
        let _ = self.requests.send(WindowRequest::Branches { window, answer });
        async move { answered.await.ok() }
    }

    /// The text the window shows now, for an export, its live session going on; `None` when the document host has ended.
    /// Sent at once, the answer borrowing nothing: what is typed after is not in it.
    pub fn text_to_export(&self) -> impl Future<Output = Option<ExchangeText>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let window = self.window;
        let _ = self.requests.send(WindowRequest::TextToExport { window, answer });
        async move { answered.await.ok() }
    }

    /// The page of the document (protocol 4's `page`); `None` when the document host has ended. Sent at once, the answer
    /// borrowing nothing.
    pub fn page(&self) -> impl Future<Output = Option<PageSetup>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let window = self.window;
        let _ = self.requests.send(WindowRequest::Page { window, answer });
        async move { answered.await.ok() }
    }

    /// Makes `page` the page of the document (protocol 4's `set_page`) for the window's request `token`. Sent at once, the
    /// answer borrowing nothing; the events it causes come first.
    ///
    /// # Errors
    ///
    /// Why it was refused; [`EditRefusal::DocumentClosing`] when the document host has ended.
    pub fn set_page(
        &self,
        token: RequestToken,
        page: PageSetup,
    ) -> impl Future<Output = Result<(), EditRefusal>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let window = self.window;
        let _ = self.requests.send(WindowRequest::SetPage {
            window,
            token,
            page,
            answer,
        });
        async move { answered.await.unwrap_or(Err(EditRefusal::DocumentClosing)) }
    }

    /// The document as the window shows it (protocol 4's `snapshot`), its live session going on; `None` when the document
    /// host has ended. Sent at once, the answer borrowing nothing.
    pub fn shown_document(&self) -> impl Future<Output = Option<ShownDocument>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let window = self.window;
        let _ = self.requests.send(WindowRequest::ShownDocument { window, answer });
        async move { answered.await.ok() }
    }

    /// The users of the document, the first owner before the others, then who is invited (protocol 4's `roster`); `None` when the
    /// document host has ended. Sent at once, the answer borrowing nothing.
    pub fn listed_people(&self) -> impl Future<Output = Option<Vec<ListedPerson>>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let window = self.window;
        let _ = self.requests.send(WindowRequest::ListedPeople { window, answer });
        async move { answered.await.ok() }
    }

    /// The window's way to invite somebody.
    #[must_use]
    pub fn people_requests(&self) -> PeopleRequests {
        PeopleRequests {
            window: self.window,
            document: self.document,
            requests: self.requests.clone(),
        }
    }

    /// The newest `limit` lines of the history, oldest first (protocol 4's `log`, D3119); `None` when the document host
    /// has ended. Sent at once, the answer borrowing nothing.
    pub fn history_lines(&self, limit: usize) -> impl Future<Output = Option<Vec<HistoryLine>>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let window = self.window;
        let _ = self
            .requests
            .send(WindowRequest::HistoryLines { window, limit, answer });
        async move { answered.await.ok() }
    }

    /// What the replica has now; `None` when the document host has ended. Sent at once, the answer borrowing nothing.
    pub fn version_vector_now(&self) -> impl Future<Output = Option<VersionVector>> + Send + use<> {
        let (answer, answered) = oneshot::channel();
        let window = self.window;
        let _ = self.requests.send(WindowRequest::VersionVectorNow { window, answer });
        async move { answered.await.ok() }
    }

    /// Tells the document host the window's selection, from one character to another, or none. Nothing is answered;
    /// a document host that has ended is told nothing.
    pub fn select(&self, selection: Option<(WindowCharId, WindowCharId)>) {
        let _ = self.requests.send(WindowRequest::Select {
            window: self.window,
            selection,
        });
    }

    /// Why the document host let the window go, once its events have ended: what it was told, or that the document
    /// host ended without saying, as after a panic.
    pub async fn why_gone(&mut self) -> WindowGone {
        (&mut self.gone).await.unwrap_or(WindowGone::HostEnded)
    }

    /// The next event if one is waiting, without waiting for one: the events an answer came after are all waiting by
    /// the time the answer comes (D3005).
    pub fn event_now(&mut self) -> Option<WindowEvent> {
        self.events.try_recv().ok()
    }

    /// Tells the document host that the window's caret is right after `at`, or at the head of the text (protocol 4's
    /// `look`). Nothing is answered; a document host that has ended is told nothing.
    pub fn look(&self, at: Option<WindowCharId>) {
        let _ = self.requests.send(WindowRequest::Look {
            window: self.window,
            at,
        });
    }
}

/// A window's way to ask its document host about who is invited. It borrows nothing of the window, which reads its events while
/// a code is made.
#[derive(Debug, Clone)]
pub struct PeopleRequests {
    window: WindowId,
    document: DocumentId,
    requests: mpsc::UnboundedSender<WindowRequest>,
}

impl PeopleRequests {
    pub(crate) fn document(&self) -> DocumentId {
        self.document
    }

    /// Whether `invitee` can be invited now: see [`DocumentHost::may_invite`](super::DocumentHost::may_invite).
    pub(crate) async fn may_invite(&self, invitee: Invitee) -> Result<(String, PeopleRecordId), Error> {
        let window = self.window;
        self.ask(|answer| WindowRequest::MayInvite {
            window,
            invitee,
            answer,
        })
        .await
    }

    /// Invites `invitee` with what was `made` for them: see [`DocumentHost::invite`](super::DocumentHost::invite).
    pub(crate) async fn invite(&self, invitee: Invitee, made: MadeInvitation) -> Result<(), Error> {
        let window = self.window;
        self.ask(|answer| WindowRequest::Invite {
            window,
            invitee,
            made,
            answer,
        })
        .await
    }

    async fn ask<T>(
        &self,
        request: impl FnOnce(oneshot::Sender<Result<T, Error>>) -> WindowRequest,
    ) -> Result<T, Error> {
        let (answer, answered) = oneshot::channel();
        // A document host that has ended has dropped the request, and with it the answer's sender.
        let _ = self.requests.send(request(answer));
        answered.await.unwrap_or(Err(Error::DocumentHostEnded))
    }
}

/// The window's side of an attachment to the document `document`, made when its answer comes.
pub(crate) fn attached_window(
    attached: Attached,
    document: DocumentId,
    (events, gone): WindowEnds,
    requests: mpsc::UnboundedSender<WindowRequest>,
) -> AttachedWindow {
    AttachedWindow {
        window: attached.window,
        document,
        version_vector: attached.version_vector,
        author_name: attached.welcome.author_name.as_str().into(),
        welcome: attached.welcome,
        events,
        gone,
        requests,
    }
}
