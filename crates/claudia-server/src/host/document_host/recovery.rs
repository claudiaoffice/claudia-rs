//! Crash recovery as somebody signs in (D3074, D3095, D3188): before any window is attached, the document host ends the lock
//! session a crash left them, and releases the claims of their openings that crashed.

use claudia_core::replication::{AllowAll, RecoverError};
use claudia_core::storage::{Store, UnsealError};

use super::{DocumentHost, HostNow, HostOutput, MadeHere, ShownTextChange};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Recovers from crashes at `now`, as the first thing done for who signs in: the kernel ends their saved session as
    /// a step of this opening and releases every claim of their openings that crashed (D3074), and they count as closed
    /// once it did. Run before the first lock session can begin, as beginning one saves it over the saved
    /// session. When recovering fails, the openings stay on the list for the next opening, which goes on from there:
    /// a store that failed closes the document (D3093); a saved session refused (of another format, naming what its
    /// branch lacks, over a limit) stays saved, and the document opens all the same (D3095).
    pub(super) fn recover(&mut self, now: HostNow) -> HostOutput {
        let user = self.user();
        let crashed = user.map_or_default(|user| self.folder.crashed_openings_of(user));
        // Also those the list does not know, as when it was forgotten with a file taken away (D3227).
        let mut ended = crashed.clone();
        ended.extend(
            self.openings_of_dead_claims()
                .iter()
                .filter(|opening| !crashed.contains(opening)),
        );
        let mut output = HostOutput::default();
        let Some(replica) = self.replica_mut() else {
            return output;
        };
        let mut recovered = replica.recover(&ended, now.wall_seconds, &AllowAll);
        // The file went back in time, or is another copy: the typing fits it nowhere (D3227). Or nobody can read it any more, as when its user got
        // a new code instead of a password they forgot: it would keep the claims a crash left from being released.
        let is_lost = matches!(
            recovered,
            Err(RecoverError::NotFound { .. } | RecoverError::Unseal(UnsealError::Malformed))
        );
        if is_lost && replica.forget_saved_session().is_ok() {
            tracing::warn!("unfinished typing that does not fit the document's file, or can't be read, was left out");
            recovered = replica.recover(&ended, now.wall_seconds, &AllowAll);
        }
        match recovered {
            Ok(recovered) => {
                output.made.extend(recovered.step.map(MadeHere::Step));
                output.made.extend(recovered.releases.into_iter().map(MadeHere::Lock));
                if self.folder.close_openings(&crashed).is_err() {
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
