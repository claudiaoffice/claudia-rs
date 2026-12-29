//! Ana's device as its program runs it: her replica over a store that fails when told to, the openings not closed
//! cleanly, her live lock session, and every lock entry the replica handed out to be sent. Ben's device takes in
//! whatever hers handed out.
#![expect(
    clippy::expect_used,
    reason = "helpers of the tests, where a store in memory that fails or a replica that does not open is the failure \
              wanted"
)]

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, LockEntry, LockKind, OpeningId, Replica, Session,
};
use claudia_core::storage::Store;

use super::document;
use super::flaky::{Flaky, flaky, text, typing};

/// Ana, the author on her device.
const HER: AuthorId = AuthorId(1);
/// Ben's opening.
const BEN: OpeningId = OpeningId::from_random(0xbe11);

/// The `n`-th opening of Ana's replica: each opening has an id of its own (D3074).
fn opening(n: u64) -> OpeningId {
    OpeningId::from_random((0xa11a_0000 + n).into())
}

/// Ana's device.
pub(crate) struct Device {
    replica: Replica<Flaky>,
    /// The openings not closed cleanly, which the program keeps beside the store (D3074), this one left out.
    crashed: Vec<OpeningId>,
    session: Option<Session>,
    /// Every lock entry the replica handed out to be sent, by id: what it returned, and what it shows to be read.
    handed_out: BTreeMap<Dot, LockEntry>,
    openings: u64,
    time: u64,
}

impl Device {
    pub(crate) fn new() -> Self {
        Self {
            replica: flaky(opening(0)),
            crashed: Vec::new(),
            session: None,
            handed_out: BTreeMap::new(),
            openings: 0,
            time: 0,
        }
    }

    pub(crate) fn store(&self) -> &Flaky {
        self.replica.store()
    }

    /// Makes her store fail after `writes` more and at every write after, keeping the write that fails if `lands`.
    pub(crate) fn fail(&self, writes: u32, lands: bool) {
        self.store().fail_after(writes);
        self.store().lands.set(lands);
    }

    pub(crate) fn lock_entries(&self) -> Vec<LockEntry> {
        self.replica.lock_entries().into_iter().cloned().collect()
    }

    /// The next second on her clock.
    fn tick(&mut self) -> u64 {
        self.time += 1;
        self.time
    }

    /// The ids of the visible characters `stretch` of main's text, those there are.
    fn characters(&self, stretch: std::ops::Range<usize>) -> Vec<Dot> {
        let Some(text) = self.replica.content().text(&text()) else {
            return Vec::new();
        };
        stretch.filter_map(|position| text.id_at(position)).collect()
    }

    /// Types `typed` on main, `at` visible characters into the text, as a step of its own.
    pub(crate) fn type_text(&mut self, at: usize, typed: &str) {
        let after = at
            .checked_sub(1)
            .and_then(|before| self.characters(before..at).first().copied());
        let time = self.tick();
        let _refused_or_failed = self.replica.make(HER, time, typing(after, typed), &AllowAll);
        self.hand_out(Vec::new());
    }

    /// Begins a lock session on `branch` over the visible characters `stretch`, unless one is live.
    pub(crate) fn begin(&mut self, branch: &Branch, stretch: std::ops::Range<usize>) {
        if self.session.is_none() {
            let time = self.tick();
            let cursor = stretch.end;
            self.session = self
                .replica
                .begin_session(HER, time, branch, text(), stretch, cursor)
                .ok();
        }
        self.hand_out(Vec::new());
    }

    /// Begins a lock session that claims nothing on the offline branch from main's heads, as the program does once the
    /// device counts itself apart (D3120), unless one is live.
    pub(crate) fn begin_apart(&mut self) {
        if self.session.is_none() {
            let offline = Branch::From(self.replica.main().heads().clone());
            let time = self.tick();
            self.session = self
                .replica
                .begin_unclaimed_session(HER, time, &offline, text(), 0..1, 1)
                .ok();
        }
        self.hand_out(Vec::new());
    }

    /// The device goes apart (D3120): the live session, if any, is saved onto the offline branch with its claim, then
    /// ended there, its claim released on main.
    pub(crate) fn go_apart(&mut self) {
        let offline = Branch::From(self.replica.main().heads().clone());
        if let Some(session) = &mut self.session {
            let _failed = self.replica.move_session(session, offline);
        }
        self.end();
    }

    /// Types `typed` in the live session, if any, and saves it.
    pub(crate) fn key(&mut self, typed: &str) {
        let time = self.tick();
        if let Some(session) = &mut self.session {
            session.type_text(typed, time);
            let _failed = self.replica.save_session(session);
        }
        self.hand_out(Vec::new());
    }

    /// Ends the live session, if any; it stays live when the store fails.
    pub(crate) fn end(&mut self) {
        let time = self.tick();
        if let Some(mut session) = self.session.take()
            && self.replica.end_session(&mut session, time, &AllowAll).is_err()
        {
            self.session = Some(session);
        }
        self.hand_out(Vec::new());
    }

    /// Hands the live session over at the longest time (D3120, D3076): makes its result, keeping its claim; begins the
    /// new session on the visible characters `stretch` of main, claiming them; then releases the old claim. When the new
    /// session cannot begin, the old one ends as usual, its result made once. Returns the new claim, if it was made.
    ///
    /// These are the kernel calls of `TextTyping::hand_session_over` in `claudia-composes`
    /// (`src/typing/session_hand_over.rs`), in its order; the kernel's tests cannot call it, as `claudia-composes`
    /// depends on the kernel. A change to either changes both.
    pub(crate) fn hand_session_over(&mut self, stretch: std::ops::Range<usize>) -> Option<Dot> {
        let mut old = self.session.take()?;
        let time = self.tick();
        let made = self.replica.make_result_keeping_claim(&mut old, time, &AllowAll);
        if !matches!(made, Ok(Some(_))) {
            self.session = Some(old);
            self.hand_out(Vec::new());
            return None;
        }
        let cursor = stretch.end;
        let Ok(new) = self
            .replica
            .begin_session(HER, time, &Branch::Main, text(), stretch, cursor)
        else {
            self.session = Some(old);
            self.end();
            return None;
        };
        let claim = new.claim();
        self.session = Some(new);
        if let Some(old) = old.claim() {
            let _failed = self.replica.release(HER, time, old);
        }
        self.hand_out(Vec::new());
        claim
    }

    /// Claims the visible characters `stretch` of main. Returns the claim, if it was made.
    pub(crate) fn claim(&mut self, stretch: std::ops::Range<usize>) -> Option<Dot> {
        let holds = self.characters(stretch).into_iter().map(DotRange::of).collect();
        let time = self.tick();
        let made = self.replica.claim(HER, time, &Branch::Main, holds).ok().cloned();
        let id = made.as_ref().map(|claim| claim.id);
        self.hand_out(made.into_iter().collect());
        id
    }

    /// Releases `claim`.
    pub(crate) fn release(&mut self, claim: Dot) {
        let time = self.tick();
        let made = self.replica.release(HER, time, claim).ok().cloned();
        self.hand_out(made.into_iter().collect());
    }

    /// Releases the first claim that holds on main, if any.
    pub(crate) fn release_first(&mut self) {
        if let Some(claim) = self.replica.claims(&Branch::Main).first().map(|claim| claim.id) {
            self.release(claim);
        }
    }

    /// The device crashes: the next opening opens the store, with the store failing after `failing` writes if given,
    /// and recovers the openings not closed cleanly. Returns whether it recovered; if not, they stay on the list.
    pub(crate) fn crash(&mut self, failing: Option<u32>) -> bool {
        self.crashed.push(self.replica.history().opening());
        self.open_next();
        if let Some(failing) = failing {
            self.store().fail_after(failing);
        }
        let time = self.tick();
        // Releases made before a failure are not returned; they are among the replica's lock entries (D3074).
        let Ok(recovered) = self.replica.recover(&self.crashed, time, &AllowAll) else {
            self.hand_out(Vec::new());
            return false;
        };
        self.crashed.clear();
        self.hand_out(recovered.releases);
        true
    }

    /// The program takes this opening off the list as closed cleanly, though it may not have been: the next opening
    /// opens the store and recovers only the openings left on the list.
    pub(crate) fn close_as_if_cleanly(&mut self) {
        self.open_next();
        let time = self.tick();
        let recovered = self
            .replica
            .recover(&self.crashed, time, &AllowAll)
            .expect("the store works");
        self.crashed.clear();
        self.hand_out(recovered.releases);
    }

    /// Opens the store again as the next opening, with nothing of the last one's live session kept.
    fn open_next(&mut self) {
        self.openings += 1;
        let store = Flaky {
            inner: self.store().inner.clone(),
            ..Flaky::default()
        };
        self.replica = Replica::open(opening(self.openings), store, &AllowAll).expect("her store opens");
        self.session = None;
    }

    /// How many claims hold on main.
    pub(crate) fn claims_holding(&self) -> usize {
        self.replica.claims(&Branch::Main).len()
    }

    /// Main's text.
    pub(crate) fn text(&self) -> String {
        self.replica
            .content()
            .text(&text())
            .map_or_default(claudia_core::replication::Sequence::text)
    }

    /// The device crashes, and the next opening recovers with a store that works.
    pub(crate) fn crash_and_recover(&mut self) {
        assert!(self.crash(None), "recovering with a store that works succeeds");
    }

    /// Takes `returned`, the lock entries a call returned, and every entry the replica shows, as handed out to be
    /// sent, each checked to be in the store already (D3050).
    fn hand_out(&mut self, returned: Vec<LockEntry>) {
        let shown = self
            .replica
            .lock_entries()
            .into_iter()
            .chain(self.replica.claims(&Branch::Main));
        let handed: Vec<LockEntry> = returned.into_iter().chain(shown.cloned()).collect();
        let kept = self.kept();
        for entry in handed {
            assert!(
                kept.contains(&entry.id),
                "{entry:?} was handed out before it was stored"
            );
            self.handed_out.insert(entry.id, entry);
        }
    }

    /// The ids of the lock entries her store keeps.
    fn kept(&self) -> BTreeSet<Dot> {
        let Ok(kept) = self.store().inner.locks();
        kept.into_iter().map(|sealed| sealed.id).collect()
    }

    /// Every lock entry handed out in any opening is in the store of the last.
    pub(crate) fn assert_everything_handed_out_is_kept(&self) {
        let kept = self.kept();
        let lost: Vec<_> = self.handed_out.keys().filter(|id| !kept.contains(id)).collect();
        assert!(lost.is_empty(), "handed out, but not in her store: {lost:?}");
    }

    pub(crate) fn assert_every_claim_released(&self) {
        assert_every_claim_released(&self.replica.lock_entries());
    }
}

/// Ben's device, which takes in whatever Ana's handed out.
pub(crate) struct Peer {
    replica: Replica,
}

impl Peer {
    pub(crate) fn new() -> Self {
        Self {
            replica: document::replica(BEN),
        }
    }

    /// Takes in every step of Ana's history and every lock entry her device handed out, in any of its openings.
    pub(crate) fn take(&mut self, ana: &Device) {
        for step in ana.replica.history().steps() {
            self.replica
                .receive(step.clone(), &AllowAll)
                .expect("a store in memory never fails");
        }
        for entry in ana.handed_out.values() {
            self.replica
                .receive_lock(entry.clone(), &AllowAll)
                .expect("a store in memory never fails");
        }
        assert_eq!(
            self.replica.locks_buffered(),
            0,
            "every entry handed out follows what was handed out"
        );
    }

    pub(crate) fn assert_every_claim_released(&self) {
        assert_every_claim_released(&self.replica.lock_entries());
    }
}

/// Every claim in `entries` has a release in them.
fn assert_every_claim_released(entries: &[&LockEntry]) {
    let released: BTreeSet<Dot> = entries
        .iter()
        .filter_map(|entry| match entry.kind {
            LockKind::Release { claim } => Some(claim),
            LockKind::Claim { .. } => None,
        })
        .collect();
    let held: Vec<Dot> = entries
        .iter()
        .filter(|entry| matches!(entry.kind, LockKind::Claim { .. }) && !released.contains(&entry.id))
        .map(|entry| entry.id)
        .collect();
    assert!(held.is_empty(), "claims no opening released: {held:?}");
}
