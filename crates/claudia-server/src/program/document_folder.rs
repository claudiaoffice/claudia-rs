//! What the program keeps of a document for this device alone, in the data folder, away from the document's file, which
//! is in the working folder (D3074, D3082, D3086, D3220): the author id, drawn once per author and document, the replica
//! id, drawn once per device and document (D3162), and the list of the openings not closed cleanly, which crash recovery
//! (Taiga #1045) releases; where the author works (Taiga #1063); the name of the document's file; and the saved session.

use std::path::{Path, PathBuf};

use claudia_core::replication::{AuthorId, Dot, OpeningId};
use serde::{Deserialize, Serialize};

use super::place::{AuthorPlace, PLACE};
use super::{DocumentId, DotText, random, versioned};
use crate::Error;
use crate::error::io_error;

/// The file of the author id, in a document's folder.
const AUTHOR: &str = "author.toml";

/// The file that names the document's file, the one this device last worked on, in a document's folder (D3220).
const FILE: &str = "file.toml";

/// The file of the saved session, in a document's folder, never in the document's file (D3088).
const SESSION: &str = "session";

/// The file of the replica id, in a document's folder and never in the document's file, so that it stays behind when the
/// file travels (D3162).
const REPLICA: &str = "replica.toml";

/// The file of the list of openings not closed cleanly, in a document's folder.
const OPENINGS: &str = "openings.toml";

/// A document's folder, `<data>/documents/<id>/`, as one opening of its replica sees it.
pub struct DocumentFolder {
    folder: PathBuf,
    /// The document's file, in the working folder: its store, one file of JSON Lines, the one that travels (D3087,
    /// D3220).
    file: PathBuf,
    /// The document's id, which names the folder, when it was opened by its id (D3110).
    id: Option<DocumentId>,
    author: AuthorId,
    /// The author's name in this document, empty when they gave none. Never logged (coding standards §6).
    author_name: String,
    /// The replica id, which keys this device's acknowledgements (D3162).
    replica: [u8; 8],
    opening: OpeningId,
    /// The openings not closed cleanly, as the file lists them.
    list: Vec<OpeningId>,
}

impl std::fmt::Debug for DocumentFolder {
    /// Leaves the author's name out, and the document's file, which has the document's name, so that neither reaches a log
    /// (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DocumentFolder")
            .field("folder", &self.folder)
            .field("id", &self.id)
            .field("author", &self.author)
            .field("replica", &self.replica)
            .field("opening", &self.opening)
            .field("list", &self.list)
            .finish_non_exhaustive()
    }
}

impl DocumentFolder {
    /// Opens the folder for a new opening of the replica in the document's file `file`: reads its author id, or draws one and keeps it when there
    /// is none, and draws a new opening id, never used before.
    ///
    /// # Errors
    ///
    /// When a file cannot be read or written, is of a newer format, or is not what this program writes, or the
    /// system gives no random numbers.
    pub fn open(folder: impl Into<PathBuf>, file: impl Into<PathBuf>) -> Result<Self, Error> {
        Self::open_drawing(folder.into(), file.into(), &mut random::draw)
    }

    /// Opens the folder as [`open`](Self::open) does, with the random numbers `draw` gives.
    fn open_drawing(
        folder: PathBuf,
        file: PathBuf,
        draw: &mut impl FnMut() -> Result<u64, Error>,
    ) -> Result<Self, Error> {
        let (author, author_name) = author(&folder.join(AUTHOR), "", draw)?;
        let list = list(&folder.join(OPENINGS))?;
        // An id on the list was used; 64 random bits meet one almost never, but never is the rule (D3074).
        let opening = loop {
            let opening = OpeningId::from_random(draw()?);
            if !list.contains(&opening) {
                break opening;
            }
        };
        let replica = replica(&folder.join(REPLICA), draw)?;
        Ok(Self {
            folder,
            file,
            id: None,
            author,
            author_name,
            replica,
            opening,
            list,
        })
    }

    /// Opens the folder just made for the new document `id`, whose file is `file`, for the opening that creates the
    /// document: the one of its creating step, whose dot is the id (D3055, D3110). Draws the author id and keeps it, with
    /// the name `author_name` if it is not empty (D3098); the list of openings not closed cleanly is empty.
    ///
    /// # Errors
    ///
    /// When the folder's files cannot be written, or the system gives no random numbers.
    pub(super) fn open_new(folder: PathBuf, file: PathBuf, id: DocumentId, author_name: &str) -> Result<Self, Error> {
        let (author, author_name) = author(&folder.join(AUTHOR), author_name, &mut random::draw)?;
        let replica = replica(&folder.join(REPLICA), &mut random::draw)?;
        Ok(Self {
            folder,
            file,
            id: Some(id),
            author,
            author_name,
            replica,
            opening: id.creating_step().opening,
            list: Vec::new(),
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

    /// The author id of this device's author in this document, the same at every opening.
    #[must_use]
    pub fn author(&self) -> AuthorId {
        self.author
    }

    /// The name the author gave as they created the document here (D3098); `None` when they gave none, as in a document
    /// that came from another device. Never log it (coding standards §6).
    #[must_use]
    pub fn author_name(&self) -> Option<&str> {
        (!self.author_name.is_empty()).then_some(self.author_name.as_str())
    }

    /// The replica id of this device's replica of the document, the same at every opening, which keys its
    /// acknowledgements (D3162).
    #[must_use]
    pub fn replica(&self) -> [u8; 8] {
        self.replica
    }

    /// This opening's id.
    #[must_use]
    pub fn opening(&self) -> OpeningId {
        self.opening
    }

    /// The openings not closed cleanly, as the list stands: those found at this opening, until they are removed,
    /// and this one once added.
    #[must_use]
    pub fn not_closed_cleanly(&self) -> &[OpeningId] {
        &self.list
    }

    /// Adds this opening to the list, on the disk before it returns: done before its first claim, so that a crash
    /// leaves its claims to be released (D3074). Adding it again changes nothing.
    ///
    /// # Errors
    ///
    /// When the list cannot be written; it is then unchanged.
    pub fn add_this_opening(&mut self) -> Result<(), Error> {
        if self.list.contains(&self.opening) {
            return Ok(());
        }
        let mut list = self.list.clone();
        list.push(self.opening);
        self.keep(list)
    }

    /// Removes `openings` from the list, on the disk before it returns: done once crash recovery has released their
    /// claims (D3074, Taiga #1045). An opening not on the list is passed over.
    ///
    /// # Errors
    ///
    /// When the list cannot be written; it is then unchanged.
    pub fn remove_openings(&mut self, openings: &[OpeningId]) -> Result<(), Error> {
        let list = self
            .list
            .iter()
            .copied()
            .filter(|opening| !openings.contains(opening))
            .collect();
        self.keep(list)
    }

    /// The document's file, its store, for the document host to open (`JsonLinesStore`, D3087); this type never
    /// opens it, as the document host alone touches its replica and store.
    #[must_use]
    pub fn file(&self) -> PathBuf {
        self.file.clone()
    }

    /// The file of the saved session, never in the document's file, whose store keeps it (D3088).
    #[must_use]
    pub fn session(&self) -> PathBuf {
        self.folder.join(SESSION)
    }

    /// Where this device's author works in the document (Taiga #1063), as `place.toml` keeps it: on main, not apart,
    /// having met no one, when there is no such file.
    ///
    /// # Errors
    ///
    /// When the file cannot be read, is of a newer format, or is not what this program writes.
    pub fn place(&self) -> Result<AuthorPlace, Error> {
        AuthorPlace::read(&self.folder.join(PLACE))
    }

    /// Keeps `place` as where this device's author works, on the disk before it returns (D3120: that the device is
    /// apart is stored before its live session is ended).
    ///
    /// # Errors
    ///
    /// When the file cannot be written; it then keeps what it held.
    pub fn keep_place(&mut self, place: &AuthorPlace) -> Result<(), Error> {
        place.write(&self.folder.join(PLACE))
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
        self.replica = replica(&path, &mut random::draw)?;
        Ok(())
    }

    /// Writes `list` as the list, and keeps it once it is on the disk.
    fn keep(&mut self, list: Vec<OpeningId>) -> Result<(), Error> {
        write_list(&self.folder.join(OPENINGS), &list)?;
        self.list = list;
        Ok(())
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

/// Whether the document's folder `folder` holds unfinished typing, or it cannot be told.
pub(super) fn has_session(folder: &Path) -> bool {
    !matches!(folder.join(SESSION).try_exists(), Ok(false))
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
/// When the author's place cannot be read or written.
pub(super) fn keep_that_it_came_from_elsewhere(folder: &Path) -> Result<(), Error> {
    let path = folder.join(PLACE);
    let mut place = AuthorPlace::read(&path)?;
    place.has_met = true;
    place.came_as_a_file = true;
    place.write(&path)
}

/// Forgets, in the document's folder `folder`, what fits only the document's file that was here before: where the
/// author works, the saved session, the replica id and the file's name; and, on the list of openings not closed cleanly, the one that made
/// the creating step of the document `id`, which would say that its create did not finish (D3112). The document is
/// fetched from another device anew (D3220). The author stays, and so do the other openings.
///
/// # Errors
///
/// When a file cannot be removed, or the list cannot be read or written.
pub(super) fn forget_the_file_before(folder: &Path, id: DocumentId) -> Result<(), Error> {
    for path in [PLACE, SESSION, REPLICA, FILE].map(|name| folder.join(name)) {
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(io_error(&path)(error)),
            _ => {}
        }
    }
    let openings = folder.join(OPENINGS);
    let mut listed = list(&openings)?;
    if listed.contains(&id.creating_step().opening) {
        listed.retain(|opening| *opening != id.creating_step().opening);
        write_list(&openings, &listed)?;
    }
    Ok(())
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
    Ok(if list(&openings)?.contains(&id.creating_step().opening) {
        Opened::ToCreate
    } else {
        Opened::Before
    })
}

/// Writes `openings` to `path` as the list of openings not closed cleanly.
fn write_list(path: &Path, openings: &[OpeningId]) -> Result<(), Error> {
    let not_closed_cleanly = openings.iter().map(|opening| hex_of(opening.to_bytes())).collect();
    versioned::write(path, &OpeningsFile { not_closed_cleanly })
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

/// The author file: the author id as 16 hexadecimal digits, as TOML's integers stop at 2⁶³, and the author's name in
/// this document, left out when they gave none (D3098).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthorFile {
    author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
}

/// The replica file: the replica id as 16 hexadecimal digits.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplicaFile {
    replica: String,
}

/// The openings file: the ids as 16 hexadecimal digits each.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpeningsFile {
    not_closed_cleanly: Vec<String>,
}

/// The list kept at `path`, empty when there is none.
fn list(path: &Path) -> Result<Vec<OpeningId>, Error> {
    let Some(file) = versioned::read::<OpeningsFile>(path)? else {
        return Ok(Vec::new());
    };
    file.not_closed_cleanly
        .iter()
        .map(|digits| hex(path, digits).map(OpeningId::from_random))
        .collect()
}

/// The author id and name kept at `path`, or a new id with the name `new_name`, kept there before it is returned.
fn author(
    path: &Path,
    new_name: &str,
    draw: &mut impl FnMut() -> Result<u64, Error>,
) -> Result<(AuthorId, String), Error> {
    if let Some(file) = versioned::read::<AuthorFile>(path)? {
        return Ok((AuthorId(hex(path, &file.author)?), file.name));
    }
    let author = AuthorId(draw()?);
    versioned::write(
        path,
        &AuthorFile {
            author: hex_of(author.0.to_be_bytes()),
            name: new_name.to_owned(),
        },
    )?;
    Ok((author, new_name.to_owned()))
}

/// The replica id kept at `path`, or a new one, kept there before it is returned.
fn replica(path: &Path, draw: &mut impl FnMut() -> Result<u64, Error>) -> Result<[u8; 8], Error> {
    if let Some(file) = versioned::read::<ReplicaFile>(path)? {
        return Ok(hex(path, &file.replica)?.to_be_bytes());
    }
    let replica = draw()?.to_be_bytes();
    versioned::write(
        path,
        &ReplicaFile {
            replica: hex_of(replica),
        },
    )?;
    Ok(replica)
}

/// An id as 16 hexadecimal digits, from its 8 bytes, the most significant first.
fn hex_of(bytes: [u8; 8]) -> String {
    format!("{:016x}", u64::from_be_bytes(bytes))
}

/// The number written as 16 hexadecimal digits in the file at `path`.
fn hex(path: &Path, digits: &str) -> Result<u64, Error> {
    if digits.len() != 16 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return Err(corrupt(path, digits));
    }
    u64::from_str_radix(digits, 16).map_err(|_| corrupt(path, digits))
}

fn corrupt(path: &Path, digits: &str) -> Error {
    Error::Corrupt {
        path: path.to_path_buf(),
        reason: format!("not an id of 16 hexadecimal digits: {digits:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opening_id_on_the_list_is_drawn_again() {
        let folder = std::env::temp_dir().join(format!("claudia-server-redraw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut draws = [7, 5, 5, 9].into_iter();
        let mut draw = || Ok(draws.next().unwrap());
        let mut crashed =
            DocumentFolder::open_drawing(folder.clone(), folder.join("Letter.claudia"), &mut draw).unwrap();
        crashed.add_this_opening().unwrap();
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
        let mut draws = [7, 5, 11, 9].into_iter();
        let mut draw = || Ok(draws.next().unwrap());
        let first = DocumentFolder::open_drawing(folder.clone(), folder.join("Letter.claudia"), &mut draw).unwrap();
        let second = DocumentFolder::open_drawing(folder.clone(), folder.join("Letter.claudia"), &mut draw).unwrap();
        let kept = folder.join(REPLICA).exists();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(first.replica(), 11_u64.to_be_bytes());
        assert_eq!(second.replica(), first.replica());
        assert_ne!(second.opening(), first.opening());
        assert!(kept);
    }

    /// Drawn anew it is another, kept from then on, also when somebody removed the one before (D3227).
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
}
