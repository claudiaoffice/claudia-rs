//! The pages of a Word file: the section that the text begins with, the others, and the headers and footers that people see on
//! them.

use std::collections::{BTreeMap, BTreeSet};

use claudia_docx::{
    Alignment, Block, HeaderReference, PageLength, PageMargins, PageNumbering, PageSize, PaperOrientation, Paragraph,
    ParagraphItem, SectionColumns, SectionProperties, Settings, StyleRules, Toggle, WordFile,
};
use claudia_exchange::PageSetup;
use claudia_office::{LengthInFile, LossEffect, LossKind, PageInFile, ReadError};
use claudia_office_package::UnreadKind;

use super::blocks::WordText;
use super::writing::look_of_number;
use crate::let_go::{LetGo, let_go};
use crate::pages_of_text::{InMargin, PagesOfText};
use crate::text_draft::TextDraft;

/// The kinds of pages of a section that have headers and footers of their own, by Word's names.
const KINDS: [&str; 3] = ["default", "first", "even"];

/// What the sections of the text say of its pages, as far as they were read.
#[derive(Debug, Default)]
pub(super) struct SectionPages {
    pages: PagesOfText,
    has_even_pages: bool,
    /// The relationships of the last section's headers and footers, by [`KINDS`]. The next section has the same where it
    /// names none.
    headers: MarginsByKind,
    footers: MarginsByKind,
    /// Each header with the footer of the same pages: those that people see somewhere.
    seen: BTreeSet<(Option<String>, Option<String>)>,
}

type MarginsByKind = [Option<String>; 3];

impl SectionPages {
    /// Of a file with these settings.
    pub(super) fn new(settings: &Settings) -> Self {
        Self {
            has_even_pages: is_on(settings.has_even_pages.as_ref()),
            ..Self::default()
        }
    }

    /// The page of the document, once every section was read. `in_margins` says what is in each header and footer, by its part.
    pub(super) fn finish(
        mut self,
        file: &WordFile<'_>,
        text_part: &str,
        settings: Settings,
        in_margins: &BTreeMap<String, InMargin>,
        text: &mut TextDraft,
    ) -> PageSetup {
        let Settings {
            has_mirrored_margins,
            has_two_on_one,
            has_even_pages,
            is_booklet_from_right,
            is_booklet,
            unread,
        } = settings;
        let_go(LetGo::ForThePrograms, (has_even_pages, unread));
        if is_on(has_mirrored_margins.as_ref()) {
            self.pages.mirror();
        }
        let is_folded = [has_two_on_one, is_booklet_from_right, is_booklet];
        let is_folded = is_folded.iter().any(|toggle| is_on(toggle.as_ref()));
        text.lose_beside(LossKind::PageLayout, LossEffect::Changed, u32::from(is_folded));
        let in_margin = |relationship: &Option<String>| {
            let led_to = relationship.as_ref().and_then(|id| file.follow_id(text_part, id));
            let part = led_to.and_then(|led_to| led_to.target.part());
            part.and_then(|part| in_margins.get(part)).copied().unwrap_or_default()
        };
        for (header, footer) in &self.seen {
            self.pages.have(in_margin(header), in_margin(footer));
        }
        self.pages.finish(text)
    }

    /// Takes in the headers and footers that the next section names.
    fn name_margins(&mut self, headers: Vec<HeaderReference>, footers: Vec<HeaderReference>, has_first_page: bool) {
        take_named(&mut self.headers, headers);
        take_named(&mut self.footers, footers);
        let is_seen = [true, has_first_page, self.has_even_pages];
        for ((header, footer), is_seen) in self.headers.iter().zip(&self.footers).zip(is_seen) {
            if is_seen {
                self.seen.insert((header.clone(), footer.clone()));
            }
        }
    }
}

fn take_named(margins: &mut MarginsByKind, named: Vec<HeaderReference>) {
    for reference in named {
        let HeaderReference {
            pages,
            relationship,
            unread,
        } = reference;
        let_go(LetGo::ReportedWithTheWhole, unread);
        let kind = pages.as_deref().unwrap_or(KINDS[0]);
        for (margin, _) in margins.iter_mut().zip(KINDS).filter(|(_, name)| *name == kind) {
            margin.clone_from(&relationship);
        }
    }
}

fn is_on(toggle: Option<&Toggle>) -> bool {
    toggle.is_some_and(Toggle::is_on)
}

impl WordText<'_> {
    /// The pages of a section. What a document cannot have of them is a loss: several columns, room for the binding, and
    /// pages other than those that the text begins with.
    pub(super) fn section(&mut self, section: SectionProperties) -> Result<(), ReadError> {
        let SectionProperties {
            headers,
            footers,
            page,
            margins,
            numbering,
            columns,
            has_first_page,
            unread,
        } = section;
        let SectionColumns { count, unread: columns } = columns.unwrap_or_default();
        let_go(LetGo::HowAllLooks, columns);
        let has_columns = count.is_some_and(|count| count > 1);
        let margins = margins.unwrap_or_default();
        // What is no length may have been some room.
        let has_room_for_binding = margins.gutter.as_ref().is_some_and(|gutter| gutter.in_mpt() != Some(0));
        if has_columns || has_room_for_binding {
            self.draft.lose(LossKind::PageLayout, LossEffect::Changed);
        }
        // Only the running text has pages. Elsewhere no program heeds a section.
        if self.is_running_text {
            let pages = &mut self.context.pages;
            pages.name_margins(headers, footers, is_on(has_first_page.as_ref()));
            if is_counted_otherwise(numbering.unwrap_or_default(), pages.pages.is_empty()) {
                pages.pages.count_otherwise();
            }
            if pages.pages.take_in(&page_in_file(page.unwrap_or_default(), margins)) {
                self.draft.lose(LossKind::VariousPages, LossEffect::Changed);
            }
        } else {
            let_go(
                LetGo::NobodySeesIt,
                (headers, footers, page, margins, numbering, has_first_page),
            );
        }
        self.all_unread(unread)
    }
}

/// Whether the pages of a section are counted in other digits, or anew from a number on. The first one begins with 1 anyway.
fn is_counted_otherwise(numbering: PageNumbering, is_first: bool) -> bool {
    let PageNumbering { format, start, unread } = numbering;
    // Such as the number of the chapter before that of the page.
    let says_more = !unread.is_empty();
    let_go(LetGo::ReportedWithTheWhole, unread);
    says_more
        || format.is_some_and(|format| format != "decimal")
        || start.is_some_and(|start| !is_first || start != "1")
}

fn page_in_file(page: PageSize, margins: PageMargins) -> PageInFile {
    let PageSize {
        width,
        height,
        orientation,
        unread,
    } = page;
    // The number that a printer has for the paper.
    let_go(LetGo::ForThePrograms, unread);
    let PageMargins {
        top,
        right,
        bottom,
        left,
        header,
        footer,
        gutter,
        unread,
    } = margins;
    // Where a header and a footer stand, which are told of themselves, as the room for the binding is.
    let_go(LetGo::ReportedWithTheWhole, (header, footer, gutter, unread));
    let length = |written: Option<PageLength>| LengthInFile::of(written, |written| written.in_mpt());
    // Below 0 it is as wide as without the sign, and a tall header would lie over the text.
    let beside_a_header =
        |written: Option<PageLength>| LengthInFile::of(written, |written| written.in_mpt().map(i64::abs));
    PageInFile {
        width: length(width),
        height: length(height),
        lies_across: orientation == Some(PaperOrientation::Landscape),
        top: beside_a_header(top),
        right: length(right),
        bottom: beside_a_header(bottom),
        left: length(left),
    }
}

/// Whether the page number in `block` looks as claudia writes it: small, pale and in the middle.
pub(super) fn looks_as_claudias(block: &Block, rules: &StyleRules) -> bool {
    let Block::Paragraph(paragraph) = block else {
        return false;
    };
    let mut bare = Paragraph {
        items: Vec::new(),
        ..paragraph.clone()
    };
    let alignment = bare
        .properties
        .as_mut()
        .and_then(|properties| properties.alignment.take());
    let is_centred = alignment.is_some_and(|alignment| alignment.value == Some(Alignment::Center));
    let look = look_of_number();
    let looks_so = |item: &ParagraphItem| {
        // Nobody sees a bookmark. What people see and nobody knows makes the whole footer a lost one.
        if let ParagraphItem::Unread(unread) = item {
            return unread.kind == UnreadKind::Element;
        }
        let ParagraphItem::Run(run) = item else {
            return false;
        };
        let mut run = run.clone();
        let Some(properties) = run.properties.as_mut() else {
            return false;
        };
        let (color, size) = (properties.color.take(), properties.size.take());
        // The size of Hebrew and Arabic letters, of which there are none.
        properties.unread.retain(|unread| unread.name.local != "szCs");
        color == look.color && size == look.size && !rules.run_has_look(&run)
    };
    is_centred && !rules.has_look(&bare) && paragraph.items.iter().all(looks_so)
}
