//! Key pairs on the curve P-384 (D3192): one to sign with (ECDSA, SHA-384), and one to receive keys with, by
//! HPKE.

use aws_lc_rs::agreement;
use aws_lc_rs::encoding::{AsBigEndian, AsDer as _, EcPrivateKeyBin, EcPrivateKeyRfc5915Der};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{
    ECDSA_P384_SHA384_FIXED, ECDSA_P384_SHA384_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _, UnparsedPublicKey,
};
use zeroize::Zeroizing;

use crate::Error;

/// How many bytes a private key has.
pub const PRIVATE_KEY: usize = 48;

/// How many bytes a public key has: the uncompressed point of X9.62, its first byte 4.
pub const PUBLIC_KEY: usize = 97;

/// How many bytes a signature has: r and s, 48 bytes each.
pub const SIGNATURE: usize = 96;

/// The bytes of a private key, wiped from memory when they are dropped.
pub type PrivateKeyBytes = Zeroizing<[u8; PRIVATE_KEY]>;

/// What a signature is made for. It is signed with what it signs, so that a signature for one kind of object never
/// passes for another (D3196).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignedKind {
    /// A people record (D3197).
    PeopleRecord,
    /// For which epochs a people record was sealed, by who made it (D3275).
    PeopleRecordSealed,
    /// The id of an invitation, by whom it let in (D3208).
    Acceptance,
    /// An opening record, as its opening signs it.
    OpeningRecord,
    /// An opening record that goes along with presence and previews, as its opening signs it: never taken for the one that is kept.
    OpeningRecordOfPlaces,
    /// What an opening record says, as its user signs it: that the opening is theirs.
    OpeningUser,
    /// A step.
    Step,
    /// A claim or a release.
    LockEntry,
    /// What a device has, for pruning locks.
    Acknowledgement,
    /// Where somebody is.
    Presence,
    /// What somebody is typing.
    Preview,
    /// The text as it is now, for those who may only look (D3198).
    View,
}

impl SignedKind {
    /// What stands before the object signed, ended by a zero byte, so that none is the beginning of another.
    fn label(self) -> &'static [u8] {
        match self {
            Self::PeopleRecord => b"claudia 1 people record\0",
            Self::PeopleRecordSealed => b"claudia 1 people record sealed\0",
            Self::Acceptance => b"claudia 1 acceptance\0",
            Self::OpeningRecord => b"claudia 1 opening record\0",
            Self::OpeningRecordOfPlaces => b"claudia 1 opening record of places\0",
            Self::OpeningUser => b"claudia 1 opening user\0",
            Self::Step => b"claudia 1 step\0",
            Self::LockEntry => b"claudia 1 lock entry\0",
            Self::Acknowledgement => b"claudia 1 acknowledgement\0",
            Self::Presence => b"claudia 1 presence\0",
            Self::Preview => b"claudia 1 preview\0",
            Self::View => b"claudia 1 view\0",
        }
    }
}

/// The public half of a pair to sign with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VerifyingKey(pub [u8; PUBLIC_KEY]);

impl VerifyingKey {
    /// Whether `signature` was made for `object`, of the kind `kind`, with the private half of this key. False for bytes
    /// that are no key or no signature.
    #[must_use]
    pub fn verifies(&self, kind: SignedKind, object: &[u8], signature: &[u8]) -> bool {
        self.verifies_message(&[kind.label(), object].concat(), signature)
    }

    /// Refuses the higher of the two forms a signature has: anybody can turn one into the other, and so give a record
    /// signed by somebody else a second id.
    fn verifies_message(&self, message: &[u8], signature: &[u8]) -> bool {
        if !signature.get(PRIVATE_KEY..).is_some_and(is_low) {
            return false;
        }
        UnparsedPublicKey::new(&ECDSA_P384_SHA384_FIXED, &self.0)
            .verify(message, signature)
            .is_ok()
    }
}

/// The public half of a pair to receive keys with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReceivingPublicKey(pub [u8; PUBLIC_KEY]);

/// A pair to sign with.
pub struct SigningKeyPair(EcdsaKeyPair);

impl std::fmt::Debug for SigningKeyPair {
    /// Leaves the private key out, so that it reaches no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("SigningKeyPair").finish_non_exhaustive()
    }
}

impl SigningKeyPair {
    /// A new pair.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, Error> {
        Ok(Self(EcdsaKeyPair::generate(&ECDSA_P384_SHA384_FIXED_SIGNING)?))
    }

    /// The pair whose private half is `private`.
    ///
    /// # Errors
    ///
    /// [`Error::NoKey`] when the bytes are no private key.
    pub fn of_private(private: &[u8; PRIVATE_KEY]) -> Result<Self, Error> {
        let public = public_half(private)?;
        let pair = EcdsaKeyPair::from_private_key_and_public_key(&ECDSA_P384_SHA384_FIXED_SIGNING, private, &public)?;
        Ok(Self(pair))
    }

    /// The private half, to keep. Never log it (coding standards §6).
    ///
    /// # Errors
    ///
    /// When the system gives no memory.
    pub fn private(&self) -> Result<PrivateKeyBytes, Error> {
        let private: EcPrivateKeyBin<'_> = self.0.private_key().as_be_bytes()?;
        Ok(kept(private.as_ref()))
    }

    /// The private half with the public one, in the form of RFC 5915.
    pub(crate) fn der(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        let der: EcPrivateKeyRfc5915Der<'_> = self.0.private_key().as_der()?;
        Ok(Zeroizing::new(der.as_ref().to_vec()))
    }

    /// The public half.
    #[must_use]
    pub fn public(&self) -> VerifyingKey {
        let mut public = [0; PUBLIC_KEY];
        public.copy_from_slice(self.0.public_key().as_ref());
        VerifyingKey(public)
    }

    /// The signature for `object`, of the kind `kind`.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn sign(&self, kind: SignedKind, object: &[u8]) -> Result<[u8; SIGNATURE], Error> {
        let made = self.0.sign(&SystemRandom::new(), &[kind.label(), object].concat())?;
        let mut signature = [0; SIGNATURE];
        signature.copy_from_slice(made.as_ref());
        lower(&mut signature);
        Ok(signature)
    }
}

/// A pair to receive keys with. A key slot holds it (D3194).
pub struct ReceivingKeyPair(PrivateKeyBytes);

impl std::fmt::Debug for ReceivingKeyPair {
    /// Leaves the private key out, so that it reaches no log (coding standards §6).
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("ReceivingKeyPair").finish_non_exhaustive()
    }
}

impl ReceivingKeyPair {
    /// A new pair.
    ///
    /// # Errors
    ///
    /// When the system gives no random numbers.
    pub fn draw() -> Result<Self, Error> {
        let private: EcPrivateKeyBin<'_> = agreement::PrivateKey::generate(&agreement::ECDH_P384)?.as_be_bytes()?;
        Ok(Self(kept(private.as_ref())))
    }

    /// The pair whose private half is `private`.
    ///
    /// # Errors
    ///
    /// [`Error::NoKey`] when the bytes are no private key.
    pub fn of_private(private: &[u8; PRIVATE_KEY]) -> Result<Self, Error> {
        public_half(private)?;
        Ok(Self(Zeroizing::new(*private)))
    }

    /// The private half, to keep. Never log it (coding standards §6).
    #[must_use]
    pub fn private(&self) -> PrivateKeyBytes {
        self.0.clone()
    }

    /// The public half.
    ///
    /// # Errors
    ///
    /// When the system gives no memory.
    pub fn public(&self) -> Result<ReceivingPublicKey, Error> {
        public_half(&self.0).map(ReceivingPublicKey)
    }
}

/// The order of P-384 (SEC 2, FIPS 186-5): how many points its base point makes.
const ORDER: [u8; PRIVATE_KEY] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xc7, 0x63, 0x4d, 0x81, 0xf4, 0x37, 0x2d, 0xdf, 0x58, 0x1a, 0x0d, 0xb2, 0x48, 0xb0,
    0xa7, 0x7a, 0xec, 0xec, 0x19, 0x6a, 0xcc, 0xc5, 0x29, 0x73,
];

/// Half of [`ORDER`], rounded down: the greatest s of a signature in its lower form.
const HALF_THE_ORDER: [u8; PRIVATE_KEY] = [
    0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xe3, 0xb1, 0xa6, 0xc0, 0xfa, 0x1b, 0x96, 0xef, 0xac, 0x0d, 0x06, 0xd9, 0x24, 0x58,
    0x53, 0xbd, 0x76, 0x76, 0x0c, 0xb5, 0x66, 0x62, 0x94, 0xb9,
];

/// Brings `signature` into its lower form: r with s, or with the order less s, of which one is at most half the order.
/// Both count for the same message (SEC 1, 4.1.4).
fn lower(signature: &mut [u8; SIGNATURE]) {
    let s = &mut signature[PRIVATE_KEY..];
    if !is_low(s) {
        turn_over(s);
    }
}

/// Whether `s` is that of a signature in its lower form.
fn is_low(s: &[u8]) -> bool {
    *s <= HALF_THE_ORDER[..]
}

/// Makes `s`, a number below [`ORDER`], the order less it.
fn turn_over(s: &mut [u8]) {
    let mut borrowed = false;
    for (digit, order) in s.iter_mut().zip(ORDER).rev() {
        let (less, first) = order.overflowing_sub(*digit);
        let (less, second) = less.overflowing_sub(u8::from(borrowed));
        *digit = less;
        borrowed = first || second;
    }
}

/// The public half of the private key `private`: the same for both uses, as both are points of one curve.
fn public_half(private: &[u8; PRIVATE_KEY]) -> Result<[u8; PUBLIC_KEY], Error> {
    let private = agreement::PrivateKey::from_private_key(&agreement::ECDH_P384, private)?;
    let mut public = [0; PUBLIC_KEY];
    public.copy_from_slice(private.compute_public_key()?.as_ref());
    Ok(public)
}

/// `private` in memory that is wiped.
fn kept(private: &[u8]) -> PrivateKeyBytes {
    let mut kept = Zeroizing::new([0; PRIVATE_KEY]);
    kept.copy_from_slice(private);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::unhex;

    /// The key pair of RFC 6979, A.2.6.
    fn standard_pair() -> SigningKeyPair {
        let private = unhex(concat!(
            "6b9d3dad2e1b8c1c05b19875b6659f4de23c3b667bf297ba",
            "9aa47740787137d896d5724e4c70a825f872c9ea60d2edf5"
        ));
        SigningKeyPair::of_private(&private.try_into().unwrap()).unwrap()
    }

    /// RFC 6979, A.2.6: the public key of its private key, and its signature of "sample" with SHA-384. Its signatures
    /// draw no random number, ours do, so only checking one can be compared.
    #[test]
    fn ecdsa_p384_gives_its_standards_vector() {
        let public = standard_pair().public();
        assert_eq!(
            public.0.to_vec(),
            unhex(concat!(
                "04",
                "ec3a4e415b4e19a4568618029f427fa5da9a8bc4ae92e02e",
                "06aae5286b300c64def8f0ea9055866064a254515480bc13",
                "8015d9b72d7d57244ea8ef9ac0c621896708a59367f9dfb9",
                "f54ca84b3f1c9db1288b231c3ae0d4fe7344fd2533264720"
            ))
        );
        let signature = unhex(concat!(
            "94edbb92a5ecb8aad4736e56c691916b3f88140666ce9fa7",
            "3d64c4ea95ad133c81a648152e44acf96e36dd1e80fabe46",
            "99ef4aeb15f178cea1fe40db2603138f130e740a19624526",
            "203b6351d0a3a94fa329c145786e679e7b82c71a38628ac8"
        ));
        let mut signature: [u8; SIGNATURE] = signature.try_into().unwrap();
        // The standard's is in the higher form, which we refuse.
        assert!(!public.verifies_message(b"sample", &signature));
        lower(&mut signature);
        assert!(public.verifies_message(b"sample", &signature));
        assert!(!public.verifies_message(b"test", &signature));
    }

    #[test]
    fn a_signature_counts_for_its_object_its_kind_and_its_key_only() {
        let pair = SigningKeyPair::draw().unwrap();
        let signature = pair.sign(SignedKind::PeopleRecord, b"a record").unwrap();
        assert!(
            pair.public()
                .verifies(SignedKind::PeopleRecord, b"a record", &signature)
        );
        assert!(!pair.public().verifies(SignedKind::PeopleRecord, b"another", &signature));
        assert!(
            !pair.public().verifies_message(b"a record", &signature),
            "the kind is signed too"
        );
        assert!(
            pair.public()
                .verifies_message(b"claudia 1 people record\0a record", &signature)
        );
        assert!(
            !standard_pair()
                .public()
                .verifies(SignedKind::PeopleRecord, b"a record", &signature)
        );
        assert!(
            !pair
                .public()
                .verifies(SignedKind::PeopleRecord, b"a record", &signature[1..])
        );
        assert!(!VerifyingKey([0; PUBLIC_KEY]).verifies(SignedKind::PeopleRecord, b"a record", &signature));
    }

    #[test]
    fn a_pair_kept_by_its_private_half_is_the_same_pair() {
        let signing = SigningKeyPair::draw().unwrap();
        let again = SigningKeyPair::of_private(&signing.private().unwrap()).unwrap();
        assert_eq!(again.public(), signing.public());
        assert_ne!(SigningKeyPair::draw().unwrap().public(), signing.public());
        let receiving = ReceivingKeyPair::draw().unwrap();
        let again = ReceivingKeyPair::of_private(&receiving.private()).unwrap();
        assert_eq!(again.public().unwrap(), receiving.public().unwrap());
        assert_ne!(
            ReceivingKeyPair::draw().unwrap().public().unwrap(),
            receiving.public().unwrap()
        );
    }

    #[test]
    fn a_signature_has_one_form_that_nobody_else_can_change() {
        let pair = SigningKeyPair::draw().unwrap();
        // One in two is made in the higher form.
        for number in 0..32_u8 {
            let mut signature = pair.sign(SignedKind::PeopleRecord, &[number]).unwrap();
            assert!(pair.public().verifies(SignedKind::PeopleRecord, &[number], &signature));
            turn_over(&mut signature[PRIVATE_KEY..]);
            assert!(!pair.public().verifies(SignedKind::PeopleRecord, &[number], &signature));
        }
        let mut half = [0; SIGNATURE];
        half[PRIVATE_KEY..].copy_from_slice(&HALF_THE_ORDER);
        let before = half;
        lower(&mut half);
        assert_eq!(half, before, "half the order is low already");
        turn_over(&mut half[PRIVATE_KEY..]);
        lower(&mut half);
        assert_eq!(half, before, "one more is not");
    }

    #[test]
    fn a_pair_never_shows_its_private_half() {
        let said = format!(
            "{:?} {:?}",
            SigningKeyPair::draw().unwrap(),
            ReceivingKeyPair::draw().unwrap()
        );
        assert_eq!(said, "SigningKeyPair { .. } ReceivingKeyPair { .. }");
    }

    /// Zero, and a number above the curve's order.
    #[test]
    fn bytes_that_are_no_private_key_are_refused() {
        for bytes in [[0; PRIVATE_KEY], [0xff; PRIVATE_KEY]] {
            assert_eq!(SigningKeyPair::of_private(&bytes).unwrap_err(), Error::NoKey);
            assert_eq!(ReceivingKeyPair::of_private(&bytes).unwrap_err(), Error::NoKey);
        }
    }
}
