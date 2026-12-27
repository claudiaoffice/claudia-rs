//! How often the log says that something of other devices was refused (D3213): once a minute, with the number, so that whoever
//! reaches the listener can't fill it.

use std::time::Duration;

use tokio::time::Instant;

/// Refusals of one kind are said at most this often.
const SAY_EVERY: Duration = Duration::from_secs(60);

/// The refusals not said yet, and when they were last said.
#[derive(Debug, Default)]
pub(crate) struct Refusals {
    unsaid: u64,
    said_at: Option<Instant>,
}

impl Refusals {
    /// Counts one more, at `now`: how many there were since they were last said, if it is time to say so again.
    pub(crate) fn one_more(&mut self, now: Instant) -> Option<u64> {
        self.unsaid += 1;
        if self.said_at.is_some_and(|at| now < at + SAY_EVERY) {
            return None;
        }
        self.said_at = Some(now);
        Some(std::mem::take(&mut self.unsaid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals_are_said_once_a_minute_with_their_number() {
        let mut refusals = Refusals::default();
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        assert_eq!(refusals.one_more(start), Some(1));
        assert_eq!(refusals.one_more(after(1)), None);
        assert_eq!(refusals.one_more(after(59)), None);
        assert_eq!(refusals.one_more(after(60)), Some(3));
        assert_eq!(refusals.one_more(after(61)), None);
    }
}
