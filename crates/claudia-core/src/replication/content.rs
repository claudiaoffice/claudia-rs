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

    /// The first dot of `named` that is not here, tombstones counting as here; `None` when every one is.
    pub(crate) fn first_missing(&self, named: &NamedRange<'_>) -> Option<Dot> {
        if named.in_text {
            first_missing(self.texts.get(named.sequence), named.range)
        } else {
            first_missing(self.id_lists.get(named.sequence), named.range)
        }
    }

    /// `primitives`, a reversal, without the characters and ids that are not here, and without what names nothing else: what was
    /// made on a merge refused since has no place (D3197).
    pub(crate) fn without_missing(&self, primitives: Primitives) -> Primitives {
        let kept = primitives
            .0
            .into_iter()
            .filter_map(|mut primitive| match &mut primitive {
                Primitive::Delete { sequence, ranges } | Primitive::Revive { sequence, ranges, .. } => {
                    *ranges = parts_here(self.texts.get(sequence), ranges);
                    (!ranges.is_empty()).then_some(primitive)
                }
                Primitive::DeleteIds { sequence, ranges } | Primitive::ReviveIds { sequence, ranges, .. } => {
                    *ranges = parts_here(self.id_lists.get(sequence), ranges);
                    (!ranges.is_empty()).then_some(primitive)
                }
                Primitive::Insert { .. } | Primitive::InsertIds { .. } | Primitive::Set { .. } => Some(primitive),
            });
        Primitives(kept.collect())
    }

    /// Applies the primitives of `step`, in order, its removals (`DeleteIds`) only when `removals` is true: a crossed
    /// removal is held out (D3036). Its sets stand at `lamport`: the step's own, or later for a step that was pending
    /// (P2P design, decision 25). The inserts take the step's dots one after the other; what a peer's step inserts
    /// past its last dot (D3041) is passed over, so that no dot is ever used twice.
    pub(crate) fn apply(&mut self, step: &Step<Primitives>, removals: bool, lamport: u64) {
        self.apply_as(step, removals, lamport, false);
    }

    /// Applies the refused step `step`: what it inserts is inserted and deleted at once, so that what others wrote beside it
    /// before it was refused has its place, and a set of it gives way to those it replaced; nothing else of it counts (D3197).
    pub(crate) fn apply_refused(&mut self, step: &Step<Primitives>) {
        self.apply_as(step, false, step.lamport, true);
    }

    fn apply_as(&mut self, step: &Step<Primitives>, removals: bool, lamport: u64, refused: bool) {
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
            let inserted = DotRange {
                opening: first.opening,
                first: first.counter,
                last: next.saturating_add(count(taken)).saturating_sub(1),
            };
            match primitive {
                Primitive::Insert { sequence, after, text } => {
                    let characters: Vec<char> = text.chars().take(taken).collect();
                    let target = self.texts.entry(sequence.clone()).or_default();
                    target.insert(*after, first, step.lamport, &characters);
                    if refused {
                        target.delete(inserted, step.id);
                    }
                }
                Primitive::InsertIds { sequence, after, .. } => {
                    let target = self.id_lists.entry(sequence.clone()).or_default();
                    target.insert(*after, first, step.lamport, &vec![(); taken]);
                    if refused {
                        target.delete(inserted, step.id);
                    }
                }
                Primitive::Set { register, replaces, .. } if refused => {
                    self.registers.refuse(register, step.id, replaces);
                }
                _ if refused => {}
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

/// Elements of a sequence a primitive names (Taiga #1115): the dots `range` of the text, or of the id list,
/// `sequence`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NamedRange<'a> {
    sequence: &'a Key,
    in_text: bool,
    range: DotRange,
}

impl NamedRange<'_> {
    /// Whether every one of its dots is among `dots`.
    pub(crate) fn is_within(&self, dots: DotRange) -> bool {
        self.range.opening == dots.opening && dots.first <= self.range.first && self.range.last <= dots.last
    }
}

/// The elements of sequences that `primitives` name: the one each insert goes after, and those each delete and revive
/// changes. Every one must be created by a step in the parents' past of the step that names it, or a replica that
/// receives the step first changes nothing where another changes something.
pub(crate) fn named_ranges(primitives: &Primitives) -> Vec<NamedRange<'_>> {
    let mut named = Vec::new();
    for primitive in &primitives.0 {
        let (sequence, in_text, ranges) = match primitive {
            Primitive::Insert { sequence, after, .. } => {
                (sequence, true, after.map(DotRange::of).into_iter().collect())
            }
            Primitive::InsertIds { sequence, after, .. } => {
                (sequence, false, after.map(DotRange::of).into_iter().collect())
            }
            Primitive::Delete { sequence, ranges } | Primitive::Revive { sequence, ranges, .. } => {
                (sequence, true, ranges.clone())
            }
            Primitive::DeleteIds { sequence, ranges } | Primitive::ReviveIds { sequence, ranges, .. } => {
                (sequence, false, ranges.clone())
            }
            Primitive::Set { .. } => continue,
        };
        named.extend(ranges.into_iter().map(|range| NamedRange {
            sequence,
            in_text,
            range,
        }));
    }
    named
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

/// The first dot of `range` not in `sequence`, if it is there; else the first of `range`, unless it is empty.
fn first_missing<T: Clone>(sequence: Option<&Sequence<T>>, range: DotRange) -> Option<Dot> {
    match sequence {
        Some(sequence) => sequence.first_missing(range),
        None => (range.first <= range.last).then(|| range.first_dot()),
    }
}

/// The parts of `ranges` whose dots are in `sequence`.
fn parts_here<T: Clone>(sequence: Option<&Sequence<T>>, ranges: &[DotRange]) -> Vec<DotRange> {
    let mut parts = Vec::new();
    for &range in ranges {
        let mut left = range;
        while let Some(missing) = first_missing(sequence, left) {
            if left.first < missing.counter {
                parts.push(DotRange {
                    last: missing.counter - 1,
                    ..left
                });
            }
            left.first = missing.counter.saturating_add(1);
        }
        if left.first <= left.last {
            parts.push(left);
        }
    }
    parts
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
