//! What a step did to a text, for the history (D3109): read from the step's primitives and the characters of the text,
//! in which a deleted one stays as a tombstone, so that it can be told long after.

use claudia_core::replication::{Dot, DotRange, Key, PARAGRAPH_BREAK, Primitive, Primitives, Sequence, Step};

/// How many characters of a step's words its description carries at most.
pub const STEP_WORDS_LENGTH: usize = 40;

/// What a step did, as its line in the history says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepDescription {
    /// It created the document.
    Created,
    /// It put words in.
    Typed(StepWords),
    /// It took words out.
    Deleted(StepWords),
    /// It took words out and put others in.
    Replaced {
        /// The words taken out.
        deleted: StepWords,
        /// The words put in.
        typed: StepWords,
    },
    /// It put in paragraph breaks and nothing else: one, as Enter does (D3121).
    NewParagraph,
    /// It took out paragraph breaks and nothing else, which joins paragraphs (D3034).
    JoinedParagraphs,
    /// It merged branches, and changed no text itself (D3027).
    Merged,
    /// Something this build has no words for, an undo among it.
    Other,
}

/// The words a step typed or deleted, from their start: every stretch of them, one after the other.
#[derive(Clone, PartialEq, Eq)]
pub struct StepWords {
    /// At most [`STEP_WORDS_LENGTH`] characters, a paragraph break among them as a space.
    pub text: String,
    /// Whether there were more.
    pub cut: bool,
}

impl StepDescription {
    /// What `step` did to the text `key`, whose characters `text` holds, those `step` deleted included.
    #[must_use]
    pub fn of(step: &Step<Primitives>, key: &Key, text: &Sequence<char>) -> Self {
        if step.is_creating() {
            return Self::Created;
        }
        // An undo reverses changes, which its own primitives would tell as if the person had made them.
        if step.undoes.is_some() {
            return Self::Other;
        }
        let primitives = &step.payload.0;
        if primitives.is_empty() && step.parents.len() > 1 {
            return Self::Merged;
        }
        let typed = read(primitives.iter().flat_map(|primitive| typed_by(primitive, key)));
        let deleted = read(primitives.iter().flat_map(|primitive| deleted_by(primitive, key, text)));
        match (deleted, typed) {
            (None, None) => Self::Other,
            (None, Some(Read::Breaks)) => Self::NewParagraph,
            (Some(Read::Breaks), None) => Self::JoinedParagraphs,
            (None, Some(typed)) => Self::Typed(typed.words()),
            (Some(deleted), None) => Self::Deleted(deleted.words()),
            (Some(deleted), Some(typed)) => Self::Replaced {
                deleted: deleted.words(),
                typed: typed.words(),
            },
        }
    }
}

/// The characters a step put in or took out, as read for its description.
enum Read {
    /// Paragraph breaks only.
    Breaks,
    Words(StepWords),
}

impl Read {
    /// The words read; breaks alone read as one space, as when a selected break is typed over.
    fn words(self) -> StepWords {
        match self {
            Self::Breaks => StepWords {
                text: " ".to_owned(),
                cut: false,
            },
            Self::Words(words) => words,
        }
    }
}

/// The first of `characters`, no more than the description needs; `None` when there are none.
fn read(characters: impl Iterator<Item = char>) -> Option<Read> {
    let first: Vec<char> = characters.take(STEP_WORDS_LENGTH + 1).collect();
    if first.is_empty() {
        return None;
    }
    if first.iter().all(|&character| character == PARAGRAPH_BREAK) {
        return Some(Read::Breaks);
    }
    let shown = first.iter().take(STEP_WORDS_LENGTH);
    Some(Read::Words(StepWords {
        text: shown
            .map(|&character| if character == PARAGRAPH_BREAK { ' ' } else { character })
            .collect(),
        cut: first.len() > STEP_WORDS_LENGTH,
    }))
}

/// The characters `primitive` puts into the text `key`.
fn typed_by<'a>(primitive: &'a Primitive, key: &Key) -> impl Iterator<Item = char> + use<'a> {
    let text = match primitive {
        Primitive::Insert { sequence, text, .. } if sequence == key => text.as_str(),
        _ => "",
    };
    text.chars()
}

/// The characters `primitive` takes out of the text `key`, as `text` still holds them.
fn deleted_by<'a>(
    primitive: &'a Primitive,
    key: &Key,
    text: &'a Sequence<char>,
) -> impl Iterator<Item = char> + use<'a> {
    let ranges = match primitive {
        Primitive::Delete { sequence, ranges } if sequence == key => ranges.as_slice(),
        _ => &[],
    };
    ranges.iter().flat_map(|range| characters_of(*range, text))
}

/// The characters of `range` in `text`, up to the first that is not there: a peer may name a range far longer than the
/// text, which must cost nothing.
fn characters_of(range: DotRange, text: &Sequence<char>) -> impl Iterator<Item = char> {
    (range.first..=range.last).map_while(move |counter| {
        text.character(Dot {
            opening: range.opening,
            counter,
        })
    })
}

impl std::fmt::Debug for StepWords {
    /// Leaves the words out, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StepWords")
            .field("cut", &self.cut)
            .finish_non_exhaustive()
    }
}
