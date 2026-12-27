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

/// Secures `stream`, which this device, of the key `key`, dialled. That it returns doesn't say that the listener takes this
/// device: that shows when something comes back. It has no time limit of its own.
///
/// # Errors
///
/// When the other end proves no device key, speaks something else, or the connection breaks.
pub async fn dial_securely<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    key: &DeviceKey,
) -> io::Result<SecureConnection<S>> {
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
) -> io::Result<SecureConnection<S>> {
    let stream = TlsAcceptor::from(Arc::new(server_config(key)?)).accept(stream).await?;
    let secret = stream.get_ref().1.export_keying_material([0; 32], EXPORTED_FOR, None);
    secure(TlsStream::from(stream), secret)
}

fn secure<S>(stream: TlsStream<S>, secret: Result<[u8; 32], rustls::Error>) -> io::Result<SecureConnection<S>> {
    let secret = ConnectionSecret::exported(secret.map_err(io::Error::other)?);
    let state: &CommonState = stream.get_ref().1;
    if state.alpn_protocol() != Some(PROTOCOL) {
        return Err(refused("the other end does not speak claudia's protocol"));
    }
    let shown = state.peer_certificates().and_then(<[_]>::first);
    let device = shown
        .and_then(device_of)
        .ok_or_else(|| refused("the other end showed no device key"))?;
    Ok(SecureConnection { stream, device, secret })
}

fn refused(why: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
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

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream, duplex};

    use super::*;
    use crate::{AccessKey, ConnectionEnd};

    /// Ana's device dials Ben's over a pipe: what each end has then.
    async fn meet(
        ana: &DeviceKey,
        ben: &DeviceKey,
    ) -> (SecureConnection<DuplexStream>, SecureConnection<DuplexStream>) {
        let (one, other) = duplex(64 * 1024);
        let (dialled, listened) = tokio::join!(dial_securely(one, ana), listen_securely(other, ben));
        (dialled.unwrap(), listened.unwrap())
    }

    /// Must not break: E18.9. The key risk of a connection: a device passes for another.
    #[tokio::test]
    async fn must_not_break_each_end_knows_which_device_the_other_is() {
        let (ana, ben) = (DeviceKey::draw().unwrap(), DeviceKey::draw().unwrap());
        let (dialled, listened) = meet(&ana, &ben).await;
        assert_eq!(dialled.device, ben.id());
        assert_eq!(listened.device, ana.id());
    }

    #[tokio::test]
    async fn both_ends_share_a_secret_no_other_connection_has() {
        let (ana, ben) = (DeviceKey::draw().unwrap(), DeviceKey::draw().unwrap());
        let (dialled, listened) = meet(&ana, &ben).await;
        assert_eq!(dialled.secret, listened.secret);
        let (again, _listened) = meet(&ana, &ben).await;
        assert_ne!(again.secret, dialled.secret);
        let thesis = AccessKey::of_document(b"Thesis");
        let tag = thesis.tag(&dialled.secret, ConnectionEnd::Dialler);
        assert_eq!(tag, thesis.tag(&listened.secret, ConnectionEnd::Dialler));
    }

    /// Must not break: E18.9. The key risk of encrypting: what is sent can be read on the network.
    #[tokio::test]
    async fn must_not_break_what_is_sent_arrives_and_cannot_be_read_in_between() {
        let (ana, ben) = (DeviceKey::draw().unwrap(), DeviceKey::draw().unwrap());
        let (one, mut ana_wire) = duplex(64 * 1024);
        let (mut ben_wire, other) = duplex(64 * 1024);
        let wire = tokio::spawn(async move {
            let mut recorded = Vec::new();
            let (mut from_ana, mut from_ben) = ([0; 4096], [0; 4096]);
            loop {
                tokio::select! {
                    read = ana_wire.read(&mut from_ana) => {
                        let read = read.unwrap();
                        if read == 0 { break }
                        recorded.extend_from_slice(&from_ana[..read]);
                        ben_wire.write_all(&from_ana[..read]).await.unwrap();
                    }
                    read = ben_wire.read(&mut from_ben) => {
                        let read = read.unwrap();
                        if read == 0 { break }
                        recorded.extend_from_slice(&from_ben[..read]);
                        ana_wire.write_all(&from_ben[..read]).await.unwrap();
                    }
                }
            }
            recorded
        });
        let (dialled, listened) = tokio::join!(dial_securely(one, &ana), listen_securely(other, &ben));
        let (mut dialled, mut listened) = (dialled.unwrap(), listened.unwrap());
        dialled.stream.write_all(b"Hello Ben").await.unwrap();
        dialled.stream.flush().await.unwrap();
        let mut arrived = [0; 9];
        listened.stream.read_exact(&mut arrived).await.unwrap();
        assert_eq!(&arrived, b"Hello Ben");
        drop((dialled, listened));
        let recorded = wire.await.unwrap();
        let holds = |bytes: &[u8]| recorded.windows(bytes.len()).any(|window| window == bytes);
        assert!(recorded.len() > 500, "the handshake went by");
        assert!(!holds(b"Hello Ben"));
        assert!(!holds(&ana.id().0) && !holds(&ana.public().0), "nor who dials");
        assert!(!holds(&ben.id().0) && !holds(&ben.public().0), "nor who is dialled");
    }

    /// Somebody who speaks TLS, but not as claudia does: `change` changes what claudia's dialler would say.
    async fn stranger(change: impl FnOnce(&mut ClientConfig)) -> std::io::Result<SecureConnection<DuplexStream>> {
        let (ana, ben) = (DeviceKey::draw().unwrap(), DeviceKey::draw().unwrap());
        let mut config = client_config(&ana).unwrap();
        change(&mut config);
        let (one, other) = duplex(64 * 1024);
        let dial = async {
            let connected = TlsConnector::from(Arc::new(config)).connect(nobodys_name(), one).await;
            // Read on, so that the listener's refusal is not lost.
            if let Ok(mut stream) = connected {
                let _ = stream.read(&mut [0; 1]).await;
            }
            std::future::pending::<()>().await;
        };
        tokio::select! {
            listened = listen_securely(other, &ben) => listened,
            () = dial => unreachable!("it waits for the listener"),
        }
    }

    #[tokio::test]
    async fn a_dialler_that_does_not_speak_claudias_protocol_is_refused() {
        assert!(stranger(|_| ()).await.is_ok());
        assert!(
            stranger(|config| config.alpn_protocols = vec![b"h2".to_vec()])
                .await
                .is_err()
        );
        assert!(stranger(|config| config.alpn_protocols.clear()).await.is_err());
    }

    /// Has no key to show.
    #[derive(Debug)]
    struct NoKey;

    impl rustls::client::ResolvesClientCert for NoKey {
        fn resolve(&self, _: &[&[u8]], _: &[SignatureScheme]) -> Option<Arc<CertifiedKey>> {
            None
        }

        fn only_raw_public_keys(&self) -> bool {
            true
        }

        fn has_certs(&self) -> bool {
            false
        }
    }

    #[tokio::test]
    async fn a_dialler_that_shows_no_key_is_refused() {
        let nobody = |config: &mut ClientConfig| config.client_auth_cert_resolver = Arc::new(NoKey);
        assert!(stranger(nobody).await.is_err());
    }

    fn assert_refused_for(error: &io::Error, why: CertificateError) {
        let found = error.get_ref().and_then(|error| error.downcast_ref::<rustls::Error>());
        assert_eq!(found, Some(&rustls::Error::InvalidCertificate(why)), "{error}");
    }

    /// The device `key` says it is `shown`: it shows that one's public key and signs with its own.
    fn pretending(key: &DeviceKey, shown: &DeviceKey) -> Arc<CertifiedKey> {
        let mut pretending = Arc::unwrap_or_clone(certified(key).unwrap());
        pretending.cert = certified(shown).unwrap().cert.clone();
        Arc::new(pretending)
    }

    /// Must not break: E18.9. The key risk of a device id: knowing Ben's public key is enough to pass for Ben.
    #[tokio::test]
    async fn must_not_break_showing_a_key_without_having_it_is_refused() {
        let (ana, ben) = (DeviceKey::draw().unwrap(), DeviceKey::draw().unwrap());
        let mallory = DeviceKey::draw().unwrap();
        let as_ben = pretending(&mallory, &ben);
        let refused = stranger(|config| {
            config.client_auth_cert_resolver = Arc::new(AlwaysResolvesClientRawPublicKeys::new(as_ben.clone()));
        });
        assert_refused_for(&refused.await.unwrap_err(), CertificateError::BadSignature);

        let mut config = server_config(&mallory).unwrap();
        config.cert_resolver = Arc::new(AlwaysResolvesServerRawPublicKeys::new(as_ben));
        let (one, other) = duplex(64 * 1024);
        let listen = tokio::spawn(async move { TlsAcceptor::from(Arc::new(config)).accept(other).await.is_ok() });
        assert_refused_for(
            &dial_securely(one, &ana).await.unwrap_err(),
            CertificateError::BadSignature,
        );
        assert!(!listen.await.unwrap());
    }

    /// D3192: one set of methods, and nothing is negotiated, however well known the others are.
    #[tokio::test]
    async fn a_dialler_with_another_cipher_or_curve_is_refused() {
        let ours = provider();
        let other_cipher = CryptoProvider {
            cipher_suites: vec![methods::cipher_suite::TLS13_AES_128_GCM_SHA256],
            ..(*ours).clone()
        };
        let other_curve = CryptoProvider {
            kx_groups: vec![methods::kx_group::X25519],
            ..(*ours).clone()
        };
        for (methods, taken) in [((*ours).clone(), true), (other_cipher, false), (other_curve, false)] {
            let key = certified(&DeviceKey::draw().unwrap()).unwrap();
            let listened = stranger(|config| {
                *config = ClientConfig::builder_with_provider(Arc::new(methods))
                    .with_protocol_versions(&[&TLS13])
                    .unwrap()
                    .dangerous()
                    .with_custom_certificate_verifier(Arc::new(HasTheKey(ours.clone())))
                    .with_client_cert_resolver(Arc::new(AlwaysResolvesClientRawPublicKeys::new(key)));
                config.alpn_protocols = vec![PROTOCOL.to_vec()];
            });
            assert_eq!(listened.await.is_ok(), taken);
        }
    }

    /// Must not break: E18.9. The key risk of a device id: one key gives two ids, as its point can be written in the hybrid
    /// form too, whose first byte is 6 or 7.
    #[tokio::test]
    async fn must_not_break_a_key_shown_in_another_form_is_refused() {
        let ben = DeviceKey::draw().unwrap();
        let mut hybrid = certified(&ben).unwrap().cert[0].to_vec();
        hybrid[KEY_FORM.len()] = 6 + (hybrid[hybrid.len() - 1] & 1);
        let mut shown = Arc::unwrap_or_clone(certified(&ben).unwrap());
        shown.cert = vec![CertificateDer::from(hybrid)];
        let refused = stranger(|config| {
            config.client_auth_cert_resolver = Arc::new(AlwaysResolvesClientRawPublicKeys::new(Arc::new(shown)));
        });
        assert_refused_for(&refused.await.unwrap_err(), CertificateError::BadEncoding);
    }

    #[test]
    fn only_a_public_key_as_ours_are_written_gives_a_device() {
        let key = DeviceKey::draw().unwrap();
        let shown = certified(&key).unwrap().cert[0].clone();
        assert_eq!(device_of(&shown), Some(key.id()));
        for wrong in [
            &shown[1..],
            &shown[..shown.len() - 1],
            &[&shown[..], &[0]].concat(),
            b"",
        ] {
            assert_eq!(device_of(&CertificateDer::from(wrong)), None);
        }
    }

    /// Bytes that are no TLS end the connection with an error, and never a panic.
    #[tokio::test]
    async fn junk_is_refused() {
        let ben = DeviceKey::draw().unwrap();
        for junk in [&b"GET / HTTP/1.1\r\n\r\n"[..], &[0x16, 3, 1, 0xff, 0xff], &[0; 64], b""] {
            let (mut one, other) = duplex(1024);
            one.write_all(junk).await.unwrap();
            drop(one);
            assert!(listen_securely(other, &ben).await.is_err());
        }
    }
}
