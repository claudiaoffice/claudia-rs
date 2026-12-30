//! The text a window is shown (the design skeleton's Q4, the owner, 2026-12-18): the document host keeps it per
//! window, real and provisional ids, its author's own pending words included, and after each request or delivered
//! batch compares it with what the window should show. The differences are the window's text events, placed after
//! characters the window holds; one comparison covers every way a change arrives.

use claudia_composes::Paragraph;
use claudia_core::replication::{Dot, VersionVector};
use claudia_exchange::PageSetup;

use super::WindowCharId;

mod compare;

pub(in crate::host) use compare::{ShownChar, compare, follows};

/// The paragraphs as a window holds them, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShownText {
    /// The paragraphs, in order; a text holds at least one, the first paragraph break being the creating step's
    /// (D3111). None for a document with no creating step yet.
    pub paragraphs: Vec<ShownParagraph>,
}

/// A document as a window shows it at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownDocument {
    /// Its text.
    pub text: ShownText,
    /// Its page.
    pub page: PageSetup,
    /// The steps it is made of. What the window types in its live session is in the text and in none of them.
    pub version_vector: VersionVector,
}

/// A paragraph as a window holds it: composes' `Paragraph` (D3124), its characters named as the window names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownParagraph {
    /// The paragraph break that begins it; a break is never provisional, as it is a step of its own (D3121).
    pub id: Dot,
    /// Its visible characters, in order, the break not among them.
    pub chunks: Vec<ShownChunk>,
}

impl ShownText {
    /// The text of `paragraphs`, every character real.
    #[must_use]
    pub fn of(paragraphs: &[Paragraph]) -> Self {
        let paragraphs = paragraphs
            .iter()
            .map(|paragraph| ShownParagraph {
                id: paragraph.id,
                chunks: paragraph
                    .chunks
                    .iter()
                    .map(|chunk| ShownChunk {
                        first: WindowCharId::Real(chunk.first),
                        text: chunk.text.clone(),
                    })
                    .collect(),
            })
            .collect();
        Self { paragraphs }
    }
}

/// Consecutive characters of one id series with consecutive counters: protocol 4's `TextChunk` (D3135). A chunk of
/// provisional ids is the window's own lock session's typing (D3120).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownChunk {
    /// Its first character; the n-th after it has the counter n further on, in the same id series.
    pub first: WindowCharId,
    /// Its characters.
    pub text: String,
}

/// One operation of a window's text event (D3011, D3127): protocol 4's `TextEvent`, placed after a character the
/// window holds at that point of the change, or at the head of the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShownTextOperation {
    /// The characters of `chunk` right after `after`; at the head of the text for `None`.
    Insert {
        /// The character they follow.
        after: Option<WindowCharId>,
        /// The characters.
        chunk: ShownChunk,
    },
    /// The paragraph break `paragraph` right after `after`: a paragraph begins; at the head of the text for `None`
    /// (D3122).
    ParagraphBreak {
        /// The character it follows.
        after: Option<WindowCharId>,
        /// The break.
        paragraph: Dot,
    },
    /// Characters gone, each range from its first to its last character as the window holds them, both included; a
    /// paragraph break among them joins two paragraphs.
    Delete {
        /// The ranges.
        char_ranges: Vec<(WindowCharId, WindowCharId)>,
    },
}
