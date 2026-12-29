//! A device that says it is another, for tests only: behind the feature `testing`, which only dev-dependencies turn on. No
//! program calls it.

use std::io;
use std::sync::Arc;

use rustls::server::AlwaysResolvesServerRawPublicKeys;
use rustls::sign::CertifiedKey;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_rustls::TlsAcceptor;

use super::{certified, server_config};
use crate::device::DeviceKey;

/// The device `key` says it is `shown`: it shows that one's public key and signs with its own.
pub(super) fn pretending(key: &DeviceKey, shown: &DeviceKey) -> io::Result<Arc<CertifiedKey>> {
    let mut pretending = Arc::unwrap_or_clone(certified(key)?);
    pretending.cert.clone_from(&certified(shown)?.cert);
    Ok(Arc::new(pretending))
}

/// Listens on `stream` as the device of `key`, which says that it is `shown`, but has only that one's public key.
///
/// # Errors
///
/// Always, when the dialler checks who is there.
pub async fn listen_pretending<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    key: &DeviceKey,
    shown: &DeviceKey,
) -> io::Result<()> {
    let mut config = server_config(key)?;
    config.cert_resolver = Arc::new(AlwaysResolvesServerRawPublicKeys::new(pretending(key, shown)?));
    TlsAcceptor::from(Arc::new(config)).accept(stream).await.map(drop)
}
