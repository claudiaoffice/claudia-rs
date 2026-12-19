//! Why a window's `WebSocket` closes, and the close code that says so (D3005: the codes 4400–4513 keep their meaning
//! from protocol 3; the web's `closeMessage` reads them).

/// Why the window closes its `WebSocket`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Close {
    /// The hello could not be read, or the first frame was no hello: final.
    BadHello,
    /// The hello names a document this device does not have: final.
    NotFound,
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
    /// The program stops.
    GoingAway,
}

impl Close {
    /// The close code on the wire.
    pub(super) fn code(self) -> u16 {
        match self {
            Self::BadHello => 4400,
            Self::NotFound => 4404,
            Self::HelloLate => 4408,
            Self::OtherProtocol => 4426,
            Self::FellBehind => 1011,
            Self::Restarted => 4512,
            Self::Held => 4513,
            Self::GoingAway => 1001,
        }
    }

    /// The close frame's reason, for whoever reads the frame; the window says it in its own words.
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::BadHello => "the first message must be a hello this device understands",
            Self::NotFound => "no document by that id is here",
            Self::HelloLate => "no hello came in time",
            Self::OtherProtocol => "this device speaks protocol 4",
            Self::FellBehind => "the window fell behind",
            Self::Restarted => "the document was opened again; connect again",
            Self::Held => "the document is closed until claudia is started again",
            Self::GoingAway => "claudia is stopping",
        }
    }
}
