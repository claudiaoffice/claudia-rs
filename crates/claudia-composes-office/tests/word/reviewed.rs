//! What a review of the import found.

use claudia_office::LossEffect::{Changed, Gone};
use claudia_office::LossKind;

use crate::made_file::{MadeFile, drawing, field, look_run, paragraph, run};
use crate::{lines, told};

fn lines_of(body: &str) -> Vec<String> {
    let imported = MadeFile::of_body(body).import();
    lines(&imported).into_iter().map(str::to_owned).collect()
}

/// A paragraph whose mark a tracked change took out.
fn joined(items: &str) -> String {
    format!("<w:p><w:pPr><w:rPr><w:del w:id='1'/></w:rPr></w:pPr>{items}</w:p>")
}

const TABLE: &str = "<w:tbl><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>";

#[test]
fn a_paragraph_that_a_change_took_out_whole_leaves_no_line() {
    let deleted = joined("<w:del w:id='2'><w:r><w:delText>old</w:delText></w:r></w:del>");
    assert_eq!(lines_of(&(deleted.clone() + TABLE)), ["cell"]);
    assert_eq!(lines_of(&(paragraph(&run("a")) + &deleted)), ["a"]);
    let around = paragraph(&(run("a") + &format!("<x:y>{}</x:y>", paragraph(&run("b")))));
    assert_eq!(
        lines_of(&around),
        ["a", "b"],
        "nothing follows in the paragraph around it"
    );
}

#[test]
fn a_bookmark_between_joined_paragraphs_does_not_part_them() {
    let body = joined(&run("First half,")) + "<w:bookmarkEnd w:id='1'/>" + &paragraph(&run(" second half."));
    assert_eq!(lines_of(&body), ["First half, second half."]);
    let words_between = joined(&run("a")) + &format!("<x:y>{}</x:y>", run("b")) + &paragraph(&run("c"));
    assert_eq!(lines_of(&words_between), ["ab", "c"]);
}

#[test]
fn a_note_may_refer_to_another_note() {
    let footnote = format!("<w:footnote w:id='1'>{}</w:footnote>", paragraph(&run("foot")));
    let refer = "<w:r><w:footnoteReference w:id='1'/></w:r>";
    let endnote = format!("<w:endnote w:id='1'>{}</w:endnote>", paragraph(&(run("end") + refer)));
    let imported = MadeFile::of_body(&paragraph("<w:r><w:endnoteReference w:id='1'/></w:r>"))
        .with("footnotes", "footnotes", &footnote)
        .with("endnotes", "endnotes", &endnote)
        .import();
    assert_eq!(lines(&imported), ["", "end", "foot"]);
    assert_eq!(told(&imported.report), [(Changed, LossKind::Footnote, 2)]);
}

#[test]
fn a_symbol_that_a_field_only_works_with_is_not_shown() {
    let symbol = "<w:r><w:sym w:font='Wingdings' w:char='F04A'/></w:r>";
    let code = |inside: &str| {
        format!(
            "<w:r><w:fldChar w:fldCharType='begin'/></w:r><w:r><w:instrText>IF</w:instrText></w:r>{inside}\
             <w:r><w:fldChar w:fldCharType='separate'/></w:r>{}<w:r><w:fldChar w:fldCharType='end'/></w:r>",
            run("yes")
        )
    };
    assert_eq!(lines_of(&paragraph(&code(&field("DOCPROPERTY a", symbol)))), ["yes"]);
}

/// Letter templates say with such a field what is to be written there. The words are in its code.
#[test]
fn a_place_to_click_and_write_keeps_its_words() {
    let place = |code: &str| {
        format!(
            "<w:r><w:fldChar w:fldCharType='begin'/></w:r><w:r><w:instrText xml:space='preserve'>{code}</w:instrText></w:r>\
             <w:r><w:fldChar w:fldCharType='end'/></w:r>"
        )
    };
    let body = paragraph(&(run("Dear ") + &place(" MACROBUTTON  NoMacro [Click here, and write] ") + &run(",")));
    assert_eq!(lines_of(&body), ["Dear [Click here, and write],"]);
    let imported = MadeFile::of_body(&body).import();
    assert_eq!(told(&imported.report), [(Changed, LossKind::FormField, 1)]);
    assert_eq!(lines_of(&paragraph(&place("MACROBUTTON NoMacro"))), [""]);
    assert_eq!(lines_of(&paragraph(&place("gotobutton page2 there"))), ["there"]);
}

#[test]
fn blanks_in_a_font_of_signs_stay_blanks() {
    let body = paragraph(&look_run("<w:rFonts w:ascii='Wingdings'/>", "J\u{a0}\u{ad}J"));
    assert_eq!(lines_of(&body), ["☺\u{a0}\u{ad}☺"]);
}

#[test]
fn a_box_without_words_leaves_no_line() {
    let boxed =
        |content: &str| format!("<wps:wsp><wps:txbx><w:txbxContent>{content}</w:txbxContent></wps:txbx></wps:wsp>");
    let logo = boxed(&paragraph(&drawing("<pic:pic/>")));
    let body = paragraph(&(run("a") + &drawing(&logo))) + &paragraph(&run("b"));
    let imported = MadeFile::of_body(&body).import();
    assert_eq!(lines(&imported), ["a", "b"]);
    assert_eq!(
        told(&imported.report),
        [(Gone, LossKind::Picture, 1), (Gone, LossKind::Drawing, 1)],
        "the picture, and the frame around it"
    );
    let beside = format!(
        "<x:g>{}{}{}</x:g>",
        boxed("<w:p/>"),
        boxed(&paragraph(&run("words"))),
        boxed("<w:p/>")
    );
    assert_eq!(lines_of(&paragraph(&drawing(&beside))), ["", "words"]);
}

#[test]
fn a_shape_beside_a_picture_is_told_of() {
    let body = paragraph(&drawing("<x:canvas><a:pic/><a:sp/></x:canvas>"));
    let told = told(&MadeFile::of_body(&body).import().report);
    assert_eq!(told, [(Gone, LossKind::Picture, 1), (Gone, LossKind::Drawing, 1)]);
}

#[test]
fn changes_without_a_date_each_count() {
    let change = format!("<w:ins w:id='1'>{}</w:ins>", run("a"));
    let told = told(&MadeFile::of_body(&paragraph(&change.repeat(3))).import().report);
    assert_eq!(told, [(Changed, LossKind::TrackedChange, 3)]);
}

/// Must not break: E18.10. The key risk of an untrusted file: it nests as deep as the limits allow, and the import runs out of
/// stack, which takes every open document down with it.
#[test]
fn must_not_break_the_deepest_file_fits_the_stack_of_a_thread() {
    let nested = |begin: &str, end: &str, levels: usize| {
        let inner = paragraph(&run("deep"));
        MadeFile::of_body(&(begin.repeat(levels) + &inner + &end.repeat(levels))).bytes()
    };
    // Each level has as many elements as its beginning; the document, its body, the paragraph, the run and the words are 5.
    let shapes = [
        ("<w:tbl><w:tr><w:tc>", "</w:tc></w:tr></w:tbl>", 3),
        ("<w:sdt><w:sdtContent>", "</w:sdtContent></w:sdt>", 2),
        ("<w:ins>", "</w:ins>", 1),
        ("<x:y>", "</x:y>", 1),
        ("<w:p><x:y>", "</x:y></w:p>", 2),
        (
            "<w:p><w:r><w:pict><w:txbxContent>",
            "</w:txbxContent></w:pict></w:r></w:p>",
            4,
        ),
        (
            "<w:p><w:r><mc:AlternateContent><mc:Fallback><x:y>",
            "</x:y></mc:Fallback></mc:AlternateContent></w:r></w:p>",
            5,
        ),
    ];
    for (begin, end, elements) in shapes {
        let file = nested(begin, end, (128 - 5) / elements);
        let reader = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || crate::import(&file).map(|imported| lines(&imported).join("")));
        assert_eq!(reader.unwrap().join().unwrap().as_deref(), Ok("deep"), "{begin}");
    }
}
