//! What a document's first meeting with another device shows, and what is left to do about it: the claims that came with the
//! file (D3228), and that somebody wrote in a copy of the file while it was written in here (D3226).
//!
//! Devices that dial each other have two connections, and either may be the first that is caught up. So neither is judged by
//! the first haves of that one alone: it may have attached once the other had brought everything (Taiga #1247).

use claudia_core::replication::Dot;
use claudia_core::storage::Store;

use super::{DocumentHost, HostNow, HostOutput};
use crate::program::Met;

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Keeps which branch somebody wrote on in a copy of the file, on main and never apart here, as the last `delivered` steps
    /// came (D3226): at once, as neither end lacks anything any more once a second connection attaches or claudia is started
    /// again (Taiga #1247). The first branch that is not main counts, or main when there is none.
    pub(super) fn keep_who_also_wrote(&mut self, delivered: usize) {
        let history = self.replica.history();
        let main = history.creating_step();
        let mut also_wrote = self.met.also_wrote;
        for step in &history.steps()[history.steps().len() - delivered..] {
            let is_news = match also_wrote {
                None => true,
                Some((branch, _)) => Some(branch) == main && Some(step.branch) != main,
            };
            if is_news && self.connections.both_had_written(step.id) {
                also_wrote = Some((step.branch, step.author));
            }
        }
        if also_wrote != self.met.also_wrote {
            self.keep_met_or_close(Met {
                also_wrote,
                ..self.met.clone()
            });
        }
    }

    /// The claims the document's file held when it came from elsewhere, as a connection is the first to
    /// catch up since (D3228): those of other openings with no release that were here before any connection attached, so not
    /// what one of them brought, and whose opening is not present.
    pub(super) fn claims_that_came_with_the_file(&self) -> Vec<Dot> {
        self.unreleased_claims()
            .into_iter()
            .filter(|claim| claim.opening != self.folder.opening() && !self.is_present(claim.opening))
            .filter(|&claim| self.connections.all_attached_after(claim))
            .collect()
    }

    /// Does what the first meeting left to do for who is signed in: lets go of the claims that came with the file, and notes
    /// the branch somebody wrote on in a copy of it. A crash before it is kept as done releases nothing twice.
    pub(super) fn settle_what_was_met(&mut self, output: &mut HostOutput, now: HostNow) {
        let met = self.met.clone();
        if met.to_let_go.is_empty() && met.also_wrote.is_none() {
            return;
        }
        self.release_claims(met.to_let_go.clone(), output, now);
        if let Some(wrote) = met.also_wrote
            && let Some(mut place) = self.place().cloned()
            && !place.others.iter().any(|noted| noted.branch == wrote.0)
            && let Some(told) = self.note_other(wrote, &mut place)
            && self.keep_place(place)
        {
            self.tell_windows(output, &told);
        }
        if !self.write_failed {
            self.keep_met_or_close(Met {
                to_let_go: Vec::new(),
                also_wrote: None,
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
