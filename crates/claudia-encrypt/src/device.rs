//! A device's lasting id (D3200): the SHA-256 of its public key (D3187), so that TLS can prove it.

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::hash::sha256_of;
use crate::{Error, PRIVATE_KEY, PrivateKeyBytes, SigningKeyPair, sha256};

/// The id of a device, by which other devices know it: the SHA-256 of its public key's 97 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DeviceId(pub [u8; 32]);

/// A device's own key, which stays on it.
#[derive(Debug)]
pub struct DeviceKey(SigningKeyPair);

impl DeviceKey {
    /// A new device's key.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, Error> {
        SigningKeyPair::draw().map(Self)
    }

    /// The key kept as `private`.
    ///
    /// # Errors
    ///
    /// [`Error::NoKey`] when the bytes are no key.
    pub fn of_private(private: &[u8; PRIVATE_KEY]) -> Result<Self, Error> {
        SigningKeyPair::of_private(private).map(Self)
    }

    /// The key, to keep on this device only. Never log it (coding standards §6).
    ///
    /// # Errors
    ///
    /// When the system gives no memory.
    pub fn private(&self) -> Result<PrivateKeyBytes, Error> {
        self.0.private()
    }

    /// The key in the form TLS reads it in (RFC 5915).
    pub(crate) fn der(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        self.0.der()
    }

    /// The public half.
    pub(crate) fn public(&self) -> crate::VerifyingKey {
        self.0.public()
    }

    /// The device's id.
    #[must_use]
    pub fn id(&self) -> DeviceId {
        DeviceId(sha256(&self.0.public().0))
    }
}

/// How many random bytes each end of a connection sends as it opens.
pub const CONNECTION_RANDOM: usize = 32;

/// Which end of a connection says something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionEnd {
    /// The one that dialled.
    Dialler,
    /// The one that was dialled.
    Listener,
}

/// What two ends of one connection share, and no other connection has: TLS's exported secret (D3187). Until the
/// server connects by TLS (Taiga #1229), it is made from the random bytes of both, and whoever listens in knows it too.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ConnectionSecret([u8; 32]);

impl std::fmt::Debug for ConnectionSecret {
    /// Leaves the secret out, so that it reaches no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("ConnectionSecret").finish_non_exhaustive()
    }
}

impl ConnectionSecret {
    /// Of the connection whose dialler sent `dialler` and whose listener sent `listener`.
    #[must_use]
    pub fn of(dialler: &[u8; CONNECTION_RANDOM], listener: &[u8; CONNECTION_RANDOM]) -> Self {
        Self(sha256_of(&[b"claudia 1 connection\0", dialler, listener]))
    }

    /// The one TLS exported.
    pub(crate) fn exported(secret: [u8; 32]) -> Self {
        Self(secret)
    }
}

/// What finds a document that two devices both have, and opens nothing (D3187).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessKey(crate::Secret);

impl AccessKey {
    /// The access key of the document whose id is `document`, in the bytes its id is written with: until epochs come
    /// with E18.9, each of which has one of its own. So for now, whoever knows the id has the key.
    #[must_use]
    pub fn of_document(document: &[u8]) -> Self {
        let key = crate::hash::derive_key(document, &[b"claudia 1 access key of a document id"]);
        Self(crate::Secret::new(*key))
    }

    /// The access key of these bytes, as another device sent them.
    #[must_use]
    pub fn new(bytes: [u8; 32]) -> Self {
        Self(crate::Secret::new(bytes))
    }

    /// Its bytes, for a device that is given the document. Never log them (coding standards §6).
    #[must_use]
    pub fn bytes(&self) -> &[u8; 32] {
        self.0.bytes()
    }

    /// The tag by which `end` names the document on the connection of `connection`. The two ends say different ones, so
    /// that one can't send the other's back (D3187).
    #[must_use]
    pub fn tag(&self, connection: &ConnectionSecret, end: ConnectionEnd) -> DocumentTag {
        let end = match end {
            ConnectionEnd::Dialler => 1,
            ConnectionEnd::Listener => 2,
        };
        let said = [&b"claudia 1 document tag\0"[..], &[end], &connection.0].concat();
        DocumentTag(crate::hash::hmac_sha256(self.bytes(), &said))
    }
}

/// What names a document on one connection, to whoever has it too, and tells others nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DocumentTag(pub [u8; 32]);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::unhex;

    #[test]
    fn a_device_keeps_its_id_with_its_key() {
        let key = DeviceKey::draw().unwrap();
        let again = DeviceKey::of_private(&key.private().unwrap()).unwrap();
        assert_eq!(again.id(), key.id());
        assert_ne!(DeviceKey::draw().unwrap().id(), key.id());
        assert_eq!(DeviceKey::of_private(&[0; PRIVATE_KEY]).unwrap_err(), Error::NoKey);
    }

    /// With it and an access key, a log would tell which documents were named.
    #[test]
    fn a_connections_secret_is_never_shown() {
        let secret = ConnectionSecret::of(&[1; 32], &[2; 32]);
        assert_eq!(format!("{secret:?}"), "ConnectionSecret { .. }");
    }

    /// The key of RFC 6979, A.2.6; the id was worked out apart from this code, in Python.
    #[test]
    fn a_device_id_is_the_sha256_of_the_public_key() {
        let private = unhex(concat!(
            "6b9d3dad2e1b8c1c05b19875b6659f4de23c3b667bf297ba",
            "9aa47740787137d896d5724e4c70a825f872c9ea60d2edf5"
        ));
        let key = DeviceKey::of_private(&private.try_into().unwrap()).unwrap();
        assert_eq!(key.id().0.to_vec(), unhex(DEVICE_ID));
    }

    const DEVICE_ID: &str = "c8b9a8e7f164515be2e59bce8ef78d1fe1f5d605411be6cda64ef6bc050c192b";
    const DIALLERS_TAG: &str = "20a0c45169f2ec73c5f43770bc2d62e6c4ac4f4760c4a5e60e09543f724148a8";

    /// Must not break: E18.14. The key risk of a tag: a device learns which documents another has beside the common ones.
    #[test]
    fn must_not_break_a_tag_is_the_same_only_for_one_document_connection_and_end() {
        let connection = ConnectionSecret::of(&[1; 32], &[2; 32]);
        let thesis = AccessKey::of_document(b"Thesis");
        let tag = thesis.tag(&connection, ConnectionEnd::Dialler);
        assert_eq!(
            tag,
            AccessKey::new(*thesis.bytes()).tag(&connection, ConnectionEnd::Dialler)
        );
        assert_ne!(tag, thesis.tag(&connection, ConnectionEnd::Listener));
        assert_ne!(
            tag,
            AccessKey::of_document(b"Diary").tag(&connection, ConnectionEnd::Dialler)
        );
        for other in [([1; 32], [3; 32]), ([2; 32], [1; 32])] {
            let other = ConnectionSecret::of(&other.0, &other.1);
            assert_ne!(tag, thesis.tag(&other, ConnectionEnd::Dialler));
        }
        assert_eq!(
            tag.0.to_vec(),
            unhex(DIALLERS_TAG),
            "worked out apart from this code, in Python"
        );
    }
}
