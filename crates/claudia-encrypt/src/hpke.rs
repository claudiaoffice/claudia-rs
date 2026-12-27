//! HPKE (RFC 9180) in its base mode, with P-384, HKDF-SHA384 and AES-256-GCM (D3192): sealing something small for whoever
//! holds the private half of a key pair. It proves nothing of who sealed it.

use aws_lc_rs::agreement;
use rustls::crypto::aws_lc_rs::hpke::DH_KEM_P384_HKDF_SHA384_AES_256;
use rustls::crypto::hpke::{EncapsulatedSecret, Hpke as _, HpkePrivateKey, HpkePublicKey};
use zeroize::Zeroizing;

use crate::{Error, PUBLIC_KEY, ReceivingKeyPair, ReceivingPublicKey};

/// Whether `key` is a public key in the one form we take: an uncompressed point of the curve. `rustls` takes others too,
/// and one key would then have several forms.
pub(crate) fn is_key(key: &ReceivingPublicKey) -> bool {
    let unparsed = agreement::UnparsedPublicKey::new(&agreement::ECDH_P384, &key.0);
    let parsed = agreement::ParsedPublicKey::try_from(unparsed);
    parsed.is_ok_and(|parsed| parsed.format() == agreement::ParsedPublicKeyFormat::Uncompressed)
}

/// Seals `content` for the holder of `key`, for the use `info` names: an encapsulated key, which is a point like any public
/// key, then the sealed bytes and their tag. `clear` stays outside, and what is sealed opens only beside the same.
///
/// # Errors
///
/// [`Error::NoKey`] when `key` is none; when the system gives no random numbers.
pub(crate) fn seal(key: &ReceivingPublicKey, info: &[u8], clear: &[u8], content: &[u8]) -> Result<Vec<u8>, Error> {
    if !is_key(key) {
        return Err(Error::NoKey);
    }
    let public = HpkePublicKey(key.0.to_vec());
    let (encapsulated, sealed) = DH_KEM_P384_HKDF_SHA384_AES_256
        .seal(info, clear, content, &public)
        .map_err(|_| Error::System)?;
    Ok([encapsulated.0, sealed].concat())
}

/// What [`seal`] sealed for `pair` and the use `info` beside `clear`; `None` when `sealed` is not that.
pub(crate) fn open(pair: &ReceivingKeyPair, info: &[u8], clear: &[u8], sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let (encapsulated, sealed) = sealed.split_first_chunk::<PUBLIC_KEY>()?;
    if !is_key(&ReceivingPublicKey(*encapsulated)) {
        return None;
    }
    let private = HpkePrivateKey::from(pair.private().to_vec());
    DH_KEM_P384_HKDF_SHA384_AES_256
        .open(
            &EncapsulatedSecret(encapsulated.to_vec()),
            info,
            clear,
            sealed,
            &private,
        )
        .ok()
        .map(Zeroizing::new)
}

#[cfg(test)]
mod tests {
    use rustls::crypto::aws_lc_rs::hpke::DH_KEM_P521_HKDF_SHA512_AES_256;

    use super::*;
    use crate::hex::unhex;
    use crate::sealing::TAG;

    /// RFC 9180 has no vector for P-384. This is its first for P-521 with AES-256-GCM (A.6 with another cipher; from the
    /// standard's test-vectors.json), which `rustls` runs through the same code.
    #[test]
    fn rustls_opens_a_vector_of_the_standard() {
        let enc = unhex(concat!(
            "040138b385ca16bb0d5fa0c0665fbbd7e69e3ee29f63991d3e9b5fa740aab8900aaeed46ed73a49055758425a0ce36507c54b29cc5b8",
            "5a5cee6bae0cf1c21f2731ece2013dc3fb7c8d21654bb161b463962ca19e8c654ff24c94dd2898de12051f1ed0692237fb02b2f8d1dc",
            "1c73e9b366b529eb436e98a996ee522aef863dd5739d2f29b0"
        ));
        let private = unhex(concat!(
            "01462680369ae375e4b3791070a7458ed527842f6a98a79ff5e0d4cbde83c27196a3916956655523a6a2556a7af62c5cadabe2ef9da3",
            "760bb21e005202f7b2462847"
        ));
        let sealed =
            unhex("170f8beddfe949b75ef9c387e201baf4132fa7374593dfafa90768788b7b2b200aafcc6d80ea4c795a7c5b841a");
        let opened = DH_KEM_P521_HKDF_SHA512_AES_256.open(
            &EncapsulatedSecret(enc),
            &unhex("4f6465206f6e2061204772656369616e2055726e"),
            b"Count-0",
            &sealed,
            &HpkePrivateKey::from(private),
        );
        assert_eq!(opened.unwrap(), b"Beauty is truth, truth beauty");
    }

    /// The key pair, the encapsulated key and their shared secret are those of the vector for P-384 in the draft on
    /// post-quantum HPKE (draft-ietf-hpke-pq), which goes on with another key schedule. From the shared secret on, this was
    /// worked out apart from this code, in Python, by a small HPKE that gives the standard's vectors.
    #[test]
    fn a_vector_for_p_384_opens() {
        let private = unhex(concat!(
            "679172205e04663f40fda1018cd46c18ebaa876ede6998ba",
            "86b051614ca4d5e4bfbea34b720617a4b958cc80f6305244"
        ));
        let pair = ReceivingKeyPair::of_private(&private.try_into().unwrap()).unwrap();
        let sealed = unhex(concat!(
            "049f1da943827d165268869c842962c1feba1fb46402fd3fac50c002cf44bb103c1aa8fb15a848f9908554624b0eac4573ec25878833",
            "5421dcbfa625bfc9136cfa0e335f0de018e4f9517ae0a8863f1b3631343c49c67fd240213f86af1b235ba4",
            "60a6190824e5a6a82d35fa59daa1625815d1e2938eb8b929b744d90d5783bbceeaef708f"
        ));
        assert_eq!(
            *open(&pair, b"claudia", b"aad", &sealed).unwrap(),
            b"the keys of an epoch"
        );
    }

    #[test]
    fn it_opens_only_for_its_holder_its_use_and_beside_the_same() {
        let pair = ReceivingKeyPair::draw().unwrap();
        let sealed = seal(&pair.public().unwrap(), b"use", b"clear", b"content").unwrap();
        assert_eq!(sealed.len(), PUBLIC_KEY + b"content".len() + TAG);
        assert_eq!(*open(&pair, b"use", b"clear", &sealed).unwrap(), b"content");
        assert_eq!(
            open(&ReceivingKeyPair::draw().unwrap(), b"use", b"clear", &sealed),
            None
        );
        assert_eq!(open(&pair, b"other", b"clear", &sealed), None);
        assert_eq!(open(&pair, b"use", b"other", &sealed), None);
        for at in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[at] ^= 1;
            assert_eq!(open(&pair, b"use", b"clear", &changed), None, "changed at {at}");
            assert_eq!(open(&pair, b"use", b"clear", &sealed[..at]), None, "cut at {at}");
        }
    }

    /// `rustls` also takes a point written in the hybrid form, whose first byte is 6 or 7; one key would then have two
    /// forms. All zeros is no point.
    #[test]
    fn a_public_key_that_is_no_point_in_our_form_is_refused() {
        let public = ReceivingKeyPair::draw().unwrap().public().unwrap();
        assert!(is_key(&public));
        let mut hybrid = public;
        hybrid.0[0] = 6 + (public.0[PUBLIC_KEY - 1] & 1);
        let mut off_the_curve = public;
        off_the_curve.0[PUBLIC_KEY - 1] ^= 1;
        for key in [hybrid, off_the_curve, ReceivingPublicKey([0; PUBLIC_KEY])] {
            assert!(!is_key(&key));
            assert_eq!(seal(&key, b"", b"", b"content"), Err(Error::NoKey));
        }
    }
}
