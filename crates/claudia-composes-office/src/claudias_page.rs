//! The page as claudia puts it into a file, in the numbers that every format of texts writes: how large the page numbers are, and
//! where they stand. The layout library draws them so (`pageNumberItems` in `layout/src/apps/objects.ts`).

use claudia_exchange::{PageMargins, PageOrientation, PageSetup};

/// What stands between the number of a page and the number of all.
pub(crate) const BETWEEN: &str = " / ";

/// How large page numbers are, in points.
pub(crate) const NUMBER_SIZE: u32 = 9;

/// The colour of page numbers: black, as pale as claudia draws it.
pub(crate) const NUMBER_COLOR: &str = "595959";

/// How high the line with a page number is, in mpt.
pub(crate) const NUMBER_LINE: u32 = 10_800;

/// The width and the height of `page` as it lies, in mpt.
pub(crate) fn as_it_lies(page: &PageSetup) -> (u32, u32) {
    match page.orientation() {
        PageOrientation::Portrait => (page.short_side(), page.long_side()),
        PageOrientation::Landscape => (page.long_side(), page.short_side()),
    }
}

/// How far the line with a page number is from the lower edge, so that it stands in the middle of the margin.
pub(crate) fn below_number(margins: PageMargins) -> u32 {
    margins.bottom.saturating_sub(NUMBER_LINE) / 2
}
