//! The text each window is shown (the design skeleton's Q4): what the document host keeps per window, what each window
//! should show now, and the text events that take one to the other.

use std::collections::{BTreeMap, BTreeSet};

use claudia_composes::paragraphs;
use claudia_core::replication::{Dot, PARAGRAPH_BREAK};
use claudia_core::storage::Store;

use super::shown_text::{ShownChar, compare};
use super::{DocumentHost, HostOutput, ShownChunk, ShownParagraph, ShownText, WindowCharId};
use crate::host::{ProvisionalId, ProvisionalName, RequestToken, WindowEvent, WindowId};

/// What each attached window holds of the text, as it was last sent: the characters in the order the window holds
/// them, breaks included. That is the order of [`ShownText`], each break before the characters of its paragraph, so
/// characters that stand before the first visible break in the history come right after it here (D3073), and a text
/// with no visible break starts with the break that names its paragraph, a tombstone.
#[derive(Debug, Default)]
pub(super) struct WindowsShown {
    held: BTreeMap<WindowId, Vec<ShownChar>>,
}

impl WindowsShown {
    /// The characters `window` holds; `None` when it is not attached.
    pub(super) fn held_by(&self, window: WindowId) -> Option<&[ShownChar]> {
        self.held.get(&window).map(Vec::as_slice)
    }
}

/// What a window should show: its characters in order, and, for a text with no visible break, the id of the paragraph
/// that holds them (D3073).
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
        let base = self.base();
        let text = shown_text(&ShouldShow {
            characters: self.should_show(&base.characters, window),
            first_paragraph: base.first_paragraph,
        });
        self.shown.held.insert(window, characters_of(&text));
        text
    }

    /// The text `window` holds now; `None` when it is not attached.
    pub(super) fn shown_to(&self, window: WindowId) -> Option<ShownText> {
        let characters = self.shown.held.get(&window)?.clone();
        Some(shown_text(&ShouldShow {
            characters,
            first_paragraph: None,
        }))
    }

    /// Forgets what `window` holds: it has left.
    pub(super) fn forget_shown(&mut self, window: WindowId) {
        self.shown.held.remove(&window);
    }

    /// Adds to `output` each window's text event: what takes the text it holds to what it should show now, after the
    /// renames `output` tells it (D3120: `named` is a rename, never a delete and an insert). `cause` is the window's
    /// request that made the change, echoed to that window only (D3011): everything the request changed in that
    /// window's text, the end of another window's session it took the lock over from included.
    pub(super) fn refresh(&mut self, output: &mut HostOutput, mut cause: Option<(WindowId, RequestToken)>) {
        for (window, event) in &output.windows {
            if let (WindowEvent::Named { session, names }, Some(held)) = (event, self.shown.held.get_mut(window)) {
                rename(held, *session, names);
            }
        }
        if self.shown.held.is_empty() {
            return;
        }
        let base = self.base();
        let windows: Vec<WindowId> = self.shown.held.keys().copied().collect();
        for window in windows {
            let should = characters_of(&shown_text(&ShouldShow {
                characters: self.should_show(&base.characters, window),
                first_paragraph: base.first_paragraph,
            }));
            let held = self.shown.held.entry(window).or_default();
            let operations = compare(held, &should);
            *held = should;
            if operations.is_empty() {
                continue;
            }
            let cause = cause.take_if(|(by, _)| *by == window).map(|(_, token)| token);
            output.windows.push((window, WindowEvent::Text { cause, operations }));
        }
    }

    /// What every window of the author should show but the live session's: the text of the author's branch as the
    /// author reads it, their own steps behind someone's claim shown (D3075). One read for every window.
    fn base(&mut self) -> ShouldShow {
        let nothing = ShouldShow {
            characters: Vec::new(),
            first_paragraph: None,
        };
        let Some(user) = self.user() else {
            return nothing;
        };
        let branch = self.branch().clone();
        let Some(replica) = self.replica_mut() else {
            return nothing;
        };
        let view = replica.author_branch_view(&branch, user);
        let Some(text) = view.text(&claudia_composes::body_key()) else {
            return nothing;
        };
        let characters: Vec<ShownChar> = text
            .elements()
            .filter(claudia_core::replication::SequenceElement::is_visible)
            .map(|element| ShownChar {
                id: WindowCharId::Real(element.dot),
                character: *element.value,
            })
            .collect();
        // Only a text with no visible break needs composes' rule for its paragraph's id (D3073).
        let first_paragraph = if characters.iter().any(|shown| shown.character == PARAGRAPH_BREAK) {
            None
        } else {
            paragraphs(text).first().map(|paragraph| paragraph.id)
        };
        ShouldShow {
            characters,
            first_paragraph,
        }
    }

    /// What `window` should show now, from `base`: for the window of the live session, its locked text in place of its
    /// stretch, right after the character before it (Taiga #1117); for any other, `base` itself.
    fn should_show(&self, base: &[ShownChar], window: WindowId) -> Vec<ShownChar> {
        let mut characters = base.to_vec();
        if let Some(live) = self.live_text().filter(|live| live.window == window) {
            let stretch: BTreeSet<Dot> = live.stretch.into_iter().collect();
            characters.retain(|shown| !matches!(shown.id, WindowCharId::Real(dot) if stretch.contains(&dot)));
            // The character before the stretch is one the session reads in this text, so it stands in it.
            let at = live.before_stretch.map_or(0, |before| {
                characters
                    .iter()
                    .position(|shown| shown.id == WindowCharId::Real(before))
                    .map_or(characters.len(), |index| index + 1)
            });
            let locked = live
                .locked_text
                .into_iter()
                .map(|(id, character)| ShownChar { id, character });
            characters.splice(at..at, locked);
        }
        characters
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
    // As composes: without a visible break, one paragraph named by the first break, a tombstone, if the text ever held
    // one; empty when nothing is visible.
    if paragraphs.is_empty()
        && let Some(id) = should.first_paragraph
    {
        paragraphs.push(ShownParagraph { id, chunks: start });
    }
    ShownText { paragraphs }
}

/// The characters of `text` in the order a window holds them: each paragraph's break, then its characters.
fn characters_of(text: &ShownText) -> Vec<ShownChar> {
    let mut characters = Vec::new();
    for paragraph in &text.paragraphs {
        characters.push(ShownChar {
            id: WindowCharId::Real(paragraph.id),
            character: PARAGRAPH_BREAK,
        });
        for chunk in &paragraph.chunks {
            let mut id = chunk.first;
            for character in chunk.text.chars() {
                characters.push(ShownChar { id, character });
                id = next_of(id);
            }
        }
    }
    characters
}

/// The id counted right after `id`, in its id series.
fn next_of(id: WindowCharId) -> WindowCharId {
    match id {
        WindowCharId::Real(dot) => WindowCharId::Real(Dot {
            opening: dot.opening,
            counter: dot.counter.saturating_add(1),
        }),
        WindowCharId::Provisional(ProvisionalId { session, local }) => WindowCharId::Provisional(ProvisionalId {
            session,
            local: local.saturating_add(1),
        }),
    }
}

#[cfg(test)]
mod tests;
