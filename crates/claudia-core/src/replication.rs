//! The replication layer (D3021): ids, steps and their causal order, and the containers steps change. It knows no
//! domain; what a step changes arrives as its payload: merge primitives (D3022).
//!
//! Every replica of a document makes steps of its own and receives the steps of the others, in any order and often
//! twice. A [`History`] holds a step back until everything its author had seen is there, so that every replica
//! delivers the same steps, each after its parents, and ends with the same version vector and heads. A [`Replica`]
//! applies each delivered step to its content, so far one [`Sequence`] of characters, and ends with the same text.

mod dot;
mod history;
mod position_key;
mod primitive;
mod replica;
mod sequence;
mod step;
mod version_vector;

pub use dot::{DeviceId, Dot};
pub use history::{AllowAll, History, ReplayError, Rights};
pub use position_key::PositionKey;
pub use primitive::{DotRange, Primitive, Primitives};
pub use replica::Replica;
pub use sequence::{PARAGRAPH_MARKER, Sequence};
pub use step::{AuthorId, Payload, Stamp, Step};
pub use version_vector::VersionVector;
