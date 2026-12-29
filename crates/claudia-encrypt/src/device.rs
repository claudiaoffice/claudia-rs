//! A device's lasting id (D3200): the SHA-256 of its public key (D3187), so that TLS can prove it.

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::sealing::TAG;
use crate::{
    EpochKeyHashes, EpochKeys, Error, ObjectKey, PRIVATE_KEY, PUBLIC_KEY, PrivateKeyBytes, ReceivingKeyPair,
    ReceivingPublicKey, SEALED_KEY, SigningKeyPair, hpke, sha256,
};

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

/// Which end of a connection says something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionEnd {
    /// The one that dialled.
    Dialler,
    /// The one that was dialled.
    Listener,
}

/// What two ends of one connection share, and nobody else and no other connection has: TLS's exported secret (D3187).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ConnectionSecret([u8; 32]);

impl std::fmt::Debug for ConnectionSecret {
    /// Leaves the secret out, so that it reaches no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("ConnectionSecret").finish_non_exhaustive()
    }
}

impl ConnectionSecret {
    /// The one TLS exported.
    pub(crate) fn exported(secret: [u8; 32]) -> Self {
        Self(secret)
    }
}

/// What HPKE seals an access key for a device for.
const FOR_A_DEVICE: &[u8] = b"claudia 1 access key for a device";

/// How many bytes an access key sealed for a device has: a point, the key and the tag.
pub const SEALED_ACCESS_KEY: usize = PUBLIC_KEY + 32 + TAG;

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

    /// A new one, for a new epoch.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, Error> {
        crate::Secret::draw().map(Self)
    }

    /// Its hash, which the people record that begins the epoch says: whoever can read that tells a false one by it.
    #[must_use]
    pub fn hash(&self) -> [u8; 32] {
        crate::hash::sha256_of(&[b"claudia 1 hash of an access key\0", self.bytes()])
    }

    /// Seals it for the device that receives keys with `device`, for the epoch whose keys have `hashes`: so a locked device gets it
    /// too (D3187). `None` when `device` is no key, so that one bad key keeps nobody else from getting it.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn seal_for(
        &self,
        device: &ReceivingPublicKey,
        hashes: &EpochKeyHashes,
    ) -> Result<Option<[u8; SEALED_ACCESS_KEY]>, Error> {
        let sealed = match hpke::seal(device, FOR_A_DEVICE, &hashes.fingerprint(), self.bytes()) {
            Err(Error::NoKey) => return Ok(None),
            sealed => sealed?,
        };
        let mut bytes = [0; SEALED_ACCESS_KEY];
        bytes.copy_from_slice(&sealed);
        Ok(Some(bytes))
    }

    /// The access key that `sealed` holds for the device of `device`; `None` when it is for another, or for other keys.
    #[must_use]
    pub fn open(device: &ReceivingKeyPair, hashes: &EpochKeyHashes, sealed: &[u8]) -> Option<Self> {
        let opened = hpke::open(device, FOR_A_DEVICE, &hashes.fingerprint(), sealed)?;
        Some(Self(crate::Secret::copy_of(opened.as_slice().try_into().ok()?)))
    }

    /// Seals it with `keys`, those of its epoch: whoever unlocks the document has it.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn seal_with(&self, keys: &EpochKeys, hashes: &EpochKeyHashes) -> Result<[u8; SEALED_KEY], Error> {
        keys.access_key_key(hashes)
            .seal_key(&[], &ObjectKey::of_access_key(&self.0))
    }

    /// The access key that [`seal_with`](Self::seal_with) sealed; `None` when `sealed` is not that.
    #[must_use]
    pub fn open_with(keys: &EpochKeys, hashes: &EpochKeyHashes, sealed: &[u8]) -> Option<Self> {
        keys.access_key_key(hashes)
            .open_key(&[], sealed)
            .map(|key| Self(key.into_secret()))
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
        let secret = ConnectionSecret::exported([1; 32]);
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
    /// Must not break: E18.9. The key risk of an access key: a locked device doesn't get it, or gets somebody else's.
    #[test]
    fn must_not_break_an_access_key_reaches_the_devices_it_is_sealed_for_and_whoever_unlocks() {
        let (key, keys) = (AccessKey::draw().unwrap(), EpochKeys::draw().unwrap());
        let hashes = keys.hashes().unwrap();
        let other = EpochKeys::draw().unwrap();
        let (laptop, desktop) = (ReceivingKeyPair::draw().unwrap(), ReceivingKeyPair::draw().unwrap());
        let sealed = key.seal_for(&laptop.public().unwrap(), &hashes).unwrap().unwrap();
        assert_eq!(AccessKey::open(&laptop, &hashes, &sealed), Some(key.clone()));
        assert_eq!(AccessKey::open(&desktop, &hashes, &sealed), None);
        assert_eq!(AccessKey::open(&laptop, &other.hashes().unwrap(), &sealed), None);
        assert_eq!(
            key.seal_for(&ReceivingPublicKey([9; PUBLIC_KEY]), &hashes).unwrap(),
            None
        );
        let sealed = key.seal_with(&keys, &hashes).unwrap();
        assert_eq!(
            AccessKey::open_with(&keys.for_viewer(), &hashes, &sealed),
            Some(key.clone())
        );
        assert_eq!(AccessKey::open_with(&other, &hashes, &sealed), None);
        assert_eq!(AccessKey::open_with(&keys, &other.hashes().unwrap(), &sealed), None);
        assert_ne!(AccessKey::draw().unwrap(), key);
        assert_ne!(AccessKey::draw().unwrap().hash(), key.hash());
    }

    const EXPORTED: &str = "f9619879865a72f3590b3998dd3c79b82d83d810d932e0ddc7616550476852d4";
    const DIALLERS_TAG: &str = "20a0c45169f2ec73c5f43770bc2d62e6c4ac4f4760c4a5e60e09543f724148a8";

    /// Must not break: E18.14. The key risk of a tag: a device learns which documents another has beside the common ones.
    #[test]
    fn must_not_break_a_tag_is_the_same_only_for_one_document_connection_and_end() {
        let connection = ConnectionSecret::exported(unhex(EXPORTED).try_into().unwrap());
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
        let other = ConnectionSecret::exported([3; 32]);
        assert_ne!(tag, thesis.tag(&other, ConnectionEnd::Dialler));
        assert_eq!(
            tag.0.to_vec(),
            unhex(DIALLERS_TAG),
            "worked out apart from this code, in Python"
        );
    }
}
