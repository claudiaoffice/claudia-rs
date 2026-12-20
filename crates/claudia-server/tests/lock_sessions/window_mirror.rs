//! A window as the browser keeps it (D3011, D3120): the text it holds, by id, changed only by the events it is sent.
//! It holds no tombstones and merges nothing: it applies what the core placed, and renames at `named`.

use claudia_core::replication::{Dot, PARAGRAPH_BREAK};
use claudia_server::host::{
    ProvisionalId, ShownText, ShownTextOperation, TypingPreview, WindowCharId, WindowEvent, WindowId,
};

use super::device::Event;

/// The text one window holds.
#[derive(Debug, Clone)]
pub(crate) struct WindowMirror {
    window: WindowId,
    characters: Vec<(WindowCharId, char)>,
    /// The previews it was last sent (D3133).
    previews: Vec<TypingPreview>,
}

impl WindowMirror {
    /// The window `window`, holding `text`, as it was welcomed or answered.
    pub(crate) fn new(window: WindowId, text: &ShownText) -> Self {
        let mut characters = Vec::new();
        for paragraph in &text.paragraphs {
            characters.push((WindowCharId::Real(paragraph.id), PARAGRAPH_BREAK));
            for chunk in &paragraph.chunks {
                characters.extend(
                    chunk
                        .text
                        .chars()
                        .zip(0..)
                        .map(|(value, k)| (next(chunk.first, k), value)),
                );
            }
        }
        Self {
            window,
            characters,
            previews: Vec::new(),
        }
    }

    /// Applies the window's events among `events`, in order; returns its text events.
    pub(crate) fn apply(&mut self, events: &[Event]) -> Vec<WindowEvent> {
        let mut texts = Vec::new();
        for event in events {
            let Event::Window(to, event) = event else {
                continue;
            };
            if *to != self.window {
                continue;
            }
            match event {
                WindowEvent::Named { session, names } => {
                    for (id, _) in &mut self.characters {
                        if let WindowCharId::Provisional(ProvisionalId { session: of, local }) = *id
                            && of == *session
                            && let Some(name) = names
                                .iter()
                                .find(|name| local >= name.from && local < name.from + name.count)
                        {
                            *id = WindowCharId::Real(Dot {
                                opening: name.to.opening,
                                counter: name.to.counter + local - name.from,
                            });
                        }
                    }
                }
                WindowEvent::Text { operations, .. } => {
                    for operation in operations {
                        self.operate(operation);
                    }
                    texts.push(event.clone());
                }
                WindowEvent::Previews(previews) => self.previews.clone_from(previews),
                _ => {}
            }
        }
        texts
    }

    /// The text, `¶` for a paragraph break, the first one left out, as `Device::ben_text` gives it.
    pub(crate) fn text(&self) -> String {
        let text: String = self
            .characters
            .iter()
            .map(|&(_, value)| if value == PARAGRAPH_BREAK { '¶' } else { value })
            .collect();
        text.trim_start_matches('¶').to_owned()
    }

    /// The window.
    pub(crate) fn window(&self) -> WindowId {
        self.window
    }

    /// The previews it shows now.
    pub(crate) fn previews(&self) -> &[TypingPreview] {
        &self.previews
    }

    /// What it draws, as [`WindowMirror::text`] gives it: each preview's text in place of its words held, right after
    /// the character before them, as the web draws it (Taiga #1056).
    pub(crate) fn drawn(&self) -> String {
        let mut characters: Vec<char> = self.characters.iter().map(|&(_, value)| value).collect();
        let ids = self.ids();
        // From the last place in the text to the first, so that the places before stay where they are.
        let mut places: Vec<(usize, usize, &str)> = self
            .previews
            .iter()
            .map(|preview| {
                let start = preview
                    .after
                    .map_or(0, |after| self.index(WindowCharId::Real(after)) + 1);
                let end = preview.char_range.map_or(start, |(_, last)| {
                    ids.iter()
                        .position(|id| *id == WindowCharId::Real(last))
                        .map_or(start, |index| index + 1)
                });
                (start, end.max(start), preview.text.as_str())
            })
            .collect();
        places.sort_by_key(|&(start, ..)| std::cmp::Reverse(start));
        for (start, end, text) in places {
            characters.splice(start..end, text.chars());
        }
        let text: String = characters
            .into_iter()
            .map(|value| if value == PARAGRAPH_BREAK { '¶' } else { value })
            .collect();
        text.trim_start_matches('¶').to_owned()
    }

    /// The ids it holds, in order.
    pub(crate) fn ids(&self) -> Vec<WindowCharId> {
        self.characters.iter().map(|&(id, _)| id).collect()
    }

    /// Whether every id it holds is real.
    pub(crate) fn all_real(&self) -> bool {
        self.ids().iter().all(|id| matches!(id, WindowCharId::Real(_)))
    }

    #[expect(clippy::expect_used, reason = "a window that holds no such character is the failure")]
    fn index(&self, id: WindowCharId) -> usize {
        self.characters
            .iter()
            .position(|&(held, _)| held == id)
            .expect("the window holds the character an event names")
    }

    fn place(&self, after: Option<WindowCharId>) -> usize {
        after.map_or(0, |after| self.index(after) + 1)
    }

    fn operate(&mut self, operation: &ShownTextOperation) {
        match operation {
            ShownTextOperation::Insert { after, chunk } => {
                let at = self.place(*after);
                let inserted: Vec<_> = chunk
                    .text
                    .chars()
                    .zip(0..)
                    .map(|(value, k)| (next(chunk.first, k), value))
                    .collect();
                self.characters.splice(at..at, inserted);
            }
            ShownTextOperation::ParagraphBreak { after, paragraph } => {
                let at = self.place(*after);
                self.characters
                    .insert(at, (WindowCharId::Real(*paragraph), PARAGRAPH_BREAK));
            }
            ShownTextOperation::Delete { char_ranges } => {
                for &(from, to) in char_ranges {
                    let (first, last) = (self.index(from), self.index(to));
                    assert!(first <= last, "a range runs forward in the window's text");
                    self.characters.drain(first..=last);
                }
            }
        }
    }
}

fn next(first: WindowCharId, k: u64) -> WindowCharId {
    match first {
        WindowCharId::Real(dot) => WindowCharId::Real(Dot {
            opening: dot.opening,
            counter: dot.counter + k,
        }),
        WindowCharId::Provisional(ProvisionalId { session, local }) => WindowCharId::Provisional(ProvisionalId {
            session,
            local: local + k,
        }),
    }
}
