//! From a document to its document host (D3081): every document of the working folder has one from the program's start
//! to its stop (D3091), started again when a window attaches after a panic, and never two for one store. Each
//! document's program run id is drawn here too (D3161).

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use claudia_core::storage::{KeptPeople, SealedStep, Store};
use claudia_document_file::{FileAt, FileState, JsonLinesStore};
use tokio::sync::{mpsc, oneshot, watch};

use crate::Error;
use crate::host::{
    self, Acknowledgement, AttachedWindow, CONNECTION_EVENTS, CONNECTION_REQUESTS, CatchUpPart, ConnectionEvent,
    ConnectionKey, ConnectionRequest, DocumentOverview, FIRST_REPLICA_WITHIN, Have, HostEnd, HostOutput, HostRequests,
    LockEntries, MainFingerprint, PRESENCE_REQUESTS, PeerPlace, PeopleBytes, PeopleHave, PresenceOutbox,
    PresenceRequest, SlotHolder, StepRefusal, WallClock, WindowRequest,
};
use crate::program::{DataFolder, DocumentFolder, DocumentId, random};
use crate::sign_in::SignIns;

mod creating;
mod first_replica;
mod following_files;
mod several_files;

pub use creating::DocumentToCreate;
use creating::{HostOpening, HostStart};
use first_replica::NotHere;
use several_files::FilesRead;
pub use several_files::{ChoiceRefusal, DocumentFile};

/// The random number drawn for a document once per run of the program, and kept nowhere: a connection's hello carries
/// it (D3161).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProgramRunId(u64);

impl ProgramRunId {
    /// Its 8 bytes, the most significant first, for the hello.
    #[must_use]
    pub fn to_bytes(self) -> [u8; 8] {
        self.0.to_be_bytes()
    }
}

/// How a document host opens its store, from the document's folder.
pub type OpenStore<S> = fn(&DocumentFolder) -> Result<S, Error>;

/// The open documents of the working folder, each served by its document host.
#[derive(Debug)]
pub struct Documents<S = JsonLinesStore> {
    data: Arc<DataFolder>,
    open_store: OpenStore<S>,
    /// How a store says how its document's file stands (D3225): always as it was for stores that keep none.
    file_state: fn(&S) -> FileState,
    /// What a store sees at a path where its document's file may be (D3230); `None` when it cannot be told.
    file_at: fn(&S, &Path) -> Option<FileAt>,
    /// Every document opened or asked for in this run.
    known: Mutex<HashMap<DocumentId, KnownDocument>>,
    /// Set when the program stops: every document host closes (D3091).
    stopping: watch::Sender<bool>,
    /// Where new documents' ids come from, and when they are created (Taiga #1046).
    creating: creating::Sources,
    /// Who is told each document opened in this run (Taiga #1132). Locked only while `known` is, so that no document
    /// is told twice or missed.
    opened: Mutex<Vec<mpsc::UnboundedSender<DocumentId>>>,
    /// Told at each document host started, for a dialler that waits for its document to be open again (D3225).
    starts: watch::Sender<()>,
    /// Held while the working folder is looked at and its documents follow it, one look at a time.
    looking: tokio::sync::Mutex<()>,
    /// What was read from the files of documents with several (D3229).
    files_read: Arc<FilesRead>,
    /// The wall clock the document hosts tell their cores the time from, and new documents are created at (D3185).
    clock: WallClock,
    /// How long a window of a first replica waits for its welcome (Taiga #1062); `None` when a window's hello for a
    /// document not here is refused at once, as when no other device is dialled.
    first_replicas: Option<Duration>,
    /// Who is signed in to which document, until the program stops (D3188).
    pub(crate) sign_ins: SignIns,
}

/// What this program keeps of one document while it runs.
#[derive(Debug, Default)]
struct KnownDocument {
    /// Its program run id, once drawn: never drawn again in this run, also when its document host starts again.
    program_run: Option<ProgramRunId>,
    /// Its document host, the last one started.
    host: Option<StartedHost>,
}

/// A document host started, and the ends of its channels the others use.
#[derive(Debug)]
struct StartedHost {
    windows: mpsc::UnboundedSender<WindowRequest>,
    connections: mpsc::Sender<ConnectionRequest>,
    presence: mpsc::Sender<PresenceRequest>,
    /// Whether it runs; once it has ended, its store is closed, after a panic too.
    state: watch::Receiver<HostState>,
}

impl StartedHost {
    fn state(&self) -> HostState {
        self.state.borrow().clone()
    }
}

/// Where a document host started stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum HostState {
    /// It runs.
    Running,
    /// It has ended, as after a panic: a window that attaches starts a new one.
    Ended,
    /// The document could not be opened, for the reason given: it stays refused until the program restarts (D3093).
    OpenFailed(Arc<str>),
    /// A write to its store failed: the document stays closed until the program restarts (D3093).
    StoreFailed,
    /// Somebody else changed, moved or took away its file: it is opened again from what is there, if anything (D3225).
    FileChanged,
}

impl HostState {
    /// Why the document is refused, in this state.
    fn refusal(&self) -> Option<Error> {
        match self {
            Self::Running | Self::Ended | Self::FileChanged => None,
            Self::OpenFailed(reason) => Some(Error::Document(reason.to_string().into())),
            Self::StoreFailed => Some(Error::StoreFailed),
        }
    }
}

/// What `work` gives, on a thread for blocking work: a long file is read, or a slow folder changed.
pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    match tokio::task::spawn_blocking(work).await {
        Ok(done) => done,
        Err(error) => std::panic::resume_unwind(error.into_panic()),
    }
}

/// Completes once the document host `state` watches has ended, with how it ended.
async fn wait_for_the_end(mut state: watch::Receiver<HostState>) -> HostState {
    match state.wait_for(|state| *state != HostState::Running).await {
        Ok(ended) => ended.clone(),
        // The watcher is gone, which means the document host has ended too.
        Err(_) => HostState::Ended,
    }
}

impl Documents {
    /// The documents of `data`, each kept in one file of JSON Lines (D3087).
    #[must_use]
    pub fn new(data: DataFolder) -> Self {
        let mut documents = Self::with_stores(data, |folder| {
            JsonLinesStore::open(folder.file(), folder.session()).map_err(|error| Error::Document(Box::new(error)))
        });
        documents.file_state = JsonLinesStore::file_state;
        documents.file_at = |store, path| store.file_at(path).ok();
        documents
    }
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The documents of `data`, whose stores `open_store` opens, such as stores in memory for tests.
    #[must_use]
    pub fn with_stores(data: DataFolder, open_store: OpenStore<S>) -> Self {
        Self {
            data: Arc::new(data),
            open_store,
            file_state: |_| FileState::AsItWas,
            file_at: |_, _| None,
            known: Mutex::new(HashMap::new()),
            stopping: watch::Sender::new(false),
            creating: creating::Sources::default(),
            opened: Mutex::new(Vec::new()),
            starts: watch::Sender::new(()),
            looking: tokio::sync::Mutex::new(()),
            files_read: Arc::default(),
            first_replicas: None,
            sign_ins: SignIns::default(),
            clock: WallClock::SYSTEM,
        }
    }

    /// These documents, their hosts on `clock`: the system's clock set off, for the end-to-end tests of skewed clocks
    /// (D3185, Taiga #1064).
    #[must_use]
    pub fn with_wall_clock(mut self, clock: WallClock) -> Self {
        self.clock = clock;
        self
    }

    /// The data folder, locked for this program.
    #[must_use]
    pub fn data(&self) -> &DataFolder {
        &self.data
    }

    /// Opens every document of the working folder, once what creates that did not finish left is removed (D3224), each in a document host of its own that stays open until
    /// [`stop`](Self::stop), with or without windows (D3091). A document that cannot be opened is logged, and refused,
    /// with the reason, to every window until the program restarts (D3093).
    ///
    /// # Errors
    ///
    /// When the working folder or the folder of the documents' folders cannot be read.
    pub fn open_all(&self) -> Result<(), Error> {
        self.data.sweep()?;
        for id in self.data.document_ids()? {
            // Fails only for a document refused in this run, which stays refused (D3093).
            let _ = self.windows_channel(id, NotHere::Refuse);
        }
        Ok(())
    }

    /// Stops every document host, and completes once each has closed its replica and store, cleanly if it can
    /// (D3090, D3091). Their windows' channels close.
    pub async fn stop(&self) {
        // Under the lock, so that no document host starts after the flag without being waited for.
        let hosts: Vec<_> = {
            let documents = self.documents();
            self.stopping.send_replace(true);
            documents
                .values()
                .filter_map(|document| document.host.as_ref())
                .map(|host| host.state.clone())
                .collect()
        };
        for ended in hosts {
            wait_for_the_end(ended).await;
        }
    }

    /// Attaches a window of `user` to the document `id`, starting its document host if it has none, as after a panic: the
    /// window is told what is there and is sent what comes next. A document host that ended before it answered is started
    /// again only if `may_start_again`.
    ///
    /// # Errors
    ///
    /// As [`open_as`](Self::open_as).
    pub(crate) async fn attach(
        &self,
        id: DocumentId,
        user: SlotHolder,
        may_start_again: bool,
    ) -> Result<AttachedWindow, Error> {
        let asked = self.ask(id, may_start_again, |answer| {
            let (channels, ends) = host::window_channels();
            (WindowRequest::Attach { user, channels, answer }, ends)
        });
        let (attached, ends, windows) = asked.await?;
        Ok(host::attached_window(attached, id, ends, windows))
    }

    /// The people records and key slots of the document `id`, for who wants to sign in; its document host is started if it has
    /// none.
    ///
    /// # Errors
    ///
    /// As [`open_as`](Self::open_as).
    pub(crate) async fn kept_people(&self, id: DocumentId) -> Result<KeptPeople, Error> {
        let asked = self.ask(id, true, |answer| (WindowRequest::People { answer }, ()));
        Ok(asked.await?.0)
    }

    /// Asks the document host of `id` what `request` makes, and returns its answer, what `request` kept beside it, and the
    /// windows' channel. A document host that ended before it answered is started again only if `may_start_again`.
    async fn ask<T, K>(
        &self,
        id: DocumentId,
        may_start_again: bool,
        request: impl Fn(oneshot::Sender<Result<T, Error>>) -> (WindowRequest, K),
    ) -> Result<(T, K, mpsc::UnboundedSender<WindowRequest>), Error> {
        let mut started_again = !may_start_again;
        loop {
            let not_here = if self.first_replicas.is_some() {
                NotHere::FirstReplica
            } else {
                NotHere::Refuse
            };
            if matches!(not_here, NotHere::FirstReplica) {
                self.look_before_fetching(id).await?;
            }
            let (windows, ended) = self.windows_channel(id, not_here)?;
            let (answer, answered) = oneshot::channel();
            let (request, kept) = request(answer);
            if windows.send(request).is_ok()
                && let Ok(answer) = answered.await
            {
                return Ok((answer?, kept, windows));
            }
            // The document host ended before it answered: once it has, say why the document is refused, or start a
            // new one, once only, so that a document host that panics as it opens is not started again and again.
            let state = wait_for_the_end(ended).await;
            if let Some(refusal) = state.refusal() {
                return Err(refusal);
            }
            // Ended by the stop, which serves no request it has not yet begun.
            if *self.stopping.borrow() {
                return Err(Error::Stopping);
            }
            if started_again {
                return Err(Error::DocumentHostEnded);
            }
            started_again = true;
        }
    }

    /// The channel of the document host serving the document `id` for a connection to another device (Taiga
    /// #1059); `None` when none is running, or the one there has ended.
    #[must_use]
    pub fn connection(&self, id: DocumentId) -> Option<ConnectionSender> {
        let documents = self.documents();
        let running = documents.get(&id)?.host.as_ref()?;
        // The channel closes when the document host ends, however it ends, before its watcher says so.
        (!running.connections.is_closed()).then(|| ConnectionSender {
            requests: running.connections.clone(),
            presence: running.presence.clone(),
        })
    }

    /// The channel of the document host serving the document `id` for a connection that another device opened
    /// (D3161), starting the document host if none is running, as after a panic.
    ///
    /// # Errors
    ///
    /// As [`open_as`](Self::open_as), but for [`Error::DocumentHostEnded`], said when the document host
    /// ended as it was asked for.
    pub fn connect(&self, id: DocumentId) -> Result<ConnectionSender, Error> {
        self.windows_channel(id, NotHere::Refuse)?;
        self.connection(id).ok_or(Error::DocumentHostEnded)
    }

    /// The document `names` says yes to, of those in the working folder and those opened in this run, a first replica that
    /// waits for its document among them: the one another device names by a tag (D3202). Starts nothing.
    #[must_use]
    pub fn find(&self, names: impl Fn(DocumentId) -> bool) -> Option<DocumentId> {
        let opened: Vec<DocumentId> = self.documents().keys().copied().collect();
        let here = self.data.working().ids();
        here.into_iter().chain(opened).find(|&id| names(id))
    }

    /// Main's fingerprint of the document `id` (D3100), for the debug route only, which only a program started with
    /// `--debug` serves (D3101): `None` when no document host of it runs, as for an id that names no document of the
    /// working folder, or when its document could not be opened. It starts no document host, so that it makes no folder.
    /// It is served before the connections' requests, so it may not yet show a step a connection has passed: a test
    /// that waits for devices to agree reads it until they do.
    pub async fn debug_fingerprint(&self, id: DocumentId) -> Option<MainFingerprint> {
        let windows = {
            let documents = self.documents();
            let host = documents.get(&id)?.host.as_ref()?;
            (host.state() == HostState::Running).then(|| host.windows.clone())?
        };
        let (answer, answered) = oneshot::channel();
        windows.send(WindowRequest::DebugFingerprint { answer }).ok()?;
        answered.await.ok()
    }

    /// What the list of documents says of each (D3099), the one changed last first; `None` for a document that did not
    /// answer `within` that time, as one whose long file is still read, so that it holds up no other. A document that
    /// with several files, none in use or the one in use not opening, says what its files do (D3229). Any other that
    /// could not be opened, whose store failed, or that has not come from another device yet, is left out. A document
    /// host that ended, as after a panic, is started again. Names are in it: never log it (coding standards §6).
    pub async fn overviews(&self, within: Duration) -> Vec<(DocumentId, Option<DocumentOverview>)> {
        let deadline = tokio::time::Instant::now() + within;
        let ids: Vec<_> = {
            let documents = self.documents();
            let opened = documents.iter().filter(|(_, document)| document.host.is_some());
            let decided = opened.filter(|(id, _)| !self.data.working().is_undecided(**id));
            decided.map(|(&id, _)| id).collect()
        };
        // Every document is asked before the first answer is waited for.
        let mut asked = Vec::with_capacity(ids.len());
        let mut changing = Vec::new();
        let mut by_their_files = self.data.working().undecided();
        for id in ids {
            match self.ask_overview(id).await {
                Ok(answered) => asked.push((id, answered)),
                // Its file is here: it stays listed, its name to come (D3225).
                Err(Error::FileChanging) => changing.push((id, None)),
                // The person can still go on with another of its files, if it has several (D3229).
                Err(_) if self.data.working().files_of(id).len() > 1 => by_their_files.push(id),
                Err(_) => {}
            }
        }
        let mut overviews = changing;
        for (id, answered) in asked {
            match tokio::time::timeout_at(deadline, answered).await {
                Ok(Ok(overview)) => overviews.push((id, Some(overview))),
                // The question was dropped: the document could not be opened, or is not here yet.
                Ok(Err(_)) => {}
                Err(_) => overviews.push((id, None)),
            }
        }
        overviews.extend(self.overviews_of_files(by_their_files, deadline).await);
        // By id where two changed in the same second, so that the list does not jump.
        overviews.sort_by_key(|(id, overview)| (std::cmp::Reverse(overview.as_ref().map(|known| known.changed)), *id));
        overviews
    }

    /// Asks the document host of `id` for its overview, started again if it has ended; or why the document is refused.
    async fn ask_overview(&self, id: DocumentId) -> Result<oneshot::Receiver<DocumentOverview>, Error> {
        loop {
            let (windows, ended) = self.windows_channel(id, NotHere::Refuse)?;
            let (answer, answered) = oneshot::channel();
            if windows.send(WindowRequest::Overview { answer }).is_ok() {
                return Ok(answered);
            }
            // It has ended, and its watcher says so in a moment: then another is started.
            wait_for_the_end(ended).await;
        }
    }

    /// The program run id of the document `id` (D3161): drawn the first time it is asked for in this run, the same
    /// afterwards.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn program_run_id(&self, id: DocumentId) -> Result<ProgramRunId, Error> {
        let mut documents = self.documents();
        let document = documents.entry(id).or_default();
        if let Some(program_run) = document.program_run {
            return Ok(program_run);
        }
        let program_run = ProgramRunId(random::draw()?);
        document.program_run = Some(program_run);
        Ok(program_run)
    }

    /// Every document opened in this run, and from then on each one opened, as it is: found in the working folder or created
    /// (Taiga #1046). Each is told once, when its first document host starts; a document
    /// host started again after a panic is not told again (Taiga #1132).
    pub fn opened(&self) -> mpsc::UnboundedReceiver<DocumentId> {
        let documents = self.documents();
        let (tell, told) = mpsc::unbounded_channel();
        for (&id, _) in documents.iter().filter(|(_, document)| document.host.is_some()) {
            // Fails only once `told` is dropped, which it is not yet.
            let _ = tell.send(id);
        }
        self.watchers().push(tell);
        told
    }

    /// How many documents this program keeps an entry for: opened, or asked for in this run.
    #[cfg(test)]
    pub(crate) fn known(&self) -> usize {
        self.documents().len()
    }

    /// Looks at the working folder for the document `id` if it is not here, before a first replica of it is started: its file
    /// may have been put back since the last look. Not under the lock of the documents, as the folder can be slow.
    async fn look_before_fetching(&self, id: DocumentId) -> Result<(), Error> {
        let runs = |documents: &HashMap<DocumentId, KnownDocument>| {
            let host = documents.get(&id).and_then(|document| document.host.as_ref());
            host.is_some_and(|host| host.state() == HostState::Running)
        };
        if self.data.has_document(id) || runs(&self.documents()) {
            return Ok(());
        }
        let data = Arc::clone(&self.data);
        blocking(move || data.look_for(id)).await
    }

    /// The windows' channel of the document host of `id`, started if none is running and the document is in the working
    /// folder, or as `not_here` says when it is not, and what says when it has ended. Never two for one store: one is
    /// started only once the last has ended.
    fn windows_channel(
        &self,
        id: DocumentId,
        not_here: NotHere,
    ) -> Result<(mpsc::UnboundedSender<WindowRequest>, watch::Receiver<HostState>), Error> {
        let mut documents = self.documents();
        // Under the lock, so that `stop` waits for every document host started before.
        if *self.stopping.borrow() {
            return Err(Error::Stopping);
        }
        let started = documents.get(&id).and_then(|document| document.host.as_ref());
        let mut changed = false;
        if let Some(host) = started {
            match host.state() {
                HostState::Running => return Ok((host.windows.clone(), host.state.clone())),
                HostState::Ended => {}
                HostState::FileChanged => changed = true,
                // What could not be opened was another file.
                HostState::OpenFailed(_) if self.has_another_file(id) => {}
                refused => return Err(refused.refusal().unwrap_or(Error::DocumentHostEnded)),
            }
        }
        if self.data.working().is_undecided(id) {
            return Err(Error::SeveralFiles);
        }
        // Checked before anything is made: opening the folder of an id with no document would make one.
        if matches!(not_here, NotHere::FirstReplica) && !self.data.has_document(id) {
            // Fetching it would drop what is kept of it here, which fits its file.
            if self.data.working().is_coming(id) {
                return Err(Error::FileChanging);
            }
            // Asked for by a window left open, which would bring back what the person just took away.
            if self.data.working().is_just_gone(id) {
                return Err(Error::NoSuchDocument);
            }
        }
        if let Some(file) = self.data.working().file_now(id) {
            // Also while the whole working folder is away: opening it would fail, and be taken for a file that cannot be
            // opened, though it comes back as it was.
            // A document host can also find that its file changed before a look does: what is there then may be half a copy.
            let may_be_opened = file.settled && file.is_there() && (!changed || file.is_as_seen());
            if !may_be_opened {
                return Err(Error::FileChanging);
            }
            self.data.working().vouch(id, &file);
        }
        let opening = match (self.data.has_document(id), not_here) {
            (true, _) => HostStart::Opening(HostOpening::Existing {
                signed_in: self.sign_ins.of(id),
            }),
            (false, NotHere::FirstReplica) => HostStart::FirstReplica,
            (false, NotHere::Refuse) => return Err(Error::NoSuchDocument),
        };
        let host = self.start(&mut documents, id, opening);
        Ok((host.windows.clone(), host.state.clone()))
    }

    /// Starts a document host for `id`, which gets it as `start` says, and keeps it among `documents` as the
    /// document's; tells those who watch the documents opened when it is the document's first in this run (Taiga
    /// #1132). Every document host starts here, so that none is missed.
    fn start<'a>(
        &self,
        documents: &'a mut HashMap<DocumentId, KnownDocument>,
        id: DocumentId,
        start: HostStart,
    ) -> &'a StartedHost {
        let started = self.spawn(id, start);
        let document = documents.entry(id).or_default();
        if document.host.is_none() {
            self.watchers().retain(|tell| tell.send(id).is_ok());
        }
        let host = document.host.insert(started);
        self.starts.send_replace(());
        host
    }

    /// Spawns a document host for `id`, which gets it as `start` says, and a watcher that says when it has ended.
    fn spawn(&self, id: DocumentId, start: HostStart) -> StartedHost {
        let (windows, windows_requests) = mpsc::unbounded_channel();
        let (connections, connections_requests) = mpsc::channel(CONNECTION_REQUESTS);
        let (presence, presence_requests) = mpsc::channel(PRESENCE_REQUESTS);
        let (state, watched) = watch::channel(HostState::Running);
        let data = Arc::clone(&self.data);
        let open_store = self.open_store;
        let (file_state, file_at) = (self.file_state, self.file_at);
        let clock = self.clock;
        let requests = HostRequests {
            windows: windows_requests,
            connections: connections_requests,
            presence: presence_requests,
            stopping: self.stopping.subscribe(),
        };
        let task = match start {
            HostStart::FirstReplica => {
                let within = self.first_replicas.unwrap_or(FIRST_REPLICA_WITHIN);
                let take_in = move |name: &str| {
                    creating::take_in(&data, id, name, open_store)
                        .map(|host| (host.following_its_file(file_state, file_at), HostOutput::default()))
                };
                let document = id.creating_step();
                tokio::spawn(host::serve_first_replica(document, within, take_in, requests, clock))
            }
            HostStart::Opening(opening) => {
                let open = move || {
                    opening
                        .open(&data, id, open_store, clock.now())
                        .map(|(host, made)| (host.following_its_file(file_state, file_at), made))
                };
                tokio::spawn(host::serve(open, requests, clock))
            }
        };
        tokio::spawn(async move {
            // A panic stays in its document (coding standards §6): its windows' channels are closed with it, and the
            // next window to attach starts a new document host from the store (D3081). Its document is not logged.
            let ended = match task.await {
                Ok(HostEnd::StoreFailed) => HostState::StoreFailed,
                Ok(HostEnd::OpenFailed(reason)) => HostState::OpenFailed(reason.into()),
                Ok(HostEnd::FileChanged) => HostState::FileChanged,
                Ok(HostEnd::Closed) => HostState::Ended,
                Err(error) => {
                    if error.is_panic() {
                        tracing::error!("a document host panicked; its windows are closed");
                    }
                    HostState::Ended
                }
            };
            state.send_replace(ended);
        });
        StartedHost {
            windows,
            connections,
            presence,
            state: watched,
        }
    }

    /// The documents, also after a thread panicked holding them: each change to them is whole.
    fn documents(&self) -> MutexGuard<'_, HashMap<DocumentId, KnownDocument>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Who is told each document opened, also after a thread panicked holding them. Taken only with
    /// [`documents`](Self::documents) held.
    fn watchers(&self) -> MutexGuard<'_, Vec<mpsc::UnboundedSender<DocumentId>>> {
        self.opened.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A connection's way to its document host (Taiga #1059).
#[derive(Debug, Clone)]
pub struct ConnectionSender {
    requests: mpsc::Sender<ConnectionRequest>,
    presence: mpsc::Sender<PresenceRequest>,
}

impl ConnectionSender {
    /// Passes `step`, from another device and sealed as it came, to the document host, which unseals it (D3160);
    /// waits while the channel is full; `false` when the document host has ended. A step passed is not yet stored: a
    /// document host that stops or panics first drops it, and the connection catches up again (D3162).
    pub async fn receive(&self, step: SealedStep) -> bool {
        self.requests.send(ConnectionRequest::Receive(step)).await.is_ok()
    }

    /// Completes once the document host has ended, its store closed.
    pub async fn closed(&self) {
        self.requests.closed().await;
    }

    /// The way to a document host whose requests come out of `requests`, and its presence out of `presence`, for tests
    /// that play one.
    #[cfg(test)]
    pub(crate) fn of(requests: mpsc::Sender<ConnectionRequest>, presence: mpsc::Sender<PresenceRequest>) -> Self {
        Self { requests, presence }
    }

    /// Subscribes the connection to presence and previews, which wait in `outbox` to be sent (D3162); `None` when the
    /// document host has ended.
    pub(crate) async fn subscribe_places(&self, connection: ConnectionKey, outbox: Arc<PresenceOutbox>) -> Option<()> {
        let request = PresenceRequest::Subscribe { connection, outbox };
        self.presence.send(request).await.ok()
    }

    /// Hands the document host a presence or preview the other end sent; `None` when the document host has ended.
    pub(crate) async fn place_came(&self, connection: ConnectionKey, place: PeerPlace) -> Option<()> {
        self.presence
            .send(PresenceRequest::Came { connection, place })
            .await
            .ok()
    }

    /// Whether the document host has ended.
    pub(crate) fn is_closed(&self) -> bool {
        self.requests.is_closed()
    }

    /// Attaches a connection: its key, this end's first have and its channel of events; `None` when the document
    /// host has ended.
    pub(crate) async fn attach(&self) -> Option<(ConnectionKey, Have, mpsc::Receiver<ConnectionEvent>)> {
        let (events, receiver) = mpsc::channel(CONNECTION_EVENTS);
        let (answer, answered) = oneshot::channel();
        self.send(ConnectionRequest::Attach { events, answer }).await?;
        let (connection, have) = answered.await.ok()?;
        Some((connection, have, receiver))
    }

    /// Hands the document host the other end's first have (Taiga #1063); `None` when the document host has ended.
    pub(crate) async fn keep_first_have(&self, connection: ConnectionKey, theirs: Have) -> Option<()> {
        self.send(ConnectionRequest::FirstHave { connection, theirs }).await
    }

    /// The next part of catch-up for `theirs`, after the first `sent` steps it lacks; `None` when the document host
    /// has ended or cannot read its store.
    pub(crate) async fn catch_up(&self, connection: ConnectionKey, theirs: Have, sent: usize) -> Option<CatchUpPart> {
        let (answer, answered) = oneshot::channel();
        self.send(ConnectionRequest::CatchUp {
            connection,
            theirs,
            sent,
            answer,
        })
        .await?;
        answered.await.ok()
    }

    /// Takes in `steps` from the other end, sealed as they came: this end's have once they are taken in, or why one
    /// was refused; `None` when the document host has ended.
    pub(crate) async fn take_steps(
        &self,
        connection: ConnectionKey,
        steps: Vec<SealedStep>,
    ) -> Option<Result<Have, StepRefusal>> {
        let (answer, answered) = oneshot::channel();
        self.send(ConnectionRequest::Steps {
            connection,
            steps,
            answer,
        })
        .await?;
        answered.await.ok()
    }

    /// Takes in lock entries from the other end, sealed as they came: this end's have once they are taken in, or why
    /// one was refused; `None` when the document host has ended.
    pub(crate) async fn take_locks(
        &self,
        connection: ConnectionKey,
        locks: LockEntries,
    ) -> Option<Result<Have, StepRefusal>> {
        let (answer, answered) = oneshot::channel();
        self.send(ConnectionRequest::Locks {
            connection,
            locks,
            answer,
        })
        .await?;
        answered.await.ok()
    }

    /// Catch-up's lock entries and acknowledgements for `theirs`, asked for after the last part of steps; `None` when
    /// the document host has ended or cannot read its store.
    pub(crate) async fn lock_catch_up(&self, theirs: Have) -> Option<(Vec<LockEntries>, Vec<Acknowledgement>)> {
        let (answer, answered) = oneshot::channel();
        self.send(ConnectionRequest::LockCatchUp { theirs, answer }).await?;
        answered.await.ok()
    }

    /// Hands the document host an acknowledgement from the other end; `None` when it has ended.
    pub(crate) async fn acknowledgement(
        &self,
        connection: ConnectionKey,
        acknowledgement: Acknowledgement,
    ) -> Option<()> {
        self.send(ConnectionRequest::Acknowledgement {
            connection,
            acknowledgement,
        })
        .await
    }

    /// Which people records and key slots are here (D3203); `None` when the document host has ended or cannot read its
    /// store.
    pub(crate) async fn people_here(&self) -> Option<PeopleHave> {
        let (answer, answered) = oneshot::channel();
        self.send(ConnectionRequest::PeopleHere { answer }).await?;
        answered.await.ok()
    }

    /// The people records and key slots `theirs` lacks, in parts; from then on the connection is sent each new one.
    /// `None` when the document host has ended or cannot read its store.
    pub(crate) async fn lacking_people(
        &self,
        connection: ConnectionKey,
        theirs: PeopleHave,
    ) -> Option<Vec<PeopleBytes>> {
        let (answer, answered) = oneshot::channel();
        self.send(ConnectionRequest::LackingPeople {
            connection,
            theirs,
            answer,
        })
        .await?;
        answered.await.ok()
    }

    /// Hands the document host people records and key slots, from the other end of `connection`, or made here when it is
    /// `None`: those that are new are kept and passed on (D3203). What it answers, once they are stored, says why they were
    /// refused; `None` when it has ended, or its store failed.
    pub async fn take_people(
        &self,
        connection: Option<ConnectionKey>,
        people: PeopleBytes,
    ) -> Option<Result<(), StepRefusal>> {
        let (answer, answered) = oneshot::channel();
        self.send(ConnectionRequest::People {
            connection,
            people,
            answer,
        })
        .await?;
        answered.await.ok()
    }

    /// Tells the document host that the other end said caught up; `None` when it has ended.
    pub(crate) async fn caught_up_received(&self, connection: ConnectionKey) -> Option<()> {
        self.send(ConnectionRequest::CaughtUpReceived(connection)).await
    }

    /// Tells the document host, without waiting, that the connection closed. When its channel is full, the document
    /// host drops the connection at the next step it would send it, as its channel of events is closed.
    pub(crate) fn closed_now(&self, connection: ConnectionKey) {
        let _ = self.requests.try_send(ConnectionRequest::Closed(connection));
    }

    async fn send(&self, request: ConnectionRequest) -> Option<()> {
        self.requests.send(request).await.ok()
    }
}
