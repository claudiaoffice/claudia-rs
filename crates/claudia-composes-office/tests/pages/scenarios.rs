//! The scenarios of `page-in-files.feature`, each named after its own.

use claudia_exchange::{PageMargins, PageOrientation, PageSetup};
use claudia_office::{LossEffect, LossKind};
use claudia_office_package::{Package, ReadLimits};

use crate::{BOTH, Format, a5, alike, changed, report_on, tenths, told};

/// Must not break: E18.10. The key risk of the page in an export: the file has another page than Ana chose, and nobody says so.
/// "Ana exports a text with a page of her own"; that `LibreOffice` shows it, `libreoffice.rs` checks.
#[test]
fn must_not_break_ana_exports_a_text_with_a_page_of_her_own() {
    let standard = PageSetup::default();
    let page =
        |width, height, orientation, margins| PageSetup::new(width, height, orientation, margins, false).unwrap();
    let landscape = PageOrientation::Landscape;
    let pages = [
        a5(),
        page(
            standard.short_side(),
            standard.long_side(),
            landscape,
            standard.margins(),
        ),
        page(
            tenths(2000),
            tenths(2000),
            PageOrientation::Portrait,
            standard.margins(),
        ),
        page(
            standard.short_side(),
            standard.long_side(),
            PageOrientation::Portrait,
            alike(tenths(350)),
        ),
        standard.with_page_numbers(true),
    ];
    for format in BOTH {
        for page in pages {
            let file = format.write(&report_on(page));
            assert!(file.report.is_empty(), "everything in the text is in the file");
            assert_eq!(format.read(&file.bytes).text, report_on(page), "{format:?}");
        }
    }
}

/// The file says it in words of its format, as programs differ in what they take for a page that nobody chose.
#[test]
fn nobody_has_changed_the_page() {
    let says = |format: Format, part: &str| {
        let file = format.write(&report_on(PageSetup::default()));
        let package = Package::open(&file.bytes, ReadLimits::default()).unwrap();
        String::from_utf8(package.read_part(part).unwrap()).unwrap()
    };
    let word = says(Format::Word, "word/document.xml");
    let section = "<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1417\" w:right=\"1417\" w:bottom=\"1417\" \
        w:left=\"1417\" w:header=\"0\" w:footer=\"601\" w:gutter=\"0\"/></w:sectPr>";
    assert!(word.contains(section), "{word}");
    let odt = says(Format::OpenDocument, "styles.xml");
    for said in [
        "fo:page-width=\"595.276pt\"",
        "fo:page-height=\"841.890pt\"",
        "style:print-orientation=\"portrait\"",
        "style:num-format=\"1\"",
        "fo:margin-top=\"70.866pt\"",
        "fo:margin-right=\"70.866pt\"",
        "fo:margin-bottom=\"70.866pt\"",
        "fo:margin-left=\"70.866pt\"",
        "<style:master-page style:name=\"Standard\" style:page-layout-name=\"Mpm1\"/>",
    ] {
        assert!(odt.contains(said), "{said} in {odt}");
    }
    assert!(!odt.contains("footer"), "{odt}");
}

/// Must not break: E18.10. The key risk of a file sent back: the page is a little other than before, or is told of as lost.
#[test]
fn must_not_break_the_file_comes_back_unchanged() {
    let page = a5().with_page_numbers(true);
    for format in BOTH {
        let back = format.read(&format.write(&report_on(page)).bytes);
        assert_eq!(told(&back.report), [], "{format:?}: everything in the file comes along");
        assert_eq!(back.text.page(), page, "{format:?}");
    }
}

/// Must not break: E18.10. The key risk of the page in an import: Ana prints Ben's letter on another paper than he wrote it for.
#[test]
fn must_not_break_a_letter_on_letter_paper() {
    let margins = PageMargins {
        top: tenths(300),
        right: tenths(200),
        bottom: tenths(300),
        left: tenths(200),
    };
    let page = PageSetup::new(612_000, 792_000, PageOrientation::Portrait, margins, false).unwrap();
    for format in BOTH {
        let letter = format.file("letter-paper");
        assert_eq!(told(&letter.report), [], "{format:?}: claudia says nothing of the page");
        assert_eq!(letter.text.page(), page, "{format:?}");
    }
}

#[test]
fn page_numbers_in_the_footer() {
    for format in BOTH {
        let numbered = format.file("page-number-at-the-right");
        assert_eq!(told(&numbered.report), changed(LossKind::PageNumber), "{format:?}");
        assert!(numbered.text.page().has_page_numbers(), "{format:?}");
    }
}

#[test]
fn a_footer_with_words() {
    for format in BOTH {
        let draft = format.file("footer-with-words");
        assert_eq!(
            told(&draft.report),
            [(LossEffect::Gone, LossKind::HeaderOrFooter, 1)],
            "{format:?}"
        );
        assert!(!draft.text.page().has_page_numbers(), "{format:?}");
    }
}

#[test]
fn pages_of_several_kinds_in_one_file() {
    for format in BOTH {
        let several = format.file("wide-page-between");
        let told = told(&several.report);
        assert!(
            told.contains(&(LossEffect::Changed, LossKind::VariousPages, 1)),
            "{format:?}: {told:?}"
        );
        let page = several.text.page();
        assert_eq!(page.orientation(), PageOrientation::Portrait, "{format:?}");
        assert_eq!(
            (page.short_side(), page.margins()),
            (595_276, alike(72_000)),
            "{format:?}: that of the first page"
        );
    }
}

#[test]
fn a_page_that_claudia_cant_have() {
    for format in BOTH {
        let narrow = format.file("margins-without-room");
        assert_eq!(told(&narrow.report), changed(LossKind::UnusablePage), "{format:?}");
        assert_eq!(narrow.text.page(), PageSetup::default(), "{format:?}");
    }
}

#[test]
fn things_on_the_page_that_claudia_doesnt_have() {
    let expected = PageSetup::new(595_276, 841_890, PageOrientation::Portrait, alike(72_000), false);
    for format in BOTH {
        for thing in ["two-columns", "page-border", "room-for-binding"] {
            let with_thing = format.file(thing);
            assert_eq!(
                told(&with_thing.report),
                changed(LossKind::PageLayout),
                "{format:?}: {thing}"
            );
            assert_eq!(
                Ok(with_thing.text.page()),
                expected,
                "{format:?}: {thing} costs nothing else"
            );
        }
    }
}
