//! When the other devices are asked anew for what kept steps and lock entries follow and is not here (D3265): a few times, each
//! after a longer wait, as a dishonest device can name what never existed.

use super::HostNow;
use super::buffer_shares::ASK_ANEW_AFTER;

/// The longest wait before a last time: after 2, 4, 8, 16 and 32 seconds, nobody is asked any more.
const LONGEST_WAIT: u64 = 32;

/// When everybody connected is asked next, if at all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Asking {
    next: Option<Next>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Next {
    /// The wall second at which it is.
    at: u64,
    /// How long the wait before it is.
    wait: u64,
}

impl Next {
    /// After `wait` seconds at least from `now`: the clock counts whole ones, so one more.
    fn after(wait: u64, now: HostNow) -> Self {
        Self {
            at: now.wall_seconds.saturating_add(wait + 1),
            wait,
        }
    }
}

impl Asking {
    /// Something new waits at `now`, or somebody new is connected who may have it: it begins anew, but not later than it was
    /// due, as more may come all the time.
    pub(super) fn begin(&mut self, now: HostNow) {
        let mut next = Next::after(ASK_ANEW_AFTER, now);
        if let Some(due) = self.next {
            next.at = next.at.min(due.at);
        }
        self.next = Some(next);
    }

    /// Nothing waits any more.
    pub(super) fn end(&mut self) {
        self.next = None;
    }

    /// Whether everybody is to be asked at `now`; then the next time is twice as long away.
    pub(super) fn is_due(&mut self, now: HostNow) -> bool {
        let Some(due) = self.next.filter(|next| next.at <= now.wall_seconds) else {
            return false;
        };
        let wait = due.wait * 2;
        self.next = (wait <= LONGEST_WAIT).then(|| Next::after(wait, now));
        true
    }

    /// The wall second of the next time.
    pub(super) fn deadline(&self) -> Option<u64> {
        self.next.map(|next| next.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(wall_seconds: u64) -> HostNow {
        HostNow { wall_seconds }
    }

    #[test]
    fn everybody_is_asked_five_times_each_after_twice_as_long() {
        let mut asking = Asking::default();
        asking.begin(at(100));
        let asked: Vec<u64> = (100..1000).filter(|&now| asking.is_due(at(now))).collect();
        assert_eq!(asked, [103, 108, 117, 134, 167]);
        assert_eq!(asking.deadline(), None);
    }

    #[test]
    fn more_that_waits_begins_it_anew_and_never_puts_it_off() {
        let mut asking = Asking::default();
        let mut asked = Vec::new();
        for now in 0..12 {
            asking.begin(at(now));
            if asking.is_due(at(now)) {
                asked.push(now);
            }
        }
        assert_eq!(asked, [3, 7, 11]);
        asking.end();
        assert_eq!(asking.deadline(), None);
    }
}
