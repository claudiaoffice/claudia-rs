//! A place of a device, played by a test: it stays connected, and so is dialled for the document it says it has.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::net::SocketAddr;
use std::time::Duration;

use claudia_server::connection::wire::{Message, encode};
use claudia_server::program::DocumentId;
use tokio::io::AsyncWriteExt;
use tokio::task::JoinSet;

use super::scripted::Scripted;

/// A scripted device that stays connected as a place, and so is dialled for its document, until it is dropped.
pub(crate) struct ScriptedPlace {
    _stays: JoinSet<()>,
}

impl ScriptedPlace {
    /// Becomes a place of the device at `address`, which this one says it has `document` and listens at `port`, and stays
    /// connected.
    pub(crate) async fn new(address: SocketAddr, port: u16, document: DocumentId) -> Self {
        let mut place = Scripted::offer(address, port, document).await;
        place.send(&Message::Tags(vec![place.naming.ours(document)])).await;
        let mut stays = JoinSet::new();
        stays.spawn(async move {
            // Until the device closes: a write then fails. What it sends is left unread, as it is little.
            while place.stream.write_all(&encode(&Message::Ping)).await.is_ok() {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        });
        Self { _stays: stays }
    }
}
