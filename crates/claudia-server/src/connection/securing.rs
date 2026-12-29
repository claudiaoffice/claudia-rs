//! TLS around a connection, before anything of claudia's own protocol is said (D3160, D3187): from then on nobody in between
//! can read or change it, and each end knows which device the other is. A claudia before 1.0 speaks in the clear: it is told
//! the version, as it would be by one of its own kind, and nothing else.

use std::io;

use claudia_encrypt::{DeviceKey, NotSecured, SecureConnection, dial_securely, listen_securely};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::link::Ended;
use super::network_bytes::NetworkBytes;
use super::wire::{ClosingReason, preamble};

/// Why no secure connection came about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refused {
    /// The other end showed the key of a device without having it, or none: it is not who it says.
    KeyNotProved,
    /// It is a claudia before 1.0.
    Older,
    /// It speaks something else, as a web server does.
    NotClaudia,
    /// The bytes stopped.
    Broken,
}

impl From<NotSecured> for Refused {
    fn from(error: NotSecured) -> Self {
        match error {
            NotSecured::KeyNotProved => Self::KeyNotProved,
            NotSecured::NotClaudia => Self::NotClaudia,
            NotSecured::Broken(_) => Self::Broken,
        }
    }
}

impl From<Refused> for Ended {
    /// No closing was sent: there was nothing to send it on.
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::KeyNotProved => Self::Closed(ClosingReason::NoPlace),
            Refused::Older => Self::Closed(ClosingReason::Version),
            Refused::NotClaudia => Self::Closed(ClosingReason::Malformed),
            Refused::Broken => Self::Broken,
        }
    }
}

/// Secures the connection on `bytes`, which this device, of the key `key`, dialled. It has no time limit of its own.
///
/// # Errors
///
/// Why it could not be secured.
pub(super) async fn as_dialler<S: AsyncRead + AsyncWrite + Unpin>(
    bytes: NetworkBytes<S>,
    key: &DeviceKey,
) -> Result<SecureConnection<NetworkBytes<S>>, Refused> {
    let seen = bytes.seen();
    dial_securely(bytes, key).await.map_err(|error| {
        // It said its preamble at once, without waiting for ours.
        if seen.began_in_the_clear() {
            Refused::Older
        } else {
            error.into()
        }
    })
}

/// Secures the connection on `bytes`, which another device dialled to this one, of the key `key`. It has no time limit of
/// its own.
///
/// # Errors
///
/// Why it could not be secured. An older claudia was told the version.
pub(super) async fn as_listener<S: AsyncRead + AsyncWrite + Unpin>(
    mut bytes: NetworkBytes<S>,
    key: &DeviceKey,
) -> Result<SecureConnection<NetworkBytes<S>>, Refused> {
    // Looked at before TLS answers: an older claudia could make nothing of what TLS says when it gives up.
    if bytes.is_in_the_clear().await.map_err(|_| Refused::Broken)? {
        // Whatever goes wrong, it is refused all the same.
        let _ = say_and_let_go(bytes, &preamble()).await;
        return Err(Refused::Older);
    }
    Ok(listen_securely(bytes, key).await?)
}

/// Says `last` on `stream`, and reads what the other end sends until it closes: dropping a connection with bytes unread resets
/// it, and the other end may lose what was said last (D3186). It has no time limit of its own.
pub(super) async fn say_and_let_go<S: AsyncRead + AsyncWrite + Unpin>(mut stream: S, last: &[u8]) -> io::Result<()> {
    stream.write_all(last).await?;
    stream.shutdown().await?;
    let mut unread = [0; 1024];
    while stream.read(&mut unread).await? > 0 {}
    Ok(())
}

#[cfg(test)]
mod tests;
