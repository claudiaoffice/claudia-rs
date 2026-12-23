//! Lock claims and releases (P2P design, decisions 22–25; D3032): what travels in the lock stream, beside the history.

use serde::{Deserialize, Serialize};

use super::{AuthorId, Dot, DotRange, OpeningId, Stamp, VersionVector};

/// One entry of the lock stream (D3032): a claim of a part of a document, or the release of a claim. Entries travel
/// between replicas as steps do, causally ordered, but they are not steps: they are never content, and a claim and
/// its release are pruned once they cannot matter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockEntry {
    /// Its id: a dot of the lock stream's own counter in its opening, 1, 2, 3, … without gaps. The counters of steps are
    /// not used, so that they stay without gaps too (D3024).
    pub id: Dot,
    /// Who claims or releases: the lock's claimant, or an owner ending a lock whose device is gone (M9).
    pub author: AuthorId,
    /// When it was made on its author's device, in whole seconds of UTC since 1970: for people, and for the author's
    /// own program to find a claim too old to block (never for order).
    pub time: u64,
    /// The heads of the branch it was made on, which it follows: the branch a claim covers is derived from them, and a
    /// release follows the result of its lock session.
    pub parents: Vec<Dot>,
    /// Its Lamport timestamp, on the same clock as steps: greater than that of every step and entry its author had
    /// seen. Two claims at once are decided by it (P2P design, decision 24); a pending step counts as made after its
    /// release's (decision 25).
    pub lamport: u64,
    /// A claim or a release.
    pub kind: LockKind,
}

/// What a [`LockEntry`] does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LockKind {
    /// Claims the ids of these ranges: characters, rows, objects, styles, whatever the domain holds (P2P design,
    /// decision 23). The kernel takes ids; which ones, such as n words on each side of a cursor, is the domain's.
    Claim {
        /// The ids held.
        holds: Vec<DotRange>,
    },
    /// Ends the claim named.
    Release {
        /// The claim it ends.
        claim: Dot,
    },
}

impl LockEntry {
    /// Where it stands among claims (P2P design, decision 24): by Lamport timestamp, then by opening.
    #[must_use]
    pub fn stamp(&self) -> Stamp {
        Stamp {
            lamport: self.lamport,
            opening: self.id.opening,
        }
    }

    /// Whether it is a claim.
    pub(crate) fn is_claim(&self) -> bool {
        matches!(self.kind, LockKind::Claim { .. })
    }

    /// The ids it holds, if it is a claim; none for a release.
    #[must_use]
    pub fn holds(&self) -> &[DotRange] {
        match &self.kind {
            LockKind::Claim { holds } => holds,
            LockKind::Release { .. } => &[],
        }
    }

    /// The claimant it names: its author in its opening.
    #[must_use]
    pub fn claimant(&self) -> (AuthorId, OpeningId) {
        (self.author, self.id.opening)
    }
}

/// How long lock sessions last (D3028): parameters of the kernel, which the host reads from its settings. The kernel
/// keeps no clock; times are passed in, in whole seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockTimes {
    /// After how long without a keystroke a session ends and its lock is released.
    pub idle: u64,
    /// How long a session lasts at most before its lock is handed over to a new session. A claim older than this,
    /// whose release has not come, stops blocking its author's colleagues: its device is gone (P2P design, decision
    /// 25.4). Steps made then are still pending on every replica until a release comes.
    pub longest: u64,
    /// After how long without a keystroke an undo unit of a session ends, if no word ended it before (agreed on Taiga
    /// #1012).
    pub pause: u64,
}

impl Default for LockTimes {
    /// Two seconds idle, so that a person soon sees what they typed in the history (D3118), two minutes at most, and
    /// undo units two seconds apart (times are whole seconds, so a pause of one would cut a word at every tick of the
    /// clock): a first guess, to be set by experiment (D3028).
    fn default() -> Self {
        Self {
            idle: 2,
            longest: 120,
            pause: 2,
        }
    }
}

/// What one member device acknowledged it has (D3032): how far it has the steps and the lock entries of each device.
/// A device makes its own with [`Replica::acknowledged`](super::Replica::acknowledged) and sends it to the others;
/// both vectors are taken at once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Acknowledged {
    /// How far it has the steps.
    pub steps: VersionVector,
    /// How far it has the lock entries, pruned ones included.
    pub locks: VersionVector,
}
