//! What the history says a step did (D3109), of steps made on the compose Ana creates.

use claudia_composes::{STEP_WORDS_LENGTH, StepDescription, StepWords};
use claudia_core::replication::{AllowAll, Branch, DotRange, Key, Primitive, Primitives, Replica, Value};

use crate::common::{ANA, FIRST, HER, HIM, body, compose, delete, dot, exchange, insert, key, make};

/// What the history says of the last step `replica` has.
#[expect(clippy::expect_used, reason = "a helper of the tests")]
fn last(replica: &Replica) -> StepDescription {
    let step = replica.history().steps().last().expect("the creating step at least");
    StepDescription::of(step, &key(), &body(replica))
}

/// The words `text`, all of them.
fn words(text: &str) -> StepWords {
    StepWords {
        text: text.to_owned(),
        cut: false,
    }
}

/// The compose with "Hello world" in it, its H named by counter 2.
fn hello_world() -> Replica {
    let (mut ana, _) = compose();
    make(&mut ana, HER, vec![insert(Some(FIRST), "Hello world")]);
    ana
}

#[test]
fn the_creating_step_created_the_document() {
    let (ana, _) = compose();
    assert_eq!(last(&ana), StepDescription::Created);
}

/// Must not break: E18.2. The key risk of the history: a line says other words than the ones the step changed.
#[test]
fn must_not_break_a_step_says_which_words_it_typed_deleted_or_replaced() {
    let mut ana = hello_world();
    assert_eq!(last(&ana), StepDescription::Typed(words("Hello world")));
    make(&mut ana, HER, vec![delete(ANA, 7, 12)]);
    assert_eq!(last(&ana), StepDescription::Deleted(words(" world")));
    make(&mut ana, HER, vec![insert(Some(dot(ANA, 6)), "p"), delete(ANA, 5, 6)]);
    assert_eq!(
        last(&ana),
        StepDescription::Replaced {
            deleted: words("lo"),
            typed: words("p"),
        }
    );
}

#[test]
fn a_step_still_says_its_words_after_others_deleted_them_too() {
    let mut ana = hello_world();
    make(&mut ana, HER, vec![delete(ANA, 7, 12)]);
    make(&mut ana, HER, vec![delete(ANA, 2, 6)]);
    let text = body(&ana);
    let said: Vec<_> = ana.history().steps()[1..]
        .iter()
        .map(|step| StepDescription::of(step, &key(), &text))
        .collect();
    assert_eq!(
        said,
        [
            StepDescription::Typed(words("Hello world")),
            StepDescription::Deleted(words(" world")),
            StepDescription::Deleted(words("Hello")),
        ]
    );
}

#[test]
fn stretches_apart_are_said_one_after_the_other() {
    let mut ana = hello_world();
    let apart = Primitive::Delete {
        sequence: key(),
        ranges: vec![DotRange::of(dot(ANA, 2)), DotRange::of(dot(ANA, 8))],
    };
    make(&mut ana, HER, vec![apart]);
    assert_eq!(last(&ana), StepDescription::Deleted(words("Hw")));
}

#[test]
fn a_break_alone_is_a_new_paragraph_or_joins_two() {
    let mut ana = hello_world();
    let new = make(&mut ana, HER, vec![insert(Some(dot(ANA, 6)), "¶")]);
    assert_eq!(last(&ana), StepDescription::NewParagraph);
    make(&mut ana, HER, vec![delete(ANA, new.counter, new.counter)]);
    assert_eq!(last(&ana), StepDescription::JoinedParagraphs);
}

#[test]
fn a_break_among_words_or_typed_over_reads_as_a_space() {
    let mut ana = hello_world();
    let new = make(&mut ana, HER, vec![insert(Some(dot(ANA, 6)), "¶One")]);
    assert_eq!(last(&ana), StepDescription::Typed(words(" One")));
    make(
        &mut ana,
        HER,
        vec![delete(ANA, new.counter, new.counter), insert(Some(dot(ANA, 6)), "-")],
    );
    assert_eq!(
        last(&ana),
        StepDescription::Replaced {
            deleted: words(" "),
            typed: words("-"),
        }
    );
}

#[test]
fn long_words_are_cut_after_forty_characters_and_say_so() {
    let (mut ana, _) = compose();
    let forty = "ä".repeat(STEP_WORDS_LENGTH);
    make(&mut ana, HER, vec![insert(Some(FIRST), &forty)]);
    assert_eq!(last(&ana), StepDescription::Typed(words(&forty)));
    make(&mut ana, HER, vec![insert(Some(FIRST), &format!("{forty}b"))]);
    assert_eq!(last(&ana), StepDescription::Typed(StepWords { text: forty, cut: true }));
}

/// A step from a peer is untrusted: a range far longer than the text must not be counted through.
#[test]
fn a_delete_of_more_than_the_text_holds_says_what_was_there() {
    let ana = hello_world();
    let mut step = ana.history().steps()[1].clone();
    step.payload = Primitives(vec![delete(ANA, 11, u64::MAX)]);
    assert_eq!(
        StepDescription::of(&step, &key(), &body(&ana)),
        StepDescription::Deleted(words("ld"))
    );
}

#[test]
fn a_merge_that_changes_nothing_itself_merged() {
    let (mut ana, mut ben) = compose();
    let branch = Branch::From(ana.main().heads().clone());
    let started = ana
        .make_on(HER, 0, &branch, Primitives(vec![insert(Some(FIRST), "a")]), &AllowAll)
        .expect("nothing holds what it touches")
        .id;
    make(&mut ben, HIM, vec![insert(Some(FIRST), "b")]);
    exchange(&mut ana, &mut ben);
    ana.merge(
        HER,
        0,
        &Branch::Main,
        &[Branch::Id(started)],
        Primitives::default(),
        &AllowAll,
    )
    .expect("nothing holds what it touches");
    assert_eq!(last(&ana), StepDescription::Merged);
}

#[test]
fn a_step_on_something_else_than_the_text_has_no_words() {
    let (mut ana, _) = compose();
    let register = Primitive::Set {
        register: Key::of_document("name"),
        value: Some(Value::Text("Thesis".to_owned())),
        replaces: Vec::new(),
    };
    make(&mut ana, HER, vec![register]);
    assert_eq!(last(&ana), StepDescription::Other);
    let elsewhere = Primitive::Insert {
        sequence: Key::of_document("header"),
        after: None,
        text: "x".to_owned(),
    };
    let header = make(&mut ana, HER, vec![elsewhere]);
    assert_eq!(last(&ana), StepDescription::Other);
    make(&mut ana, HER, Vec::new());
    assert_eq!(
        last(&ana),
        StepDescription::Other,
        "it changes nothing, and merges nothing"
    );
    let gone = Primitive::Delete {
        sequence: Key::of_document("header"),
        ranges: vec![DotRange::of(header)],
    };
    make(&mut ana, HER, vec![gone]);
    assert_eq!(last(&ana), StepDescription::Other);
}

#[test]
fn a_deletion_elsewhere_tells_no_words_of_the_text_it_names() {
    let ana = hello_world();
    let mut step = ana.history().steps()[1].clone();
    step.payload = Primitives(vec![Primitive::Delete {
        sequence: Key::of_document("header"),
        ranges: vec![DotRange::of(dot(ANA, 11))],
    }]);
    assert_eq!(StepDescription::of(&step, &key(), &body(&ana)), StepDescription::Other);
}

#[test]
fn an_undo_is_not_told_as_words_deleted() {
    let mut ana = hello_world();
    ana.undo(HER, 0, &Branch::Main, &AllowAll)
        .expect("her typing is undone");
    assert_eq!(last(&ana), StepDescription::Other);
}

#[test]
fn the_words_reach_no_log() {
    let said = format!("{:?}", StepDescription::Typed(words("secret")));
    assert!(!said.contains("secret"), "{said}");
    assert!(said.contains("cut"), "{said}");
}
