//! The content of a replica: the containers its applied steps make (D3021, D3046).

use std::collections::BTreeMap;

use super::{Dot, DotRange, Key, Primitive, Primitives, Registers, Sequence, Step};

/// Every container of a document, by key: texts, id lists such as the rows and columns of a table, and registers.
/// Applying a step changes them and always succeeds, the same on every replica (D3023): a character or id a step
/// names that is not here is passed over. Two contents are equal when every container is.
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
    /// removal is held out (D3036). The inserts take the step's dots one after the other; what a peer's step inserts
    /// past its last dot (D3041) is passed over, so that no dot is ever used twice.
    pub(crate) fn apply(&mut self, step: &Step<Primitives>, removals: bool) {
        let mut next = step.id.counter;
        let mut left = step.last().counter - step.id.counter + 1;
        for primitive in &step.payload.0 {
            let first = Dot {
                device: step.id.device,
                counter: next,
            };
            match primitive {
                Primitive::Insert { sequence, after, text } => {
                    let mut characters: Vec<char> = text.chars().collect();
                    characters.truncate(take(&mut left, characters.len()));
                    let target = self.texts.entry(sequence.clone()).or_default();
                    target.insert(*after, first, step.lamport, &characters);
                    next = next.saturating_add(count(characters.len()));
                }
                Primitive::InsertIds { sequence, after, count } => {
                    let ids = vec![(); take(&mut left, usize::try_from(*count).unwrap_or(usize::MAX))];
                    let target = self.id_lists.entry(sequence.clone()).or_default();
                    target.insert(*after, first, step.lamport, &ids);
                    next = next.saturating_add(self::count(ids.len()));
                }
                Primitive::Delete { sequence, ranges } => delete(self.texts.get_mut(sequence), ranges),
                Primitive::DeleteIds { sequence, ranges } => {
                    if removals {
                        delete(self.id_lists.get_mut(sequence), ranges);
                    }
                }
                Primitive::Set {
                    register,
                    value,
                    replaces,
                } => self
                    .registers
                    .set(register, step.id, step.stamp(), value.clone(), replaces),
            }
        }
    }
}

/// Deletes the dots of `ranges` from `sequence`, if it is there.
fn delete<T: Clone>(sequence: Option<&mut Sequence<T>>, ranges: &[DotRange]) {
    if let Some(sequence) = sequence {
        for &range in ranges {
            sequence.delete(range);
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
