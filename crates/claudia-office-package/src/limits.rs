//! How much of a file is read before it is refused.

use std::fmt;
use std::sync::Arc;

use crate::Error;

/// How much of a file is read before it is refused. A file is untrusted input: a few kilobytes can unpack to
/// gigabytes, or nest elements until the program's stack is full.
#[derive(Debug, Clone)]
pub struct ReadLimits {
    /// The most bytes a file may have.
    pub file_size: u64,
    /// The most bytes all its parts may have together, unpacked.
    pub unpacked_size: u64,
    /// The most times larger a part may be unpacked than packed. Parts of up to [`ReadLimits::SMALL_PART`] bytes are
    /// not held to it, as a short part of blanks packs very well.
    pub ratio: u64,
    /// The most parts a file may have.
    pub parts: usize,
    /// The most elements that may be open at a time, each inside the one before.
    pub depth: usize,
    /// The most bytes of XML that are held at a time: all that is kept of the parts read so far, and of a part whose items
    /// are read one after the other, the one at hand. Every element and attribute counts as [`ReadLimits::HELD_NAME`]
    /// bytes beside its tag and text, as a value takes many times the room of a short tag.
    pub held: u64,
    /// Asked again and again while a file is read, whether to stop.
    pub stop: StopSignal,
}

impl ReadLimits {
    /// The size, unpacked, up to which a part is not held to [`ReadLimits::ratio`].
    pub const SMALL_PART: u64 = 1 << 20;

    /// What an element or an attribute counts for in [`ReadLimits::held`], beside its text.
    pub const HELD_NAME: u64 = 128;
}

impl Default for ReadLimits {
    /// 256 MiB, 1 GiB unpacked, 200 times, 10,000 parts, 128 elements deep, 128 MiB held, never stopped.
    fn default() -> Self {
        Self {
            file_size: 256 << 20,
            unpacked_size: 1 << 30,
            ratio: 200,
            parts: 10_000,
            depth: 128,
            held: 128 << 20,
            stop: StopSignal::never(),
        }
    }
}

/// Says whether reading should stop, because its time is up or a person cancelled.
#[derive(Clone)]
pub struct StopSignal(Arc<dyn Fn() -> bool + Send + Sync>);

impl StopSignal {
    /// Stops reading as soon as `should_stop` says so. It is asked once for every few kilobytes read.
    pub fn new(should_stop: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self(Arc::new(should_stop))
    }

    /// Never stops.
    #[must_use]
    pub fn never() -> Self {
        Self::new(|| false)
    }

    /// Asks once. Whoever does something else under this signal, such as writing a file, asks it now and then.
    ///
    /// # Errors
    ///
    /// [`Error::Stopped`] when it says to stop.
    pub fn check(&self) -> Result<(), Error> {
        if (self.0)() { Err(Error::Stopped) } else { Ok(()) }
    }
}

impl fmt::Debug for StopSignal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StopSignal")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_limits_are_the_documented_ones() {
        let limits = ReadLimits::default();
        assert_eq!(limits.file_size, 268_435_456);
        assert_eq!(limits.unpacked_size, 1_073_741_824);
        assert_eq!((limits.ratio, limits.parts, limits.depth), (200, 10_000, 128));
        assert_eq!((limits.held, ReadLimits::HELD_NAME), (134_217_728, 128));
        assert_eq!(limits.stop.check(), Ok(()));
        assert_eq!(ReadLimits::SMALL_PART, 1_048_576);
    }

    #[test]
    fn a_stop_signal_shows_its_name() {
        assert_eq!(format!("{:?}", StopSignal::never()), "StopSignal");
    }
}
