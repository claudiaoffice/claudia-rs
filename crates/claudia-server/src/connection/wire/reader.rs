//! Reading the preamble and the frames from the bytes of a connection, as they come.

use super::{FRAME_LIMIT, LENGTH, MAGIC, MAJOR, MINOR, Received, WireError, decode};

/// How many bytes the preamble has.
const PREAMBLE: usize = MAGIC.len() + 4;

/// What each end sends first inside TLS, without waiting for the other's: `claudia`, a zero byte, the major and the minor
/// version, each a `u16`, big-endian (D3160).
#[must_use]
pub fn preamble() -> Vec<u8> {
    [&MAGIC[..], &MAJOR.to_be_bytes(), &MINOR.to_be_bytes()].concat()
}

/// Reads the preamble and the frames from the bytes it is given, as they come.
#[derive(Debug, Default)]
pub struct FrameReader {
    /// What came and is not read yet.
    buffer: Vec<u8>,
}

impl FrameReader {
    /// Takes in `bytes` that came.
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// Reads the other's preamble: whether all of it came.
    ///
    /// # Errors
    ///
    /// [`WireError::Malformed`] when the bytes are not a claudia preamble; [`WireError::Version`] when it names another
    /// version: until the first stable release, each minor one may break with the one before (D3272).
    pub fn preamble(&mut self) -> Result<bool, WireError> {
        let came = self.buffer.len().min(MAGIC.len());
        if self.buffer[..came] != MAGIC[..came] {
            return Err(WireError::Malformed);
        }
        let Some(spoken) = self.buffer.get(MAGIC.len()..PREAMBLE) else {
            return Ok(false);
        };
        if *spoken != preamble()[MAGIC.len()..] {
            return Err(WireError::Version);
        }
        self.buffer.drain(..PREAMBLE);
        Ok(true)
    }

    /// The next frame, once all of it came; `None` until then. Read after the preamble.
    ///
    /// # Errors
    ///
    /// [`WireError::Limit`] as soon as a frame's length is over [`FRAME_LIMIT`], before the frame comes; either error
    /// when the frame holds no message of this version.
    pub fn frame(&mut self) -> Result<Option<Received>, WireError> {
        self.frame_within(FRAME_LIMIT)
    }

    /// As [`frame`](Self::frame), for a frame of at most `limit` bytes.
    ///
    /// # Errors
    ///
    /// As [`frame`](Self::frame), with `limit` in place of [`FRAME_LIMIT`].
    pub fn frame_within(&mut self, limit: usize) -> Result<Option<Received>, WireError> {
        let Some(length) = self.buffer.first_chunk::<LENGTH>() else {
            return Ok(None);
        };
        let length = usize::try_from(u32::from_be_bytes(*length)).map_err(|_| WireError::Limit)?;
        if length > limit {
            return Err(WireError::Limit);
        }
        if length == 0 {
            return Err(WireError::Malformed);
        }
        if self.buffer.len() < LENGTH + length {
            return Ok(None);
        }
        let frame: Vec<u8> = self.buffer.drain(..LENGTH + length).skip(LENGTH).collect();
        decode(frame[0], &frame[1..]).map(Some)
    }
}
