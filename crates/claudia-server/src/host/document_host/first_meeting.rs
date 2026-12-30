//! What a document's first meeting with another device shows, and what is left to do about it: the claims that came with the
//! file (D3228), and that somebody wrote in a copy of the file while it was written in here (D3226).
//!
//! Devices that dial each other have two connections, and either may be the first that is caught up. So neither is judged by
//! the first haves of that one alone: it may have attached once the other had brought everything (Taiga #1247).

use std::collections::BTreeSet;

use claudia_core::replication::{AuthorId, Branch, Dot, History, Primitives, Step};
use claudia_core::storage::Store;

use super::document::Document;
use super::unjudged::{Meeting, Meetings};
use super::written::is_writing;
use super::{DocumentHost, HostNow, HostOutput};
use crate::program::{Met, PlaceBranch};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Keeps which branch somebody wrote on in a copy of the file while it was written in here, on main and never apart, as the
    /// last `delivered` steps came that one of the first `meetings` brought (D3226): at once, as a later connection, also one after a restart, may show nothing of it
    /// any more (Taiga #1247). A refused step does not count: whoever made it is told of once they count (D3209). Nor does one in
    /// which nobody wrote ([`is_writing`]).
    ///
    /// Once the last place was removed (D3218), what somebody wrote on main is kept on its own: both texts are together there.
    pub(super) fn keep_who_also_wrote(&mut self, delivered: usize, mut meetings: Meetings) {
        let any_to_judge = self.met.unjudged.iter().any(|meeting| meeting.first);
        let Some(replica) = self.replica() else {
            return;
        };
        if !self.connections.any_in_first_meeting() && !any_to_judge {
            return;
        }
        let history = replica.history();
        let kept = self.branches_kept_here(history);
        let main = history.creating_step();
        let mut met = self.met.clone();
        let steps = history.steps();
        for (number, step) in steps.iter().enumerate().skip(steps.len() - delivered) {
            if history.is_refused(step.id) || !is_writing(step) {
                continue;
            }
            let Some(Meeting {
                first, before, last, ..
            }) = meetings.that_brought(step.id, self)
            else {
                continue;
            };
            // Who works on main never follows what was written on a kept branch: it counts only if the other end lacked it.
            let counts = |id: Dot, branch: Dot| {
                first.ours.steps.contains(id) && !(kept.contains(&branch) && first.theirs.steps.contains(id))
            };
            let last_made_here = *last.get_or_init(|| self.last_made_here(counts));
            if last_made_here.is_some_and(|last| !history.has_seen(number, last)) {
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

    /// `noted`, or the branch of the first step from the number `from` on that another device wrote beside ours on main, with its
    /// author, if that says more: one brought by one of `meetings`, by which it is told what was here.
    pub(super) fn first_to_write_beside_main(
        &self,
        noted: Option<(Dot, AuthorId)>,
        from: usize,
        mut meetings: Meetings,
    ) -> Option<(Dot, AuthorId)> {
        let Some(replica) = self.replica() else {
            return noted;
        };
        let history = replica.history();
        let main = history.creating_step();
        let mut also_wrote = noted;
        for (number, step) in history.steps().iter().enumerate().skip(from) {
            let is_ours = self.folder.made_here(step.id.opening);
            let counts = !is_ours && !history.is_refused(step.id) && is_writing(step);
            if !counts || !self.says_more(step.branch, also_wrote) {
                continue;
            }
            let Some(meeting) = meetings.that_brought(step.id, self) else {
                continue;
            };
            let on_main_then = |id, branch| Some(branch) == main && meeting.first.ours.steps.contains(id);
            let last = *meeting.last.get_or_init(|| self.last_made_here(on_main_then));
            if last.is_some_and(|last| !history.has_seen(number, last)) {
                also_wrote = Some((step.branch, step.author));
            }
        }
        also_wrote
    }

    /// Whether that somebody wrote on `branch` says more than `noted`: the first branch that is not main counts, or main when
    /// there is none.
    fn says_more(&self, branch: Dot, noted: Option<(Dot, AuthorId)>) -> bool {
        let main = self.main();
        noted.is_none_or(|(noted, _)| Some(noted) == main && Some(branch) != main)
    }

    /// The number of the last step written here that counts, as `counts` says of a step's id and its branch. Who has not seen it wrote
    /// beside ours: each follows those before it.
    fn last_made_here(&self, counts: impl Fn(Dot, Dot) -> bool) -> Option<usize> {
        let steps = self.replica()?.history().steps();
        steps.iter().rposition(|step| {
            self.folder.made_here(step.id.opening) && is_writing(step) && counts(step.id, step.branch)
        })
    }

    /// The branches the users of this device stay on since both wrote (D3180).
    fn branches_kept_here(&self, history: &History<Primitives>) -> BTreeSet<Dot> {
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

    /// Keeps in `met` which claims came with the document's file, as a connection is the first to catch up since (D3228): those that
    /// were here before any connection attached, so not what one of them brought, also one that is gone, and whose opening is not
    /// present. How far they go is all a locked document can tell.
    pub(super) fn let_go_what_came_with_the_file(&self, met: &mut Met) {
        let nobody_types = |last: &Dot| last.opening != self.folder.opening() && !self.is_present(last.opening);
        let came = self.connections.locks_before_any().filter(nobody_types).collect();
        met.let_go_up_to.join(&came);
    }

    /// Works out in `met`, once somebody is signed in, what a locked document can only keep: which claims are to be let go, and
    /// whether both texts were together on main as the document met another device again after its last place was removed
    /// (D3218). Of a branch merged into main by then, they were.
    ///
    /// Among the claims are those that wait for a step, among which releases may be, which nobody can let go.
    pub(super) fn work_out_what_was_met(&mut self, met: &mut Met) {
        let Document::Unlocked(signed_in) = &mut self.document else {
            return;
        };
        let replica = &mut signed_in.replica;
        let up_to = std::mem::take(&mut met.let_go_up_to);
        let claims = replica
            .unreleased_claims()
            .into_iter()
            .chain(replica.undelivered_locks());
        let known: BTreeSet<Dot> = met.to_let_go.iter().copied().collect();
        let new = claims.filter(|&claim| up_to.contains(claim) && !known.contains(&claim));
        met.to_let_go.extend(new);
        let Some(((branch, author), kept)) = met.also_wrote.zip(met.together_once.take()) else {
            return;
        };
        let then = replica.keeper().steps_when(kept);
        let (history, view) = replica.history_and_branch(&Branch::Main);
        let steps = history.steps();
        let started = steps.iter().position(|step| step.id == branch);
        let is_on_main = started.is_some_and(|started| {
            let brings_it = |(number, step): (usize, &Step<Primitives>)| {
                Some(step.branch) == history.creating_step()
                    && then.contains(step.id)
                    && (number == started || history.has_seen(number, started))
            };
            view.shows(started) && steps.iter().enumerate().any(brings_it)
        });
        if is_on_main {
            met.also_wrote = None;
            met.came_together.get_or_insert(author);
        }
    }

    /// Does what the first meeting left to do for who is signed in: lets go of the claims that came with the file, and notes
    /// the branch somebody wrote on in a copy of it. A crash before it is kept as done releases nothing twice.
    pub(super) fn settle_what_was_met(&mut self, output: &mut HostOutput, now: HostNow) {
        let met = self.met.clone();
        let waiting = self.undelivered_locks();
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
        if let Some((author, main)) = met.came_together.zip(self.main())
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
