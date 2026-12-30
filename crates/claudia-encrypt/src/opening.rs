//! The key of an opening (D3196): what one opening of a replica makes is signed with it, and its id is made from it.

use crate::{Error, SIGNATURE, SignedKind, SigningKeyPair, VerifyingKey, sha256};

/// How many bytes an opening's id has.
pub const OPENING_ID: usize = 16;

/// The id of the opening whose public key is `key`: the first half of its SHA-256, so that nobody can use an id first.
#[must_use]
pub fn opening_id(key: &VerifyingKey) -> [u8; OPENING_ID] {
    let mut id = [0; OPENING_ID];
    id.copy_from_slice(&sha256(&key.0)[..OPENING_ID]);
    id
}

/// The key pair of one opening. It is only ever in memory: it can't be read out, and is gone with the opening.
#[derive(Debug)]
pub struct OpeningKey(SigningKeyPair);

impl OpeningKey {
    /// A new opening's key.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, Error> {
        SigningKeyPair::draw().map(Self)
    }

    /// The opening's id.
    #[must_use]
    pub fn id(&self) -> [u8; OPENING_ID] {
        opening_id(&self.public())
    }

    /// The public half, which the opening record says.
    #[must_use]
    pub fn public(&self) -> VerifyingKey {
        self.0.public()
    }

    /// The opening's signature for `object`, of the kind `kind`.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn sign(&self, kind: SignedKind, object: &[u8]) -> Result<[u8; SIGNATURE], Error> {
        self.0.sign(kind, object)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::unhex;

    #[test]
    fn an_openings_id_is_the_first_half_of_its_public_keys_hash() {
        let key = OpeningKey::draw().unwrap();
        assert_eq!(key.id(), opening_id(&key.public()));
        assert_eq!(key.id()[..], crate::sha256(&key.public().0)[..16]);
        assert_ne!(OpeningKey::draw().unwrap().id(), key.id());
        // The public key of RFC 6979, A.2.6, as for a device's id.
        let public = unhex(concat!(
            "04",
            "ec3a4e415b4e19a4568618029f427fa5da9a8bc4ae92e02e06aae5286b300c64def8f0ea9055866064a254515480bc13",
            "8015d9b72d7d57244ea8ef9ac0c621896708a59367f9dfb9f54ca84b3f1c9db1288b231c3ae0d4fe7344fd2533264720"
        ));
        let id = opening_id(&VerifyingKey(public.try_into().unwrap()));
        assert_eq!(id.to_vec(), unhex("c8b9a8e7f164515be2e59bce8ef78d1f"));
    }

    /// Must not break: E18.9. The key risk of an opening's signature: something of one kind passes for another, as a preview
    /// for a step.
    #[test]
    fn must_not_break_what_an_opening_signs_counts_as_its_kind_only() {
        const KINDS: [SignedKind; 10] = [
            SignedKind::PeopleRecord,
            SignedKind::OpeningRecord,
            SignedKind::OpeningRecordOfPlaces,
            SignedKind::OpeningUser,
            SignedKind::Step,
            SignedKind::LockEntry,
            SignedKind::Acknowledgement,
            SignedKind::Presence,
            SignedKind::Preview,
            SignedKind::View,
        ];
        let key = OpeningKey::draw().unwrap();
        for signed in KINDS {
            let signature = key.sign(signed, b"object").unwrap();
            for kind in KINDS {
                assert_eq!(
                    key.public().verifies(kind, b"object", &signature),
                    kind == signed,
                    "{signed:?} as {kind:?}"
                );
            }
        }
    }
}
