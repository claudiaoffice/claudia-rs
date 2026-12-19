//! The text each window is shown (the design skeleton's Q4): what the document host keeps per window, what each window
//! should show now, and the text events that take one to the other.

use std::collections::{BTreeMap, BTreeSet};

use claudia_composes::paragraphs;
use claudia_core::replication::{Dot, PARAGRAPH_BREAK};
use claudia_core::storage::Store;

use super::shown_text::{ShownChar, compare};
use super::{DocumentHost, HostOutput, ShownChunk, ShownParagraph, ShownText, WindowCharId, creating};
use crate::host::{ProvisionalId, ProvisionalName, RequestToken, WindowEvent, WindowId};

/// What each attached window holds of the text, as it was last sent: the characters in order, breaks included.
#[derive(Debug, Default)]
pub(super) struct WindowsShown {
    held: BTreeMap<WindowId, Vec<ShownChar>>,
}

/// What a window should show: its characters in order, and the id of the paragraph that holds characters standing
/// before every visible break, if any do (D3073).
struct ShouldShow {
    characters: Vec<ShownChar>,
    first_paragraph: Option<Dot>,
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// The text a window just attached is shown, which it holds from now on.
    pub(super) fn shown_to_new(&mut self, window: WindowId) -> ShownText {
        let should = self.should_show(window);
        self.shown.held.insert(window, should.characters.clone());
        shown_text(&should)
    }

    /// The text `window` holds now.
    pub(super) fn shown_to(&mut self, window: WindowId) -> ShownText {
        let first_paragraph = self.should_show(window).first_paragraph;
        let characters = self.shown.held.get(&window).cloned().unwrap_or_default();
        shown_text(&ShouldShow {
            characters,
            first_paragraph,
        })
    }

    /// Forgets what `window` holds: it has left.
    pub(super) fn forget_shown(&mut self, window: WindowId) {
        self.shown.held.remove(&window);
    }

    /// Adds to `output` each window's text event: what takes the text it holds to what it should show now, after the
    /// renames `output` tells it (D3120: `named` is a rename, never a delete and an insert). `cause` is the window's
    /// request that made the change, echoed to that window only (D3011).
    pub(super) fn refresh(&mut self, output: &mut HostOutput, mut cause: Option<(WindowId, RequestToken)>) {
        for (window, event) in &output.windows {
            if let (WindowEvent::Named { session, names }, Some(held)) = (event, self.shown.held.get_mut(window)) {
                rename(held, *session, names);
            }
        }
        let windows: Vec<WindowId> = self.shown.held.keys().copied().collect();
        for window in windows {
            let should = self.should_show(window).characters;
            let Some(held) = self.shown.held.get_mut(&window) else {
                continue;
            };
            let operations = compare(held, &should);
            *held = should;
            if operations.is_empty() {
                continue;
            }
            let cause = cause.take_if(|(by, _)| *by == window).map(|(_, token)| token);
            output.windows.push((window, WindowEvent::Text { cause, operations }));
        }
    }

    /// What `window` should show now: the text of the author's branch as the author reads it, their own steps behind
    /// someone's claim shown (D3075); for the window of the live session, its locked text in place of its stretch,
    /// right after the character before it (Taiga #1117).
    fn should_show(&mut self, window: WindowId) -> ShouldShow {
        let author = self.folder.author();
        let branch = self.sessions.branch().clone();
        let view = self.replica.author_branch_view(&branch, author);
        let Some(text) = view.text(&creating::text()) else {
            return ShouldShow {
                characters: Vec::new(),
                first_paragraph: None,
            };
        };
        let mut characters: Vec<ShownChar> = text
            .elements()
            .filter(claudia_core::replication::SequenceElement::is_visible)
            .map(|element| ShownChar {
                id: WindowCharId::Real(element.dot),
                character: *element.value,
            })
            .collect();
        let first_paragraph = paragraphs(text).first().map(|paragraph| paragraph.id);
        if let Some(live) = self.sessions.live_text().filter(|live| live.window == window) {
            let stretch: BTreeSet<Dot> = live.stretch.into_iter().collect();
            characters.retain(|shown| !matches!(shown.id, WindowCharId::Real(dot) if stretch.contains(&dot)));
            let at = match live.before_stretch {
                None => Some(0),
                Some(before) => characters
                    .iter()
                    .position(|shown| shown.id == WindowCharId::Real(before))
                    .map(|index| index + 1),
            };
            if let Some(at) = at {
                let locked = live
                    .locked_text
                    .into_iter()
                    .map(|(id, character)| ShownChar { id, character });
                characters.splice(at..at, locked);
            }
        }
        ShouldShow {
            characters,
            first_paragraph,
        }
    }
}

/// Renames in `held` the provisional ids of `session` that `names` names (D3120).
fn rename(held: &mut [ShownChar], session: u64, names: &[ProvisionalName]) {
    for shown in held {
        let WindowCharId::Provisional(ProvisionalId { session: of, local }) = shown.id else {
            continue;
        };
        if of != session {
            continue;
        }
        let entry = names
            .iter()
            .find(|name| local >= name.from && local - name.from < name.count);
        if let Some(name) = entry {
            shown.id = WindowCharId::Real(Dot {
                opening: name.to.opening,
                counter: name.to.counter + (local - name.from),
            });
        }
    }
}

/// `should` in paragraphs of text chunks, as composes reads a text (D3073, D3124): the characters before the first
/// visible break belong to the first paragraph.
fn shown_text(should: &ShouldShow) -> ShownText {
    let mut start: Vec<ShownChunk> = Vec::new();
    let mut paragraphs: Vec<ShownParagraph> = Vec::new();
    let mut last: Option<WindowCharId> = None;
    for shown in &should.characters {
        if shown.character == PARAGRAPH_BREAK
            && let WindowCharId::Real(id) = shown.id
        {
            let chunks = if paragraphs.is_empty() {
                std::mem::take(&mut start)
            } else {
                Vec::new()
            };
            paragraphs.push(ShownParagraph { id, chunks });
            last = None;
            continue;
        }
        let chunks = paragraphs
            .last_mut()
            .map_or(&mut start, |paragraph| &mut paragraph.chunks);
        match chunks.last_mut() {
            Some(chunk) if last.is_some_and(|last| super::shown_text::follows(last, shown.id)) => {
                chunk.text.push(shown.character);
            }
            _ => chunks.push(ShownChunk {
                first: shown.id,
                text: shown.character.to_string(),
            }),
        }
        last = Some(shown.id);
    }
    if paragraphs.is_empty()
        && !start.is_empty()
        && let Some(id) = should.first_paragraph
    {
        paragraphs.push(ShownParagraph { id, chunks: start });
    }
    ShownText { paragraphs }
}

#[cfg(test)]
mod tests;
