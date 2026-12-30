//! The view of a compose (glossary: view; D3198, D3269): what somebody who may only look gets in place of the steps.

use std::cmp::Reverse;
use std::collections::BTreeSet;

use claudia_core::replication::{Dot, PARAGRAPH_BREAK, Replica, Sequence, SequenceElement, VersionVector};
use claudia_core::storage::{PeopleRecordId, Store};
use claudia_exchange::PageSetup;
use claudia_page::{page_from_bytes, page_of, page_to_bytes};
use serde::{Deserialize, Serialize};

use crate::{TextChunk, body_key};

/// The version of the bytes of a [`ComposeView`], their first byte. Those of version 1 have no page.
pub const COMPOSE_VIEW_FORMAT: u8 = 2;

/// The version before the page came into a view.
const WITHOUT_PAGE: u8 = 1;

/// What the device that made a view knew: everything its text depends on. Two devices that know the same have the same text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewSource {
    /// How far it had the steps of each opening.
    pub steps: VersionVector,
    /// How far it had the claims and releases of each opening: a claim hides steps (D3032).
    pub locks: VersionVector,
    /// The people records it knew: they say whose steps count (D3197).
    pub people: BTreeSet<PeopleRecordId>,
}

/// The body of a compose on main as it is now: its visible characters with their ids, its page, and what it was made from. Nothing
/// deleted is in it, no id of something deleted, no history and nobody's name.
///
/// The ids are those the characters have in the document, so a place in one view is found again in the next. That ids are
/// missing between two characters shows that something was there, not what.
#[derive(Clone, PartialEq, Eq)]
pub struct ComposeView {
    source: ViewSource,
    chunks: Vec<ViewChunk>,
    page: PageSetup,
}

/// Visible characters one after the other with consecutive dots of one opening, paragraph breaks among them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ViewChunk {
    first: Dot,
    text: String,
}

/// A paragraph of a view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewParagraph {
    /// The dot of its break; `None` when no break of the text is visible, as the id the document gives the one paragraph then is
    /// that of a deleted break (D3073).
    pub id: Option<Dot>,
    /// Its visible characters, as in a [`Paragraph`](crate::Paragraph).
    pub chunks: Vec<TextChunk>,
}

impl ComposeView {
    /// The view of the compose `replica` holds, whose device knows the people records `people` and judged the history by them,
    /// as every device does, with no exception for its own user.
    #[must_use]
    pub fn of<S: Store>(replica: &Replica<S>, people: BTreeSet<PeopleRecordId>) -> Self {
        let has = replica.acknowledged();
        let mut chunks: Vec<ViewChunk> = Vec::new();
        let mut next = None;
        let elements = replica
            .content()
            .text(&body_key())
            .into_iter()
            .flat_map(Sequence::elements);
        for element in elements.filter(SequenceElement::is_visible) {
            match chunks.last_mut() {
                Some(chunk) if next == Some(element.dot) => chunk.text.push(*element.value),
                _ => chunks.push(ViewChunk {
                    first: element.dot,
                    text: element.value.to_string(),
                }),
            }
            next = element
                .dot
                .counter
                .checked_add(1)
                .map(|counter| Dot { counter, ..element.dot });
        }
        Self {
            source: ViewSource {
                steps: has.steps,
                locks: has.locks,
                people,
            },
            chunks,
            page: page_of(replica.content().registers()),
        }
    }

    /// What it was made from.
    #[must_use]
    pub fn source(&self) -> &ViewSource {
        &self.source
    }

    /// The page it is printed on (D3288).
    #[must_use]
    pub fn page(&self) -> &PageSetup {
        &self.page
    }

    /// Its characters in order, each with its id, paragraph breaks among them.
    pub fn characters(&self) -> impl Iterator<Item = (Dot, char)> + '_ {
        self.chunks.iter().flat_map(|chunk| {
            let dots = (chunk.first.counter..=u64::MAX).map(|counter| Dot { counter, ..chunk.first });
            dots.zip(chunk.text.chars())
        })
    }

    /// Its paragraphs in order, as [`paragraphs`](crate::paragraphs) reads those of the document; without a visible break one,
    /// which has no id.
    #[must_use]
    pub fn paragraphs(&self) -> Vec<ViewParagraph> {
        // What comes before the first break belongs to its paragraph.
        let mut paragraphs = vec![ViewParagraph {
            id: None,
            chunks: Vec::new(),
        }];
        for chunk in &self.chunks {
            let mut first = chunk.first;
            for (number, text) in chunk.text.split(PARAGRAPH_BREAK).enumerate() {
                if number > 0 {
                    begin_paragraph(&mut paragraphs, first);
                    first.counter += 1;
                }
                if let Some(paragraph) = paragraphs.last_mut().filter(|_| !text.is_empty()) {
                    paragraph.chunks.push(TextChunk {
                        first,
                        text: text.to_owned(),
                    });
                }
                first.counter += length(text);
            }
        }
        paragraphs
    }

    /// Whether of this view, whose id is `id`, and `other` of the same document, whose id is `other_id`, this one counts: the one
    /// whose device knew more people records; then the one made from more steps, claims and releases; then the one with the
    /// lower id. A view made from all another was made from, and more, so always counts before it.
    ///
    /// It takes the views at their word: compare only one whose people records are all known here, or a dishonest device could put
    /// its view before every other by naming records that don't exist.
    pub fn counts_before<I: Ord>(&self, id: &I, other: &Self, other_id: &I) -> bool {
        (self.source.rank(), Reverse(id)) > (other.source.rank(), Reverse(other_id))
    }

    /// Its bytes, to be sealed: the version, then the view encoded with `postcard`.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        [
            &[COMPOSE_VIEW_FORMAT],
            encode(&(&self.source, &self.chunks, page_to_bytes(&self.page))).as_slice(),
        ]
        .concat()
    }

    /// The view that `bytes` hold; one of version 1 has the default page.
    ///
    /// # Errors
    ///
    /// When they are of a newer version, or no view: one that names a character twice, or one that what it was made from doesn't
    /// have, or has a page that can't be printed, is none.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ComposeViewError> {
        let (&format, encoded) = bytes.split_first().ok_or(ComposeViewError::Malformed)?;
        if format > COMPOSE_VIEW_FORMAT {
            return Err(ComposeViewError::NewerFormat { found: format });
        }
        let read = match format {
            COMPOSE_VIEW_FORMAT => decode::<(ViewSource, Vec<ViewChunk>, Vec<u8>)>(encoded)
                .and_then(|(source, chunks, page)| Some((source, chunks, page_from_bytes(&page)?))),
            WITHOUT_PAGE => decode(encoded).map(|(source, chunks)| (source, chunks, PageSetup::default())),
            _ => None,
        };
        read.filter(|(source, chunks, _)| are_sound(chunks, &source.steps))
            .map(|(source, chunks, page)| Self { source, chunks, page })
            .ok_or(ComposeViewError::Malformed)
    }
}

impl std::fmt::Debug for ComposeView {
    /// Leaves the words out, so that they reach no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ComposeView")
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

impl ViewSource {
    /// How much it is, so that whatever includes another one is more: that keeps any two views in one order, on every device.
    fn rank(&self) -> (usize, u128) {
        (self.people.len(), self.steps.total() + self.locks.total())
    }
}

impl ViewChunk {
    /// The dot that would continue it, if a counter is left.
    fn next(&self) -> Option<Dot> {
        let counter = self.first.counter.checked_add(length(&self.text))?;
        Some(Dot { counter, ..self.first })
    }
}

/// Begins the paragraph of the visible break `id`. The first one takes in what came before it.
fn begin_paragraph(paragraphs: &mut Vec<ViewParagraph>, id: Dot) {
    match paragraphs.as_mut_slice() {
        [first] if first.id.is_none() => first.id = Some(id),
        _ => paragraphs.push(ViewParagraph {
            id: Some(id),
            chunks: Vec::new(),
        }),
    }
}

/// Whether `chunks`, read from bytes of whoever made them, name characters of `steps` only, and none twice.
fn are_sound(chunks: &[ViewChunk], steps: &VersionVector) -> bool {
    let mut ranges = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        let Some(next) = chunk.next() else {
            return false;
        };
        if chunk.text.is_empty() || chunk.first.counter == 0 || next.counter - 1 > steps.last(next.opening) {
            return false;
        }
        ranges.push((chunk.first, next));
    }
    ranges.sort_unstable();
    ranges.windows(2).all(|pair| pair[0].1 <= pair[1].0)
}

fn encode(view: &impl Serialize) -> Vec<u8> {
    #[expect(
        clippy::expect_used,
        reason = "postcard writes these types to a growing vector without failing"
    )]
    postcard::to_allocvec(view).expect("a view always encodes")
}

/// What `bytes` hold and nothing after it.
fn decode<T: for<'a> Deserialize<'a>>(bytes: &[u8]) -> Option<T> {
    match postcard::take_from_bytes(bytes) {
        Ok((read, [])) => Some(read),
        _ => None,
    }
}

/// How many dots the characters of `text` take.
fn length(text: &str) -> u64 {
    u64::try_from(text.chars().count()).unwrap_or(u64::MAX)
}

/// Why bytes could not be read as a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeViewError {
    /// They are of a newer version than this one reads.
    NewerFormat {
        /// The version they name.
        found: u8,
    },
    /// They are no view.
    Malformed,
}

impl std::fmt::Display for ComposeViewError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NewerFormat { found } => write!(
                formatter,
                "the view is in format {found}, newer than format {COMPOSE_VIEW_FORMAT} that this version reads"
            ),
            Self::Malformed => write!(formatter, "the bytes are not a view"),
        }
    }
}

impl std::error::Error for ComposeViewError {}
