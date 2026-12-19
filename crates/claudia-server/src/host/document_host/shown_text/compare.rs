//! The comparison of the design skeleton's Q4: what a window holds against what it should show, as the operations of
//! one text event (D3127). A character keeps its id and its place among the others in every text (D3033), so the two
//! differ in the characters one has and the other has not; a character whose place differs all the same is taken out
//! and put back. One pass over each text.

use std::collections::HashMap;

use claudia_core::replication::{Dot, PARAGRAPH_BREAK};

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
pub(in crate::host) fn compare(held: &[ShownChar], should: &[ShownChar]) -> Vec<ShownTextOperation> {
    let kept = kept(held, should);
    let mut operations = Vec::new();
    let gone = gone_ranges(held, &kept);
    if !gone.is_empty() {
        operations.push(ShownTextOperation::Delete { char_ranges: gone });
    }
    let mut after: Option<WindowCharId> = None;
    for shown in should {
        if kept.contains_key(&shown.id) {
            after = Some(shown.id);
            continue;
        }
        if shown.character == PARAGRAPH_BREAK {
            let WindowCharId::Real(paragraph) = shown.id else {
                // A break is a step of its own, never typed in a session (D3121): no provisional break exists.
                continue;
            };
            operations.push(ShownTextOperation::ParagraphBreak { after, paragraph });
        } else if let Some(ShownTextOperation::Insert { chunk, .. }) = operations.last_mut()
            && after.is_some_and(|last| follows(last, shown.id))
            && last_of(chunk) == after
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
        }
        after = Some(shown.id);
    }
    operations
}

/// The characters `held` and `should` share at the same place among the others, each with its index in `should`. Of
/// two shared characters in another order, the later one in `held` is taken out and put back.
fn kept(held: &[ShownChar], should: &[ShownChar]) -> HashMap<WindowCharId, usize> {
    let in_held: HashMap<WindowCharId, usize> = held
        .iter()
        .enumerate()
        .map(|(index, shown)| (shown.id, index))
        .collect();
    let mut kept = HashMap::new();
    let mut last_held = None;
    for (index, shown) in should.iter().enumerate() {
        if let Some(&at) = in_held.get(&shown.id)
            && last_held.is_none_or(|last| at > last)
        {
            kept.insert(shown.id, index);
            last_held = Some(at);
        }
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

/// The id of the last character of `chunk`.
fn last_of(chunk: &ShownChunk) -> Option<WindowCharId> {
    let more = u64::try_from(chunk.text.chars().count().checked_sub(1)?).ok()?;
    Some(match chunk.first {
        WindowCharId::Real(dot) => WindowCharId::Real(Dot {
            opening: dot.opening,
            counter: dot.counter.checked_add(more)?,
        }),
        WindowCharId::Provisional(ProvisionalId { session, local }) => WindowCharId::Provisional(ProvisionalId {
            session,
            local: local.checked_add(more)?,
        }),
    })
}

#[cfg(test)]
mod tests;
