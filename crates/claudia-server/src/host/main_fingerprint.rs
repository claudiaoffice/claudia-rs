//! Main of one document as the end-to-end tests compare it across devices (Taiga #1049, D3100): its heads, what it
//! holds back, and its content as the kernel holds it, every text and id list that is not empty and every register
//! set. Two replicas that hold the same steps
//! and lock stream have one main fingerprint, in whatever order they took them in. It is read over the debug route
//! only: it holds the document's content, which no log may (coding standards §6).

use std::collections::BTreeSet;

use claudia_core::replication::{Dot, Key, Primitive, Replica, Value};
use claudia_core::storage::Store;
use serde::Serialize;

/// The version of [`MainFingerprint`]'s shape, its first field in JSON: a test that reads another knows it compares
/// something else.
pub const MAIN_FINGERPRINT_VERSION: u32 = 1;

/// Main of one document on one device: its heads, the steps it holds back, and its content as the kernel holds it,
/// each sorted: every text and id list that is not empty, and every register set. A text or register keyed by a thing
/// that was removed stays in, as the kernel holds it. The content is the kernel's, not yet the text a window is shown
/// (Taiga #1053).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MainFingerprint {
    /// [`MAIN_FINGERPRINT_VERSION`].
    pub version: u32,
    /// Main's heads.
    pub heads: Vec<Dot>,
    /// The steps of main that are pending, hidden until their claim is released: with equal heads, a lock stream not
    /// yet caught up shows here, not as different text.
    pub pending: Vec<Dot>,
    /// The removals held out of main, each with the steps it crossed (D3036).
    pub crossings: Vec<RemovalCrossing>,
    /// Each text that is not empty: its visible characters, paragraph breaks among them.
    pub texts: Vec<KeyedText>,
    /// Each id list that is not empty, such as a table's rows: its visible ids, in order.
    pub id_lists: Vec<KeyedIds>,
    /// Each register set: the value that stands.
    pub registers: Vec<KeyedValue>,
}

/// A removal held out of main, and the steps whose work it crossed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemovalCrossing {
    /// The removal's step.
    pub removal: Dot,
    /// The steps it crossed.
    pub crossed: Vec<Dot>,
}

/// A text of main and its visible characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyedText {
    /// The text's key.
    pub key: Key,
    /// Its visible characters.
    pub text: String,
}

/// An id list of main and its visible ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyedIds {
    /// The id list's key.
    pub key: Key,
    /// Its visible ids, in order.
    pub ids: Vec<Dot>,
}

/// A register of main and the value that stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyedValue {
    /// The register's key.
    pub key: Key,
    /// Its value.
    pub value: Value,
}

impl MainFingerprint {
    /// Main's fingerprint in `replica`. The content has no list of its keys, so they are read from the steps taken in:
    /// those of other branches and those held back name keys too, which are empty on main, and so left out.
    #[must_use]
    pub fn of<S: Store>(replica: &Replica<S>) -> Self {
        let main = replica.main();
        let content = main.content();
        let keys = Keys::named_in(replica);
        Self {
            version: MAIN_FINGERPRINT_VERSION,
            heads: main.heads().iter().copied().collect(),
            pending: main.pending().into_keys().collect(),
            crossings: main
                .crossings()
                .iter()
                .map(|(&removal, crossed)| RemovalCrossing {
                    removal,
                    crossed: crossed.iter().copied().collect(),
                })
                .collect(),
            texts: keys
                .texts
                .into_iter()
                .filter_map(|key| {
                    let text = content.text(&key)?.text();
                    (!text.is_empty()).then_some(KeyedText { key, text })
                })
                .collect(),
            id_lists: keys
                .id_lists
                .into_iter()
                .filter_map(|key| {
                    let list = content.id_list(&key)?;
                    let ids: Vec<Dot> = (0..list.len()).filter_map(|position| list.id_at(position)).collect();
                    (!ids.is_empty()).then_some(KeyedIds { key, ids })
                })
                .collect(),
            registers: keys
                .registers
                .into_iter()
                .filter_map(|key| {
                    let value = content.registers().value(&key)?.clone();
                    Some(KeyedValue { key, value })
                })
                .collect(),
        }
    }
}

/// The keys the steps of a replica name, by kind, sorted.
#[derive(Default)]
struct Keys {
    texts: BTreeSet<Key>,
    id_lists: BTreeSet<Key>,
    registers: BTreeSet<Key>,
}

impl Keys {
    /// The keys that the inserts and sets of the steps `replica` took in name: a text, id list or register no step
    /// inserted into or set shows nothing.
    fn named_in<S: Store>(replica: &Replica<S>) -> Self {
        let mut keys = Self::default();
        for primitive in replica.history().applied().flat_map(|step| &step.payload.0) {
            match primitive {
                Primitive::Insert { sequence, .. } => keys.texts.insert(sequence.clone()),
                Primitive::InsertIds { sequence, .. } => keys.id_lists.insert(sequence.clone()),
                Primitive::Set { register, .. } => keys.registers.insert(register.clone()),
                Primitive::Delete { .. }
                | Primitive::DeleteIds { .. }
                | Primitive::Revive { .. }
                | Primitive::ReviveIds { .. } => false,
            };
        }
        keys
    }
}

#[cfg(test)]
mod tests;
