//! The document's cover (D3277): the line everybody can read, which this device writes from the people records as somebody signs in and whenever
//! they say otherwise. While the document is locked, it is all the device can say of it.

use std::collections::BTreeSet;

use claudia_core::people::{Cover, DocumentApp, PeopleChange};
use claudia_core::storage::{CoverLine, Store};

use super::{DocumentHost, HostNow, HostOutput};
use crate::Error;
use crate::host::PeopleBytes;

/// How many seconds go by before the line says anew when the document changed.
const SAID_AGAIN_AFTER: u64 = 60;

/// What a document was offered with, which is all a first copy of it can say until somebody signs in.
#[derive(Clone, PartialEq, Eq)]
pub struct OfferedAs {
    /// What it is called; empty when it has no name.
    pub title: String,
    /// The app it belongs to.
    pub app: DocumentApp,
}

impl std::fmt::Debug for OfferedAs {
    /// Leaves the title out, so that it reaches no log (coding standards §6).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OfferedAs")
            .field("app", &self.app)
            .finish_non_exhaustive()
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// What the document is called; `None` when it has no name, or this device doesn't know it yet. Never log it (coding standards §6).
    pub(crate) fn document_name(&self) -> Option<&str> {
        let title = self.cover.as_ref().map(|cover| cover.title.as_str());
        title.filter(|title| !title.is_empty())
    }

    /// Gives the new document its first cover, called `title`, as who is signed in at `now` creates it: a record of theirs, and the line.
    pub(super) fn give_first_cover(&mut self, title: &str, now: HostNow) -> Result<(), Error> {
        let cover = Cover {
            title: title.to_owned(),
            description: String::new(),
            keywords: Vec::new(),
            // The one app whose documents this program makes yet.
            app: DocumentApp::Composes,
            created: now.wall_seconds,
        };
        self.changed = Some(now.wall_seconds);
        self.write_cover(CoverLine::of(&cover, self.changed))
            .map_err(|error| Error::Document(Box::new(error)))?;
        // Without a key only tests are signed in.
        if self.signed_in().is_none_or(|signed_in| signed_in.signing.is_none()) {
            return Ok(());
        }
        let replaces = BTreeSet::new();
        let record = self.signed_by_the_owner(PeopleChange::CoverSet { cover, replaces })?;
        let people = PeopleBytes {
            records: vec![record],
            ..PeopleBytes::default()
        };
        // Within the limits, and nobody is connected to be sent it.
        let _: HostOutput = self.take_people(None, people, now).unwrap_or_default();
        if self.write_failed {
            return Err(Error::StoreFailed);
        }
        Ok(())
    }

    /// Lets a first copy say what it was offered with.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub(crate) fn is_offered_as(&mut self, offered: OfferedAs) -> Result<(), Error> {
        let line = CoverLine {
            title: offered.title,
            description: String::new(),
            keywords: Vec::new(),
            app: offered.app,
            created: None,
            changed: None,
        };
        self.write_cover(line).map_err(|error| Error::Document(Box::new(error)))
    }

    /// Writes the line as the people records have the cover, for who is signed in, if it says anything else. A failure closes the document (D3093).
    pub(super) fn follow_the_cover(&mut self) {
        let signed_in = self.signed_in();
        let cover = signed_in.and_then(|signed_in| signed_in.people.cover(&signed_in.part.as_ref()?.read().records));
        let Some(cover) = cover else {
            // Its owner's cover is still to come.
            return;
        };
        let changed = self.cover.as_ref().and_then(|line| line.changed);
        let line = CoverLine::of(&cover, changed);
        if self.cover.as_ref() != Some(&line) {
            let kept = self.write_cover(line);
            self.close_if_not_kept(&kept);
        }
    }

    /// A step was kept at `now`. The line says so at most once a minute, as each time writes another: so a copy of the file made meanwhile, and the
    /// list after a crash, are right to the minute.
    pub(super) fn has_changed(&mut self, now: HostNow) {
        self.changed = Some(now.wall_seconds);
        let said = self.cover.as_ref().and_then(|line| line.changed);
        if said.is_none_or(|said| now.wall_seconds.abs_diff(said) >= SAID_AGAIN_AFTER) {
            self.keep_when_changed();
        }
    }

    /// Keeps in the line when this device last kept a step.
    pub(super) fn keep_when_changed(&mut self) {
        if self.write_failed || self.cover.as_ref().is_some_and(|line| line.changed == self.changed) {
            return;
        }
        let line = match &self.cover {
            Some(line) => CoverLine {
                changed: self.changed,
                ..line.clone()
            },
            // One without a cover counts as a text (D3277).
            None if self.changed.is_some() => CoverLine {
                title: String::new(),
                description: String::new(),
                keywords: Vec::new(),
                app: DocumentApp::Composes,
                created: None,
                changed: self.changed,
            },
            None => return,
        };
        if self.write_cover(line).is_err() {
            // The front page shows an older time: the document is none the worse for it, and its next write tells whether the store failed.
            tracing::warn!("when a document last changed could not be kept in its file");
        }
    }

    fn write_cover(&mut self, line: CoverLine) -> Result<(), S::Error> {
        self.keeper_mut().set_cover(&line)?;
        self.cover = Some(line);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_reaches_no_log() {
        let offered = OfferedAs {
            title: "Thesis".to_owned(),
            app: DocumentApp::Composes,
        };
        let said = format!("{offered:?}");
        assert!(said.contains("Composes") && !said.contains("Thesis"), "{said}");
    }
}
