use claudia_office_package::{ReadLimits, XmlReader};

use super::*;
use crate::{Run, W};

/// The items of a run with this in it.
fn items(inside: &str) -> Vec<RunItem> {
    let xml = format!("<w:r xmlns:w='http://schemas.openxmlformats.org/wordprocessingml/2006/main'>{inside}</w:r>");
    let run: Run = XmlReader::from_bytes(xml.as_bytes(), "a.xml", &ReadLimits::default())
        .read_root(&W, "r")
        .unwrap();
    run.items
}

/// What is shown, and what fields use, one after the other.
fn read_with(mut words: ShownWords, inside: &str) -> (Vec<String>, Vec<String>, usize) {
    let (mut shown, mut used) = (Vec::new(), Vec::new());
    for item in items(inside) {
        match words.of(&item) {
            Shown::Words(words) => shown.push(words.into_owned()),
            Shown::UsedByField(words) => used.push(words.into_owned()),
            Shown::NoWords => {}
        }
    }
    (shown, used, words.open_fields())
}

fn shown(inside: &str) -> Vec<String> {
    let (shown, used, open) = read_with(ShownWords::default(), inside);
    assert_eq!((used, open), (Vec::new(), 0));
    shown
}

const BEGIN: &str = "<w:fldChar w:fldCharType='begin'/>";
const SEPARATE: &str = "<w:fldChar w:fldCharType='separate'/>";
const END: &str = "<w:fldChar w:fldCharType='end'/>";

fn words(words: &str) -> String {
    format!("<w:t>{words}</w:t>")
}

#[test]
fn spaces_at_the_ends_count_when_the_file_says_so() {
    let written = "<w:t> a  b </w:t><w:t xml:space='preserve'> c  d </w:t><w:t xml:space='default'> e </w:t>";
    assert_eq!(shown(written), ["a  b", " c  d ", "e"]);
    let (all, _, _) = read_with(ShownWords::new(true), written);
    assert_eq!(all, [" a  b ", " c  d ", "e"]);
    assert_eq!(
        shown("<w:t> </w:t><w:t/>"),
        Vec::<String>::new(),
        "only spaces are no words"
    );
}

#[test]
fn lines_and_tabs_of_the_file_are_no_lines_and_tabs_of_the_text() {
    assert_eq!(shown("<w:t>\n a\nb\tc\n</w:t>"), ["a b c"]);
    assert_eq!(shown("<w:t xml:space='preserve'>a\nb\tc&#13;d</w:t>"), ["a b\tc d"]);
}

#[test]
fn a_text_within_another_keeps_its_rule_for_spaces_but_not_its_fields() {
    let mut words = ShownWords::new(true);
    for item in items(BEGIN) {
        words.of(&item);
    }
    let within = words.for_text_within();
    assert_eq!((words.open_fields(), within.open_fields()), (1, 0));
    assert_eq!(read_with(within, "<w:t> a </w:t>").0, [" a "]);
}

#[test]
fn signs_are_words() {
    assert_eq!(
        shown(
            "<w:tab/><w:ptab/><w:br/><w:br w:type='textWrapping'/><w:br w:type='page'/><w:br w:type='column'/><w:cr/><w:noBreakHyphen/><w:softHyphen/>\
             <w:sym w:font='Arial' w:char='20AC'/>"
        ),
        ["\t", "\t", "\n", "\n", "\n", "\n", "\n", "\u{2011}", "\u{AD}", "€"]
    );
    let none = "<w:sym w:font='A'/><w:sym w:char='zz'/><w:sym w:char='0001'/>\
         <w:delText>a</w:delText><w:instrText>b</w:instrText><w:footnoteReference w:id='1'/>";
    assert_eq!(shown(none), Vec::<String>::new());
}

#[test]
fn of_a_field_its_result_is_shown() {
    let field = format!(
        "a{BEGIN}<w:instrText>PAGE</w:instrText>{SEPARATE}{}{END}{}",
        words("7"),
        words("b")
    );
    assert_eq!(shown(&field), ["7", "b"]);
}

#[test]
fn a_result_within_a_code_is_used_by_that_field() {
    let inner = format!("{BEGIN}{SEPARATE}{}<w:tab/>{END}", words("used"));
    let (shown_words, used, open) = read_with(
        ShownWords::default(),
        &format!("{BEGIN}{inner}{SEPARATE}{}{inner}{END}", words("so")),
    );
    assert_eq!(
        shown_words,
        ["so", "used", "\t"],
        "in the result a field is a field like any other"
    );
    assert_eq!((used, open), (vec!["used".to_owned(), "\t".to_owned()], 0));
}

/// A field without its end must not swallow the text after it.
#[test]
fn words_right_in_a_code_are_shown() {
    let (shown_words, used, open) = read_with(ShownWords::default(), &format!("{BEGIN}{}", words("a")));
    assert_eq!((shown_words, used, open), (vec!["a".to_owned()], Vec::new(), 1));
    let stray = format!(
        "{END}{SEPARATE}{}<w:fldChar/><w:fldChar w:fldCharType='odd'/>",
        words("a")
    );
    assert_eq!(shown(&stray), ["a"], "ends without a beginning say nothing");
}

fn drop_down(inside: &str) -> String {
    let list = format!("<w:ddList>{inside}<w:listEntry w:val='red'/><w:listEntry w:val='green'/></w:ddList>");
    format!("<w:fldChar w:fldCharType='begin'><w:ffData>{list}</w:ffData></w:fldChar>")
}

#[test]
fn the_chosen_entry_of_a_list_is_shown_once() {
    let chosen = "<w:result w:val='1'/>";
    let empty = format!("{}{SEPARATE}{END}", drop_down(chosen));
    assert_eq!(shown(&empty), ["green"]);
    assert_eq!(
        shown(&format!("{}{END}", drop_down(chosen))),
        ["green"],
        "without any result"
    );
    let with_result = format!("{}{SEPARATE}{}{END}", drop_down(chosen), words("green"));
    assert_eq!(shown(&with_result), ["green"]);
    for (says, expected) in [
        ("", vec!["red"]),
        ("<w:default w:val='1'/>", vec!["green"]),
        ("<w:result w:val='0'/><w:default w:val='1'/>", vec!["red"]),
        ("<w:result w:val='2'/>", vec![]),
        ("<w:result w:val='-1'/>", vec![]),
        ("<w:result w:val='x'/>", vec![]),
    ] {
        assert_eq!(shown(&format!("{}{END}", drop_down(says))), expected, "{says}");
    }
    let (shown_words, used, _) = read_with(ShownWords::default(), &format!("{BEGIN}{empty}{SEPARATE}{END}"));
    assert_eq!(
        (shown_words, used),
        (Vec::new(), vec!["green".to_owned()]),
        "in the code of another field"
    );
}

/// An imported file is untrusted: fields that never end must not take the square of their number.
#[test]
fn many_fields_without_an_end_are_read_quickly() {
    const MANY: usize = 200_000;
    let mut read = ShownWords::default();
    let (begin, text) = (items(BEGIN), items(&words("a")));
    for _ in 0..MANY {
        read.of(&begin[0]);
        read.of(&text[0]);
    }
    assert_eq!(read.open_fields(), MANY);
}

#[test]
fn words_of_a_field_in_the_result_of_a_list_count_for_the_list() {
    let inner = format!("{BEGIN}{SEPARATE}{}{END}", words("green"));
    let list = format!("{}{SEPARATE}{inner}{END}", drop_down("<w:result w:val='1'/>"));
    assert_eq!(shown(&list), ["green"]);
}
