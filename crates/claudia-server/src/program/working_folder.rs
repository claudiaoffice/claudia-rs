//! The working folder (D3220, D3222): where this device's documents are, each as one claudia file a person can copy,
//! back up and pass on. The only code that lists the folder; it opens no document.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use claudia_document_file::{JsonLinesStore, ends_whole, first_step};
// The runtime's clock, not the system's, so that a test can move the time on instead of waiting.
use tokio::time::Instant;

use super::{DocumentId, durable, file_names};
use crate::Error;
use crate::error::io_error;

mod several;

pub(crate) use several::{FileOfDocument, SET_ASIDE};

/// The file the program locks in the working folder, hidden where a dot hides a file: never deleted, as another program
/// may be waiting on it (D3084).
const LOCK: &str = ".claudia-lock";

/// How long a file must have stayed the same before it counts, so that one still being copied is not opened half-way
/// (D3225).
const SETTLED_AFTER: Duration = Duration::from_secs(1);

/// The same for a file that ends within a line: a copy that stalls looks so, but also a whole copy made as somebody typed.
const CUT_SHORT_SETTLED_AFTER: Duration = Duration::from_secs(10);

/// How long a file must have been out of sight before it is gone, or given up for a copy of it: a rename under way can hide it
/// from a look, and looks can follow each other closely (D3225).
const GONE_AFTER: Duration = Duration::from_secs(1);

/// How long a document counts as just gone, for windows that ask for it by themselves (D3225).
const JUST_GONE: Duration = Duration::from_secs(5);

/// The working folder, locked for this program until dropped.
pub(crate) struct WorkingFolder {
    path: PathBuf,
    /// Held while the folder is looked at and while a file is made or removed in it, so that neither sees the other half
    /// done. Taken before `files`, never after.
    changing: Mutex<()>,
    /// What is known of the files, held for a moment only: never while the disk is read.
    files: Mutex<Files>,
    /// Held open for the lock; the system releases it when the program ends, a crash included.
    _lock: File,
}

/// What is known of the claudia files in the folder.
#[derive(Default)]
struct Files {
    /// Each document's file.
    here: BTreeMap<DocumentId, Here>,
    /// Every claudia file as last looked at, so that one that stayed the same is not read again.
    seen: BTreeMap<PathBuf, Seen>,
    /// The documents of which a file is there that does not count yet.
    coming: BTreeSet<DocumentId>,
    /// The documents whose file went, and when; until one comes back.
    gone: BTreeMap<DocumentId, Instant>,
    /// The documents with several files, none of them in use: no document host opens one until the person has chosen
    /// (D3229).
    undecided: BTreeSet<DocumentId>,
    /// The documents of which the log said that there are two files.
    twice: BTreeSet<DocumentId>,
    /// Whether the folder was looked at before: the first time, every file counts at once.
    looked: bool,
}

/// A document's file.
#[derive(Debug, Clone)]
struct Here {
    path: PathBuf,
    stamp: Option<Stamp>,
    /// Whether its document host vouches for it as it is, or need not yet.
    vouched: bool,
    /// Whether it may be opened: it is not being written to.
    settled: bool,
    /// Since when no look has found it, if the last did not.
    missed_since: Option<Instant>,
}

/// By what a file that changed is told from one that did not, without reading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    length: u64,
    modified: Option<SystemTime>,
    /// The file itself, whatever its name, where the system says it.
    identity: Option<(u64, u64)>,
}

impl Stamp {
    /// The stamp of the file at `path`; `None` when there is none, or it cannot be told.
    fn of(path: &Path) -> Option<Self> {
        let file = std::fs::metadata(path).ok()?;
        file.is_file().then(|| Self {
            length: file.len(),
            modified: file.modified().ok(),
            identity: identity(&file),
        })
    }
}

#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as on Windows, which does not say it"
)]
fn identity(file: &std::fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((file.dev(), file.ino()))
}

#[cfg(not(unix))]
fn identity(_file: &std::fs::Metadata) -> Option<(u64, u64)> {
    None
}

/// A claudia file as last looked at.
#[derive(Debug, Clone)]
struct Seen {
    stamp: Stamp,
    /// Since when it has been so.
    since: Instant,
    /// Whether it was so at the first look, where every file counts at once.
    from_the_start: bool,
    /// The document in it, by its first step; `None` when it has no step, or cannot be read.
    document: Option<DocumentId>,
    /// Whether it cannot be read: it is tried again at each look.
    unreadable: bool,
    /// Whether that is because an older version of claudia made it.
    older: bool,
}

/// How the file of a document stands in the working folder, as last looked at: always exactly one of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FileInFolder {
    /// It is there and may be opened.
    Ready(FileNow),
    /// It is still being written to, or out of sight for a moment, as in the middle of a rename. With the file when it is in
    /// its place and changed: its document host can say whether it wrote that itself.
    Changing(Option<FileNow>),
    /// There are several, none of them in use: the person has yet to choose one (D3229).
    Undecided,
    /// It went a moment ago.
    JustGone,
    /// It went earlier in this run.
    Gone,
    /// None was seen in this run: not the same as gone, as a first replica waits for a document that has no file yet.
    NotHere,
}

/// A document's file as last looked at, to ask its document host about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileNow {
    /// Where it is.
    pub(crate) path: PathBuf,
    /// Whether a document host vouches for it as it is: it opened it so, or tried to, or wrote it so.
    pub(crate) vouched: bool,
    /// By what it is known whether it has changed.
    pub(crate) stamp: Option<Stamp>,
}

impl FileNow {
    /// Whether the file is still as the last look, or claudia's making it, found it.
    fn is_as_seen(&self) -> bool {
        self.stamp.is_some() && Stamp::of(&self.path) == self.stamp
    }
}

/// What the last document host of a document said of its file, for [`WorkingFolder::take_to_open`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LastHost {
    /// Nothing: there was none, or it ended for another reason.
    SaidNothing,
    /// That somebody else changed it, which it can find before a look does.
    FoundItChanged,
    /// That it cannot be opened.
    CouldNotOpenIt,
}

/// Why a document's file is not to be opened now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotToOpen {
    /// There is no other than the one that could not be opened.
    NoOther,
    /// There are several, none of them in use (D3229).
    Several,
    /// The document's file is changing, or out of sight for a moment.
    Changing,
    /// The document had no file, and one that is still being written comes.
    Coming,
    /// It went a moment ago.
    JustGone,
    /// There is none.
    NotHere,
}

impl Files {
    /// How the file of the document `id` stands.
    fn of(&self, id: DocumentId) -> FileInFolder {
        if self.undecided.contains(&id) {
            return FileInFolder::Undecided;
        }
        if let Some(here) = self.here.get(&id) {
            let file = FileNow {
                path: here.path.clone(),
                vouched: here.vouched,
                stamp: here.stamp,
            };
            return match here.missed_since {
                Some(_) => FileInFolder::Changing(None),
                None if here.settled => FileInFolder::Ready(file),
                None => FileInFolder::Changing(Some(file)),
            };
        }
        // Before whether one went: another that comes takes its place.
        if self.coming.contains(&id) {
            return FileInFolder::Changing(None);
        }
        match self.gone.get(&id) {
            Some(gone) if gone.elapsed() < JUST_GONE => FileInFolder::JustGone,
            Some(_) => FileInFolder::Gone,
            None => FileInFolder::NotHere,
        }
    }
}

impl std::fmt::Debug for WorkingFolder {
    /// Leaves the documents' files out, which have the documents' names, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkingFolder")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl WorkingFolder {
    /// Locks the working folder at `path`, made if it is missing. No document in it is known until it is
    /// [looked at](Self::look).
    ///
    /// # Errors
    ///
    /// [`Error::WorkingFolderLocked`] when another program holds it; otherwise when the folder or its lock cannot be
    /// made.
    pub(crate) fn lock(path: PathBuf) -> Result<Self, Error> {
        durable::make_folder(&path)?;
        let Some(lock) = durable::lock(&path.join(LOCK))? else {
            return Err(Error::WorkingFolderLocked { path });
        };
        Ok(Self {
            path,
            changing: Mutex::default(),
            files: Mutex::default(),
            _lock: lock,
        })
    }

    /// The folder itself.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Where the file of the document `id` is, as last known.
    pub(crate) fn file_of(&self, id: DocumentId) -> Option<PathBuf> {
        self.files().here.get(&id).map(|here| here.path.clone())
    }

    /// How the file of the document `id` stands, as last looked at. Changes nothing.
    pub(crate) fn file_in_folder(&self, id: DocumentId) -> FileInFolder {
        self.files().of(id)
    }

    /// Takes the file of the document `id` to open it, and vouches for it, so that one that cannot be opened is not tried again
    /// at every look. `last` is what the document's last document host said of its file.
    ///
    /// # Errors
    ///
    /// Why it is not to be opened now; nothing is changed then.
    pub(crate) fn take_to_open(&self, id: DocumentId, last: LastHost) -> Result<(), NotToOpen> {
        let (stands, vouched) = {
            let files = self.files();
            (files.of(id), files.here.get(&id).map(|here| here.vouched))
        };
        if last == LastHost::CouldNotOpenIt && vouched != Some(false) {
            return Err(NotToOpen::NoOther);
        }
        let file = match stands {
            FileInFolder::Ready(file) => file,
            FileInFolder::Changing(_) if vouched.is_none() => return Err(NotToOpen::Coming),
            FileInFolder::Changing(_) => return Err(NotToOpen::Changing),
            FileInFolder::Undecided => return Err(NotToOpen::Several),
            FileInFolder::JustGone => return Err(NotToOpen::JustGone),
            FileInFolder::Gone | FileInFolder::NotHere => return Err(NotToOpen::NotHere),
        };
        // Also while the whole working folder is away: opening it would fail, and be taken for a file that cannot be opened,
        // though it comes back as it was. What a document host found changed before a look did may be half a copy; any other
        // is not checked, as claudia itself may have written to it since the look.
        let may_be_opened = match last {
            LastHost::FoundItChanged => file.is_as_seen(),
            LastHost::SaidNothing | LastHost::CouldNotOpenIt => file.path.exists(),
        };
        if !may_be_opened {
            return Err(NotToOpen::Changing);
        }
        self.vouch(id, &file);
        Ok(())
    }

    /// Keeps that the file of the document `id` is known as `file` says: its document host wrote it so, or opens it so.
    /// Passed over when it changed again meanwhile.
    pub(crate) fn vouch(&self, id: DocumentId, file: &FileNow) {
        let mut files = self.files();
        if let Some(here) = files.here.get_mut(&id)
            && (&here.path, here.stamp) == (&file.path, file.stamp)
        {
            here.vouched = true;
            here.settled = true;
        }
    }

    /// Looks at the folder: finds the document in each claudia file directly in it, by its first step (D3110), and what came,
    /// changed, moved and went since the last look (D3225). A new file counts once it has stayed the same for a while; at
    /// the first look every file does. A file that names no document is passed over, and said in the log. Of two files of
    /// one document the one known stays, else the one is taken that `last_worked_on` names, else none: it is undecided (D3229).
    ///
    /// # Errors
    ///
    /// When the folder cannot be read; what is known of it then stays.
    pub(crate) fn look(&self, last_worked_on: impl Fn(DocumentId) -> Option<String>) -> Result<(), Error> {
        let _changing = self.changing();
        // Copied, so that what is known can be asked for while the disk is read.
        let (before, first) = {
            let files = self.files();
            (files.seen.clone(), !files.looked)
        };
        let seen = self.see(&before, first)?;
        let mut found: BTreeMap<DocumentId, Vec<PathBuf>> = BTreeMap::new();
        for (path, file) in &seen {
            if let Some(id) = file.document {
                found.entry(id).or_default().push(path.clone());
            }
        }
        let known = self.files().here.clone();
        let mut coming = BTreeSet::new();
        let mut here = BTreeMap::new();
        let mut gone = Vec::new();
        let mut undecided = BTreeSet::new();
        for (&id, file) in &known {
            let paths = found.get(&id).map_or(&[][..], Vec::as_slice);
            match follow(id, file, &before, &seen, paths) {
                Some(followed) => {
                    if followed.missed_since.is_some() {
                        coming.insert(id);
                    }
                    here.insert(id, followed);
                }
                None if paths.len() > 1 => {
                    undecided.insert(id);
                }
                None => gone.push(id),
            }
        }
        for (&id, paths) in found.iter().filter(|(id, _)| !known.contains_key(id)) {
            let used = last_worked_on(id);
            let is_used = |path: &&PathBuf| path.file_name().and_then(|name| name.to_str()) == used.as_deref();
            let only = || if let [only] = &paths[..] { Some(only) } else { None };
            // One still being copied counts too: the first of ten to arrive whole is not the one chosen.
            let Some(path) = paths.iter().find(is_used).or_else(only) else {
                undecided.insert(id);
                continue;
            };
            let file = &seen[path];
            if is_settled(path, file) {
                here.insert(
                    id,
                    Here {
                        path: path.clone(),
                        stamp: Some(file.stamp),
                        vouched: false,
                        settled: true,
                        missed_since: None,
                    },
                );
            } else {
                coming.insert(id);
            }
        }
        let mut files = self.files();
        for (&id, _) in found.iter().filter(|(_, paths)| paths.len() > 1) {
            if files.twice.insert(id) {
                tracing::warn!("two claudia files hold one document; claudia works on one of them");
            }
        }
        files
            .twice
            .retain(|id| found.get(id).is_some_and(|paths| paths.len() > 1));
        files.gone.extend(gone.into_iter().map(|id| (id, Instant::now())));
        files.gone.retain(|id, _| !here.contains_key(id));
        files.here = here;
        files.coming = coming;
        files.undecided = undecided;
        files.seen = seen;
        files.looked = true;
        Ok(())
    }

    /// Every claudia file directly in the folder, at the `first` look or a later one; one that stayed the same since `before`
    /// is not read again.
    fn see(&self, before: &BTreeMap<PathBuf, Seen>, first: bool) -> Result<BTreeMap<PathBuf, Seen>, Error> {
        let mut seen = BTreeMap::new();
        for name in names_in(&self.path)? {
            let path = self.path.join(&name);
            if !file_names::is_claudia_file(&name) {
                continue;
            }
            let Some(stamp) = Stamp::of(&path) else {
                continue;
            };
            let same = before.get(&path).filter(|file| file.stamp == stamp);
            if let Some(file) = same.filter(|file| !file.unreadable) {
                seen.insert(path, file.clone());
                continue;
            }
            let step = first_step(&path);
            // Not its name, nor the error, which holds it: a document's name is its author's own words (§6). Said once.
            match &step {
                Err(claudia_document_file::Error::OlderFormat { .. }) if same.is_none() => {
                    tracing::warn!("a claudia file that an older version of claudia made is passed over");
                }
                Err(_) if same.is_none() => tracing::warn!("a claudia file that cannot be read is passed over"),
                _ => {}
            }
            let older = matches!(step, Err(claudia_document_file::Error::OlderFormat { .. }));
            let file = Seen {
                older,
                stamp,
                since: same.map_or_else(Instant::now, |file| file.since),
                from_the_start: first || same.is_some_and(|file| file.from_the_start),
                unreadable: step.is_err(),
                document: step.ok().flatten().map(DocumentId::of_creating_step),
            };
            seen.insert(path, file);
        }
        Ok(seen)
    }

    /// What the files are called that an older version of claudia made, without the ending, in order: nobody can open them.
    pub(crate) fn made_by_older_versions(&self) -> Vec<String> {
        let files = self.files();
        let older = files.seen.iter().filter(|(_, file)| file.older);
        older
            .filter_map(|(path, _)| Some(path.file_stem()?.to_string_lossy().into_owned()))
            .collect()
    }

    /// The documents known to be here, in the order of their ids.
    pub(crate) fn ids(&self) -> Vec<DocumentId> {
        self.files().here.keys().copied().collect()
    }

    /// Makes the file of the new document `id`, called `name`, with no step in it: under the first free name, never
    /// over a file already there (D3221). `before` is told each name before a file of it is made.
    ///
    /// # Errors
    ///
    /// When the folder cannot be read or written, or `before` fails; then no file is left.
    pub(crate) fn make(
        &self,
        id: DocumentId,
        name: &str,
        mut before: impl FnMut(&str) -> Result<(), Error>,
    ) -> Result<PathBuf, Error> {
        let _changing = self.changing();
        let taken: BTreeSet<String> = names_in(&self.path)?
            .iter()
            .map(|name| file_names::compared(name))
            .collect();
        let mut number = 0;
        loop {
            number += 1;
            let file_name = file_names::numbered(name, number);
            if taken.contains(&file_names::compared(&file_name)) {
                continue;
            }
            before(&file_name)?;
            let path = self.path.join(&file_name);
            match JsonLinesStore::make(&path) {
                Ok(()) => {
                    let made = Here {
                        path: path.clone(),
                        stamp: Stamp::of(&path),
                        vouched: true,
                        settled: true,
                        missed_since: None,
                    };
                    let mut files = self.files();
                    files.here.insert(id, made);
                    files.gone.remove(&id);
                    return Ok(path);
                }
                // Taken since, or by a name this file system holds for the same.
                Err(claudia_document_file::Error::Io { source, .. })
                    if source.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    remove_if_empty(&path);
                    return Err(Error::Document(Box::new(error)));
                }
            }
        }
    }

    /// Forgets the document `id`, whose create failed, and removes its file if it still holds nothing. Whether none is
    /// left.
    pub(crate) fn unmake(&self, id: DocumentId) -> bool {
        let _changing = self.changing();
        let Some(Here { path, .. }) = self.files().here.remove(&id) else {
            return true;
        };
        remove_if_empty(&path);
        matches!(path.try_exists(), Ok(false))
    }

    /// Whether something is called `file_name` here, or it cannot be told.
    pub(crate) fn has(&self, file_name: &str) -> bool {
        !matches!(self.path.join(file_name).try_exists(), Ok(false))
    }

    /// Whether a file called `file_name`, if there is one, can be read as a claudia file.
    ///
    /// # Errors
    ///
    /// Why it cannot.
    pub(crate) fn can_be_read(&self, file_name: &str) -> Result<(), Error> {
        if !self.has(file_name) {
            return Ok(());
        }
        first_step(&self.path.join(file_name))
            .map(|_| ())
            .map_err(|error| Error::Document(Box::new(error)))
    }

    /// Removes the file called `file_name`, if it is a claudia file with nothing in it, as a create or a fetch that did not
    /// finish leaves one (D3224); one with no byte in it only if it `may_have_no_byte`. Whether it was one.
    pub(crate) fn sweep(&self, file_name: &str, may_have_no_byte: bool) -> bool {
        let path = self.path.join(file_name);
        if !may_have_no_byte && std::fs::metadata(&path).is_ok_and(|file| file.len() == 0) {
            return false;
        }
        let held_nothing = matches!(first_step(&path), Ok(None));
        remove_if_empty(&path);
        held_nothing
    }

    /// What is known of the files, also after a thread panicked holding it: each change to it is whole.
    fn files(&self) -> MutexGuard<'_, Files> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// That nobody else looks at the folder or makes a file in it, until dropped.
    fn changing(&self) -> MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The file `known` of the document `id` at a look that found the files `seen`, those of the document at `paths`, after one
/// that found `before`; `None` when it is gone, also when several copies of it stay, of which the person chooses (D3229).
fn follow(
    id: DocumentId,
    known: &Here,
    before: &BTreeMap<PathBuf, Seen>,
    seen: &BTreeMap<PathBuf, Seen>,
    paths: &[PathBuf],
) -> Option<Here> {
    let mut now = known.clone();
    now.missed_since = None;
    // One with no step yet is being made here, or written over; one that cannot be read is not gone.
    let in_place = seen
        .get(&known.path)
        .filter(|file| file.document.is_none_or(|document| document == id));
    if let Some(file) = in_place {
        if known.stamp != Some(file.stamp) {
            now.stamp = Some(file.stamp);
            now.vouched = false;
            now.settled = false;
        }
        now.settled = now.settled || is_settled(&known.path, file);
        return Some(now);
    }
    let missed_since = known.missed_since.unwrap_or_else(Instant::now);
    let is_away = missed_since.elapsed() >= GONE_AFTER;
    // The same file under another name was only renamed. The same document in another file is a copy, which settles first.
    // Where the system does not say which file it is, as on Windows, a copy that keeps its time has the same stamp: one
    // that lay there at the look before is no rename.
    let renamed = paths.iter().find(|path| {
        let stamp = seen[*path].stamp;
        Some(stamp) == known.stamp && (stamp.identity.is_some() || !before.contains_key(*path))
    });
    if renamed.is_none() && is_away && paths.len() > 1 {
        return None;
    }
    let copy = || paths.iter().find(|path| is_away && is_settled(path, &seen[*path]));
    if let Some(path) = renamed.or_else(copy) {
        return Some(Here {
            path: path.clone(),
            stamp: Some(seen[path].stamp),
            vouched: false,
            settled: true,
            missed_since: None,
        });
    }
    now.missed_since = Some(missed_since);
    (!is_away || !paths.is_empty()).then_some(now)
}

/// Whether `file`, at `path`, has stayed the same for long enough to count (D3225).
fn is_settled(path: &Path, file: &Seen) -> bool {
    let same_for = file.since.elapsed();
    file.from_the_start
        || same_for >= CUT_SHORT_SETTLED_AFTER
        || same_for >= SETTLED_AFTER && matches!(ends_whole(path), Ok(true))
}

/// The names of everything directly in `folder`, in order. A name that is not UTF-8 comes with its odd characters
/// replaced: it is still taken, and no file is found under it.
fn names_in(folder: &Path) -> Result<Vec<String>, Error> {
    let mut names = std::fs::read_dir(folder)
        .map_err(io_error(folder))?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(io_error(folder))?;
    names.sort();
    Ok(names)
}

/// Removes the document's file at `path` if it has no step: a file with anything a person could miss is never removed.
fn remove_if_empty(path: &Path) {
    if matches!(first_step(path), Ok(None)) && std::fs::remove_file(path).is_err() {
        // Not the file, whose name is the document's (§6).
        tracing::warn!("a claudia file with nothing in it could not be removed");
    }
}

#[cfg(test)]
mod tests {
    use claudia_core::replication::{Dot, OpeningId};

    use super::*;

    /// Must not break: E18.13. On Windows a backup keeps the time of the file it was copied from, and the system does not say
    /// which file is which: one that lies beside a file out of sight for a moment is not taken for it, renamed. One that
    /// was not there before is.
    #[test]
    fn must_not_break_a_copy_that_looks_the_same_is_not_taken_for_a_renamed_file() {
        let id = DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        });
        let (file, copy) = (PathBuf::from("Thesis.claudia"), PathBuf::from("Backup.claudia"));
        let looks = |identity| Seen {
            stamp: Stamp {
                length: 5,
                modified: None,
                identity,
            },
            since: Instant::now(),
            from_the_start: false,
            document: Some(id),
            unreadable: false,
            older: false,
        };
        let followed = |identity, before: &[&PathBuf]| {
            let known = Here {
                path: file.clone(),
                stamp: Some(looks(identity).stamp),
                vouched: true,
                settled: true,
                missed_since: None,
            };
            let before = before.iter().map(|&path| (path.clone(), looks(identity))).collect();
            let seen = BTreeMap::from([(copy.clone(), looks(identity))]);
            follow(id, &known, &before, &seen, std::slice::from_ref(&copy)).unwrap()
        };
        let missed = followed(None, &[&file, &copy]);
        assert_eq!((&missed.path, missed.missed_since.is_some()), (&file, true));
        assert_eq!(followed(None, &[&file]).path, copy, "renamed");
        // Renamed over a copy, where the system says that it is the same file.
        assert_eq!(followed(Some((1, 2)), &[&file, &copy]).path, copy);
    }

    /// Every way a document's file can stand, with everything its last document host can have said of it: whether it is taken to
    /// be opened, or why not. Only one that is taken is vouched for.
    #[tokio::test(start_paused = true)]
    async fn a_file_is_taken_to_be_opened_only_when_it_is_ready() {
        let path = std::env::temp_dir().join(format!("claudia-server-taken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let folder = WorkingFolder::lock(path.join("Claudia")).unwrap();
        let id = DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        });
        let file = folder.path().join("Thesis.claudia");
        std::fs::write(&file, "as it was seen").unwrap();
        let here = |vouched, settled, missed: bool| Files {
            here: BTreeMap::from([(
                id,
                Here {
                    path: file.clone(),
                    stamp: Stamp::of(&file),
                    vouched,
                    settled,
                    missed_since: missed.then(Instant::now),
                },
            )]),
            // A look counts one it missed among those that come.
            coming: missed.then_some(id).into_iter().collect(),
            ..Files::default()
        };
        // Its stamp is another than the file's now, as after claudia, or somebody else, wrote to it since the look.
        let written_since = |vouched| {
            let mut files = here(vouched, true, false);
            files.here.get_mut(&id).unwrap().stamp.as_mut().unwrap().length += 1;
            files
        };
        let away = |vouched| {
            let mut files = here(vouched, true, false);
            files.here.get_mut(&id).unwrap().path = folder.path().join("Away.claudia");
            files
        };
        let gone = |ago, comes: bool| Files {
            gone: BTreeMap::from([(id, Instant::now() - ago)]),
            coming: comes.then_some(id).into_iter().collect(),
            ..Files::default()
        };
        let coming = Files {
            coming: BTreeSet::from([id]),
            ..Files::default()
        };
        let undecided = Files {
            undecided: BTreeSet::from([id]),
            ..Files::default()
        };
        tokio::time::advance(JUST_GONE).await;
        let just = JUST_GONE.checked_sub(Duration::from_millis(1)).unwrap();
        let no = |why| [Err(why), Err(why), Err(NotToOpen::NoOther)];
        let changing = Err(NotToOpen::Changing);
        let no_other = Err(NotToOpen::NoOther);
        // For a last document host that said nothing, that found the file changed, and that could not open it.
        for (case, files, expected) in [
            ("ready", here(true, true, false), [Ok(()), Ok(()), no_other]),
            ("ready, another", here(false, true, false), [Ok(()), Ok(()), Ok(())]),
            ("written since", written_since(true), [Ok(()), changing, no_other]),
            (
                "another, written since",
                written_since(false),
                [Ok(()), changing, Ok(())],
            ),
            ("away since", away(true), [changing, changing, no_other]),
            ("another, away since", away(false), [changing; 3]),
            ("changed", here(false, false, false), [changing; 3]),
            ("out of sight", here(true, true, true), no(NotToOpen::Changing)),
            ("another, out of sight", here(false, true, true), [changing; 3]),
            ("coming", coming, no(NotToOpen::Coming)),
            ("gone, another coming", gone(JUST_GONE, true), no(NotToOpen::Coming)),
            ("undecided", undecided, no(NotToOpen::Several)),
            ("just gone", gone(just, false), no(NotToOpen::JustGone)),
            ("gone", gone(JUST_GONE, false), no(NotToOpen::NotHere)),
            ("not here", Files::default(), no(NotToOpen::NotHere)),
        ] {
            let known = files.here.get(&id).cloned();
            *folder.files() = files;
            let hosts = [
                LastHost::SaidNothing,
                LastHost::FoundItChanged,
                LastHost::CouldNotOpenIt,
            ];
            for (last, expected) in hosts.into_iter().zip(expected) {
                // As it was, not vouched for by the one before.
                folder.files().here.extend(known.clone().map(|here| (id, here)));
                assert_eq!(folder.take_to_open(id, last), expected, "{case}, {last:?}");
                let vouched = folder.files().here.get(&id).map(|here| here.vouched);
                let before = known.as_ref().map(|here| here.vouched);
                assert_eq!(
                    vouched,
                    before.map(|before| before || expected.is_ok()),
                    "{case}, {last:?}"
                );
            }
        }
        std::fs::remove_dir_all(&path).unwrap();
    }

    /// Each document's file stands in exactly one way, whatever else is known of it.
    #[tokio::test(start_paused = true)]
    async fn a_file_stands_in_exactly_one_way() {
        let id = DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        });
        let known = |settled, missed: bool| Files {
            here: BTreeMap::from([(
                id,
                Here {
                    path: PathBuf::from("Thesis.claudia"),
                    stamp: None,
                    vouched: false,
                    settled,
                    missed_since: missed.then(Instant::now),
                },
            )]),
            ..Files::default()
        };
        let file = FileNow {
            path: PathBuf::from("Thesis.claudia"),
            vouched: false,
            stamp: None,
        };
        assert_eq!(known(true, false).of(id), FileInFolder::Ready(file.clone()));
        assert_eq!(known(false, false).of(id), FileInFolder::Changing(Some(file)));
        assert_eq!(known(true, true).of(id), FileInFolder::Changing(None), "out of sight");
        let mut files = Files::default();
        assert_eq!(files.of(id), FileInFolder::NotHere);
        files.gone.insert(id, Instant::now());
        assert_eq!(files.of(id), FileInFolder::JustGone);
        tokio::time::advance(JUST_GONE).await;
        assert_eq!(files.of(id), FileInFolder::Gone);
        files.coming.insert(id);
        assert_eq!(files.of(id), FileInFolder::Changing(None), "another comes");
        files.undecided.insert(id);
        assert_eq!(files.of(id), FileInFolder::Undecided);
    }

    /// A name that is taken only once the folder was listed, or that the file system holds for another's, is passed over
    /// too; any other failure is said.
    #[test]
    fn a_name_taken_meanwhile_is_passed_over_and_another_failure_is_said() {
        let path = std::env::temp_dir().join(format!("claudia-server-working-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let folder = WorkingFolder::lock(path.join("Claudia")).unwrap();
        let id = DocumentId::of_creating_step(Dot {
            opening: OpeningId::from_random(7),
            counter: 1,
        });
        let taken = folder.path().join("Thesis.claudia");
        let made = folder.make(id, "Thesis", |name| {
            if name == "Thesis.claudia" {
                std::fs::write(&taken, "Ana's own").unwrap();
            }
            Ok(())
        });
        assert_eq!(made.unwrap(), folder.path().join("Thesis 2.claudia"));
        assert_eq!(std::fs::read(&taken).unwrap(), b"Ana's own");
        // The folder goes away before the file is made.
        let away = path.join("away");
        let mut tries = 0;
        let failed = folder.make(id, "Letter", |_| {
            tries += 1;
            std::fs::rename(folder.path(), &away).map_err(io_error(&away))
        });
        std::fs::remove_dir_all(&path).unwrap();
        // Windows does not rename a folder with an open file in it: then that is what failed.
        assert!(
            matches!(failed, Err(Error::Document(_) | Error::Io { .. })),
            "{failed:?}"
        );
        assert_eq!(tries, 1, "no other name is tried");
    }
}
