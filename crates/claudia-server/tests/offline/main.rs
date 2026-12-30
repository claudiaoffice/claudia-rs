//! Offline and back (Taiga #1063): when a device counts itself apart (the design skeleton's Q1), what it keeps of where
//! its author works (Q5), and what the two devices decide when they meet again (Q3, #1099). Two document hosts in one
//! test, the link between them driven by hand (`pair`).

#[path = "../common/mod.rs"]
mod common;
#[path = "../signed_in/mod.rs"]
mod signed_in;

mod copied_while_typing;
mod exports;
mod going_apart;
mod kept_too_early;
mod locked;
mod locked_at_times;
mod locked_when_it_met;
mod meeting;
mod no_place_left;
mod page;
mod page_apart;
mod pair;
mod two_connections;
mod two_connections_apart;
mod who_else_wrote;
