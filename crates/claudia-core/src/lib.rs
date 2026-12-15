//! The kernel of claudia (`claudia-core`): what every app builds on. It does no I/O and knows no app
//! (CONTRIBUTING rule 7).
//!
//! So far it holds the names of things, the example module of the `PyO3` loop (E18.0); the kernel proper arrives with
//! M1.

pub mod names;
