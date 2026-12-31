//! How the pages of an `OpenDocument` file are: what a file says of them, and what a new text does.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use std::io::Cursor;

use claudia_odf::{
    Block, DocumentStyles, Field, FieldWords, HeaderFooterProperties, LookProperty, MasterPage, MasterPageItem,
    NewFooter, NewPages, NewParagraphStyle, OFFICE, PageLayoutProperties, Paragraph, ParagraphItem, Span, Table,
    TextFile, write_text_file,
};
use claudia_office_package::{ReadLimits, XmlReader};

#[expect(clippy::unnecessary_wraps, reason = "what a file says, as its values have it")]
fn said(written: &str) -> Option<String> {
    Some(written.to_owned())
}

fn styles(named: &str, automatic: &str, pages: &str) -> DocumentStyles {
    let xml = format!(
        "<office:document-styles xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
         xmlns:style='urn:oasis:names:tc:opendocument:xmlns:style:1.0' \
         xmlns:svg='urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0' \
         xmlns:loext='urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0' \
         xmlns:fo='urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0'><office:styles>\
         <style:style style:name='Standard' style:family='paragraph'/>{named}</office:styles>\
         <office:automatic-styles>{automatic}</office:automatic-styles>\
         <office:master-styles>{pages}</office:master-styles></office:document-styles>"
    );
    XmlReader::from_bytes(xml.as_bytes(), "styles.xml", &ReadLimits::default())
        .read_root(&OFFICE, "document-styles")
        .unwrap()
}

fn paragraph(style: &str) -> Paragraph {
    Paragraph {
        style: said(style),
        ..Paragraph::default()
    }
}

#[test]
fn a_kind_of_page_says_how_large_it_is_and_which_comes_after_it() {
    let layout = "<style:page-layout style:name='L' style:page-usage='mirrored'><style:page-layout-properties \
        fo:page-width='21cm' fo:page-height='29.7cm' fo:margin='2cm' fo:margin-top='1cm' fo:margin-right='2in' \
        fo:margin-bottom='3cm' fo:margin-left='4cm' loext:margin-gutter='5mm' style:num-format='i'/>\
        <style:header-style/><style:footer-style><style:header-footer-properties fo:min-height='6mm' svg:height='7mm' \
        fo:margin-top='1mm'/></style:footer-style></style:page-layout>";
    let page = "<style:master-page style:name='First' style:page-layout-name='L' style:next-style-name='Standard'/>";
    let styles = styles("", layout, page);
    let page = &styles.master.as_ref().unwrap().pages[0];
    assert_eq!(page.next, said("Standard"));
    assert_eq!(page.unread, []);
    let layout = styles.layout_of(page).unwrap();
    assert_eq!(layout.usage, said("mirrored"));
    let expected = PageLayoutProperties {
        width: said("21cm"),
        height: said("29.7cm"),
        margin: said("2cm"),
        margin_top: said("1cm"),
        margin_right: said("2in"),
        margin_bottom: said("3cm"),
        margin_left: said("4cm"),
        gutter: said("5mm"),
        number_format: said("i"),
        ..PageLayoutProperties::default()
    };
    assert_eq!(layout.properties, Some(expected));
    let room = layout.footer.as_ref().unwrap().properties.as_ref().unwrap();
    assert_eq!(
        (&room.min_height, &room.height, &room.margin_top),
        (&said("6mm"), &said("7mm"), &said("1mm"))
    );
    assert_eq!(layout.header.as_ref().unwrap().properties, None);
}

#[test]
fn a_paragraph_and_a_table_say_which_kind_of_page_begins_with_them() {
    let named = "<style:style style:name='Chapter' style:family='paragraph' style:master-page-name='Wide'>\
        <style:paragraph-properties style:page-number='7'/></style:style>";
    let automatic = "<style:style style:name='P1' style:family='paragraph' style:parent-style-name='Chapter'/>\
        <style:style style:name='P2' style:family='paragraph' style:parent-style-name='Chapter' style:master-page-name=''>\
        <style:paragraph-properties style:page-number='auto'/></style:style>\
        <style:style style:name='T1' style:family='table' style:master-page-name='Wide'/>";
    let rules = styles(named, automatic, "").rules();
    let kinds = ["P1", "P2", "Standard"].map(|name| rules.master_page_of(&paragraph(name)).map(str::to_owned));
    assert_eq!(kinds, [said("Wide"), None, None]);
    let numbers = ["P1", "P2", "Standard"].map(|name| rules.page_number_of(&paragraph(name)).map(str::to_owned));
    assert_eq!(numbers, [said("7"), None, None]);
    let table = |name: &str| Table {
        style: said(name),
        ..Table::default()
    };
    assert_eq!(rules.table_master_page_of(&table("T1")), Some("Wide"));
    assert_eq!(rules.table_master_page_of(&table("T2")), None);
    // The number of a page is no look of the words on it.
    assert!(
        !styles(
            "",
            "<style:style style:name='P1' style:family='paragraph'><style:paragraph-properties \
        style:page-number='7'/></style:style>",
            ""
        )
        .rules()
        .has_look(&paragraph("P1"))
    );
}

#[test]
fn a_look_of_its_own_says_what_it_is_made_of() {
    let own = |name: &str, family: &str, parent: &str, more: &str| {
        format!(
            "<style:style style:name='{name}' style:family='{family}' style:parent-style-name='{parent}' {more}>\
             <style:paragraph-properties fo:text-align='center' fo:text-indent='0cm'/>\
             <style:text-properties fo:font-size='9pt'/></style:style>"
        )
    };
    let named = "<style:style style:name='Quote' style:family='paragraph'/>";
    let automatic = [
        own("P1", "paragraph", "Standard", ""),
        own("P2", "paragraph", "Quote", ""),
        own("P3", "paragraph", "Standard", "style:list-style-name='L1'"),
        own("T1", "text", "", ""),
    ];
    let rules = styles(named, &automatic.concat(), "").rules();
    let words = |look: Option<&[LookProperty]>| {
        look.map(|look| {
            look.iter()
                .map(|property| format!("{}={}", property.name.local, property.value))
                .collect()
        })
    };
    let centred: Option<Vec<String>> = Some(vec!["text-align=center".to_owned(), "font-size=9pt".to_owned()]);
    assert_eq!(words(rules.own_look(&paragraph("P1"))), centred);
    for named in ["Quote", "P2", "P3"] {
        assert_eq!(rules.own_look(&paragraph(named)), None, "{named}");
    }
    assert_eq!(rules.own_look(&paragraph("Standard")), Some(&[][..]));
    let span = |style: &str| Span {
        style: said(style),
        ..Span::default()
    };
    assert_eq!(words(rules.span_own_look(&span("T1"))), centred);
    assert_eq!(rules.span_own_look(&span("gone")), Some(&[][..]));
}

fn numbered() -> NewPages {
    let field = |field: fn(FieldWords) -> Field, words: &str| {
        ParagraphItem::Field(field(FieldWords {
            words: said(words),
            ..FieldWords::default()
        }))
    };
    let mut line = paragraph("PageNumber");
    line.items = vec![field(Field::PageNumber, "1")];
    line.items.extend(Paragraph::of_words(" / ").items);
    line.items.push(field(Field::PageCount, "3"));
    NewPages {
        layout: Some(PageLayoutProperties {
            width: said("595.276pt"),
            height: said("841.89pt"),
            ..PageLayoutProperties::default()
        }),
        footer: Some(NewFooter {
            room: HeaderFooterProperties {
                min_height: said("40pt"),
                ..HeaderFooterProperties::default()
            },
            items: vec![Block::Paragraph(line)],
            look: NewParagraphStyle {
                name: "PageNumber".to_owned(),
                text_align: "center".to_owned(),
                font_size: "9pt".to_owned(),
                color: "#595959".to_owned(),
            },
        }),
    }
}

#[test]
fn a_new_text_has_the_pages_and_the_footer_it_was_given() {
    let write = || {
        let letter = [Block::Paragraph(Paragraph::of_words("Dear Ben,"))];
        write_text_file(Cursor::new(Vec::new()), letter, &numbered())
            .unwrap()
            .into_inner()
    };
    let bytes = write();
    assert_eq!(bytes, write(), "the same bytes every time");
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let styles = file.styles().unwrap().styles;
    let [MasterPage { items, .. }] = &styles.master.as_ref().unwrap().pages[..] else {
        panic!("one kind of page")
    };
    let layout = styles.layout_of(&styles.master.as_ref().unwrap().pages[0]).unwrap();
    assert_eq!(layout.properties, numbered().layout);
    // The kind of page that a text has if it names none.
    assert_eq!(styles.master.as_ref().unwrap().pages[0].name, said("Standard"));
    let [MasterPageItem::Footer(footer)] = &items[..] else {
        panic!("{items:?}")
    };
    let given = numbered().footer.unwrap();
    assert_eq!(footer.items, given.items);
    let room = layout.footer.as_ref().and_then(|room| room.properties.as_ref());
    assert_eq!(room, Some(&given.room));
    let rules = styles.rules();
    let look = rules.own_look(&paragraph("PageNumber")).unwrap();
    let look: Vec<_> = look.iter().map(|property| property.value.as_str()).collect();
    assert_eq!(look, ["center", "9pt", "#595959"]);
}
