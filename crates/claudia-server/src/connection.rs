//! Connections to other devices (Taiga #1059, D3160–D3164): the peer protocol's bytes, a listener, a dialler per
//! document and device address, and one task per connection that catches up and then passes steps on live.

pub mod wire;

mod caps;
mod dialling;
mod exchange;
mod kept;
mod link;

pub use caps::ListenerCaps;
pub use dialling::Connections;
pub use exchange::HELLO_WITHIN;
pub use kept::KeptCounts;
pub use link::{Ended, PING_AFTER, QUIET_AFTER};
