//! Every page that the window lets somebody choose goes into a file and comes back the same.

use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use claudia_office_package::{Package, ReadLimits};
use proptest::prelude::*;

use crate::{BOTH, Format, alike, report_on, tenths, told};

/// The papers of the window's list, short side first, in mpt.
const PAPERS: [(u32, u32); 10] = [
    (841_890, 1_190_551),
    (595_276, 841_890),
    (419_528, 595_276),
    (297_638, 419_528),
    (498_898, 708_661),
    (612_000, 792_000),
    (612_000, 1_008_000),
    (792_000, 1_224_000),
    (522_000, 756_000),
    (540_000, 960_000),
];

const ORIENTATIONS: [PageOrientation; 2] = [PageOrientation::Portrait, PageOrientation::Landscape];

/// Its three choices of margins, and none.
const MARGINS: [u32; 4] = [127, 250, 350, 0];

fn goes_there_and_back(page: PageSetup) {
    for format in BOTH {
        let file = format.write(&report_on(page));
        assert!(file.report.is_empty());
        let back = format.read(&file.bytes);
        assert_eq!(told(&back.report), [], "{format:?}: {page:?}");
        assert_eq!(back.text, report_on(page), "{format:?}");
    }
}

#[test]
fn every_known_paper_comes_back_whichever_way_it_lies() {
    for (width, height) in PAPERS {
        for orientation in ORIENTATIONS {
            for margin in MARGINS {
                for page_numbers in [false, true] {
                    let margins = alike(tenths(margin));
                    // The smallest paper has no room within the widest margins.
                    if let Ok(page) = PageSetup::new(width, height, orientation, margins, page_numbers) {
                        goes_there_and_back(page);
                    }
                }
            }
        }
    }
}

proptest! {
    /// Must not break: E18.10. The key risk of a page of somebody's own: it changes a little each time the file is sent.
    #[test]
    fn must_not_break_a_page_of_somebodys_own_comes_back(
        sides in (250_u32..=12_000, 250_u32..=12_000),
        shares in prop::array::uniform4(0_u32..=100),
        is_wide: bool,
        page_numbers: bool,
    ) {
        let short = sides.0.min(sides.1);
        // Each pair of margins leaves at least 10 mm and a little.
        let margin = |share: u32| tenths((short - 102) * share / 200);
        let [top, right, bottom, left] = shares.map(margin);
        let margins = PageMargins { top, right, bottom, left };
        let orientation = ORIENTATIONS[usize::from(is_wide)];
        goes_there_and_back(PageSetup::new(tenths(sides.0), tenths(sides.1), orientation, margins, page_numbers).unwrap());
    }
}

#[test]
fn the_page_of_a_word_file_goes_on_in_an_opendocument_text() {
    let page = PageSetup::default().with_page_numbers(true);
    let word = Format::Word.read(&Format::Word.write(&report_on(page)).bytes);
    let odt = Format::OpenDocument.read(&Format::OpenDocument.write(&word.text).bytes);
    assert_eq!(odt.text, report_on(page));
}

/// Nothing but what the file says of it tells how a square page lies.
#[test]
fn a_square_page_lies_as_before() {
    let margins = alike(tenths(250));
    for orientation in ORIENTATIONS {
        goes_there_and_back(PageSetup::new(tenths(2000), tenths(2000), orientation, margins, false).unwrap());
    }
}

/// Each program counts the pages itself, so the numbers are fields.
#[test]
fn page_numbers_are_fields() {
    let numbered = report_on(PageSetup::default().with_page_numbers(true));
    let part = |format: Format, name: &str| {
        let bytes = format.write(&numbered).bytes;
        let package = Package::open(&bytes, ReadLimits::default()).unwrap();
        String::from_utf8(package.read_part(name).unwrap()).unwrap()
    };
    let word = part(Format::Word, "word/footer1.xml");
    assert!(word.contains(" PAGE ") && word.contains(" NUMPAGES "), "{word}");
    let odt = part(Format::OpenDocument, "styles.xml");
    assert!(
        odt.contains("<text:page-number>") && odt.contains("<text:page-count>"),
        "{odt}"
    );
    // The number stands in the middle of the margin: 70.866 = 30.033 + 30.033 + 10.8.
    for said in [
        "fo:margin-bottom=\"30.033pt\"",
        "fo:min-height=\"40.833pt\"",
        "fo:margin-top=\"30.033pt\"",
    ] {
        assert!(odt.contains(said), "{said} in {odt}");
    }
}
