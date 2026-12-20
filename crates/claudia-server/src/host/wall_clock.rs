//! The wall clock a document host reads for its core, which reads none (D3081): the system's, or the system's set off
//! by whole seconds, so that the end-to-end tests can give each device a clock of its own (D3185, Taiga #1064).

use super::HostNow;

/// The wall clock of a program's document hosts: the system's, set off by a number of seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WallClock {
    /// Seconds added to the system's clock: negative for a clock behind.
    offset_seconds: i64,
}

impl WallClock {
    /// The system's clock.
    pub const SYSTEM: Self = Self::set_off(0);

    /// The system's clock, `offset_seconds` ahead of it, or behind it for a negative number.
    #[must_use]
    pub const fn set_off(offset_seconds: i64) -> Self {
        Self { offset_seconds }
    }

    /// `system_seconds`, a time of the system's clock in whole seconds since 1970, as this clock tells it; 0 for a
    /// time it sets before 1970.
    #[must_use]
    pub const fn tells(self, system_seconds: u64) -> u64 {
        system_seconds.saturating_add_signed(self.offset_seconds)
    }

    /// The time now, for the document host's core.
    pub(crate) fn now(self) -> HostNow {
        let since_epoch = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        HostNow {
            wall_seconds: self.tells(since_epoch.as_secs()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_clock_tells_the_system_time() {
        assert_eq!(WallClock::SYSTEM.tells(1_000), 1_000);
    }

    #[test]
    fn a_clock_set_off_tells_the_system_time_that_far_ahead_or_behind() {
        assert_eq!(WallClock::set_off(30).tells(1_000), 1_030);
        assert_eq!(WallClock::set_off(-30).tells(1_000), 970);
    }

    #[test]
    fn a_clock_set_before_1970_tells_1970() {
        assert_eq!(WallClock::set_off(-2_000).tells(1_000), 0);
        assert_eq!(WallClock::set_off(i64::MAX).tells(u64::MAX), u64::MAX);
    }

    #[test]
    fn now_is_set_off_as_the_clock_is() {
        let behind = WallClock::set_off(-3_600).now().wall_seconds;
        let true_time = WallClock::SYSTEM.now().wall_seconds;
        assert!((3_599..=3_600).contains(&(true_time - behind)), "{true_time} {behind}");
    }
}
