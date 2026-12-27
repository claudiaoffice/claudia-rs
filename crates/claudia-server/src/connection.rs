//! Connections to other devices (Taiga #1059, D3160–D3164): the peer protocol's bytes, a listener, the diallers, and one task
//! per connection: a place connection (D3202), or one that carries a document, catches up and then passes steps on live.

pub mod wire;

mod caps;
mod dialling;
mod exchange;
mod kept;
mod link;
mod listening;
mod place_connection;
pub(crate) mod refusals;

pub use caps::ListenerCaps;
pub use dialling::Connections;
pub use exchange::HELLO_WITHIN;
pub use kept::KeptCounts;
pub use link::{Ended, PING_AFTER, QUIET_AFTER};
