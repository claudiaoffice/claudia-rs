//! What a document host sends its windows, and the token by which a window names its request.

use claudia_core::replication::Dot;

use super::{ProvisionalName, ShownTextOperation};

/// A window's request as it names it: protocol 4's request `id`, which the window keeps as its JSON text (`7`, or
/// `"7"`, told apart), and the document host echoes as the `cause` of the events it caused (D3011). The document host
/// only compares it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestToken(pub String);

/// What a document host sends an attached window. Attaching is answered, and a window the document host detaches
/// sees its channel close, so neither is an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowEvent {
    /// Interim, gone in Taiga #1053's next commit, replaced by [`WindowEvent::Text`]: steps were delivered, and so
    /// stored (D3050), in this order. Nothing is to be built on it.
    StepsDeliveredInterim {
        /// The ids of the steps.
        steps: Vec<Dot>,
    },
    /// One change of the text the window is shown, by anyone (D3127): the operations that take what it holds to what
    /// it should show, in order (the design skeleton's Q4). Protocol 4's `text` event.
    Text {
        /// The window's request that caused it; `None` for any other change, a release included (D3011).
        cause: Option<RequestToken>,
        /// The operations, in the order they apply.
        operations: Vec<ShownTextOperation>,
    },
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
    /// After both devices wrote while apart: the other's branch stays apart (Taiga #1099, the design skeleton's Q3 and
    /// Q7). Protocol 4's `offline_branch`, the branch labelled with their name; sent by Taiga #1063.
    OtherWroteApart {
        /// The other's branch, by the dot that starts it.
        branch: Dot,
        /// Their name, from their presence; `None` when not known here: "another device".
        author_name: Option<String>,
    },
}
