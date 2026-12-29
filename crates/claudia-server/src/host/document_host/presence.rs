//! Presence between the device's own windows (D3107, D3120): where each window's caret and selection are, the words the
//! device's live session holds, the author's results that wait behind another device's claim, and the steps of other
//! authors that wait behind this device's claim (the design skeleton's §2.5). After each command the finishing step
//! works out what each window should be shown of the others and tells it what changed, as a whole (D3107), so that one
//! comparison covers every cause: a `look`, a `presence`, an edit, the idle time, a window that leaves.

use std::collections::{BTreeMap, BTreeSet};

use claudia_composes::TextAnchor;
use claudia_core::replication::{Branch, Dot, OpeningId, Pending, SessionChar};
use claudia_core::storage::Store;

use super::document::Document;
use super::{DocumentHost, HostOutput, ShownTextChange, WindowCharId};
use crate::host::{PresenceCaret, WindowEvent, WindowId};

/// Where a window is, as the device's windows are shown it: by dots only, since a provisional id never leaves the
/// window that typed it (D3120). A caret in a live session is shown once `named` gives its dot; until then the preview
/// places it (the design skeleton's §2.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowPlace {
    /// The window: one of the device's own, or one of another device.
    pub window: PlaceWindow,
    /// Its caret, as its last `look` told it; `None` when not known or not shown.
    pub caret: Option<TextAnchor>,
    /// Its selection, from one character to the other, as protocol 4's `presence` told it.
    pub selection: Option<(Dot, Dot)>,
}

/// Whose window a [`WindowPlace`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceWindow {
    /// Another window of the device, its author's.
    Own(WindowId),
    /// A window of another device, as its presence names it (D3162).
    OtherDevice(PeerWindow),
}

/// A window of another device, as its presence names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerWindow {
    /// The opening its presence is of.
    pub opening: OpeningId,
    /// Its number in that device.
    pub window: u64,
    /// The number this device names it by to its windows, as their connection ids name its own windows (D3178).
    pub id: u32,
    /// Its author's name; `None` when they gave none: "another device" (D3130).
    pub name: Option<String>,
}

/// A window of another device, as "Who is here" lists it: by the number this device names it by, and its author's name
/// and colour as its presence gives them (D3178).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PeerPerson {
    /// The number this device names the window by, as in [`PeerWindow::id`].
    pub id: u32,
    /// Its author's name, empty when they gave none.
    pub name: String,
    /// Its author's colour.
    pub colour: String,
}

/// Words someone else holds, as the device's windows are shown them (D3120): the held characters are `after` and every
/// character from there to the last of `stretch`, as for a preview (D3107).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldWords {
    /// Who holds them.
    pub holder: HeldBy,
    /// The character right before the session stretch; `None` when it starts the text.
    pub after: Option<Dot>,
    /// The first and the last character of the session stretch, deleted ones included; `None` when it has none.
    pub stretch: Option<(Dot, Dot)>,
}

/// Who holds [`HeldWords`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldBy {
    /// The device's live session, which another of its windows types in: "her in another window" to the others.
    OwnWindow {
        /// The lock session's number k, which names it to the windows (`~k`).
        session: u64,
        /// The window it belongs to.
        window: WindowId,
    },
    /// Another device's lock session (Taiga #1061).
    OtherDevice {
        /// Its claim, which names it to the windows, as its preview is named.
        claim: Dot,
        /// Its author's name, as their presence gives it; `None` when not known here: "another device" (D3130).
        name: Option<String>,
    },
}

/// What the document host keeps for presence: what each window told of where it is, what each window was last shown
/// of the others, which window each waiting result is to be told about, with the branch it waits on, and each step of
/// another author let through at this device's release that the windows were told of.
#[derive(Debug, Default)]
pub(super) struct Presences {
    told: BTreeMap<WindowId, ToldPlace>,
    shown: BTreeMap<WindowId, ShownPresence>,
    waiting: BTreeMap<Dot, (WindowId, Branch)>,
    others_told: BTreeSet<Dot>,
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
    /// The windows of other devices it lists in "Who is here" (D3178).
    pub(super) listed: Vec<PeerPerson>,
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
        let mut places = self.places();
        places.extend(self.peer_window_places());
        let held = self.held_words();
        let mut shown = presence_for(window, &places, &held);
        shown.listed = self.peer_people();
        self.presences.shown.insert(window, shown.clone());
        shown
    }

    /// The presence step of the finishing step (D3094): each window is told what changed in what it is shown of the
    /// others, who of other devices left and joined (D3178), its people and then its held words; each window whose
    /// result waited is told once it is let through, before the results `output` tells wait from now on are kept; and
    /// every window is told of each other author's step let through that had waited behind this device's claim.
    pub(super) fn tell_presence(&mut self, output: &mut HostOutput) {
        self.resolve_told();
        let mut places = self.places();
        places.extend(self.peer_window_places());
        let held = self.held_words();
        let listed = self.peer_people();
        for window in self.windows.clone() {
            let mut now = presence_for(window, &places, &held);
            now.listed.clone_from(&listed);
            let was = self.presences.shown.insert(window, now.clone()).unwrap_or_default();
            for person in was.listed.iter().filter(|person| !now.listed.contains(person)) {
                output.windows.push((window, WindowEvent::Left(person.clone())));
            }
            for person in now.listed.iter().filter(|person| !was.listed.contains(person)) {
                output.windows.push((window, WindowEvent::Joined(person.clone())));
            }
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
        let Document::Unlocked(signed_in) = &self.document else {
            return;
        };
        let sessions = &signed_in.sessions;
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

    /// Every stretch of words someone holds: the device's live session's, then other devices' on its branch.
    fn held_words(&self) -> Vec<HeldWords> {
        let own = self.signed_in();
        let own = own.and_then(|signed_in| signed_in.sessions.held_words());
        let mut held: Vec<HeldWords> = own.into_iter().collect();
        held.extend(self.peer_held_words());
        held
    }

    /// Every window's place that shows something, in the windows' order.
    fn places(&self) -> Vec<WindowPlace> {
        self.presences
            .told
            .iter()
            .map(|(&window, told)| WindowPlace {
                window: PlaceWindow::Own(window),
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

    /// Where each of the device's windows is, as other devices are shown it (D3162), every window attached, also one
    /// that shows no caret, as "Who is here" lists it (D3178): a caret in the live session, whose claim is
    /// `live_claim`, goes out as in that claim's preview, since a provisional id never leaves the device (D3120); a
    /// caret or selection that names a provisional id of a session that ended without naming it is left out.
    pub(super) fn own_peer_places(&self, live_claim: Option<Dot>) -> Vec<crate::host::PeerWindowPlace> {
        let untold = ToldPlace::default();
        let places = self.windows.iter().map(|&window| {
            let told = self.presences.told.get(&window).unwrap_or(&untold);
            let caret = match told.caret {
                Some(ToldCaret::Start) => Some(PresenceCaret::Start),
                Some(ToldCaret::After(WindowCharId::Real(dot))) => Some(PresenceCaret::After(dot)),
                Some(ToldCaret::After(WindowCharId::Provisional(_))) => {
                    live_claim.map(|claim| PresenceCaret::InPreview { claim })
                }
                None => None,
            };
            let selection = match told.selection {
                Some((WindowCharId::Real(first), WindowCharId::Real(last))) => Some((first, last)),
                _ => None,
            };
            (window.number(), caret, selection)
        });
        super::peer_places::to_peer_places(places)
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
            let Document::Unlocked(signed_in) = &mut self.document else {
                return;
            };
            let pending = signed_in.replica.branch(&branch).pending();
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
                let branch = self.branch().clone();
                self.presences.waiting.insert(*step, (*window, branch));
            }
        }
    }

    /// Tells every window, once, of each step of another author that waited behind this device's claim and is let
    /// through now, its claim released: once seen hidden, or come after the release (the design skeleton's §2.5: the
    /// winner of the race is told, protocol 4's `other_waited`). Every opening claims anew, so a claim of this
    /// opening is of this run. The author's name is the presence's, which this build does not have (Taiga #1061).
    fn tell_other_waited(&mut self, output: &mut HostOutput) {
        let branch = self.branch().clone();
        let Document::Unlocked(signed_in) = &mut self.document else {
            return;
        };
        let own = signed_in.replica.history().opening();
        for (step, pending) in signed_in.replica.branch(&branch).pending() {
            let waited_on_own = matches!(pending, Pending::After { claim, .. } if claim.opening == own);
            if step.opening == own || !waited_on_own || !self.presences.others_told.insert(step) {
                continue;
            }
            for &window in &self.windows {
                let told = WindowEvent::OtherWaited {
                    step,
                    author_name: None,
                };
                output.windows.push((window, told));
            }
        }
    }
}

/// What `window` should be shown of the others now: every other window's place, and the words the live session holds
/// unless it is `window`'s (D3120: a window draws no mark for its own lock).
fn presence_for(window: WindowId, places: &[WindowPlace], held: &[HeldWords]) -> ShownPresence {
    ShownPresence {
        people: places
            .iter()
            .filter(|place| place.window != PlaceWindow::Own(window))
            .cloned()
            .collect(),
        held: held
            .iter()
            .filter(|held| !matches!(held.holder, HeldBy::OwnWindow { window: own, .. } if own == window))
            .cloned()
            .collect(),
        listed: Vec::new(),
    }
}
