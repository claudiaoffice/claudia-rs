//! Which words come in, and where they stand.

use claudia_office::LossEffect::{Changed, Gone};
use claudia_office::LossKind;

use crate::made_file::{MadeFile, drawing, field, look_run, paragraph, run};
use crate::{lines, spots, told};

fn lines_of(body: &str) -> Vec<String> {
    let imported = MadeFile::of_body(body).import();
    lines(&imported).into_iter().map(str::to_owned).collect()
}

fn told_of(body: &str) -> Vec<(claudia_office::LossEffect, LossKind, u32)> {
    told(&MadeFile::of_body(body).import().report)
}

fn control(content: &str) -> String {
    format!("<w:sdt><w:sdtPr/><w:sdtContent>{content}</w:sdtContent></w:sdt>")
}

fn text_box(content: &str) -> String {
    drawing(&format!(
        "<wps:wsp><wps:txbx><w:txbxContent>{content}</w:txbxContent></wps:txbx></wps:wsp>"
    ))
}

/// Must not break: E18.10. The key risk of an import: words get lost, or come in twice, because of what they stand in.
#[test]
fn must_not_break_every_word_comes_in_once_and_in_its_place() {
    let cell = |content: &str| format!("<w:tc>{content}</w:tc>");
    let p = |words: &str| paragraph(&run(words));
    let body = [
        p("w01"),
        control(&p("w02")),
        format!("<w:customXml>{}</w:customXml>", p("w03")),
        format!("<w:ins>{}</w:ins><w:moveTo>{}</w:moveTo>", p("w04"), p("w05")),
        format!("<mc:AlternateContent><mc:Choice Requires='x'>{0}</mc:Choice><mc:Fallback>{1}</mc:Fallback></mc:AlternateContent>", p("never"), p("w06")),
        format!("<x:unknown>{}</x:unknown>", p("w07")),
        format!("<x:unknown>{}</x:unknown>", run("w08")),
        format!(
            "<w:tbl><w:tr>{}{}<w:customXml>{}</w:customXml><x:u>{}</x:u></w:tr>{}<w:customXml><w:tr>{}</w:tr></w:customXml>\
             <x:u>{}</x:u></w:tbl>",
            cell(&p("w09")),
            control(&cell(&p("w10"))),
            cell(&p("w11")),
            p("w12"),
            control(&format!("<w:tr>{}</w:tr>", cell(&p("w13")))),
            cell(&p("w14")),
            p("w15"),
        ),
        paragraph(&[
            run("w16"),
            format!("<w:hyperlink>{}</w:hyperlink>", run("w17")),
            format!("<w:fldSimple w:instr='DATE'>{}</w:fldSimple>", run("w18")),
            field("DATE", &run("w19")),
            control(&run("w20")),
            format!("<w:ins>{}</w:ins><w:moveTo>{}</w:moveTo>", run("w21"), run("w22")),
            format!("<w:smartTag>{}</w:smartTag><w:customXml>{}</w:customXml>", run("w23"), run("w24")),
            format!("<w:dir w:val='ltr'>{}</w:dir><w:bdo>{}</w:bdo>", run("w25"), run("w26")),
            format!("<mc:AlternateContent><mc:Fallback>{}</mc:Fallback></mc:AlternateContent>", run("w27")),
            format!("<x:unknown>{}</x:unknown>", run("w28")),
            "<w:r><mc:AlternateContent><mc:Fallback><w:t>w29</w:t></mc:Fallback></mc:AlternateContent></w:r>".to_owned(),
            "<w:r><x:unknown><w:t>w30</w:t></x:unknown></w:r>".to_owned(),
            format!("<w:r><w:ruby><w:rt>{}</w:rt><w:rubyBase>{}</w:rubyBase></w:ruby></w:r>", run("w32"), run("w31")),
            "<m:oMath><m:r><m:t>w33</m:t></m:r></m:oMath>".to_owned(),
            text_box(&p("w35")),
            "<w:r><w:pict><v:shape><v:textpath string='w36'/></v:shape></w:pict></w:r>".to_owned(),
            run("w34"),
        ].concat()),
        p("w37"),
    ]
    .concat();
    let words = lines_of(&body).join(" ");
    let mut found: Vec<&str> = Vec::new();
    let mut rest = words.as_str();
    while let Some(at) = rest.find('w') {
        found.push(&rest[at..at + 3]);
        rest = &rest[at + 3..];
    }
    let expected: Vec<String> = (1..=37).map(|number| format!("w{number:02}")).collect();
    assert_eq!(found, expected);
    assert!(!words.contains("never"));
}

#[test]
fn a_text_box_follows_the_paragraph_it_belongs_to() {
    let inner = paragraph(&(run("in the box") + &text_box(&paragraph(&run("in its box")))));
    let imported = MadeFile::of_body(
        &[
            paragraph(&run("One")),
            paragraph(
                &[
                    run("Two"),
                    text_box(&(inner + &paragraph(&run("again")))),
                    run(" goes on"),
                ]
                .concat(),
            ),
            paragraph(&run("Three")),
        ]
        .concat(),
    )
    .import();
    assert_eq!(
        lines(&imported),
        ["One", "Two goes on", "in the box", "in its box", "again", "Three"]
    );
    assert_eq!(told(&imported.report), [(Changed, LossKind::TextBox, 2)]);
    assert_eq!(spots(&imported.report, LossKind::TextBox), [2, 3]);
}

#[test]
fn notes_follow_the_text_in_the_order_it_refers_to_them() {
    let note = |kind: &str, id: i64, words: &str| {
        format!(
            "<w:{kind} w:id='{id}'><w:p><w:r><w:{kind}Ref/></w:r>{}</w:p></w:{kind}>",
            run(words)
        )
    };
    let refer = |kind: &str, id: i64| format!("<w:r><w:{kind}Reference w:id='{id}'/></w:r>");
    let body = [
        paragraph(&(run("One") + &refer("footnote", 2) + &refer("endnote", 1))),
        paragraph(&(run("Two") + &refer("footnote", 1) + &refer("footnote", 2))),
        paragraph(&format!("<w:del>{}</w:del>", refer("footnote", 3))),
        paragraph(&(refer("footnote", 9) + &refer("footnote", 4))),
    ]
    .concat();
    let footnotes = [
        note("footnote", 1, " a"),
        note("footnote", 2, "\u{a0} b "),
        note("footnote", 3, "taken out"),
        "<w:footnote w:id='4' w:type='separator'><w:p><w:r><w:t>line</w:t></w:r></w:p></w:footnote>".to_owned(),
        refer("footnote", 4),
    ]
    .concat();
    let imported = MadeFile::of_body(&body)
        .with("footnotes", "footnotes", &footnotes)
        .with("endnotes", "endnotes", &note("endnote", 1, "e"))
        .import();
    assert_eq!(lines(&imported), ["One", "Two", "", "", "b ", "e", "a"]);
    assert_eq!(
        told(&imported.report),
        [
            (Gone, LossKind::SomethingUnknown, 1),
            (Changed, LossKind::TrackedChange, 1),
            (Changed, LossKind::Footnote, 3)
        ],
        "a note that a change took out is gone with it"
    );
}

#[test]
fn a_page_break_ends_a_line_only_among_words() {
    let end = "<w:r><w:br w:type='page'/></w:r>";
    let column = "<w:r><w:br w:type='column'/></w:r>";
    let body = [
        paragraph(&[run("a"), end.to_owned()].concat()),
        paragraph(end),
        paragraph(&[end.to_owned(), run("b")].concat()),
        paragraph(&[run("c"), column.to_owned(), run("d")].concat()),
        paragraph(&[run("e"), "<w:r><w:br/></w:r>".to_owned()].concat()),
        paragraph(&run("f")),
    ]
    .concat();
    assert_eq!(lines_of(&body), ["a", "", "b", "c\nd", "e\n", "f"]);
    assert_eq!(told_of(&body), [(Changed, LossKind::PageLayout, 1)]);
    let plain = paragraph(&(run("e") + "<w:r><w:br w:clear='all'/></w:r>"));
    assert_eq!(told_of(&plain), [], "the end of a line is none of a page");
}

#[test]
fn a_paragraph_that_a_change_joins_with_a_table_ends_before_it() {
    let joined = |words: &str| {
        format!(
            "<w:p><w:pPr><w:rPr><w:del w:id='1'/></w:rPr></w:pPr>{}</w:p>",
            run(words)
        )
    };
    let table = format!(
        "<w:tbl><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc><w:tc><w:p/><w:p/></w:tc></w:tr></w:tbl>",
        joined("in"),
        paragraph(&run("next"))
    );
    let body = joined("a") + &joined("b") + &table + &joined("last");
    assert_eq!(
        lines_of(&body),
        ["ab", "in", "next", "last"],
        "an empty cell has no line"
    );
}

#[test]
fn words_outside_a_paragraph_are_one_of_their_own() {
    let body = [
        paragraph(&run("a")),
        format!("<x:y>{}</x:y>", run("b")),
        paragraph(&(run("c") + &format!("<x:y>{}</x:y>", paragraph(&run("d"))) + &run("e"))),
    ]
    .concat();
    assert_eq!(lines_of(&body), ["a", "b", "c", "d", "e"]);
}

#[test]
fn a_text_without_a_paragraph_is_an_empty_one() {
    let imported = MadeFile::of_body("<w:sectPr><w:cols w:num='2'/></w:sectPr>").import();
    assert_eq!(lines(&imported), [""]);
    assert_eq!(spots(&imported.report, LossKind::PageLayout), [1]);
}

#[test]
fn signs_read_as_what_they_show_or_as_something_missing() {
    let symbol = |font: &str, code: &str| format!("<w:r><w:sym w:font='{font}' w:char='{code}'/></w:r>");
    let font = |name: &str| format!("<w:rFonts w:ascii='{name}'/>");
    let body = [
        paragraph(&[run("5 "), symbol("Symbol", "F06D"), run("m")].concat()),
        paragraph(
            &[
                symbol("Wingdings", "F04A"),
                symbol("Arial", "20AC"),
                symbol("Wingdings", "F021"),
            ]
            .concat(),
        ),
        paragraph(&symbol("Wingdings", "no number")),
        paragraph(&symbol("Webdings", "41")),
        paragraph(&look_run(&font("Wingdings"), "J K")),
        paragraph(&look_run(&font("Arial"), "\u{f04a}")),
        paragraph(&look_run("<w:b/>", "\u{f04a}")),
        paragraph(&run("\u{f04a}")),
    ]
    .concat();
    assert_eq!(
        lines_of(&body),
        [
            "5 μm",
            "☺€\u{fffd}",
            "\u{fffd}",
            "\u{fffd}",
            "☺ \u{fffd}",
            "\u{f04a}",
            "\u{fffd}",
            "\u{f04a}"
        ]
    );
    let imported = MadeFile::of_body(&body).import();
    let symbols = imported
        .report
        .losses()
        .find(|loss| loss.kind() == LossKind::Symbol)
        .unwrap();
    assert_eq!((symbols.count().get(), symbols.effect()), (5, Changed));
    assert_eq!(symbols.details().collect::<Vec<_>>(), ["Webdings", "Wingdings"]);
}

#[test]
fn a_symbol_is_a_sign_by_its_number_or_by_its_font() {
    let symbol = |code: &str| format!("<w:r><w:sym w:font='Arial' w:char='{code}'/></w:r>");
    let body = paragraph(&[symbol("0041"), symbol("F04A"), symbol("none")].concat());
    assert_eq!(lines_of(&body), ["A\u{fffd}\u{fffd}"]);
    assert_eq!(told_of(&body), [(Changed, LossKind::Symbol, 2)]);
}

#[test]
fn a_text_box_in_something_unknown_follows_its_paragraph_too() {
    let inside = format!("<w:txbxContent>{}</w:txbxContent>", paragraph(&run("box")));
    let body = paragraph(&(run("a") + &format!("<x:y>{inside}</x:y>") + &run("b")));
    assert_eq!(lines_of(&body), ["ab", "box"]);
    assert_eq!(
        told_of(&body),
        [
            (Changed, LossKind::TextBox, 1),
            (Changed, LossKind::SomethingUnknown, 1)
        ]
    );
}

#[test]
fn a_box_to_tick_comes_in_ticked_or_not() {
    let tick = |state: &str| {
        let form = format!("<w:ffData><w:name w:val='Yes'/><w:checkBox>{state}</w:checkBox></w:ffData>");
        paragraph(&format!(
            "<w:r><w:fldChar w:fldCharType='begin'>{form}</w:fldChar></w:r><w:r><w:instrText>FORMCHECKBOX</w:instrText></w:r>\
             <w:r><w:fldChar w:fldCharType='end'/></w:r>{}",
            run(" yes")
        ))
    };
    let body = tick("<w:checked/>") + &tick("<w:default w:val='0'/>");
    assert_eq!(lines_of(&body), ["☒ yes", "☐ yes"]);
    assert_eq!(told_of(&body), [(Changed, LossKind::FormField, 2)]);
}
