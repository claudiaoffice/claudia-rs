//! A replica's text, case by case: steps lowered into inserts and deletes, applied where made and where received,
//! and paragraphs as markers in the text.

use claudia_core::replication::{
    AllowAll, AuthorId, DeviceId, Dot, DotRange, PARAGRAPH_MARKER, Primitive, Primitives, Replica, Rights, Step,
};

const ANA: DeviceId = DeviceId::from_random(0xa11a);
const BEN: DeviceId = DeviceId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);

fn dot(device: DeviceId, counter: u64) -> Dot {
    Dot { device, counter }
}

fn insert(after: Option<Dot>, text: &str) -> Primitive {
    Primitive::Insert {
        after,
        text: text.to_owned(),
    }
}

fn delete(device: DeviceId, first: u64, last: u64) -> Primitive {
    Primitive::Delete(vec![DotRange { device, first, last }])
}

fn make(replica: &mut Replica, primitives: Vec<Primitive>) -> Step<Primitives> {
    replica
        .make(AUTHOR, 1_700_000_000, Primitives(primitives), &AllowAll)
        .clone()
}

/// A replica on Ana's device with "hello" typed in one step.
fn hello() -> Replica {
    let mut ana = Replica::new(ANA);
    make(&mut ana, vec![insert(None, "hello")]);
    ana
}

#[test]
fn the_inserts_of_a_step_take_its_dots_one_after_the_other() {
    let mut ana = Replica::new(ANA);
    let step = make(&mut ana, vec![insert(None, "ab"), insert(Some(dot(ANA, 2)), "c")]);
    assert_eq!(step.last(), dot(ANA, 3));
    assert_eq!(ana.text().text(), "abc");
    assert_eq!(ana.text().id_at(2), Some(dot(ANA, 3)));
}

#[test]
fn a_step_that_only_deletes_uses_one_dot() {
    let mut ana = hello();
    let step = make(&mut ana, vec![delete(ANA, 2, 3)]);
    assert_eq!(step.id, dot(ANA, 6));
    assert_eq!(step.last(), dot(ANA, 6));
    assert_eq!(ana.text().text(), "hlo");
}

#[test]
fn replacing_a_selection_is_one_step_that_deletes_and_inserts() {
    let mut ana = hello();
    make(&mut ana, vec![delete(ANA, 2, 5), insert(Some(dot(ANA, 1)), "i")]);
    assert_eq!(ana.text().text(), "hi");
    assert_eq!(ana.text().id_at(1), Some(dot(ANA, 6)));
}

#[test]
fn a_received_step_is_applied_and_its_characters_keep_their_dots() {
    let mut ana = hello();
    let typed = make(&mut ana, vec![insert(Some(dot(ANA, 5)), "!")]);
    let mut ben = Replica::new(BEN);
    assert_eq!(ben.receive(typed, &AllowAll), Vec::<Dot>::new());
    for step in ana.history().steps() {
        ben.receive(step.clone(), &AllowAll);
    }
    assert_eq!(ben.text(), ana.text());
    assert_eq!(ben.text().text(), "hello!");
    assert_eq!(ben.text().position_of(dot(ANA, 6)), Some(5));
}

/// Refuses every step that deletes.
struct RefuseDeletes;

impl Rights<Primitives> for RefuseDeletes {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        !step
            .payload
            .0
            .iter()
            .any(|primitive| matches!(primitive, Primitive::Delete(_)))
    }
}

#[test]
fn a_refused_step_changes_the_text_nowhere_also_where_it_was_made() {
    let mut ana = hello();
    let refused = ana
        .make(AUTHOR, 0, Primitives(vec![delete(ANA, 1, 5)]), &RefuseDeletes)
        .clone();
    assert_eq!(ana.text().text(), "hello");
    let mut ben = Replica::new(BEN);
    for step in ana.history().steps() {
        ben.receive(step.clone(), &RefuseDeletes);
    }
    assert!(ben.history().is_refused(refused.id));
    assert_eq!(ben.text(), ana.text());
}

#[test]
fn enter_inserts_a_paragraph_marker_whose_dot_is_the_new_paragraph() {
    let mut ana = Replica::new(ANA);
    make(&mut ana, vec![insert(None, &format!("{PARAGRAPH_MARKER}onetwo"))]);
    let enter = make(&mut ana, vec![insert(Some(dot(ANA, 4)), &PARAGRAPH_MARKER.to_string())]);
    assert_eq!(ana.text().text(), format!("{PARAGRAPH_MARKER}one{PARAGRAPH_MARKER}two"));
    assert_eq!(ana.text().id_at(4), Some(enter.id));
}

/// D3034: joining two paragraphs deletes the second one's marker, which stays as a tombstone, so that the
/// paragraph's id is still known and what is keyed to it keeps its place.
#[test]
fn joining_paragraphs_deletes_a_marker_and_keeps_it_as_a_tombstone() {
    let mut ana = Replica::new(ANA);
    make(
        &mut ana,
        vec![insert(None, &format!("{PARAGRAPH_MARKER}one{PARAGRAPH_MARKER}two"))],
    );
    let second = dot(ANA, 5);
    make(&mut ana, vec![delete(ANA, 5, 5)]);
    assert_eq!(ana.text().text(), format!("{PARAGRAPH_MARKER}onetwo"));
    assert!(ana.text().contains(second));
    assert_eq!(ana.text().position_of(second), Some(4));
}

#[test]
fn a_paragraph_split_by_one_device_while_another_types_in_it_keeps_both() {
    let mut ana = Replica::new(ANA);
    make(&mut ana, vec![insert(None, &format!("{PARAGRAPH_MARKER}onetwo"))]);
    let mut ben = Replica::new(BEN);
    ben.receive(ana.history().steps()[0].clone(), &AllowAll);
    let enter = make(&mut ana, vec![insert(Some(dot(ANA, 4)), &PARAGRAPH_MARKER.to_string())]);
    let typed = make(&mut ben, vec![insert(Some(dot(ANA, 7)), "!")]);
    ana.receive(typed, &AllowAll);
    ben.receive(enter, &AllowAll);
    assert_eq!(ana.text(), ben.text());
    assert_eq!(
        ana.text().text(),
        format!("{PARAGRAPH_MARKER}one{PARAGRAPH_MARKER}two!")
    );
}
