//! The previews each window is shown (D3120, D3133): what is typed in lock sessions, outside the history.
//! The document host keeps the newest preview of each session, by a number that grows, so that one arriving late never
//! overwrites a newer one; and the set each window welcomed was last sent, so that it sends a window its set only when it
//! changed. The window that types in a session is never sent its preview: it shows the locked text as its text.

use std::collections::BTreeMap;

use super::sessions::LiveText;
use crate::host::{PreviewId, TypingPreview, Typist, WindowEvent, WindowId};

/// The previews kept, and what each window was sent.
#[derive(Debug, Default)]
pub(super) struct Previews {
    /// The newest preview under each id.
    latest: BTreeMap<PreviewId, Numbered>,
    /// The set each attached window was last sent.
    sent: BTreeMap<WindowId, Vec<TypingPreview>>,
}

/// A preview with its number, and the window it is typed in, if it is one of this device's.
#[derive(Debug)]
struct Numbered {
    number: u64,
    typed_in: Option<WindowId>,
    preview: TypingPreview,
}

impl Previews {
    /// Takes in `preview`, numbered `number`, typed in `typed_in` if it is this device's: kept in place of the one under
    /// its id only if its number is greater (D3133, D3162), so that a preview that comes late is ignored.
    pub(super) fn offer(&mut self, number: u64, typed_in: Option<WindowId>, preview: TypingPreview) {
        if self.latest.get(&preview.id).is_some_and(|kept| kept.number >= number) {
            return;
        }
        self.latest.insert(
            preview.id,
            Numbered {
                number,
                typed_in,
                preview,
            },
        );
    }

    /// Takes in this device's live session, if any: its preview, numbered after the one kept when it changed. The
    /// previews of its sessions that ended are forgotten.
    pub(super) fn own(&mut self, live: Option<&LiveText>) {
        let own = live.map(|live| (live.window, preview_of(live)));
        let current = own.as_ref().map(|(_, preview)| preview.id);
        self.latest
            .retain(|&id, _| !matches!(id, PreviewId::Session(_)) || Some(id) == current);
        let Some((window, preview)) = own else {
            return;
        };
        let number = match self.latest.get(&preview.id) {
            Some(kept) if kept.preview == preview => return,
            Some(kept) => kept.number + 1,
            None => 1,
        };
        self.offer(number, Some(window), preview);
    }

    /// Takes in the previews of other devices' claims as they stand now, in place of those kept before (D3162): the
    /// document host keeps their numbers itself.
    pub(super) fn peers(&mut self, previews: Vec<TypingPreview>) {
        self.latest.retain(|id, _| !matches!(id, PreviewId::Claim(_)));
        for preview in previews {
            self.latest.insert(
                preview.id,
                Numbered {
                    number: 0,
                    typed_in: None,
                    preview,
                },
            );
        }
    }

    /// The set `window` is to show now, which it is taken to show from now on: a window just attached is welcomed with
    /// it.
    pub(super) fn welcome(&mut self, window: WindowId) -> Vec<TypingPreview> {
        let set: Vec<TypingPreview> = self.shown_to(window).cloned().collect();
        self.sent.insert(window, set.clone());
        set
    }

    /// Adds to `output`, for each window welcomed, the set it was last sent without the previews that went, or whose
    /// place changed, if any. Sent before the window's text event, so that a preview goes before the real text comes,
    /// and none names a character that text event deletes, as when the branch no longer holds the character before a
    /// stretch (D3133). The previews that came or changed are sent after it, by [`Previews::refresh`], since a new one
    /// may hold characters only that text event brings, as at a hand-over. A keystroke changes no place, so it sends
    /// nothing here.
    pub(super) fn retire(&mut self, output: &mut Vec<(WindowId, WindowEvent)>) {
        for (&window, sent) in &mut self.sent {
            let before = sent.len();
            sent.retain(|preview| {
                self.latest.get(&preview.id).is_some_and(|kept| {
                    kept.preview.after == preview.after && kept.preview.char_range == preview.char_range
                })
            });
            if sent.len() != before {
                output.push((window, WindowEvent::Previews(sent.clone())));
            }
        }
    }

    /// Adds to `output` the set of each window welcomed whose set changed since it was last sent. A set is compared
    /// before it is copied, as a preview may hold a long text (D3133).
    pub(super) fn refresh(&mut self, output: &mut Vec<(WindowId, WindowEvent)>) {
        let windows: Vec<WindowId> = self.sent.keys().copied().collect();
        for window in windows {
            if self
                .sent
                .get(&window)
                .is_some_and(|sent| sent.iter().eq(self.shown_to(window)))
            {
                continue;
            }
            let set: Vec<TypingPreview> = self.shown_to(window).cloned().collect();
            self.sent.insert(window, set.clone());
            output.push((window, WindowEvent::Previews(set)));
        }
    }

    /// Forgets what `window` was sent: it has left, or is let go.
    pub(super) fn forget(&mut self, window: WindowId) {
        self.sent.remove(&window);
    }

    /// The previews `window` is to show: every one kept but those it types in, and those that hold no character that
    /// was there before and read nothing, which show nothing (D3133).
    pub(super) fn shown_to(&self, window: WindowId) -> impl Iterator<Item = &TypingPreview> {
        self.latest
            .values()
            .filter(move |kept| kept.typed_in != Some(window))
            .filter(|kept| kept.preview.char_range.is_some() || !kept.preview.text.is_empty())
            .map(|kept| &kept.preview)
    }
}

/// The preview of the live session `live` (D3120): its locked text in place of its stretch, right after the character
/// before it, and its caret counted in characters, which are Unicode scalar values (D3123). Characters typed and
/// deleted again are not in the locked text, so they never reach another window.
fn preview_of(live: &LiveText) -> TypingPreview {
    TypingPreview {
        id: PreviewId::Session(live.session),
        typist: Typist::OwnWindow,
        after: live.before_stretch,
        char_range: live
            .stretch
            .first()
            .zip(live.stretch.last())
            .map(|(&first, &last)| (first, last)),
        text: live.locked_text.iter().map(|&(_, character)| character).collect(),
        caret: u64::try_from(live.cursor).unwrap_or(u64::MAX),
    }
}

#[cfg(test)]
mod tests;
