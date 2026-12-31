//! The replication layer (D3021): ids, steps and their causal order, and the sequences and registers steps change. It
//! knows no domain; what a step changes arrives as its payload: merge primitives (D3022).
//!
//! Every replica of a document makes steps of its own and receives the steps of the others, in any order and often
//! twice. A [`History`] holds a step back until everything its author had seen is there, so that every replica
//! delivers the same steps, each after its parents, and ends with the same version vector and heads. A [`Replica`]
//! applies each delivered step to its [`Content`]: texts and id lists, each a [`Sequence`], and [`Registers`], from
//! which views read ordered lists by [`PositionKey`] and parents. Each replica ends with the same content.
//!
//! A step is made on a [`Branch`] (D3036): main, a restored checkpoint, or a removal that crossed someone's work,
//! found by every replica alike from the steps' [`Footprint`]s. A [`BranchView`] holds what a branch's steps had seen
//! and the content they make.
//!
//! Beside the history runs the lock stream (D3032): [`LockEntry`] claims and releases of parts of a document. A step
//! that touched a part someone held, without knowing it, is [`Pending`] on every replica until the release.

mod author_branch_view;
mod branch;
mod content;
mod cut_off;
mod dot;
mod footprint;
mod footprint_index;
mod history;
mod key;
mod lock;
mod locks;
mod position_key;
mod primitive;
mod register;
mod registers;
mod replica;
mod replicated;
mod sequence;
mod session;
mod step;
mod undelivered;
mod undo;
mod version_vector;

pub use author_branch_view::{AuthorBranchView, HiddenStep};
pub use branch::{Branch, BranchView};
pub use content::Content;
pub use cut_off::{CountedPart, CutOff, WithCutOffs};
pub use dot::{Dot, NotAnOpeningId, OpeningId};
pub use footprint::{Footprint, Overlap};
pub use history::{AllowAll, History, ReplayError, Rights};
pub use key::{Key, Value};
pub use lock::{Acknowledged, LockEntry, LockKind, LockTimes};
pub use locks::{LockFloor, Pending};
pub use position_key::PositionKey;
pub use primitive::{DotRange, Primitive, Primitives};
pub use register::Register;
pub use registers::Registers;
pub use replica::{
    EndError, EndedSession, LockMark, MakeError, NotUnlocked, OpenError, ReceiveError, Received, RecoverError,
    Recovered, Replica, SaveError, UndoError,
};
pub use sequence::{PARAGRAPH_BREAK, Sequence, SequenceElement};
pub use session::{Session, SessionChar};
pub use step::{AuthorId, Payload, Stamp, Step};
pub use undo::{PassedOver, Stacks, Undone};
pub use version_vector::VersionVector;
