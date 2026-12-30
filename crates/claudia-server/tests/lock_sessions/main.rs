//! Lock sessions in the document host (Taiga #1044; D3028, D3120): the timers, the session hand-over, one live session per
//! device that follows the window that typed last, the ends of a session, and saving it as it goes.

#[path = "../common/mod.rs"]
mod common;
#[path = "../failing_store/mod.rs"]
#[expect(dead_code, reason = "the store panics in other tests, and never here")]
mod failing_store;
#[path = "../signed_in/mod.rs"]
mod signed_in;

mod device;
mod exports;
mod failing;
mod history;
mod lost_and_apart;
mod lost_race;
mod other_waited;
mod page;
mod presence;
mod previews;
mod recovery;
mod recovery_failing;
mod saving;
mod text_events;
mod timers;
mod window_mirror;
mod windows;
