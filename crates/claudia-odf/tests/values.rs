//! What the values say, on small pieces of a text made for each test.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

mod reading;

use std::io::Cursor;

use claudia_odf::{
    Block, CheckBoxMark, ControlContent, FieldMark, FormControl, ParagraphItem, Shown, SpaceCount, TextFile,
};
use claudia_office_package::{PackageWriter, ReadLimits, UnreadKind};
use reading::Read;

const DECLARED: &str = "xmlns:office='urn:oasis:names:tc:opendocument:xmlns:office:1.0' \
    xmlns:text='urn:oasis:names:tc:opendocument:xmlns:text:1.0' \
    xmlns:table='urn:oasis:names:tc:opendocument:xmlns:table:1.0' \
    xmlns:draw='urn:oasis:names:tc:opendocument:xmlns:drawing:1.0' \
    xmlns:svg='urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0' \
    xmlns:form='urn:oasis:names:tc:opendocument:xmlns:form:1.0' \
    xmlns:field='urn:openoffice:names:experimental:ooo-ms-interop:xmlns:field:1.0' \
    xmlns:loext='urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0' \
    xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:math='http://www.w3.org/1998/Math/MathML' \
    xmlns:ooo='http://openoffice.org/2004/office' xmlns:x='urn:example'";

/// A text file with `inside` as its text.
fn file(inside: &str) -> Vec<u8> {
    let content = format!(
        "<office:document-content {DECLARED}><office:body><office:text>{inside}</office:text></office:body></office:document-content>"
    );
    let mut package = PackageWriter::new(Cursor::new(Vec::new()));
    package.add("content.xml", content.as_bytes()).unwrap();
    package.finish().unwrap().into_inner()
}

fn read(inside: &str) -> Read {
    reading::read(&file(inside)).unwrap_or_else(|error| panic!("{inside}: {error}"))
}

/// The lines of paragraphs that hold each of `inside`.
fn lines(inside: &[&str]) -> Vec<String> {
    let paragraphs: Vec<_> = inside
        .iter()
        .map(|inside| format!("<text:p>{inside}</text:p>"))
        .collect();
    read(&paragraphs.concat()).lines
}

fn blocks(inside: &str) -> Vec<Block> {
    let bytes = file(inside);
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let mut body = file.read_body().unwrap();
    std::iter::from_fn(|| body.next_block().unwrap()).collect()
}

fn item(inside: &str) -> ParagraphItem {
    match blocks(&format!("<text:p>{inside}</text:p>")).remove(0) {
        Block::Paragraph(mut paragraph) => paragraph.items.remove(0),
        other => panic!("{other:?}"),
    }
}

#[test]
fn blanks_are_one_space_across_everything_that_nobody_sees() {
    let written = [
        "a <text:span> b</text:span> ",
        "c <text:bookmark text:name='x'/> d",
        "e<text:span> </text:span><text:span> f</text:span>",
        " <text:span> g</text:span>",
        "h\n\t<text:span>\n i</text:span>",
        "j<text:change text:change-id='x'/> k",
    ];
    assert_eq!(lines(&written), ["a b ", "c d", "e f", "g", "h i", "j k"]);
}

#[test]
fn blanks_count_anew_after_something_that_is_seen() {
    let written = [
        "a <text:tab/> b",
        "a <text:s/> b",
        "a <text:line-break/> b",
        "a <text:page-number>1</text:page-number> b",
        "a <text:note><text:note-body/></text:note> b",
        "a\n<text:tab/>b",
        "a\n<text:s text:c='2'/>",
        "<text:tab/> b",
    ];
    let shown = ["a \t b", "a   b", "a \n b", "a 1 b", "a  b", "a \tb", "a   ", "\t b"];
    assert_eq!(lines(&written), shown);
}

#[test]
fn a_number_of_spaces_that_would_fill_the_memory_is_unread_and_one_space() {
    let ParagraphItem::Spaces(spaces) = item("<text:s text:c='4000000000'/>") else {
        panic!("no spaces")
    };
    assert_eq!(spaces.count(), 1);
    assert_eq!(
        spaces.unread.first().map(|unread| (unread.kind, unread.raw.as_str())),
        Some((UnreadKind::Value, "4000000000"))
    );
    let ParagraphItem::Spaces(spaces) = item("<text:s text:c='65535'/>") else {
        panic!("no spaces")
    };
    assert_eq!(spaces.count(), usize::from(SpaceCount::MOST));
}

fn deleted(name: &str) -> String {
    format!(
        "<text:tracked-changes><text:changed-region xml:id='{name}'><text:deletion/></text:changed-region></text:tracked-changes>"
    )
}

/// Words between two marks of a deletion, which `LibreOffice` takes for deleted too, whatever stands there.
#[test]
fn must_not_break_everything_between_the_marks_of_a_deletion_is_out() {
    let inside = format!(
        "{}<text:p>Kept <text:change-start text:change-id='d'/>gone <text:note><text:note-body><text:p>note</text:p></text:note-body>\
         </text:note><text:date>today</text:date></text:p><table:table><table:table-row><table:table-cell><text:p>cell</text:p>\
         </table:table-cell></table:table-row></table:table><text:p>more</text:p>\
         <text:p>gone<text:change-end text:change-id='d'/> words</text:p>",
        deleted("d")
    );
    let read = read(&inside);
    // The blank after what was taken out is the second one after "Kept".
    assert_eq!(read.lines, ["Kept words"]);
    assert_eq!(read.taken_out, ["gone ", "today", "cell", "more", "gone"]);
    assert_eq!(read.notes, [] as [std::vec::Vec<std::string::String>; 0]);
}

#[test]
fn a_deletion_can_begin_and_end_between_paragraphs() {
    let inside = format!(
        "<text:p>One</text:p>{}<text:change-start text:change-id='d'/><text:p>gone</text:p>\
         <text:change-end text:change-id='d'/><text:p>Two</text:p>",
        deleted("d")
    );
    assert_eq!(read(&inside).lines, ["One", "Two"]);
}

#[test]
fn a_deletion_without_an_end_and_an_insertion_take_nothing_out() {
    let start = "<text:change-start text:change-id='d'/>";
    let end = "<text:change-end text:change-id='d'/>";
    let never_ends = format!("{}<text:p>a{start}b</text:p><text:p>c</text:p>", deleted("d"));
    assert_eq!(read(&never_ends).lines, ["ab", "c"]);
    let ends_before = format!("{}<text:p>a{end}b{start}c</text:p>", deleted("d"));
    assert_eq!(read(&ends_before).lines, ["abc"]);
    let insertion = deleted("d").replace("deletion", "insertion");
    assert_eq!(
        read(&format!("{insertion}<text:p>a{start}b{end}c</text:p>")).lines,
        ["abc"]
    );
    // The name that older programs look for.
    let old = deleted("d").replace("xml:id", "text:id");
    assert_eq!(read(&format!("{old}<text:p>a{start}b{end}c</text:p>")).lines, ["ac"]);
}

#[test]
fn two_deletions_may_overlap() {
    let regions = deleted("d") + &deleted("e");
    let mark = |kind: &str, name: &str| format!("<text:change-{kind} text:change-id='{name}'/>");
    let inside = format!(
        "{regions}<text:p>a{}b{}c{}d{}e</text:p>",
        mark("start", "d"),
        mark("start", "e"),
        mark("end", "d"),
        mark("end", "e")
    );
    let read = read(&inside);
    assert_eq!((read.lines, read.tracked_changes), (vec!["ae".to_owned()], 2));
}

#[test]
fn a_change_says_who_when_and_what_somebody_wrote_about_it() {
    let info = "<office:change-info><dc:creator>Ben</dc:creator><dc:date>2026-12-01</dc:date><text:p>Why?</text:p></office:change-info>";
    let inside = format!(
        "<text:tracked-changes text:track-changes='false'><text:changed-region text:id='1'><text:deletion>{info}<text:p>old</text:p>\
         </text:deletion></text:changed-region></text:tracked-changes>"
    );
    let Some(Block::TrackedChanges(changes)) = blocks(&inside).pop() else {
        panic!("no changes")
    };
    assert_eq!(changes.is_recording, Some(false));
    let deletion = changes.regions[0].deletion.as_ref().unwrap();
    let info = deletion.info.as_ref().unwrap();
    assert_eq!(info.creator.as_ref().unwrap().value.as_deref(), Some("Ben"));
    assert_eq!((info.comments.len(), deletion.deleted.len()), (1, 1));
}

#[test]
fn a_row_with_nothing_but_marks_of_deletions_is_taken_out() {
    let rows = |cells: &str| {
        let table = blocks(&format!(
            "<table:table><table:table-row>{cells}</table:table-row></table:table>"
        ));
        let [Block::Table(table)] = table.as_slice() else {
            panic!("{table:?}")
        };
        let [claudia_odf::TableItem::Row(row)] = table.items.as_slice() else {
            panic!("{table:?}")
        };
        row.is_taken_out()
    };
    let cell = |inside: &str| format!("<table:table-cell>{inside}</table:table-cell>");
    let mark = "<text:p><text:change text:change-id='1'/></text:p>";
    assert!(rows(&(cell(mark) + &cell("<text:p/>"))));
    assert!(rows(&format!(
        "<table:covered-table-cell>{mark}</table:covered-table-cell>"
    )));
    assert!(!rows(&cell("<text:p/>")));
    assert!(!rows(&(cell(mark) + &cell("<text:p>kept</text:p>"))));
    assert!(!rows(&(cell(mark) + &cell("<table:table/>"))));
    assert!(!rows(&(cell(mark) + "<x:cell/>")));
}

#[test]
fn a_field_that_shows_nothing_has_no_words_and_the_others_have() {
    let read = read(
        "<text:p>a<text:variable-set text:display='none'>secret</text:variable-set>\
         <text:variable-get text:display='value'>5</text:variable-get><text:script>alert(1)</text:script>\
         <text:file-name text:display='full'>/home/ana</text:file-name><text:hidden-text text:string-value='secret'/>\
         <text:meta-field>m</text:meta-field><text:number>1.</text:number></text:p>",
    );
    assert_eq!(read.lines, ["a5/home/anam"]);
    assert_eq!(read.hidden, ["secret"]);
}

#[test]
fn a_list_to_choose_from_says_its_entry_once() {
    let entries = "<text:label text:value='S'/><text:label text:value='M' text:current-selected='true'/>";
    let written = [
        &format!("<text:drop-down>{entries}M</text:drop-down>"),
        &format!("<text:drop-down>{entries}</text:drop-down>"),
        "<text:drop-down><text:label text:value='S'/></text:drop-down>",
    ];
    assert_eq!(lines(&written), ["M", "M", ""]);
}

fn mark(kind: &str, parameters: &str) -> FieldMark {
    match item(&format!(
        "<field:fieldmark field:type='{kind}'>{parameters}</field:fieldmark>"
    )) {
        ParagraphItem::FieldMark(mark) => mark,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_field_of_words_forms_says_what_is_chosen() {
    let parameter = |name: &str, value: &str| format!("<field:param field:name='{name}' field:value='{value}'/>");
    let start = "vnd.oasis.opendocument.field.";
    let check = |value: &str| mark(&format!("{start}FORMCHECKBOX"), &parameter("Checkbox_Checked", value)).check_box();
    assert_eq!(check("true"), Some(CheckBoxMark::Checked));
    assert_eq!(check("1"), Some(CheckBoxMark::Checked));
    assert_eq!(check("false"), Some(CheckBoxMark::Unchecked));
    let list = |chosen: &str| {
        let entries = parameter("Dropdown_ListEntry", "red") + &parameter("a.b.Dropdown_ListEntry", "green");
        mark(&format!("{start}FORMDROPDOWN"), &(entries + chosen))
    };
    assert_eq!(list("").chosen_words(), Some("red"));
    assert_eq!(list(&parameter("Dropdown_Selected", "1")).chosen_words(), Some("green"));
    assert_eq!(list(&parameter("Dropdown_Selected", "7")).chosen_words(), None);
    assert_eq!(list(&parameter("Dropdown_Selected", "x")).chosen_words(), None);
    assert_eq!(list("").check_box(), None);
    assert!(list("").is_form_field());
    assert!(!mark(&format!("{start}FORMULA"), "").is_form_field());
    assert_eq!(mark("PAGEREF", "").word_name(), Some("PAGEREF"));
}

#[test]
fn the_code_of_a_field_in_another_is_no_words_and_ends_with_it() {
    let start = "<field:fieldmark-start/>";
    let (separator, end) = ("<field:fieldmark-separator/>", "<field:fieldmark-end/>");
    let nested = format!("a{start}IF {start}REF{separator}x{end} more{separator}so{end}b");
    let without_code =
        format!("{start}<text:span>old</text:span>{end} and {start}CODE<text:span>{separator}</text:span>new{end}");
    let read = read(&format!("<text:p>{nested}</text:p><text:p>{without_code}</text:p>"));
    assert_eq!(read.lines, ["asob", "old and new"]);
    assert_eq!(read.codes, ["IF ", "REF", "x", " more", "CODE"]);
}

#[test]
fn a_control_is_found_by_either_of_its_names_in_any_form() {
    let inside = "<office:forms><form:form><form:button form:id='c1' form:label='Press'/></form:form><form:form><form:form>\
        <form:listbox xml:id='c2'><form:option form:label='S' form:current-selected='true'/></form:listbox></form:form>\
        </form:form></office:forms><text:p/>";
    let Some(Block::Forms(forms)) = blocks(inside).into_iter().next() else {
        panic!("no forms")
    };
    let controls = forms.controls();
    let label = |id: &str| {
        controls
            .get(id)
            .copied()
            .and_then(FormControl::content)
            .and_then(|control| control.label.clone())
    };
    assert_eq!(label("c1").as_deref(), Some("Press"));
    assert!(!controls.contains_key("c3"));
    let list = controls.get("c2").copied().and_then(FormControl::content);
    let chosen = |control: &ControlContent| control.options[0].is_chosen;
    assert_eq!(list.and_then(chosen), Some(true));
}

#[test]
fn a_formula_is_a_line_that_reads_as_its_structure_says() {
    let line = |formula: &str| {
        let formula = formula.replace('<', "<math:").replace("<math:/", "</math:");
        lines(&[&format!("<x:thing><math:math>{formula}</math:math></x:thing>")]).remove(0)
    };
    let sum = "<mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow>";
    let formulas = [
        (format!("<mfrac>{sum}<mn>2</mn></mfrac>"), "(a+b)/2"),
        ("<mfrac><mn>12</mn><mi>x</mi></mfrac>".to_owned(), "12/x"),
        (
            format!("<msqrt>{sum}</msqrt><mroot><mi>x</mi><mn>3</mn></mroot>"),
            "√(a+b)3√x",
        ),
        (
            "<msup><mi>x</mi><mn>10</mn></msup><msub><mi>y</mi><mi>i</mi></msub>".to_owned(),
            "x^10y_i",
        ),
        (
            "<msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup><msup><mi>z</mi></msup>".to_owned(),
            "x_i^2z",
        ),
        (
            format!("<munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow>{sum}</munderover>"),
            "∑_(i=1)^(a+b)",
        ),
        (
            "<munder><mi>m</mi><mi>n</mi></munder><mover><mi>x</mi><mo>~</mo></mover>".to_owned(),
            "m_nx^~",
        ),
        ("<mfenced><mi>a</mi><mi>b</mi></mfenced>".to_owned(), "(a,b)"),
        (
            "<mfenced open='[' close=']' separators=';'><mi>a</mi><mi>b</mi></mfenced>".to_owned(),
            "[a;b]",
        ),
        (
            "<mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>3</mn></mtd></mtr></mtable>"
                .to_owned(),
            "1 2; 3",
        ),
        (
            "<semantics><mtext> two  words </mtext><annotation>source</annotation></semantics>".to_owned(),
            "two words",
        ),
    ];
    for (formula, expected) in formulas {
        assert_eq!(line(&formula), expected, "{formula}");
    }
}

#[test]
fn words_in_something_unknown_are_words_only_where_a_person_would_see_them() {
    let read = read(
        "<x:a>loose<x:b><text:span>span</text:span></x:b></x:a>\
         <text:p>1<x:a> two <x:b>three</x:b></x:a>4<text:span><x:a>5</x:a></text:span></text:p>\
         <ooo:thing>no words<text:p>but these</text:p></ooo:thing><loext:thing>none</loext:thing>\
         <table:content-validations><table:content-validation><text:p>none</text:p></table:content-validation></table:content-validations>\
         <table:tracked-changes><table:cell-content-change><text:p>none</text:p></table:cell-content-change></table:tracked-changes>\
         <x:a><text:tracked-changes><text:p>none</text:p></text:tracked-changes><dc:creator>none</dc:creator><svg:desc>none</svg:desc></x:a>\
         <x:a><office:binary-data>bm9uZQ==</office:binary-data> </x:a><x:a><draw:rect><text:p>box</text:p></draw:rect></x:a>",
    );
    assert_eq!(read.lines, ["loosespan1 two three45", "but these"]);
    assert_eq!(read.boxes, [["box"]]);
}

#[test]
fn an_unknown_thing_in_a_note_or_a_box_does_not_stand_in_the_line_around_it() {
    let note = "<text:p>a<text:note><text:note-body><ooo:thing>none</ooo:thing><text:p>b</text:p></text:note-body></text:note></text:p>";
    assert_eq!(read(note).notes, [["b"]]);
    let shape = "<text:p>a<draw:frame><draw:image-map>none</draw:image-map></draw:frame></text:p>";
    assert_eq!(read(shape).lines, ["a"]);
}

/// How an index is made has its title once more.
#[test]
fn the_words_of_an_index_come_once() {
    let index = "<text:alphabetical-index><text:alphabetical-index-source><text:index-title-template>Index</text:index-title-template>\
        </text:alphabetical-index-source><text:index-body><text:index-title><text:p>Index</text:p></text:index-title></text:index-body>\
        </text:alphabetical-index>";
    assert_eq!(read(index).lines, ["Index"]);
}

#[test]
fn a_text_nested_as_deep_as_the_limit_fits_the_stack_of_a_thread() {
    // Around these are five elements, and the innermost has a paragraph.
    let nested = |around: &str, times: usize, inside: &str| {
        let (start, end) = around.split_once('|').unwrap();
        start.repeat(times) + inside + &end.repeat(times)
    };
    let table = "<table:table><table:table-row><table:table-cell>|</table:table-cell></table:table-row></table:table>";
    let deep = [
        nested(
            "<text:list><text:list-item>|</text:list-item></text:list>",
            60,
            "<text:p>deep</text:p>",
        ),
        format!("<text:p>{}</text:p>", nested("<text:span>|</text:span>", 120, "deep")),
        nested(table, 40, "<text:p>deep</text:p>"),
        format!(
            "<text:p>{}</text:p>",
            nested(
                "<text:note><text:note-body><text:p>|</text:p></text:note-body></text:note>",
                40,
                "deep"
            )
        ),
        nested("<x:a>|</x:a>", 120, "<text:p>deep</text:p>"),
        format!(
            "<text:p>{}</text:p>",
            nested(
                "<draw:frame><draw:text-box><text:p>|</text:p></draw:text-box></draw:frame>",
                40,
                "deep"
            )
        ),
    ];
    for inside in deep {
        let bytes = file(&inside);
        let read = std::thread::scope(|scope| {
            let reader = std::thread::Builder::new().stack_size(2 << 20);
            reader
                .spawn_scoped(scope, || reading::read(&bytes))
                .unwrap()
                .join()
                .unwrap()
        });
        assert!(format!("{:?}", read.unwrap()).contains("deep"));
    }
}

#[test]
fn what_a_field_hides_is_taken_out_with_the_words_around_it() {
    let hidden = "<text:variable-set text:display='none'>secret</text:variable-set>";
    let mark = |kind: &str| format!("<text:change-{kind} text:change-id='d'/>");
    let read = read(&format!(
        "{}<text:p>a{}{hidden}{}b</text:p>",
        deleted("d"),
        mark("start"),
        mark("end")
    ));
    assert_eq!((read.lines, read.hidden), (vec!["ab".to_owned()], Vec::<String>::new()));
    assert_eq!(read.taken_out, ["secret"]);
}

#[test]
fn a_field_in_words_with_others_above_them_keeps_its_code_apart() {
    let (start, separator, end) = (
        "<field:fieldmark-start/>",
        "<field:fieldmark-separator/>",
        "<field:fieldmark-end/>",
    );
    let ruby = format!("<text:ruby><text:ruby-base>{start}old{end}</text:ruby-base></text:ruby>");
    assert_eq!(lines(&[&format!("{ruby}{start}CODE{separator}new{end}")]), ["oldnew"]);
}

/// Also of something that an office program added and that this library does not know yet.
#[test]
fn an_unknown_thing_in_a_line_has_words_whoever_made_it() {
    let new = "<loext:new>new</loext:new>";
    let control = format!("<loext:content-control>{new}</loext:content-control>");
    let written = [
        &format!("a {new}"),
        &format!("a <text:span>{new}</text:span>"),
        &format!("a <text:a><text:span>{control}</text:span></text:a>"),
        "a<loext:new> </loext:new>b",
    ];
    assert_eq!(lines(&written), ["a new", "a new", "a new", "a b"]);
    assert_eq!(read(&format!("<text:h>a {new}</text:h>")).lines, ["a new"]);
    assert_eq!(read(&format!("<text:p>a</text:p>{new}")).lines, ["a"]);
}

#[test]
fn a_formula_is_not_read_once_more_in_another_form() {
    let twice = "<math:mi>x</math:mi><math:annotation-xml><math:mi>x</math:mi></math:annotation-xml>";
    assert_eq!(
        lines(&[&format!(
            "<x:a><math:math><math:semantics>{twice}</math:semantics></math:math></x:a>"
        )]),
        ["x"]
    );
}

#[test]
fn a_text_within_another_knows_of_deletions_too() {
    let mark = |kind: &str| format!("<text:change-{kind} text:change-id='d'/>");
    let comment = |inside: &str| format!("<office:annotation><text:p>{inside}</text:p></office:annotation>");
    // All of the comment is taken out, with the words around it.
    let all = format!(
        "{}<text:p>a{}{}{}b</text:p>",
        deleted("d"),
        mark("start"),
        comment("gone"),
        mark("end")
    );
    let around = read(&all);
    assert_eq!(
        (around.lines, around.taken_out),
        (vec!["ab".to_owned()], vec!["gone".to_owned()])
    );
    // A part of it is.
    let inside = comment(&format!("c{}gone{}d", mark("start"), mark("end")));
    let part = read(&format!("{}<text:p>a{inside}</text:p>", deleted("d")));
    assert_eq!(
        (part.lines, part.comments),
        (vec!["a".to_owned()], vec![vec!["cd".to_owned()]])
    );
}

#[test]
fn a_field_without_words_does_not_part_the_blanks_around_it() {
    let nothing_chosen = "<text:drop-down><text:label text:value='' text:current-selected='true'/></text:drop-down>";
    assert_eq!(lines(&[&format!("a {nothing_chosen} b")]), ["a b"]);
}

#[test]
fn a_field_has_its_code_wherever_the_marks_stand() {
    let (start, separator, end) = (
        "<field:fieldmark-start/>",
        "<field:fieldmark-separator/>",
        "<field:fieldmark-end/>",
    );
    let field = format!("{start}CODE{separator}new{end}");
    let written = [
        &format!("<text:a>{field}</text:a>"),
        &format!("<loext:content-control>{field}</loext:content-control>"),
        &format!("<text:meta>{field}</text:meta>"),
    ];
    assert_eq!(lines(&written.map(String::as_str)), ["new", "new", "new"]);
}

/// Whoever reads a text adds words that are no item: a tick in a box, words that a field hides.
#[test]
fn must_not_break_words_that_are_no_item_are_taken_out_too_and_blanks_after_them_count() {
    let text = [
        deleted("d"),
        "<text:p><text:change-start text:change-id='d'/>a<text:change-end text:change-id='d'/> b</text:p>".to_owned(),
    ]
    .concat();
    let bytes = file(&text);
    let file = TextFile::open(&bytes, ReadLimits::default()).unwrap();
    let mut body = file.read_body().unwrap();
    let mut words = body.shown_words();
    let mut shown = Vec::new();
    while let Some(block) = body.next_block().unwrap() {
        let Block::Paragraph(paragraph) = block else { continue };
        words.begin_paragraph(&paragraph);
        for item in &paragraph.items {
            shown.push(match words.of(item) {
                Shown::Words(words) => format!("+{words}"),
                Shown::TakenOut(words) => format!("-{words}"),
                _ => String::new(),
            });
            shown.push(format!("{:?}", words.of_other_words("x")));
        }
    }
    let taken_out = "TakenOut(\"x\")";
    let seen = "Words(\"x\")";
    assert_eq!(shown, ["", taken_out, "-a", taken_out, "", seen, "+ b", seen]);
    assert_eq!(words.of_other_words(""), Shown::NoWords);
}

#[test]
fn a_field_says_whether_it_asks_or_does_something_and_what_words_code_was() {
    let field = |inside: &str| match item(inside) {
        ParagraphItem::Field(field) => (field.asks_for_words(), field.does_something()),
        other => panic!("{other:?}"),
    };
    for name in ["variable-input", "user-field-input"] {
        assert_eq!(field(&format!("<text:{name}/>")), (true, false), "{name}");
    }
    for name in [
        "variable-set",
        "page-variable-set",
        "database-next",
        "database-row-select",
    ] {
        assert_eq!(field(&format!("<text:{name}/>")), (false, true), "{name}");
    }
    assert_eq!(field("<text:date/>"), (false, false));
    let code = "<field:param field:name='vnd.oasis.opendocument.field.code' field:value='ADDIN x'/>";
    assert_eq!(mark("UNHANDLED", code).code(), Some("ADDIN x"));
    assert_eq!(mark("UNHANDLED", "").code(), None);
}

#[test]
fn a_field_hides_its_paragraph_wherever_it_stands_in_it() {
    let is_hidden = |inside: &str| match blocks(&format!("<text:p>a{inside}</text:p>")).remove(0) {
        Block::Paragraph(paragraph) => paragraph.is_hidden_by_a_field(),
        other => panic!("{other:?}"),
    };
    let field = |is_hidden: bool| format!("<text:hidden-paragraph text:is-hidden='{is_hidden}'/>");
    assert!(!is_hidden(""));
    assert!(!is_hidden(&field(false)));
    assert!(is_hidden(&field(true)));
    for around in [
        "text:span",
        "text:meta",
        "text:meta-field",
        "text:a",
        "loext:content-control",
    ] {
        assert!(is_hidden(&format!("<{around}>{}</{around}>", field(true))), "{around}");
    }
}
