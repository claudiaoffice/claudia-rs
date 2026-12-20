//! The door of D3120 (D3103): a character a window names is a real id, or a provisional id `~k:n`, the n-th character typed in
//! this opening's k-th lock session. The document host resolves it before anything else: one of the live session, for
//! the window it belongs to, is its local number; one of an ended session of the window is the dot it became, until the
//! window names an id of a later session; any other is not found.

use std::collections::BTreeMap;

use claudia_core::replication::{Dot, SessionChar};

use crate::host::WindowId;

/// A character as a window names it: a real id, or a provisional id of a lock session of this opening (D3120).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowCharId {
    /// A character of the history, by its dot.
    Real(Dot),
    /// A character typed in a lock session, before the session ended.
    Provisional(ProvisionalId),
}

/// `["~k", n]` (D3120): the `local`-th character typed in this opening's `session`-th lock session, counted from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProvisionalId {
    /// Which session of this opening, k.
    pub session: u64,
    /// Which character of it, n: its local number.
    pub local: u64,
}

/// One entry of protocol 4's `named` (D3120): the `count` characters of a session from the local number `from` on
/// became the dots from `to` on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProvisionalName {
    /// The first local number.
    pub from: u64,
    /// The dot it became.
    pub to: Dot,
    /// How many consecutive local numbers became consecutive dots.
    pub count: u64,
}

/// What the document host keeps to resolve provisional ids: how many sessions this opening began, and the names of
/// each window's sessions that ended.
#[derive(Debug, Default)]
pub(super) struct ProvisionalIdDoor {
    /// k of the last session begun.
    begun: u64,
    /// For each window, its ended sessions, the oldest first.
    ended: BTreeMap<WindowId, Vec<EndedNames>>,
}

/// An ended session's number, and the dot each of its local numbers that survived became.
type EndedNames = (u64, Vec<(u64, Dot)>);

impl ProvisionalIdDoor {
    /// Counts a session begun: it is the live one, k.
    pub(super) fn began(&mut self) {
        self.begun += 1;
    }

    /// k of the last session begun: the live one's, while one is live.
    pub(super) fn live_session(&self) -> u64 {
        self.begun
    }

    /// `character` as the window of the live session names it.
    pub(super) fn name(&self, character: SessionChar) -> WindowCharId {
        match character {
            SessionChar::Dot(dot) => WindowCharId::Real(dot),
            SessionChar::Local(local) => WindowCharId::Provisional(ProvisionalId {
                session: self.begun,
                local,
            }),
        }
    }

    /// `id`, named by `window`, as the typing names it; `None` when it is not found. `typing` says whether the live
    /// session, if any, is the window's. It changes nothing: an edit refused forgets no names.
    pub(super) fn resolve(&self, window: WindowId, id: WindowCharId, typing: bool) -> Option<SessionChar> {
        let ProvisionalId { session, local } = match id {
            WindowCharId::Real(dot) => return Some(SessionChar::Dot(dot)),
            WindowCharId::Provisional(id) => id,
        };
        if typing && session == self.begun {
            return Some(SessionChar::Local(local));
        }
        self.ended
            .get(&window)?
            .iter()
            .find(|&&(number, _)| number == session)
            .and_then(|(_, names)| names.iter().find(|&&(number, _)| number == local))
            .map(|&(_, dot)| SessionChar::Dot(dot))
    }

    /// Takes in that `window` named `id` in a request taken in: the names of its sessions before `id`'s are forgotten
    /// (D3120: kept until the window names an id of a later session).
    pub(super) fn named(&mut self, window: WindowId, id: WindowCharId) {
        if let (WindowCharId::Provisional(ProvisionalId { session, .. }), Some(ended)) =
            (id, self.ended.get_mut(&window))
        {
            ended.retain(|&(number, _)| number >= session);
        }
    }

    /// Takes in that the live session of `window` ended with `names`: they resolve from now on. Returns them as
    /// protocol 4's `named` gives them, with the session's number.
    pub(super) fn ended(&mut self, window: WindowId, names: Vec<(u64, Dot)>) -> (u64, Vec<ProvisionalName>) {
        let as_runs = runs(&names);
        self.ended.entry(window).or_default().push((self.begun, names));
        (self.begun, as_runs)
    }

    /// Forgets `window`, which is gone.
    pub(super) fn forget(&mut self, window: WindowId) {
        self.ended.remove(&window);
    }
}

/// `names` as runs of consecutive local numbers that became consecutive dots of one opening.
fn runs(names: &[(u64, Dot)]) -> Vec<ProvisionalName> {
    let mut runs: Vec<ProvisionalName> = Vec::new();
    for &(local, dot) in names {
        if let Some(run) = runs.last_mut()
            && run.from + run.count == local
            && run.to.opening == dot.opening
            && run.to.counter + run.count == dot.counter
        {
            run.count += 1;
            continue;
        }
        runs.push(ProvisionalName {
            from: local,
            to: dot,
            count: 1,
        });
    }
    runs
}

#[cfg(test)]
mod tests;
