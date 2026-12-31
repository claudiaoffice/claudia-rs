//! What the sections, headers and settings of a Word file say of its pages.

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use claudia_composes_office::ImportedText;
use claudia_exchange::{PageOrientation, PageSetup};
use claudia_office::{LossEffect, LossKind};
use claudia_ooxml::{OoxmlWriter, RelationshipType};

use crate::{Format, alike, changed, told};

const MAIN: &str = "word/document.xml";

/// A Word file with these headers and footers, which its text names by their number, `rId1` the first.
fn word_file(body: &str, settings: &str, margins: &[(&'static str, &str)]) -> Vec<u8> {
    let mut file = OoxmlWriter::new(Cursor::new(Vec::new()));
    let declared = "xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main' \
        xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships' \
        xmlns:v='urn:schemas-microsoft-com:vml' xmlns:x='urn:x'";
    let part = |file: &mut OoxmlWriter<_>, name: &str, root: &str, content: &str| {
        write!(
            file.start_part(name, "application/xml").unwrap(),
            "<w:{root} {declared}>{content}</w:{root}>"
        )
        .unwrap();
    };
    part(&mut file, MAIN, "document", &format!("<w:body>{body}</w:body>"));
    file.relate("", RelationshipType::MAIN_PART, MAIN);
    for (number, (kind, content)) in margins.iter().enumerate() {
        let name = format!("word/{kind}{number}.xml");
        part(&mut file, &name, if *kind == "header" { "hdr" } else { "ftr" }, content);
        file.relate(MAIN, RelationshipType::office(kind), &name);
    }
    part(&mut file, "word/settings.xml", "settings", settings);
    file.relate(MAIN, RelationshipType::office("settings"), "word/settings.xml");
    file.finish().unwrap().into_inner()
}

fn import(body: &str, settings: &str, margins: &[(&'static str, &str)]) -> ImportedText {
    Format::Word.read(&word_file(body, settings, margins))
}

fn section(content: &str) -> String {
    format!("<w:sectPr>{content}</w:sectPr>")
}

/// An empty paragraph with which a section ends.
fn ends(content: &str) -> String {
    format!("<w:p><w:pPr>{}</w:pPr></w:p>", section(content))
}

fn field(code: &str) -> String {
    format!("<w:fldSimple w:instr='{code}'><w:r><w:t>7</w:t></w:r></w:fldSimple>")
}

fn words(words: &str) -> String {
    format!("<w:r><w:t xml:space='preserve'>{words}</w:t></w:r>")
}

fn p(items: &str) -> String {
    format!("<w:p>{items}</w:p>")
}

/// The footer as claudia writes it, but for `size`, the side `jc` and what `more` says of the look of the numbers.
fn claudias(size: &str, jc: &str, more: &str) -> String {
    let look = format!("<w:rPr>{more}<w:color w:val='595959'/><w:sz w:val='{size}'/><w:szCs w:val='{size}'/></w:rPr>");
    let run = |inside: &str| format!("<w:r>{look}{inside}</w:r>");
    let mark = |kind: &str| run(&format!("<w:fldChar w:fldCharType='{kind}'/>"));
    let field = |code: &str| {
        let code = run(&format!("<w:instrText> {code} </w:instrText>"));
        [mark("begin"), code, mark("separate"), run("<w:t>1</w:t>"), mark("end")].concat()
    };
    let between = run("<w:t xml:space='preserve'> / </w:t>");
    format!(
        "<w:p><w:pPr><w:jc w:val='{jc}'/></w:pPr>{}{between}{}</w:p>",
        field("PAGE"),
        field("NUMPAGES")
    )
}

const FOOTER: &str = "<w:footerReference w:type='default' r:id='rId1'/>";

/// What a file is told of whose only footer is `footer`, and whether it has page numbers then.
fn with_footer(footer: &str) -> (Vec<(LossEffect, LossKind, u32)>, bool) {
    let imported = import(&section(FOOTER), "", &[("footer", footer)]);
    (told(&imported.report), imported.text.page().has_page_numbers())
}

fn told_with(body: &str, settings: &str, margins: &[(&'static str, &str)]) -> Vec<(LossEffect, LossKind, u32)> {
    told(&import(body, settings, margins).report)
}

#[test]
fn a_file_that_says_nothing_of_its_page_gets_the_default_one() {
    for body in ["", &section(""), &section("<w:pgSz/><w:pgMar/>")] {
        let imported = import(body, "", &[]);
        assert_eq!(
            (told(&imported.report), imported.text.page()),
            (vec![], PageSetup::default()),
            "{body}"
        );
    }
}

#[test]
fn a_page_is_what_its_width_and_height_say() {
    let wide = import(
        &section("<w:pgSz w:w='16840' w:h='11907' w:orient='portrait' w:code='9'/>"),
        "",
        &[],
    );
    assert_eq!(told(&wide.report), []);
    let page = wide.text.page();
    assert_eq!((page.short_side(), page.long_side()), (595_276, 841_890));
    assert_eq!(page.orientation(), PageOrientation::Landscape);
    let with_units =
        "<w:pgSz w:w='21cm' w:h='297mm'/><w:pgMar w:top='1in' w:right='1in' w:bottom='72pt' w:left='6pc'/>";
    assert_eq!(
        import(&section(with_units), "", &[]).text.page().margins(),
        alike(72_000)
    );
}

/// A tall header then lies over the text, and the margin is as wide as without the sign.
#[test]
fn a_margin_below_nought_is_one_above_and_below_only() {
    let upright = import(
        &section("<w:pgMar w:top='-1440' w:bottom='-1440' w:left='1440' w:right='1440'/>"),
        "",
        &[],
    );
    assert_eq!(
        (told(&upright.report), upright.text.page().margins()),
        (vec![], alike(72_000))
    );
    for beside in ["w:left='-1440'", "w:right='-1'"] {
        assert_eq!(
            told_with(&section(&format!("<w:pgMar {beside}/>")), "", &[]),
            changed(LossKind::UnusablePage)
        );
    }
}

#[test]
fn the_text_begins_with_its_first_section() {
    let wide = "<w:pgSz w:w='16838' w:h='11906'/>";
    let upright = "<w:pgSz w:w='11906' w:h='16838'/>";
    let imported = import(&(ends(wide) + &p(&words("a")) + &section(upright)), "", &[]);
    assert_eq!(told(&imported.report), changed(LossKind::VariousPages));
    assert_eq!(imported.text.page().orientation(), PageOrientation::Landscape);
    // Alike but for rounding.
    let nearly = "<w:pgSz w:w='11907' w:h='16840'/>";
    assert_eq!(told_with(&(ends(upright) + &section(nearly)), "", &[]), []);
    let margins = "<w:pgMar w:left='2000'/>";
    assert_eq!(
        told_with(&(ends("") + &section(margins)), "", &[]),
        changed(LossKind::VariousPages)
    );
}

/// A section that ends with a paragraph whose end was deleted has ended no more.
#[test]
fn a_section_that_a_change_took_out_is_none() {
    let deleted = format!(
        "<w:p><w:pPr><w:rPr><w:del w:id='1'/></w:rPr>{}</w:pPr></w:p>",
        section("<w:pgSz w:w='16838' w:h='11906'/>")
    );
    let imported = import(&(deleted + &p(&words("a")) + &section("")), "", &[]);
    assert_eq!(told(&imported.report), changed(LossKind::TrackedChange));
    assert_eq!(imported.text.page(), PageSetup::default());
}

#[test]
fn pages_that_mirror_each_other_are_of_two_kinds() {
    let bound = section("<w:pgMar w:left='2000' w:right='1000'/>");
    assert_eq!(
        told_with(&bound, "<w:mirrorMargins/>", &[]),
        changed(LossKind::VariousPages)
    );
    assert_eq!(
        told_with(&bound, "<w:mirrorMargins w:val='0'/><w:zoom w:percent='90'/>", &[]),
        []
    );
    assert_eq!(
        told_with(
            &section("<w:pgMar w:left='900' w:right='900'/>"),
            "<w:mirrorMargins/>",
            &[]
        ),
        []
    );
    for folded in ["bookFoldPrinting", "bookFoldRevPrinting", "printTwoOnOne"] {
        let told = told_with(&section(""), &format!("<w:{folded}/>"), &[]);
        assert_eq!(told, changed(LossKind::PageLayout), "{folded}");
    }
}

#[test]
fn a_footer_with_nothing_but_the_number_turns_page_numbers_on() {
    let other = (changed(LossKind::PageNumber), true);
    let framed = format!(
        "<w:r><w:pict><v:shape><v:textbox><w:txbxContent>{}</w:txbxContent></v:textbox></v:shape></w:pict></w:r>",
        p(&field("PAGE"))
    );
    for footer in [
        p(&field("PAGE")),
        p(&field(" page \\* MERGEFORMAT ")),
        p(&(words("– ") + &field("PAGE") + &words(" –"))),
        p(&(field("PAGE") + &words("/") + &field("NUMPAGES"))),
        p("") + &p(&field("PAGE")),
        format!(
            "<w:sdt><w:sdtPr/><w:sdtContent>{}</w:sdtContent></w:sdt>",
            p(&field("PAGE"))
        ),
        format!("<w:tbl><w:tr><w:tc>{}</w:tc></w:tr></w:tbl><w:p/>", p(&field("PAGE"))),
        p(&framed),
        // As claudia's, but for one thing each.
        claudias("24", "center", ""),
        claudias("18", "right", ""),
        claudias("18", "center", "<w:b/>"),
        claudias("18", "center", "") + "<w:p/>",
        claudias("18", "center", "").replace("595959", "FF0000"),
        claudias("18", "center", "").replace(" PAGE ", " PAGE \\* roman "),
        claudias("18", "center", "").replace("<w:pPr>", "<w:pPr><w:ind w:left='500'/>"),
    ] {
        assert_eq!(with_footer(&footer), other, "{footer}");
    }
    let own = claudias("18", "center", "");
    let marked = own.replace(
        "</w:pPr>",
        "</w:pPr><w:bookmarkStart w:id='1' w:name='x'/><w:proofErr w:type='spellStart'/>",
    );
    for own in [own, marked] {
        assert_eq!(with_footer(&own), (vec![], true), "claudia's own: {own}");
    }
}

#[test]
fn a_footer_with_anything_else_turns_nothing_on() {
    let lost = (vec![(LossEffect::Gone, LossKind::HeaderOrFooter, 1)], false);
    for footer in [
        p(&(words("Page ") + &field("PAGE"))),
        p(&(field("PAGE") + &words(" of ") + &field("NUMPAGES"))),
        p(&(field("PAGE") + &field("DATE"))),
        p(&(field("PAGE") + "<w:fldSimple w:instr='FILENAME'/>")),
        p(&field("NUMPAGES")),
        p(&field("SECTIONPAGES")),
        p(&(field("PAGE") + "<w:r><w:pict><v:line/></w:pict></w:r>")),
        p(&(field("PAGE") + "<x:y/>")),
        p(&format!("<w:fldSimple w:instr='IF'>{}</w:fldSimple>", field("PAGE"))),
        p(&words("3")),
    ] {
        assert_eq!(with_footer(&footer), lost, "{footer}");
    }
    assert_eq!(with_footer("<w:p/>"), (vec![], false), "an empty one is none");
}

/// claudia puts the number at the bottom of every page, so a number anywhere is worth having them.
#[test]
fn numbers_in_other_places_are_told_of() {
    let other = changed(LossKind::PageNumber);
    let own = claudias("18", "center", "");
    let number = p(&field("PAGE"));
    let header = import(
        &section("<w:headerReference w:type='default' r:id='rId1'/>"),
        "",
        &[("header", &own)],
    );
    assert_eq!(
        (told(&header.report), header.text.page().has_page_numbers()),
        (other.clone(), true),
        "on top"
    );
    // The first page has none.
    let title = section(&format!("{FOOTER}<w:titlePg/>"));
    assert_eq!(
        told_with(&title, "", &[("footer", &own)]),
        other,
        "the first page has none"
    );
    let title = section(&format!(
        "{FOOTER}<w:footerReference w:type='first' r:id='rId1'/><w:titlePg/>"
    ));
    assert_eq!(
        told_with(&title, "", &[("footer", &own)]),
        [],
        "the first page has it too"
    );
    // Left pages have another.
    let sides = section(&format!("{FOOTER}<w:footerReference w:type='even' r:id='rId2'/>"));
    let footers = [("footer", own.as_str()), ("footer", number.as_str())];
    assert_eq!(told_with(&sides, "<w:evenAndOddHeaders/>", &footers), other);
    assert_eq!(
        told_with(&sides, "", &footers),
        [],
        "nobody sees the one for the left pages"
    );
    // Only a later section has numbers, or none any more.
    let numbers = [("footer", own.as_str()), ("footer", "<w:p/>")];
    assert_eq!(told_with(&(ends("") + &section(FOOTER)), "", &numbers), other);
    let nothing = "<w:footerReference w:type='default' r:id='rId2'/>";
    assert_eq!(told_with(&(ends(FOOTER) + &section(nothing)), "", &numbers), other);
    assert_eq!(
        told_with(&(ends(FOOTER) + &section("")), "", &numbers),
        [],
        "it goes on in the next section"
    );
    // A lost header beside claudia's own number is a lost header.
    let both = section(&format!("{FOOTER}<w:headerReference w:type='default' r:id='rId2'/>"));
    let draft = p(&words("Draft"));
    let gone = [(LossEffect::Gone, LossKind::HeaderOrFooter, 1)];
    assert_eq!(told_with(&both, "", &[("footer", &own), ("header", &draft)]), gone);
}

#[test]
fn pages_counted_in_another_way_are_told_of_if_they_have_numbers() {
    let own = claudias("18", "center", "");
    let counted = |counts: &str| {
        told_with(
            &section(&format!("{FOOTER}<w:pgNumType {counts}/>")),
            "",
            &[("footer", &own)],
        )
    };
    for plain in ["", "w:fmt='decimal'", "w:start='1'"] {
        assert_eq!(counted(plain), [], "{plain}");
    }
    for other in ["w:fmt='lowerRoman'", "w:start='5'", "w:start='0'", "w:chapStyle='1'"] {
        assert_eq!(counted(other), changed(LossKind::PageNumber), "{other}");
    }
    let anew = ends(FOOTER) + &section("<w:pgNumType w:start='1'/>");
    assert_eq!(
        told_with(&anew, "", &[("footer", &own)]),
        changed(LossKind::PageNumber),
        "from 1 on once more"
    );
    assert_eq!(
        told_with(&section("<w:pgNumType w:start='5'/>"), "", &[]),
        [],
        "without numbers nobody sees it"
    );
}

#[test]
fn a_page_that_cant_be_had_keeps_its_numbers() {
    let body = section(&format!("{FOOTER}<w:pgSz w:w='300' w:h='300'/>"));
    let imported = import(&body, "", &[("footer", &claudias("18", "center", ""))]);
    assert_eq!(told(&imported.report), changed(LossKind::UnusablePage));
    assert_eq!(imported.text.page(), PageSetup::default().with_page_numbers(true));
}

/// Must not break: E18.10. The key risk of a file that somebody made to do harm: a number beyond all measure stops the import, or
/// gives a page that nobody can print.
#[test]
fn must_not_break_absurd_numbers_become_the_default_page() {
    let nines = "9".repeat(400);
    for absurd in [
        "-5",
        "0",
        "wide",
        "",
        "NaN",
        "inf",
        "1e400",
        "99999999999999999999",
        "-1e30",
        nines.as_str(),
        "50%",
    ] {
        for says in [
            format!("<w:pgSz w:w='{absurd}' w:h='16838'/>"),
            format!("<w:pgSz w:w='11906' w:h='{absurd}'/>"),
        ] {
            let imported = import(&section(&says), "", &[]);
            assert_eq!(told(&imported.report), changed(LossKind::UnusablePage), "{says}");
            assert_eq!(imported.text.page(), PageSetup::default());
        }
        let margin = import(&section(&format!("<w:pgMar w:left='{absurd}'/>")), "", &[]);
        let is_a_margin = absurd == "0";
        assert_eq!(told(&margin.report).is_empty(), is_a_margin, "{absurd}");
        let gutter = import(&section(&format!("<w:pgMar w:gutter='{absurd}'/>")), "", &[]);
        assert_eq!(told(&gutter.report).is_empty(), is_a_margin, "{absurd}");
    }
}

/// The settings only say more about the pages. A text that can be read is worth having without them.
#[test]
fn a_file_with_broken_settings_is_read_all_the_same() {
    let imported = import(&p(&words("a")), "<w:mirrorMargins>", &[]);
    assert_eq!(imported.text.paragraphs()[0].text(), "a");
    assert_eq!(
        (told(&imported.report), imported.text.page()),
        (vec![], PageSetup::default())
    );
}

#[test]
fn a_section_may_name_a_header_that_is_none() {
    let named = "<w:footerReference w:type='default' r:id='rId9'/><w:footerReference w:type='odd' r:id='rId1'/>\
        <w:footerReference r:id='rId2'/><w:footerReference w:type='default'/>";
    let imported = import(&section(named), "", &[("footer", &p(&field("PAGE")))]);
    assert_eq!(
        (told(&imported.report), imported.text.page()),
        (vec![], PageSetup::default())
    );
}

/// Gone through once for each section, this takes minutes.
#[test]
fn very_many_sections_cost_no_more_than_as_many_paragraphs() {
    let mut body = String::new();
    for number in 0..20_000 {
        let kind = if number % 2 == 0 { "default" } else { "first" };
        let named = format!("<w:footerReference w:type='{kind}' r:id='rId1'/>");
        write!(
            body,
            "{}",
            ends(&format!(
                "{named}<w:pgSz w:w='{}' w:h='16838'/><w:titlePg/>",
                11_000 + number
            ))
        )
        .unwrap();
    }
    let imported = import(&body, "", &[("footer", &claudias("18", "center", ""))]);
    assert_eq!(imported.text.paragraphs().len(), 20_000);
    assert_eq!(told(&imported.report)[0].1, LossKind::VariousPages);
}
