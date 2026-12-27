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

/// How an opening made here stands.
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
    /// Who signed in in it; none while the document was locked, in which case it made nothing.
    user: Option<AuthorId>,
    state: State,
}

/// The list, as its file keeps it.
#[derive(Debug)]
pub(super) struct Openings {
    path: PathBuf,
    list: Vec<Opening>,
}

/// The file: each opening with its ids as 16 hexadecimal digits, as TOML's integers stop at 2⁶³.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpeningsFile {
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
        let list = file
            .map_or_else(Vec::new, |file| file.openings)
            .into_iter()
            .map(|opening| {
                Ok(Opening {
                    id: OpeningId::from_random(versioned::hex(&path, &opening.id)?),
                    user: opening
                        .user
                        .map(|user| versioned::hex(&path, &user).map(AuthorId))
                        .transpose()?,
                    state: opening.state,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self { path, list })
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

    /// Whether one other than `this` crashed since an opening last noticed.
    pub(super) fn just_crashed(&self, this: OpeningId) -> bool {
        self.list
            .iter()
            .any(|made| made.state == State::Running && made.id != this)
    }

    fn ids(&self, which: impl Fn(&Opening) -> bool) -> Vec<OpeningId> {
        self.list
            .iter()
            .filter(|made| which(made))
            .map(|made| made.id)
            .collect()
    }

    /// Adds `opening`, which runs, and is nobody's yet. Adding it again changes nothing.
    pub(super) fn add(&mut self, opening: OpeningId) -> Result<(), Error> {
        if self.has(opening) {
            return Ok(());
        }
        let mut list = self.list.clone();
        list.push(Opening {
            id: opening,
            user: None,
            state: State::Running,
        });
        self.keep(list)
    }

    /// `user` signed in in `opening`.
    pub(super) fn signed_in(&mut self, opening: OpeningId, user: AuthorId) -> Result<(), Error> {
        self.change(|made| Opening {
            user: if made.id == opening { Some(user) } else { made.user },
            ..made
        })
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

    /// Forgets `opening`, which made nothing.
    pub(super) fn forget(&mut self, opening: OpeningId) -> Result<(), Error> {
        let list = self.list.iter().copied().filter(|made| made.id != opening).collect();
        self.keep(list)
    }

    /// Changes each as `changed` says. One that is nobody's and runs no more made nothing, and goes.
    fn change(&mut self, changed: impl Fn(Opening) -> Opening) -> Result<(), Error> {
        let list = self.list.iter().copied().map(changed);
        self.keep(
            list.filter(|made| made.user.is_some() || made.state == State::Running)
                .collect(),
        )
    }

    /// Keeps `list` once it is on the disk, without the oldest of those closed when they are too many. The same list is not
    /// written again.
    fn keep(&mut self, mut list: Vec<Opening>) -> Result<(), Error> {
        let closed = list.iter().filter(|made| made.state == State::Closed).count();
        let mut too_many = closed.saturating_sub(CLOSED_KEPT);
        list.retain(|made| {
            let goes = made.state == State::Closed && too_many > 0;
            too_many -= usize::from(goes);
            !goes
        });
        if list == self.list {
            return Ok(());
        }
        let openings = list
            .iter()
            .map(|made| OpeningFile {
                id: versioned::hex_of(made.id.to_bytes()),
                user: made.user.map(|user| versioned::hex_of(user.0.to_be_bytes())),
                state: made.state,
            })
            .collect();
        let file = OpeningsFile {
            openings,
            _of_an_older_version: Vec::new(),
        };
        versioned::write(&self.path, &file)?;
        self.list = list;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: AuthorId = AuthorId(7);

    fn opening(number: u64) -> OpeningId {
        OpeningId::from_random(number)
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
        list.add(opening(1)).unwrap();
        list.signed_in(opening(1), ANA).unwrap();
        let mut list = folder.list();
        list.add(opening(2)).unwrap();
        let mut list = folder.list();
        list.add(opening(3)).unwrap();
        assert!(list.just_crashed(opening(3)));
        assert_eq!(list.crashed_of(ANA), []);
        list.notice_crashed(opening(3)).unwrap();
        let mut list = folder.list();
        assert!(!list.just_crashed(opening(3)));
        assert_eq!(list.crashed_of(ANA), [opening(1)]);
        assert_eq!(list.crashed_of(AuthorId(8)), []);
        assert_eq!(list.not_closed(), [opening(1), opening(3)]);
        list.close(&[opening(1)]).unwrap();
        let list = folder.list();
        assert_eq!(list.not_closed(), [opening(3)]);
        assert!(list.has_of(opening(1), ANA) && !list.has_of(opening(1), AuthorId(8)));
        assert!(!list.has(opening(2)));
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
        list.keep((1..=1003).map(made).collect()).unwrap();
        let list = folder.list();
        assert_eq!(list.list.len(), 1001);
        assert!(list.has(opening(1)) && !list.has(opening(3)) && list.has(opening(4)));
    }
}
