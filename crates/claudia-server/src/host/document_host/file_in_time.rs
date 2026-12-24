//! A document's file that went back in time, as when a person puts yesterday's backup back (D3227): what this device keeps
//! beside the file may then be newer than the file, and is made to fit it before anything else is done.

use std::collections::BTreeSet;

use claudia_core::replication::{AuthorId, Dot, LockKind, MakeError, OpeningId, Session};
use claudia_core::storage::Store;

use super::{DocumentHost, HostNow, HostOutput, MadeHere};
use crate::Error;
use crate::program::{ApartBranch, AuthorPlace, LastEntries, PlaceBranch};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Makes what the document's folder keeps fit the file, as the document opens, and returns the author's place, which
    /// fits it too. Unfinished typing the file has no claim for, or that is newer than all of it, was typed after the
    /// backup was made, and is lost. The replica id is drawn anew when the file may lack steps it vouched for: also after
    /// a crash, when the last step was not kept.
    ///
    /// # Errors
    ///
    /// When the folder's files cannot be read or written.
    pub(super) fn fit_to_the_file(&mut self, place: &AuthorPlace) -> Result<AuthorPlace, Error> {
        let kept = self.folder.last_entries()?;
        let went_back = kept.is_some_and(|last| !self.has_step(last.step));
        let opening = self.folder.opening();
        let crashed = self.folder.not_closed_cleanly().iter().any(|listed| *listed != opening);
        if went_back || crashed {
            self.folder.draw_replica_anew()?;
        }
        if went_back || self.saved_session_is_of_another_file() {
            tracing::info!("unfinished typing the document's file knows nothing of is left out");
            self.forget_saved_session()?;
        }
        let mut fitting = self.fitting(place.clone());
        // Claims that others released since may be in the file again, or new ones of somebody who typed as it was copied
        // (D3228). A crash leaves what was kept older than the file, which then says nothing.
        let replaced = !crashed && kept.is_some() && kept != self.last_entries();
        fitting.came_as_a_file |= went_back || replaced;
        // Not the author's own backup: somebody may go on writing in the file it was copied from (D3226).
        fitting.has_met |= (went_back || replaced) && self.others_wrote();
        if fitting != *place {
            self.folder.keep_place(&fitting)?;
        }
        Ok(fitting)
    }

    /// Keeps the last step and lock entry in the document's file beside it. When it cannot be written, a file that goes back
    /// in time is not noticed by it: said, and passed over.
    pub(super) fn keep_last_entries(&self) {
        if self
            .last_entries()
            .is_some_and(|last| self.folder.keep_last_entries(last).is_err())
        {
            tracing::warn!("the last step of a document could not be kept beside its file");
        }
    }

    /// The last step and the last lock entry in the document's file; `None` when it has no step, or cannot be read.
    fn last_entries(&self) -> Option<LastEntries> {
        let step = self.replica.history().steps().last()?.id;
        let locks = self.replica.store().locks().ok()?;
        Some(LastEntries {
            step,
            lock: locks.last().map(|entry| entry.id),
        })
    }

    /// Releases the claims of this device's author that an earlier opening made and nobody released: nobody types in
    /// them any more. They come back from other devices when the file went back in time (D3227).
    pub(super) fn release_dead_claims(&mut self, output: &mut HostOutput, now: HostNow) {
        self.release_claims(self.dead_claims(), output, now);
    }

    /// Releases `claims`, one after the other; one released already is passed over.
    pub(super) fn release_claims(&mut self, claims: Vec<Dot>, output: &mut HostOutput, now: HostNow) {
        for claim in claims {
            match self.replica.release(self.folder.author(), now.wall_seconds, claim) {
                Ok(release) => output.made.push(MadeHere::Lock(release.clone())),
                Err(MakeError::Store(_)) => {
                    // Not the error, which may name the document's file (coding standards §6).
                    tracing::warn!("a claim could not be released; the document closes");
                    self.write_failed = true;
                    return;
                }
                // Released already.
                Err(_) => {}
            }
        }
    }

    /// The openings, not this one, that made a claim of this device's author that has no release here.
    pub(super) fn openings_of_dead_claims(&self) -> BTreeSet<OpeningId> {
        self.dead_claims().into_iter().map(|claim| claim.opening).collect()
    }

    fn dead_claims(&self) -> Vec<Dot> {
        let (author, opening) = (self.folder.author(), self.folder.opening());
        self.unreleased_claims()
            .into_iter()
            .filter(|&(by, claim)| by == author && claim.opening != opening)
            .map(|(_, claim)| claim)
            .collect()
    }

    /// The claims that have no release here, each with its author.
    pub(super) fn unreleased_claims(&self) -> Vec<(AuthorId, Dot)> {
        let entries = self.replica.lock_entries();
        let released: BTreeSet<Dot> = entries
            .iter()
            .filter_map(|entry| match entry.kind {
                LockKind::Release { claim } => Some(claim),
                LockKind::Claim { .. } => None,
            })
            .collect();
        entries
            .iter()
            .filter(|entry| matches!(entry.kind, LockKind::Claim { .. }))
            .filter(|claim| !released.contains(&claim.id))
            .map(|claim| (claim.author, claim.id))
            .collect()
    }

    /// Whether somebody else than this device's author made a step or a lock entry in the document's file.
    fn others_wrote(&self) -> bool {
        let author = self.folder.author();
        let steps = self.replica.history().steps().iter().map(|step| step.author);
        let locks = self.replica.lock_entries().into_iter().map(|entry| entry.author);
        steps.chain(locks).any(|by| by != author)
    }

    /// Whether the saved session holds a claim that is not in the file. One that cannot be read is left as it is.
    fn saved_session_is_of_another_file(&self) -> bool {
        let saved = self.replica.store().session().ok().flatten();
        let claim = saved.and_then(|sealed| Session::claim_of_saved(&sealed).ok().flatten());
        claim.is_some_and(|claim| !self.replica.lock_entries().iter().any(|entry| entry.id == claim))
    }

    /// Removes the saved session, whatever it holds.
    pub(super) fn forget_saved_session(&mut self) -> Result<(), Error> {
        self.replica
            .forget_saved_session()
            .map_err(|error| Error::Document(Box::new(error)))
    }

    fn has_step(&self, id: Dot) -> bool {
        self.replica.history().version_vector().contains(id)
    }

    /// `place`, or, when it names a branch the file does not know, main of a document that has met another device: others
    /// may have what the file lacks.
    fn fitting(&self, mut place: AuthorPlace) -> AuthorPlace {
        let on_known = match place.branch {
            PlaceBranch::Main => true,
            PlaceBranch::Merging { offline: branch } | PlaceBranch::Kept { branch } => self.has_step(branch),
        };
        let apart_known = match &place.apart {
            None | Some(ApartBranch::OnKept) => true,
            Some(ApartBranch::FromMain { from, started }) => from.iter().chain(started).all(|&id| self.has_step(id)),
        };
        if !(on_known && apart_known) {
            place.branch = PlaceBranch::Main;
            place.apart = None;
            place.has_met = true;
        }
        place.others.retain(|other| self.has_step(other.branch));
        place
    }
}
