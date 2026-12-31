//! What the kinds of pages of an `OpenDocument` text say.

use std::fmt::Write as _;
use std::io::Cursor;

use claudia_composes_office::ImportedText;
use claudia_exchange::{PageOrientation, PageSetup};
use claudia_office::{LossEffect, LossKind};
use claudia_office_package::PackageWriter;

use crate::{Format, alike, changed, tenths, told};

type Told = Vec<(LossEffect, LossKind, u32)>;

const DECLARED: &str = "xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
     xmlns:text='urn:oasis:names:tc:opendocument:xmlns:text:1.0' \
     xmlns:table='urn:oasis:names:tc:opendocument:xmlns:table:1.0' \
     xmlns:draw='urn:oasis:names:tc:opendocument:xmlns:drawing:1.0' \
     xmlns:style='urn:oasis:names:tc:opendocument:xmlns:style:1.0' \
     xmlns:fo='urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0' \
     xmlns:svg='urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0' \
     xmlns:field='urn:openoffice:names:experimental:ooo-ms-interop:xmlns:field:1.0' \
     xmlns:loext='urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0' xmlns:x='urn:x'";

/// Styles by which a paragraph begins the page of the kind it is called after, and `T` for a table that begins `Wide`.
const BEGINNING: &str = "<style:style style:name='Wide' style:family='paragraph' style:master-page-name='Wide'/>\
     <style:style style:name='First' style:family='paragraph' style:master-page-name='First'/>\
     <style:style style:name='Gone' style:family='paragraph' style:master-page-name='Gone'/>\
     <style:style style:name='Five' style:family='paragraph'><style:paragraph-properties style:page-number='5'/></style:style>\
     <style:style style:name='One' style:family='paragraph'><style:paragraph-properties style:page-number='1'/></style:style>\
     <style:style style:name='T' style:family='table' style:master-page-name='Wide'/>";

fn text(body: &str, layouts: &str, pages: &str) -> Vec<u8> {
    let content = format!(
        "<office:document-content {DECLARED}><office:automatic-styles>{BEGINNING}</office:automatic-styles>\
         <office:body><office:text>{body}</office:text></office:body></office:document-content>"
    );
    let look = |name: &str, align: &str, look: &str| {
        format!(
            "<style:style style:name='{name}' style:family='paragraph' style:parent-style-name='Standard'>\
             <style:paragraph-properties fo:text-align='{align}'/><style:text-properties {look}/></style:style>"
        )
    };
    let looks = [
        look("Own", "center", "fo:font-size='9pt' style:font-size-asian='9pt' fo:color='#595959' loext:opacity='100%'"),
        look("Centred", "center", ""),
        look("Pale", "center", "fo:color='#595959'"),
        look("Large", "center", "fo:font-size='12pt' fo:color='#595959'"),
        look("Red", "center", "fo:font-size='9pt' fo:color='#ff0000'"),
        look("Right", "end", "fo:font-size='9pt' fo:color='#595959'"),
        look("Bold", "center", "fo:font-size='9pt' fo:color='#595959' fo:font-weight='bold'"),
        "<style:style style:name='Small' style:family='text'><style:text-properties fo:font-size='9pt' fo:color='#595959'/>\
         </style:style>"
            .to_owned(),
    ];
    let styles = format!(
        "<office:document-styles {DECLARED}><office:styles><style:style style:name='Standard' style:family='paragraph'/>\
         </office:styles><office:automatic-styles>{}{layouts}</office:automatic-styles>\
         <office:master-styles>{pages}</office:master-styles></office:document-styles>",
        looks.concat()
    );
    let mut package = PackageWriter::new(Cursor::new(Vec::new()));
    package.add("content.xml", content.as_bytes()).unwrap();
    package.add("styles.xml", styles.as_bytes()).unwrap();
    package.finish().unwrap().into_inner()
}

fn import(body: &str, layouts: &str, pages: &str) -> ImportedText {
    Format::OpenDocument.read(&text(body, layouts, pages))
}

fn layout(name: &str, says: &str, rooms: &str) -> String {
    format!("<style:page-layout style:name='{name}'><style:page-layout-properties {says}/>{rooms}</style:page-layout>")
}

/// The kind of page `name` with the layout of that name.
fn page(name: &str, more: &str, margins: &str) -> String {
    format!(
        "<style:master-page style:name='{name}' style:page-layout-name='{name}' {more}>{margins}</style:master-page>"
    )
}

fn p(style: &str, items: &str) -> String {
    format!("<text:p text:style-name='{style}'>{items}</text:p>")
}

/// Three kinds of pages: `Standard` upright, `Wide`, and `First`, which is like the first and has that after it.
fn kinds() -> (String, String) {
    let wide = "fo:page-width='29.7cm' fo:page-height='21cm'";
    let layouts = layout("Standard", "", "") + &layout("Wide", wide, "") + &layout("First", "", "");
    let pages =
        page("Wide", "", "") + &page("Standard", "", "") + &page("First", "style:next-style-name='Standard'", "");
    (layouts, pages)
}

fn orientation_and_losses(body: &str) -> (PageOrientation, Told) {
    let (layouts, pages) = kinds();
    let imported = import(body, &layouts, &pages);
    (imported.text.page().orientation(), told(&imported.report))
}

#[test]
fn a_text_begins_with_the_page_that_its_first_paragraph_names() {
    let (upright, wide) = (PageOrientation::Portrait, PageOrientation::Landscape);
    assert_eq!(
        orientation_and_losses(&p("Standard", "a")),
        (upright, vec![]),
        "without a name the standard one"
    );
    assert_eq!(orientation_and_losses(&p("Wide", "a")), (wide, vec![]));
    assert_eq!(
        orientation_and_losses(&p("Gone", "a")),
        (upright, vec![]),
        "a name that nothing has"
    );
    let table = "<table:table table:style-name='T'><table:table-row><table:table-cell><text:p>x</text:p></table:table-cell>\
        </table:table-row></table:table>";
    assert_eq!(orientation_and_losses(table), (wide, changed(LossKind::Table)));
    let in_section = format!("<text:section text:name='S'>{}</text:section>", p("Wide", "a"));
    assert_eq!(orientation_and_losses(&in_section), (wide, vec![]));
    // The first kind there is, if none is the standard one.
    let only = import(&p("Standard", "a"), &kinds().0, &page("Wide", "", ""));
    assert_eq!(only.text.page().orientation(), wide);
}

#[test]
fn other_kinds_of_pages_are_told_of_where_the_text_comes_to_them() {
    let layout_too = |kind| {
        vec![
            (LossEffect::Changed, LossKind::PageLayout, 1),
            (LossEffect::Changed, kind, 1),
        ]
    };
    let later = orientation_and_losses(&(p("Standard", "a") + &p("Wide", "b")));
    assert_eq!(
        later,
        (PageOrientation::Portrait, layout_too(LossKind::VariousPages)),
        "and a page ends there"
    );
    assert_eq!(
        orientation_and_losses(&p("First", "a")).1,
        [],
        "the one after it is like it"
    );
    let (layouts, _) = kinds();
    let follows =
        page("First", "style:next-style-name='Wide'", "") + &page("Wide", "style:next-style-name='First'", "");
    assert_eq!(
        told(&import(&p("First", "a"), &layouts, &follows).report),
        changed(LossKind::VariousPages)
    );
}

fn page_of(says: &str, rooms: &str, margins: &str) -> (Told, PageSetup) {
    let imported = import(
        &p("Standard", "a"),
        &layout("Standard", says, rooms),
        &page("Standard", "", margins),
    );
    (told(&imported.report), imported.text.page())
}

/// As a Word file says it: from the edge of the paper to the text.
#[test]
fn a_margin_reaches_to_the_text() {
    assert_eq!(page_of("fo:margin='2cm'", "", ""), {
        let page = PageSetup::new(595_276, 841_890, PageOrientation::Portrait, alike(tenths(200)), false);
        (vec![], page.unwrap())
    });
    let rooms = "<style:header-style><style:header-footer-properties fo:min-height='1cm' fo:margin-bottom='5mm'/></style:header-style>\
        <style:footer-style><style:header-footer-properties svg:height='15mm' fo:min-height='1mm'/></style:footer-style>";
    let empty = "<style:header><text:p/></style:header><style:footer><text:p/></style:footer>";
    let margins = |says, margins| page_of(says, rooms, margins).1.margins();
    let with_both = margins("fo:margin='2cm' fo:margin-left='1cm'", empty);
    assert_eq!([with_both.top, with_both.bottom], [tenths(300), tenths(350)]);
    assert_eq!([with_both.left, with_both.right], [tenths(100), tenths(200)]);
    assert_eq!(
        margins("fo:margin='2cm'", ""),
        alike(tenths(200)),
        "without a header there is no room for one"
    );
    let off = "<style:header style:display='false'><text:p/></style:header><style:footer style:display='false'/>";
    assert_eq!(
        margins("fo:margin='2cm'", off),
        alike(tenths(200)),
        "nor for one that is switched off"
    );
    let unsaid = margins("", empty);
    assert_eq!([unsaid.top, unsaid.bottom], [tenths(350), tenths(400)]);
}

/// A border has room on its inner side.
#[test]
fn the_room_beside_a_border_is_a_part_of_the_margin() {
    let margins = |says| {
        let (told, page) = page_of(&format!("fo:margin='1cm' {says}"), "", "");
        (told, page.margins())
    };
    let two = alike(tenths(200));
    let bordered = margins("fo:border='1pt solid #000000' fo:padding='1cm'");
    assert_eq!(bordered, (changed(LossKind::PageLayout), two));
    assert_eq!(margins("fo:padding='1cm' fo:border='none'"), (vec![], two));
    let (_, own) = margins(
        "fo:padding='1cm' fo:padding-top='2cm' fo:padding-right='3cm' fo:padding-bottom='4cm' fo:padding-left='5cm'",
    );
    assert_eq!(
        [own.top, own.right, own.bottom, own.left],
        [300, 400, 500, 600].map(tenths)
    );
    assert_eq!(margins("fo:padding='much'").0, changed(LossKind::UnusablePage));
}

/// As `LibreOffice` writes it: the margin on the left has the extra room in it.
#[test]
fn the_room_for_the_binding_is_no_part_of_the_margin() {
    let left = |says| page_of(says, "", "").1.margins().left;
    assert_eq!(left("fo:margin-left='3cm' loext:margin-gutter='1cm'"), tenths(200));
    assert_eq!(left("fo:margin-left='1cm' loext:margin-gutter='1cm'"), 0);
    assert_eq!(
        left("fo:margin-left='5mm' loext:margin-gutter='1cm'"),
        tenths(50),
        "it can't be in there"
    );
}

fn footer(content: &str) -> String {
    format!("<style:footer>{content}</style:footer>")
}

const NUMBERS: &str =
    "<text:page-number text:select-page='current'>7</text:page-number><text:s/>/ <text:page-count>9</text:page-count>";

fn with_margins(margins: &str) -> (Told, bool) {
    let (told, page) = page_of("", "", margins);
    (told, page.has_page_numbers())
}

#[test]
fn a_footer_with_nothing_but_the_number_turns_page_numbers_on() {
    let number = "<text:page-number>7</text:page-number>";
    let other = (changed(LossKind::PageNumber), true);
    for shown in [
        p("Standard", number),
        p("Own", number),
        p("Own", &format!("– {number} –")),
        p("Standard", NUMBERS),
        p("Centred", NUMBERS),
        p("Large", NUMBERS),
        p("Pale", NUMBERS),
        p("Red", NUMBERS),
        p("Right", NUMBERS),
        p("Bold", NUMBERS),
        p("Own", NUMBERS) + "<text:p/>",
        p(
            "Own",
            &NUMBERS.replace("text:select-page='current'", "style:num-format='i'"),
        ),
        p(
            "Centred",
            &format!("<text:span text:style-name='Small'>{number}</text:span> / <text:page-count>9</text:page-count>"),
        ),
        p(
            "Own",
            "<field:fieldmark-start field:type='vnd.oasis.opendocument.field.UNHANDLED'/>PAGE<field:fieldmark-separator/>7\
            <field:fieldmark-end/>",
        ),
        p(
            "Standard",
            &format!(
                "<draw:frame><draw:text-box>{}</draw:text-box></draw:frame>",
                p("Standard", number)
            ),
        ),
    ] {
        assert_eq!(with_margins(&footer(&shown)), other, "{shown}");
    }
    let deleted = "<text:tracked-changes><text:changed-region text:id='c'><text:deletion/></text:changed-region></text:tracked-changes>";
    let with_deleted = format!(
        "{number}<text:change-start text:change-id='c'/><text:date>today</text:date><text:change-end text:change-id='c'/>"
    );
    let told = with_margins(&footer(&format!("{deleted}{}", p("Standard", &with_deleted))));
    assert!(
        told.1 && told.0.contains(&(LossEffect::Changed, LossKind::PageNumber, 1)),
        "{told:?}"
    );
    let taken_out = format!("<text:change-start text:change-id='c'/>{number}<text:change-end text:change-id='c'/>");
    let told = with_margins(&footer(&format!("{deleted}{}", p("Standard", &taken_out))));
    assert!(!told.1, "a number that was taken out is none: {told:?}");
    let spanned = format!("<text:span text:style-name='Small'>{NUMBERS}</text:span>");
    for own in [p("Own", NUMBERS), p("Centred", &spanned)] {
        assert_eq!(with_margins(&footer(&own)), (vec![], true), "claudia's own: {own}");
    }
}

#[test]
fn a_footer_with_anything_else_turns_nothing_on() {
    let number = "<text:page-number>7</text:page-number>";
    let lost = (vec![(LossEffect::Gone, LossKind::HeaderOrFooter, 1)], false);
    for shown in [
        p("Own", &format!("Page {number}")),
        p("Own", &format!("{number} <text:date>today</text:date>")),
        p("Own", &format!("{number} <text:file-name/>")),
        p("Own", "<text:page-count>9</text:page-count>"),
        p("Own", "<text:page-number text:select-page='next'>8</text:page-number>"),
        p("Own", "<text:page-number text:page-adjust='2'>9</text:page-number>"),
        p("Own", "<text:page-number text:fixed='true'>7</text:page-number>"),
        p("Own", &format!("{number}<draw:line/>")),
        p("Own", &format!("{number}<x:y/>")),
    ] {
        assert_eq!(with_margins(&footer(&shown)), lost, "{shown}");
    }
}

#[test]
fn numbers_in_other_places_are_told_of() {
    let own = footer(&p("Own", NUMBERS));
    let other = (changed(LossKind::PageNumber), true);
    let header = own.replace("footer", "header");
    assert_eq!(with_margins(&header), other);
    let left = |more: &str| {
        format!(
            "{own}<style:footer-left {more}>{}</style:footer-left>",
            p("Right", NUMBERS)
        )
    };
    assert_eq!(with_margins(&left("")), other);
    assert_eq!(
        with_margins(&left("style:display='false'")),
        (vec![], true),
        "nobody sees it"
    );
    for first in ["style:footer-first", "loext:footer-first"] {
        assert_eq!(
            with_margins(&format!("{own}<{first}><text:p/></{first}>")),
            other,
            "{first}"
        );
    }
    assert_eq!(
        with_margins(&own.replace("<style:footer>", "<style:footer style:display='false'>")),
        (vec![], false)
    );
    // The first page is of a kind without numbers.
    let (layouts, _) = kinds();
    let pages = page("First", "style:next-style-name='Standard'", "") + &page("Standard", "", &own);
    let title = import(&p("First", "a"), &layouts, &pages);
    assert_eq!((told(&title.report), title.text.page().has_page_numbers()), other);
    let unused = import(
        &p("Standard", "a"),
        &layouts,
        &(page("Standard", "", "") + &page("Wide", "", &own)),
    );
    assert_eq!(
        (told(&unused.report), unused.text.page().has_page_numbers()),
        (vec![], false),
        "no page has it"
    );
}

#[test]
fn pages_counted_in_another_way_are_told_of_if_they_have_numbers() {
    let counted = |body: &str, says: &str, margins: &str| {
        told(&import(body, &layout("Standard", says, ""), &page("Standard", "", margins)).report)
    };
    let own = footer(&p("Own", NUMBERS));
    let other = changed(LossKind::PageNumber);
    assert_eq!(counted(&p("Standard", "a"), "style:num-format='1'", &own), []);
    assert_eq!(counted(&p("Standard", "a"), "style:num-format='i'", &own), other);
    assert_eq!(counted(&p("One", "a"), "", &own), [], "the first page is number 1");
    assert_eq!(counted(&(p("Standard", "a") + &p("One", "b")), "", &own), other);
    assert_eq!(counted(&p("Five", "a"), "", &own), other);
    assert_eq!(
        counted(&p("Five", "a"), "style:num-format='i'", ""),
        [],
        "without numbers nobody sees it"
    );
}

#[test]
fn pages_that_mirror_each_other_are_of_two_kinds() {
    let mirrored = |says: &str| {
        let layout = layout("Standard", says, "")
            .replace("<style:page-layout ", "<style:page-layout style:page-usage='mirrored' ");
        told(&import(&p("Standard", "a"), &layout, &page("Standard", "", "")).report)
    };
    assert_eq!(
        mirrored("fo:margin-left='3cm' fo:margin-right='2cm'"),
        changed(LossKind::VariousPages)
    );
    assert_eq!(mirrored("fo:margin='2cm'"), []);
}

/// Must not break: E18.10. As for Word files.
#[test]
fn must_not_break_absurd_numbers_become_the_default_page() {
    let nines = format!("{}cm", "9".repeat(400));
    let footer = footer("<text:p/>");
    for absurd in ["-5cm", "wide", "", "NaNcm", "21", "50%", "1e400cm", nines.as_str()] {
        for says in ["fo:page-width", "fo:page-height", "fo:margin", "fo:margin-left"] {
            let (told, page) = page_of(&format!("{says}='{absurd}'"), "", "");
            assert_eq!(
                (told, page),
                (changed(LossKind::UnusablePage), PageSetup::default()),
                "{says} {absurd}"
            );
        }
        let room = format!(
            "<style:footer-style><style:header-footer-properties fo:min-height='{absurd}'/></style:footer-style>"
        );
        let (told, page) = page_of("fo:margin='1cm'", &room, &footer);
        assert_eq!(
            (told, page),
            (changed(LossKind::UnusablePage), PageSetup::default()),
            "{absurd}"
        );
        let (told, _) = page_of(&format!("loext:margin-gutter='{absurd}'"), "", "");
        assert_eq!(told, changed(LossKind::PageLayout), "{absurd}");
    }
}

/// Followed anew from each, this takes minutes.
#[test]
fn very_many_kinds_of_pages_that_follow_each_other_in_a_circle_end() {
    let count = 20_000;
    let (mut layouts, mut pages) = (
        layout("Standard", "", ""),
        page("Standard", "style:next-style-name='P0'", ""),
    );
    for number in 0..count {
        write!(layouts, "{}", layout(&format!("P{number}"), "", "")).unwrap();
        let next = format!("style:next-style-name='P{}'", (number + 1) % count);
        write!(pages, "{}", page(&format!("P{number}"), &next, "")).unwrap();
    }
    assert_eq!(told(&import(&p("Standard", "a"), &layouts, &pages).report), []);
}
