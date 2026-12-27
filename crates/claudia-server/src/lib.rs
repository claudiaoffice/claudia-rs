//! The claudia program (Taiga #1041, D3080): one device, which keeps replicas in its data folder, serves the web
//! build and its windows' `WebSocket`s, and connects to other devices. The only crate with async code, the network
//! and the clock; the kernel (`claudia-core`) does none of these.

#[cfg(test)]
#[path = "../tests/claudia_file/mod.rs"]
mod claudia_file;
pub mod connection;
pub mod documents;
mod error;
pub mod host;
pub mod people_records;
pub mod program;
pub mod sign_in;
#[cfg(test)]
#[path = "../tests/signing_in/mod.rs"]
mod signing_in;
mod web;
mod window;

pub use error::Error;
