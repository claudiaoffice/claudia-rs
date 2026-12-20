//! Presence between the device's own windows (D3107, D3120): where each window's caret and selection are, the words
//! the device's live session holds, the author's results that wait behind another device's claim, and the steps of other
//! authors that wait behind this device's claim (the design skeleton's §2.5). After each
//! command the finishing step works out what each window should be shown of the others and tells it what changed, as
//! a whole (D3107), so that one comparison covers every cause: a `look`, a `presence`, an edit, the idle time, a
//! window that leaves.

use std::collections::{BTreeMap, BTreeSet};

use claudia_composes::TextAnchor;
use claudia_core::replication::{Branch, Dot, Pending, SessionChar};
use claudia_core::storage::Store;

use super::{DocumentHost, HostOutput, ShownTextChange, WindowCharId};
use crate::host::{WindowEvent, WindowId};

/// Where one of the device's windows is, as its other windows are shown it: by dots only, since a provisional id
/// never leaves the window that typed it (D3120). A caret in the live session is shown once `named` gives its dot;
/// until then the preview places it (the design skeleton's §2.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPlace {
    /// The window.
    pub window: WindowId,
    /// Its caret, as its last `look` told it; `None` when not known or not shown.
    pub caret: Option<TextAnchor>,
    /// Its selection, from one character to the other, as protocol 4's `presence` told it.
    pub selection: Option<(Dot, Dot)>,
}

/// The words the device's live session holds, as its other windows are shown them (D3120): the held characters are
/// `after` and every character from there to the last of `stretch`, as for a preview (D3107).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldWords {
    /// The lock session's number k, which names it to the windows (`~k`).
    pub session: u64,
    /// The window it belongs to: "her in another window" to the others.
    pub window: WindowId,
    /// The character right before the session stretch; `None` when it starts the text.
    pub after: Option<Dot>,
    /// The first and the last character of the session stretch, deleted ones included; `None` when it has none.
    pub stretch: Option<(Dot, Dot)>,
}

/// What the document host keeps for presence: what each window told of where it is, what each window was last shown
/// of the others, which window each waiting result is to be told about, with the branch it waits on, and each step of
/// another author that waits behind this device's claim, with the branch it waits on.
#[derive(Debug, Default)]
pub(super) struct Presences {
    told: BTreeMap<WindowId, ToldPlace>,
    shown: BTreeMap<WindowId, ShownPresence>,
    waiting: BTreeMap<Dot, (WindowId, Branch)>,
    others_waiting: BTreeMap<Dot, Branch>,
}

/// Where a window told it is, by the ids it named: provisional ones become dots once `named` gave them (D3120), so
/// that a selection does not go stale.
#[derive(Debug, Default, Clone, Copy)]
struct ToldPlace {
    caret: Option<ToldCaret>,
    selection: Option<(WindowCharId, WindowCharId)>,
}

/// A caret as a window's `look` told it.
#[derive(Debug, Clone, Copy)]
enum ToldCaret {
    /// At the head of the text.
    Start,
    /// Right after the character the window named.
    After(WindowCharId),
}

/// What a window is shown of the others.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct ShownPresence {
    /// The other windows' places.
    pub(super) people: Vec<WindowPlace>,
    /// The words the device's other window holds.
    pub(super) held: Vec<HeldWords>,
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Keeps `selection` as `window`'s, or forgets it for `None`, as protocol 4's `presence` tells it; the other
    /// windows are shown it. A window not attached is passed over.
    pub fn select(
        &mut self,
        window: WindowId,
        selection: Option<(WindowCharId, WindowCharId)>,
        now: super::HostNow,
    ) -> HostOutput {
        if self.windows.contains(&window) {
            self.presences.told.entry(window).or_default().selection = selection;
        }
        self.finish(HostOutput::default(), now, ShownTextChange::OnlyByWhatIsMade)
    }

    /// `window`'s selection, as it last told it, each provisional id that `named` gave a dot named by its dot.
    #[must_use]
    pub fn selection(&self, window: WindowId) -> Option<(WindowCharId, WindowCharId)> {
        self.presences.told.get(&window)?.selection
    }

    /// Keeps `at` as `window`'s caret, as its `look` told it.
    pub(super) fn told_caret(&mut self, window: WindowId, at: Option<WindowCharId>) {
        if self.windows.contains(&window) {
            self.presences.told.entry(window).or_default().caret = Some(at.map_or(ToldCaret::Start, ToldCaret::After));
        }
    }

    /// Forgets every window, which the document host lets go as it closes: none is told anything more.
    pub(super) fn forget_windows(&mut self) {
        for window in std::mem::take(&mut self.windows) {
            self.forget_presence(window);
        }
    }

    /// Forgets where `window` is, and what it was shown: it has left.
    pub(super) fn forget_presence(&mut self, window: WindowId) {
        self.presences.told.remove(&window);
        self.presences.shown.remove(&window);
        // Its waiting results are told to nobody once let through.
        self.presences.waiting.retain(|_, (waiting, _)| *waiting != window);
    }

    /// What `window`, attaching now, is shown of the others, which it holds from now on.
    pub(super) fn presence_to_new(&mut self, window: WindowId) -> ShownPresence {
        let shown = presence_for(window, &self.places(), self.sessions.held_words());
        self.presences.shown.insert(window, shown.clone());
        shown
    }

    /// The presence step of the finishing step (D3094): each window is told what changed in what it is shown of the
    /// others, its people and then its held words; each window whose result waited is told once it is let through,
    /// before the results `output` tells wait from now on are kept; and every window is told of each other author's
    /// step let through that had waited behind this device's claim.
    pub(super) fn tell_presence(&mut self, output: &mut HostOutput) {
        self.resolve_told();
        let places = self.places();
        let held = self.sessions.held_words();
        for window in self.windows.clone() {
            let now = presence_for(window, &places, held);
            let was = self.presences.shown.insert(window, now.clone()).unwrap_or_default();
            if now.people != was.people {
                output.windows.push((window, WindowEvent::People(now.people)));
            }
            if now.held != was.held {
                output.windows.push((window, WindowEvent::Held(now.held)));
            }
        }
        self.tell_released(output);
        self.tell_other_waited(output);
    }

    /// Each provisional id a window told of where it is, as the sessions resolve it now: a dot once `named` gave it,
    /// kept while it is of the window's live session, and forgotten when it names nothing here.
    fn resolve_told(&mut self) {
        let sessions = &self.sessions;
        for (&window, told) in &mut self.presences.told {
            let resolve = |id: WindowCharId| match sessions.resolve(window, id)? {
                SessionChar::Dot(dot) => Some(WindowCharId::Real(dot)),
                SessionChar::Local(_) => Some(id),
            };
            if let Some(ToldCaret::After(at)) = told.caret {
                told.caret = resolve(at).map(ToldCaret::After);
            }
            if let Some((first, last)) = told.selection {
                told.selection = resolve(first).zip(resolve(last));
            }
        }
    }

    /// Every window's place that shows something, in the windows' order.
    fn places(&self) -> Vec<WindowPlace> {
        self.presences
            .told
            .iter()
            .map(|(&window, told)| WindowPlace {
                window,
                caret: match told.caret {
                    Some(ToldCaret::Start) => Some(TextAnchor::Start),
                    Some(ToldCaret::After(WindowCharId::Real(dot))) => Some(TextAnchor::After(dot)),
                    Some(ToldCaret::After(WindowCharId::Provisional(_))) | None => None,
                },
                selection: match told.selection {
                    Some((WindowCharId::Real(first), WindowCharId::Real(last))) => Some((first, last)),
                    _ => None,
                },
            })
            .filter(|place| place.caret.is_some() || place.selection.is_some())
            .collect()
    }

    /// Tells each window whose result waited, and is no longer pending on the branch it waited on, that it was let
    /// through (protocol 4's `released`); then keeps each result `output` tells a window waits (D3012), on the branch
    /// the device types on, so that going apart lets nothing through on main.
    fn tell_released(&mut self, output: &mut HostOutput) {
        let branches: BTreeSet<Branch> = self
            .presences
            .waiting
            .values()
            .map(|(_, branch)| branch.clone())
            .collect();
        let mut hidden = BTreeSet::new();
        for branch in branches {
            let pending = self.replica.branch(&branch).pending();
            // Once its claim is released, a result counts as made after the release (`Pending::After`): let through.
            hidden.extend(
                pending
                    .into_iter()
                    .filter(|(_, pending)| matches!(pending, Pending::Hidden { .. }))
                    .map(|(step, _)| (step, branch.clone())),
            );
        }
        let released: Vec<(Dot, WindowId)> = self
            .presences
            .waiting
            .iter()
            .filter(|&(&step, (_, branch))| !hidden.contains(&(step, branch.clone())))
            .map(|(&step, &(window, _))| (step, window))
            .collect();
        for (step, window) in released {
            self.presences.waiting.remove(&step);
            output.windows.push((window, WindowEvent::Released { step }));
        }
        for (window, event) in &output.windows {
            if let WindowEvent::Waiting { step } = event {
                let branch = self.sessions.branch().clone();
                self.presences.waiting.insert(*step, (*window, branch));
            }
        }
    }

    /// Tells every window of each step of another author that waited behind this device's claim and is let through
    /// now, its claim released (the design skeleton's §2.5: the winner of the race is told, protocol 4's
    /// `other_waited`); then keeps each such step that waits now, on the branch the device types on. The author's
    /// name is the presence's, which this build does not have (Taiga #1061).
    fn tell_other_waited(&mut self, output: &mut HostOutput) {
        let own = self.replica.history().opening();
        let let_through: Vec<Dot> = self
            .presences
            .others_waiting
            .iter()
            .filter(|&(step, branch)| !self.replica.branch(branch).pending().get(step).is_some_and(is_hidden))
            .map(|(&step, _)| step)
            .collect();
        for step in let_through {
            self.presences.others_waiting.remove(&step);
            for &window in &self.windows {
                let told = WindowEvent::OtherWaited {
                    step,
                    author_name: None,
                };
                output.windows.push((window, told));
            }
        }
        let branch = self.sessions.branch().clone();
        for (step, pending) in self.replica.branch(&branch).pending() {
            if step.opening != own && matches!(pending, Pending::Hidden { claim } if claim.opening == own) {
                self.presences.others_waiting.insert(step, branch.clone());
            }
        }
    }
}

/// Whether a pending step is hidden still, its claim not released.
fn is_hidden(pending: &Pending) -> bool {
    matches!(pending, Pending::Hidden { .. })
}

/// What `window` should be shown of the others now: every other window's place, and the words the live session holds
/// unless it is `window`'s (D3120: a window draws no mark for its own lock).
fn presence_for(window: WindowId, places: &[WindowPlace], held: Option<HeldWords>) -> ShownPresence {
    ShownPresence {
        people: places.iter().filter(|place| place.window != window).cloned().collect(),
        held: held.into_iter().filter(|held| held.window != window).collect(),
    }
}
