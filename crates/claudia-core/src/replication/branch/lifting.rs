//! What an author's view lifts (Taiga #1117, #1116): the author's held-back steps, each with the held-back steps it
//! was made on, read from the branch as everyone has it, before the view is built.

use std::collections::{BTreeMap, BTreeSet};

use super::{BranchView, Lifted, shown_to_author};
use crate::replication::{AuthorId, History, Primitives};

impl BranchView {
    /// The steps `author`'s view lifts, by number, and everyone's steps it shows with them: this view's held-back
    /// steps of the author that wait for no claim of this replica (D3075), and the held-back steps in their past.
    /// A step waiting with one of this replica's claims is not lifted, so neither is what it was made on.
    pub(super) fn lifts_for(
        &self,
        author: AuthorId,
        history: &History<Primitives>,
    ) -> (BTreeMap<usize, Lifted>, BTreeSet<usize>) {
        let mut lifted = BTreeMap::new();
        let mut shown_with = BTreeSet::new();
        for (&number, (_, claims)) in &self.held_back {
            if shown_to_author(author, number, claims, history) {
                let brings = self.held_back_before(number, history);
                shown_with.extend(&brings);
                lifted.insert(
                    number,
                    Lifted {
                        claims: claims.clone(),
                        brings,
                    },
                );
            }
        }
        (lifted, shown_with)
    }

    /// The held-back steps here that the step `number` had seen. A step not here lies behind a held-back merge, so
    /// the walk goes on through it; it stops at the steps here that are shown.
    fn held_back_before(&self, number: usize, history: &History<Primitives>) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        let mut walked = BTreeSet::new();
        let mut walking: Vec<usize> = history.seen_by(number).collect();
        while let Some(at) = walking.pop() {
            if !walked.insert(at) {
                continue;
            }
            let held_back = self.held_back.contains_key(&at);
            if held_back {
                found.insert(at);
            }
            if held_back || !self.steps.contains(&at) {
                walking.extend(history.seen_by(at));
            }
        }
        found
    }
}
