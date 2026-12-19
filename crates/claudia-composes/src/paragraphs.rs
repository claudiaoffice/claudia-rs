//! A text read as paragraphs, each holding its visible characters as text chunks with their ids (D3045, D3073).

use claudia_core::replication::{Dot, PARAGRAPH_BREAK, Sequence};

/// A paragraph of a text: its paragraph break and the visible characters that belong to it (D3073), its break left
/// out. Every replica that holds the same characters reads the same paragraphs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    /// The paragraph's id: the dot of its break (D3045). That break is visible, but for a text where no break is: then
    /// it is the first break of the sequence, a tombstone, so that the paragraph keeps its id (D3073).
    pub id: Dot,
    /// Its visible characters, in order, as text chunks. In the first paragraph, the characters that stand before its
    /// break come first (D3073).
    pub chunks: Vec<TextChunk>,
}

/// Visible characters of one paragraph, one after the other in what the text shows, with consecutive dots of one
/// opening: the k-th character's dot is `first` with the counter `k` more. It may hold the characters of several steps
/// of the opening, since their counters go on without gaps. A text chunk ends where the next visible character's dot
/// does not follow its last one, and at a paragraph break; a tombstone between two characters ends none, since nobody
/// reading the text sees it. Protocol 4 sends one as a `TextChunk` (D3013, D3135), and a [`Paragraph`] as a
/// `TextParagraph`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChunk {
    /// The dot of its first character.
    pub first: Dot,
    /// Its characters; never empty, never a paragraph break.
    pub text: String,
}

/// The paragraphs of `text`, in order. A text that never held a paragraph break has none (D3073). One walk through the
/// text.
#[must_use]
pub fn paragraphs(text: &Sequence<char>) -> Vec<Paragraph> {
    let mut reader = Reader::default();
    for element in text.elements() {
        if element.is_visible() {
            reader.take(element.dot, *element.value);
        } else if *element.value == PARAGRAPH_BREAK {
            reader.first_break.get_or_insert(element.dot);
        }
    }
    reader.finish()
}

/// Reads visible characters one after the other into paragraphs.
#[derive(Default)]
struct Reader {
    /// The text chunks of the characters at the start of the text, before the first visible break, until it comes.
    start: Vec<TextChunk>,
    /// The paragraphs of the visible breaks read so far.
    paragraphs: Vec<Paragraph>,
    /// The dot that continues the last text chunk; `None` after a break.
    next: Option<Dot>,
    /// The first deleted break of the text, once read: the paragraph's id when no break is visible.
    first_break: Option<Dot>,
}

impl Reader {
    /// Takes the visible character `character`, named `dot`, the next one of the text.
    fn take(&mut self, dot: Dot, character: char) {
        if character == PARAGRAPH_BREAK {
            let chunks = if self.paragraphs.is_empty() {
                std::mem::take(&mut self.start)
            } else {
                Vec::new()
            };
            self.paragraphs.push(Paragraph { id: dot, chunks });
            self.next = None;
            return;
        }
        let chunks = match self.paragraphs.last_mut() {
            Some(paragraph) => &mut paragraph.chunks,
            None => &mut self.start,
        };
        match chunks.last_mut() {
            Some(chunk) if self.next == Some(dot) => chunk.text.push(character),
            _ => chunks.push(TextChunk {
                first: dot,
                text: character.to_string(),
            }),
        }
        self.next = Some(Dot {
            opening: dot.opening,
            counter: dot.counter.saturating_add(1),
        });
    }

    /// The paragraphs read. Without a visible break, what was read is one paragraph, named by the first break of the
    /// text, a tombstone (D3073), if it ever held one: an empty paragraph when nothing is visible.
    fn finish(self) -> Vec<Paragraph> {
        if !self.paragraphs.is_empty() {
            return self.paragraphs;
        }
        self.first_break
            .map(|id| Paragraph { id, chunks: self.start })
            .into_iter()
            .collect()
    }
}
