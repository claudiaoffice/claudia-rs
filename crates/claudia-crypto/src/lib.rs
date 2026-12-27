//! claudia's cryptography (D3192): the only crate that depends on cryptographic ones, which `deny.toml` enforces.
//! Everything here is version 1, one set of classic methods; nothing is negotiated, and what this crate seals or signs
//! names its version. Each method is tested against its standard's vectors.

mod device;
mod error;
mod hash;
#[cfg(test)]
mod hex;
mod key_pairs;
mod key_slot;
mod name_and_secret;
mod password_hash;
pub mod random;
mod sealing;

pub use device::{AccessKey, CONNECTION_RANDOM, ConnectionEnd, ConnectionSecret, DeviceId, DeviceKey, DocumentTag};
pub use error::Error;
pub use hash::sha256;
pub use key_pairs::{
    PRIVATE_KEY, PUBLIC_KEY, PrivateKeyBytes, ReceivingKeyPair, ReceivingPublicKey, SIGNATURE, SignedKind,
    SigningKeyPair, VerifyingKey,
};
pub use key_slot::{
    DocumentSalt, KEY_SLOT, KeySlotContent, KeySlotKey, KeySlotTry, Secret, cost_of, open_key_slot, unused_beside,
    unused_key_slot, unused_key_slots,
};
pub use name_and_secret::{Recognised, Recogniser, compared_name};
pub use password_hash::PasswordCost;
