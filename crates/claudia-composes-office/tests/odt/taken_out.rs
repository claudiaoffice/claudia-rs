//! What a tracked change took out is nowhere, whatever stands there, and what is around it stays as it is.

use claudia_office::LossEffect::{Changed, Gone};
use claudia_office::LossKind;

use crate::creating_step;
use crate::made_file::{MadeFile, changes, frame, lines_of, mark, note, p, region, row, table, text_box, told_of};

fn deletion() -> String {
    changes(&[region("d", "deletion", "Ben", "")])
}

/// `inside` between the two marks of a deletion, in one paragraph with "a" before and "b" after.
fn between_marks(inside: &str) -> String {
    let marked = [&mark("change-start", "d"), inside, &mark("change-end", "d")].concat();
    deletion() + &p(&format!("a{marked}b"))
}

/// Must not break: E18.10. The key risk of tracked changes: words that the mapping adds itself, or that stand in something with a
/// text of its own, come back though somebody deleted them.
#[test]
fn must_not_break_nothing_that_was_taken_out_comes_back() {
    let secret = p("Secret");
    let things = [
        "Secret".to_owned(),
        "<text:hidden-text text:is-hidden='true' text:string-value='Secret'/>".to_owned(),
        "<text:hidden-text text:string-value='Secret'>Secret</text:hidden-text>".to_owned(),
        "<text:date text:date-value='2026-12-01'>Secret</text:date>".to_owned(),
        "<text:text-input>Secret</text:text-input>".to_owned(),
        "<text:meta-field>Secret</text:meta-field>".to_owned(),
        "<text:drop-down><text:label text:value='Secret'/>Secret</text:drop-down>".to_owned(),
        "<text:script script:language='js'>Secret</text:script>".to_owned(),
        "<text:execute-macro>Secret</text:execute-macro>".to_owned(),
        "<field:fieldmark field:type='vnd.oasis.opendocument.field.FORMCHECKBOX'/>".to_owned(),
        "<field:fieldmark-start field:type='x.FORMTEXT'/>Secret<field:fieldmark-end/>".to_owned(),
        "<field:fieldmark-start field:type='vnd.oasis.opendocument.field.UNHANDLED'><field:param field:name='code' \
         field:value='MACROBUTTON x Secret'/></field:fieldmark-start><field:fieldmark-end/>"
            .to_owned(),
        "<loext:content-control loext:date='true' loext:alias='Secret'>Secret</loext:content-control>".to_owned(),
        "<text:ruby><text:ruby-base>Secret</text:ruby-base><text:ruby-text>Secret</text:ruby-text></text:ruby>"
            .to_owned(),
        "<text:a xlink:href='x'>Secret</text:a>".to_owned(),
        note("footnote", &secret),
        note("footnote", &p(&note("footnote", &secret))),
        "<office:annotation><text:p>Secret</text:p></office:annotation>".to_owned(),
        text_box(&secret),
        text_box(&table(&row(&[&secret]))),
        frame("<draw:image xlink:href='Pictures/Secret.png'><text:p>Secret</text:p></draw:image>"),
        frame("<draw:object><math:math><math:mi>Secret</math:mi></math:math></draw:object>"),
        format!("<draw:custom-shape>{secret}</draw:custom-shape>"),
        format!("<draw:g><draw:rect>{secret}</draw:rect><draw:line/></draw:g>"),
        "<draw:control draw:control='c'/>".to_owned(),
        "<x:gadget>Secret</x:gadget>".to_owned(),
        format!("<x:gadget>{secret}</x:gadget>"),
    ];
    let forms =
        "<office:forms><form:form><form:text form:id='c' form:current-value='Secret'/></form:form></office:forms>";
    for thing in things {
        let file = MadeFile::of_text(&(forms.to_owned() + &between_marks(&thing)));
        assert_eq!(file.lines(), ["ab"], "{thing}");
        assert_eq!(file.told(), [(Changed, LossKind::TrackedChange, 1)], "{thing}");
        assert!(!creating_step(&file.import()).contains("Secret"), "{thing}");
    }
}

/// A deletion joins what is before and after it, whatever is between.
#[test]
fn what_is_around_something_taken_out_is_one_paragraph() {
    let start = mark("change-start", "d");
    let end = mark("change-end", "d");
    let between = [
        table(&row(&[&p("x"), &p("y")])),
        p("x"),
        format!("<text:section>{}</text:section>", p("x")),
        format!("<text:list><text:list-item>{}</text:list-item></text:list>", p("x")),
        format!("<x:gadget>{}</x:gadget>", p("x")),
        "<x:gadget>x</x:gadget>".to_owned(),
        format!(
            "<text:table-of-content><text:index-body>{}</text:index-body></text:table-of-content>",
            p("x")
        ),
    ];
    for between in between {
        let text = [
            deletion(),
            p(&format!("a{start}")),
            between.clone(),
            p(&format!("{end}b")),
        ]
        .concat();
        assert_eq!(lines_of(&text), ["ab"], "{between}");
        assert_eq!(told_of(&text), [(Changed, LossKind::TrackedChange, 1)], "{between}");
    }
}

#[test]
fn a_deletion_can_end_within_a_table() {
    let start = mark("change-start", "d");
    let end = mark("change-end", "d");
    let cells = row(&[&p("x"), &p(&format!("y{end} left")), &p("z")]);
    let text = [deletion(), p(&format!("a{start}")), table(&cells), p("b")].concat();
    assert_eq!(lines_of(&text), ["a left", "z", "b"]);
    assert_eq!(
        told_of(&text),
        [(Changed, LossKind::TrackedChange, 1), (Changed, LossKind::Table, 1)]
    );
    // Where nothing is left of the table, there is none to tell of.
    let cells = row(&[&p("x"), &p(&format!("y{end}"))]);
    let text = [deletion(), p(&format!("a{start}")), table(&cells), p("b")].concat();
    assert_eq!(lines_of(&text), ["a", "b"]);
    assert_eq!(told_of(&text), [(Changed, LossKind::TrackedChange, 1)]);
    // It begins in a cell, and that cell ends all the same.
    let cells = row(&[&p(&format!("x{start}")), &p(&format!("y{end}z"))]);
    let text = [deletion(), table(&cells), p("b")].concat();
    assert_eq!(lines_of(&text), ["x", "z", "b"]);
}

#[test]
fn marks_between_paragraphs_take_out_what_is_between_them() {
    let text = [
        deletion(),
        p("a"),
        mark("change-start", "d"),
        p("x"),
        mark("change-end", "d"),
        p("b"),
    ];
    assert_eq!(lines_of(&text.concat()), ["a", "b"]);
}

/// The list of changes has what was deleted as ordinary paragraphs.
#[test]
fn must_not_break_what_the_list_of_changes_keeps_is_no_text() {
    let kept = [
        p("Secret"),
        table(&row(&[&p("Secret")])),
        p(&note("footnote", &p("Secret"))),
        "<x:gadget>Secret</x:gadget>".to_owned(),
    ]
    .concat();
    let list = changes(&[region("d", "deletion", "Ben", &kept)]);
    let within = format!("<text:section>{list}{}</text:section>", p("b"));
    for text in [list + &p(&format!("b{}", mark("change", "d"))), within] {
        let file = MadeFile::of_text(&text);
        assert_eq!(file.lines(), ["b"]);
        assert!(!creating_step(&file.import()).contains("Secret"));
        assert_eq!(file.told(), [(Changed, LossKind::TrackedChange, 1)]);
    }
}

#[test]
fn changes_next_to_each_other_count_once_in_the_order_of_the_text() {
    let by = |name: &str, kind: &str, author: &str| region(name, kind, author, "");
    let of = |regions: &[String], text: &str| told_of(&(changes(regions) + &p(text)));
    let tracked = |count| vec![(Changed, LossKind::TrackedChange, count)];
    let three = [
        by("1", "insertion", "Ben"),
        by("2", "deletion", "Ben"),
        by("3", "insertion", "Ben"),
    ];
    let marks = |names: &[&str]| -> String { names.iter().map(|name| mark("change", name)).collect() };
    assert_eq!(of(&three, &marks(&["1", "2", "3"])), tracked(3));
    assert_eq!(
        of(&three, &marks(&["1", "3", "2"])),
        tracked(2),
        "the list has another order"
    );
    assert_eq!(
        of(&three, &marks(&["1", "1", "1"])),
        tracked(3),
        "those without a mark count too"
    );
    let two = [by("1", "insertion", "Ben"), by("2", "insertion", "Ana")];
    assert_eq!(of(&two, &marks(&["1", "2"])), tracked(2));
    // Somebody took out what somebody else had put in.
    let info = "<office:change-info><dc:date>2026</dc:date></office:change-info>";
    let both = format!(
        "<text:changed-region xml:id='1'><text:insertion>{info}</text:insertion><text:deletion>{info}</text:deletion></text:changed-region>"
    );
    assert_eq!(of(&[both], &marks(&["1"])), tracked(2));
    let unknown = "<text:changed-region xml:id='1'><text:UnknownChange/></text:changed-region>".to_owned();
    assert_eq!(of(&[unknown], &marks(&["1"])), tracked(1));
}

#[test]
fn what_somebody_wrote_about_a_change_is_a_comment() {
    let info = "<office:change-info><text:p>Really?</text:p></office:change-info>";
    let region = |info: &str| {
        format!("<text:changed-region text:id='1'><text:insertion>{info}</text:insertion></text:changed-region>")
    };
    let changed = (Changed, LossKind::TrackedChange, 1);
    assert_eq!(
        told_of(&changes(&[region(info)])),
        [(Gone, LossKind::Comment, 1), changed]
    );
    let empty = "<office:change-info><text:p/></office:change-info>";
    assert_eq!(told_of(&changes(&[region(empty)])), [changed]);
}

/// It stands beside the text, so its words would be a paragraph of their own.
#[test]
fn a_form_field_that_was_taken_out_with_its_paragraph_leaves_no_line() {
    let control = |attributes: &str, inside: &str| {
        format!(
            "<office:forms><form:form><form:textarea form:id='c' {attributes}>{inside}</form:textarea></form:form></office:forms>"
        )
    };
    for forms in [control("form:current-value='Secret'", ""), control("", &p("Secret"))] {
        let out = p("<draw:control draw:control='c'/>");
        let text = [
            deletion(),
            forms,
            p("a"),
            mark("change-start", "d"),
            out,
            mark("change-end", "d"),
        ];
        assert_eq!(lines_of(&text.concat()), ["a"]);
    }
}

/// A comment in a deletion is gone with it, but a mark in there does not end the deletion around it.
#[test]
fn a_mark_in_a_text_of_its_own_ends_nothing_outside() {
    let inside = format!("x{}", note("footnote", &p(&format!("n{}", mark("change-end", "d")))));
    assert_eq!(lines_of(&between_marks(&inside)), ["ab"]);
}
