//! The replication layer (D3021): ids, steps and their causal order. It knows no domain; what a step changes arrives
//! as its payload, which the layer reads only for the number of dots it uses.
//!
//! Every replica of a document makes steps of its own and receives the steps of the others, in any order and often
//! twice. A [`History`] holds a step back until everything its author had seen is there, so that every replica
//! delivers the same steps, each after its parents, and ends with the same version vector and heads.

mod dot;
mod history;
mod step;
mod version_vector;

pub use dot::{DeviceId, Dot};
pub use history::{AllowAll, History, ReplayError, Rights};
pub use step::{AuthorId, Payload, Stamp, Step};
pub use version_vector::VersionVector;
