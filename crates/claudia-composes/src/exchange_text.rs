//! A text as plain values, without ids, history or branches (D3241): made into a document's creating step by an import,
//! read from a branch by an export.

use claudia_core::replication::{Key, PARAGRAPH_BREAK, Primitive, Primitives, Sequence};
use claudia_core::storage::SEALED_LIMIT;
use claudia_exchange::ExchangeParagraph;

use crate::paragraphs;

/// The bytes a creating step keeps for everything but the text: the document's name, what an import leaves, the step's
/// own fields and its sealing (D3248).
const BESIDE_THE_TEXT: usize = 64 * 1024;

/// The most bytes of the text of one creating step, its paragraph breaks among them (D3248): what a step may have
/// (D3163) but for 64 KiB, so that whether a text fits is known before its document has a name.
pub const EXCHANGE_TEXT_LIMIT: usize = SEALED_LIMIT - BESIDE_THE_TEXT;

/// How many bytes of [`EXCHANGE_TEXT_LIMIT`] `paragraph` takes, its paragraph break among them. An import counts them while it
/// reads, so that it stops as soon as a text is too long.
#[must_use]
pub fn bytes_in_creating_step(paragraph: &ExchangeParagraph) -> usize {
    PARAGRAPH_BREAK.len_utf8() + paragraph.text().len()
}

/// The key of the text that a compose's windows read and type in (D3111).
#[must_use]
pub fn body_key() -> Key {
    Key::of_document("body")
}

/// The text of a compose as plain values. It has at least one paragraph, as every compose has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeText {
    paragraphs: Vec<ExchangeParagraph>,
}

impl ExchangeText {
    /// The text of `paragraphs`, in order; without any, the text of a new compose, one empty paragraph.
    #[must_use]
    pub fn new(mut paragraphs: Vec<ExchangeParagraph>) -> Self {
        if paragraphs.is_empty() {
            paragraphs.push(ExchangeParagraph::default());
        }
        Self { paragraphs }
    }

    /// What `text`, the body of a compose on some branch, reads as: its visible characters, by paragraph (D3073).
    #[must_use]
    pub fn of(text: &Sequence<char>) -> Self {
        let read = paragraphs(text).into_iter().map(|paragraph| {
            let words: String = paragraph.chunks.into_iter().map(|chunk| chunk.text).collect();
            ExchangeParagraph::new(&words)
        });
        Self::new(read.collect())
    }

    /// Its paragraphs, in order; never none.
    #[must_use]
    pub fn paragraphs(&self) -> &[ExchangeParagraph] {
        &self.paragraphs
    }

    /// The primitives of the creating step of a compose that holds this text. The caller adds the registers that
    /// belong to the document, such as its name, after them.
    ///
    /// # Errors
    ///
    /// [`TextTooLong`] when the text is over [`EXCHANGE_TEXT_LIMIT`]: no device would take the step.
    pub fn creating_step(&self) -> Result<Primitives, TextTooLong> {
        let bytes = self.paragraphs.iter().map(bytes_in_creating_step).sum();
        if bytes > EXCHANGE_TEXT_LIMIT {
            return Err(TextTooLong { bytes });
        }
        let mut text = String::with_capacity(bytes);
        for paragraph in &self.paragraphs {
            text.push(PARAGRAPH_BREAK);
            text.push_str(paragraph.text());
        }
        Ok(Primitives(vec![Primitive::Insert {
            sequence: body_key(),
            after: None,
            text,
        }]))
    }
}

/// A text has more bytes than the creating step of a document holds: more than [`EXCHANGE_TEXT_LIMIT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextTooLong {
    /// How many it has, its paragraph breaks among them.
    pub bytes: usize,
}

impl std::fmt::Display for TextTooLong {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "the text has {} bytes, more than the {EXCHANGE_TEXT_LIMIT} a document can be created with",
            self.bytes
        )
    }
}

impl std::error::Error for TextTooLong {}
