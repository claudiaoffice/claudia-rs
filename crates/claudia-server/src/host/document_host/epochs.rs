//! The document host's core, for the epochs of a document (D3260, D3264, D3276): which one is written with, and giving keys, unasked, to
//! everybody who counts and lacks some.

use std::collections::BTreeSet;

use claudia_core::people::EpochForWriting;
use claudia_core::storage::Store;

use super::people::Most;
use super::signing_in::SignedIn;
use super::{DocumentHost, HostNow, HostOutput};
use crate::host::connections::{ConnectionEvent, ConnectionKey};
use crate::host::people::PeopleBytes;
use crate::program::random;
use crate::sealed::EpochsNow;

/// How often keys are given in one go, at most: each time the records say what is still to be done. More would mean that they never say that all is.
const GIVEN_AT_ONCE: usize = 8;

/// Within how many seconds a device gives keys that others may give as well.
const GIVEN_WITHIN: u64 = 10;

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Works out the epochs anew, as the people records or the keys here changed, and what everything is sealed and opened with from now on.
    pub(super) fn work_out_the_epochs_anew(&mut self) {
        let Some(SignedIn {
            part: Some(part),
            people,
            user,
            epochs,
            reading,
            ..
        }) = self.signed_in_mut()
        else {
            return;
        };
        *epochs = EpochsNow::of(part, people, *user);
        if let (Some(epochs), Some(reading)) = (epochs, reading) {
            epochs.hang_on(part, reading.keyring());
        }
    }

    /// Begins an epoch, or gives the keys of one, until who is signed in can write and everybody who counts can read; what is made is added to `news`.
    pub(super) fn give_keys(&mut self, news: &mut PeopleBytes) {
        self.gives_keys_at = None;
        for _ in 0..GIVEN_AT_ONCE {
            let Some(SignedIn {
                part: Some(part),
                people,
                signing: Some(signing),
                epochs: Some(epochs),
                ..
            }) = self.signed_in()
            else {
                return;
            };
            let Some(does) = epochs.to_do() else { return };
            let Ok(Some(given)) = epochs.give(does, part, people, signing) else {
                // No random numbers: another device does it, or this one at the next start.
                tracing::warn!("the keys of a document could not be given");
                return;
            };
            let people = PeopleBytes {
                epoch_keys: vec![given.line],
                records: vec![given.record],
                key_slots: Vec::new(),
            };
            let kept = self.keep_people(people, Most::ANY, news);
            self.close_if_not_kept(&kept);
            if kept.is_err() {
                return;
            }
        }
    }

    /// Has this device give keys in a while, if there are any to give: others may do it as well, and only the first has to. A line with keys that
    /// comes just after its record is here by then.
    pub(super) fn give_keys_in_a_while(&mut self, now: HostNow) {
        let epochs = self.signed_in().and_then(|signed_in| signed_in.epochs.as_ref());
        if epochs.is_none_or(|epochs| epochs.to_do().is_none()) {
            self.gives_keys_at = None;
        } else if self.gives_keys_at.is_none() {
            let seconds = 1 + random::draw().unwrap_or_default() % GIVEN_WITHIN;
            self.gives_keys_at = Some(HostNow {
                wall_seconds: now.wall_seconds.saturating_add(seconds),
            });
        }
    }

    /// Gives keys, if it is time.
    pub(super) fn give_keys_if_due(&mut self, now: HostNow) -> HostOutput {
        if self.gives_keys_at.is_none_or(|at| at > now) {
            return HostOutput::default();
        }
        self.gives_keys_now()
    }

    /// Gives keys now. What goes to the connections is in the output.
    fn gives_keys_now(&mut self) -> HostOutput {
        let mut news = PeopleBytes::default();
        self.give_keys(&mut news);
        let mut connections: Vec<(_, ConnectionEvent)> = self.to_subscribed_to_people(None, news);
        connections.extend(self.ask_for_openings_passed_over());
        HostOutput {
            connections,
            ..HostOutput::default()
        }
    }

    /// Follows, at `now`, whether a people record names something that isn't here: a line with keys, or how a confirmed user came in. It was passed over or
    /// forgotten while nothing named it, here or on the way. Without it, somebody could lack keys that they were given, or nobody could write.
    pub(super) fn ask_for_what_is_named(&mut self, now: HostNow) {
        let mut lines = self.lines_named();
        if let Some(part) = self.signed_in().and_then(|signed_in| signed_in.part.as_ref()) {
            lines.retain(|&line| !part.has_line(line));
        }
        let mut lacking: BTreeSet<[u8; 32]> = lines.into_iter().map(|line| line.0).collect();
        if let Some(people) = self.people() {
            lacking.extend(people.lacking_acceptances().iter().map(|record| record.0));
        }
        if lacking.is_empty() {
            self.asking_for_keys.end();
        } else if !lacking.is_subset(&self.named_and_lacking) && self.asking_for_keys.deadline().is_none() {
            self.asking_for_keys.begin(now);
        }
        self.named_and_lacking = lacking;
    }

    /// Asks every connection caught up for what of the people part isn't here, if it is time.
    pub(super) fn ask_for_keys_if_due(&mut self, now: HostNow) -> Vec<(ConnectionKey, ConnectionEvent)> {
        if !self.asking_for_keys.is_due(now) {
            return Vec::new();
        }
        // A store that can't be read fails with its next write, which closes the document.
        let Ok(have) = self.people_have() else {
            return Vec::new();
        };
        let caught_up = self.connections.caught_up();
        caught_up
            .map(|connection| (connection, ConnectionEvent::AskPeopleAnew(have.clone())))
            .collect()
    }

    /// Whether who is signed in has an epoch to write with that nobody can read who is out.
    pub(super) fn can_write(&self) -> bool {
        let epochs = self.signed_in().and_then(|signed_in| signed_in.epochs.as_ref());
        // Nobody has keys in tests of what a document host does, and nothing is sealed.
        epochs.map_or(self.sealing.is_none(), |epochs| {
            matches!(epochs.to_write, Some(EpochForWriting::Use(_)))
        })
    }

    /// Makes sure that who is signed in [can write](Self::can_write), beginning or sharing an epoch at once if it takes that; and says whether they
    /// can. They can't while somebody who is out can read every epoch here and nobody confirmed them yet (D3276).
    pub(super) fn ready_to_write(&mut self) -> (bool, HostOutput) {
        if self.can_write() {
            return (true, HostOutput::default());
        }
        let output = self.gives_keys_now();
        (self.can_write() || self.write_failed, output)
    }

    /// Recovers at `now` what a crash left who is signed in, if that waited for an epoch to write with: what they had typed is not for who is out.
    pub(super) fn recover_if_it_waited(&mut self, now: HostNow) -> HostOutput {
        if !self.recovers_later || !self.can_write() {
            return HostOutput::default();
        }
        self.recovers_later = false;
        self.recover(now)
    }
}
