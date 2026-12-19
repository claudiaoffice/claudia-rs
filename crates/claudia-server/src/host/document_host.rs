//! The document host's synchronous core (D3081): it owns the replica and its store, is told what windows and
//! connections ask, and says which events go to which window. It knows no channel and no runtime, so the document
//! host's task stays thin and what it decides is tested without one.

use std::collections::BTreeSet;

use claudia_core::replication::{AllowAll, Dot, LockKind, ReceiveError, Replica};
use claudia_core::storage::{SealedStep, Store};

use super::{Attached, MainFingerprint, WindowEvent, WindowId};
use crate::Error;
use crate::program::DocumentFolder;

/// The core of one document host: the replica of one open document, its store in it, and the windows attached.
#[derive(Debug)]
pub struct DocumentHost<S> {
    folder: DocumentFolder,
    replica: Replica<S>,
    windows: BTreeSet<WindowId>,
    /// The id the next window attached gets: ids are never given twice in one document host.
    next_window: u64,
    /// A write to the store failed in this opening, so it does not close cleanly (D3074, Taiga #1088).
    write_failed: bool,
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Opens the replica of the document in `folder` from the store `open_store` opens. This opening goes on the
    /// document's list of openings not closed cleanly first, on the disk before the store is opened, so that a crash
    /// at any later point leaves it to be recovered (D3074, D3090); it comes off again if the store or the replica
    /// cannot be opened, as it made nothing.
    ///
    /// # Errors
    ///
    /// When the list cannot be written, the store cannot be opened, or the replica cannot be opened from it.
    pub fn open(
        mut folder: DocumentFolder,
        open_store: impl FnOnce(&DocumentFolder) -> Result<S, Error>,
    ) -> Result<Self, Error> {
        folder.add_this_opening()?;
        let replica = open_store(&folder)
            .and_then(|store| {
                Replica::open(folder.opening(), store, &AllowAll).map_err(|error| Error::Document(Box::new(error)))
            })
            .and_then(|replica| creating::named_by_its_folder(&folder, replica));
        let replica = match replica {
            Ok(replica) => replica,
            Err(error) => {
                take_off_the_list(&mut folder);
                return Err(error);
            }
        };
        // Crash recovery (Taiga #1045) goes here, before any window attaches: it recovers the openings of
        // `folder.not_closed_cleanly()` other than this one, then takes them off the list.
        Ok(Self {
            folder,
            replica,
            windows: BTreeSet::new(),
            next_window: 0,
            write_failed: false,
        })
    }

    /// Attaches a new window: it is sent every event from now on, and is told what is there now, so that it misses
    /// nothing and is sent nothing twice.
    pub fn attach(&mut self) -> Attached {
        let window = WindowId(self.next_window);
        self.next_window += 1;
        self.windows.insert(window);
        Attached {
            window,
            version_vector: self.replica.history().version_vector().clone(),
            welcome: self.welcome(),
        }
    }

    /// Detaches `window`: it is sent nothing more. A window not attached is passed over.
    pub fn detach(&mut self, window: WindowId) {
        self.windows.remove(&window);
    }

    /// Takes in a sealed step from another device, unsealed here, as a connection never unseals (D3160), and says
    /// what goes to which window: the steps the kernel delivered, and so stored, only (D3050). A step that cannot be
    /// unsealed is refused, and nothing goes out. When the store fails part way, the steps delivered before still go
    /// out, the opening no longer closes cleanly, and the document closes (D3093).
    pub fn receive(&mut self, sealed: &SealedStep) -> Vec<(WindowId, WindowEvent)> {
        let Ok(step) = sealed.unseal() else {
            // Untrusted input (coding standards §6): said without its bytes. Closing the connection is #1059's.
            tracing::warn!("a step from another device could not be unsealed and is refused");
            return Vec::new();
        };
        let delivered = match self.replica.receive(step, &AllowAll) {
            Ok(delivered) => delivered,
            Err(ReceiveError { delivered, .. }) => {
                // Neither the error nor the document is logged: the error names the document's file (§6).
                tracing::warn!("a step from another device could not be stored; the document closes");
                self.write_failed = true;
                delivered
            }
        };
        if delivered.is_empty() {
            return Vec::new();
        }
        self.to_every_window(&WindowEvent::StepsDeliveredInterim { steps: delivered })
    }

    /// Main's fingerprint (D3100), for the debug route.
    #[must_use]
    pub fn main_fingerprint(&self) -> MainFingerprint {
        MainFingerprint::of(&self.replica)
    }

    /// Whether a write to the store failed in this opening: the document then closes until the program restarts
    /// (D3093), as a store that failed may have lost a write that a later one would follow.
    pub fn store_failed(&self) -> bool {
        self.write_failed
    }

    /// Closes the replica and its store. A clean close takes this opening off the list of openings not closed
    /// cleanly; any other leaves it there, for crash recovery (Taiga #1045).
    pub fn close(mut self) {
        if closes_cleanly(&self.replica, self.write_failed) {
            take_off_the_list(&mut self.folder);
        }
    }

    /// `event` for every window attached, in the order they attached.
    fn to_every_window(&self, event: &WindowEvent) -> Vec<(WindowId, WindowEvent)> {
        self.windows.iter().map(|&window| (window, event.clone())).collect()
    }
}

/// Whether the opening of `replica` closes cleanly (D3074, Taiga #1088): no write to its store failed, and every claim
/// it made has a release.
fn closes_cleanly<S: Store>(replica: &Replica<S>, write_failed: bool) -> bool {
    if write_failed {
        return false;
    }
    let opening = replica.history().opening();
    let entries = replica.lock_entries();
    let released: BTreeSet<Dot> = entries
        .iter()
        .filter_map(|entry| match entry.kind {
            LockKind::Release { claim } => Some(claim),
            LockKind::Claim { .. } => None,
        })
        .collect();
    entries
        .iter()
        .filter(|entry| entry.id.opening == opening && matches!(entry.kind, LockKind::Claim { .. }))
        .all(|claim| released.contains(&claim.id))
}

/// Takes this opening off the list of `folder`. When the list cannot be written, the opening stays on it, and crash
/// recovery releases nothing for it: it is said, and passed over.
fn take_off_the_list(folder: &mut DocumentFolder) {
    let opening = folder.opening();
    if folder.remove_openings(&[opening]).is_err() {
        tracing::warn!("the list of openings not closed cleanly could not be written");
    }
}

mod creating;
#[cfg(test)]
mod tests;
mod welcome;

pub use welcome::{PresentAuthor, TextLock, Welcome};
