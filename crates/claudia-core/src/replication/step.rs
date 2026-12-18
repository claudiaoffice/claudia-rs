//! Steps (D3022, D3029): what travels between replicas.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use super::{Dot, OpeningId};

/// The user who made a step (glossary: author). An opaque number the host passes in, until users have keys (M9): drawn
/// once per author and document and kept beside the document's store, the same at every opening (D3082).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AuthorId(pub u64);

/// What a step carries besides its place in the history: its command and the command lowered into merge primitives
/// (D3022). The replication layer never reads a command; of the payload it needs only the number of dots it uses
/// (D3041).
pub trait Payload {
    /// How many dots the step uses: one per character of an inserted step chunk, one for most other changes.
    fn span(&self) -> NonZeroU32;
}

/// One command as it happened in a document (glossary: step), made and checked on its author's device (D3023).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step<P> {
    /// The step's first dot. A step that uses several dots, such as an inserted step chunk, uses this one and the ones
    /// after it, up to [`Step::last`].
    pub id: Dot,
    /// Who made it.
    pub author: AuthorId,
    /// When it was made on its author's device, in whole seconds of UTC since 1970: for people only, never for order
    /// (D3022).
    pub time: u64,
    /// The heads its author had seen when making it: the last dot of each step no other step it had seen follows
    /// (D3029). Its causal past.
    pub parents: Vec<Dot>,
    /// The branch it was made on (D3036, D3055): the id of the branch's first step, which is the step's own id when it
    /// starts a branch, its parents then being where the branch starts. Main's first step is the creating step, which
    /// has no parents.
    pub branch: Dot,
    /// The step it reverses, if it is an undo (D3031): `None` for a step done. A redo is an undo of an undo. It is the
    /// author's claim; the undo stacks pass over one that names no step on them.
    pub undoes: Option<Dot>,
    /// Its Lamport timestamp, one for the whole step: greater than that of every step its author had seen (D3029,
    /// D3043).
    pub lamport: u64,
    /// Its command and what the command lowers into.
    pub payload: P,
}

impl<P: Payload> Step<P> {
    /// The last dot the step uses. A step from a peer that would count past the last counter ends at it.
    #[must_use]
    pub fn last(&self) -> Dot {
        let dots_after_the_first = u64::from(self.payload.span().get()) - 1;
        Dot {
            opening: self.id.opening,
            counter: self.id.counter.saturating_add(dots_after_the_first),
        }
    }
}

impl<P> Step<P> {
    /// Whether it is a creating step (D3055): the first step of a document, after nothing, starting main.
    #[must_use]
    pub fn is_creating(&self) -> bool {
        self.parents.is_empty() && self.branch == self.id
    }

    /// Where the step stands in the order every replica agrees on: by Lamport timestamp, then by opening (D3033,
    /// D3037). A step always stands after its parents.
    #[must_use]
    pub fn stamp(&self) -> Stamp {
        Stamp {
            lamport: self.lamport,
            opening: self.id.opening,
        }
    }
}

/// The place of a step in the total order every replica agrees on, which extends the order of the steps' parents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Stamp {
    /// The step's Lamport timestamp, which orders first.
    pub lamport: u64,
    /// The opening that made the step, which orders steps with the same timestamp.
    pub opening: OpeningId,
}
