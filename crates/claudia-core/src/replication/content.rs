//! The content of a replica: the sequences and registers its applied steps make (D3021, D3046).

use std::collections::BTreeMap;

use super::{Dot, DotRange, Key, Primitive, Primitives, Registers, Sequence, Stamp, Step};

/// Every sequence and register of a document, by key: texts, id sequences such as the rows and columns of a table,
/// and registers.
/// Applying a step changes them and always succeeds, the same on every replica (D3023): a character or id a step
/// names that is not here is passed over. Two contents are equal when every sequence and
/// register is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Content {
    texts: BTreeMap<Key, Sequence<char>>,
    id_lists: BTreeMap<Key, Sequence<()>>,
    registers: Registers,
}

impl Content {
    /// The text `key`, if a step ever inserted into it.
    #[must_use]
    pub fn text(&self, key: &Key) -> Option<&Sequence<char>> {
        self.texts.get(key)
    }

    /// The id list `key`, such as a table's rows, if a step ever inserted into it.
    #[must_use]
    pub fn id_list(&self, key: &Key) -> Option<&Sequence<()>> {
        self.id_lists.get(key)
    }

    /// The registers, with the views of lists and parents.
    #[must_use]
    pub fn registers(&self) -> &Registers {
        &self.registers
    }

    /// Applies the primitives of `step`, in order, its removals (`DeleteIds`) only when `removals` is true: a crossed
    /// removal is held out (D3036). Its sets stand at `lamport`: the step's own, or later for a step that was pending
    /// (P2P design, decision 25). The inserts take the step's dots one after the other; what a peer's step inserts
    /// past its last dot (D3041) is passed over, so that no dot is ever used twice.
    pub(crate) fn apply(&mut self, step: &Step<Primitives>, removals: bool, lamport: u64) {
        let stamp = Stamp {
            lamport,
            opening: step.id.opening,
        };
        let mut next = step.id.counter;
        for (primitive, taken) in step.payload.0.iter().zip(taken(step)) {
            let first = Dot {
                opening: step.id.opening,
                counter: next,
            };
            match primitive {
                Primitive::Insert { sequence, after, text } => {
                    let characters: Vec<char> = text.chars().take(taken).collect();
                    let target = self.texts.entry(sequence.clone()).or_default();
                    target.insert(*after, first, step.lamport, &characters);
                }
                Primitive::InsertIds { sequence, after, .. } => {
                    let target = self.id_lists.entry(sequence.clone()).or_default();
                    target.insert(*after, first, step.lamport, &vec![(); taken]);
                }
                Primitive::Delete { sequence, ranges } => {
                    change(self.texts.get_mut(sequence), ranges, |text, range| {
                        text.delete(range, step.id);
                    });
                }
                Primitive::DeleteIds { sequence, ranges } => {
                    if removals {
                        change(self.id_lists.get_mut(sequence), ranges, |ids, range| {
                            ids.delete(range, step.id);
                        });
                    }
                }
                Primitive::Revive { sequence, ranges, of } => {
                    change(self.texts.get_mut(sequence), ranges, |text, range| {
                        text.revive(range, *of);
                    });
                }
                Primitive::ReviveIds { sequence, ranges, of } => {
                    change(self.id_lists.get_mut(sequence), ranges, |ids, range| {
                        ids.revive(range, *of);
                    });
                }
                Primitive::Set {
                    register,
                    value,
                    replaces,
                } => self.registers.set(register, step.id, stamp, value.clone(), replaces),
            }
            next = next.saturating_add(count(taken));
        }
    }
}

/// How many dots each primitive of `step` takes, in order: one per character or id it inserts, until the step's dots
/// run out (D3041); none for the others. What an insert would take past the step's last dot is passed over, so that no
/// dot is ever used twice.
pub(crate) fn taken(step: &Step<Primitives>) -> Vec<usize> {
    let mut left = step.last().counter - step.id.counter + 1;
    step.payload
        .0
        .iter()
        .map(|primitive| match primitive {
            Primitive::Insert { text, .. } => take(&mut left, text.chars().count()),
            Primitive::InsertIds { count, .. } => take(&mut left, usize::try_from(*count).unwrap_or(usize::MAX)),
            _ => 0,
        })
        .collect()
}

/// Deletes or revives the dots of `ranges` in `sequence`, if it is there, by `change`.
fn change<T: Clone>(
    sequence: Option<&mut Sequence<T>>,
    ranges: &[DotRange],
    change: impl Fn(&mut Sequence<T>, DotRange),
) {
    if let Some(sequence) = sequence {
        for &range in ranges {
            change(sequence, range);
        }
    }
}

/// Of `wanted` elements, how many the dots `left` to a step name, taking those dots.
fn take(left: &mut u64, wanted: usize) -> usize {
    let taken = count(wanted).min(*left);
    *left -= taken;
    usize::try_from(taken).unwrap_or(usize::MAX)
}

/// A number of inserted elements as a number of dots.
fn count(elements: usize) -> u64 {
    u64::try_from(elements).unwrap_or(u64::MAX)
}
