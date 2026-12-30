//! What styles say of paragraphs and words: whether they look special, are hidden or begin a page.

#![expect(clippy::panic, reason = "helpers of tests: a failing one is the intended outcome")]

use claudia_odf::{DocumentStyles, MasterPage, Paragraph, Section, SectionDisplay, Span, StyleRules, Table};
use claudia_office_package::{Namespace, ReadLimits, XmlReader};

const OFFICE: Namespace = Namespace::new("office", "urn:oasis:names:tc:opendocument:xmlns:office:1.0");

/// The styles of a file: with names, and automatic ones. In both, `p`, `t` and `s` begin a style for paragraphs, words and
/// sections.
fn styles(named: &str, automatic: &str) -> DocumentStyles {
    let family = |styles: &str| {
        let styles = styles.replace("<p ", "<style:style style:family='paragraph' style:name=");
        let styles = styles.replace("<t ", "<style:style style:family='text' style:name=");
        let styles = styles.replace("<s ", "<style:style style:family='section' style:name=");
        let styles = styles
            .replace("</>", "</style:style>")
            .replace(" parent=", " style:parent-style-name=");
        styles
            .replace("<P ", "<style:paragraph-properties ")
            .replace("<T ", "<style:text-properties ")
    };
    let xml = format!(
        "<office:document-styles xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
         xmlns:style='urn:oasis:names:tc:opendocument:xmlns:style:1.0' xmlns:text='urn:oasis:names:tc:opendocument:xmlns:text:1.0' \
         xmlns:fo='urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0' xmlns:officeooo='http://openoffice.org/2009/office'>\
         <office:styles>{}</office:styles><office:automatic-styles>{}</office:automatic-styles></office:document-styles>",
        family(named),
        family(automatic)
    );
    let xml = XmlReader::from_bytes(xml.as_bytes(), "styles.xml", &ReadLimits::default());
    xml.read_root(&OFFICE, "document-styles")
        .unwrap_or_else(|error| panic!("{error}"))
}

const PLAIN: &str = "<style:default-style style:family='paragraph'><T fo:font-size='12pt' fo:color='#000000'/></style:default-style>\
    <style:default-style style:family='graphic'><T fo:font-size='7pt'/></style:default-style>\
    <p 'Standard'><P fo:text-align='justify'/><T fo:font-size='11pt'/></><p 'Heading' parent='Standard'/>";

fn paragraph(style: &str) -> Paragraph {
    Paragraph {
        style: Some(style.to_owned()),
        ..Paragraph::default()
    }
}

fn span(style: &str) -> Span {
    Span {
        style: Some(style.to_owned()),
        ..Span::default()
    }
}

/// Whether a paragraph with an automatic style that says this looks special.
fn has_look(attributes: &str, inside: &str) -> bool {
    let automatic = format!("<p 'P1' {attributes}>{inside}</>");
    styles(PLAIN, &automatic).rules().has_look(&paragraph("P1"))
}

#[test]
fn a_style_with_a_name_is_a_look_unless_it_is_the_one_nobody_chose() {
    let rules = styles(PLAIN, "").rules();
    assert!(!rules.has_look(&paragraph("Standard")));
    assert!(!rules.has_look(&Paragraph::default()));
    assert!(!rules.has_look(&paragraph("Not in the file")));
    assert!(rules.has_look(&paragraph("Heading")));
    let of_word = styles("<p 'Normal'/><t 'Default_20_Paragraph_20_Font'/><t 'Strong'/>", "").rules();
    assert!(!of_word.has_look(&paragraph("Normal")));
    assert!(!of_word.span_has_look(&span("Default_20_Paragraph_20_Font")));
    assert!(of_word.span_has_look(&span("Strong")));
    assert!(!of_word.span_has_look(&Span::default()));
    // With both, the first is it.
    assert!(
        styles("<p 'Normal'/><p 'Standard'/>", "")
            .rules()
            .has_look(&paragraph("Normal"))
    );
}

#[test]
fn a_property_that_repeats_what_is_so_anyway_is_no_look() {
    let says_nothing = [
        "<P fo:text-align='justify'/>",
        "<T fo:font-size='11pt'/>",
        "<T fo:color='#000000'/>",
        "<P fo:margin-top='0in' fo:margin-left='0cm' fo:text-indent='0%'/>",
        "<P style:writing-mode='lr-tb'/>",
        "<T fo:font-weight='normal' style:text-underline-style='none'/>",
        "<T officeooo:rsid='0001' officeooo:paragraph-rsid='0002'/>",
        "<T fo:language='de' fo:country='DE' style:language-asian='zh' style:rfc-language-tag-complex='x'/>",
        "<P fo:orphans='3' fo:widows='3'/>",
        "<style:paragraph-properties><style:tab-stops/></style:paragraph-properties>",
        "",
    ];
    for inside in says_nothing {
        assert!(!has_look("parent='Standard'", inside), "{inside}");
    }
}

#[test]
fn a_property_that_says_something_is_a_look() {
    let says_something = [
        "<P fo:text-align='start'/>",
        "<T fo:font-size='12pt'/>",
        "<T fo:font-weight='bold'/>",
        "<P fo:margin-top='1in'/>",
        "<T officeooo:language='x'/>",
        "<T fo:languages='x'/>",
        "<style:paragraph-properties><style:tab-stops><style:tab-stop/></style:tab-stops></style:paragraph-properties>",
        "<style:paragraph-properties><style:drop-cap style:lines='2'/></style:paragraph-properties>",
    ];
    for inside in says_something {
        assert!(has_look("parent='Standard'", inside), "{inside}");
    }
    assert!(has_look("parent='Heading'", ""));
    assert!(has_look("style:list-style-name='L1'", ""));
    assert!(!has_look("style:list-style-name=''", ""));
    // One whose parent is not in the file has none.
    assert!(!has_look("parent='Gone'", ""));
}

#[test]
fn hiding_is_inherited_and_the_nearest_says_it() {
    let named = "<p 'Standard'/><p 'Secret' parent='Standard'><T text:display='none'/></><p 'Child' parent='Secret'/>\
        <p 'Circle' parent='Round'/><p 'Round' parent='Circle'/>";
    let automatic = "<p 'P1' parent='Child'/><p 'P2' parent='Secret'><T text:display='true'/></>\
        <t 'T1'><T text:display='none'/></><t 'T2'><T text:display='true'/></><t 'T3'/><t 'T4'><T text:display='condition'/></>";
    let rules = styles(named, automatic).rules();
    let hidden = ["Standard", "Secret", "Child", "P1", "P2", "Circle"].map(|name| rules.hides(&paragraph(name)));
    assert_eq!(hidden, [false, true, true, true, false, false]);
    let spans = ["T1", "T2", "T3", "T4"].map(|name| rules.span_hides(&span(name)));
    assert_eq!(spans, [Some(true), Some(false), None, Some(true)]);
    // What everybody has for whom nobody chose anything.
    let hides_all = styles("<p 'Standard'><T text:display='none'/></>", "").rules();
    assert!(hides_all.hides(&Paragraph::default()));
}

#[test]
fn a_page_begins_with_a_break_or_another_kind_of_page() {
    let automatic = "<p 'before'><P fo:break-before='page'/></><p 'after'><P fo:break-after='column'/></>\
        <p 'auto'><P fo:break-before='auto'/></><p 'both'><P fo:break-before='page' fo:break-after='auto'/></>\
        <p 'kind' style:master-page-name='First'/><p 'none' style:master-page-name=''/>\
        <p 'inherits' parent='Chapter'/><p 'not' parent='Chapter'><P fo:break-before='auto'/></>";
    let rules = styles("<p 'Chapter'><P fo:break-before='page'/></>", automatic).rules();
    let begins = ["before", "after", "auto", "both", "kind", "none", "inherits", "not"];
    let begins = begins.map(|name| rules.begins_page(&paragraph(name)));
    assert_eq!(begins, [true, false, false, true, true, false, true, false]);
}

#[test]
fn a_section_has_columns_when_there_are_several() {
    let columns = |count: u32| {
        format!("<style:section-properties><style:columns fo:column-count='{count}'/></style:section-properties>")
    };
    let automatic = format!("<s 'one'>{}</><s 'two'>{}</><s 'none'/>", columns(1), columns(2));
    let rules = styles("", &automatic).rules();
    let section = |name: &str| Section {
        style: Some(name.to_owned()),
        ..Section::default()
    };
    let several = ["one", "two", "none", "gone"].map(|name| rules.has_columns(&section(name)));
    assert_eq!(several, [false, true, false, false]);
    assert!(!rules.has_columns(&Section::default()));
}

#[test]
fn a_section_is_hidden_as_the_file_says_it_was() {
    let section = |display, is_hidden| {
        Section {
            display,
            is_hidden,
            ..Section::default()
        }
        .hides()
    };
    assert!(section(Some(SectionDisplay::Hidden), None));
    assert!(section(Some(SectionDisplay::Condition), Some(true)));
    assert!(!section(Some(SectionDisplay::Condition), Some(false)));
    assert!(!section(Some(SectionDisplay::Condition), None));
    assert!(!section(Some(SectionDisplay::Shown), Some(true)));
    assert!(!section(None, None));
}

#[test]
fn the_same_name_is_another_style_in_the_text_and_in_the_headers() {
    let of_the_headers = styles(PLAIN, "<p 'P1' parent='Standard'><T fo:font-weight='bold'/></>");
    let of_the_text = styles(PLAIN, "<p 'P1' parent='Standard'/>");
    assert!(of_the_headers.rules().has_look(&paragraph("P1")));
    assert!(!of_the_text.rules().has_look(&paragraph("P1")));
    assert!(!StyleRules::default().has_look(&paragraph("P1")));
}

#[test]
fn each_way_to_begin_a_page_is_inherited_by_itself() {
    let named = "<p 'Chapter'><P fo:break-before='page'/></><p 'Part' style:master-page-name='First'/>";
    let automatic = "<p 'P1' parent='Chapter' style:master-page-name=''/><p 'P2' parent='Part'><P fo:break-before='auto'/></>\
        <p 'P3' parent='Part' style:master-page-name=''/>";
    let rules = styles(named, automatic).rules();
    assert_eq!(
        ["P1", "P2", "P3"].map(|name| rules.begins_page(&paragraph(name))),
        [true, true, false]
    );
}

/// Each style is worked out once, however long the chain of parents is: walked anew for each, this takes minutes.
#[test]
fn a_very_long_chain_of_styles_is_worked_out_once() {
    let last = 20_000;
    let chain: Vec<_> = (1..=last)
        .map(|number| format!("<p 'S{number}' parent='S{}'/>", number - 1))
        .collect();
    let rules = styles(&format!("<p 'S0'><T text:display='none'/></>{}", chain.concat()), "").rules();
    assert!(rules.hides(&paragraph(&format!("S{last}"))));
}

#[test]
fn a_kind_of_page_names_how_its_pages_are() {
    let layout = |name: &str| {
        format!(
            "<style:page-layout style:name='{name}'><style:page-layout-properties style:print-orientation='{name}'/></style:page-layout>"
        )
    };
    let styles = styles("", &(layout("portrait") + &layout("landscape")));
    let page = |layout: Option<&str>| MasterPage {
        layout: layout.map(str::to_owned),
        ..MasterPage::default()
    };
    let orientation = |name| {
        let layout = styles.layout_of(&page(name))?;
        layout.properties.as_ref()?.orientation.as_deref()
    };
    assert_eq!(orientation(Some("landscape")), Some("landscape"));
    assert_eq!(orientation(Some("gone")), None);
    assert_eq!(orientation(None), None);
}

/// Programs give each note such a style, which nobody chose.
#[test]
fn a_look_of_its_own_is_one_whatever_named_style_a_paragraph_has() {
    let automatic = "<p 'P1' parent='Heading'/><p 'P2' parent='Heading'><T fo:font-weight='bold'/></>\
        <p 'P3' parent='Heading' style:list-style-name='L1'/><p 'P4' parent='Heading'><T officeooo:rsid='1'/></>";
    let rules = styles(PLAIN, automatic).rules();
    let own = ["Heading", "P1", "P2", "P3", "P4", "Standard"].map(|name| rules.has_look_of_its_own(&paragraph(name)));
    assert_eq!(own, [false, false, true, true, false, false]);
}

#[test]
fn a_font_is_called_as_people_know_it() {
    let xml = "<office:document-styles xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
        xmlns:style='urn:oasis:names:tc:opendocument:xmlns:style:1.0' \
        xmlns:svg='urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0' \
        xmlns:fo='urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0'>\
        <office:font-face-decls><style:font-face style:name='Signs1' svg:font-family=\"'Wingdings 2'\"/></office:font-face-decls>\
        <office:styles><style:style style:name='P' style:family='paragraph'><style:text-properties style:font-name='Signs1'/></style:style>\
        <style:style style:name='Q' style:family='paragraph' style:parent-style-name='P'/>\
        <style:style style:name='T' style:family='text'><style:text-properties fo:font-family='Symbol' fo:color='#000000'/></style:style>\
        <style:style style:name='U' style:family='text'><style:text-properties style:font-name='Webdings' fo:font-family='x'/></style:style>\
        <style:style style:name='V' style:family='text'/></office:styles></office:document-styles>";
    let xml = XmlReader::from_bytes(xml.as_bytes(), "styles.xml", &ReadLimits::default());
    let styles: DocumentStyles = xml
        .read_root(&OFFICE, "document-styles")
        .unwrap_or_else(|error| panic!("{error}"));
    let rules = styles.rules();
    let of_paragraphs = ["P", "Q", "gone"].map(|name| rules.font_of(&paragraph(name)));
    assert_eq!(of_paragraphs, [Some("Wingdings 2"), Some("Wingdings 2"), None]);
    let of_words = ["T", "U", "V", "gone"].map(|name| rules.font_of_span(&span(name)));
    assert_eq!(of_words, [Some("Symbol"), Some("Webdings"), None, None]);
}

#[test]
fn a_page_can_begin_with_a_table() {
    let table = |name: &str, inside: &str| {
        format!("<style:style style:name='{name}' style:family='table' {inside}</style:style>")
    };
    let automatic = [
        table("before", "><style:table-properties fo:break-before='page'/>"),
        table("after", "><style:table-properties fo:break-after='page'/>"),
        table("kind", "style:master-page-name='First'>"),
        table("none", "><style:table-properties fo:break-before='auto'/>"),
    ];
    let rules = styles("", &automatic.concat()).rules();
    let begins = ["before", "after", "kind", "none", "gone"].map(|name| {
        rules.table_begins_page(&Table {
            style: Some(name.to_owned()),
            ..Table::default()
        })
    });
    assert_eq!(begins, [true, false, true, false, false]);
    assert!(!rules.table_begins_page(&Table::default()));
}

#[test]
fn a_file_says_whether_its_lines_have_numbers() {
    let numbers = |attributes: &str| {
        let named = format!("<text:linenumbering-configuration {attributes}/>");
        styles(&named, "").named?.line_numbers?.are_shown
    };
    assert_eq!(numbers("text:number-lines='true'"), Some(true));
    assert_eq!(numbers("text:number-lines='false'"), Some(false));
    assert_eq!(numbers(""), None);
}

#[test]
fn a_picture_behind_the_pages_is_there_only_if_the_file_names_one() {
    let is_there = |inside: &str| {
        let layout = format!(
            "<style:page-layout><style:page-layout-properties>{inside}</style:page-layout-properties></style:page-layout>"
        );
        let mut styles = styles("", &layout).automatic?;
        let properties = styles.page_layouts.remove(0).properties?;
        properties.background.map(|background| background.is_there())
    };
    assert_eq!(is_there(""), None);
    assert_eq!(is_there("<style:background-image/>"), Some(false));
    let xlink = "xmlns:xlink='http://www.w3.org/1999/xlink'";
    assert_eq!(
        is_there(&format!("<style:background-image {xlink} xlink:href=''/>")),
        Some(false)
    );
    assert_eq!(
        is_there(&format!(
            "<style:background-image {xlink} xlink:href='Pictures/a.png'/>"
        )),
        Some(true)
    );
    let here = "<style:background-image><office:binary-data>AA==</office:binary-data></style:background-image>";
    assert_eq!(is_there(here), Some(true));
}

#[test]
fn a_page_that_ends_after_a_paragraph_or_a_table_is_known_apart() {
    let automatic = "<p 'before'><P fo:break-before='page'/></><p 'after'><P fo:break-after='page'/></>\
        <p 'kind' style:master-page-name='First'/>\
        <style:style style:name='t' style:family='table'><style:table-properties fo:break-after='page'/></style:style>\
        <style:style style:name='u' style:family='table'><style:table-properties fo:break-before='page'/></style:style>";
    let rules = styles("", automatic).rules();
    let ends = ["before", "after", "kind"].map(|name| rules.ends_page(&paragraph(name)));
    assert_eq!(ends, [false, true, false]);
    let table = |name: &str| Table {
        style: Some(name.to_owned()),
        ..Table::default()
    };
    let ends = ["t", "u", "gone"].map(|name| rules.table_ends_page(&table(name)));
    assert_eq!(ends, [true, false, false]);
    let begins = ["t", "u"].map(|name| rules.table_begins_page(&table(name)));
    assert_eq!(begins, [false, true]);
}
