//! Who may write in a document (D3209): the rights check of the replication layer, answered from its list of people.

use super::{People, Role, User};
use crate::replication::{AuthorId, LockEntry, Rights, Step};

/// Lets write whom the people of a document let write: every confirmed user but one who may only look. On their own device,
/// somebody who came in with a code writes from the start (D3195), and what they wrote stays there to be copied when they are
/// out.
#[derive(Debug, Clone, Copy)]
pub struct Writers<'a> {
    people: &'a People,
    own: Option<AuthorId>,
}

impl<'a> Writers<'a> {
    /// Those of `people`, on the device where `own` is signed in, if somebody is.
    #[must_use]
    pub fn new(people: &'a People, own: Option<AuthorId>) -> Self {
        Self { people, own }
    }

    /// Who `author` is, if what they write counts here.
    fn writer(&self, author: AuthorId) -> Option<&'a User> {
        let user = self.people.user(author).filter(|user| user.confirmed);
        let own = || {
            let is_own = self.own == Some(author);
            is_own.then(|| {
                self.people
                    .user(author)
                    .or_else(|| self.people.out(author).map(|(user, _)| user))
            })?
        };
        user.or_else(own).filter(|user| user.role != Role::Viewer)
    }

    /// Whether what `author` writes counts here.
    #[must_use]
    pub fn may_write(&self, author: AuthorId) -> bool {
        self.writer(author).is_some()
    }
}

impl<P> Rights<P> for Writers<'_> {
    fn allows(&self, step: &Step<P>) -> bool {
        self.may_write(step.author)
    }

    fn allows_lock(&self, entry: &LockEntry) -> bool {
        self.writer(entry.author).is_some_and(|user| {
            let until = user.locks_until.get(&entry.id.opening).copied();
            entry.id.counter > until.unwrap_or_default()
        })
    }
}
