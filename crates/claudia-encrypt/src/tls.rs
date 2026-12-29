//! TLS 1.3 between two devices (D3187): each shows its device key and proves that it has it. There are no certificates and
//! no authority: the device id is the hash of the key, and whoever connects says which id they expect.

use std::io;
use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{AlwaysResolvesClientRawPublicKeys, Resumption};
use rustls::crypto::{CryptoProvider, aws_lc_rs as methods, verify_tls13_signature_with_raw_key};
use rustls::pki_types::{
    CertificateDer, PrivateKeyDer, PrivateSec1KeyDer, ServerName, SubjectPublicKeyInfoDer, UnixTime,
};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::{AlwaysResolvesServerRawPublicKeys, NoServerSessionStorage};
use rustls::sign::CertifiedKey;
use rustls::version::TLS13;
use rustls::{
    CertificateError, ClientConfig, CommonState, DigitallySignedStruct, DistinguishedName, ServerConfig,
    SignatureScheme,
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_rustls::{TlsAcceptor, TlsConnector, TlsStream};

use crate::device::{ConnectionSecret, DeviceId, DeviceKey};
use crate::{PUBLIC_KEY, sha256};

/// What both ends say they speak (ALPN), so that nothing else that speaks TLS is taken for claudia. The versions of the
/// protocol between devices are told apart inside.
const PROTOCOL: &[u8] = b"claudia";

/// What the secret of a connection is exported for (RFC 8446, 7.5).
const EXPORTED_FOR: &[u8] = b"EXPORTER-claudia connection";

/// What stands before the point of a P-384 public key in its X.509 form (RFC 5480): the only one we take.
const KEY_FORM: [u8; 23] = [
    0x30, 0x76, 0x30, 0x10, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x05, 0x2b, 0x81, 0x04, 0x00,
    0x22, 0x03, 0x62, 0x00,
];

/// A connection over which nobody can read or change what is sent, to a device that has proved its id.
#[derive(Debug)]
pub struct SecureConnection<S> {
    /// To send and receive on.
    pub stream: TlsStream<S>,
    /// The device at the other end. Whether it is the one meant is for the caller to say.
    pub device: DeviceId,
    /// What both ends have, and no other connection.
    pub secret: ConnectionSecret,
}

/// Why a stream could not be secured.
#[derive(Debug)]
pub enum NotSecured {
    /// The other end is no device that proves who it is: it showed the key of a device without having it, or no key.
    KeyNotProved,
    /// It speaks something else than claudia does.
    NotClaudia,
    /// The bytes stopped: the other end went, or the network broke.
    Broken(io::Error),
}

impl std::fmt::Display for NotSecured {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KeyNotProved => formatter.write_str("the other end proved no device key"),
            Self::NotClaudia => formatter.write_str("the other end does not speak claudia's protocol"),
            Self::Broken(error) => write!(formatter, "the connection broke: {error}"),
        }
    }
}

impl std::error::Error for NotSecured {}

impl From<io::Error> for NotSecured {
    /// `rustls` hands its own errors on inside those of the stream.
    fn from(error: io::Error) -> Self {
        let inner = error.get_ref().and_then(|error| error.downcast_ref::<rustls::Error>());
        match inner {
            Some(rustls::Error::InvalidCertificate(_) | rustls::Error::NoCertificatesPresented) => Self::KeyNotProved,
            Some(_) => Self::NotClaudia,
            None => Self::Broken(error),
        }
    }
}

/// Secures `stream`, which this device, of the key `key`, dialled. That it returns doesn't say that the listener takes this
/// device: that shows when something comes back. It has no time limit of its own.
///
/// # Errors
///
/// When the other end proves no device key, speaks something else, or the connection breaks.
pub async fn dial_securely<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    key: &DeviceKey,
) -> Result<SecureConnection<S>, NotSecured> {
    let connector = TlsConnector::from(Arc::new(client_config(key)?));
    let stream = connector.connect(nobodys_name(), stream).await?;
    let secret = stream.get_ref().1.export_keying_material([0; 32], EXPORTED_FOR, None);
    secure(TlsStream::from(stream), secret)
}

/// Secures `stream`, which another device dialled to this one, of the key `key`. It has no time limit of its own.
///
/// # Errors
///
/// As [`dial_securely`].
pub async fn listen_securely<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    key: &DeviceKey,
) -> Result<SecureConnection<S>, NotSecured> {
    let stream = TlsAcceptor::from(Arc::new(server_config(key)?)).accept(stream).await?;
    let secret = stream.get_ref().1.export_keying_material([0; 32], EXPORTED_FOR, None);
    secure(TlsStream::from(stream), secret)
}

fn secure<S>(stream: TlsStream<S>, secret: Result<[u8; 32], rustls::Error>) -> Result<SecureConnection<S>, NotSecured> {
    let secret = ConnectionSecret::exported(secret.map_err(io::Error::other)?);
    let state: &CommonState = stream.get_ref().1;
    if state.alpn_protocol() != Some(PROTOCOL) {
        return Err(NotSecured::NotClaudia);
    }
    let shown = state.peer_certificates().and_then(<[_]>::first);
    let device = shown.and_then(device_of).ok_or(NotSecured::KeyNotProved)?;
    Ok(SecureConnection { stream, device, secret })
}

/// TLS asks a dialler for the name of whom it dials. We have none, and an address is never sent.
fn nobodys_name() -> ServerName<'static> {
    ServerName::IpAddress(std::net::Ipv4Addr::UNSPECIFIED.into())
}

/// The id of the device that showed `key`; `None` when it is not a key as ours are.
fn device_of(key: &CertificateDer<'_>) -> Option<DeviceId> {
    let point: &[u8; PUBLIC_KEY] = key.strip_prefix(&KEY_FORM)?.try_into().ok()?;
    (point[0] == 4).then(|| DeviceId(sha256(point)))
}

/// The one set of methods (D3192): TLS 1.3 with AES-256-GCM, keys agreed on P-384.
fn provider() -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        cipher_suites: vec![methods::cipher_suite::TLS13_AES_256_GCM_SHA384],
        kx_groups: vec![methods::kx_group::SECP384R1],
        ..methods::default_provider()
    })
}

/// `key` as TLS shows it, and signs with it.
fn certified(key: &DeviceKey) -> io::Result<Arc<CertifiedKey>> {
    let private = key.der().map_err(io::Error::other)?;
    let private = PrivateKeyDer::Sec1(PrivateSec1KeyDer::from(private.as_slice()));
    let signing = methods::sign::any_ecdsa_type(&private).map_err(io::Error::other)?;
    let shown = [&KEY_FORM[..], &key.public().0].concat();
    Ok(Arc::new(CertifiedKey::new(vec![CertificateDer::from(shown)], signing)))
}

fn client_config(key: &DeviceKey) -> io::Result<ClientConfig> {
    let provider = provider();
    let mut config = ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&TLS13])
        .map_err(io::Error::other)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(HasTheKey(provider)))
        .with_client_cert_resolver(Arc::new(AlwaysResolvesClientRawPublicKeys::new(certified(key)?)));
    config.alpn_protocols = vec![PROTOCOL.to_vec()];
    // Each connection proves both keys anew.
    config.resumption = Resumption::disabled();
    Ok(config)
}

fn server_config(key: &DeviceKey) -> io::Result<ServerConfig> {
    let provider = provider();
    let mut config = ServerConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&TLS13])
        .map_err(io::Error::other)?
        .with_client_cert_verifier(Arc::new(HasTheKey(provider)))
        .with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(certified(key)?)));
    config.alpn_protocols = vec![PROTOCOL.to_vec()];
    config.session_storage = Arc::new(NoServerSessionStorage {});
    config.send_tls13_tickets = 0;
    Ok(config)
}

/// Asks of the other end only that it shows a device key and has its private half. Any device may connect: who it is
/// stands in [`SecureConnection::device`].
#[derive(Debug)]
struct HasTheKey(Arc<CryptoProvider>);

impl HasTheKey {
    fn shows_a_key(shown: &CertificateDer<'_>) -> Result<(), rustls::Error> {
        let device = device_of(shown);
        device.map(|_| ()).ok_or(CertificateError::BadEncoding.into())
    }

    fn signed(
        &self,
        message: &[u8],
        shown: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let key = SubjectPublicKeyInfoDer::from(shown.as_ref());
        verify_tls13_signature_with_raw_key(message, &key, signature, &self.0.signature_verification_algorithms)
    }
}

/// TLS 1.2 is never spoken, so nothing of it is ever checked.
fn never_tls_1_2() -> Result<HandshakeSignatureValid, rustls::Error> {
    Err(rustls::Error::General("TLS 1.2 is not spoken".to_owned()))
}

impl ServerCertVerifier for HasTheKey {
    fn verify_server_cert(
        &self,
        shown: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Self::shows_a_key(shown).map(|()| ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        never_tls_1_2()
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        shown: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.signed(message, shown, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ECDSA_NISTP384_SHA384]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

impl ClientCertVerifier for HasTheKey {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        shown: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        Self::shows_a_key(shown).map(|()| ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        never_tls_1_2()
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        shown: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.signed(message, shown, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ECDSA_NISTP384_SHA384]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

#[cfg(any(test, feature = "testing"))]
pub(crate) mod pretending;
#[cfg(test)]
mod tests;
