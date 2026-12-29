//! The welcome (Taiga #1046): what a window is told as it attaches, at the document host's level; the window turns it
//! into protocol 4 (Taiga #1042, #1053).

use claudia_core::people::{Role, WhyOut};
use claudia_core::replication::{AuthorId, Branch, Dot, DotRange, OpeningId};
use claudia_core::storage::Store;

use super::{DocumentHost, HeldWords, PeerPerson, ShownText, WindowId, WindowPlace};
use crate::host::TypingPreview;

/// What a window is told as it attaches: the text, who is on the document and the locks on it, and whether the
/// device is connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Welcome {
    /// What the document is called; `None` when it has no name (D3097).
    pub document_name: Option<String>,
    /// The name of who is signed in, as the document's people records have it (D3197).
    pub author_name: String,
    /// What they may do.
    pub role: Role,
    /// Why they are out of the document, whose text they can only copy now; `None` when they are its user (D3195).
    pub out: Option<WhyOut>,
    /// The text the window is shown from now on (the design skeleton's Q4): main's text as the device's author reads
    /// it, their own steps behind someone's claim shown where the release will put them (D3075), in paragraphs of text
    /// chunks (D3124). A window just attached types in no lock session, so it holds no provisional id.
    pub text: ShownText,
    /// Who is on the document now: the device's author, with every window attached, this one included. The people of
    /// other devices are in `peers`.
    pub present: Vec<PresentAuthor>,
    /// The locks on main now, every claim neither released nor lost. To a window that has just attached each is
    /// someone else's: another device's, or a lock session of one of this device's other windows.
    pub locks: Vec<TextLock>,
    /// Where the device's other windows are (D3107), which the window holds from now on.
    pub people: Vec<WindowPlace>,
    /// The windows of other devices on the device's branch, as "Who is here" lists them (D3178), which the window holds
    /// from now on.
    pub peers: Vec<PeerPerson>,
    /// The words the device's live session holds, unless it is this window's (D3120): none for a window just attached,
    /// which types in no session yet.
    pub held: Vec<HeldWords>,
    /// The previews the window is to show now (D3133), which it shows from now on: the live session's, typed in
    /// another window of the device. The window is sent them as its first `previews` event.
    pub previews: Vec<TypingPreview>,
    /// Whether one of the document's connections has caught up (D3164).
    pub connected: bool,
    /// Whether the device counts itself apart (the design skeleton's Q1, D3129).
    pub apart: bool,
}

/// An author on the document now, and the windows they have on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentAuthor {
    /// The author.
    pub author: AuthorId,
    /// The opening of the replica they work in.
    pub opening: OpeningId,
    /// Their windows on the document, in the order they attached.
    pub windows: Vec<WindowId>,
}

/// A lock on the text: one claim not released, and the characters it covers (D3032).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextLock {
    /// The claim's id; its opening is the claimant's (D3074).
    pub claim: Dot,
    /// The author who claimed.
    pub author: AuthorId,
    /// The ids it covers.
    pub ranges: Vec<DotRange>,
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The welcome for `window`, attached now: the text it is shown, which it holds from now on. `None` while the document is
    /// locked: no window is shown anything.
    pub(super) fn welcome(&mut self, window: WindowId) -> Option<Welcome> {
        let signed_in = self.signed_in.as_ref()?;
        let author = signed_in.user;
        let user = self.own()?;
        let (author_name, role) = (user.name.clone(), user.role);
        let text = self.shown_to_new(window);
        let previews = self.previews.welcome(window);
        let present = vec![PresentAuthor {
            author,
            opening: self.folder.opening(),
            windows: self.windows.iter().copied().collect(),
        }];
        let locks = self
            .replica
            .claims(&Branch::Main)
            .into_iter()
            .map(|claim| TextLock {
                claim: claim.id,
                author: claim.author,
                ranges: claim.holds().to_vec(),
            })
            .collect();
        let shown = self.presence_to_new(window);
        Some(Welcome {
            document_name: self.document_name().map(str::to_owned),
            author_name,
            role,
            out: self.why_out(),
            text,
            present,
            locks,
            people: shown.people,
            peers: shown.listed,
            held: shown.held,
            previews,
            connected: self.connected(),
            apart: self.waits_for_others(),
        })
    }
}
