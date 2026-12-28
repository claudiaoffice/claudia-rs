//! The registers of a replica, and the views that read lists and parents from them (D3021, D3049).

use std::collections::{BTreeMap, BTreeSet};

use super::{Dot, Key, PositionKey, Primitive, Register, Stamp, Value};

/// Every register of a document, by key. Ordered lists and parents are not stored on their own: a thing's place in
/// a list is a register holding a [`Value::Position`], and its parent a register holding a [`Value::Id`]. The views
/// read them with their rules: a list in key order, and parents without loops.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registers {
    registers: BTreeMap<Key, Register>,
    /// The refused sets of each register (D3042), each with the sets it would have replaced: who replaced a refused set had
    /// seen those too.
    refused: BTreeMap<Key, BTreeMap<Dot, Vec<Dot>>>,
}

impl Registers {
    /// The register `key`, if it was ever set.
    #[must_use]
    pub fn get(&self, key: &Key) -> Option<&Register> {
        self.registers.get(key)
    }

    /// The value of the register `key`.
    #[must_use]
    pub fn value(&self, key: &Key) -> Option<&Value> {
        self.get(key).and_then(Register::value)
    }

    /// The primitive that sets the register `key` to `value`, or clears it, replacing the sets that stand here.
    #[must_use]
    pub fn setting(&self, key: Key, value: Option<Value>) -> Primitive {
        let replaces = self.get(&key).map_or_default(Register::standing);
        Primitive::Set {
            register: key,
            value,
            replaces,
        }
    }

    /// The things whose register `position` holds a position key, in the order of their keys, then of their dots.
    #[must_use]
    pub fn ordered(&self, position: &str) -> Vec<Dot> {
        let mut places: Vec<(&PositionKey, Dot)> = self
            .of_property(position)
            .filter_map(|(thing, register)| match register.value() {
                Some(Value::Position(key)) => Some((key, thing)),
                _ => None,
            })
            .collect();
        places.sort();
        places.into_iter().map(|(_, thing)| thing).collect()
    }

    /// The things of [`Registers::ordered`] by `position` whose parent by `parent` is `holder`, in that order.
    #[must_use]
    pub fn children(&self, holder: Dot, parent: &str, position: &str) -> Vec<Dot> {
        self.ordered(position)
            .into_iter()
            .filter(|&thing| self.parent(thing, parent) == Some(holder))
            .collect()
    }

    /// The parent of `thing`: the thing its register `property` names. A loop of parents is broken where it is read,
    /// the same way everywhere: of the things on the loop, the one whose parent was set last (by stamp, then by its
    /// dot) reads as having none. So following parents always ends. A parent that names a thing never seen is
    /// read as it is.
    #[must_use]
    pub fn parent(&self, thing: Dot, property: &str) -> Option<Dot> {
        let (parent, _) = self.set_parent(thing, property)?;
        let mut path = vec![thing];
        let mut seen = BTreeSet::from([thing]);
        let mut at = parent;
        while seen.insert(at) {
            path.push(at);
            let Some((next, _)) = self.set_parent(at, property) else {
                return Some(parent);
            };
            at = next;
        }
        if path[0] != at {
            // `thing` only leads into a loop.
            return Some(parent);
        }
        let last_set = path
            .iter()
            .max_by_key(|&&on_loop| self.set_parent(on_loop, property).map(|(_, stamp)| (stamp, on_loop)));
        (last_set != Some(&thing)).then_some(parent)
    }

    /// Takes in a set of the register `key`, as [`Register::set`], replacing the sets that [`Registers::replaced`] gives.
    pub(crate) fn set(&mut self, key: &Key, id: Dot, stamp: Stamp, value: Option<Value>, replaces: &[Dot]) {
        let gone = self.replaced(key, replaces);
        let register = self.registers.entry(key.clone()).or_default();
        register.set(id, stamp, value, &gone);
    }

    /// Takes in a refused set of the register `key`: it changes nothing, but what replaces it replaces `replaces` (D3197).
    pub(crate) fn refuse(&mut self, key: &Key, id: Dot, replaces: &[Dot]) {
        let refused = self.refused.entry(key.clone()).or_default();
        refused.entry(id).or_default().extend(replaces);
    }

    /// The sets of the register `key` that a set naming `replaces` replaced: in place of a refused one, those that one would
    /// have replaced.
    pub(crate) fn replaced(&self, key: &Key, replaces: &[Dot]) -> Vec<Dot> {
        let Some(refused) = self.refused.get(key) else {
            return replaces.to_vec();
        };
        let mut counted = BTreeSet::new();
        let mut walked = BTreeSet::new();
        let mut walking = replaces.to_vec();
        while let Some(id) = walking.pop() {
            match refused.get(&id) {
                // A dishonest step may name itself.
                Some(before) if walked.insert(id) => walking.extend(before),
                Some(_) => {}
                None => {
                    counted.insert(id);
                }
            }
        }
        counted.into_iter().collect()
    }

    /// The parent the register `property` of `thing` names, loops and all, with the stamp of its set.
    fn set_parent(&self, thing: Dot, property: &str) -> Option<(Dot, Stamp)> {
        let register = self.get(&Key::of(thing, property))?;
        match register.value() {
            Some(&Value::Id(parent)) => register.winning().map(|(_, stamp)| (parent, stamp)),
            _ => None,
        }
    }

    /// The registers of things with `property`, by thing.
    fn of_property<'a>(&'a self, property: &'a str) -> impl Iterator<Item = (Dot, &'a Register)> {
        self.registers
            .range(Key::of_document(property)..)
            .take_while(move |(key, _)| key.property == property)
            .filter_map(|(key, register)| key.thing.map(|thing| (thing, register)))
    }
}

#[cfg(test)]
mod tests;
