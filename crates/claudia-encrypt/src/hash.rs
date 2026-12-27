//! SHA-256, and what is made from it: HMAC-SHA256 and HKDF-SHA256 (D3192).

use aws_lc_rs::{digest, hkdf, hmac};
use zeroize::Zeroizing;

/// The SHA-256 of `bytes`.
#[must_use]
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    sha256_of(&[bytes])
}

/// The SHA-256 of `parts`, one after the other. Whoever calls it makes sure that no other parts give the same bytes.
pub(crate) fn sha256_of(parts: &[&[u8]]) -> [u8; 32] {
    let mut context = digest::Context::new(&digest::SHA256);
    for part in parts {
        context.update(part);
    }
    to_array(context.finish().as_ref())
}

/// The HMAC-SHA256 of `message` under `key`.
pub(crate) fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    to_array(hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), message).as_ref())
}

/// Fills `out` with bytes HKDF-SHA256 derives from `secret`, with no salt, for the use `info` names.
pub(crate) fn derive_into(secret: &[u8], info: &[&[u8]], out: &mut [u8]) {
    expand(&hkdf::Salt::none(hkdf::HKDF_SHA256).extract(secret), info, out);
}

/// A key of 32 bytes HKDF-SHA256 derives from `secret` for the use `info` names.
pub(crate) fn derive_key(secret: &[u8], info: &[&[u8]]) -> Zeroizing<[u8; 32]> {
    let mut key = Zeroizing::new([0; 32]);
    derive_into(secret, info, key.as_mut());
    key
}

fn expand(prk: &hkdf::Prk, info: &[&[u8]], out: &mut [u8]) {
    #[expect(
        clippy::expect_used,
        reason = "HKDF fails only for more than 255 times 32 bytes, and this crate derives a few hundred at most"
    )]
    prk.expand(info, Length(out.len()))
        .and_then(|derived| derived.fill(out))
        .expect("HKDF derives this many bytes");
}

/// How many bytes HKDF is to derive.
struct Length(usize);

impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

/// The 32 bytes of a hash.
fn to_array(hash: &[u8]) -> [u8; 32] {
    let mut array = [0; 32];
    array.copy_from_slice(hash);
    array
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::unhex;

    /// FIPS 180-4's example, and that parts are hashed as one.
    #[test]
    fn sha256_gives_its_standards_example() {
        let expected = unhex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256(b"abc").to_vec(), expected);
        assert_eq!(sha256_of(&[b"a", b"", b"bc"]).to_vec(), expected);
    }

    /// RFC 4231, test cases 1 and 2.
    #[test]
    fn hmac_gives_its_standards_vectors() {
        assert_eq!(
            hmac_sha256(&[0x0b; 20], b"Hi There").to_vec(),
            unhex("b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7")
        );
        assert_eq!(
            hmac_sha256(b"Jefe", b"what do ya want for nothing?").to_vec(),
            unhex("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843")
        );
    }

    /// RFC 5869, test cases 1 (with a salt) and 3 (without one, as this crate uses it).
    #[test]
    fn hkdf_gives_its_standards_vectors() {
        let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, &unhex("000102030405060708090a0b0c"));
        let mut out = [0; 42];
        expand(&salt.extract(&[0x0b; 22]), &[&unhex("f0f1f2f3f4f5f6f7f8f9")], &mut out);
        assert_eq!(
            out.to_vec(),
            unhex("3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865")
        );
        derive_into(&[0x0b; 22], &[], &mut out);
        let expected = unhex("8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d9d201395faa4b61a96c8");
        assert_eq!(out.to_vec(), expected);
        assert_eq!(derive_key(&[0x0b; 22], &[]).to_vec(), expected[..32]);
    }
}
