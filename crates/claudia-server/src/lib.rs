//! The claudia program (Taiga #1041, D3080): one device, which keeps replicas in its data folder, serves the web
//! build and its windows' `WebSocket`s, and connects to other devices. The only crate with async code, the network
//! and the clock; the kernel (`claudia-core`) does none of these.

#[cfg(test)]
#[path = "../tests/claudia_file/mod.rs"]
mod claudia_file;
pub mod connection;
pub mod documents;
#[cfg(test)]
extern crate self as claudia_server;
mod error;
mod exports;
mod held_by_token;
pub mod host;
mod imports;
#[cfg(test)]
mod logged;
#[cfg(test)]
#[path = "../tests/new_document/mod.rs"]
mod new_document;
mod office_files;
pub mod people_records;
pub mod places;
pub mod program;
pub mod sealed;
#[cfg(test)]
#[path = "../tests/sealed_document/mod.rs"]
mod sealed_document;
pub mod sign_in;
#[cfg(test)]
#[path = "../tests/signed_in/mod.rs"]
mod signed_in;
#[cfg(test)]
#[path = "../tests/signing_in/mod.rs"]
mod signing_in;
mod web;
mod window;

pub use error::{Error, UserName};
