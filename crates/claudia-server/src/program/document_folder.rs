//! What the program keeps of a document for this device alone, in the data folder, away from the document's file, which
//! is in the working folder (D3074, D3086, D3206, D3220). For the device: the replica id, drawn once per device and
//! document (D3162), the openings made here, by which crash recovery (Taiga #1045) knows what to release, what it knows of
//! meeting others, and the name of the document's file. For each user who signed in here: where they work (Taiga #1063) and
//! their saved session.

use std::path::{Path, PathBuf};

use claudia_core::replication::{AuthorId, Dot, OpeningId};
use serde::{Deserialize, Serialize};

use super::met::{MET, Met};
use super::openings::{OPENINGS, Openings};
use super::place::{AuthorPlace, PLACE};
use super::{DocumentId, DotText, random, versioned};
use crate::Error;
use crate::error::io_error;

/// The file that names the document's file, the one this device last worked on, in a document's folder (D3220).
const FILE: &str = "file.toml";

/// What the name of the file of a saved session begins with, in a document's folder, never in the document's file (D3088):
/// the store puts the id of the user after it.
const SESSION: &str = "session";

/// The file of the replica id, in a document's folder and never in the document's file, so that it stays behind when the
/// file travels (D3162).
const REPLICA: &str = "replica.toml";

/// A document's folder, `<data>/documents/<id>/`, as one opening of its replica sees it.
pub struct DocumentFolder {
    folder: PathBuf,
    /// The document's file, in the working folder: its store, one file of JSON Lines, the one that travels (D3087,
    /// D3220).
    file: PathBuf,
    /// The document's id, which names the folder, when it was opened by its id (D3110).
    id: Option<DocumentId>,
    /// The replica id, which will key what this device acknowledges once locks are pruned (D3162).
    replica: [u8; 8],
    opening: OpeningId,
    openings: Openings,
    /// Whether an opening before this one crashed, and none noticed since.
    after_a_crash: bool,
}

impl std::fmt::Debug for DocumentFolder {
    /// Leaves the document's file out, which has the document's name, so that it reaches no log
    /// (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DocumentFolder")
            .field("folder", &self.folder)
            .field("id", &self.id)
            .field("replica", &self.replica)
            .field("opening", &self.opening)
            .field("openings", &self.openings)
            .finish_non_exhaustive()
    }
}

impl DocumentFolder {
    /// Opens the folder for a new opening of the replica in the document's file `file`: draws a new opening id, never used before, and its
    /// replica id when it has none.
    ///
    /// # Errors
    ///
    /// When a file cannot be read or written, is of a newer format, or is not what this program writes, or the
    /// system gives no random numbers.
    pub fn open(folder: impl Into<PathBuf>, file: impl Into<PathBuf>) -> Result<Self, Error> {
        Self::open_drawing(folder.into(), file.into(), &mut random::draw_opening)
    }

    /// Opens the folder as [`open`](Self::open) does, with the opening ids `draw` gives.
    fn open_drawing(
        folder: PathBuf,
        file: PathBuf,
        draw: &mut impl FnMut() -> Result<u128, Error>,
    ) -> Result<Self, Error> {
        let openings = Openings::read(&folder)?;
        let opening = drawn_anew(&openings, draw)?;
        let replica = replica(&folder.join(REPLICA))?;
        Ok(Self {
            folder,
            file,
            id: None,
            replica,
            after_a_crash: openings.was_left_open(),
            opening,
            openings,
        })
    }

    /// Opens the folder just made for the new document `id`, whose file is `file`, for the opening that creates the
    /// document: the one of its creating step, whose dot is the id (D3055, D3110).
    ///
    /// # Errors
    ///
    /// When the folder's files cannot be written, or the system gives no random numbers.
    pub(super) fn open_new(folder: PathBuf, file: PathBuf, id: DocumentId) -> Result<Self, Error> {
        let openings = Openings::read(&folder)?;
        let replica = replica(&folder.join(REPLICA))?;
        Ok(Self {
            folder,
            file,
            id: Some(id),
            replica,
            opening: id.creating_step().opening,
            openings,
            after_a_crash: false,
        })
    }

    /// The folder as the folder of the document `id`, which it is named after.
    pub(crate) fn of_document(mut self, id: DocumentId) -> Self {
        self.id = Some(id);
        self
    }

    /// The id of the document whose folder this is, when it was opened by its id.
    pub(crate) fn id(&self) -> Option<DocumentId> {
        self.id
    }

    /// The replica id of this device's replica of the document, the same at every opening, which will key
    /// what it acknowledges once locks are pruned (D3162).
    #[must_use]
    pub fn replica(&self) -> [u8; 8] {
        self.replica
    }

    /// The id of the opening that runs, or ran last; before the first, the one it will get.
    #[must_use]
    pub fn opening(&self) -> OpeningId {
        self.opening
    }

    /// The openings made here that did not close cleanly, or run.
    #[must_use]
    pub fn not_closed_cleanly(&self) -> Vec<OpeningId> {
        self.openings.not_closed()
    }

    /// Whether the program crashed as it last had the document open, also locked, and it was not noticed since: what is kept
    /// beside the document's file may then be older than the file.
    #[must_use]
    pub fn is_after_a_crash(&self) -> bool {
        self.after_a_crash
    }

    /// Those of the openings of `user` here that crashed and are not recovered yet.
    #[must_use]
    pub fn crashed_openings_of(&self, user: AuthorId) -> Vec<OpeningId> {
        self.openings.crashed_of(user)
    }

    /// Whether `opening` was made on this device.
    #[must_use]
    pub fn made_here(&self, opening: OpeningId) -> bool {
        opening == self.opening || self.openings.has(opening)
    }

    /// Whether `opening` was made on this device by `user`: what the same user makes on another device is not.
    #[must_use]
    pub fn made_here_by(&self, opening: OpeningId, user: AuthorId) -> bool {
        self.openings.has_of(opening, user)
    }

    /// The document opens, locked: on the disk before it returns, so that a crash is noticed whoever is signed in then (D3267). The
    /// opening that is to create a new document is listed with it, so that a create that did not finish is told by it (D3112).
    ///
    /// # Errors
    ///
    /// When the list cannot be written; it is then unchanged.
    pub fn opens(&mut self) -> Result<(), Error> {
        self.openings.opens(self.creating_opening())
    }

    /// The document could not be opened, and nothing was made: the list is as before.
    ///
    /// # Errors
    ///
    /// As [`opens`](Self::opens).
    pub fn did_not_open(&mut self) -> Result<(), Error> {
        self.openings.did_not_open(self.after_a_crash, self.creating_opening())
    }

    /// The document closes cleanly, locked or not: the opening that runs, if one does, is closed with it.
    ///
    /// # Errors
    ///
    /// As [`opens`](Self::opens).
    pub fn closes(&mut self) -> Result<(), Error> {
        self.openings.closes(Some(self.opening))
    }

    /// This opening, when it is the one that creates the document.
    fn creating_opening(&self) -> Option<OpeningId> {
        let creating = self.id?.creating_step().opening;
        (creating == self.opening).then_some(creating)
    }

    /// The id of the opening that begins as somebody signs in, never used before (D3074): drawn now if the last one was somebody's.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn next_opening(&mut self) -> Result<OpeningId, Error> {
        if self.openings.is_somebodys(self.opening) {
            self.opening = drawn_anew(&self.openings, &mut random::draw_opening)?;
        }
        Ok(self.opening)
    }

    /// The opening that begins as somebody signs in is `opening`, made from a key drawn for it: no other has it.
    pub(crate) fn next_opening_is(&mut self, opening: OpeningId) -> OpeningId {
        self.opening = opening;
        opening
    }

    /// Takes notice of the openings that crashed before this one: each waits until its user signs in, who recovers it.
    ///
    /// # Errors
    ///
    /// As [`opens`](Self::opens).
    pub fn notice_crashes(&mut self) -> Result<(), Error> {
        self.openings.notice_crashed(self.opening)
    }

    /// `user` signs in: [the next opening](Self::next_opening) begins and is theirs, on the disk before it returns, so before their
    /// first claim (D3090).
    ///
    /// # Errors
    ///
    /// As [`opens`](Self::opens).
    pub fn signed_in(&mut self, user: AuthorId) -> Result<(), Error> {
        self.openings.signed_in(self.opening, user)
    }

    /// `openings` are closed, on the disk before it returns: this one cleanly, or others once crash recovery has released
    /// their claims (D3074, Taiga #1045).
    ///
    /// # Errors
    ///
    /// As [`opens`](Self::opens).
    pub fn close_openings(&mut self, openings: &[OpeningId]) -> Result<(), Error> {
        self.openings.close(openings)
    }

    /// Takes this opening off the list, as nobody could sign in and it made nothing.
    ///
    /// # Errors
    ///
    /// As [`opens`](Self::opens).
    pub fn forget_this_opening(&mut self) -> Result<(), Error> {
        self.openings.forget(self.opening)
    }

    /// The document's file, its store, for the document host to open (`JsonLinesStore`, D3087); this type never
    /// opens it, as the document host alone touches its replica and store.
    #[must_use]
    pub fn file(&self) -> PathBuf {
        self.file.clone()
    }

    /// What the file of each user's saved session is called before their id, never in the document's file, whose store keeps it (D3088).
    #[must_use]
    pub fn session(&self) -> PathBuf {
        self.folder.join(SESSION)
    }

    /// Whether typing of some user is kept that a crash left unfinished. While the document is open and somebody is signed in, it
    /// is theirs, going on.
    pub(crate) fn has_unfinished_typing(&self) -> bool {
        has_session(&self.folder)
    }

    /// Forgets the saved session of every user, as the document's file went back in time (D3227).
    ///
    /// # Errors
    ///
    /// When one cannot be removed.
    pub(crate) fn forget_sessions(&self) -> Result<(), Error> {
        remove_all(&self.folder, |name| name.starts_with(SESSION))
    }

    /// What this device knows of the document meeting others: that it met nobody, when nothing is kept.
    ///
    /// # Errors
    ///
    /// As [`place_of`](Self::place_of).
    pub fn met(&self) -> Result<Met, Error> {
        Met::read(&self.folder)
    }

    /// Keeps `met` as what this device knows of the document meeting others, on the disk before it returns.
    ///
    /// # Errors
    ///
    /// When the file cannot be written; it then keeps what it held.
    pub fn keep_met(&mut self, met: &Met) -> Result<(), Error> {
        met.write(&self.folder)
    }

    /// Where `user` works in the document on this device (Taiga #1063): on main, not apart, when nothing is kept.
    ///
    /// # Errors
    ///
    /// When the file cannot be read, is of a newer format, or is not what this program writes.
    pub fn place_of(&self, user: AuthorId) -> Result<AuthorPlace, Error> {
        AuthorPlace::read(&self.place_file(user))
    }

    /// Keeps `place` as where `user` works on this device, on the disk before it returns (D3120: that the device is
    /// apart is stored before its live session is ended).
    ///
    /// # Errors
    ///
    /// When the file cannot be written; it then keeps what it held.
    pub fn keep_place_of(&mut self, user: AuthorId, place: &AuthorPlace) -> Result<(), Error> {
        place.write(&self.place_file(user))
    }

    fn place_file(&self, user: AuthorId) -> PathBuf {
        let user = versioned::hex_of(user.0.to_be_bytes());
        self.folder.join(format!("{PLACE}{user}.toml"))
    }

    /// The last step in the document's file as this device last had it (D3227); `None` when none is kept.
    ///
    /// # Errors
    ///
    /// When it cannot be read, or is not what this program writes.
    pub(crate) fn last_entries(&self) -> Result<Option<LastEntries>, Error> {
        let path = self.folder.join(FILE);
        let Some(file) = versioned::read::<FileFile>(&path)? else {
            return Ok(None);
        };
        let dot = |text: String| {
            text.parse().map(DocumentId::creating_step).map_err(|_| Error::Corrupt {
                path: path.clone(),
                reason: "not a step's or a lock entry's id".to_owned(),
            })
        };
        let lock = file.last_lock.map(dot).transpose()?;
        let step = file.last_step.map(dot).transpose()?;
        Ok(step.map(|step| LastEntries { step, lock }))
    }

    /// Keeps `last` as the last entries in the document's file. A folder that names no file, as a test's own, keeps none.
    ///
    /// # Errors
    ///
    /// When it cannot be read or written.
    pub(crate) fn keep_last_entries(&self, last: LastEntries) -> Result<(), Error> {
        let path = self.folder.join(FILE);
        let last_step = Some(DotText(last.step).to_string());
        let last_lock = last.lock.map(|lock| DotText(lock).to_string());
        match versioned::read::<FileFile>(&path)? {
            Some(file) if (&file.last_step, &file.last_lock) != (&last_step, &last_lock) => versioned::write(
                &path,
                &FileFile {
                    last_step,
                    last_lock,
                    ..file
                },
            ),
            _ => Ok(()),
        }
    }

    /// Draws the replica id anew, as the document's file went back in time: the old one vouched for steps the file no
    /// longer has (D3227).
    ///
    /// # Errors
    ///
    /// When it cannot be written, or the system gives no random numbers.
    pub(crate) fn draw_replica_anew(&mut self) -> Result<(), Error> {
        let path = self.folder.join(REPLICA);
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(io_error(&path)(error)),
            _ => {}
        }
        self.replica = replica(&path)?;
        Ok(())
    }
}

/// A new opening id. One on the list was used; 128 random bits meet one almost never, but never is the rule (D3074).
fn drawn_anew(openings: &Openings, draw: &mut impl FnMut() -> Result<u128, Error>) -> Result<OpeningId, Error> {
    loop {
        let opening = OpeningId::from_random(draw()?);
        if !openings.has(opening) {
            return Ok(opening);
        }
    }
}

/// The name of the document's file this device last worked on, as the document's folder `folder` keeps it (D3220);
/// `None` when it keeps none, as before the document is first opened here.
///
/// # Errors
///
/// When it cannot be read, or is not what this program writes.
pub(super) fn file_name(folder: &Path) -> Result<Option<String>, Error> {
    Ok(versioned::read::<FileFile>(&folder.join(FILE))?.map(|file| file.name))
}

/// Whether the document's folder `folder` holds somebody's unfinished typing, or it cannot be told.
pub(super) fn has_session(folder: &Path) -> bool {
    files_of(folder).map_or(true, |names| names.iter().any(|name| name.starts_with(SESSION)))
}

/// The names of the files in the document's folder `folder`; none when it is not there.
fn files_of(folder: &Path) -> Result<Vec<String>, Error> {
    let entries = match std::fs::read_dir(folder) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(io_error(folder))?,
    };
    let name = |entry: std::io::Result<std::fs::DirEntry>| Ok(entry?.file_name().to_string_lossy().into_owned());
    entries.map(name).collect::<Result<_, _>>().map_err(io_error(folder))
}

/// Removes the files in the document's folder `folder` whose names `goes` says yes to.
fn remove_all(folder: &Path, goes: impl Fn(&str) -> bool) -> Result<(), Error> {
    for name in files_of(folder)?.into_iter().filter(|name| goes(name)) {
        let path = folder.join(name);
        std::fs::remove_file(&path).map_err(io_error(&path))?;
    }
    Ok(())
}

/// Keeps `name` as the name of the document's file in the document's folder `folder`, on the disk before it returns.
///
/// # Errors
///
/// When it cannot be written, or the one kept cannot be read or is of a newer format, which is left as it is.
pub(super) fn keep_file_name(folder: &Path, name: &str) -> Result<(), Error> {
    let kept = versioned::read::<FileFile>(&folder.join(FILE))?;
    if kept.as_ref().is_some_and(|file| file.name == name) {
        return Ok(());
    }
    let file = FileFile {
        name: name.to_owned(),
        last_step: kept.as_ref().and_then(|file| file.last_step.clone()),
        last_lock: kept.and_then(|file| file.last_lock),
    };
    versioned::write(&folder.join(FILE), &file)
}

/// Keeps, in the document's folder `folder`, that the document has met another device: its file came from elsewhere, where
/// somebody may go on writing in it (D3226), and it may hold claims made there (D3228).
///
/// # Errors
///
/// When what is kept of it cannot be read or written.
pub(super) fn keep_that_it_came_from_elsewhere(folder: &Path) -> Result<(), Error> {
    let mut met = Met::read(folder)?;
    met.has_met = true;
    met.came_as_a_file = true;
    met.write(folder)
}

/// Forgets, in the document's folder `folder`, what fits only the document's file that was here before: where each
/// user works, their saved sessions, the replica id, whom the document met and the file's name; and, of the openings made
/// here, the one that made the creating step of the document `id`, which would say that its create did not finish (D3112).
/// The document is fetched from another device anew (D3220). The other openings stay.
///
/// # Errors
///
/// When a file cannot be removed, or the list cannot be read or written.
pub(super) fn forget_the_file_before(folder: &Path, id: DocumentId) -> Result<(), Error> {
    remove_all(folder, |name| {
        name.starts_with(PLACE) || name.starts_with(SESSION) || [REPLICA, FILE, MET].contains(&name)
    })?;
    Openings::read(folder)?.forget(id.creating_step().opening)
}

/// How far the create of the document `id` came, in its folder `folder` (D3224).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Opened {
    /// It was never opened: only a create that did not finish leaves such a folder.
    Never,
    /// By the opening that was to make its creating step, which did not close cleanly.
    ToCreate,
    /// By any other opening, or cleanly closed: the document was here.
    Before,
}

/// How far the create of the document `id` came, as its folder `folder` says.
///
/// # Errors
///
/// When the list of openings cannot be read.
pub(super) fn opened(folder: &Path, id: DocumentId) -> Result<Opened, Error> {
    let openings = folder.join(OPENINGS);
    if !openings.try_exists().map_err(io_error(&openings))? {
        return Ok(Opened::Never);
    }
    Ok(
        if Openings::read(folder)?
            .not_closed()
            .contains(&id.creating_step().opening)
        {
            Opened::ToCreate
        } else {
            Opened::Before
        },
    )
}

/// The file that names the document's file.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileFile {
    name: String,
    /// The last step in the file as this device last had it, by which a file that went back in time is known (D3227).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_step: Option<String>,
    /// The last claim or release in it, by which a newer copy of it put in its place is known too (D3228).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_lock: Option<String>,
}

/// The last step and the last lock entry in the document's file, in the order kept, as this device last had it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LastEntries {
    pub(crate) step: Dot,
    pub(crate) lock: Option<Dot>,
}

/// The replica file: the replica id as 16 hexadecimal digits.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplicaFile {
    replica: String,
}

/// The replica id kept at `path`, or a new one, kept there before it is returned.
fn replica(path: &Path) -> Result<[u8; 8], Error> {
    if let Some(file) = versioned::read::<ReplicaFile>(path)? {
        return Ok(versioned::hex(path, &file.replica)?.to_be_bytes());
    }
    let replica = random::draw()?.to_be_bytes();
    versioned::write(
        path,
        &ReplicaFile {
            replica: versioned::hex_of(replica),
        },
    )?;
    Ok(replica)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opening_id_on_the_list_is_drawn_again() {
        let folder = std::env::temp_dir().join(format!("claudia-server-redraw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut draws = [5, 5, 9].into_iter();
        let mut draw = || Ok(draws.next().unwrap());
        let mut crashed =
            DocumentFolder::open_drawing(folder.clone(), folder.join("Letter.claudia"), &mut draw).unwrap();
        crashed.signed_in(AuthorId(7)).unwrap();
        let next = DocumentFolder::open_drawing(folder.clone(), folder.join("Letter.claudia"), &mut draw).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(crashed.opening(), OpeningId::from_random(5));
        assert_eq!(next.opening(), OpeningId::from_random(9));
    }

    /// The replica id is drawn once and kept beside the document's file, so that every opening of the device's
    /// replica acknowledges as one replica (D3162).
    #[test]
    fn the_replica_id_is_drawn_once_and_kept() {
        let folder = std::env::temp_dir().join(format!("claudia-server-replica-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let first = DocumentFolder::open(folder.clone(), folder.join("Letter.claudia")).unwrap();
        let second = DocumentFolder::open(folder.clone(), folder.join("Letter.claudia")).unwrap();
        let kept = folder.join(REPLICA).exists();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(second.replica(), first.replica());
        assert_ne!(second.opening(), first.opening());
        assert!(kept);
    }

    /// The last entries are written when one of them changed, and only then: a document opened to be read costs no write.
    #[test]
    fn the_last_entries_are_written_only_when_they_changed() {
        let path = std::env::temp_dir().join(format!("claudia-server-last-entries-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let folder = DocumentFolder::open(path.clone(), path.join("Letter.claudia")).unwrap();
        keep_file_name(&path, "Letter.claudia").unwrap();
        let dot = |counter| Dot {
            opening: OpeningId::from_random(7),
            counter,
        };
        let long_ago = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1);
        let is_written = |step, lock| {
            let file = std::fs::File::options().write(true).open(path.join(FILE)).unwrap();
            file.set_modified(long_ago).unwrap();
            drop(file);
            let last = LastEntries {
                step: dot(step),
                lock: Some(dot(lock)),
            };
            folder.keep_last_entries(last).unwrap();
            assert_eq!(folder.last_entries().unwrap(), Some(last));
            std::fs::metadata(path.join(FILE)).unwrap().modified().unwrap() != long_ago
        };
        let written = [is_written(1, 2), is_written(1, 2), is_written(3, 2), is_written(3, 4)];
        std::fs::remove_dir_all(&path).unwrap();
        assert_eq!(written, [true, false, true, true]);
    }

    /// Drawn anew it is another, kept from then on, also when somebody removed the one before (D3227).
    #[test]
    fn a_replica_id_drawn_anew_replaces_the_one_before() {
        let folder = std::env::temp_dir().join(format!("claudia-server-replica-anew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut opened = DocumentFolder::open(folder.clone(), folder.join("Letter.claudia")).unwrap();
        let first = opened.replica();
        opened.draw_replica_anew().unwrap();
        let second = opened.replica();
        std::fs::remove_file(folder.join(REPLICA)).unwrap();
        opened.draw_replica_anew().unwrap();
        let third = opened.replica();
        let next = DocumentFolder::open(folder.clone(), folder.join("Letter.claudia")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(first != second && second != third);
        assert_eq!(next.replica(), third);
    }

    /// What everybody left unfinished is newer than a file that went back in time (D3227); nothing else goes with it.
    #[test]
    fn the_saved_sessions_of_everybody_are_forgotten_at_once() {
        let path = std::env::temp_dir().join(format!("claudia-server-sessions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let folder = DocumentFolder::open(path.clone(), path.join("Letter.claudia")).unwrap();
        for user in ["7", "8"] {
            std::fs::write(path.join(format!("session-000000000000000{user}")), "").unwrap();
        }
        let had = has_session(&path);
        folder.forget_sessions().unwrap();
        let (has, replica) = (has_session(&path), path.join(REPLICA).exists());
        std::fs::remove_dir_all(&path).unwrap();
        assert!(had && !has && replica);
        assert!(!has_session(&path), "no folder, no session");
        std::fs::write(&path, "in the way of the folder").unwrap();
        let cannot_be_told = has_session(&path);
        std::fs::remove_file(&path).unwrap();
        assert!(cannot_be_told);
    }
}
