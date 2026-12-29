//! The other end of a connection as the tests of this module play it: a device with a key of its own, which speaks TLS and
//! says its preamble, and what a test then writes and reads.

use claudia_encrypt::{DeviceKey, dial_securely, listen_securely};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadHalf, WriteHalf, split};

use super::link::Incoming;
use super::network_bytes::NetworkBytes;
use super::wire::{ConnectionEnd, DeviceId, DocumentNaming, preamble};

/// Bytes both ways, whatever carries them.
pub(super) trait Bytes: AsyncRead + AsyncWrite + Unpin + Send {}
impl<S: AsyncRead + AsyncWrite + Unpin + Send> Bytes for S {}

/// A device of a test, always the same for one `number`.
pub(super) fn device_key(number: u8) -> DeviceKey {
    DeviceKey::of_private(&[number; claudia_encrypt::PRIVATE_KEY]).unwrap()
}

/// The played end of a connection that is secure.
pub(super) struct PlayedEnd {
    pub(super) incoming: Incoming<ReadHalf<Box<dyn Bytes>>>,
    pub(super) writer: WriteHalf<Box<dyn Bytes>>,
    /// How it names documents.
    pub(super) naming: DocumentNaming,
    /// The device at the other end.
    pub(super) device: DeviceId,
}

impl PlayedEnd {
    /// The end `end` of the connection on `stream`, as the device of `key`: secure, and nothing said yet.
    pub(super) async fn secure(stream: impl Bytes + 'static, end: ConnectionEnd, key: &DeviceKey) -> Self {
        let bytes = NetworkBytes::new(stream);
        let seen = bytes.seen();
        let secured = match end {
            ConnectionEnd::Dialler => dial_securely(bytes, key).await,
            ConnectionEnd::Listener => listen_securely(bytes, key).await,
        }
        .unwrap();
        let (reader, writer) = split(Box::new(secured.stream) as Box<dyn Bytes>);
        Self {
            incoming: Incoming::new(reader, seen),
            writer,
            naming: DocumentNaming::new(end, secured.secret),
            device: secured.device,
        }
    }

    /// As [`secure`](Self::secure), the preambles exchanged too.
    pub(super) async fn meet(stream: impl Bytes + 'static, end: ConnectionEnd, key: &DeviceKey) -> Self {
        let mut played = Self::secure(stream, end, key).await;
        // The other end may have closed already: what it said before is still to be read.
        let _ = played.writer.write_all(&preamble()).await;
        let _ = played.writer.flush().await;
        played.incoming.preamble().await.unwrap();
        played
    }
}
