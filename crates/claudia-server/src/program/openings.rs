//! The openings of a document made on this device (D3074, D3206): whose each was, and whether it closed cleanly. By it the
//! device knows what crash recovery has to release, and tells what it made itself from what the same user made on another
//! device, as a user has one author id everywhere.

use std::path::{Path, PathBuf};

use claudia_core::replication::{AuthorId, OpeningId};
use serde::{Deserialize, Serialize};

use super::versioned;
use crate::Error;

/// The file of the list, in a document's folder.
pub(super) const OPENINGS: &str = "openings.toml";

/// How many openings that closed cleanly are kept: far more than were made since any device was last connected.
const CLOSED_KEPT: usize = 1000;

/// How an opening made here stands. A document opens locked, which begins none (D3267): each begins as somebody signs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum State {
    /// It runs, or crashed and no opening noticed yet.
    Running,
    /// It crashed, and its user has not signed in since, which recovers it.
    Crashed,
    /// It closed cleanly, or was recovered.
    Closed,
}

/// An opening made here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Opening {
    id: OpeningId,
    /// Whose it is; none for the one that is to create the document, until its founder signs in (D3112).
    user: Option<AuthorId>,
    state: State,
}

/// The list, as its file keeps it.
#[derive(Debug)]
pub(super) struct Openings {
    path: PathBuf,
    list: Vec<Opening>,
    /// Whether the document is open, or was as the program crashed: also while nobody is signed in.
    open: bool,
}

/// The file: each opening with its id as 32 hexadecimal digits and its user's as 16, as TOML's integers stop at 2⁶³.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpeningsFile {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    open: bool,
    #[serde(default)]
    openings: Vec<OpeningFile>,
    /// What the list was before a document had users (D3206): passed over, as nobody can sign in to such a document, which is
    /// for the document host to say.
    #[serde(default, rename = "not_closed_cleanly", skip_serializing)]
    _of_an_older_version: Vec<String>,
}

/// One opening in the file.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpeningFile {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    state: State,
}

impl Openings {
    /// The list in the document's folder `folder`; empty when there is none.
    pub(super) fn read(folder: &Path) -> Result<Self, Error> {
        let path = folder.join(OPENINGS);
        let file = versioned::read::<OpeningsFile>(&path)?;
        let (open, openings) = file.map_or_default(|file| (file.open, file.openings));
        let list = openings
            .into_iter()
            .map(|opening| {
                Ok(Opening {
                    id: versioned::opening(&path, &opening.id)?,
                    user: opening
                        .user
                        .map(|user| versioned::hex(&path, &user).map(AuthorId))
                        .transpose()?,
                    state: opening.state,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self { path, list, open })
    }

    /// Whether `opening` was made here.
    pub(super) fn has(&self, opening: OpeningId) -> bool {
        self.list.iter().any(|made| made.id == opening)
    }

    /// Whether `opening` was made here by `user`.
    pub(super) fn has_of(&self, opening: OpeningId, user: AuthorId) -> bool {
        self.list
            .iter()
            .any(|made| made.id == opening && made.user == Some(user))
    }

    /// Those that did not close cleanly, or run.
    pub(super) fn not_closed(&self) -> Vec<OpeningId> {
        self.ids(|made| made.state != State::Closed)
    }

    /// Those of `user` that crashed and wait to be recovered.
    pub(super) fn crashed_of(&self, user: AuthorId) -> Vec<OpeningId> {
        self.ids(|made| made.state == State::Crashed && made.user == Some(user))
    }

    /// Whether the document was open as the program crashed, and it was not opened since.
    pub(super) fn was_left_open(&self) -> bool {
        self.open || self.list.iter().any(|made| made.state == State::Running)
    }

    /// Whether `opening` is some user's.
    pub(super) fn is_somebodys(&self, opening: OpeningId) -> bool {
        self.list.iter().any(|made| made.id == opening && made.user.is_some())
    }

    fn ids(&self, which: impl Fn(&Opening) -> bool) -> Vec<OpeningId> {
        self.list
            .iter()
            .filter(|made| which(made))
            .map(|made| made.id)
            .collect()
    }

    /// The document is open from now on, and `creates`, if any, is the opening that is to create it, nobody's yet.
    pub(super) fn opens(&mut self, creates: Option<OpeningId>) -> Result<(), Error> {
        let mut list = self.list.clone();
        list.extend(creates.filter(|&id| !self.has(id)).map(|id| Opening {
            id,
            user: None,
            state: State::Running,
        }));
        self.keep(true, list)
    }

    /// The document could not be opened: it is open no more, or as it was `left_open`, and `created`, which was to create it, made
    /// nothing.
    pub(super) fn did_not_open(&mut self, left_open: bool, created: Option<OpeningId>) -> Result<(), Error> {
        self.keep(left_open, self.without(created))
    }

    /// `user` signs in: `opening` is theirs, and runs.
    pub(super) fn signed_in(&mut self, opening: OpeningId, user: AuthorId) -> Result<(), Error> {
        let mut list = self.without(Some(opening));
        list.push(Opening {
            id: opening,
            user: Some(user),
            state: State::Running,
        });
        self.keep(self.open, list)
    }

    /// Takes notice of those other than `this` that crashed: they wait for their users.
    pub(super) fn notice_crashed(&mut self, this: OpeningId) -> Result<(), Error> {
        self.change(|made| Opening {
            state: if made.state == State::Running && made.id != this {
                State::Crashed
            } else {
                made.state
            },
            ..made
        })
    }

    /// `closed` are closed: cleanly, or recovered since.
    pub(super) fn close(&mut self, closed: &[OpeningId]) -> Result<(), Error> {
        self.change(|made| Opening {
            state: if closed.contains(&made.id) {
                State::Closed
            } else {
                made.state
            },
            ..made
        })
    }

    /// The document closes cleanly, and with it `opening`, if somebody was signed in.
    pub(super) fn closes(&mut self, opening: Option<OpeningId>) -> Result<(), Error> {
        let list = self.changed(|made| Opening {
            state: if Some(made.id) == opening {
                State::Closed
            } else {
                made.state
            },
            ..made
        });
        self.keep(false, list)
    }

    /// Forgets `opening`, which made nothing.
    pub(super) fn forget(&mut self, opening: OpeningId) -> Result<(), Error> {
        self.keep(self.open, self.without(Some(opening)))
    }

    fn without(&self, gone: Option<OpeningId>) -> Vec<Opening> {
        self.list.iter().copied().filter(|made| Some(made.id) != gone).collect()
    }

    fn change(&mut self, changed: impl Fn(Opening) -> Opening) -> Result<(), Error> {
        self.keep(self.open, self.changed(changed))
    }

    /// Each as `changed` says. One that is nobody's and runs no more made nothing, and goes.
    fn changed(&self, changed: impl Fn(Opening) -> Opening) -> Vec<Opening> {
        let list = self.list.iter().copied().map(changed);
        list.filter(|made| made.user.is_some() || made.state == State::Running)
            .collect()
    }

    /// Keeps whether the document is `open`, and `list`, once both are on the disk, without the oldest of those closed when they are too many. The same is not
    /// written again.
    fn keep(&mut self, open: bool, mut list: Vec<Opening>) -> Result<(), Error> {
        let closed = list.iter().filter(|made| made.state == State::Closed).count();
        let mut too_many = closed.saturating_sub(CLOSED_KEPT);
        list.retain(|made| {
            let goes = made.state == State::Closed && too_many > 0;
            too_many -= usize::from(goes);
            !goes
        });
        if (open, &list) == (self.open, &self.list) {
            return Ok(());
        }
        let openings = list
            .iter()
            .map(|made| OpeningFile {
                id: format!("{:x}", made.id),
                user: made.user.map(|user| versioned::hex_of(user.0.to_be_bytes())),
                state: made.state,
            })
            .collect();
        let file = OpeningsFile {
            open,
            openings,
            _of_an_older_version: Vec::new(),
        };
        versioned::write(&self.path, &file)?;
        (self.open, self.list) = (open, list);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: AuthorId = AuthorId(7);

    fn opening(number: u64) -> OpeningId {
        OpeningId::from_random(number.into())
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let path = std::env::temp_dir().join(format!("claudia-server-openings-{test}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            Self(path)
        }

        fn list(&self) -> Openings {
            Openings::read(&self.0).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_opening_that_crashed_waits_for_its_user_and_one_nobody_signed_in_goes() {
        let folder = Folder::new("crashed");
        let mut list = folder.list();
        list.opens(Some(opening(2))).unwrap();
        list.signed_in(opening(1), ANA).unwrap();
        let mut list = folder.list();
        list.opens(Some(opening(3))).unwrap();
        assert!(list.was_left_open());
        assert_eq!(list.crashed_of(ANA), []);
        list.notice_crashed(opening(3)).unwrap();
        let mut list = folder.list();
        assert_eq!(list.crashed_of(ANA), [opening(1)]);
        assert_eq!(list.crashed_of(AuthorId(8)), []);
        assert_eq!(list.not_closed(), [opening(1), opening(3)]);
        list.close(&[opening(1)]).unwrap();
        let list = folder.list();
        assert_eq!(list.not_closed(), [opening(3)]);
        assert!(list.has_of(opening(1), ANA) && !list.has_of(opening(1), AuthorId(8)));
        assert!(!list.has(opening(2)));
    }

    /// A document that is only passed on begins no opening, and that it crashed is known all the same.
    #[test]
    fn a_document_that_crashed_while_locked_was_left_open_until_it_closes_cleanly() {
        let folder = Folder::new("left-open");
        let mut list = folder.list();
        assert!(!list.was_left_open());
        list.opens(None).unwrap();
        let mut list = folder.list();
        assert!(list.was_left_open() && list.not_closed().is_empty());
        list.did_not_open(true, None).unwrap();
        assert!(folder.list().was_left_open(), "as it was");
        list.closes(None).unwrap();
        let mut list = folder.list();
        assert!(!list.was_left_open());
        list.opens(Some(opening(1))).unwrap();
        list.did_not_open(false, Some(opening(1))).unwrap();
        let mut list = folder.list();
        assert!(!list.was_left_open() && !list.has(opening(1)));
        list.opens(None).unwrap();
        list.signed_in(opening(2), ANA).unwrap();
        list.closes(Some(opening(2))).unwrap();
        let list = folder.list();
        assert!(!list.was_left_open() && list.has_of(opening(2), ANA));
    }

    /// A program before D3267 kept no mark: a running opening says it.
    #[test]
    fn a_list_without_the_mark_tells_a_crash_by_an_opening_that_runs() {
        let folder = Folder::new("no-mark");
        std::fs::create_dir_all(&folder.0).unwrap();
        let running = "format = 1\n[[openings]]\nid = \"00000000000000000000000000000012\"\nstate = \"running\"\n";
        std::fs::write(folder.0.join(OPENINGS), running).unwrap();
        assert!(folder.list().was_left_open());
    }

    #[test]
    fn of_those_closed_only_the_last_thousand_are_kept() {
        let folder = Folder::new("thousand");
        let mut list = folder.list();
        let made = |number| Opening {
            id: opening(number),
            user: Some(ANA),
            state: if number == 1 { State::Crashed } else { State::Closed },
        };
        list.keep(false, (1..=1003).map(made).collect()).unwrap();
        let list = folder.list();
        assert_eq!(list.list.len(), 1001);
        assert!(list.has(opening(1)) && !list.has(opening(3)) && list.has(opening(4)));
    }
}
