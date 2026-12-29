//! Two devices over a pipe, and strangers that speak TLS otherwise than claudia does.

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream, duplex};

use super::pretending::{listen_pretending, pretending};
use super::*;
use crate::{AccessKey, ConnectionEnd};

/// Ana's device dials Ben's over a pipe: what each end has then.
async fn meet(ana: &DeviceKey, ben: &DeviceKey) -> (SecureConnection<DuplexStream>, SecureConnection<DuplexStream>) {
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
async fn stranger(change: impl FnOnce(&mut ClientConfig)) -> Result<SecureConnection<DuplexStream>, NotSecured> {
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
    let other = stranger(|config| config.alpn_protocols = vec![b"h2".to_vec()]).await;
    assert!(matches!(other, Err(NotSecured::NotClaudia)), "{other:?}");
    let none = stranger(|config| config.alpn_protocols.clear()).await;
    assert!(matches!(none, Err(NotSecured::NotClaudia)), "{none:?}");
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
    let refused = stranger(nobody).await;
    assert!(matches!(refused, Err(NotSecured::KeyNotProved)), "{refused:?}");
}

/// Must not break: E18.9. The key risk of a device id: knowing Ben's public key is enough to pass for Ben.
#[tokio::test]
async fn must_not_break_showing_a_key_without_having_it_is_refused() {
    let (ana, ben) = (DeviceKey::draw().unwrap(), DeviceKey::draw().unwrap());
    let mallory = DeviceKey::draw().unwrap();
    let as_ben = pretending(&mallory, &ben).unwrap();
    let refused = stranger(|config| {
        config.client_auth_cert_resolver = Arc::new(AlwaysResolvesClientRawPublicKeys::new(as_ben.clone()));
    });
    assert!(matches!(refused.await, Err(NotSecured::KeyNotProved)));

    let (one, other) = duplex(64 * 1024);
    let (dialled, listened) = tokio::join!(dial_securely(one, &ana), listen_pretending(other, &mallory, &ben));
    assert!(matches!(dialled, Err(NotSecured::KeyNotProved)));
    assert!(listened.is_err());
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
    assert!(matches!(refused.await, Err(NotSecured::KeyNotProved)));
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

/// Bytes that are no TLS end the connection with an error, and never a panic. One that stops may come back.
#[tokio::test]
async fn junk_is_refused() {
    let ben = DeviceKey::draw().unwrap();
    for junk in [&b"GET / HTTP/1.1\r\n\r\n"[..], &[0x16, 3, 1, 0xff, 0xff], &[0; 64]] {
        let (mut one, other) = duplex(1024);
        one.write_all(junk).await.unwrap();
        drop(one);
        let refused = listen_securely(other, &ben).await;
        assert!(matches!(refused, Err(NotSecured::NotClaudia)), "{refused:?}");
    }
    let (one, other) = duplex(1024);
    drop(one);
    let broken = listen_securely(other, &ben).await.unwrap_err();
    assert!(matches!(broken, NotSecured::Broken(_)));
    assert!(broken.to_string().starts_with("the connection broke: "), "{broken}");
}

#[test]
fn why_a_stream_was_not_secured_is_said_in_the_log() {
    assert_eq!(
        NotSecured::KeyNotProved.to_string(),
        "the other end proved no device key"
    );
    assert_eq!(
        NotSecured::NotClaudia.to_string(),
        "the other end does not speak claudia's protocol"
    );
}
