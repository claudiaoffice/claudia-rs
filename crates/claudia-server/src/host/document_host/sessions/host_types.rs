//! What the document host's sessions take and give: the time, a window's edit and its answer, and what a request gave.

use claudia_core::replication::{Dot, LockEntry, OpeningId, Primitives, Step};

use super::WindowCharId;
use crate::host::{ConnectionEvent, ConnectionKey, WindowEvent, WindowId};

/// The time a document host is told with each request (D3081): the wall clock in whole seconds, as the kernel takes
/// it for steps, lock entries and lock sessions (D3069). Nothing in the document host's core reads a clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HostNow {
    /// Seconds since the Unix epoch, in UTC.
    pub wall_seconds: u64,
}

/// Protocol 4's `replace_text` as a window sends it (D3120, D3122): delete the characters from one end of `remove` to
/// the other, then put `text` right after `after`, or at the head of the text for `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    /// The character the text goes after.
    pub after: Option<WindowCharId>,
    /// The two ends of the characters deleted, both included, in either order.
    pub remove: Option<(WindowCharId, WindowCharId)>,
    /// What is put in.
    pub text: String,
}

/// An edit made: the caret after it, protocol 4's `cursor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditDone {
    /// The last character put in, or the character the edit is right after; `None` at the head of the text.
    pub caret: Option<WindowCharId>,
}

/// Why an edit was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditRefusal {
    /// It names a character not here: protocol 4's `not_found`.
    NotFound,
    /// Someone else holds a character it touches: protocol 4's `locked`.
    Locked {
        /// Who holds it.
        holder: Holder,
    },
    /// Who is signed in may only look, or is out of the document: protocol 4's `forbidden`.
    NotAllowed,
    /// Who is signed in came in with a code, and has no key yet that nobody who is out has too (D3276): it comes once an owner's or editor's claudia
    /// is online.
    NoKeysYet,
    /// It is a command that changes more than values of the whole document, for which the way of commands is not built yet
    /// (`commands.rs`): protocol 4's `not_in_this_build`.
    NotBuilt,
    /// The store failed, and the document closes until the program restarts (D3093).
    DocumentClosing,
}

/// Who holds the characters an edit touches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    /// The claimant of another opening: another device, or this one before a crash.
    Person {
        /// The claimant's opening.
        opening: OpeningId,
        /// Their name, as their opening's presence gives it; `None` when not known here (D3177).
        name: Option<String>,
    },
    /// This device's live session, which another of its windows types in (D3120).
    OtherWindow,
}

/// What a command to the document host gave (D3094): each window's events and each connection's events, in order;
/// and, for now, a record of what this device made, in the order made.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HostOutput {
    /// The events, each for its window.
    pub windows: Vec<(WindowId, WindowEvent)>,
    /// The events, each for its connection.
    pub connections: Vec<(ConnectionKey, ConnectionEvent)>,
    /// The steps and lock entries made here, each stored before it was delivered (D3050): a record only, as the core
    /// routes the steps to the connections itself, and nobody routes it. Kept while lock entries have no other way out
    /// of the core (D3094).
    pub made: Vec<MadeHere>,
}

impl HostOutput {
    /// Adds `more` after what is here.
    pub(in crate::host::document_host) fn extend(&mut self, more: Self) {
        self.windows.extend(more.windows);
        self.connections.extend(more.connections);
        self.made.extend(more.made);
    }
}

/// A step or a lock entry this device made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadeHere {
    /// A step: a session's result, or a step of its own.
    Step(Step<Primitives>),
    /// A claim or a release.
    Lock(LockEntry),
}

/// A live session's text, as its window is shown it.
pub(in crate::host::document_host) struct LiveText {
    /// The window the session belongs to.
    pub(in crate::host::document_host) window: WindowId,
    /// k of `~k`: which session of this opening it is (D3120).
    pub(in crate::host::document_host) session: u64,
    /// How many characters of the locked text come before the caret.
    pub(in crate::host::document_host) cursor: usize,
    /// The character before the stretch; `None` at the head of the text.
    pub(in crate::host::document_host) before_stretch: Option<Dot>,
    /// The kept characters of the stretch, in the branch's text until the session ends.
    pub(in crate::host::document_host) stretch: Vec<Dot>,
    /// The locked text, in order, as the window names it.
    pub(in crate::host::document_host) locked_text: Vec<(WindowCharId, char)>,
}
