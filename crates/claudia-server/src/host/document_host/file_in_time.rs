//! A document's file that went back in time, as when a person puts yesterday's backup back (D3227): what this device keeps
//! beside the file may then be newer than the file, and is made to fit it before anything else is done.

use std::collections::BTreeSet;

use std::path::{Path, PathBuf};

use claudia_core::replication::{AuthorId, Dot, MakeError, OpeningId, Replica};
use claudia_core::storage::Store;

use super::{DocumentHost, HostNow, HostOutput, MadeHere};
use crate::Error;
use crate::program::{ApartBranch, AuthorPlace, LastEntries, Met, PlaceBranch};

/// What a copy of a file that was changed ends with, beside it: no claudia file, so that nobody takes it for the document.
const DAMAGED: &str = ".damaged";

/// Copies `file`, in which something was changed, aside, unless there is such a copy: a person may want to look at it, as what this device wrote and
/// never sent can come from nobody else.
pub(super) fn set_aside(file: &Path) {
    let beside = |ending: &str| {
        let mut name = file.as_os_str().to_owned();
        name.push(ending);
        PathBuf::from(name)
    };
    let copy = beside(DAMAGED);
    if copy.exists() {
        return;
    }
    // Under another name until it is whole: a crash would leave half of it.
    let half = beside(&format!("{DAMAGED}.tmp"));
    if std::fs::copy(file, &half)
        .and_then(|_| std::fs::rename(&half, &copy))
        .is_err()
    {
        // The document goes on: what was changed in it is still in its file until that is compacted.
        tracing::warn!("a document's file that was changed could not be copied aside");
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Makes what the document's folder keeps for the device fit the file, as the document opens. Unfinished typing that is
    /// newer than all of the file was typed after the backup was made, and is lost, whoever typed it. The replica id is drawn
    /// anew when the file may lack steps it vouched for: also after a crash, when the last step was not kept.
    ///
    /// # Errors
    ///
    /// When the folder's files cannot be read or written.
    pub(super) fn fit_to_the_file(&mut self, taken_back: bool) -> Result<(), Error> {
        let kept = self.folder.last_entries()?;
        // What was dropped for good as claudia was killed is not in the file either (D3320).
        let is_gone = |last: Dot| !self.has_step(last) && !self.keeper().is_dropped(last.opening);
        let went_back = taken_back || kept.is_some_and(|last| is_gone(last.step));
        let crashed = self.folder.is_after_a_crash();
        if went_back || crashed {
            self.folder.draw_replica_anew()?;
        }
        if went_back {
            tracing::info!("the document's file went back in time: unfinished typing in it is left out");
            self.folder.forget_sessions()?;
        }
        // Claims that others released since may be in the file again, or new ones of somebody who typed as it was copied
        // (D3228). A crash leaves what was kept older than the file, which then says nothing.
        let replaced = !crashed && kept.is_some() && kept != self.last_entries();
        let mut met = self.met.clone();
        met.came_as_a_file |= went_back || replaced;
        // Not this device's own backup: somebody may go on writing in the file it was copied from (D3226).
        met.has_met |= (went_back || replaced) && self.others_wrote();
        met.also_wrote = met.also_wrote.filter(|&(branch, _)| self.has_step(branch));
        met.came_together = met.came_together.filter(|_| !went_back);
        if went_back || replaced {
            // They count the steps of the file that was here.
            met.unjudged.clear();
            met.together_once = None;
        }
        self.keep_met(met)?;
        self.folder.notice_crashes()
    }

    /// Keeps `met` as what this device knows of the document meeting others.
    ///
    /// # Errors
    ///
    /// When it cannot be written; what was kept before stays.
    pub(super) fn keep_met(&mut self, met: Met) -> Result<(), Error> {
        if met != self.met {
            self.folder.keep_met(&met)?;
            self.met = met;
        }
        Ok(())
    }

    /// The place of `user`, who signs in, made to fit the file, and their unfinished typing left out when the file has no
    /// claim for it.
    ///
    /// # Errors
    ///
    /// When the folder's files cannot be read or written.
    pub(super) fn fit_place_to_the_file(&mut self, user: AuthorId) -> Result<AuthorPlace, Error> {
        if self.saved_session_is_of_another_file() {
            tracing::info!("unfinished typing the document's file knows nothing of is left out");
            self.forget_saved_session()?;
        }
        let place = self.folder.place_of(user)?;
        let fitting = self.fitting(&place);
        if fitting.branch != place.branch || fitting.apart != place.apart {
            // Others may have what the file lacks.
            self.keep_met(Met {
                has_met: true,
                ..self.met.clone()
            })?;
        }
        if fitting != place {
            self.folder.keep_place_of(user, &fitting)?;
        }
        Ok(fitting)
    }

    /// Keeps the last step and lock entry in the document's file beside it. When it cannot be written, a file that goes back
    /// in time is not noticed by it: said, and passed over. Returns whether it was.
    pub(super) fn keep_last_entries(&self) -> bool {
        let failed = self
            .last_entries()
            .is_some_and(|last| self.folder.keep_last_entries(last).is_err());
        if failed {
            tracing::warn!("the last step of a document could not be kept beside its file");
        }
        !failed
    }

    /// The last step and the last lock entry in the document's file; `None` when it has no step, or cannot be read.
    fn last_entries(&self) -> Option<LastEntries> {
        let step = self.keeper().last_step()?;
        let locks = self.store().locks().ok()?;
        Some(LastEntries {
            step,
            lock: locks.last().map(|entry| entry.id),
        })
    }

    /// Releases the claims that an earlier opening of who is signed in made here and nobody released: nobody types in
    /// them any more. Those of the same user on another device are none of them. They come back from other devices when the file went back in time (D3227).
    pub(super) fn release_dead_claims(&mut self, output: &mut HostOutput, now: HostNow) {
        self.release_claims(self.dead_claims(), output, now);
    }

    /// Releases `claims`, one after the other; one released already is passed over. None by who may not write, whose releases
    /// count nowhere, nor before they are confirmed (D3209): asked again then.
    pub(super) fn release_claims(&mut self, claims: Vec<Dot>, output: &mut HostOutput, now: HostNow) {
        let may = self.user().filter(|_| self.counts_everywhere());
        let Some((user, replica)) = may.zip(self.replica_mut()) else {
            return;
        };
        for claim in claims {
            match replica.release(user, now.wall_seconds, claim) {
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

    /// The openings of who is signed in, made here but not this one, that made a claim that has no release here.
    pub(super) fn openings_of_dead_claims(&self) -> BTreeSet<OpeningId> {
        self.dead_claims().into_iter().map(|claim| claim.opening).collect()
    }

    fn dead_claims(&self) -> Vec<Dot> {
        let Some((user, replica)) = self.user().zip(self.replica()) else {
            return Vec::new();
        };
        let earlier =
            |claim: &Dot| claim.opening != self.folder.opening() && self.folder.made_here_by(claim.opening, user);
        replica.unreleased_claims().into_iter().filter(earlier).collect()
    }

    /// Whether a step or a lock entry in the document's file was made on another device than this one.
    fn others_wrote(&self) -> bool {
        let (steps, locks) = (self.keeper().steps(), self.keeper().locks());
        let mut last = steps.lasts().chain(locks.lasts());
        last.any(|made| !self.folder.made_here(made.opening))
    }

    /// Whether the saved session holds a claim that is not in the file. One that cannot be read is left as it is.
    fn saved_session_is_of_another_file(&self) -> bool {
        let claim = self.replica().and_then(Replica::claim_of_saved_session);
        let entries = self.replica().map_or_default(Replica::lock_entries);
        claim.is_some_and(|claim| !entries.iter().any(|entry| entry.id == claim))
    }

    /// Removes the saved session, whatever it holds.
    pub(super) fn forget_saved_session(&mut self) -> Result<(), Error> {
        self.replica_mut()
            .map_or(Ok(()), Replica::forget_saved_session)
            .map_err(|error| Error::Document(Box::new(error)))
    }

    fn has_step(&self, id: Dot) -> bool {
        self.keeper().steps().contains(id)
    }

    /// `place`, or, when it names a branch the file does not know, main.
    fn fitting(&self, place: &AuthorPlace) -> AuthorPlace {
        let mut place = place.clone();
        let on_known = match place.branch {
            PlaceBranch::Main => true,
            PlaceBranch::Merging { offline: branch } | PlaceBranch::Kept { branch } => self.has_step(branch),
        };
        let apart_known = match &place.apart {
            None | Some(ApartBranch::OnKept) => true,
            Some(ApartBranch::FromMain {
                from, after, started, ..
            }) => from.iter().chain([after]).chain(started).all(|&id| self.has_step(id)),
        };
        if !(on_known && apart_known) {
            place.branch = PlaceBranch::Main;
            place.apart = None;
        }
        if let Some(ApartBranch::FromMain { also_wrote, .. }) = &mut place.apart {
            *also_wrote = also_wrote.filter(|&(branch, _)| self.has_step(branch));
        }
        place.others.retain(|other| self.has_step(other.branch));
        place
    }
}
