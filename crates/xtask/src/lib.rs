//! The repository's own tasks, run with `cargo xtask <task>`: the gate, and the checks it runs that no other tool
//! offers.

pub mod decisions;

pub mod coverage;
pub mod gate;
pub mod layering;
pub mod mappings;
pub mod npm_audit;
pub mod protocol;
pub mod runner;
