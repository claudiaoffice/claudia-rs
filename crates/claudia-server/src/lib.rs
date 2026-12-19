//! The claudia program (Taiga #1041, D3080): one device, which keeps replicas in its data folder, serves the web
//! build and its windows' `WebSocket`s, and connects to other devices. The only crate with async code, the network
//! and the clock; the kernel (`claudia-core`) does none of these.

pub mod connection;
pub mod documents;
mod error;
pub mod host;
pub mod program;
mod web;
mod window;

pub use error::Error;
