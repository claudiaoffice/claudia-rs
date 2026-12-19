//! What a lock session leaves when it ends (P2P design, decision 26): its result, and which dot each new character
//! takes (D3120).

use super::{Session, Slot, extend};
use crate::replication::{Dot, DotRange, Primitive, Primitives};

impl Session {
    /// What the session leaves (P2P design, decision 26): one insert for each stretch of new characters, after the kept
    /// character before it (removed or not) or the character before the stretch, and at most one delete, of the kept
    /// characters removed. Characters typed and deleted again leave nothing.
    #[must_use]
    pub fn result(&self) -> Primitives {
        let mut primitives = Vec::new();
        let mut removed: Vec<DotRange> = Vec::new();
        let mut after = self.left;
        let mut new_characters = String::new();
        for slot in &self.locked_text.slots {
            match *slot {
                Slot::New { character, .. } => new_characters.push(character),
                Slot::Kept { id, removed: gone, .. } => {
                    self.flush(&mut primitives, after, &mut new_characters);
                    if gone {
                        extend(&mut removed, id);
                    }
                    after = Some(id);
                }
            }
        }
        self.flush(&mut primitives, after, &mut new_characters);
        if !removed.is_empty() {
            primitives.push(Primitive::Delete {
                sequence: self.text.clone(),
                ranges: removed,
            });
        }
        Primitives(primitives)
    }

    /// Which dot each new character takes when the result is the step `first` names (D3120): the new characters in the
    /// order they stand, each by its local number, the k-th taking the counter of `first` plus k, as the result's
    /// inserts name them ([`Primitive::Insert`]).
    pub(crate) fn names(&self, first: Dot) -> Vec<(u64, Dot)> {
        self.locked_text
            .slots
            .iter()
            .filter_map(|slot| match *slot {
                Slot::New { local, .. } => Some(local),
                Slot::Kept { .. } => None,
            })
            .zip(first.counter..)
            .map(|(local, counter)| {
                (
                    local,
                    Dot {
                        opening: first.opening,
                        counter,
                    },
                )
            })
            .collect()
    }

    /// Ends the stretch of new characters `new_characters`, if any, as an insert after `after`.
    fn flush(&self, primitives: &mut Vec<Primitive>, after: Option<Dot>, new_characters: &mut String) {
        if !new_characters.is_empty() {
            primitives.push(Primitive::Insert {
                sequence: self.text.clone(),
                after,
                text: std::mem::take(new_characters),
            });
        }
    }
}
