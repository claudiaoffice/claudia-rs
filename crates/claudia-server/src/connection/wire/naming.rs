//! How the two ends of a connection name documents (D3187, D3202): by tags that only a device with the document knows, and
//! that are others on every connection and from either end.

use claudia_encrypt::{AccessKey, CONNECTION_RANDOM, ConnectionEnd, ConnectionSecret, DocumentTag};

use crate::program::DocumentId;

/// The tags of documents on one connection, as one end of it says and expects them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentNaming {
    connection: ConnectionSecret,
    end: ConnectionEnd,
}

impl DocumentNaming {
    /// Of the connection on which this end, `end`, sent `ours` in its preamble, and the other `theirs`.
    #[must_use]
    pub fn new(end: ConnectionEnd, ours: &[u8; CONNECTION_RANDOM], theirs: &[u8; CONNECTION_RANDOM]) -> Self {
        let connection = match end {
            ConnectionEnd::Dialler => ConnectionSecret::of(ours, theirs),
            ConnectionEnd::Listener => ConnectionSecret::of(theirs, ours),
        };
        Self { connection, end }
    }

    /// The tag this end names `document` by.
    #[must_use]
    pub fn ours(&self, document: DocumentId) -> DocumentTag {
        document.access_key().tag(&self.connection, self.end)
    }

    /// The tag the other end names `document` by.
    #[must_use]
    pub fn theirs(&self, document: DocumentId) -> DocumentTag {
        let other = match self.end {
            ConnectionEnd::Dialler => ConnectionEnd::Listener,
            ConnectionEnd::Listener => ConnectionEnd::Dialler,
        };
        document.access_key().tag(&self.connection, other)
    }
}

impl DocumentId {
    /// The document's access key: made from its id until epochs come with E18.9 (D3187).
    #[must_use]
    pub fn access_key(self) -> AccessKey {
        AccessKey::of_document(self.to_string().as_bytes())
    }
}
