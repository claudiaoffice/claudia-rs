//! What the report says of each thing in an `OpenDocument` text, and what it is silent about (D3283).

use claudia_office::LossEffect::{Changed, Gone};
use claudia_office::{Loss, LossKind};

use crate::made_file::{MadeFile, frame, lines_of, note, p, row, span, style, styled, table, text_box, told_of};
use crate::{spots, told};

const LOOK: (claudia_office::LossEffect, LossKind, u32) = (Changed, LossKind::TextLook, 1);
const LAYOUT: (claudia_office::LossEffect, LossKind, u32) = (Changed, LossKind::PageLayout, 1);

#[test]
fn a_field_is_told_of_for_what_it_is() {
    let updating = |effect| vec![(effect, LossKind::UpdatingField, 1)];
    let form = vec![(Changed, LossKind::FormField, 1)];
    let fields = [
        ("<text:page-number>3</text:page-number>", updating(Changed)),
        ("<text:page-number/>", updating(Gone)),
        ("<text:page-number> </text:page-number>", updating(Gone)),
        ("<text:date text:date-value='2026'>today</text:date>", updating(Changed)),
        // It changes no more, so nothing is lost of it.
        ("<text:date text:fixed='true'>1 December</text:date>", vec![]),
        ("<text:date text:fixed='true'/>", updating(Gone)),
        ("<text:variable-set text:display='none'>5</text:variable-set>", vec![]),
        ("<text:variable-set office:value='5'/>", vec![]),
        ("<text:variable-set>5</text:variable-set>", updating(Changed)),
        (
            "<text:user-field-get text:display='none'>5</text:user-field-get>",
            vec![],
        ),
        ("<text:database-next/>", vec![]),
        ("<text:variable-input>5</text:variable-input>", form.clone()),
        ("<text:user-field-input>5</text:user-field-input>", form.clone()),
        ("<text:text-input>a</text:text-input>", form.clone()),
        ("<text:text-input/>", form.clone()),
        ("<text:placeholder>a</text:placeholder>", form.clone()),
        ("<text:drop-down text:name='n'/>", form.clone()),
        (
            "<text:execute-macro><office:event-listeners/>a</text:execute-macro>",
            form,
        ),
        ("<text:meta-field xml:id='i'>a</text:meta-field>", updating(Changed)),
        ("<text:meta-field/>", updating(Gone)),
        (
            "<text:hidden-text text:string-value='a'>a</text:hidden-text>",
            updating(Changed),
        ),
        (
            "<text:hidden-text text:is-hidden='true' text:string-value='a'/>",
            vec![(Changed, LossKind::HiddenText, 1)],
        ),
        ("<text:table-formula>5</text:table-formula>", updating(Changed)),
        (
            "<text:script script:language='js'>code</text:script>",
            vec![(Gone, LossKind::Macro, 1)],
        ),
    ];
    for (field, expected) in fields {
        assert_eq!(told_of(&p(field)), expected, "{field}");
    }
}

/// Where a field of Word's begins that `LibreOffice` kept.
fn begin(kind: &str, code: &str) -> String {
    format!(
        "<field:fieldmark-start field:type='vnd.oasis.opendocument.field.{kind}'><field:param \
         field:name='vnd.oasis.opendocument.field.code' field:value='{code}'/></field:fieldmark-start>"
    )
}

const END: &str = "<field:fieldmark-end/>";

/// `LibreOffice` keeps fields of Word's that it does not know, under the names that Word has for them.
#[test]
fn a_field_of_words_is_what_it_is_in_a_word_file() {
    let whole = |kind: &str, code: &str| p(&format!("{}a{END}", begin(kind, code)));
    let changed = |kind| vec![(Changed, kind, 1)];
    assert_eq!(told_of(&whole("FORMTEXT", "")), changed(LossKind::FormField));
    assert_eq!(told_of(&whole("FORMDATE", "")), changed(LossKind::FormField));
    assert_eq!(told_of(&whole("HYPERLINK", "")), changed(LossKind::Link));
    assert_eq!(told_of(&whole("PAGEREF", "")), changed(LossKind::UpdatingField));
    assert_eq!(
        told_of(&whole("UNHANDLED", "ADDIN ZOTERO x")),
        changed(LossKind::UpdatingField)
    );
    assert_eq!(told_of(&whole("UNHANDLED", "HYPERLINK x")), changed(LossKind::Link));
    assert_eq!(told_of(&whole("UNHANDLED", "XE x")), []);
    let with_words = "<field:fieldmark-start field:type='x.UNHANDLED'/>HYPERLINK x<field:fieldmark-separator/>a<field:fieldmark-end/>";
    let without_param = p(&with_words.replace("x.UNH", "vnd.oasis.opendocument.field.UNH"));
    assert_eq!(told_of(&without_param), changed(LossKind::Link));
    assert_eq!(lines_of(&without_param), ["a"]);
}

#[test]
fn a_field_of_words_may_have_its_words_in_its_code_or_no_end() {
    let changed = |kind| vec![(Changed, kind, 1)];
    // The words to click on stand in its code alone.
    let button = p(&(begin("UNHANDLED", "MACROBUTTON x Click here") + END));
    assert_eq!(told_of(&button), changed(LossKind::FormField));
    assert_eq!(lines_of(&button), ["Click here"]);
    // One goes over two paragraphs, and one is never ended.
    let begun = format!("a{}b", begin("UNHANDLED", "TOC"));
    let two = p("x") + &p(&begun) + &p(&format!("c{END}"));
    let imported = MadeFile::of_text(&two).import();
    assert_eq!(told(&imported.report), changed(LossKind::UpdatingField));
    assert_eq!(spots(&imported.report, LossKind::UpdatingField), [2], "where it begins");
    assert_eq!(told_of(&p(&begun)), changed(LossKind::UpdatingField));
    let box_to_tick = "<field:fieldmark field:type='vnd.oasis.opendocument.field.FORMCHECKBOX'/>";
    assert_eq!(told_of(&p(box_to_tick)), changed(LossKind::FormField));
    assert_eq!(lines_of(&p(box_to_tick)), ["☐"]);
}

#[test]
fn inside_something_that_is_told_of_nothing_is_counted_again() {
    let page = "<text:page-number>3</text:page-number>";
    let link = format!("<text:a xlink:href='x' text:visited-style-name='V'>One {page}</text:a>");
    let index = format!(
        "<text:table-of-content><text:table-of-content-source><text:index-title-template>Contents</text:index-title-template>\
         </text:table-of-content-source><text:index-body><text:index-title>{}</text:index-title>{}</text:index-body></text:table-of-content>",
        p("Contents"),
        p(&link)
    );
    assert_eq!(told_of(&index), [(Changed, LossKind::UpdatingField, 1)]);
    assert_eq!(lines_of(&index), ["Contents", "One 3"], "the template is no text");
    assert_eq!(told_of(&(p("a") + &p(&link))), [(Changed, LossKind::Link, 1)]);
    assert_eq!(told_of(&p(&link.repeat(2))), [(Changed, LossKind::Link, 2)]);
    let in_link = format!("<text:a xlink:href='x'>{link}</text:a>");
    assert_eq!(told_of(&p(&in_link)), [(Changed, LossKind::Link, 1)]);
    let empty = "<text:alphabetical-index><text:index-body/></text:alphabetical-index>";
    assert_eq!(told_of(empty), [(Gone, LossKind::UpdatingField, 1)]);
    let of_another_file = format!(
        "<text:section><text:section-source xlink:href='x'/>{}</text:section>",
        p(&link)
    );
    assert_eq!(told_of(&of_another_file), [(Changed, LossKind::UpdatingField, 1)]);
}

/// Must not break: E18.10. The key risk of fields: one that a file forgot to end takes in all that follows, and nobody is told of it.
#[test]
fn must_not_break_a_field_without_an_end_ends_with_what_it_stands_in() {
    let link = p("<text:a xlink:href='x'>b</text:a>");
    let begun = p(&format!("a{}", begin("PAGEREF", "")));
    let around = [
        format!("<text:table-of-content><text:index-body>{begun}</text:index-body></text:table-of-content>"),
        format!("<text:section><text:section-source/>{begun}</text:section>"),
        p(&format!("<text:meta-field>a{}</text:meta-field>", begin("PAGEREF", ""))),
    ];
    let both = [(Changed, LossKind::Link, 1), (Changed, LossKind::UpdatingField, 1)];
    for around in around {
        assert_eq!(told_of(&(around.clone() + &link)), both, "{around}");
        // An end without a beginning ends nothing.
        let ended = around.replace(&begin("PAGEREF", ""), END);
        assert_eq!(told_of(&(ended.clone() + &link)), both, "{ended}");
    }
    let stray = format!(
        "<text:table-of-content><text:index-body>{}{link}</text:index-body></text:table-of-content>",
        p(END)
    );
    assert_eq!(told_of(&stray), [(Changed, LossKind::UpdatingField, 1)]);
}

#[test]
fn words_have_a_look_when_they_say_so_and_only_words_do() {
    let bold = "<style:text-properties fo:font-weight='bold'/>";
    let automatic = style("paragraph", "P1", "style:parent-style-name='Standard'", bold)
        + &style("paragraph", "P2", "style:parent-style-name='Footnote'", "")
        + &style("text", "T1", "", bold);
    let told = |text: &str| {
        let file = MadeFile::of_text(text).automatic(&automatic);
        file.named(&style("paragraph", "Footnote", "", "")).told()
    };
    assert_eq!(told(&styled("P1", "a")), [LOOK]);
    assert_eq!(told(&styled("P1", " ")), [], "nobody sees it");
    assert_eq!(told(&p(&span("T1", "a").repeat(3))), [LOOK], "one line, however many");
    assert_eq!(told(&p(&span("T1", &span("gone", "a")))), [LOOK]);
    let link = "<text:a xlink:href='x' text:style-name='T1'>a</text:a>b";
    assert_eq!(told(&p(link)), [LOOK, (Changed, LossKind::Link, 1)]);
    assert_eq!(told("<text:h>a</text:h>"), [LOOK]);
    let list = |inside: &str| format!("<text:list text:continue-numbering='true'>{inside}</text:list>");
    let item = |words: &str| format!("<text:list-item text:start-value='2'>{}</text:list-item>", p(words));
    assert_eq!(told(&list(&item("a"))), [LOOK]);
    assert_eq!(told(&list(&item(""))), []);
    assert_eq!(told(&(list("") + &p("a"))), [], "the list has ended");
    // Programs give each note a style of its own, which is no loss that anybody made.
    let footnote = (Changed, LossKind::Footnote, 1);
    assert_eq!(told(&styled("Footnote", "a")), [LOOK]);
    for plain in ["Footnote", "P2"] {
        assert_eq!(told(&p(&note("footnote", &styled(plain, "a")))), [footnote], "{plain}");
    }
    assert_eq!(told(&p(&note("footnote", &styled("P1", "a")))), [LOOK, footnote]);
    // The look around a drawing is not that of the words in it.
    assert_eq!(
        told(&styled("P1", &text_box(&p("a")))),
        [(Changed, LossKind::TextBox, 1)]
    );
}

#[test]
fn pages_that_somebody_set_up_are_one_loss() {
    let of_pages = |layout: &str| MadeFile::of_text(&p("a")).pages(layout, "").told();
    for plain in [
        "fo:page-width='21cm' fo:page-height='29.7cm' style:print-orientation='portrait' fo:margin='2cm'>",
        "fo:page-width='21cm' fo:page-height='21cm'>",
        "fo:border='none' fo:background-color='transparent' style:shadow='none' fo:border-top=''><style:background-image/>",
        "><style:columns fo:column-count='1'/>",
    ] {
        assert_eq!(of_pages(plain), [], "{plain}");
    }
    // Wide pages come along.
    for wide in [
        "fo:page-width='29.7cm' fo:page-height='21cm'>",
        "fo:page-width='11in' fo:page-height='21cm' style:print-orientation='landscape'>",
        "style:print-orientation='landscape'>",
    ] {
        assert_eq!(of_pages(wide), [], "{wide}");
    }
    for unusable in [
        "fo:page-width='100mm' fo:page-height='9mm'>",
        "fo:page-width='30' fo:page-height='21cm'>",
    ] {
        assert_eq!(of_pages(unusable), [(Changed, LossKind::UnusablePage, 1)], "{unusable}");
    }
    for special in [
        "><style:columns fo:column-count='2'/>",
        "fo:border='1pt solid #000000'>",
        "fo:border-left='1pt solid #000000'>",
        "fo:background-color='#ff0000'>",
        "><style:background-image xlink:href='Pictures/a.png'/>",
    ] {
        assert_eq!(of_pages(special), [LAYOUT], "{special}");
    }
    let numbers = |are_shown: &str| {
        let named = format!("<text:linenumbering-configuration text:number-lines='{are_shown}'/>");
        MadeFile::of_text(&p("a")).named(&named).told()
    };
    assert_eq!((numbers("true"), numbers("false")), (vec![LAYOUT], vec![]));
}

#[test]
fn page_breaks_and_columns_are_the_layout_but_the_first_page_is_no_break() {
    let breaks = "<style:paragraph-properties fo:break-before='page'/>";
    let automatic = style("paragraph", "B", "", breaks)
        + &style("paragraph", "M", "style:master-page-name='First'", "")
        + &style("table", "T", "", "<style:table-properties fo:break-before='page'/>")
        + &style(
            "section",
            "C",
            "",
            "<style:section-properties><style:columns fo:column-count='2'/></style:section-properties>",
        );
    let told = |text: &str| MadeFile::of_text(text).automatic(&automatic).told();
    for first in ["B", "M"] {
        assert_eq!(told(&styled(first, "a")), [], "{first}");
        assert_eq!(told(&(p("a") + &styled(first, "b"))), [LAYOUT], "{first}");
    }
    // A page that ends after the first paragraph is a break all the same.
    let after = style(
        "paragraph",
        "A",
        "",
        "<style:paragraph-properties fo:break-after='page'/>",
    ) + &style("table", "A", "", "<style:table-properties fo:break-after='page'/>");
    let ends = |text: &str| MadeFile::of_text(text).automatic(&after).told();
    assert_eq!(ends(&styled("A", "a")), [LAYOUT]);
    let ending = table(&row(&[&p("x")])).replace("table:name='T'", "table:style-name='A'");
    assert_eq!(ends(&ending), [LAYOUT, (Changed, LossKind::Table, 1)]);
    let with_break = table(&row(&[&p("x")])).replace("table:name='T'", "table:style-name='T'");
    let a_table = (Changed, LossKind::Table, 1);
    assert_eq!(told(&with_break), [a_table]);
    assert_eq!(told(&(p("a") + &with_break)), [LAYOUT, a_table]);
    assert_eq!(told(&(table("") + &styled("B", "a"))), [LAYOUT, a_table]);
    let section = |style: &str| format!("<text:section text:style-name='{style}'>{}</text:section>", p("a"));
    assert_eq!(told(&section("C")), [LAYOUT]);
    let coloured = |colour: &str| {
        let own = format!("<style:section-properties fo:background-color='{colour}'/>");
        MadeFile::of_text(&section("C"))
            .automatic(&style("section", "C", "", &own))
            .told()
    };
    assert_eq!((coloured("#ff0000"), coloured("transparent")), (vec![LAYOUT], vec![]));
}

#[test]
fn a_header_is_a_loss_only_if_a_person_sees_something_in_it() {
    let with = |margins: &str| MadeFile::of_text(&p("a")).pages(">", margins).told();
    let header = |content: &str| format!("<style:header>{content}</style:header>");
    for empty in ["", "<text:p/>", "<text:p text:style-name='Header'> </text:p>"] {
        assert_eq!(with(&header(empty)), [], "{empty}");
    }
    let gone = |count| vec![(Gone, LossKind::HeaderOrFooter, count)];
    let logo = p(&frame("<draw:image xlink:href='Pictures/logo.png'/>"));
    for seen in [p("Draft"), logo.clone(), table(&row(&[&p("x")]))] {
        assert_eq!(with(&header(&seen)), gone(1), "{seen}");
    }
    let all = [
        "header",
        "header-left",
        "header-first",
        "footer",
        "footer-left",
        "footer-first",
    ];
    let all = all.map(|kind| format!("<style:{kind}>{}</style:{kind}>", p("a")));
    let before = "<loext:header-first><text:p>a</text:p></loext:header-first>";
    assert_eq!(with(&(all.concat() + before)), gone(7));
    assert_eq!(
        with(&header("<text:p>a</text:p>").replace("<style:header>", "<style:header style:display='false'>")),
        []
    );
    // Its picture belongs to it.
    let file = MadeFile::of_text(&p("a"))
        .pages(">", &header(&logo))
        .part("Pictures/logo.png", "x");
    assert_eq!(file.told(), gone(1));
}

#[test]
fn each_drawing_is_told_of_once_for_what_it_shows() {
    let words = p("w");
    let picture = "<draw:image xlink:href='Pictures/a.png'/>";
    let drawing = (Gone, LossKind::Drawing, 1);
    let a_picture = (Gone, LossKind::Picture, 1);
    let one_box = (Changed, LossKind::TextBox, 1);
    let shape = |content: &str| format!("<draw:rect svg:width='1cm'>{content}</draw:rect>");
    let said = [
        (frame(picture), vec![a_picture]),
        (
            frame(&(picture.repeat(2) + "<svg:title>t</svg:title>")),
            vec![a_picture],
        ),
        (
            frame(&format!("<draw:image xlink:href='a'>{words}</draw:image>")),
            vec![a_picture, one_box],
        ),
        (
            format!("<draw:a xlink:href='x'>{}</draw:a>", frame(picture)),
            vec![a_picture],
        ),
        (text_box(&words), vec![one_box]),
        (text_box("<text:p/>"), vec![drawing]),
        (
            text_box(&table(&row(&["<text:p/>"]))),
            vec![(Changed, LossKind::Table, 1)],
        ),
        (text_box(&p(&frame(picture))), vec![a_picture, drawing]),
        (shape(&words), vec![one_box]),
        (shape("<text:p/>"), vec![drawing]),
        (
            format!("<draw:custom-shape>{words}<draw:enhanced-geometry/></draw:custom-shape>"),
            vec![one_box],
        ),
        (
            format!(
                "<draw:g>{}{}{}{}</draw:g>",
                shape(&words),
                shape(""),
                shape(""),
                frame(picture)
            ),
            vec![a_picture, drawing, one_box],
        ),
        ("<draw:g/>".to_owned(), vec![drawing]),
        (frame(""), vec![drawing]),
        (frame("<x:model/>"), vec![(Gone, LossKind::SomethingUnknown, 1)]),
        (
            frame("<draw:object-ole xlink:href='./Obj1'/>"),
            vec![(Gone, LossKind::EmbeddedFile, 1)],
        ),
        (
            frame("<draw:plugin xlink:href='film.mp4'/>"),
            vec![(Gone, LossKind::EmbeddedFile, 1)],
        ),
        (
            frame("<draw:object><math:math><math:mi>a</math:mi></math:math></draw:object>"),
            vec![(Changed, LossKind::Formula, 1)],
        ),
        (
            frame("<draw:object><math:math/></draw:object>"),
            vec![(Gone, LossKind::Formula, 1)],
        ),
        (
            frame(&table(&row(&[&words]))),
            vec![(Changed, LossKind::Table, 1), one_box],
        ),
    ];
    for (item, expected) in said {
        assert_eq!(told_of(&p(&item)), expected, "{item}");
        assert_eq!(
            told_of(&(item.clone() + &p("a"))),
            expected,
            "between paragraphs: {item}"
        );
    }
}

#[test]
fn a_chart_is_no_file_of_another_program() {
    let object = |kind: &str| {
        let content = format!(
            "<office:document-content xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0'><office:body><office:{kind}/>\
             </office:body></office:document-content>"
        );
        MadeFile::of_text(&p(&frame("<draw:object xlink:href='./Object 1'/>")))
            .part("Object 1/content.xml", content)
            .told()
    };
    assert_eq!(object("chart"), [(Gone, LossKind::Chart, 1)]);
    assert_eq!(object("spreadsheet"), [(Gone, LossKind::EmbeddedFile, 1)]);
}

/// Shapes that stand on a page and in no line come before all paragraphs, and the words in them after the first.
#[test]
fn the_words_of_a_box_follow_the_paragraph() {
    assert_eq!(lines_of(&(text_box(&p("box")) + &p("a") + &p("b"))), ["a", "box", "b"]);
    assert_eq!(
        lines_of(&p(&format!("a{}b", text_box(&(p("") + &p("box") + &p("")))))),
        ["ab", "", "box", ""]
    );
}

#[test]
fn what_somebody_put_into_a_form_comes_in() {
    let forms = |control: &str| format!("<office:forms><form:form>{control}</form:form></office:forms>");
    let place = "<draw:control text:anchor-type='as-char' draw:control='c'/>";
    let with = |control: &str| {
        let control = control.replacen(' ', " form:id='c' ", 1);
        MadeFile::of_text(&(forms(&control) + &p(&format!("a {place} b"))))
    };
    let changed = [
        ("<form:text form:current-value='Ana'/>", "Ana"),
        ("<form:text form:value='Ana'/>", "Ana"),
        ("<form:textarea form:current-value='Ana' form:value='Ben'/>", "Ana"),
        ("<form:number form:current-value='3'/>", "3"),
        ("<form:fixed-text form:label='Name'/>", "Name"),
        (
            "<form:checkbox form:label='Yes' form:current-state='checked'/>",
            "☒ Yes",
        ),
        ("<form:checkbox form:label='Yes' form:state='checked'/>", "☒ Yes"),
        (
            "<form:checkbox form:state='checked' form:current-state='unchecked'/>",
            "☐",
        ),
        ("<form:radio form:label='No'/>", "☐ No"),
        ("<form:radio form:label='Yes' form:current-selected='true'/>", "☒ Yes"),
        ("<form:radio form:label='Yes' form:selected='true'/>", "☒ Yes"),
        (
            "<form:radio form:label='No' form:selected='true' form:current-selected='false'/>",
            "☐ No",
        ),
        (
            "<form:listbox ><form:option form:label='S' form:selected='true'/><form:option form:label='M'/></form:listbox>",
            "S",
        ),
        (
            "<form:listbox ><form:option form:label='S' form:selected='true'/><form:option form:label='M' \
             form:current-selected='true'/><form:option form:label='L' form:current-selected='true'/></form:listbox>",
            "M, L",
        ),
    ];
    for (control, words) in changed {
        assert_eq!(with(control).lines(), [format!("a {words} b")], "{control}");
        assert_eq!(with(control).told(), [(Changed, LossKind::FormField, 1)], "{control}");
    }
    for nothing in [
        "<form:text />",
        "<form:textarea />",
        "<form:frame />",
        "<form:text form:current-value=''/>",
        "<form:button form:label='Send'/>",
        "<form:password form:current-value='Secret'/>",
        "<form:listbox ><form:option form:label='S'/></form:listbox>",
    ] {
        assert_eq!(with(nothing).told(), [(Gone, LossKind::FormField, 1)], "{nothing}");
        assert_eq!(with(nothing).lines(), ["a  b"], "{nothing}");
    }
    let unseen = with("<form:hidden form:value='Secret'/>");
    assert_eq!((unseen.told(), unseen.lines()), (vec![], vec!["a  b".to_owned()]));
    let without_place = MadeFile::of_text(&(forms("<form:text form:id='c' form:value='x'/>") + &p("a")));
    assert_eq!(
        (without_place.told(), without_place.lines()),
        (vec![], vec!["a".to_owned()])
    );
    // One that stands beside the text does not stand among its words.
    let beside = forms("<form:text form:id='c' form:value='x'/>")
        + &p("<draw:control text:anchor-type='paragraph' draw:control='c'/>a");
    assert_eq!(lines_of(&beside), ["a", "x"]);
    let lines = "<form:textarea form:id='c'><text:p>one</text:p><text:p>two</text:p></form:textarea>";
    assert_eq!(
        lines_of(&(forms(lines) + &p(&format!("a{place}")))),
        ["a", "one", "two"]
    );
}

#[test]
fn content_controls_are_form_fields_only_when_somebody_fills_them_in() {
    let control = |attributes: &str| {
        p(&format!(
            "<loext:content-control {attributes}>a</loext:content-control>"
        ))
    };
    for harmless in [
        "",
        "loext:alias='Title' loext:tag='t'",
        "loext:plain-text='true'",
        "loext:date='false'",
        "loext:picture='true'",
    ] {
        assert_eq!(told_of(&control(harmless)), [], "{harmless}");
    }
    for field in ["date", "combobox", "dropdown", "checkbox", "showing-place-holder"] {
        let field = format!("loext:{field}='true'");
        assert_eq!(
            told_of(&control(&field)),
            [(Changed, LossKind::FormField, 1)],
            "{field}"
        );
    }
    let named = MadeFile::of_text(&control("loext:alias='Birthday' loext:date='true'")).import();
    let details: Vec<_> = named.report.losses().flat_map(Loss::details).collect();
    assert_eq!(details, ["Birthday"]);
}

#[test]
fn what_nobody_sees_is_no_loss() {
    let marks = "<text:bookmark-start text:name='a' xml:id='i'/>a<text:bookmark-end text:name='a'/><text:reference-mark text:name='r'/>\
        <text:alphabetical-index-mark text:string-value='Entry'/><text:toc-mark-start text:id='1'/><text:soft-page-break/>";
    let text = [
        "<text:sequence-decls/><text:variable-decls/><text:user-field-decls/>",
        "<text:p xml:id='p' text:id='p' loext:marker-style-name='T1' text:class-names='x'>",
        marks,
        "</text:p><text:soft-page-break/>",
        "<text:section text:name='s' text:protected='true'><text:p>b</text:p></text:section>",
        "<text:p><text:meta xml:id='m'>c</text:meta><text:number>1.</text:number></text:p>",
    ];
    let file = MadeFile::of_text(&text.concat())
        .before("<office:scripts/>")
        .part("settings.xml", "<x/>")
        .part("meta.xml", "<x/>")
        .part("manifest.rdf", "<x/>")
        .part("Thumbnails/thumbnail.png", "x")
        .part("Configurations2/accelerator/current.xml", "")
        .part("layout-cache", "x")
        .part("Pictures/dot.png", "x")
        .part("Fonts/a.ttf", "x")
        .part("Basic/script-lc.xml", "<x/>")
        .part("META-INF/documentsignatures.xml", "<x/>");
    assert_eq!(file.told(), []);
    assert_eq!(file.lines(), ["a", "b", "c"]);
}

#[test]
fn macros_are_one_loss_wherever_they_are() {
    let in_content = "<office:scripts><office:script script:language='x'>code</office:script></office:scripts>";
    let script = "<text:script>code</text:script>";
    let file = MadeFile::of_text(&p(script))
        .before(in_content)
        .part("Basic/Standard/Module1.xml", "<x/>");
    assert_eq!(file.told(), [(Gone, LossKind::Macro, 1)]);
    assert_eq!(
        MadeFile::of_text(&p("a")).before(in_content).told(),
        [(Gone, LossKind::Macro, 1)]
    );
}

#[test]
fn what_no_table_has_is_something_unknown() {
    let unknown = |effect| vec![(effect, LossKind::SomethingUnknown, 1)];
    assert_eq!(told_of(&p("<x:y/>")), unknown(Gone));
    assert_eq!(told_of(&p("<x:y>a</x:y>")), unknown(Changed));
    assert_eq!(told_of(&p("<x:y> </x:y>")), unknown(Gone));
    assert_eq!(told_of(&p("<text:tab><x:y>a</x:y></text:tab>")), unknown(Changed));
    assert_eq!(told_of("<text:p x:y='1'/>"), unknown(Gone));
    assert_eq!(
        told_of("<text:p><text:span x:y='1'>a</text:span></text:p>"),
        unknown(Gone)
    );
    // More spaces than anybody can hold: one comes in.
    assert_eq!(told_of("<text:p>a<text:s text:c='99999999'/>b</text:p>"), unknown(Gone));
    // The names of OpenDocument's words, but not in its namespace.
    assert_eq!(told_of(&p("<x:bookmark/>")), unknown(Gone));
    assert_eq!(told_of("<x:event-listeners/>"), unknown(Gone));
    assert_eq!(
        MadeFile::of_text(&p("a")).part("other.xml", "<x/>").told(),
        unknown(Gone)
    );
    assert_eq!(MadeFile::of_text(&p("a")).before("<x:y/>").told(), unknown(Gone));
    let beside = MadeFile::of_text(&p("a")).part("other.xml", "<x/>").import();
    assert_eq!(spots(&beside.report, LossKind::SomethingUnknown), Vec::<u32>::new());
    assert_eq!(
        told_of(&p("<math:math><math:mi>a</math:mi></math:math>")),
        [(Changed, LossKind::Formula, 1)]
    );
}
