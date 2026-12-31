//! Syncing between devices, headless: two and three devices in one process, connected over real sockets on 127.0.0.1
//! (`tests/devices`); their steps (Taiga #1059), their locks (Taiga #1060),
//! and a document one device has reaching the others as first replicas (Taiga #1062).
//!
//! They run on several threads, as the program does: on one, a device that waits for a slow disk holds up all the others with
//! their clocks, and connections between them close as quiet.

#[path = "../claudia_file/mod.rs"]
mod claudia_file;
#[path = "../common/mod.rs"]
mod common;
#[path = "../devices/mod.rs"]
mod devices;
#[path = "../sealed_document/mod.rs"]
mod sealed_document;
#[path = "../signed_in/mod.rs"]
mod signed_in;

mod apart;
mod first_replica;
mod invited;
mod locks;
mod network;
mod people;
mod places;
mod presence_and_previews;
mod sending;
mod steps;
