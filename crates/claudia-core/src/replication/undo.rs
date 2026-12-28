//! Undo per author and opening (D3031, D3074): the stacks, derived from the steps a branch holds, the inverse of a
//! step, and what an undo passed over (D3059).

use std::collections::{BTreeMap, BTreeSet};

use super::content::taken;
use super::{Content, Dot, DotRange, History, Key, Primitive, Primitives, Step, Value};

/// The undo and redo stacks of one author in one opening, on one branch (D3031, D3074). They are derived from the steps
/// the branch holds, so every replica with those steps has the same stacks, and a replica opened again has them too.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stacks {
    /// The steps an undo would reverse, the next one last: steps done, and redos.
    pub undo: Vec<Dot>,
    /// The steps a redo would reverse, the next one last: undos.
    pub redo: Vec<Dot>,
}

impl Stacks {
    /// The stacks that `steps` make, the steps of one author in one opening that a branch holds, in the order made.
    /// A step done goes on the undo stack and clears the redo stack; an undo moves the step it names from one stack to
    /// the other, as itself. A refused step (D3042), a step that does nothing, and an undo that names a step on
    /// neither stack change nothing. One step is one unit, a batch included; a lock session's result is one step
    /// (D3028), so one unit too.
    pub(crate) fn of<'a>(steps: impl Iterator<Item = &'a Step<Primitives>>, history: &History<Primitives>) -> Self {
        let mut stacks = Self::default();
        for step in steps.filter(|step| !history.is_refused(step.id)) {
            match step.undoes {
                None if !step.payload.0.is_empty() => {
                    stacks.undo.push(step.id);
                    stacks.redo.clear();
                }
                None => {}
                Some(reversed) => {
                    if take(&mut stacks.undo, reversed) {
                        stacks.redo.push(step.id);
                    } else if take(&mut stacks.redo, reversed) {
                        stacks.undo.push(step.id);
                    }
                }
            }
        }
        stacks
    }
}

/// What an undo or a redo did: the step it made, and the units above the one it reversed that it passed over, top
/// first, so that the window can say why they were not undone (D3059).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone<'a> {
    /// The step made: the undo, or the redo.
    pub step: &'a Step<Primitives>,
    /// The units above the one reversed whose reversal was refused, top first; empty when it reversed the top.
    pub passed_over: Vec<PassedOver>,
}

/// A unit an undo or a redo passed over (D3059): its reversal would meet steps it had not seen, so it stays on its
/// stack, and Ctrl-Z reversed a unit beneath it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassedOver {
    /// The unit: the step that would have been reversed.
    pub unit: Dot,
    /// The steps its reversal would meet: a colleague's work it would overwrite, or a unit above it, of its own
    /// author, that was passed over too and is still done.
    pub by: BTreeSet<Dot>,
}

/// The unit an undo or a redo reverses, with the primitives that reverse it, and the units above it passed over.
pub(crate) struct Reversal {
    /// The step reversed.
    pub(crate) unit: Dot,
    /// The primitives that reverse it on the branch.
    pub(crate) primitives: Primitives,
    /// The units above it passed over, top first.
    pub(crate) passed_over: Vec<PassedOver>,
}

/// Takes `step` off `stack`, searched from the top. Returns whether it was there.
fn take(stack: &mut Vec<Dot>, step: Dot) -> bool {
    let Some(index) = stack.iter().rposition(|&on| on == step) else {
        return false;
    };
    stack.remove(index);
    true
}

/// The primitives that reverse `step` on `content`, the content of the branch it is undone on, in reverse order (a
/// batch inverts in reverse order). Inserted characters and ids are deleted; a delete is revived; a revive is deleted
/// again by the new step; a register is set back to the value its author saw before, replacing what stands now.
/// A removal `held_out` of the branch removed nothing there, so it revives nothing: else its redo, having seen the
/// work it crossed, would remove that work (D3058). `set_by` finds a step by its id, to read the value it set, and says whether
/// it is applied on the branch.
pub(crate) fn inverse<'a>(
    step: &Step<Primitives>,
    held_out: bool,
    content: &Content,
    set_by: impl Fn(Dot) -> Option<(&'a Step<Primitives>, bool)>,
) -> Primitives {
    let mut inverse = Vec::new();
    let mut registers = BTreeSet::new();
    let mut next = step.id.counter;
    let mut inserted = Vec::new();
    for taken in taken(step) {
        let first = next;
        next = next.saturating_add(u64::try_from(taken).unwrap_or(u64::MAX));
        inserted.push((taken > 0).then(|| DotRange {
            opening: step.id.opening,
            first,
            last: next - 1,
        }));
    }
    for (primitive, inserted) in step.payload.0.iter().zip(inserted) {
        let reversed = match primitive {
            Primitive::Insert { sequence, .. } => inserted.map(|range| Primitive::Delete {
                sequence: sequence.clone(),
                ranges: vec![range],
            }),
            Primitive::InsertIds { sequence, .. } => inserted.map(|range| Primitive::DeleteIds {
                sequence: sequence.clone(),
                ranges: vec![range],
            }),
            Primitive::Delete { sequence, ranges } => Some(Primitive::Revive {
                sequence: sequence.clone(),
                ranges: ranges.clone(),
                of: step.id,
            }),
            Primitive::DeleteIds { .. } if held_out => None,
            Primitive::DeleteIds { sequence, ranges } => Some(Primitive::ReviveIds {
                sequence: sequence.clone(),
                ranges: ranges.clone(),
                of: step.id,
            }),
            Primitive::Revive { sequence, ranges, .. } => Some(Primitive::Delete {
                sequence: sequence.clone(),
                ranges: ranges.clone(),
            }),
            Primitive::ReviveIds { sequence, ranges, .. } => Some(Primitive::DeleteIds {
                sequence: sequence.clone(),
                ranges: ranges.clone(),
            }),
            // A step that sets one register twice is set back once, to what its author saw before the first.
            Primitive::Set { register, replaces, .. } => registers.insert(register.clone()).then(|| {
                content
                    .registers()
                    .setting(register.clone(), before(register, replaces, &set_by))
            }),
        };
        inverse.extend(reversed);
    }
    inverse.reverse();
    Primitives(inverse)
}

/// The value of the register `register` before a set that replaced the sets of `replaces`: the value of the one that
/// stood with the greatest stamp, as the register reads it (D3037), or none. A set that is not applied any more, as it was
/// refused since or came with a merge that was (D3197), gives way to those it had replaced itself.
fn before<'a>(
    register: &Key,
    replaces: &[Dot],
    set_by: impl Fn(Dot) -> Option<(&'a Step<Primitives>, bool)>,
) -> Option<Value> {
    let mut stood = BTreeMap::new();
    let mut walked = BTreeSet::new();
    let mut walking = replaces.to_vec();
    while let Some(id) = walking.pop() {
        let Some((step, applied)) = set_by(id).filter(|_| walked.insert(id)) else {
            continue;
        };
        let set = step.payload.0.iter().rev().find_map(|primitive| match primitive {
            Primitive::Set {
                register: set,
                value,
                replaces,
            } if set == register => Some((value, replaces)),
            _ => None,
        });
        match set {
            Some((value, _)) if applied => {
                stood.insert((step.stamp(), id), value);
            }
            Some((_, earlier)) => walking.extend(earlier),
            None => {}
        }
    }
    stood.pop_last().and_then(|(_, value)| value.clone())
}
