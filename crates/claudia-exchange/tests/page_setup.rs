//! The page of a document as a plain value: which pages there can be, whichever app prints them.

use claudia_exchange::{PageMargins, PageOrientation, PageRefusal, PageSetup};
use proptest::prelude::*;

/// 25 mm, 1200 mm and 10 mm as the layout library has them (`layout/src/units.ts`).
const SHORTEST: u32 = 70_866;
const LONGEST: u32 = 3_401_575;
const ROOM: u32 = 28_346;

fn margins(top: u32, right: u32, bottom: u32, left: u32) -> PageMargins {
    PageMargins {
        top,
        right,
        bottom,
        left,
    }
}

fn paper(width: u32, height: u32) -> Result<PageSetup, PageRefusal> {
    PageSetup::new(width, height, PageOrientation::Portrait, PageMargins::default(), false)
}

fn with_margins(margins: PageMargins) -> Result<PageSetup, PageRefusal> {
    PageSetup::new(300_000, 400_000, PageOrientation::Portrait, margins, false)
}

#[test]
fn a_new_document_is_a4_upright_with_margins_of_2_5_cm_and_no_page_numbers() {
    let page = PageSetup::default();
    assert_eq!((page.short_side(), page.long_side()), (595_276, 841_890));
    assert_eq!(page.orientation(), PageOrientation::Portrait);
    assert_eq!(page.margins(), margins(70_866, 70_866, 70_866, 70_866));
    assert!(!page.has_page_numbers());
    let same = PageSetup::new(595_276, 841_890, page.orientation(), page.margins(), false);
    assert_eq!(same, Ok(page), "it is a page like any other");
}

#[test]
fn a_page_keeps_what_it_is_made_of_and_its_short_side_comes_first() {
    let chosen = margins(1, 2, 3, 4);
    let page = PageSetup::new(400_000, 300_000, PageOrientation::Landscape, chosen, true).unwrap();
    assert_eq!((page.short_side(), page.long_side()), (300_000, 400_000));
    assert_eq!(page.orientation(), PageOrientation::Landscape);
    assert_eq!(page.margins(), chosen);
    assert!(page.has_page_numbers());
    let turned = PageSetup::new(300_000, 400_000, PageOrientation::Landscape, chosen, true);
    assert_eq!(turned, Ok(page), "one page, one value");
}

#[test]
fn a_side_is_25_to_1200_mm_long() {
    assert!(paper(SHORTEST, LONGEST).is_ok());
    assert!(paper(LONGEST, SHORTEST).is_ok());
    for (width, height) in [
        (SHORTEST - 1, 400_000),
        (400_000, SHORTEST - 1),
        (400_000, LONGEST + 1),
        (LONGEST + 1, 400_000),
        (0, 0),
        (u32::MAX, u32::MAX),
    ] {
        assert_eq!(paper(width, height), Err(PageRefusal::PaperSize), "{width} x {height}");
    }
}

#[test]
fn ten_millimetres_are_left_for_the_text_whichever_way_the_paper_lies() {
    let most = 300_000 - ROOM;
    assert!(with_margins(margins(most, most, 0, 0)).is_ok());
    assert!(with_margins(margins(0, 0, most, most)).is_ok());
    for too_wide in [
        margins(0, most, 0, 1),
        // Upright there would be room above and below; lying, there is none.
        margins(most, 0, 1, 0),
        margins(u32::MAX, 0, u32::MAX, 0),
        margins(0, u32::MAX, 0, u32::MAX),
    ] {
        assert_eq!(with_margins(too_wide), Err(PageRefusal::NoRoom), "{too_wide:?}");
    }
}

#[test]
fn a_refusal_says_what_is_wrong() {
    assert_eq!(
        PageRefusal::PaperSize.to_string(),
        "a side of the paper is shorter than 25 mm or longer than 1200 mm"
    );
    assert_eq!(
        PageRefusal::NoRoom.to_string(),
        "the margins leave less than 10 mm for what is on the page"
    );
}

proptest! {
    /// Turning a page never makes one that there can't be.
    #[test]
    fn a_page_can_be_turned(width: u32, height: u32, sides in proptest::array::uniform4(0_u32..400_000)) {
        let [top, right, bottom, left] = sides;
        let made = |orientation| PageSetup::new(width, height, orientation, margins(top, right, bottom, left), false);
        prop_assert_eq!(made(PageOrientation::Portrait).is_ok(), made(PageOrientation::Landscape).is_ok());
    }
}

#[test]
fn a_page_gets_its_numbers_and_loses_them_and_nothing_else() {
    let page = paper(419_528, 595_276).unwrap();
    let numbered = page.with_page_numbers(true);
    assert!(numbered.has_page_numbers() && !page.has_page_numbers());
    assert_eq!(numbered.short_side(), 419_528);
    assert_eq!(numbered.with_page_numbers(false), page);
}
