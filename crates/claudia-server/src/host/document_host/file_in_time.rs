//! A document's file that went back in time, as when a person puts yesterday's backup back (D3227): what this device keeps
//! beside the file may then be newer than the file, and is made to fit it before anything else is done.

use std::collections::BTreeSet;

use claudia_core::replication::{Dot, LockKind, MakeError, OpeningId, Session};
use claudia_core::storage::Store;

use super::{DocumentHost, HostNow, HostOutput, MadeHere};
use crate::Error;
use crate::program::{ApartBranch, AuthorPlace, PlaceBranch};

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
        let went_back = self.folder.last_step()?.is_some_and(|last| !self.has_step(last));
        let opening = self.folder.opening();
        let crashed = self.folder.not_closed_cleanly().iter().any(|listed| *listed != opening);
        if went_back || crashed {
            self.folder.draw_replica_anew()?;
        }
        if went_back || self.saved_session_is_of_another_file() {
            tracing::info!("unfinished typing the document's file knows nothing of is left out");
            self.forget_saved_session()?;
        }
        let fitting = self.fitting(place.clone());
        if fitting != *place {
            self.folder.keep_place(&fitting)?;
        }
        Ok(fitting)
    }

    /// Keeps the last step in the document's file beside it. When it cannot be written, a file that goes back in time is
    /// not noticed by it: said, and passed over.
    pub(super) fn keep_last_step(&self) {
        let last = self.replica.history().steps().last().map(|step| step.id);
        if last.is_some_and(|last| self.folder.keep_last_step(last).is_err()) {
            tracing::warn!("the last step of a document could not be kept beside its file");
        }
    }

    /// Releases the claims of this device's author that an earlier opening made and nobody released: nobody types in
    /// them any more. They come back from other devices when the file went back in time (D3227).
    pub(super) fn release_dead_claims(&mut self, output: &mut HostOutput, now: HostNow) {
        for claim in self.dead_claims() {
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
            .filter(|claim| claim.author == author && claim.id.opening != opening && !released.contains(&claim.id))
            .map(|claim| claim.id)
            .collect()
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
