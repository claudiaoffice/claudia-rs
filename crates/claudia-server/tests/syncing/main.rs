//! Syncing between devices, headless: two and three devices in one process, connected over real sockets on 127.0.0.1
//! (`tests/devices`); their steps (Taiga #1059) and their locks (Taiga #1060).

#[path = "../common/mod.rs"]
mod common;
#[path = "../devices/mod.rs"]
mod devices;

mod apart;
mod locks;
mod presence_and_previews;
mod steps;
