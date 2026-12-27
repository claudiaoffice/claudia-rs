//! What another device sends after its preamble, as the reader of frames takes it in (D3160): whatever the bytes are, it
//! reads messages or refuses them, never panics, and a message it read is the one its own bytes say. The first byte cuts
//! the rest into pieces, as a network does.

#![no_main]

use claudia_server::connection::wire::{FrameReader, Received, encode, preamble};
use libfuzzer_sys::fuzz_target;

fn reader() -> FrameReader {
    let mut reader = FrameReader::default();
    reader.push(&preamble(&[7; 32]));
    assert!(matches!(reader.preamble(), Ok(Some(_))));
    reader
}

fuzz_target!(|bytes: &[u8]| {
    let Some((&size, bytes)) = bytes.split_first() else {
        return;
    };
    let mut frames = reader();
    for piece in bytes.chunks(usize::from(size).max(1)) {
        frames.push(piece);
        loop {
            match frames.frame() {
                Ok(Some(Received::Message(message))) => {
                    let mut again = reader();
                    again.push(&encode(&message));
                    assert_eq!(again.frame(), Ok(Some(Received::Message(message))));
                }
                Ok(Some(Received::Unknown(_))) => {}
                Ok(None) => break,
                Err(_) => return,
            }
        }
    }
});
