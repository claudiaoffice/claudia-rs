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
    /// `before` kept ones waited, and `after` do at `now`: with more of them it begins anew, and with none it ends.
    pub(super) fn follow(&mut self, before: usize, after: usize, now: HostNow) {
        if after == 0 {
            self.next = None;
        } else if after > before {
            self.next = Some(Next::after(ASK_ANEW_AFTER, now));
        }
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
        asking.follow(0, 1, at(100));
        let asked: Vec<u64> = (100..1000).filter(|&now| asking.is_due(at(now))).collect();
        assert_eq!(asked, [103, 108, 117, 134, 167]);
        assert_eq!(asking.deadline(), None);
    }

    #[test]
    fn it_begins_anew_only_when_more_waits_and_ends_when_nothing_does() {
        let mut asking = Asking::default();
        asking.follow(0, 2, at(0));
        assert_eq!(asking.deadline(), Some(3));
        asking.follow(2, 2, at(1));
        asking.follow(2, 1, at(1));
        assert_eq!(asking.deadline(), Some(3), "neither the same nor less");
        asking.follow(1, 2, at(2));
        assert_eq!(asking.deadline(), Some(5));
        asking.follow(2, 0, at(3));
        assert_eq!(asking.deadline(), None);
        asking.follow(0, 0, at(3));
        assert_eq!(asking.deadline(), None);
    }
}
