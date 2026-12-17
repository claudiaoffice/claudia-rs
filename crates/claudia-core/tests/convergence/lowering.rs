//! The edits of the convergence harness, and how each is lowered into merge primitives on the replica that makes it,
//! as the domain will (D3022): positions are read from what the replica shows when the edit happens.

use claudia_core::replication::{
    Content, Dot, DotRange, Key, OpeningId, PARAGRAPH_BREAK, PositionKey, Primitive, Registers, Sequence, Value,
};
use proptest::prelude::*;

/// How many things the edits name: few, so that edits made at once often meet on one thing.
const THINGS: u64 = 5;
/// The property of a thing that holds its place in the document's one list (D3049).
pub(crate) const PLACE: &str = "place";
/// The property of a thing that holds its parent (D3049).
pub(crate) const PARENT: &str = "parent";

/// The things of the harness: dots no step uses, so that their registers are all that names them.
pub(crate) fn thing(number: u64) -> Dot {
    Dot {
        opening: OpeningId::from_random(0xf0),
        counter: number % THINGS + 1,
    }
}

/// Every thing the edits name.
pub(crate) fn things() -> impl Iterator<Item = Dot> {
    (0..THINGS).map(thing)
}

/// One edit; a step holds one or two, so that a step may change sequences and registers at once.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    /// Delete up to `length` visible characters from `position` and type `text` there (paragraph breaks included),
    /// in the document's body or in a box's words (P2P design, decision 18).
    Text {
        in_box: bool,
        position: usize,
        length: usize,
        text: String,
    },
    /// Insert `count` row or column ids at `position`.
    InsertIds { columns: bool, position: usize, count: u32 },
    /// Delete up to `length` row or column ids from `position`.
    DeleteIds {
        columns: bool,
        position: usize,
        length: usize,
    },
    /// Write in a row: set a register keyed by its id, such as a cell, which a removal of the row made at once
    /// crosses (D3036).
    WriteInRow { position: usize, value: Option<Value> },
    /// Set a property of a thing, or clear it.
    Set {
        thing: u64,
        property: u8,
        value: Option<Value>,
    },
    /// Move `count` things, from `thing` on, to a place in the list.
    Move { thing: u64, count: u64, place: usize },
    /// Give a thing another thing as its parent.
    Reparent { thing: u64, parent: u64 },
}

fn typed_text() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![4 => proptest::char::range('a', 'z'), 1 => Just(PARAGRAPH_BREAK)],
        0..4,
    )
    .prop_map(|characters| characters.into_iter().collect())
}

fn value() -> impl Strategy<Value = Option<Value>> {
    prop_oneof![
        (-3..3_i64).prop_map(|number| Some(Value::Integer(number))),
        "[ab]{0,2}".prop_map(|text| Some(Value::Text(text))),
        any::<u64>().prop_map(|number| Some(Value::Id(thing(number)))),
        prop::collection::vec(any::<u8>(), 0..3).prop_map(|bytes| Some(Value::Bytes(bytes))),
        Just(None),
    ]
}

/// A random edit of any kind.
pub(crate) fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        4 => (any::<bool>(), any::<usize>(), 0..4_usize, typed_text())
            .prop_map(|(in_box, position, length, text)| Edit::Text { in_box, position, length, text }),
        2 => (any::<bool>(), any::<usize>(), 1..3_u32)
            .prop_map(|(columns, position, count)| Edit::InsertIds { columns, position, count }),
        2 => (any::<bool>(), any::<usize>(), 1..3_usize)
            .prop_map(|(columns, position, length)| Edit::DeleteIds { columns, position, length }),
        3 => (any::<usize>(), value()).prop_map(|(position, value)| Edit::WriteInRow { position, value }),
        2 => (any::<u64>(), 0..2_u8, value())
            .prop_map(|(thing, property, value)| Edit::Set { thing, property, value }),
        2 => (any::<u64>(), 1..3_u64, any::<usize>())
            .prop_map(|(thing, count, place)| Edit::Move { thing, count, place }),
        2 => (any::<u64>(), any::<u64>()).prop_map(|(thing, parent)| Edit::Reparent { thing, parent }),
    ]
}

/// A random edit of rows: inserting, removing and writing in them.
pub(crate) fn row_edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        (any::<usize>(), 1..3_u32).prop_map(|(position, count)| Edit::InsertIds {
            columns: false,
            position,
            count
        }),
        (any::<usize>(), 1..3_usize).prop_map(|(position, length)| Edit::DeleteIds {
            columns: false,
            position,
            length
        }),
        (any::<usize>(), value()).prop_map(|(position, value)| Edit::WriteInRow { position, value }),
    ]
}

/// What `edit` lowers into on `content`, made by `opening`.
pub(crate) fn lower(content: &Content, opening: OpeningId, edit: &Edit) -> Vec<Primitive> {
    let registers = content.registers();
    match edit {
        Edit::Text {
            in_box,
            position,
            length,
            text,
        } => {
            let key = if *in_box {
                Key::of(thing(0), "words")
            } else {
                Key::of_document("body")
            };
            let empty = Sequence::default();
            let sequence = content.text(&key).unwrap_or(&empty);
            let (after, deleted) = place_in(sequence, *position, *length);
            let insert = Primitive::Insert {
                sequence: key.clone(),
                after,
                text: text.clone(),
            };
            deleting(key, deleted, false).into_iter().chain([insert]).collect()
        }
        Edit::InsertIds {
            columns,
            position,
            count,
        } => {
            let key = ids_key(*columns);
            let empty = Sequence::default();
            let (after, _) = place_in(content.id_list(&key).unwrap_or(&empty), *position, 0);
            vec![Primitive::InsertIds {
                sequence: key,
                after,
                count: *count,
            }]
        }
        Edit::DeleteIds {
            columns,
            position,
            length,
        } => {
            let key = ids_key(*columns);
            let empty = Sequence::default();
            let (_, deleted) = place_in(content.id_list(&key).unwrap_or(&empty), *position, *length);
            deleting(key, deleted, true).into_iter().collect()
        }
        Edit::WriteInRow { position, value } => writing_in_row(content, *position, value.clone()),
        Edit::Set {
            thing: of,
            property,
            value,
        } => vec![registers.setting(Key::of(thing(*of), &format!("p{property}")), value.clone())],
        Edit::Move { thing, count, place } => moving(registers, opening, *thing, *count, *place),
        Edit::Reparent { thing: of, parent } => {
            vec![registers.setting(Key::of(thing(*of), PARENT), Some(Value::Id(thing(*parent))))]
        }
    }
}

/// Setting the cell of the row at `position` (any number, taken modulo the rows) to `value`; nothing without rows.
fn writing_in_row(content: &Content, position: usize, value: Option<Value>) -> Vec<Primitive> {
    let empty = Sequence::default();
    let rows = content.id_list(&ids_key(false)).unwrap_or(&empty);
    let (row, _) = place_in(rows, position % rows.len().max(1) + 1, 0);
    row.map(|row| content.registers().setting(Key::of(row, "cell"), value))
        .into_iter()
        .collect()
}

fn ids_key(columns: bool) -> Key {
    Key::of_document(if columns { "columns" } else { "rows" })
}

/// For a position drawn at random in `sequence`: the element an insert there goes after, and the dots of up to
/// `length` visible elements from there.
fn place_in<T: Clone + PartialEq>(sequence: &Sequence<T>, position: usize, length: usize) -> (Option<Dot>, Vec<Dot>) {
    let position = position % (sequence.len() + 1);
    let after = position.checked_sub(1).and_then(|before| sequence.id_at(before));
    let deleted = (position..position + length)
        .filter_map(|at| sequence.id_at(at))
        .collect();
    (after, deleted)
}

/// The delete of `dots` from `key`, the ids of an id list if `ids`, as ranges of consecutive dots of one opening; none
/// when there are no dots.
fn deleting(key: Key, mut dots: Vec<Dot>, ids: bool) -> Option<Primitive> {
    dots.sort();
    let mut ranges: Vec<DotRange> = Vec::new();
    for dot in dots {
        match ranges.last_mut() {
            Some(range) if range.opening == dot.opening && range.last + 1 == dot.counter => range.last = dot.counter,
            _ => ranges.push(DotRange {
                opening: dot.opening,
                first: dot.counter,
                last: dot.counter,
            }),
        }
    }
    (!ranges.is_empty()).then_some(if ids {
        Primitive::DeleteIds { sequence: key, ranges }
    } else {
        Primitive::Delete { sequence: key, ranges }
    })
}

/// The place key of `thing`, if it is in the list.
pub(crate) fn place_of(registers: &Registers, thing: Dot) -> Option<PositionKey> {
    match registers.value(&Key::of(thing, PLACE)) {
        Some(Value::Position(key)) => Some(key.clone()),
        _ => None,
    }
}

/// Moving `count` things from `first` on to `place` among the others in the list, in one step (D3047).
fn moving(registers: &Registers, opening: OpeningId, first: u64, count: u64, place: usize) -> Vec<Primitive> {
    let first = first % THINGS;
    let moved: Vec<Dot> = (first..first + count).map(thing).collect();
    let others: Vec<Dot> = registers
        .ordered(PLACE)
        .into_iter()
        .filter(|other| !moved.contains(other))
        .collect();
    let place = place % (others.len() + 1);
    let before = place.checked_sub(1).and_then(|at| place_of(registers, others[at]));
    let after = others.get(place).and_then(|&next| place_of(registers, next));
    let keys = PositionKey::between(
        before.as_ref(),
        after.as_ref(),
        opening,
        u32::try_from(count).unwrap_or(1),
    );
    moved
        .into_iter()
        .zip(keys)
        .map(|(moved, key)| registers.setting(Key::of(moved, PLACE), Some(Value::Position(key))))
        .collect()
}

/// What a claim holds, drawn from `what` and `position` (any numbers) on `content`: a thing, up to three characters
/// of the body, or a row; none when there is nothing there. The domain will hold n words around a cursor (D3028).
pub(crate) fn held(content: &Content, what: u64, position: usize) -> Vec<DotRange> {
    let (no_text, no_ids) = (Sequence::default(), Sequence::default());
    let dots: Vec<Dot> = match what % 3 {
        0 => vec![thing(what / 3)],
        1 => place_in(content.text(&Key::of_document("body")).unwrap_or(&no_text), position, 3).1,
        _ => place_in(content.id_list(&ids_key(false)).unwrap_or(&no_ids), position, 1).1,
    };
    dots.into_iter().map(DotRange::of).collect()
}
