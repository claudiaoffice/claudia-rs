//! Crash recovery on opening (D3074, D3095): before any window or connection is attached, the document
//! host ends the lock session a crash left saved, and releases the claims of the openings not closed cleanly.

use claudia_core::replication::{AllowAll, OpeningId, RecoverError};
use claudia_core::storage::Store;

use super::{DocumentHost, HostNow, HostOutput, MadeHere, ShownTextChange};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Recovers from crashes at `now`, as the first command of the document host: the kernel ends the saved session as
    /// a step of this opening and releases every claim of the other openings on the list (D3074), and they come off it
    /// once it did: an opening is off the list only once its claims are released (D3074). Run before the first lock session can begin, as beginning one saves it over the saved
    /// session. When recovering fails, the openings stay on the list for the next opening, which goes on from there:
    /// a store that failed closes the document (D3093); a saved session refused (of another format, naming what its
    /// branch lacks, over a limit) stays saved, and the document opens all the same (D3095).
    pub(super) fn recover(&mut self, now: HostNow) -> HostOutput {
        let opening = self.folder.opening();
        let crashed: Vec<OpeningId> = self
            .folder
            .not_closed_cleanly()
            .iter()
            .copied()
            .filter(|listed| *listed != opening)
            .collect();
        // Also those the list does not know, as when it was forgotten with a file taken away (D3227).
        let mut ended = crashed.clone();
        ended.extend(
            self.openings_of_dead_claims()
                .iter()
                .filter(|opening| !crashed.contains(opening)),
        );
        let mut output = HostOutput::default();
        let mut recovered = self.replica.recover(&ended, now.wall_seconds, &AllowAll);
        if matches!(recovered, Err(RecoverError::NotFound { .. })) && self.forget_saved_session().is_ok() {
            // The file went back in time, or is another copy: the typing fits it nowhere (D3227).
            tracing::warn!("unfinished typing that does not fit the document's file was left out");
            recovered = self.replica.recover(&ended, now.wall_seconds, &AllowAll);
        }
        match recovered {
            Ok(recovered) => {
                output.made.extend(recovered.step.map(MadeHere::Step));
                output.made.extend(recovered.releases.into_iter().map(MadeHere::Lock));
                if self.folder.remove_openings(&crashed).is_err() {
                    // They stay listed: the next opening recovers them again, which makes nothing twice.
                    tracing::warn!("the list of openings not closed cleanly could not be written");
                }
            }
            Err(RecoverError::Store(_)) => {
                // Not the error, which may name the document's file (coding standards §6).
                tracing::warn!("the store failed while recovering from a crash; the document closes");
                self.write_failed = true;
            }
            Err(refused) => {
                tracing::warn!(%refused, "the session a crash left could not be recovered; it stays saved");
            }
        }
        self.finish(output, now, ShownTextChange::OnlyByWhatIsMade)
    }
}
