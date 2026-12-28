//! The person removed the last place that has the document (D3218): this device no longer waits for others, and its author goes
//! on on main, as in a document that was never on another device.

use std::collections::BTreeSet;

use claudia_core::replication::Dot;
use claudia_core::storage::Store;

use super::apart::OthersWrote;
use super::{DocumentHost, HostNow, HostOutput, ShownTextChange};
use crate::program::{ApartBranch, Met, PlaceBranch};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// No place is left that has the document, at `now`. That this device waits for nobody is kept on the disk first, with the
    /// last step it has, by which the next meeting knows what others wrote since (D3207), and the claims of others, which nobody
    /// would let go. Then who is signed in goes back to main with what they wrote apart; who signs in later does so then.
    ///
    /// Returns whether it was done: not while a connection is attached, which may still say caught up. Then it is to be asked
    /// again.
    pub fn no_place_left(&mut self, now: HostNow) -> (bool, HostOutput) {
        let mut output = HostOutput::default();
        if self.connections.any() {
            return (false, output);
        }
        if !self.met.has_met {
            return (true, output);
        }
        let last = self.replica.history().steps().last().map(|step| step.id);
        let mut to_let_go = self.met.to_let_go.clone();
        to_let_go.extend(
            self.claims_of_others()
                .filter(|claim| !self.met.to_let_go.contains(claim)),
        );
        self.before_meeting = None;
        let was_apart = self.is_apart();
        self.keep_met_or_close(Met {
            has_met: false,
            alone_after: last,
            to_let_go,
            ..self.met.clone()
        });
        if !self.write_failed {
            if was_apart {
                // Also when they stay on their branch.
                self.tell_connected(&mut output);
            }
            self.settle_what_was_met(&mut output, now);
            self.go_on_alone(&mut output, now);
        }
        (true, self.finish(output, now, ShownTextChange::Any { cause: None }))
    }

    /// The claims without a release that were made on other devices.
    fn claims_of_others(&self) -> impl Iterator<Item = Dot> + '_ {
        let claims = self.replica.unreleased_claims().into_iter();
        claims.filter(|claim| !self.folder.made_here(claim.opening))
    }

    /// Takes who is signed in back to main, with what they wrote apart, when no place is left that has the document. Somebody
    /// whose releases don't count yet (D3209) stays on their branch while others' claims are to be let go: on main, what they
    /// wrote would be hidden behind them.
    pub(super) fn go_on_alone(&mut self, output: &mut HostOutput, now: HostNow) {
        if !self.is_alone() || !self.is_apart() || !self.met.to_let_go.is_empty() {
            return;
        }
        let ended = self
            .parts()
            .is_some_and(|(sessions, mut parts)| sessions.end_live(&mut parts, output, now));
        let Some(mut place) = self.place().cloned().filter(|_| ended) else {
            return;
        };
        let mut wrote = OthersWrote::default();
        if let Some(ApartBranch::FromMain { after, .. }) = place.apart.take()
            && let Some(offline) = self.started_branch()
        {
            place.branch = PlaceBranch::Merging { offline };
            // It came over a connection that broke, or while the document was locked: no meeting will tell of it any more.
            let came: BTreeSet<_> = self.steps_of_others_since(after).collect();
            wrote = self.what_others_wrote(|step| came.contains(&step));
        }
        self.come_back_to(place, output, now);
        if let Some(wrote) = wrote.off_main {
            self.note_and_tell(wrote, false, output);
        }
        if let Some((main, author)) = self.replica.history().creating_step().zip(wrote.on_main) {
            self.note_and_tell((main, author), true, output);
        }
    }

    /// Whether this device waits for others to be back: what the windows' bar says.
    pub(super) fn waits_for_others(&self) -> bool {
        self.is_apart() && !self.is_alone()
    }

    /// Whether the last place that has the document was removed, and the document met no other device since.
    pub(super) fn is_alone(&self) -> bool {
        !self.met.has_met && self.met.alone_after.is_some()
    }
}
