//! One loss of an import or export (D3242).

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::shown_text::shown;

/// How many spots, and how many details, a loss tells of; the count says how many there were in all.
const EXAMPLES: usize = 3;

/// The most characters of one detail.
const DETAIL_LENGTH: usize = 60;

/// Whether something is gone or came along changed. What is gone orders first, as a person reads it first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LossEffect {
    /// It does not come along, its words included.
    Gone,
    /// It comes along as something else, such as the words of a table as plain paragraphs.
    Changed,
}

impl LossEffect {
    /// Both effects.
    pub const ALL: [Self; 2] = [Self::Gone, Self::Changed];

    /// Its name in the documents people keep (D3247), which never changes.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Gone => "gone",
            Self::Changed => "changed",
        }
    }

    /// The effect named `code`; `None` for one this build does not know.
    #[must_use]
    pub fn of_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|effect| effect.code() == code)
    }
}

/// What a loss is about: a thing a person knows, never a name from a file format (D3242). The list is closed, so that the
/// compiler asks for the words of each kind, and grows with each app and feature. The kinds order as a report lists
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LossKind {
    /// What somebody noted beside the text.
    Comment,
    /// The lines at the top and the bottom of every page.
    HeaderOrFooter,
    /// A program inside the file.
    Macro,
    /// A picture.
    Picture,
    /// A drawing: lines, arrows, shapes without words, and diagrams with theirs.
    Drawing,
    /// A chart.
    Chart,
    /// A file of another program inside the file, such as a workbook shown in a text.
    EmbeddedFile,
    /// The signature that says who signed the file and that nobody changed it since.
    DigitalSignature,
    /// What the text was before, kept as whole texts inside the file.
    EarlierVersion,
    /// How words and paragraphs look: bold words, headings, lists.
    TextLook,
    /// How the text lies on its pages: page breaks, columns, borders, room for the binding.
    PageLayout,
    /// Pages of several kinds: some upright and some wide, or with other margins. All are alike then.
    VariousPages,
    /// A page that no document can have, as its margins leave no room or its paper is too small. It becomes the default one.
    UnusablePage,
    /// The numbers of the pages, which claudia puts in a place and a form of its own.
    PageNumber,
    /// A change that somebody tracked, which comes in as if accepted.
    TrackedChange,
    /// A table.
    Table,
    /// A field of a form, to be filled in.
    FormField,
    /// A box of text beside the running text.
    TextBox,
    /// Where a link leads, to a web address or to another spot of the text. Its words come along.
    Link,
    /// Words that another program keeps up to date: a table of contents, a date, the number of a page.
    UpdatingField,
    /// A formula, which comes in as a line of characters.
    Formula,
    /// A sign that only one font has, such as one of Wingdings.
    Symbol,
    /// Words that are in the file but not shown, and are shown now.
    HiddenText,
    /// A note at the foot of a page or the end of the text.
    Footnote,
    /// Something in the file that claudia does not know.
    SomethingUnknown,
}

impl LossKind {
    /// Every kind of this build, as a report lists them.
    pub const ALL: [Self; 25] = [
        Self::Comment,
        Self::HeaderOrFooter,
        Self::Macro,
        Self::Picture,
        Self::Drawing,
        Self::Chart,
        Self::EmbeddedFile,
        Self::DigitalSignature,
        Self::EarlierVersion,
        Self::TextLook,
        Self::PageLayout,
        Self::VariousPages,
        Self::UnusablePage,
        Self::PageNumber,
        Self::TrackedChange,
        Self::Table,
        Self::FormField,
        Self::TextBox,
        Self::Link,
        Self::UpdatingField,
        Self::Formula,
        Self::Symbol,
        Self::HiddenText,
        Self::Footnote,
        Self::SomethingUnknown,
    ];

    /// Its name in the documents people keep (D3247), which never changes, whatever becomes of the variant's.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::Comment => "comment",
            Self::HeaderOrFooter => "header-or-footer",
            Self::Macro => "macro",
            Self::Picture => "picture",
            Self::Drawing => "drawing",
            Self::Chart => "chart",
            Self::EmbeddedFile => "embedded-file",
            Self::DigitalSignature => "digital-signature",
            Self::EarlierVersion => "earlier-version",
            Self::TextLook => "text-look",
            Self::PageLayout => "page-layout",
            Self::VariousPages => "various-pages",
            Self::UnusablePage => "unusable-page",
            Self::PageNumber => "page-number",
            Self::TrackedChange => "tracked-change",
            Self::Table => "table",
            Self::FormField => "form-field",
            Self::TextBox => "text-box",
            Self::Link => "link",
            Self::UpdatingField => "updating-field",
            Self::Formula => "formula",
            Self::Symbol => "symbol",
            Self::HiddenText => "hidden-text",
            Self::Footnote => "footnote",
            Self::SomethingUnknown => "something-unknown",
        }
    }

    /// The kind named `code`; `None` for one this build does not know.
    #[must_use]
    pub fn of_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }
}

/// Where in the document a loss was. Each app adds its own: a cell of a sheet, a slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LossSpot {
    /// The paragraph with this number, the first being 1, of the text that was made or written.
    Paragraph(NonZeroU32),
}

/// Something that is gone or came along changed, once or many times: a line of a [`LossReport`](crate::LossReport).
#[derive(Clone, PartialEq, Eq)]
pub struct Loss {
    kind: LossKind,
    effect: LossEffect,
    count: NonZeroU32,
    spots: BTreeSet<LossSpot>,
    details: BTreeSet<String>,
}

impl Loss {
    /// One loss of `kind`, with nothing said of where it was.
    #[must_use]
    pub fn new(kind: LossKind, effect: LossEffect) -> Self {
        Self {
            kind,
            effect,
            count: NonZeroU32::MIN,
            spots: BTreeSet::new(),
            details: BTreeSet::new(),
        }
    }

    /// The same loss, `count` times.
    #[must_use]
    pub fn times(mut self, count: NonZeroU32) -> Self {
        self.count = count;
        self
    }

    /// The same loss, at `spot`.
    #[must_use]
    pub fn at(mut self, spot: LossSpot) -> Self {
        self.spots.insert(spot);
        keep_first(&mut self.spots);
        self
    }

    /// The same loss, with which one it was, as the file names it: a font, a form field. Never a sentence, nor a name from
    /// the file format. It is cut to 60 characters; one with nothing to show says nothing.
    #[must_use]
    pub fn detailed(mut self, detail: &str) -> Self {
        let detail = shown(detail, DETAIL_LENGTH);
        if !detail.is_empty() {
            self.details.insert(detail);
            keep_first(&mut self.details);
        }
        self
    }

    /// What it is about.
    #[must_use]
    pub fn kind(&self) -> LossKind {
        self.kind
    }

    /// Whether it is gone or changed.
    #[must_use]
    pub fn effect(&self) -> LossEffect {
        self.effect
    }

    /// How many there were.
    #[must_use]
    pub fn count(&self) -> NonZeroU32 {
        self.count
    }

    /// Where the first of them were, in order, at most three.
    pub fn spots(&self) -> impl Iterator<Item = LossSpot> + '_ {
        self.spots.iter().copied()
    }

    /// Which ones they were, at most three, in alphabetical order. Never log one (coding standards §6).
    pub fn details(&self) -> impl Iterator<Item = &str> {
        self.details.iter().map(String::as_str)
    }

    /// Takes in `other`, of the same kind and effect.
    pub(crate) fn take_in(&mut self, other: Self) {
        self.count = self.count.saturating_add(other.count.get());
        self.spots.extend(other.spots);
        keep_first(&mut self.spots);
        self.details.extend(other.details);
        keep_first(&mut self.details);
    }
}

/// Keeps the first [`EXAMPLES`] of `examples`: the same ones, in whatever order they came.
fn keep_first<T: Ord>(examples: &mut BTreeSet<T>) {
    while examples.len() > EXAMPLES {
        examples.pop_last();
    }
}

impl std::fmt::Debug for Loss {
    /// Leaves the details out, which are words of the file, so that they reach no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Loss")
            .field("kind", &self.kind)
            .field("effect", &self.effect)
            .field("count", &self.count)
            .field("spots", &self.spots)
            .finish_non_exhaustive()
    }
}
