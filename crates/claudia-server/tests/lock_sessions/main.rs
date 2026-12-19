//! Lock sessions in the document host (Taiga #1044; D3028, D3120): the timers, the session hand-over, one live session per
//! device that follows the window that typed last, the ends of a session, and saving it as it goes.

#[path = "../common/mod.rs"]
mod common;

mod device;
mod lost_and_apart;
mod saving;
mod timers;
mod windows;
