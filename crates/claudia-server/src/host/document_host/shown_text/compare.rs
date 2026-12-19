//! The comparison of the design skeleton's Q4: what a window holds against what it should show, as the operations of
//! one text event (D3127). A character keeps its id and its place among the others in every text (D3033), so the two
//! differ in the characters one has and the other has not; a character whose place differs all the same is taken out
//! and put back. One pass over each text.

use std::collections::HashMap;

use claudia_core::replication::PARAGRAPH_BREAK;

use super::{ShownChunk, ShownTextOperation};
use crate::host::{ProvisionalId, WindowCharId};

/// One character of a text as a window holds it, paragraph breaks included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::host) struct ShownChar {
    /// Its id as the window names it.
    pub(in crate::host) id: WindowCharId,
    /// The character; [`PARAGRAPH_BREAK`] for a break.
    pub(in crate::host) character: char,
}

/// The operations that take `held` to `should`, in order: one delete of what is gone, first, then the characters that
/// are new, each placed after the character before it in `should`, which the window holds by then.
///
/// A change touches a stretch of the text: the characters both start and end with alike are passed over first, by
/// their ids alone, so that only the stretch between pays for the comparison.
pub(in crate::host) fn compare(held: &[ShownChar], should: &[ShownChar]) -> Vec<ShownTextOperation> {
    let same = |(held, should): (&ShownChar, &ShownChar)| held.id == should.id;
    let start = held.iter().zip(should).take_while(|&pair| same(pair)).count();
    let end = held[start..]
        .iter()
        .rev()
        .zip(should[start..].iter().rev())
        .take_while(|&pair| same(pair))
        .count();
    let after = start.checked_sub(1).map(|last| should[last].id);
    compare_stretch(
        &held[start..held.len() - end],
        &should[start..should.len() - end],
        after,
    )
}

/// [`compare`] of the stretch of the text where the two differ, `after` the character before it, or none at the head.
fn compare_stretch(
    held: &[ShownChar],
    should: &[ShownChar],
    mut after: Option<WindowCharId>,
) -> Vec<ShownTextOperation> {
    let kept = kept(held, should);
    let mut operations = Vec::new();
    let gone = gone_ranges(held, &kept);
    if !gone.is_empty() {
        operations.push(ShownTextOperation::Delete { char_ranges: gone });
    }
    // Whether the last operation is an insert whose last character is `after`, which the next may extend: one pass,
    // with no count of the chunk's characters per character.
    let mut extending = false;
    for shown in should {
        if kept.contains_key(&shown.id) {
            after = Some(shown.id);
            extending = false;
            continue;
        }
        // A break is a step of its own, never typed in a session (D3121): every break has a real id.
        if shown.character == PARAGRAPH_BREAK
            && let WindowCharId::Real(paragraph) = shown.id
        {
            operations.push(ShownTextOperation::ParagraphBreak { after, paragraph });
            extending = false;
        } else if extending
            && after.is_some_and(|last| follows(last, shown.id))
            && let Some(ShownTextOperation::Insert { chunk, .. }) = operations.last_mut()
        {
            chunk.text.push(shown.character);
        } else {
            operations.push(ShownTextOperation::Insert {
                after,
                chunk: ShownChunk {
                    first: shown.id,
                    text: shown.character.to_string(),
                },
            });
            extending = true;
        }
        after = Some(shown.id);
    }
    operations
}

/// The characters `held` and `should` share at the same place among the others, each with its index in `should`: the
/// most shared characters that stand in the same order in both, a longest increasing run of their places in `held`.
/// The others shared are taken out and put back. O(n log n).
fn kept(held: &[ShownChar], should: &[ShownChar]) -> HashMap<WindowCharId, usize> {
    let in_held: HashMap<WindowCharId, usize> = held
        .iter()
        .enumerate()
        .map(|(index, shown)| (shown.id, index))
        .collect();
    // (index in `should`, place in `held`) of every shared character, in `should`'s order.
    let shared: Vec<(usize, usize)> = should
        .iter()
        .enumerate()
        .filter_map(|(index, shown)| in_held.get(&shown.id).map(|&at| (index, at)))
        .collect();
    // ends[k]: the entry of `shared` that ends the best run of length k + 1 found so far; before[i]: the entry before
    // entry i in its run.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; shared.len()];
    for (entry, &(_, at)) in shared.iter().enumerate() {
        let length = ends.partition_point(|&end| shared[end].1 < at);
        before[entry] = length.checked_sub(1).map(|previous| ends[previous]);
        if length == ends.len() {
            ends.push(entry);
        } else {
            ends[length] = entry;
        }
    }
    let mut kept = HashMap::new();
    let mut entry = ends.last().copied();
    while let Some(at) = entry {
        let index = shared[at].0;
        kept.insert(should[index].id, index);
        entry = before[at];
    }
    kept
}

/// The characters of `held` not kept, as ranges of characters standing one after the other there.
fn gone_ranges(held: &[ShownChar], kept: &HashMap<WindowCharId, usize>) -> Vec<(WindowCharId, WindowCharId)> {
    let mut ranges: Vec<(WindowCharId, WindowCharId)> = Vec::new();
    let mut open = false;
    for shown in held {
        if kept.contains_key(&shown.id) {
            open = false;
        } else if let Some(range) = ranges.last_mut().filter(|_| open) {
            range.1 = shown.id;
        } else {
            ranges.push((shown.id, shown.id));
            open = true;
        }
    }
    ranges
}

/// Whether `next` is the character counted right after `last` in the same id series.
pub(in crate::host) fn follows(last: WindowCharId, next: WindowCharId) -> bool {
    match (last, next) {
        (WindowCharId::Real(last), WindowCharId::Real(next)) => {
            last.opening == next.opening && last.counter.checked_add(1) == Some(next.counter)
        }
        (
            WindowCharId::Provisional(ProvisionalId { session, local }),
            WindowCharId::Provisional(ProvisionalId {
                session: next_session,
                local: next_local,
            }),
        ) => session == next_session && local.checked_add(1) == Some(next_local),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
