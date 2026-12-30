//! What a document host sends its windows, and the token by which a window names its request.

use claudia_core::people::WhyOut;
use claudia_core::replication::{Dot, VersionVector};

use claudia_exchange::PageSetup;

use super::{HeldWords, HistoryLine, PeerPerson, ProvisionalName, ShownTextOperation, WindowPlace};

/// A window's request as it names it: protocol 4's request `id`, which the window keeps as its JSON text (`7`, or
/// `"7"`, told apart), and the document host echoes as the `cause` of the events it caused (D3011). The document host
/// only compares it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestToken(pub String);

/// What a document host sends an attached window. Attaching is answered, and a window the document host detaches
/// sees its channel close, so neither is an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowEvent {
    /// One change of the text the window is shown, by anyone (D3127): the operations that take what it holds to what
    /// it should show, in order (the design skeleton's Q4). Protocol 4's `text` event.
    Text {
        /// The window's request that caused it; `None` for any other change, a release included (D3011).
        cause: Option<RequestToken>,
        /// The operations, in the order they apply.
        operations: Vec<ShownTextOperation>,
    },
    /// The page of the document is another now, whoever changed it. Protocol 4's `page`.
    Page(PageSetup),
    /// To the window the session belonged to only: its lock session `session` ended, and each provisional id of it
    /// that survived became the dot named (D3120, protocol 4's `named`). Nothing drawn changes.
    Named {
        /// k of `~k`.
        session: u64,
        /// What the session's local numbers became.
        names: Vec<ProvisionalName>,
    },
    /// To the window that typed it: the result of its session is pending behind another device's claim that won
    /// (D3012, D3120, protocol 4's `waiting`).
    Waiting {
        /// The result's id.
        step: Dot,
    },
    /// To the window that typed it: its result, which waited, was let through at the release of the claim it waited
    /// behind (D3012, protocol 4's `released`).
    Released {
        /// The result's id.
        step: Dot,
    },
    /// Who is on the document's list, or how they stand, changed: the Share window asks for it anew. Protocol 4's
    /// `people_listed`.
    PeopleListed,
    /// Who is signed in is out of the document (D3195): what is shown stays, to be copied, and no edit is taken any more.
    /// Protocol 4's `out`.
    Out(WhyOut),
    /// Where the device's other windows are, every one that shows a caret or a selection, as a whole: what the window
    /// is shown from now on (D3107). Protocol 4's `people`.
    People(Vec<WindowPlace>),
    /// A window of another device came on the device's branch, with its author's name and colour (D3178). Protocol 4's
    /// `joined`.
    Joined(PeerPerson),
    /// A window of another device went: its presence was forgotten or left the device's branch, or it closed
    /// (D3178). Protocol 4's `left`.
    Left(PeerPerson),
    /// The words the device's other window holds, as a whole, none when the live session is the window's own (D3120,
    /// D3107). Protocol 4's `held`.
    Held(Vec<HeldWords>),
    /// The device's connection to other devices on this document changed (D3164, D3129). Protocol 4's `connected`;
    /// sent by Taiga #1059 and #1063.
    Connected {
        /// One of the document's connections has caught up.
        connected: bool,
        /// The device counts itself apart (the design skeleton's Q1); never with `connected`.
        apart: bool,
    },
    /// To the windows of the author whose claim won a race: another author's step waited behind it and was let
    /// through at its release (the design skeleton's §2.5). Protocol 4's `other_waited`; sent by Taiga #1060.
    OtherWaited {
        /// The step that waited.
        step: Dot,
        /// Its author's name, from their presence; `None` when not known here.
        author_name: Option<String>,
    },
    /// Every preview the window is to show now, which replaces the set it was sent before (D3133): what others type
    /// in lock sessions, outside the history. Sent when the set changes; at a release, before the text event that
    /// brings the real characters. Protocol 4's `previews`.
    Previews(Vec<TypingPreview>),
    /// Steps got their lines in the history (D3119), in the order listed: those one command of the document host made,
    /// took in or let through, together, so that many at once, as a merge brings, do not fill the window's channel.
    /// Sent after the text event that shows what they did. Protocol 4's `command`, one for each.
    StepsListed {
        /// The window's request that caused it; `None` for any other change (D3011).
        cause: Option<RequestToken>,
        /// What the replica has now.
        version_vector: VersionVector,
        /// The lines.
        lines: Vec<HistoryLine>,
    },
    /// After both devices wrote while apart: the other's branch stays apart (Taiga #1099, the design skeleton's Q3 and
    /// Q7). Protocol 4's `offline_branch`, the branch labelled with their name; sent by Taiga #1063.
    OtherWroteApart(OtherWrote),
}

/// A branch another device wrote while apart, which main does not have here (#1099), or main: the note names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherWrote {
    /// The branch, by the dot that starts it; main's when the other wrote on main.
    pub branch: Dot,
    /// Their name, from their presence; `None` when not known here: "another device".
    pub author_name: Option<String>,
    /// Whether the other wrote on main: the note's kind is then main (the owner, 2026-12-20).
    pub on_main: bool,
    /// Whether the author wrote on main too meanwhile, after they removed the last place: both texts are together in it (D3218).
    pub together: bool,
}

/// What protocol 4's `branches` lists (Taiga #1063): the branch the author works on, and the branches others wrote
/// while apart, whose notes survive a reload as the window asks for them after each welcome (the owner, 2026-12-20).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownBranches {
    /// The author's own branch, by the dot that starts it: kept after both wrote, or offline while apart once
    /// started; `None` on main.
    pub own: Option<Dot>,
    /// The branches others wrote while apart, in the order told.
    pub others: Vec<OtherWrote>,
}

/// Why a document host let an attached window go, told to the window as its channel of events closes, so that the
/// window can say so (Taiga #1042, D3104).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowGone {
    /// The window fell behind its events, and the document host runs on (D3081, D3092).
    FellBehind,
    /// The document host ended without saying why, as after a panic: a window that attaches again starts a new one
    /// (D3081).
    HostEnded,
    /// A write to the store failed: the document is refused until the program restarts (D3093).
    Refused,
    /// The document's file is gone from the working folder (D3225).
    FileGone,
    /// Another file is in place of the document's, or somebody else wrote in it (D3230).
    FileReplaced,
    /// The program stops.
    Stopping,
}

/// What a window is shown of a lock session it does not type in (D3120, D3133): `text` in place of the characters from
/// one end of `char_range` to the other, right after `after`. Built from the session's preview, its stretch's ids,
/// the character before its stretch and its caret; characters typed and deleted again are not in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypingPreview {
    /// Names the preview while it lasts.
    pub id: PreviewId,
    /// Who types.
    pub typist: Typist,
    /// The character right before the words held; `None` at the head of the text.
    pub after: Option<Dot>,
    /// The first and the last of the words held that were there before, in the order of the text, the ones the
    /// typist deleted included; `None` when there is none.
    pub char_range: Option<(Dot, Dot)>,
    /// What the words held read now.
    pub text: String,
    /// How many characters of `text` come before the typist's caret, in Unicode scalar values (D3123).
    pub caret: u64,
}

/// What names a preview while it lasts (D3133). Previews of other devices are named by their claim (D3162).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreviewId {
    /// This device's lock session k, `~k` (D3120), which another of its windows types in.
    Session(u64),
    /// The lock session of another device whose claim this is.
    Claim(Dot),
}

/// Who types in the words a preview shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typist {
    /// The device's author, in another of its windows (D3133).
    OwnWindow,
    /// The author of another device, by the name their presence gives; `None` when it is not known here: "another
    /// device" (D3130).
    OtherDevice(Option<String>),
}
