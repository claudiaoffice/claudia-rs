//! The Linux desktop client (D3321): one program for composes, computes and creates, with GNOME windows around the web UI and
//! claudia's core on threads of its own. It knows windows, and neither documents nor what the menus hold (D3320).
//!
//! What it decides is in modules that know nothing of GTK; `shell` does it.
#![cfg(target_os = "linux")]

mod app;
mod command_line;
mod destination;
mod phase;
mod shell;
mod words;

pub use command_line::CommandLine;
pub use shell::run;
