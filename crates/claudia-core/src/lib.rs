//! The kernel of claudia (`claudia-core`): what every app builds on. It does no I/O and knows no app
//! (CONTRIBUTING rule 7).
//!
//! It holds the names of things, the example module of the `PyO3` loop (E18.0), and the replication layer of the
//! kernel proper (D3021), which grows through M1.

pub mod names;
pub mod replication;
pub mod storage;
