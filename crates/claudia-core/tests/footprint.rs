//! The footprint truth table (core.md, "Undo"; D3030, D3031): whether an undo meets a colleague's step it had not
//! seen, from the footprints of the two alone. Ported from the Python kernel's 30 cases (`test_footprint.py`) where
//! they make sense for ids and primitives; `e18-1-undo.md` says which vanished and why.

use claudia_core::replication::{Dot, DotRange, Footprint, Key, OpeningId, Overlap, Primitive, Primitives, Value};

const ANA: OpeningId = OpeningId::from_random(0xa11a);

fn thing(counter: u64) -> Dot {
    Dot { opening: ANA, counter }
}

/// Box 1 and box 2, a style, rows 1 and 2, a paragraph's text: things named by dots.
const B1: u64 = 1;
const B2: u64 = 2;
const STYLE: u64 = 3;
const R1: u64 = 4;
const R2: u64 = 5;

fn set(of: u64, property: &str, value: Option<Value>) -> Primitive {
    Primitive::Set {
        register: Key::of(thing(of), property),
        value,
        replaces: vec![],
    }
}

fn frame(of: u64) -> Primitive {
    set(of, "frame", Some(Value::Bytes(vec![1])))
}

fn naming(of: u64, property: &str, named: u64) -> Primitive {
    set(of, property, Some(Value::Id(thing(named))))
}

fn remove(list: &str, removed: u64) -> Primitive {
    Primitive::DeleteIds {
        sequence: Key::of_document(list),
        ranges: vec![range(removed, removed)],
    }
}

fn range(first: u64, last: u64) -> DotRange {
    DotRange {
        opening: ANA,
        first,
        last,
    }
}

/// The words of box `of`, a text keyed by it.
fn words(of: u64) -> Key {
    Key::of(thing(of), "words")
}

fn typing(of: u64, after: u64) -> Primitive {
    Primitive::Insert {
        sequence: words(of),
        after: Some(thing(after)),
        text: "x".to_owned(),
    }
}

fn deleting(of: u64, first: u64, last: u64) -> Primitive {
    Primitive::Delete {
        sequence: words(of),
        ranges: vec![range(first, last)],
    }
}

fn reviving(of: u64, first: u64, last: u64) -> Primitive {
    Primitive::Revive {
        sequence: words(of),
        ranges: vec![range(first, last)],
        of: thing(99),
    }
}

fn footprint(primitives: Vec<Primitive>) -> Footprint {
    Footprint::of(&Primitives(primitives))
}

/// The case, what the undo does, what the colleague's step did, how they meet.
type Case = (&'static str, Vec<Primitive>, Vec<Primitive>, Option<Overlap>);

/// The cases of registers.
fn cases_of_registers() -> Vec<Case> {
    use Overlap::Wrote;
    vec![
        ("same property", vec![frame(B1)], vec![frame(B1)], Some(Wrote)),
        (
            "my undo clears what they set",
            vec![set(B1, "frame", None)],
            vec![frame(B1)],
            Some(Wrote),
        ),
        (
            "other property of the same box",
            vec![frame(B1)],
            vec![set(B1, "name", None)],
            None,
        ),
        ("another box", vec![frame(B1)], vec![frame(B2)], None),
    ]
}

/// The cases of removals.
fn cases_of_removals() -> Vec<Case> {
    use Overlap::{RemovesUsed, UsesRemoved};
    vec![
        (
            "my undo removes the box they moved",
            vec![remove("boxes", B1)],
            vec![frame(B1)],
            Some(RemovesUsed),
        ),
        (
            "they removed the box I moved",
            vec![frame(B1)],
            vec![remove("boxes", B1)],
            Some(UsesRemoved),
        ),
        (
            "my undo removes the box they typed in",
            vec![remove("boxes", B1)],
            vec![typing(B1, 50)],
            Some(RemovesUsed),
        ),
        (
            "they removed the box whose words I revive",
            vec![reviving(B1, 50, 52)],
            vec![remove("boxes", B1)],
            Some(UsesRemoved),
        ),
        (
            "my undo puts back its words, they moved it",
            vec![reviving(B1, 50, 52)],
            vec![frame(B1)],
            None,
        ),
    ]
}

/// The cases of removals of things named as values, and of rows.
fn cases_of_named_removals() -> Vec<Case> {
    use Overlap::{RemovesUsed, UsesRemoved};
    vec![
        (
            "my undo removes the style they use",
            vec![remove("styles", STYLE)],
            vec![naming(B1, "style", STYLE)],
            Some(RemovesUsed),
        ),
        (
            "my undo changes a colour of the style they use",
            vec![set(STYLE, "color", None)],
            vec![naming(B1, "style", STYLE)],
            None,
        ),
        (
            "my undo needs the style they removed",
            vec![naming(B1, "style", STYLE)],
            vec![remove("styles", STYLE)],
            Some(UsesRemoved),
        ),
        (
            "my undo needs the box they removed",
            vec![naming(B2, "parent", B1)],
            vec![remove("boxes", B1)],
            Some(UsesRemoved),
        ),
        (
            "my undo needs the box they moved",
            vec![naming(B2, "parent", B1)],
            vec![frame(B1)],
            None,
        ),
        ("nobody's work", vec![remove("boxes", B1)], vec![], None),
        (
            "my undo deletes the row they wrote in",
            vec![remove("rows", R1)],
            vec![set(R1, "cell", None)],
            Some(RemovesUsed),
        ),
        (
            "my undo deletes another row",
            vec![remove("rows", R2)],
            vec![set(R1, "cell", None)],
            None,
        ),
    ]
}

/// With ids, characters never meet (D3031): these were refused by position in Python.
fn cases_of_characters() -> Vec<Case> {
    vec![
        (
            "typing inside my passage",
            vec![deleting(B1, 50, 58)],
            vec![typing(B1, 54)],
            None,
        ),
        (
            "deleting across my passage",
            vec![deleting(B1, 50, 58)],
            vec![deleting(B1, 55, 62)],
            None,
        ),
        (
            "my undo puts back all its words, they typed",
            vec![reviving(B1, 50, 58)],
            vec![typing(B1, 52)],
            None,
        ),
        (
            "my undo types where they cut a stretch around",
            vec![reviving(B1, 54, 54)],
            vec![deleting(B1, 50, 58)],
            None,
        ),
        (
            "typing in another box",
            vec![deleting(B1, 50, 58)],
            vec![typing(B2, 70)],
            None,
        ),
    ]
}

#[test]
fn an_undo_meets_a_colleagues_step_by_the_truth_table() {
    for (case, mine, theirs, expected) in cases_of_registers()
        .into_iter()
        .chain(cases_of_removals())
        .chain(cases_of_named_removals())
        .chain(cases_of_characters())
    {
        assert_eq!(footprint(mine).overlap(&footprint(theirs)), expected, "{case}");
    }
}

#[test]
fn a_footprint_names_the_registers_it_sets_and_the_things_it_needs() {
    let both = footprint(vec![frame(B1), naming(B2, "style", STYLE)]);
    assert_eq!(
        both.sets,
        [Key::of(thing(B1), "frame"), Key::of(thing(B2), "style")].into()
    );
    assert_eq!(both.needs, [thing(STYLE)].into());
    assert_eq!(both.writes, [thing(B1), thing(B2)].into());
}
