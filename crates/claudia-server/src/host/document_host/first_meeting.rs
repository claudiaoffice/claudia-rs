//! What a document's first meeting with another device shows, and what is left to do about it: the claims that came with the
//! file (D3228), and that somebody wrote in a copy of the file while it was written in here (D3226).
//!
//! Devices that dial each other have two connections, and either may be the first that is caught up. So neither is judged by
//! the first haves of that one alone: it may have attached once the other had brought everything (Taiga #1247).

use std::collections::BTreeSet;

use claudia_core::replication::{AuthorId, Branch, Dot, VersionVector};
use claudia_core::storage::Store;

use super::{DocumentHost, HostNow, HostOutput};
use crate::program::{Met, PlaceBranch};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Keeps which branch somebody wrote on in a copy of the file while it was written in here, on main and never apart, as the
    /// last `delivered` steps came (D3226): at once, as a later connection, also one after a restart, may show nothing of it
    /// any more (Taiga #1247). A refused step does not count: whoever made it is told of once they count (D3209).
    ///
    /// Once the last place was removed (D3218), what somebody wrote on main is kept on its own: both texts are together there.
    pub(super) fn keep_who_also_wrote(&mut self, delivered: usize) {
        let any_to_judge = self.met.unjudged.iter().any(|meeting| meeting.first);
        if !self.connections.any_in_first_meeting() && !any_to_judge {
            return;
        }
        let kept = self.branches_kept_here();
        let history = self.replica.history();
        let main = history.creating_step();
        let mut met = self.met.clone();
        let steps = history.steps();
        for (number, step) in steps.iter().enumerate().skip(steps.len() - delivered) {
            if history.is_refused(step.id) {
                continue;
            }
            let Some((first, before)) = self.as_first_met(step.id) else {
                continue;
            };
            // Who works on main never follows what was written on a kept branch: it counts only if the other end lacked it.
            let counts = |id: Dot, branch: Dot| {
                first.ours.steps.contains(id) && !(kept.contains(&branch) && first.theirs.steps.contains(id))
            };
            if self.was_written_beside_ours(number, counts) {
                if before.alone && Some(step.branch) == main {
                    met.came_together.get_or_insert(step.author);
                } else if self.says_more(step.branch, met.also_wrote) {
                    met.also_wrote = Some((step.branch, step.author));
                }
            } else if before.typed_unseen {
                // The other device could not know, and merges what was written apart there into main.
                met.came_together.get_or_insert(step.author);
            }
        }
        if met != self.met {
            self.keep_met_or_close(met);
        }
    }

    /// `noted`, or the branch of the first of the last `delivered` steps written beside ours on main, with its author, if that
    /// says more. `here` tells the steps that were here as the devices met of which one had a step; `None` for a step that is not
    /// judged.
    pub(super) fn first_to_write_beside_main(
        &self,
        noted: Option<(Dot, AuthorId)>,
        delivered: usize,
        here: impl Fn(Dot) -> Option<VersionVector>,
    ) -> Option<(Dot, AuthorId)> {
        let history = self.replica.history();
        let main = history.creating_step();
        let mut also_wrote = noted;
        let steps = history.steps();
        for (number, step) in steps.iter().enumerate().skip(steps.len() - delivered) {
            if self.says_more(step.branch, also_wrote)
                && !history.is_refused(step.id)
                && here(step.id).is_some_and(|here| {
                    self.was_written_beside_ours(number, |id, branch| Some(branch) == main && here.contains(id))
                })
            {
                also_wrote = Some((step.branch, step.author));
            }
        }
        also_wrote
    }

    /// Whether that somebody wrote on `branch` says more than `noted`: the first branch that is not main counts, or main when
    /// there is none.
    fn says_more(&self, branch: Dot, noted: Option<(Dot, AuthorId)>) -> bool {
        let main = self.replica.history().creating_step();
        noted.is_none_or(|(noted, _)| Some(noted) == main && Some(branch) != main)
    }

    /// Whether the author of the step `number` had not seen all of the steps made here that count, as `counts` says of a step's id
    /// and its branch. The last of them says it, as each follows those before it.
    fn was_written_beside_ours(&self, number: usize, counts: impl Fn(Dot, Dot) -> bool) -> bool {
        let history = self.replica.history();
        let last_made_here = history
            .steps()
            .iter()
            .rposition(|step| self.folder.made_here(step.id.opening) && counts(step.id, step.branch));
        last_made_here.is_some_and(|last| !history.has_seen(number, last))
    }

    /// The branches the users of this device stay on since both wrote (D3180).
    fn branches_kept_here(&self) -> BTreeSet<Dot> {
        let history = self.replica.history();
        let main = history.creating_step();
        let off_main = history.steps().iter().filter(|step| Some(step.branch) != main);
        let authors: BTreeSet<AuthorId> = off_main
            .filter(|step| self.folder.made_here(step.id.opening))
            .map(|step| step.author)
            .collect();
        let places = authors
            .into_iter()
            .filter_map(|author| self.folder.place_of(author).ok());
        places
            .filter_map(|place| match place.branch {
                PlaceBranch::Kept { branch } => Some(branch),
                PlaceBranch::Main | PlaceBranch::Merging { .. } => None,
            })
            .collect()
    }

    /// Takes into `met` that the document meets another device again after its last place was removed (D3218). Of a branch that
    /// has been merged into main meanwhile, both texts are together there.
    pub(super) fn end_alone(&mut self, met: &mut Met) {
        met.alone = false;
        let (history, main) = self.replica.history_and_branch(&Branch::Main);
        let number = |branch: Dot| history.steps().iter().position(|step| step.id == branch);
        let is_on_main = |branch: Dot| number(branch).is_some_and(|number| main.shows(number));
        if let Some((_, author)) = met.also_wrote.take_if(|(branch, _)| is_on_main(*branch)) {
            met.came_together.get_or_insert(author);
        }
    }

    /// The claims the document's file held when it came from elsewhere, as a connection is the first to catch up
    /// since (D3228): those of other openings with no release that were here before any connection attached, so not
    /// what one of them brought, also one that is gone, and whose opening is not present. Also those that wait for a step, among
    /// which releases may be, which nobody can let go.
    pub(super) fn claims_that_came_with_the_file(&self) -> Vec<Dot> {
        self.replica
            .unreleased_claims()
            .into_iter()
            .chain(self.replica.undelivered_locks())
            .filter(|claim| claim.opening != self.folder.opening() && !self.is_present(claim.opening))
            .filter(|&claim| self.connections.was_here_before_any(claim))
            .collect()
    }

    /// Does what the first meeting left to do for who is signed in: lets go of the claims that came with the file, and notes
    /// the branch somebody wrote on in a copy of it. A crash before it is kept as done releases nothing twice.
    pub(super) fn settle_what_was_met(&mut self, output: &mut HostOutput, now: HostNow) {
        let met = self.met.clone();
        let waiting: BTreeSet<Dot> = self.replica.undelivered_locks().collect();
        let (later, to_let_go): (Vec<Dot>, Vec<Dot>) = met.to_let_go.iter().partition(|claim| waiting.contains(claim));
        let is_settled = to_let_go.is_empty() && met.also_wrote.is_none() && met.came_together.is_none();
        if is_settled || !self.counts_everywhere() {
            return;
        }
        self.release_claims(to_let_go, output, now);
        if let Some(wrote) = met.also_wrote
            && let Some(place) = self.place()
            && !place.others.iter().any(|noted| noted.branch == wrote.0)
        {
            self.note_and_tell(wrote, false, output);
        }
        if let Some((author, main)) = met.came_together.zip(self.replica.history().creating_step())
            && let Some(place) = self.place()
            && !place.others.iter().any(|noted| noted.branch == main && noted.together)
        {
            // On a branch kept from before, their texts are apart (D3180).
            let together = place.is_on_main();
            self.note_and_tell((main, author), together, output);
        }
        if !self.write_failed {
            self.keep_met_or_close(Met {
                to_let_go: later,
                also_wrote: None,
                came_together: None,
                ..met
            });
        }
    }

    /// Keeps `met`; when it cannot be stored, the document closes, as when its store fails (D3093).
    pub(super) fn keep_met_or_close(&mut self, met: Met) {
        if self.keep_met(met).is_err() {
            // Not the error, which names the document's folder (coding standards §6).
            tracing::warn!("that the document met another device could not be stored; the document closes");
            self.write_failed = true;
        }
    }
}
