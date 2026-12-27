//! The document host's synchronous core (D3081): it owns the replica and its store, is told what windows and
//! connections ask, and says which events go to which window. It knows no channel and no runtime, so the document
//! host's task stays thin and what it decides is tested without one.

use std::collections::BTreeSet;
use std::path::Path;

use claudia_core::replication::{AllowAll, Dot, LockKind, Replica};
use claudia_core::storage::Store;
use claudia_document_file::{FileAt, FileState};

use super::{Attached, MainFingerprint, RequestToken, WindowGone, WindowId};
use crate::Error;
use crate::program::{AuthorPlace, DocumentFolder, Settings};

mod history_lines;
mod peer_places;
mod presence;
mod previews;
mod sessions;
mod shown_text;
mod windows_shown;

pub use history_lines::HistoryLine;
use history_lines::ListedSteps;
use presence::Presences;
pub use presence::{HeldBy, HeldWords, PeerPerson, PeerWindow, PlaceWindow, WindowPlace};
pub use sessions::{
    EditDone, EditRefusal, Holder, HostNow, HostOutput, MadeHere, ProvisionalId, ProvisionalName, TextEdit,
    WindowCharId,
};
use sessions::{HostParts, Sessions};
pub use shown_text::{ShownChunk, ShownParagraph, ShownText, ShownTextOperation};
use windows_shown::WindowsShown;

/// How a command may have changed the text a window should show, which says whether the finishing step compares it.
enum ShownTextChange {
    /// In any way: each window's text is compared. `cause` is the window's request, echoed as the cause of its text
    /// event (D3011).
    Any {
        /// The window that asked, and its request.
        cause: Option<(WindowId, RequestToken)>,
    },
    /// Only by what this device made, such as a `look` or the time: with nothing made and no window told `named`, the
    /// comparison is passed over.
    OnlyByWhatIsMade,
}

/// Whether `output` holds something made here, or tells a window `named`: an ending whose write failed may rename a
/// window's characters with nothing made (D3093), and the renames are taken in by the comparison.
fn renames_or_made(output: &HostOutput) -> bool {
    !output.made.is_empty()
        || output
            .windows
            .iter()
            .any(|(_, event)| matches!(event, super::WindowEvent::Named { .. }))
}

/// What closing a document host gave.
#[derive(Debug, PartialEq, Eq)]
pub struct HostClosed {
    /// Whether a write to the store failed in this opening: the document then stays closed until the program restarts
    /// (D3093).
    pub store_failed: bool,
    /// How the document's file stood to what was written to it as it closed (D3225).
    pub file: FileState,
    /// Whether another file was in place of the document's then, or somebody else had written in it (D3230).
    pub file_replaced: bool,
    /// What ending the live session gave: no window is told, as each is let go, and its result goes to each
    /// connection subscribed (D3094).
    pub output: HostOutput,
}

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
    /// The device's lock sessions in the document's text (Taiga #1044).
    sessions: Sessions,
    /// Where each window is, and what each is shown of the others (D3107).
    presences: Presences,
    /// The text each window holds (the design skeleton's Q4).
    shown: WindowsShown,
    /// The steps that have a line in the history (D3119).
    listed: ListedSteps,
    /// The previews of lock sessions, and the set each window was sent (D3133).
    previews: previews::Previews,
    /// The connections to other devices attached (Taiga #1059).
    connections: connections::AttachedConnections,
    /// Which connection brought each step that waits in the causal buffer (D3163).
    buffer_shares: buffer_shares::BufferShares,
    /// The acknowledgements known, this device's own among them once sent (D3162).
    acknowledgements: acknowledgements::Acknowledgements,
    /// Where the device's author works, as the document's folder keeps it (Taiga #1063).
    place: AuthorPlace,
    /// Presence and previews between devices (Taiga #1061).
    places: peer_places::PeerPlaces,
    /// The name of the device's author: the document's own (D3098), else the settings', which its presence gives the others (D3162).
    author_name: String,
    /// How the store says how the document's file stands (D3225).
    file_state: fn(&S) -> FileState,
    /// What the store sees at a path where the document's file may be (D3230); `None` when it cannot be told.
    file_at: fn(&S, &Path) -> Option<FileAt>,
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Opens the replica of the document in `folder` from the store `open_store` opens, with the lock times and the
    /// radius of `settings` (D3028, D3069), and recovers from crashes at `now` (D3095). This opening goes on the
    /// document's list of openings not closed cleanly first, on the disk before the store is opened, so that a crash at
    /// any later point leaves it to be recovered (D3074, D3090); it comes off again if the store or the replica cannot
    /// be opened, as it made nothing. Returns the document host, and what recovering made, before any window or
    /// connection is attached.
    ///
    /// # Errors
    ///
    /// When the list cannot be written, the store cannot be opened, or the replica cannot be opened from it. A store
    /// that fails while recovering is no error here: the document host is returned with
    /// [`store_failed`](Self::store_failed), and its opening stays on the list (D3093).
    pub fn open(
        mut folder: DocumentFolder,
        settings: &Settings,
        now: HostNow,
        open_store: impl FnOnce(&DocumentFolder) -> Result<S, Error>,
    ) -> Result<(Self, HostOutput), Error> {
        folder.add_this_opening()?;
        // Read before the store opens, so that a place this build cannot read keeps the document closed and is never
        // written over (D3183), as for the folder's other files.
        let opened = folder.place().and_then(|place| {
            let store = open_store(&folder)?;
            let replica =
                Replica::open(folder.opening(), store, &AllowAll).map_err(|error| Error::Document(Box::new(error)))?;
            Ok((place, creating::named_by_its_folder(&folder, replica)?))
        });
        let (place, mut replica) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                take_off_the_list(&mut folder);
                return Err(error);
            }
        };
        replica.set_lock_times(settings.lock_times());
        let mut host = Self {
            sessions: sessions(&folder, settings),
            author_name: folder.author_name().unwrap_or(settings.author_name()).to_owned(),
            folder,
            replica,
            windows: BTreeSet::new(),
            next_window: 0,
            write_failed: false,
            presences: Presences::default(),
            shown: WindowsShown::default(),
            listed: ListedSteps::default(),
            previews: previews::Previews::default(),
            connections: connections::AttachedConnections::default(),
            buffer_shares: buffer_shares::BufferShares::default(),
            acknowledgements: acknowledgements::Acknowledgements::default(),
            place: AuthorPlace::default(),
            places: peer_places::PeerPlaces::default(),
            file_state: |_| FileState::AsItWas,
            file_at: |_, _| None,
        };
        let place = host.fit_to_the_file(&place)?;
        let mut output = host.recover(now);
        let resumed = host.resume_place(place, now);
        output.windows.extend(resumed.windows);
        output.connections.extend(resumed.connections);
        output.made.extend(resumed.made);
        host.list_steps();
        host.keep_last_entries();
        Ok((host, output))
    }

    /// This document host, its store asked with `file_state` how the document's file stands (D3225), and with `file_at` what
    /// is at a path; without them, the file is always as it was.
    #[must_use]
    pub(crate) fn following_its_file(
        mut self,
        file_state: fn(&S) -> FileState,
        file_at: fn(&S, &Path) -> Option<FileAt>,
    ) -> Self {
        self.file_state = file_state;
        self.file_at = file_at;
        self
    }

    /// Whether the document's file is still the one at `path`, as this document host left it (D3225).
    pub(crate) fn has_its_file_at(&self, path: &Path) -> bool {
        self.folder.file() == path && self.has_its_file()
    }

    /// Whether the document's file is still where it was, as this document host left it (D3225).
    pub(crate) fn has_its_file(&self) -> bool {
        self.folder.file().exists() && (self.file_state)(self.replica.store()) == FileState::AsItWas
    }

    /// What the windows are told as the document's file is no longer as this document host left it (D3230). A look found the
    /// document in the file at `found`, or in none.
    pub(crate) fn why_its_file_left(&self, found: Option<&Path>) -> WindowGone {
        let own = self.folder.file();
        let at = |path: &Path| (self.file_at)(self.replica.store(), path);
        match (found, at(&own)) {
            // Only renamed: they connect again by themselves, to the document opened again.
            (Some(path), _) if at(path) == Some(FileAt::Own) => WindowGone::HostEnded,
            (_, Some(FileAt::Other)) => WindowGone::FileReplaced,
            (None, _) => WindowGone::FileGone,
            // The document goes on with a copy of its file.
            (Some(path), Some(FileAt::Missing)) if path != own => WindowGone::FileGone,
            // Taken away since the look, as in the middle of a rename, or it cannot be told: the next look knows.
            (Some(_), _) => WindowGone::HostEnded,
        }
    }

    /// Attaches a new window at `now`: it is sent every event from now on, and is told what is there now, so that it
    /// misses nothing and is sent nothing twice. The window's answer comes with the command's output, which goes first
    /// (D3005).
    pub fn attach(&mut self, now: HostNow) -> (Attached, HostOutput) {
        let window = WindowId(self.next_window);
        self.next_window += 1;
        self.windows.insert(window);
        let attached = Attached {
            window,
            version_vector: self.replica.history().version_vector().clone(),
            welcome: self.welcome(window),
        };
        let output = self.finish(HostOutput::default(), now, ShownTextChange::OnlyByWhatIsMade);
        (attached, output)
    }

    /// Detaches `window`: it is sent nothing more, and its live session ends (D3120). A window not attached is passed
    /// over.
    pub fn detach(&mut self, window: WindowId, now: HostNow) -> HostOutput {
        self.windows.remove(&window);
        self.forget_presence(window);
        self.forget_shown(window);
        self.previews.forget(window);
        let (sessions, mut parts) = self.parts();
        let output = sessions.detach(&mut parts, window, now);
        self.finish(output, now, ShownTextChange::Any { cause: None })
    }

    /// Makes `window`'s edit through the device's lock sessions (D3120): answered once saved, the events first, the
    /// window's text event with `token` as its cause (D3011).
    pub fn replace_text(
        &mut self,
        window: WindowId,
        token: RequestToken,
        edit: TextEdit,
        now: HostNow,
    ) -> (Result<EditDone, EditRefusal>, HostOutput) {
        let (sessions, mut parts) = self.parts();
        let (mut done, output) = sessions.replace_text(&mut parts, window, edit, now);
        if let Err(EditRefusal::Locked {
            holder: Holder::Person { opening, name },
        }) = &mut done
        {
            *name = self.peer_name_of(*opening);
        }
        let cause = Some((window, token));
        (done, self.finish(output, now, ShownTextChange::Any { cause }))
    }

    /// The text `window` is shown, from now on what it holds: its live session ends first, so that no provisional id
    /// is in it (D3120); `None` for a window not attached. What ending the session made comes with it.
    pub fn shown_text_now(&mut self, window: WindowId, now: HostNow) -> (Option<ShownText>, HostOutput) {
        let (sessions, mut parts) = self.parts();
        let output = sessions.end_for(&mut parts, window, now);
        let output = self.finish(output, now, ShownTextChange::Any { cause: None });
        (self.shown_to(window), output)
    }

    /// `window`'s caret is right after `at`, or at the head of the text (protocol 4's `look`).
    pub fn look(&mut self, window: WindowId, at: Option<WindowCharId>, now: HostNow) -> HostOutput {
        self.told_caret(window, at);
        let (sessions, mut parts) = self.parts();
        let output = sessions.look(&mut parts, window, at, now);
        self.finish(output, now, ShownTextChange::OnlyByWhatIsMade)
    }

    /// Ctrl-Z in `window`, inside its live session.
    pub fn undo(&mut self, window: WindowId, now: HostNow) -> HostOutput {
        let (sessions, mut parts) = self.parts();
        let output = sessions.undo(&mut parts, window, now);
        self.finish(output, now, ShownTextChange::Any { cause: None })
    }

    /// The time is `now`: what is due by then is done, such as a session that is idle, or a connection asked anew for
    /// what the steps it brought, which wait, follow (Taiga #1201).
    pub fn tick(&mut self, now: HostNow) -> HostOutput {
        let (sessions, mut parts) = self.parts();
        let mut output = sessions.tick(&mut parts, now);
        let acknowledged = self.own_acknowledgement_if_due(now);
        output.connections.extend(acknowledged);
        let asked_anew = self.ask_anew_for_waiting(now);
        output.connections.extend(asked_anew);
        self.finish(output, now, ShownTextChange::OnlyByWhatIsMade)
    }

    /// When [`DocumentHost::tick`] is due next; `None` when nothing waits for a time: a session's deadline, this
    /// device's acknowledgement after a release (D3162), or asking anew for what steps that wait follow (Taiga #1201).
    #[must_use]
    pub fn deadline(&self) -> Option<HostNow> {
        let sessions = self.sessions.deadline(&self.replica);
        let acknowledgement = self.acknowledgements.deadline();
        let places = self.places_deadline();
        let asking = self
            .buffer_shares
            .deadline()
            .map(|wall_seconds| HostNow { wall_seconds });
        sessions
            .into_iter()
            .chain(acknowledgement)
            .chain(places)
            .chain(asking)
            .min()
    }

    /// The finishing step every command ends with (D3094), in its order, once the command has delivered what it took
    /// in or made: settles, as what was delivered may make the live session's claim lose (D3102); forgets the
    /// presence and previews of other devices that are due (D3162); takes the previews
    /// that went out of each window's set (D3133), so that at a release the preview goes before the real text comes
    /// and the window never draws both; refreshes each window's shown text (the design skeleton's Q4), after the
    /// renames `output` tells; tells each window what changed in what it is shown of the others (D3107); sends
    /// each window the new lines of the history (D3119), and the previews that came or changed, after the text and the
    /// held words they may hold, as at a hand-over; and routes what this device made to the connections, after what
    /// the command passed on itself, and then its presence and preview when they changed or are due (D3162). Returns
    /// the command's whole output.
    fn finish(&mut self, mut output: HostOutput, now: HostNow, change: ShownTextChange) -> HostOutput {
        let (sessions, mut parts) = self.parts();
        sessions.settle(&mut parts, &mut output, now);
        self.keep_started();
        self.merge_if_waiting(now, &mut output);
        self.forget_due_places(now);
        self.previews.own(self.sessions.live_text().as_ref());
        self.previews.peers(self.peer_previews());
        self.previews.retire(&mut output.windows);
        let asked = match &change {
            ShownTextChange::Any { cause } => cause.clone(),
            ShownTextChange::OnlyByWhatIsMade => None,
        };
        match change {
            ShownTextChange::Any { cause } => self.refresh(&mut output, cause),
            ShownTextChange::OnlyByWhatIsMade if renames_or_made(&output) => self.refresh(&mut output, None),
            ShownTextChange::OnlyByWhatIsMade => {}
        }
        self.tell_steps_listed(&mut output, asked.as_ref());
        self.tell_presence(&mut output);
        self.previews.refresh(&mut output.windows);
        let made = self.made_to_connections(&output.made);
        output.connections.extend(made);
        self.share_places(&mut output, now);
        output
    }

    /// The sessions, and the parts of the document host they act on.
    fn parts(&mut self) -> (&mut Sessions, HostParts<'_, S>) {
        let parts = HostParts {
            replica: &mut self.replica,
            windows: &self.windows,
            write_failed: &mut self.write_failed,
        };
        (&mut self.sessions, parts)
    }

    /// What the replica has now.
    #[must_use]
    pub fn version_vector(&self) -> &claudia_core::replication::VersionVector {
        self.replica.history().version_vector()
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

    /// Closes the replica and its store, the live session ended first. A clean close takes this opening off the list
    /// of openings not closed cleanly; any other leaves it there, for crash recovery (Taiga #1045). Returns what ending
    /// the session made, and whether a write to the store failed in this opening, that ending included (D3093).
    pub fn close(mut self, now: HostNow) -> HostClosed {
        // Every window is let go: none is told what the ending changes in its text, its previews, or in what it is
        // shown of the others.
        self.shown = WindowsShown::default();
        self.previews = previews::Previews::default();
        self.forget_windows();
        let (sessions, mut parts) = self.parts();
        let output = sessions.close(&mut parts, now);
        let output = self.finish(output, now, ShownTextChange::OnlyByWhatIsMade);
        if closes_cleanly(&self.replica, self.write_failed) {
            take_off_the_list(&mut self.folder);
        }
        // Also when the file was changed from outside, from memory: by it, the next opening sees what the file lacks.
        self.keep_last_entries();
        HostClosed {
            store_failed: self.write_failed,
            file: (self.file_state)(self.replica.store()),
            file_replaced: (self.file_at)(self.replica.store(), &self.folder.file()) == Some(FileAt::Other),
            output,
        }
    }
}

/// The lock sessions of the author of `folder` in the document's text, of the radius `settings` give.
fn sessions(folder: &DocumentFolder, settings: &Settings) -> Sessions {
    let radius = usize::try_from(settings.radius()).unwrap_or(usize::MAX);
    Sessions::new(folder.author(), creating::text(), radius)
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

mod acknowledgements;
mod apart;
mod buffer_shares;
mod connections;
mod creating;
mod file_in_time;
mod lock_sync;
mod overview;
mod people;
mod recovery;
#[cfg(test)]
mod tests;
mod welcome;

pub use buffer_shares::{BUFFER_SHARE_BYTES, BUFFER_SHARE_STEPS};
pub use connections::AttachedConnections;
pub use creating::NewDocumentNames;
pub(super) use creating::name_given_in;
pub use overview::DocumentOverview;
pub(crate) use overview::read_overview;
pub use peer_places::{PRESENCE_KEPT, PRESENCE_OPENINGS, PRESENCE_RESENT, PREVIEWS_WAITING};
pub use welcome::{PresentAuthor, TextLock, Welcome};
