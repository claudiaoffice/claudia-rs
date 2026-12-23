//! What the program keeps beside a document's file (D3074, D3082, D3086): the author id, drawn once per author and
//! document, the replica id, drawn once per device and document (D3162), and the list of the openings not closed
//! cleanly, which crash recovery (Taiga #1045) releases; where the author works (Taiga #1063); and where the document's
//! file and its saved session are.

use std::path::{Path, PathBuf};

use claudia_core::replication::{AuthorId, OpeningId};
use serde::{Deserialize, Serialize};

use super::place::{AuthorPlace, PLACE};
use super::{DocumentId, durable, random, versioned};
use crate::Error;
use crate::error::io_error;

/// The file of the author id, in a document's folder.
const AUTHOR: &str = "author.toml";

/// The document's file, in a document's folder: its store, one file of JSON Lines, the one that travels (D3086, D3087).
pub(crate) const FILE: &str = "document.jsonl";

/// The file of the saved session, beside the document's file and never in it (D3088).
const SESSION: &str = "session";

/// The file of the replica id, in a document's folder, beside the document's file and never in it, so that it stays
/// behind when the file travels (D3162).
const REPLICA: &str = "replica.toml";

/// The file of the list of openings not closed cleanly, in a document's folder.
const OPENINGS: &str = "openings.toml";

/// A document's folder, `<data>/documents/<id>/`, as one opening of its replica sees it.
pub struct DocumentFolder {
    folder: PathBuf,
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
    /// Leaves the author's name out, so that it reaches no log (coding standards §6).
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
    /// Opens the folder for a new opening of its replica: reads its author id, or draws one and keeps it when there
    /// is none, and draws a new opening id, never used before.
    ///
    /// # Errors
    ///
    /// When a file cannot be read or written, is of a newer format, or is not what this program writes, or the
    /// system gives no random numbers.
    pub fn open(folder: impl Into<PathBuf>) -> Result<Self, Error> {
        Self::open_drawing(folder.into(), &mut random::draw)
    }

    /// Opens the folder as [`open`](Self::open) does, with the random numbers `draw` gives.
    fn open_drawing(folder: PathBuf, draw: &mut impl FnMut() -> Result<u64, Error>) -> Result<Self, Error> {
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
            id: None,
            author,
            author_name,
            replica,
            opening,
            list,
        })
    }

    /// Makes the folder of the new document `id` at `folder`, which must not exist, for the opening that creates the
    /// document: the one of its creating step, whose dot is the id (D3055, D3110). Draws the author id and keeps it,
    /// with the name `author_name` if it is not empty (D3098), before the store is first made (D3086); the list of openings not closed cleanly is empty.
    ///
    /// # Errors
    ///
    /// When the folder exists already, so that no document is ever created in another's folder; when it or the
    /// author file cannot be made, or the system gives no random numbers.
    pub(crate) fn create(folder: PathBuf, id: DocumentId, author_name: &str) -> Result<Self, Error> {
        Self::create_drawing(folder, id, author_name, &mut random::draw)
    }

    /// Makes the folder as [`create`](Self::create) does, with the random numbers `draw` gives.
    fn create_drawing(
        folder: PathBuf,
        id: DocumentId,
        author_name: &str,
        draw: &mut impl FnMut() -> Result<u64, Error>,
    ) -> Result<Self, Error> {
        let documents = folder.parent().unwrap_or(&folder);
        durable::make_folder(documents)?;
        // Not `make_folder`: making a folder that exists fails, which no other way of making it does.
        std::fs::create_dir(&folder).map_err(io_error(&folder))?;
        let made = durable::sync_folder(documents)
            .map_err(io_error(documents))
            .and_then(|()| author(&folder.join(AUTHOR), author_name, draw))
            .and_then(|(author, _)| Ok((author, replica(&folder.join(REPLICA), draw)?)));
        let (author, replica) = match made {
            Ok(made) => made,
            Err(error) => {
                // Made by this call, so removed by it: no folder is left without a document (D3112).
                if std::fs::remove_dir_all(&folder).is_err() {
                    // Not the folder, which names the document (coding standards §6).
                    tracing::warn!("the folder of a document that could not be created could not be removed");
                }
                return Err(error);
            }
        };
        Ok(Self {
            folder,
            id: Some(id),
            author,
            author_name: author_name.to_owned(),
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

    /// The folder itself.
    pub(crate) fn path(&self) -> &Path {
        &self.folder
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
        self.folder.join(FILE)
    }

    /// The file of the saved session, beside the document's file, which the store opened on that file keeps (D3088).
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

    /// Writes `list` as the list, and keeps it once it is on the disk.
    fn keep(&mut self, list: Vec<OpeningId>) -> Result<(), Error> {
        let file = OpeningsFile {
            not_closed_cleanly: list.iter().map(|opening| hex_of(opening.to_bytes())).collect(),
        };
        versioned::write(&self.folder.join(OPENINGS), &file)?;
        self.list = list;
        Ok(())
    }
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
        let mut crashed = DocumentFolder::open_drawing(folder.clone(), &mut draw).unwrap();
        crashed.add_this_opening().unwrap();
        let next = DocumentFolder::open_drawing(folder.clone(), &mut draw).unwrap();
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
        let first = DocumentFolder::open_drawing(folder.clone(), &mut draw).unwrap();
        let second = DocumentFolder::open_drawing(folder.clone(), &mut draw).unwrap();
        let kept = folder.join(REPLICA).exists();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(first.replica(), 11_u64.to_be_bytes());
        assert_eq!(second.replica(), first.replica());
        assert_ne!(second.opening(), first.opening());
        assert!(kept);
    }

    #[test]
    fn a_folder_whose_author_cannot_be_drawn_is_not_left_made() {
        let folder = std::env::temp_dir().join(format!("claudia-server-create-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let id = DocumentId::of_creating_step(claudia_core::replication::Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        });
        let mut draw = || Err(Error::NoRandomness(getrandom::Error::UNSUPPORTED));
        let refused = DocumentFolder::create_drawing(folder.join("document"), id, "", &mut draw);
        let left = folder.join("document").exists();
        let _ = std::fs::remove_dir_all(&folder);
        assert!(matches!(refused, Err(Error::NoRandomness(_))));
        assert!(!left);
    }
}
