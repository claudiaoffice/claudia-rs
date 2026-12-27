//! Why a window's `WebSocket` closes, and the close code that says so (D3005: the codes 4400–4513 keep their meaning
//! from protocol 3; the web's `closeMessage` reads them).

use crate::host::WindowGone;

/// Why the window closes its `WebSocket`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Close {
    /// The hello could not be read, or the first frame was no hello: final.
    BadHello,
    /// The hello names a document this device does not have, or the file of the window's document is gone: final.
    NotFound,
    /// The hello's name and password open the document for nobody, or somebody else is signed in to it: final.
    NotSignedIn,
    /// No hello came in time: final.
    HelloLate,
    /// The hello speaks another version of the protocol: final, the page is to be reloaded.
    OtherProtocol,
    /// The window fell behind its events and its document host let it go (D3081, D3092): it may connect again. Not
    /// 1013, which protocol 3 gave a window that may not come back, and which the web keeps final.
    FellBehind,
    /// The document host ended, as after a panic: the next hello starts a new one from the store (D3081).
    Restarted,
    /// The document is closed until the program restarts: its store failed or it cannot be opened (D3093).
    Held,
    /// Another file is in place of the document's: final, so that the person is told before they see it (D3230).
    FileReplaced,
    /// The program stops.
    GoingAway,
}

impl Close {
    /// The close of a window its document host let go, for why it did.
    pub(super) fn of(gone: WindowGone) -> Self {
        match gone {
            WindowGone::FellBehind => Self::FellBehind,
            WindowGone::HostEnded => Self::Restarted,
            WindowGone::Refused => Self::Held,
            WindowGone::FileGone => Self::NotFound,
            WindowGone::FileReplaced => Self::FileReplaced,
            WindowGone::Stopping => Self::GoingAway,
        }
    }

    /// The close code on the wire.
    pub(super) fn code(self) -> u16 {
        match self {
            Self::BadHello => 4400,
            Self::NotSignedIn => 4401,
            Self::NotFound => 4404,
            Self::HelloLate => 4408,
            Self::OtherProtocol => 4426,
            Self::FellBehind => 1011,
            Self::Restarted => 4512,
            Self::Held => 4513,
            Self::FileReplaced => 4514,
            Self::GoingAway => 1001,
        }
    }

    /// The close frame's reason, for whoever reads the frame; the window says it in its own words.
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::BadHello => "the first message must be a hello this device understands",
            Self::NotFound => "no document by that id is here",
            Self::NotSignedIn => "nobody is signed in",
            Self::HelloLate => "no hello came in time",
            Self::OtherProtocol => "this device speaks protocol 4",
            Self::FellBehind => "the window fell behind",
            Self::Restarted => "the document was opened again; connect again",
            Self::Held => "the document is closed until claudia is started again",
            Self::FileReplaced => "the document's file was replaced",
            Self::GoingAway => "claudia is stopping",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_let_go_is_told_why_with_d3104s_code() {
        let codes = [
            WindowGone::FellBehind,
            WindowGone::HostEnded,
            WindowGone::Refused,
            WindowGone::FileGone,
            WindowGone::FileReplaced,
            WindowGone::Stopping,
        ]
        .map(|gone| Close::of(gone).code());
        assert_eq!(codes, [1011, 4512, 4513, 4404, 4514, 1001]);
        assert_eq!(Close::FellBehind.reason(), "the window fell behind");
    }

    /// Protocol 3's codes, which the web reads to choose its words and whether to connect again (D3005, D3104), each with a reason
    /// of its own for whoever reads the frame, short enough for one.
    #[test]
    fn every_close_has_its_code_and_a_reason_of_its_own() {
        let closes = [
            (Close::BadHello, 4400),
            (Close::NotSignedIn, 4401),
            (Close::NotFound, 4404),
            (Close::HelloLate, 4408),
            (Close::OtherProtocol, 4426),
            (Close::FellBehind, 1011),
            (Close::Restarted, 4512),
            (Close::Held, 4513),
            (Close::FileReplaced, 4514),
            (Close::GoingAway, 1001),
        ];
        let mut reasons = std::collections::BTreeSet::new();
        for (close, code) in closes {
            assert_eq!(close.code(), code, "{close:?}");
            assert!(close.reason().len() <= 123, "a close frame holds no more: {close:?}");
            assert!(reasons.insert(close.reason()), "{close:?}");
        }
    }
}
