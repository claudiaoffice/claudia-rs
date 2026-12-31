//! What the core does while the program runs, and what the program does about it: started for the first window, stopped after
//! the last one.

/// How the core stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Phase {
    /// It does not run.
    #[default]
    Off,
    /// It was started, and does not serve yet.
    Starting,
    /// It serves the windows' pages.
    Serving,
    /// It was stopped, and is closing its documents.
    Stopping,
}

/// What has happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    /// A window opened, or the person asked for another try in one that says what went wrong.
    Asked,
    /// The core serves.
    Started,
    /// The core could not start.
    Refused,
    /// The core has ended.
    Ended,
    /// The last window closed.
    NoWindows,
}

/// What the program is to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Deed {
    /// Nothing for now.
    Wait,
    /// Start the core.
    Start,
    /// Show the page in every window that shows none.
    ShowPages,
    /// Stop the core.
    Stop,
    /// Say in every window that the core could not start.
    SayRefused,
    /// Say in every window that the core has ended.
    SayEnded,
    /// End the program.
    Leave,
}

impl Phase {
    /// The phase after `event`, and what to do; `windows` says whether any is open now.
    pub(crate) fn after(self, event: Event, windows: bool) -> (Self, Deed) {
        match (self, event) {
            (Self::Off, Event::Asked) => (Self::Starting, Deed::Start),
            (Self::Starting, Event::Started) | (Self::Serving, Event::Asked) if windows => {
                (Self::Serving, Deed::ShowPages)
            }
            // Its windows were closed meanwhile.
            (Self::Starting, Event::Started) | (Self::Serving, Event::NoWindows) => (Self::Stopping, Deed::Stop),
            (Self::Starting, Event::Refused) if windows => (Self::Off, Deed::SayRefused),
            (Self::Serving, Event::Ended) => (Self::Off, Deed::SayEnded),
            // Somebody started an app again while the documents were being closed: only now is the folder free.
            (Self::Stopping, Event::Ended) if windows => (Self::Starting, Deed::Start),
            (Self::Off, Event::NoWindows) | (Self::Starting, Event::Refused) | (Self::Stopping, Event::Ended) => {
                (Self::Off, Deed::Leave)
            }
            (phase, _) => (phase, Deed::Wait),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The deeds for `events`, from a program that has just been started; each says whether a window is open then.
    fn deeds(events: &[(Event, bool)]) -> Vec<Deed> {
        let mut phase = Phase::default();
        events
            .iter()
            .map(|&(event, windows)| {
                let (next, deed) = phase.after(event, windows);
                phase = next;
                deed
            })
            .collect()
    }

    #[test]
    fn the_core_runs_from_the_first_window_to_the_last() {
        use Event::{Asked, Ended, NoWindows, Started};
        let day = [
            (Asked, true),
            (Asked, true),
            (Started, true),
            (Asked, true),
            (NoWindows, false),
            (Ended, false),
        ];
        assert_eq!(
            deeds(&day),
            [
                Deed::Start,
                Deed::Wait,
                Deed::ShowPages,
                Deed::ShowPages,
                Deed::Stop,
                Deed::Leave
            ]
        );
    }

    /// Must not break: E18.12. The key risk of stopping: a start right after the last window closed finds the folder still
    /// locked, or ends with the claudia that was stopping.
    #[test]
    fn must_not_break_a_start_while_the_core_stops_waits_for_it_and_starts_it_again() {
        use Event::{Asked, Ended, NoWindows, Started};
        let again = [
            (Asked, true),
            (Started, true),
            (NoWindows, false),
            (Asked, true),
            (Ended, true),
            (Started, true),
        ];
        assert_eq!(
            deeds(&again),
            [
                Deed::Start,
                Deed::ShowPages,
                Deed::Stop,
                Deed::Wait,
                Deed::Start,
                Deed::ShowPages
            ]
        );
        // Closed once more before it ended: nothing is started again.
        let left = [
            (Asked, true),
            (Started, true),
            (NoWindows, false),
            (Asked, true),
            (NoWindows, false),
            (Ended, false),
        ];
        assert_eq!(deeds(&left)[3..], [Deed::Wait, Deed::Wait, Deed::Leave]);
    }

    #[test]
    fn a_core_that_cannot_start_is_said_and_tried_again_when_asked() {
        use Event::{Asked, NoWindows, Refused, Started};
        let tried = [(Asked, true), (Refused, true), (Asked, true), (Started, true)];
        assert_eq!(
            deeds(&tried),
            [Deed::Start, Deed::SayRefused, Deed::Start, Deed::ShowPages]
        );
        let given_up = [(Asked, true), (Refused, true), (NoWindows, false)];
        assert_eq!(deeds(&given_up), [Deed::Start, Deed::SayRefused, Deed::Leave]);
    }

    #[test]
    fn a_window_closed_while_the_core_starts_ends_the_program_once_it_has() {
        use Event::{Asked, Ended, NoWindows, Refused, Started};
        let closed = [(Asked, true), (NoWindows, false), (Started, false), (Ended, false)];
        assert_eq!(deeds(&closed), [Deed::Start, Deed::Wait, Deed::Stop, Deed::Leave]);
        let refused = [(Asked, true), (NoWindows, false), (Refused, false)];
        assert_eq!(deeds(&refused), [Deed::Start, Deed::Wait, Deed::Leave]);
    }

    #[test]
    fn a_core_that_ends_by_itself_is_said_and_started_again_when_asked() {
        use Event::{Asked, Ended, Started};
        let broken = [(Asked, true), (Started, true), (Ended, true), (Asked, true)];
        assert_eq!(
            deeds(&broken),
            [Deed::Start, Deed::ShowPages, Deed::SayEnded, Deed::Start]
        );
    }
}
