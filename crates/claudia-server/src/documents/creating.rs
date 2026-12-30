//! Creating a document (Taiga #1046): `documents` draws its id, the creating step's dot (D3110), and starts a document
//! host that makes its claudia file and its creating step; the window that asked is then attached as to any document.

use std::time::{SystemTime, UNIX_EPOCH};

use claudia_composes::ExchangeText;
use claudia_core::replication::{Dot, OpeningId, Primitives};
use claudia_core::storage::Store;

use claudia_encrypt::OpeningKey;

use super::{Documents, HostState, OpenStore};
use crate::Error;
use crate::host::{AttachedWindow, DocumentHost, HostNow, HostOutput, OfferedAs, Sealing, SlotHolder};
use crate::program::{DataFolder, DocumentId, NewDocument, random};
use crate::sign_in::{Founder, may_be_chosen};

/// Where new documents' ids come from, and when they are created: the system's, unless a test sets its own.
#[derive(Debug, Clone, Copy)]
pub(super) struct Sources {
    /// The time now, in whole seconds since 1970.
    clock: fn() -> u64,
    /// A random number, for the opening that makes a document's creating step.
    draw: fn() -> Result<u128, Error>,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            clock: wall_seconds,
            draw: random::draw_opening,
        }
    }
}

/// How a document host started gets its document.
pub(super) enum HostStart {
    /// It opens it at once.
    Opening(HostOpening),
    /// The document is another device's: it waits until its creating step has come from there (Taiga #1062), then
    /// [takes it in](take_in). It was offered so, if it was.
    FirstReplica(Option<OfferedAs>),
}

/// A document to create: what it starts with, and what a person says as they create it.
#[derive(Clone, PartialEq, Eq)]
pub struct DocumentToCreate {
    /// What its creating step puts in beside its name, by the engine of its app: [`new_text`], or what was read of a file
    /// (D3255).
    pub start: Primitives,
    /// What the document is called, kept in the document, so that it travels with it (D3097); empty when they gave no name.
    pub name: String,
    /// What they are called in it, for good (D3197).
    pub user: String,
    /// The password they choose for it.
    pub password: String,
}

impl std::fmt::Debug for DocumentToCreate {
    /// Leaves everything out, so that no name and no password reaches a log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DocumentToCreate").finish_non_exhaustive()
    }
}

/// What a new, empty compose starts with.
///
/// # Panics
///
/// Never: an empty text fits into a creating step.
#[must_use]
pub fn new_text() -> Primitives {
    #[expect(
        clippy::expect_used,
        reason = "one paragraph break fits into a creating step; a failure is a bug"
    )]
    ExchangeText::new(Vec::new())
        .creating_step()
        .expect("an empty text fits")
}

/// How a document host opens its document. Without `Debug`, as it holds the document's name and words (coding standards §6).
pub(super) enum HostOpening {
    /// The document is in the working folder: its file is replayed.
    Existing {
        /// Who signed in to it before in this run: the document is unlocked for them at once, as until the program stops
        /// nobody has to sign in twice (D3188).
        signed_in: Option<SlotHolder>,
    },
    /// The document is new: its file is made, then its people, and then its creating step, made at `time`, in whole seconds
    /// since 1970.
    Create {
        /// When it is created.
        time: u64,
        /// What it is called.
        name: String,
        /// What it starts with.
        start: Primitives,
        /// Who creates it.
        founder: Box<Founder>,
        /// The key of the opening that creates it, which its id is made from; `None` where nothing is sealed.
        key: Option<OpeningKey>,
    },
}

impl HostOpening {
    /// Opens the document `id` of `data`, its store opened by `open_store`, as this says, at `now`; and what
    /// signing in made, if somebody is (D3095).
    pub(super) fn open<S: Store>(
        self,
        data: &DataFolder,
        id: DocumentId,
        sealing: Option<Sealing>,
        open_store: OpenStore<S>,
        now: HostNow,
    ) -> Result<(DocumentHost<S>, HostOutput), Error>
    where
        S::Error: Send + Sync + 'static,
    {
        match self {
            Self::Existing { signed_in } => {
                let opened = DocumentHost::open_sealed(data.open_document(id)?, data.settings(), sealing, open_store);
                let mut host = opened.map_err(|error| {
                    // Moved since it was found: that is no document that cannot be opened.
                    let is_there = data.working().file_of(id).is_none_or(|file| file.exists());
                    if is_there { error } else { Error::FileChanging }
                })?;
                let unlocked = signed_in.map(|who| host.sign_in(who, now));
                // One in whose file they are no user any more stays locked, and says so to who opens it.
                let made = unlocked.and_then(Result::ok).unwrap_or_default();
                Ok((host, made))
            }
            Self::Create {
                time,
                name,
                start,
                founder,
                key,
            } => {
                let sealing = sealing.map(|sealing| match key {
                    Some(key) => sealing.creating_with(key),
                    None => sealing,
                });
                let new = data.create_document(id, &name)?;
                let now = HostNow { wall_seconds: time };
                open_new(data, new, sealing, open_store, |host| {
                    let made = host.found(founder.holder(), founder.people, now)?;
                    host.create(time, start, &name)?;
                    Ok(made)
                })
            }
        }
    }
}

/// Opens the document `id`, `offered` so if it was, which comes from another device, in a claudia file made for it in the working
/// folder of `data` (D3190, D3220): its replica is empty, to take the creating step in, and the document locked.
pub(super) fn take_in<S: Store>(
    data: &DataFolder,
    id: DocumentId,
    offered: Option<OfferedAs>,
    sealing: Option<Sealing>,
    open_store: OpenStore<S>,
) -> Result<DocumentHost<S>, Error>
where
    S::Error: Send + Sync + 'static,
{
    let name = offered.as_ref().map_or("", |offered| &offered.title);
    let new = data.take_in_document(id, name)?;
    let opened = open_new(data, new, sealing, open_store, |host| {
        offered.map_or(Ok(()), |offered| host.is_offered_as(offered))
    });
    opened.map(|(host, ())| host)
}

/// Opens the document just made in `data` as any document opens (D3090), and makes in it what `make` makes. When
/// that fails, what was made for it goes again, so that no file is left with no document in it (D3112).
fn open_new<S: Store, T>(
    data: &DataFolder,
    NewDocument { folder, undo }: NewDocument,
    sealing: Option<Sealing>,
    open_store: OpenStore<S>,
    make: impl FnOnce(&mut DocumentHost<S>) -> Result<T, Error>,
) -> Result<(DocumentHost<S>, T), Error>
where
    S::Error: Send + Sync + 'static,
{
    DocumentHost::open_sealed(folder, data.settings(), sealing, open_store)
        .and_then(|mut host| make(&mut host).map(|made| (host, made)))
        .inspect_err(|_| data.undo(undo))
}

impl<S: Store + Send + 'static> Documents<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Creates the new document `wanted`, whose first user is who creates it, in a document host of its own that stays open until the program stops (D3091), and
    /// attaches a window to it: the window's `hello` with `create` (the design skeleton, §2.8). Its id is the dot of
    /// its creating step, drawn here (D3110).
    ///
    /// # Errors
    ///
    /// [`Error::NoUserName`] and [`Error::WeakPassword`] when nobody can sign in so: then nothing is made. When the system
    /// gives no random numbers; [`Error::Stopping`] once the program stops, also when it stops as the
    /// document is created, which then opens at the next start; when the document's file, its store or its creating
    /// step cannot be made, which leaves nothing of it on the disk; [`Error::DocumentHostEnded`] when the document host
    /// ended before it answered, as when it panics as it creates: it is not started again, as the file may hold no
    /// creating step (D3112).
    pub async fn create(&self, wanted: DocumentToCreate) -> Result<AttachedWindow, Error> {
        let DocumentToCreate {
            start,
            name,
            user,
            password,
        } = wanted;
        if user.trim().is_empty() {
            return Err(Error::NoUserName);
        }
        if !may_be_chosen(&password) {
            return Err(Error::WeakPassword);
        }
        let (id, key) = self.draw_new_id()?;
        let founder = self.found(id, user.trim(), &password).await?;
        let holder = founder.holder();
        self.start_creating(id, name, start, Box::new(founder), key)?;
        self.attach(id, holder, false).await
    }

    /// These documents, created at the time `clock` tells, in whole seconds since 1970, as for tests: the system's
    /// clock otherwise.
    #[must_use]
    pub fn with_clock(mut self, clock: fn() -> u64) -> Self {
        self.creating.clock = clock;
        self
    }

    /// These documents, the openings that create them drawn by `draw`, as for tests: the system's random numbers
    /// otherwise.
    #[must_use]
    pub fn with_draws(mut self, draw: fn() -> Result<u128, Error>) -> Self {
        self.creating.draw = draw;
        self
    }

    /// Draws a new document's id: its creating step's dot, the first of the opening that creates it (D3110). An id whose
    /// document host has not ended is drawn again (D3074); one that meets a folder on the disk only makes its document host
    /// fail at the folder, which it never touches. Where documents are sealed, it is made from the key of that opening, which comes with it.
    fn draw_new_id(&self) -> Result<(DocumentId, Option<OpeningKey>), Error> {
        loop {
            let (opening, key) = if self.sealed_on.is_some() {
                let key = OpeningKey::draw().map_err(Error::Cryptography)?;
                (OpeningId::from_bytes(key.id()), Some(key))
            } else {
                (OpeningId::from_random((self.creating.draw)()?), None)
            };
            let id = DocumentId::of_creating_step(Dot { opening, counter: 1 });
            let documents = self.documents();
            let started = documents.get(&id).and_then(|document| document.host.as_ref());
            if started.is_none_or(|host| matches!(host.state(), HostState::Ended | HostState::FileChanged)) {
                return Ok((id, key));
            }
        }
    }

    /// Starts the document host that creates the document `id`, called `name`, which starts with `start`, for `founder`.
    fn start_creating(
        &self,
        id: DocumentId,
        name: String,
        start: Primitives,
        founder: Box<Founder>,
        key: Option<OpeningKey>,
    ) -> Result<(), Error> {
        let mut documents = self.documents();
        // Under the lock, so that `stop` waits for this document host too.
        if *self.stopping.borrow() {
            return Err(Error::Stopping);
        }
        let time = self.clock.tells((self.creating.clock)());
        let create = HostOpening::Create {
            time,
            name,
            start,
            founder,
            key,
        };
        self.start(&mut documents, id, HostStart::Opening(create));
        Ok(())
    }
}

/// The time now, in whole seconds of UTC since 1970, as a step keeps it (D3022); 0 for a clock set before 1970.
fn wall_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
