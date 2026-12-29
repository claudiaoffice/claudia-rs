//! Every word comes in once and in its place, whatever is around it.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use claudia_composes_office::{OdtFormat, read_text};
use claudia_office::LossEffect::Changed;
use claudia_office::{LossKind, ReadError};
use claudia_office_package::{ReadLimits, StopSignal};

use crate::made_file::{MadeFile, frame, lines_of, note, p, row, span, style, styled, table, text_box, told_of};
use crate::{lines, spots};

/// Must not break: E18.10. The key risk of the mapping: a word is lost, comes in twice, or somewhere else.
#[test]
fn must_not_break_every_word_comes_in_once_and_in_its_place() {
    let inner = table(&row(&[&p("5"), &(p("6") + &p("7"))]));
    let text = [
        p(&format!("1<x:y>2{}</x:y>3", span("T", "<text:meta>-</text:meta>"))),
        format!("<x:y>{}<x:z>{}</x:z></x:y>", p("4"), inner),
        format!(
            "<text:list><text:list-header>{}</text:list-header><text:list-item>{}</text:list-item></text:list>",
            p("8"),
            p("9")
        ),
        p(&format!(
            "10{}",
            note("endnote", &(p("n1") + &p(&format!("n2{}", note("footnote", &p("n3"))))))
        )),
        p(&format!(
            "11{}12",
            text_box(&(p("b1") + &text_box(&p("b2")) + &p("b3")))
        )),
        "<text:p>13<text:ruby><text:ruby-base>14</text:ruby-base></text:ruby></text:p>".to_owned(),
        p(&frame(&format!("<x:y>{}</x:y>", p("15")))),
    ];
    assert_eq!(
        lines_of(&text.concat()),
        [
            "12-3", "4", "5", "6", "7", "8", "9", "10", "1112", "b1", "b3", "b2", "1314", "15", "n1", "n2", "n3"
        ]
    );
}

#[test]
fn an_empty_paragraph_stays_and_an_empty_cell_leaves_no_line() {
    let cells = row(&["<text:p/>", &p("a"), "", &(p("") + &p("b"))]);
    let text = [
        "<text:p/>".to_owned(),
        table(&cells),
        "<text:p/>".to_owned(),
        "<text:p/>".to_owned(),
    ]
    .concat();
    assert_eq!(lines_of(&text), ["", "a", "", "b", "", ""]);
    assert_eq!(lines_of(""), [""], "a text without a paragraph has an empty one");
}

/// Must not break: E18.10. The key risk of what claudia does not know: it stands where nobody looks for it, and its words are lost
/// without a word.
#[test]
fn must_not_break_words_in_something_unknown_come_in_wherever_it_stands() {
    let unknown = "<x:y>Q</x:y>";
    let mark = "vnd.oasis.opendocument.field";
    let in_line = [
        format!("<text:s>{unknown}</text:s>"),
        format!("<text:line-break>{unknown}</text:line-break>"),
        format!("<text:soft-page-break>{unknown}</text:soft-page-break>"),
        format!("<text:span>{unknown}</text:span>"),
        format!("<text:meta>{unknown}</text:meta>"),
        format!("<text:meta-field>{unknown}</text:meta-field>"),
        format!("<text:a>{unknown}</text:a>"),
        format!("<text:change>{unknown}</text:change>"),
        format!("<text:change-start>{unknown}</text:change-start>"),
        format!("<text:change-end>{unknown}</text:change-end>"),
        format!("<text:bookmark>{unknown}</text:bookmark>"),
        format!("<text:date>{unknown}</text:date>"),
        format!("<text:text-input>{unknown}</text:text-input>"),
        format!("<text:drop-down>{unknown}</text:drop-down>"),
        format!("<text:hidden-text>{unknown}</text:hidden-text>"),
        format!("<text:hidden-paragraph>{unknown}</text:hidden-paragraph>"),
        format!("<text:script>{unknown}</text:script>"),
        format!("<text:ruby>{unknown}</text:ruby>"),
        format!("<text:ruby><text:ruby-text>{unknown}</text:ruby-text></text:ruby>"),
        format!("<text:note>{unknown}</text:note>"),
        format!("<text:note><text:note-citation>{unknown}</text:note-citation></text:note>"),
        format!("<text:note><text:note-body>{unknown}</text:note-body></text:note>"),
        format!("<loext:content-control>{unknown}</loext:content-control>"),
        format!("<field:fieldmark field:type='{mark}.FORMTEXT'>{unknown}</field:fieldmark>"),
        format!(
            "<field:fieldmark-start field:type='{mark}.FORMTEXT'>{unknown}</field:fieldmark-start><field:fieldmark-end/>"
        ),
        format!(
            "<field:fieldmark-start field:type='{mark}.FORMTEXT'/><field:fieldmark-separator>{unknown}</field:fieldmark-separator>"
        ),
        format!("<field:fieldmark-end>{unknown}</field:fieldmark-end>"),
        format!("<draw:g>{unknown}</draw:g>"),
        format!("<draw:a>{unknown}</draw:a>"),
        format!("<draw:rect>{unknown}</draw:rect>"),
        format!("<draw:control>{unknown}</draw:control>"),
        frame(unknown),
        frame(&format!("<draw:text-box>{unknown}</draw:text-box>")),
    ];
    let cell =
        |inside: &str| format!("<table:table-row><table:table-cell>{inside}</table:table-cell></table:table-row>");
    let between = [
        unknown.to_owned(),
        format!("<text:p>{unknown}</text:p>"),
        format!("<text:list>{unknown}</text:list>"),
        format!("<text:list><text:list-item>{unknown}</text:list-item></text:list>"),
        format!("<text:numbered-paragraph>{unknown}</text:numbered-paragraph>"),
        format!("<text:section>{unknown}</text:section>"),
        format!("<text:section><text:section-source>{unknown}</text:section-source></text:section>"),
        format!("<text:table-of-content>{unknown}</text:table-of-content>"),
        format!("<text:table-of-content><text:index-body>{unknown}</text:index-body></text:table-of-content>"),
        format!("<text:change>{unknown}</text:change>"),
        format!("<text:change-start>{unknown}</text:change-start>"),
        format!("<text:change-end>{unknown}</text:change-end>"),
        format!("<text:soft-page-break>{unknown}</text:soft-page-break>"),
        format!("<text:tracked-changes>{unknown}</text:tracked-changes>"),
        table(unknown),
        table(&format!("<table:table-column>{unknown}</table:table-column>")),
        table(&format!("<table:table-row>{unknown}</table:table-row>")),
        table(&format!("<table:table-rows>{unknown}</table:table-rows>")),
        table(&format!("<text:soft-page-break>{unknown}</text:soft-page-break>")),
        table(&cell(unknown)),
        table(&cell(unknown).replace("table-cell", "covered-table-cell")),
    ];
    let in_line = in_line.iter().map(|thing| p(&format!("a{thing}b")));
    for text in in_line.chain(between) {
        let words = lines_of(&text).concat();
        assert_eq!(words.matches('Q').count(), 1, "{words}: {text}");
        let told = told_of(&text);
        assert!(
            told.contains(&(Changed, LossKind::SomethingUnknown, 1)),
            "{told:?}: {text}"
        );
    }
}

/// The number of a note does not come in, nor the blank after it that Word's files have. A sign of the writer's own does.
#[test]
fn a_note_begins_with_its_own_sign_or_its_words() {
    let numbered = p(&format!(
        "a{}",
        note("footnote", &p("<text:s/> <text:tab/>words  here"))
    ));
    assert_eq!(lines_of(&numbered), ["a", "words here"]);
    let later = p(&note("footnote", &p("words<text:span> here</text:span>")));
    assert_eq!(
        lines_of(&later),
        ["", "words here"],
        "only the first blanks follow the number"
    );
    let signed = |label: &str| {
        let note = note("footnote", &(p("words") + &p("more")));
        let note = note.replace(
            "<text:note-citation>1",
            &format!("<text:note-citation text:label='{label}'>1"),
        );
        p(&format!("a{note} b"))
    };
    assert_eq!(lines_of(&signed("*")), ["a* b", "*words", "more"]);
    // Which font the sign has is not known, so it cannot be read.
    assert_eq!(lines_of(&signed("\u{f0a7}")), ["a\u{fffd} b", "\u{fffd}words", "more"]);
    let footnote = (Changed, LossKind::Footnote, 1);
    assert_eq!(told_of(&signed("*")), [footnote]);
    assert_eq!(told_of(&signed("\u{f0a7}")), [(Changed, LossKind::Symbol, 2), footnote]);
}

#[test]
fn notes_follow_the_text_in_the_order_it_refers_to_them() {
    let text = p(&format!(
        "a{}{}",
        text_box(&p(&note("footnote", &p("1")))),
        note("endnote", &p("2"))
    )) + &p(&note("footnote", &p("3")));
    let imported = MadeFile::of_text(&text).import();
    assert_eq!(lines(&imported), ["a", "", "1", "2", "3"]);
    assert_eq!(spots(&imported.report, LossKind::Footnote), [1, 2]);
}

#[test]
fn the_signs_of_a_font_read_as_what_they_show() {
    let font = |name: &str| format!("<style:text-properties style:font-name='{name}'/>");
    let automatic = style("text", "W", "", &font("Signs1"))
        + &style("text", "A", "", &font("Arial"))
        + &style("paragraph", "S", "", &font("Symbol"));
    let faces = "<office:font-face-decls><style:font-face style:name='Signs1' svg:font-family='Wingdings'/></office:font-face-decls>";
    let file = |text: &str| MadeFile::of_text(text).automatic(&automatic).before(faces);
    assert_eq!(file(&p(&format!("J{}J", span("W", "J\u{f04a}")))).lines(), ["J☺☺J"]);
    assert_eq!(
        file(&styled(
            "S",
            &format!("m {} {}", span("A", "m"), span("W", &span("T", "J")))
        ))
        .lines(),
        ["μ m ☺"]
    );
    // Somebody typed this character: no style gives it a font of signs.
    assert_eq!(file(&p(&span("A", "\u{f04a}"))).lines(), ["\u{f04a}"]);
    let unknown = file(&p(&span("W", "K"))).import();
    assert_eq!(lines(&unknown), ["\u{fffd}"]);
    let details: Vec<_> = unknown
        .report
        .losses()
        .flat_map(claudia_office::Loss::details)
        .collect();
    assert_eq!(details, ["Wingdings"]);
}

#[test]
fn hidden_words_come_in_and_the_innermost_that_says_something_counts() {
    let hides = |shown: &str| format!("<style:text-properties text:display='{shown}'/>");
    let automatic = style("text", "H", "", &hides("none"))
        + &style("text", "V", "", &hides("true"))
        + &style("paragraph", "P", "", &hides("none"));
    let hidden = |text: &str| {
        let told = MadeFile::of_text(text).automatic(&automatic).told();
        let of_kind = told.iter().find(|(_, kind, _)| *kind == LossKind::HiddenText);
        of_kind.map_or(0, |(_, _, count)| *count)
    };
    assert_eq!(
        hidden(&p(&format!("a{}{}b{}", span("H", "c"), span("H", "d"), span("H", "e")))),
        2
    );
    assert_eq!(hidden(&styled("P", &span("V", "a"))), 0);
    assert_eq!(hidden(&styled("P", &span("V", &span("H", "a")))), 1);
    assert_eq!(hidden(&(styled("P", "a") + &p("b"))), 1);
    let section = |inside: &str| format!("<text:section text:display='none'>{inside}</text:section>");
    assert_eq!(
        hidden(&section(&p(&span("V", "a")))),
        1,
        "nobody sees what is in a hidden section"
    );
    assert_eq!(hidden(&section(&p(&text_box(&p("a"))))), 1);
    assert_eq!(hidden(&(section(&p("a")) + &p("b") + &section(&p("c")))), 2);
    let cells = |attributes: &str| {
        table(
            &(row(&[&p("a")]).replace("<table:table-row>", &format!("<table:table-row {attributes}>"))
                + &row(&[&p("b")])),
        )
    };
    assert_eq!(hidden(&cells("table:visibility='collapse'")), 1);
    assert_eq!(hidden(&cells("table:visibility='filter'")), 1);
    assert_eq!(hidden(&cells("table:visibility='visible'")), 0);
    let column = cells("").replace(
        "<table:table-column/>",
        "<table:table-column table:visibility='collapse'/>",
    );
    assert_eq!(hidden(&column), 1);
    let covered = table(
        "<table:table-row><table:covered-table-cell><text:p>c</text:p></table:covered-table-cell></table:table-row>",
    );
    assert_eq!((hidden(&covered), lines_of(&covered)), (1, vec!["c".to_owned()]));
    let rows = format!(
        "<table:table-row-group table:display='false'>{}</table:table-row-group>",
        row(&[&p("a")])
    );
    assert_eq!(hidden(&table(&rows)), 1);
}

/// Must not break: E18.10. The key risk of an untrusted file: a few bytes stand for rows without end.
#[test]
fn must_not_break_rows_that_stand_for_many_come_as_often_and_empty_ones_end_at_once() {
    let many = |rows: &str, cells: &str, words: &str| {
        table(&format!(
            "<table:table-row table:number-rows-repeated='{rows}'><table:table-cell table:number-columns-repeated='{cells}'>{words}\
             </table:table-cell></table:table-row>"
        ))
    };
    assert_eq!(lines_of(&many("2", "2", &p("a"))), ["a"; 4]);
    assert_eq!(lines_of(&many("1", "1", &p("a"))), ["a"]);
    assert_eq!(
        lines_of(&(many("4294967295", "4294967295", "<text:p/>") + &p("a"))),
        ["a"]
    );
    let endless = MadeFile::of_text(&many("4294967295", "4294967295", &p("a"))).bytes();
    assert_eq!(crate::import(&endless), Err(ReadError::TooLarge));
    // Whoever waits can stop it, also where the file itself is read long ago.
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&asked);
    let limits = ReadLimits {
        stop: StopSignal::new(move || counted.fetch_add(1, Ordering::Relaxed) > 1_000),
        ..ReadLimits::default()
    };
    assert_eq!(read_text::<OdtFormat>(&endless, limits), Err(ReadError::Stopped));
    assert_eq!(asked.load(Ordering::Relaxed), 1_002);
}

/// The styles are read long before the headers: whoever waits can stop it there too.
#[test]
fn reading_very_many_headers_can_be_stopped() {
    let margins = "<style:header><text:p>a</text:p></style:header>";
    let page = |number| format!("</style:master-page><style:master-page style:name='P{number}'>{margins}");
    let pages: String = (0..500).map(page).collect();
    let file = MadeFile::of_text(&p("a")).pages(">", &pages).bytes();
    let asked = |stops_after: usize| {
        let asked = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&asked);
        let limits = ReadLimits {
            stop: StopSignal::new(move || counted.fetch_add(1, Ordering::Relaxed) >= stops_after),
            ..ReadLimits::default()
        };
        let read = read_text::<OdtFormat>(&file, limits);
        (read.map(|_| ()), asked.load(Ordering::Relaxed))
    };
    let (read, times) = asked(usize::MAX);
    assert_eq!(read, Ok(()));
    assert!(times >= 500, "asked {times} times");
    assert_eq!(asked(times - 100), (Err(ReadError::Stopped), times - 99));
}

/// Must not break: E18.10. The key risk of an untrusted file: it nests as deep as the limits allow, and the import runs out of
/// stack, which takes every open document down with it.
#[test]
fn must_not_break_the_deepest_file_fits_the_stack_of_a_thread() {
    let boxed = (
        "<text:p><draw:frame><draw:text-box>",
        "</draw:text-box></draw:frame></text:p>",
        3,
    );
    let shapes = [
        ("<text:section>", "</text:section>", 1),
        ("<text:list><text:list-item>", "</text:list-item></text:list>", 2),
        (
            "<table:table><table:table-row><table:table-cell>",
            "</table:table-cell></table:table-row></table:table>",
            3,
        ),
        ("<x:y>", "</x:y>", 1),
        ("<text:p><x:y>", "</x:y></text:p>", 2),
        (
            "<text:p><text:note><text:note-body>",
            "</text:note-body></text:note></text:p>",
            3,
        ),
        ("<text:p><draw:g><draw:rect>", "</draw:rect></draw:g></text:p>", 3),
        boxed,
    ];
    for (begin, end, elements) in shapes {
        // The document, its body, the text and the paragraph are around the words.
        let levels = (128 - 5) / elements;
        let file = MadeFile::of_text(&(begin.repeat(levels) + &p("deep") + &end.repeat(levels))).bytes();
        let reader = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || crate::import(&file).map(|imported| lines(&imported).join("")));
        assert_eq!(reader.unwrap().join().unwrap().as_deref(), Ok("deep"), "{begin}");
    }
    let spans = "<text:span>".repeat(120) + "deep" + &"</text:span>".repeat(120);
    assert_eq!(lines_of(&p(&spans)), ["deep"]);
}

#[test]
fn reading_a_file_twice_gives_the_same() {
    for name in [
        "tracked-changes",
        "content-controls",
        "fields",
        "special-characters",
        "drawings",
    ] {
        assert!(crate::imported(name) == crate::imported(name), "{name}");
    }
}
