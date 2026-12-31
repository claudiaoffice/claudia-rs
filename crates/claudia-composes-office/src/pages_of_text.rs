//! The page of a text while its file is read (D3292, D3293): the one that the text begins with, whether the others are like it,
//! and whether the pages have numbers. Both formats of texts put it together with this.

use claudia_exchange::{PageRefusal, PageSetup};
use claudia_office::{LossEffect, LossKind, PageInFile};

use crate::text_draft::TextDraft;

/// What stands in a header or a footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum InMargin {
    /// Nothing that a person sees.
    #[default]
    Nothing,
    /// The number of the page and nothing else, just as claudia writes it.
    ClaudiasNumber,
    /// The number of the page and nothing else, in a form of its own.
    OtherNumber,
    /// Words or things, which stay out.
    Something,
}

impl InMargin {
    fn is_number(self) -> bool {
        matches!(self, Self::ClaudiasNumber | Self::OtherNumber)
    }
}

/// The pages that were read so far.
#[derive(Debug, Default)]
pub(crate) struct PagesOfText {
    /// The page that the text begins with, once it is known.
    first: Option<Result<PageSetup, PageRefusal>>,
    are_various: bool,
    has_numbers: bool,
    /// Whether some page has no number, or one other than claudia writes.
    has_other_numbers: bool,
}

impl PagesOfText {
    /// Takes in the next kind of page. Says whether it is another than the first.
    pub(crate) fn take_in(&mut self, page: &PageInFile) -> bool {
        let page = page.to_page();
        let is_other = *self.first.get_or_insert(page) != page;
        self.are_various |= is_other;
        is_other
    }

    /// Whether no kind of page was read yet.
    pub(crate) fn is_empty(&self) -> bool {
        self.first.is_none()
    }

    /// The pages on the left are those on the right in a mirror.
    pub(crate) fn mirror(&mut self) {
        if let Some(Ok(page)) = self.first {
            self.are_various |= page.margins().left != page.margins().right;
        }
    }

    /// Some pages have `header` and `footer`.
    pub(crate) fn have(&mut self, header: InMargin, footer: InMargin) {
        self.has_numbers |= header.is_number() || footer.is_number();
        self.has_other_numbers |= header.is_number() || footer != InMargin::ClaudiasNumber;
    }

    /// The pages are counted in another way than from 1 on in ordinary digits.
    pub(crate) fn count_otherwise(&mut self) {
        self.has_other_numbers = true;
    }

    /// The page of the document. What does not come along of the others goes into the report of `text`. A page that no document
    /// can have becomes the default one, and keeps its numbers.
    pub(crate) fn finish(self, text: &mut TextDraft) -> PageSetup {
        let mut lose = |kind, is_lost: bool| text.lose_beside(kind, LossEffect::Changed, u32::from(is_lost));
        let first = self.first.unwrap_or(Ok(PageSetup::default()));
        lose(LossKind::VariousPages, self.are_various);
        lose(LossKind::UnusablePage, first.is_err());
        lose(LossKind::PageNumber, self.has_numbers && self.has_other_numbers);
        first.unwrap_or_default().with_page_numbers(self.has_numbers)
    }
}
