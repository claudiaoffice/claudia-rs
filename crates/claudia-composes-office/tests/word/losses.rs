//! What the report says of each thing in a Word file, and what it is silent about (D3252).

use claudia_office::LossEffect::{self, Changed, Gone};
use claudia_office::LossKind;

use crate::made_file::{MadeFile, drawing, field, look_run, paragraph, run};
use crate::{lines, spots, told};

fn told_of(body: &str) -> Vec<(LossEffect, LossKind, u32)> {
    told(&MadeFile::of_body(body).import().report)
}

#[test]
fn links_and_fields_come_in_as_what_they_read() {
    let link = format!(
        "<w:hyperlink r:id='a' w:history='1' w:tooltip='t'>{}</w:hyperlink>",
        run("claudia")
    );
    assert_eq!(told_of(&paragraph(&link.repeat(2))), [(Changed, LossKind::Link, 2)]);
    let same = field("HYPERLINK \"https://example.invalid\"", &run("claudia"));
    assert_eq!(told_of(&paragraph(&same)), [(Changed, LossKind::Link, 1)]);
    let simple = "<w:fldSimple w:instr='PAGE'/>";
    assert_eq!(told_of(&paragraph(simple)), [(Gone, LossKind::UpdatingField, 1)]);
    let page_in_link = format!("<w:hyperlink>{}{}</w:hyperlink>", field("PAGEREF a", &run("3")), link);
    assert_eq!(told_of(&paragraph(&page_in_link)), [(Changed, LossKind::Link, 1)]);
}

#[test]
fn a_table_of_contents_is_one_thing() {
    let mark = |kind: &str| format!("<w:r><w:fldChar w:fldCharType='{kind}'/></w:r>");
    let entry = format!(
        "<w:hyperlink w:anchor='a'>{}{}</w:hyperlink>",
        run("One "),
        field("PAGEREF a", &run("3"))
    );
    let begin = [
        mark("begin"),
        "<w:r><w:instrText>TOC</w:instrText></w:r>".to_owned(),
        mark("separate"),
    ]
    .concat();
    let body = [
        paragraph(&run("Before")),
        paragraph(&(begin + &entry)),
        paragraph(&entry),
        paragraph(&(entry.clone() + &mark("end"))),
        paragraph(&entry),
    ];
    let whole = MadeFile::of_body(&body.concat()).import();
    assert_eq!(
        told(&whole.report),
        [(Changed, LossKind::Link, 1), (Changed, LossKind::UpdatingField, 1)]
    );
    assert_eq!(spots(&whole.report, LossKind::UpdatingField), [2], "where it begins");
    let not_ended = MadeFile::of_body(&body[..3].concat()).import();
    assert_eq!(told(&not_ended.report), [(Changed, LossKind::UpdatingField, 1)]);
}

#[test]
fn each_drawing_is_told_of_once_for_what_it_shows() {
    let words = "<w:txbxContent><w:p><w:r><w:t>w</w:t></w:r></w:p></w:txbxContent>";
    let boxed = format!("<wps:wsp><wps:txbx>{words}</wps:txbx></wps:wsp>");
    let empty_box = "<wps:wsp><wps:txbx><w:txbxContent><w:p/></w:txbxContent></wps:txbx></wps:wsp>";
    let old = |shows: &str| format!("<w:r><w:pict>{shows}</w:pict></w:r>");
    let object = |shows: &str| format!("<w:r><w:object w:dxaOrig='1'>{shows}</w:object></w:r>");
    let said = [
        (
            drawing("<pic:pic><pic:blipFill/></pic:pic>"),
            vec![(Gone, LossKind::Picture, 1)],
        ),
        (drawing("<c:chart r:id='a'/>"), vec![(Gone, LossKind::Chart, 1)]),
        (drawing("<dgm:relIds/>"), vec![(Gone, LossKind::Drawing, 1)]),
        (drawing("<wps:wsp/>"), vec![(Gone, LossKind::Drawing, 1)]),
        (drawing("<x:model/>"), vec![(Gone, LossKind::Drawing, 1)]),
        (drawing(""), vec![(Gone, LossKind::Drawing, 1)]),
        (drawing(&boxed), vec![(Changed, LossKind::TextBox, 1)]),
        (drawing(empty_box), vec![(Gone, LossKind::Drawing, 1)]),
        (
            drawing(&format!(
                "<x:g>{boxed}{boxed}<wps:wsp/><wps:cnv/><pic:pic/><pic:pic/><x:connector/></x:g>"
            )),
            vec![
                (Gone, LossKind::Picture, 2),
                (Gone, LossKind::Drawing, 1),
                (Changed, LossKind::TextBox, 2),
            ],
        ),
        (
            old("<v:shapetype/><v:shape><v:imagedata/></v:shape>"),
            vec![(Gone, LossKind::Picture, 1)],
        ),
        (
            drawing("<x:g><pic:pic/><x:shape/><x:control/></x:g>"),
            vec![(Gone, LossKind::Picture, 1)],
        ),
        (old("<v:line/><v:oval/>"), vec![(Gone, LossKind::Drawing, 1)]),
        (
            old(&format!("<v:rect><v:textbox>{words}</v:textbox></v:rect>")),
            vec![(Changed, LossKind::TextBox, 1)],
        ),
        (
            old("<v:shape/><w:control/>"),
            vec![(Gone, LossKind::Drawing, 1), (Gone, LossKind::FormField, 1)],
        ),
        (
            object("<v:shape><v:imagedata/></v:shape><x:OLEObject/>"),
            vec![(Gone, LossKind::EmbeddedFile, 1)],
        ),
        (object("<v:shape/><w:control/>"), vec![(Gone, LossKind::FormField, 1)]),
    ];
    for (item, expected) in said {
        assert_eq!(told_of(&paragraph(&item)), expected, "{item}");
    }
}

#[test]
fn drawn_letters_are_a_text_box() {
    let letters = "<w:r><w:pict><v:shape><v:textpath string='Draft'/></v:shape></w:pict></w:r>";
    let imported = MadeFile::of_body(&paragraph(letters)).import();
    assert_eq!(lines(&imported), ["", "Draft"]);
    assert_eq!(told(&imported.report), [(Changed, LossKind::TextBox, 1)]);
}

#[test]
fn content_controls_are_form_fields_only_when_somebody_fills_them_in() {
    let control = |properties: &str| {
        paragraph(&format!(
            "<w:sdt><w:sdtPr>{properties}</w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>",
            run("a")
        ))
    };
    for harmless in [
        "",
        "<w:text/>",
        "<w:alias w:val='Title'/><w:tag w:val='t'/>",
        "<w:docPartObj/>",
        "<w:showingPlcHdr w:val='0'/>",
    ] {
        assert_eq!(told_of(&control(harmless)), [], "{harmless}");
    }
    for field in [
        "<w:date/>",
        "<w:comboBox/>",
        "<w:dropDownList/>",
        "<w14:checkbox/>",
        "<w:showingPlcHdr/>",
    ] {
        assert_eq!(told_of(&control(field)), [(Changed, LossKind::FormField, 1)], "{field}");
    }
    let named = MadeFile::of_body(&control("<w:alias w:val='Birthday'/><w:date/>")).import();
    let details: Vec<_> = named.report.losses().flat_map(claudia_office::Loss::details).collect();
    assert_eq!(details, ["Birthday"]);
}

#[test]
fn hidden_words_come_in_and_are_told_of() {
    let hidden = |words: &str| look_run("<w:vanish/>", words);
    let body = [
        paragraph(&[run("a"), hidden("b"), hidden("c"), run("d"), hidden(" "), hidden("e")].concat()),
        "<w:tbl><w:tr><w:trPr><w:hidden/></w:trPr></w:tr></w:tbl>".to_owned(),
    ]
    .concat();
    let imported = MadeFile::of_body(&body).import();
    assert_eq!(lines(&imported), ["abcd e"]);
    assert_eq!(
        told(&imported.report),
        [(Changed, LossKind::Table, 1), (Changed, LossKind::HiddenText, 3)]
    );
    let details: Vec<_> = imported
        .report
        .losses()
        .flat_map(claudia_office::Loss::details)
        .collect();
    assert_eq!(details, Vec::<&str>::new(), "the report does not say what was hidden");
}

#[test]
fn pages_that_somebody_set_up_are_one_loss() {
    let section = |content: &str| format!("<w:sectPr>{content}</w:sectPr>");
    let upright =
        "<w:pgSz w:w='11906' w:h='16838'/><w:pgMar w:top='1'/><w:cols w:space='708'/><w:docGrid/><w:titlePg/>";
    assert_eq!(told_of(&section(upright)), []);
    assert_eq!(
        told_of(&section("<w:pgSz w:w='500' w:h='500'/><w:cols w:num='1'/>")),
        [(Changed, LossKind::UnusablePage, 1)],
        "less than 9 mm"
    );
    assert_eq!(
        told_of(&section("<w:pgSz w:w='16838' w:h='11906'/>")),
        [],
        "a wide page comes along"
    );
    let layout = [(Changed, LossKind::PageLayout, 1)];
    for special in ["<w:cols w:num='2'/>", "<w:pgBorders/>", "<w:lnNumType/>"] {
        assert_eq!(told_of(&section(special)), layout, "{special}");
    }
    let inner = format!("<w:p><w:pPr>{}</w:pPr></w:p>", section("<w:cols w:num='3'/>"));
    assert_eq!(
        told_of(&(inner + &section("<w:cols w:num='2'/>"))),
        layout,
        "one for the whole text"
    );
}

#[test]
fn changes_next_to_each_other_count_once() {
    let change = |kind: &str, author: &str, items: &str| {
        format!("<w:{kind} w:id='1' w:author='{author}' w:date='2026-12-01T09:00:00Z'>{items}</w:{kind}>")
    };
    let count = |items: &[String]| told_of(&paragraph(&items.concat()));
    let ben = change("ins", "Ben", &run("a"));
    let tracked = |count| vec![(Changed, LossKind::TrackedChange, count)];
    assert_eq!(count(&[ben.clone(), run("b"), ben.clone()]), tracked(1));
    assert_eq!(
        count(&[ben.clone(), change("ins", "Ana", &run("b")), ben.clone()]),
        tracked(3)
    );
    assert_eq!(
        count(&[change("del", "Ben", ""), ben]),
        tracked(2),
        "one word in place of another"
    );
    let marks = |mark: &str| {
        let mark = change(mark, "Ben", "");
        format!("<w:p><w:pPr><w:rPr>{mark}</w:rPr></w:pPr></w:p>")
    };
    for mark in ["ins", "del", "moveFrom", "moveTo", "rPrChange"] {
        assert_eq!(told_of(&marks(mark)), tracked(1), "{mark}");
    }
    let look = format!(
        "<w:p><w:pPr>{}</w:pPr>{}</w:p>",
        change("pPrChange", "Ben", "<w:pPr/>"),
        run("a")
    );
    assert_eq!(told_of(&look), tracked(1));
}

#[test]
fn rows_and_cells_that_a_change_took_out_stay_out() {
    let mark = |kind: &str| format!("<w:{kind} w:id='1'/>");
    let cell = |mark: &str, words: &str| format!("<w:tc><w:tcPr>{mark}</w:tcPr>{}</w:tc>", paragraph(&run(words)));
    let row = |mark: &str, cells: &str| format!("<w:tr><w:trPr>{mark}</w:trPr>{cells}</w:tr>");
    let table = [
        row(&mark("del"), &cell("", "old row")),
        row(
            &mark("ins"),
            &(cell(&mark("cellDel"), "old") + &cell(&mark("cellIns"), "new")),
        ),
    ]
    .concat();
    let imported = MadeFile::of_body(&format!("<w:tbl>{table}</w:tbl>")).import();
    assert_eq!(lines(&imported), ["new"]);
    // The words row, cell, cell differ in kind from the one before: taken out, put in, taken out, put in.
    assert_eq!(
        told(&imported.report),
        [(Changed, LossKind::TrackedChange, 4), (Changed, LossKind::Table, 1)]
    );
    let moved = ["moveFrom", "del"].map(|kind| format!("<w:{kind} w:id='1'>{}</w:{kind}>", paragraph(&run("old"))));
    let imported = MadeFile::of_body(&(moved.concat() + &paragraph(&run("a")))).import();
    assert_eq!(lines(&imported), ["a"]);
    assert_eq!(told(&imported.report), [(Changed, LossKind::TrackedChange, 2)]);
}

#[test]
fn only_words_have_a_look() {
    let centered = |words: &str| format!("<w:p><w:pPr><w:jc w:val='center'/></w:pPr>{}</w:p>", run(words));
    let look = [(Changed, LossKind::TextLook, 1)];
    assert_eq!(told_of(&centered("a")), look);
    assert_eq!(told_of(&centered(" ")), [], "nobody sees it");
    assert_eq!(
        told_of(&paragraph(&look_run("<w:b/>", "a").repeat(4))),
        look,
        "one line, however many"
    );
    let ruby = format!("<w:r><w:ruby><w:rubyBase>{}</w:rubyBase></w:ruby></w:r>", run("a"));
    assert_eq!(told_of(&paragraph(&ruby)), look);
    let after = paragraph(&look_run("<w:b/>", "a")) + &paragraph(&run("b"));
    assert_eq!(
        spots(&MadeFile::of_body(&after).import().report, LossKind::TextLook),
        [1]
    );
}

/// Word gives every note a style of its own, which is no loss that anybody made.
#[test]
fn the_style_of_a_note_is_no_look_but_bold_words_in_it_are() {
    let styles = "<w:style w:type='paragraph' w:styleId='FootnoteText'><w:name w:val='footnote text'/></w:style>";
    let with_note = |properties: &str, words: &str| {
        let note = format!("<w:footnote w:id='1'><w:p><w:pPr>{properties}</w:pPr>{words}</w:p></w:footnote>");
        let body = paragraph("<w:r><w:footnoteReference w:id='1'/></w:r>");
        let file = MadeFile::of_body(&body)
            .with("styles", "styles", styles)
            .with("footnotes", "footnotes", &note);
        told(&file.import().report)
    };
    let style = "<w:pStyle w:val='FootnoteText'/>";
    let footnote = (Changed, LossKind::Footnote, 1);
    let look = (Changed, LossKind::TextLook, 1);
    assert_eq!(with_note(style, &run("a")), [footnote]);
    assert_eq!(with_note(style, &look_run("<w:b/>", "a")), [look, footnote]);
    assert_eq!(with_note("<w:jc w:val='center'/>", &run("a")), [look, footnote]);
}

#[test]
fn a_header_is_a_loss_only_if_a_person_sees_something_in_it() {
    let with_header = |content: &str| {
        told(
            &MadeFile::of_body(&paragraph(&run("a")))
                .with("header", "hdr", content)
                .import()
                .report,
        )
    };
    for empty in ["", "<w:p/>", "<w:p><w:pPr><w:jc w:val='center'/></w:pPr></w:p>"] {
        assert_eq!(with_header(empty), [], "{empty}");
    }
    let logo = paragraph(&drawing("<pic:pic/>"));
    for seen in [paragraph(&run("Draft")), logo] {
        assert_eq!(with_header(&seen), [(Gone, LossKind::HeaderOrFooter, 1)], "{seen}");
    }
}

#[test]
fn whole_files_inside_the_file_are_gone() {
    assert_eq!(told_of("<w:altChunk r:id='a'/>"), [(Gone, LossKind::EmbeddedFile, 1)]);
    assert_eq!(
        told_of(&paragraph("<w:subDoc r:id='a'/>")),
        [(Gone, LossKind::EmbeddedFile, 1)]
    );
}

#[test]
fn what_no_table_has_is_something_unknown() {
    let unknown = |effect| vec![(effect, LossKind::SomethingUnknown, 1)];
    assert_eq!(told_of(&paragraph("<x:y/>")), unknown(Gone));
    assert_eq!(
        told_of(&paragraph(&format!("<x:y>{}</x:y>", run("a")))),
        unknown(Changed)
    );
    assert_eq!(told_of("<w:p x:y='1'/>"), unknown(Gone));
    assert_eq!(told_of("<w:p><w:r><w:t x:y='1'>a</w:t></w:r></w:p>"), unknown(Gone));
    assert_eq!(told_of("<w:p>stray</w:p>"), unknown(Changed));
    // The names of Word's words, but not in Word's namespace.
    assert_eq!(told_of(&paragraph("<x:bookmarkStart/>")), unknown(Gone));
    let related = MadeFile::of_body("<w:p/>").related("urn:nobody-knows").import();
    assert_eq!(told(&related.report), unknown(Gone));
    assert_eq!(
        spots(&related.report, LossKind::SomethingUnknown),
        Vec::<u32>::new(),
        "in no paragraph"
    );
}

#[test]
fn a_signature_is_gone_and_the_settings_of_a_program_are_no_loss() {
    let file = |relationship| told(&MadeFile::of_body("<w:p/>").related(relationship).import().report);
    let signature = "http://schemas.openxmlformats.org/package/2006/relationships/digital-signature/origin";
    assert_eq!(file(signature), [(Gone, LossKind::DigitalSignature, 1)]);
    for harmless in [
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml",
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
    ] {
        assert_eq!(file(harmless), [], "{harmless}");
    }
}

#[test]
fn what_nobody_sees_is_no_loss() {
    let body = format!(
        "<w:p w:rsidR='00A1' w14:paraId='1'><w:bookmarkStart w:id='1' w:name='a'/><w:proofErr/>{}<w:bookmarkEnd w:id='1'/>\
         <w:r><w:lastRenderedPageBreak/></w:r>{}</w:p>",
        run("a"),
        field("XE \"a\"", "")
    );
    assert_eq!(told_of(&body), []);
}

#[test]
fn reading_a_file_twice_gives_the_same() {
    for name in ["tracked-changes", "content-controls", "fields", "special-characters"] {
        assert!(crate::imported(name) == crate::imported(name), "{name}");
    }
}
