//! claudia's cryptography (D3192): the only crate that depends on cryptographic ones, which `deny.toml` enforces.
//! Everything here is version 1, one set of classic methods; nothing is negotiated, and what this crate seals or signs
//! names its version. Each method is tested against its standard's vectors.

mod device;
mod epoch;
mod error;
mod hash;
#[cfg(test)]
mod hex;
mod hpke;
mod key_pairs;
mod key_slot;
mod name_and_secret;
mod opening;
mod password_hash;
pub mod random;
mod recovery_key;
mod sealing;
mod tls;

pub use device::{AccessKey, ConnectionEnd, ConnectionSecret, DeviceId, DeviceKey, DocumentTag, SEALED_ACCESS_KEY};
pub use epoch::{
    EPOCH_ENTRY, EntryKey, EntryMarks, EpochKeyHashes, EpochKeys, KeyHolder, OLDER_EPOCH_KEYS, ObjectKey, SEALED_KEY,
    SealedKind, epoch_entries, open_epoch_entry,
};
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
pub use opening::{OPENING_ID, OpeningKey, opening_id};
pub use password_hash::PasswordCost;
pub use recovery_key::RecoveryKey;
#[cfg(feature = "testing")]
pub use tls::pretending::listen_pretending;
pub use tls::{NotSecured, SecureConnection, dial_securely, listen_securely};
