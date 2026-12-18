//! A text read as paragraphs, each holding its visible characters as chunks with their ids (D3045, D3073).

use claudia_core::replication::{Dot, PARAGRAPH_BREAK, Sequence};

/// A paragraph of a text: its paragraph break and the visible characters that belong to it (D3073), its break left
/// out. Every replica that holds the same characters reads the same paragraphs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paragraph {
    /// The paragraph's id: the dot of its break (D3045). That break is visible, but for a text where no break is: then
    /// it is the first break of the sequence, a tombstone, so that the paragraph keeps its id (D3073).
    pub id: Dot,
    /// Its visible characters, in order, as chunks. In the first paragraph, the characters that stand before its break
    /// come first (D3073).
    pub chunks: Vec<Chunk>,
}

/// Visible characters of one paragraph that stand next to each other with consecutive dots of one opening: the k-th
/// character's dot is `first` with the counter `k` more. It may hold the characters of several steps of the
/// opening, since their counters go on without gaps; a deleted character, another opening's character or a paragraph
/// break between two characters ends a chunk. Protocol 4 sends one as a run (D3013).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// The dot of its first character.
    pub first: Dot,
    /// Its characters; never empty, never a paragraph break.
    pub text: String,
}

/// The paragraphs of `text`, in order. A text that never held a paragraph break has none (D3073), and neither has a
/// text that shows no character at all.
#[must_use]
pub fn paragraphs(text: &Sequence<char>) -> Vec<Paragraph> {
    let mut reader = Reader::default();
    for (position, character) in text.text().chars().enumerate() {
        if let Some(dot) = text.id_at(position) {
            reader.take(dot, character);
        }
    }
    reader.finish(text)
}

/// Reads visible characters one after the other into paragraphs.
#[derive(Default)]
struct Reader {
    /// The chunks of the characters before the first visible break, until it comes.
    head: Vec<Chunk>,
    /// The paragraphs of the visible breaks read so far.
    paragraphs: Vec<Paragraph>,
    /// The dot that continues the last chunk; `None` after a break.
    next: Option<Dot>,
}

impl Reader {
    /// Takes the visible character `character`, named `dot`, the next one of the text.
    fn take(&mut self, dot: Dot, character: char) {
        if character == PARAGRAPH_BREAK {
            let chunks = if self.paragraphs.is_empty() {
                std::mem::take(&mut self.head)
            } else {
                Vec::new()
            };
            self.paragraphs.push(Paragraph { id: dot, chunks });
            self.next = None;
            return;
        }
        let chunks = match self.paragraphs.last_mut() {
            Some(paragraph) => &mut paragraph.chunks,
            None => &mut self.head,
        };
        match chunks.last_mut() {
            Some(chunk) if self.next == Some(dot) => chunk.text.push(character),
            _ => chunks.push(Chunk {
                first: dot,
                text: character.to_string(),
            }),
        }
        self.next = Some(Dot {
            opening: dot.opening,
            counter: dot.counter.saturating_add(1),
        });
    }

    /// The paragraphs read. Without a visible break, the characters read belong to the paragraph the kernel names for
    /// them, the first break of `text` (D3073), if it ever held one.
    fn finish(self, text: &Sequence<char>) -> Vec<Paragraph> {
        if !self.paragraphs.is_empty() {
            return self.paragraphs;
        }
        let first = self.head.first().and_then(|chunk| text.paragraph_of(chunk.first));
        first
            .map(|id| Paragraph { id, chunks: self.head })
            .into_iter()
            .collect()
    }
}
