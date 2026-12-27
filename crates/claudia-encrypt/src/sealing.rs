//! Sealing with AES-256-GCM, a random nonce for each object (D3192). Nothing outside this crate seals yet: a key slot
//! does; steps and people records follow with E18.9.

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use zeroize::Zeroizing;

use crate::{Error, random};

/// How many bytes a nonce has.
pub(crate) const NONCE: usize = 12;

/// How many bytes the tag at the end of what is sealed has.
pub(crate) const TAG: usize = 16;

/// Seals `content` with `key`: a random nonce, the sealed bytes and their tag. `clear` stays outside, and what is sealed
/// opens only beside the same.
///
/// # Errors
///
/// When the system gives no random numbers.
pub(crate) fn seal(key: &[u8; 32], clear: &[u8], content: &[u8]) -> Result<Vec<u8>, Error> {
    seal_with(key, random::bytes()?, clear, content)
}

fn seal_with(key: &[u8; 32], nonce: [u8; NONCE], clear: &[u8], content: &[u8]) -> Result<Vec<u8>, Error> {
    let mut sealed = content.to_vec();
    sealed.reserve_exact(TAG);
    cipher(key)?.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(clear), &mut sealed)?;
    Ok([&nonce[..], &sealed].concat())
}

/// What [`seal`] sealed with `key` beside `clear`; `None` when `sealed` is not that.
pub(crate) fn open(key: &[u8; 32], clear: &[u8], sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let (nonce, sealed) = sealed.split_first_chunk::<NONCE>()?;
    let mut opened = Zeroizing::new(sealed.to_vec());
    let length = cipher(key)
        .ok()?
        .open_in_place(Nonce::assume_unique_for_key(*nonce), Aad::from(clear), &mut opened)
        .ok()?
        .len();
    opened.truncate(length);
    Some(opened)
}

fn cipher(key: &[u8; 32]) -> Result<LessSafeKey, Error> {
    Ok(LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::unhex;

    /// Test case 16 of "The Galois/Counter Mode of Operation", which the standard SP 800-38D builds on.
    #[test]
    fn aes_256_gcm_gives_its_standards_vector() {
        let key: [u8; 32] = unhex("feffe9928665731c6d6a8f9467308308feffe9928665731c6d6a8f9467308308")
            .try_into()
            .unwrap();
        let nonce: [u8; NONCE] = unhex("cafebabefacedbaddecaf888").try_into().unwrap();
        let clear = unhex("feedfacedeadbeeffeedfacedeadbeefabaddad2");
        let content = unhex(concat!(
            "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a72",
            "1c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39"
        ));
        let sealed = seal_with(&key, nonce, &clear, &content).unwrap();
        let expected = unhex(concat!(
            "cafebabefacedbaddecaf888",
            "522dc1f099567d07f47f37a32a84427d643a8cdcbfe5c0c97598a2bd2555d1aa",
            "8cb08e48590dbb3da7b08b1056828838c5f61e6393ba7a0abcc9f662",
            "76fc6ece0f4e1768cddf8853bb2d551b"
        ));
        assert_eq!(sealed, expected);
        assert_eq!(*open(&key, &clear, &sealed).unwrap(), content);
    }

    #[test]
    fn what_was_changed_or_stands_beside_something_else_or_under_another_key_does_not_open() {
        let sealed = seal(&[1; 32], b"clear", b"content").unwrap();
        assert_eq!(sealed.len(), NONCE + b"content".len() + TAG);
        assert_eq!(*open(&[1; 32], b"clear", &sealed).unwrap(), b"content");
        assert_eq!(open(&[2; 32], b"clear", &sealed), None);
        assert_eq!(open(&[1; 32], b"other", &sealed), None);
        for at in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[at] ^= 1;
            assert_eq!(open(&[1; 32], b"clear", &changed), None, "changed at {at}");
            assert_eq!(open(&[1; 32], b"clear", &sealed[..at]), None, "cut at {at}");
        }
    }

    #[test]
    fn the_same_content_is_never_sealed_the_same_way() {
        let seal = || seal(&[1; 32], b"", b"content").unwrap();
        assert_ne!(seal(), seal());
    }
}
