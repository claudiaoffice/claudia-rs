//! Lock entries and acknowledgements between devices, in the document host's core (Taiga #1060, D3162, D3167).

use claudia_core::replication::{AllowAll, AuthorId, Branch, DotRange, OpeningId, Primitives, Replica};
use claudia_core::storage::{MemoryStore, SealedStep};

use super::*;
use crate::program::{DocumentFolder, Settings};

const NOW: HostNow = HostNow { wall_seconds: 100 };

/// A folder of its own for one test, deleted when the test ends.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir()
            .join("claudia-server-tests")
            .join(format!("{}-lock-sync-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    /// A document host that took in `steps` from no connection, with `connections` attached and subscribed.
    fn host(&self, steps: &[SealedStep], connections: usize) -> (DocumentHost<MemoryStore>, Vec<ConnectionKey>) {
        let folder = DocumentFolder::open(&self.0, self.0.join("Letter.claudia")).unwrap();
        let mut host =
            crate::signed_in::open_host("Ana", folder, &Settings::default(), NOW, |_| Ok(MemoryStore::default()))
                .unwrap()
                .0;
        for step in steps {
            host.receive(None, step, NOW).unwrap();
        }
        let keys = (0..connections)
            .map(|_| {
                let (key, have, _) = host.attach_connection(crate::host::ToPeer::SOME, HostNow { wall_seconds: 0 });
                host.catch_up(key, &have, 0).unwrap();
                key
            })
            .collect();
        (host, keys)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Another device's replica with its creating step, the steps sealed, its claim on the creating step and the claim's
/// release, both sealed.
struct Peer {
    steps: Vec<SealedStep>,
    claim: SealedLock,
    release: SealedLock,
}

fn peer() -> Peer {
    let mut other = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    let creating = other
        .create(author, 0, Primitives::default(), &AllowAll)
        .unwrap()
        .clone();
    let claim = other
        .claim(author, 0, &Branch::Main, vec![DotRange::of(creating.id)])
        .unwrap()
        .clone();
    let release = other.release(author, 0, claim.id).unwrap().clone();
    Peer {
        steps: vec![SealedStep::seal(&creating)],
        claim: SealedLock::seal(&claim),
        release: SealedLock::seal(&release),
    }
}

fn entries(locks: &[&SealedLock]) -> LockEntries {
    LockEntries {
        entries: locks.iter().map(|&lock| lock.clone()).collect(),
        floor: None,
    }
}

fn locks_to(output: &[(ConnectionKey, ConnectionEvent)], key: ConnectionKey) -> Vec<Dot> {
    output
        .iter()
        .filter(|(to, _)| *to == key)
        .flat_map(|(_, event)| match event {
            ConnectionEvent::Locks(locks) => locks.entries.iter().map(|entry| entry.id).collect(),
            _ => Vec::new(),
        })
        .collect()
}

fn acknowledgements_to(output: &[(ConnectionKey, ConnectionEvent)], key: ConnectionKey) -> Vec<Acknowledgement> {
    output
        .iter()
        .filter(|(to, _)| *to == key)
        .filter_map(|(_, event)| match event {
            ConnectionEvent::Acknowledgement(acknowledgement) => Some(acknowledgement.clone()),
            _ => None,
        })
        .collect()
}

/// Must not break: #1060. The key risk of syncing locks: a claim made on one device holds on the other, and passes on
/// to every other device, so that every replica decides alike.
#[test]
fn must_not_break_a_claim_from_another_device_holds_here_and_passes_on_to_the_others() {
    let scratch = Scratch::new("holds");
    let peer = peer();
    let (mut host, keys) = scratch.host(&peer.steps, 2);
    let output = host
        .receive_locks(Some(keys[0]), &entries(&[&peer.claim]), NOW)
        .unwrap();
    assert_eq!(host.replica().unwrap().claims(&Branch::Main).len(), 1, "it holds here");
    assert_eq!(locks_to(&output.connections, keys[1]), [peer.claim.id], "passed on");
    assert_eq!(locks_to(&output.connections, keys[0]), [], "not back");
    assert!(host.have().locks.contains(peer.claim.id));
    let again = host
        .receive_locks(Some(keys[1]), &entries(&[&peer.claim]), NOW)
        .unwrap();
    assert_eq!(again.connections, [], "delivered once, passed on once");
}

/// An entry that comes before the steps it follows waits, and goes on once they come.
#[test]
fn an_entry_goes_on_at_once_and_is_delivered_with_its_step() {
    let scratch = Scratch::new("waits");
    let peer = peer();
    let (mut host, keys) = scratch.host(&[], 2);
    let output = host
        .receive_locks(Some(keys[0]), &entries(&[&peer.claim]), NOW)
        .unwrap();
    assert_eq!(locks_to(&output.connections, keys[1]), [peer.claim.id]);
    assert_eq!(locks_to(&output.connections, keys[0]), []);
    assert!(host.have().locks.contains(peer.claim.id), "kept");
    assert_eq!(host.replica().unwrap().lock_entries().len(), 0, "not delivered");
    let step = host.receive(Some(keys[0]), &peer.steps[0], NOW).unwrap();
    assert_eq!(
        host.replica().unwrap().lock_entries().len(),
        1,
        "delivered with its step"
    );
    for key in &keys {
        assert_eq!(locks_to(&step.connections, *key), [], "passed on once");
    }
    let release = host
        .receive_locks(Some(keys[0]), &entries(&[&peer.release]), NOW)
        .unwrap();
    assert_eq!(locks_to(&release.connections, keys[1]), [peer.release.id]);
    assert_eq!(locks_to(&release.connections, keys[0]), []);
}

#[test]
fn bytes_that_are_no_lock_entry_are_refused_and_nothing_is_taken_in() {
    let scratch = Scratch::new("malformed");
    let peer = peer();
    let (mut host, keys) = scratch.host(&peer.steps, 1);
    let broken = SealedLock {
        id: peer.release.id,
        bytes: vec![1, 2, 3],
    };
    assert_eq!(
        host.receive_locks(Some(keys[0]), &entries(&[&peer.claim, &broken]), NOW),
        Err(StepRefusal::Malformed)
    );
    assert_eq!(host.replica().unwrap().lock_entries().len(), 0);
}

/// Catch-up sends the lock entries the other lacks, in the order kept, and every acknowledgement known (D3162).
#[test]
fn catch_up_sends_the_lock_entries_the_other_lacks_and_the_acknowledgements_known() {
    let scratch = Scratch::new("catch-up");
    let peer = peer();
    let (mut host, keys) = scratch.host(&peer.steps, 1);
    host.receive_locks(Some(keys[0]), &entries(&[&peer.claim, &peer.release]), NOW)
        .unwrap();
    let mut theirs = host.have();
    theirs.locks = claudia_core::replication::VersionVector::default();
    let (parts, acknowledgements) = host.lock_catch_up(&theirs).unwrap();
    assert_eq!(
        parts,
        [LockEntries {
            entries: vec![peer.claim.clone(), peer.release.clone()],
            floor: None
        }],
        "nothing is pruned, so no floor"
    );
    assert_eq!(acknowledgements.len(), 1, "its own, sent for the release");
    let (none, _) = host.lock_catch_up(&host.have()).unwrap();
    assert_eq!(none, []);
}

/// Its own after a release goes to every connection, the one that brought it too; the next waits five seconds and
/// goes out at the tick then (D3162).
#[test]
fn a_release_taken_in_makes_its_own_acknowledgement_go_out_at_most_every_five_seconds() {
    let scratch = Scratch::new("own");
    let peer = peer();
    let (mut host, keys) = scratch.host(&peer.steps, 2);
    host.receive_locks(Some(keys[0]), &entries(&[&peer.claim]), NOW)
        .unwrap();
    let output = host
        .receive_locks(Some(keys[0]), &entries(&[&peer.release]), NOW)
        .unwrap();
    let own = acknowledgements_to(&output.connections, keys[0]);
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].replica, host.folder.replica());
    assert!(own[0].locks.contains(peer.release.id));
    assert_eq!(acknowledgements_to(&output.connections, keys[1]), own);
    assert_eq!(host.deadline(), None, "nothing due");
    let soon = HostNow { wall_seconds: 102 };
    let caught_up = host.caught_up_received(keys[1], soon);
    assert_eq!(
        acknowledgements_to(&caught_up.connections, keys[1]).len(),
        1,
        "after taking in a catch-up, always"
    );
    let second = peer_release_of_another_claim(&mut host, keys[0], soon);
    assert_eq!(second, [], "within five seconds of the last");
    assert_eq!(host.deadline(), Some(HostNow { wall_seconds: 107 }));
    let later = host.tick(HostNow { wall_seconds: 107 });
    assert_eq!(acknowledgements_to(&later.connections, keys[0]).len(), 1);
    assert_eq!(host.deadline(), None);
}

/// Takes in from `from` at `now` a claim and its release by a third device, and returns the acknowledgements that
/// went to `from`.
fn peer_release_of_another_claim(
    host: &mut DocumentHost<MemoryStore>,
    from: ConnectionKey,
    now: HostNow,
) -> Vec<Acknowledgement> {
    let mut third = Replica::new(OpeningId::from_random(79));
    for entry in host.replica().unwrap().history().steps().to_vec() {
        third.receive(entry, &AllowAll).unwrap();
    }
    let creating = host.replica().unwrap().history().steps()[0].id;
    let claim = third
        .claim(AuthorId(9), 0, &Branch::Main, vec![DotRange::of(creating)])
        .unwrap()
        .clone();
    let release = third.release(AuthorId(9), 0, claim.id).unwrap().clone();
    let locks = entries(&[&SealedLock::seal(&claim), &SealedLock::seal(&release)]);
    let output = host.receive_locks(Some(from), &locks, now).unwrap();
    acknowledgements_to(&output.connections, from)
}

/// An acknowledgement that says more is kept and passed on as it came to the others; one said already goes nowhere
/// (D3162, D3167).
#[test]
fn an_acknowledgement_that_says_more_is_kept_and_passed_on_as_it_came() {
    let scratch = Scratch::new("passed-on");
    let peer = peer();
    let (mut host, keys) = scratch.host(&peer.steps, 2);
    let theirs = Acknowledgement {
        replica: [4; 8],
        steps: host.have().steps,
        locks: claudia_core::replication::VersionVector::default(),
    };
    let passed = host.receive_acknowledgement(keys[0], theirs.clone());
    assert_eq!(passed, [(keys[1], ConnectionEvent::Acknowledgement(theirs.clone()))]);
    assert_eq!(host.receive_acknowledgement(keys[1], theirs.clone()), []);
    let (_, known) = host.lock_catch_up(&host.have()).unwrap();
    assert_eq!(known, [theirs]);
}

/// Another device's sealed creating step, and `count` lock entries after it: claims on it and their releases, in turn.
fn peer_entries(count: usize) -> (SealedStep, Vec<SealedLock>) {
    let mut other = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    let creating = other
        .create(author, 0, Primitives::default(), &AllowAll)
        .unwrap()
        .clone();
    let mut sealed = Vec::new();
    while sealed.len() < count {
        let claim = other
            .claim(author, 0, &Branch::Main, vec![DotRange::of(creating.id)])
            .unwrap()
            .clone();
        let release = other.release(author, 0, claim.id).unwrap().clone();
        sealed.extend([SealedLock::seal(&claim), SealedLock::seal(&release)]);
    }
    sealed.truncate(count);
    (SealedStep::seal(&creating), sealed)
}

/// Lock entries count in the same buffer share as steps (D3163): once a connection's share is full with entries that
/// wait for their steps, they are dropped and asked for again.
#[test]
fn lock_entries_that_wait_fill_the_buffer_share_and_are_dropped_and_asked_anew() {
    let scratch = Scratch::new("share");
    let (_, sealed) = peer_entries(crate::host::BUFFER_SHARE_STEPS + 1);
    let (mut host, keys) = scratch.host(&[], 2);
    host.connections.caught_up_received(keys[0]);
    // The first does not come: the others wait for it.
    let (last, waiting) = sealed[1..].split_last().unwrap();
    for entry in waiting {
        let output = host.receive_locks(Some(keys[0]), &entries(&[entry]), NOW).unwrap();
        assert_eq!(output.connections, []);
    }
    assert_eq!(host.buffer_shares.share_of(keys[0]).0, waiting.len());
    assert_eq!(host.replica().unwrap().keeper().locks_waiting(), waiting.len());
    let output = host.receive_locks(Some(keys[0]), &entries(&[last]), NOW).unwrap();
    assert!(
        matches!(output.connections.as_slice(), [(key, ConnectionEvent::AskAnew(_))] if *key == keys[0]),
        "{:?}",
        output.connections
    );
    assert_eq!(host.replica().unwrap().keeper().locks_waiting(), 0, "dropped");
    assert_eq!(host.buffer_shares.share_of(keys[0]), (0, 0));
}

/// Entries that waited and are delivered by their step count no more in the share; one brought again by another
/// connection is asked of it anew when the share is dropped.
#[test]
fn lock_entries_kept_leave_the_share_and_one_brought_again_counts_once() {
    let scratch = Scratch::new("share-delivered");
    let (_, sealed) = peer_entries(3);
    let (mut host, keys) = scratch.host(&[], 2);
    host.receive_locks(Some(keys[0]), &entries(&[&sealed[1], &sealed[2]]), NOW)
        .unwrap();
    host.receive_locks(Some(keys[1]), &entries(&[&sealed[1]]), NOW).unwrap();
    assert_eq!(host.buffer_shares.share_of(keys[0]).0, 2);
    assert_eq!(host.buffer_shares.share_of(keys[1]).0, 0, "brought again: counted once");
    assert_eq!(
        host.buffer_shares.bringers(Waiting::Lock(sealed[1].id)),
        [keys[0], keys[1]]
    );
    host.receive_locks(Some(keys[1]), &entries(&[&sealed[0]]), NOW).unwrap();
    assert_eq!(host.buffer_shares.share_of(keys[0]), (0, 0), "kept");
    assert_eq!(host.replica().unwrap().keeper().locks_waiting(), 0);
}

/// Steps and lock entries are numbered apart, so one of each can have the same dot: each counts in its own bringer's
/// share, and dropping one share drops nothing of the other's.
#[test]
fn a_waiting_step_and_a_waiting_entry_of_the_same_dot_are_kept_apart() {
    let scratch = Scratch::new("share-same-dot");
    let mut other = Replica::new(OpeningId::from_random(77));
    let author = AuthorId(7);
    let creating = other
        .create(author, 0, Primitives::default(), &AllowAll)
        .unwrap()
        .clone();
    let second = other.make(author, 0, Primitives::default(), &AllowAll).unwrap().clone();
    let claim = other
        .claim(author, 0, &Branch::Main, vec![DotRange::of(second.id)])
        .unwrap()
        .clone();
    let release = other.release(author, 0, claim.id).unwrap().clone();
    assert_eq!(release.id, second.id, "the same dot");
    let (mut host, keys) = scratch.host(&[], 2);
    let (claim, release) = (SealedLock::seal(&claim), SealedLock::seal(&release));
    host.receive_locks(Some(keys[0]), &entries(&[&release]), NOW).unwrap();
    host.receive(Some(keys[1]), &SealedStep::seal(&second), NOW).unwrap();
    assert_eq!(host.buffer_shares.share_of(keys[0]).0, 1);
    assert_eq!(host.buffer_shares.share_of(keys[1]).0, 1);
    host.detach_connection(keys[1]);
    assert!(
        host.replica().unwrap().keeper().is_lock_waiting(release.id),
        "the entry waits still"
    );
    assert_eq!(host.replica().unwrap().keeper().waiting(), 0, "the step does not");
    assert_eq!(host.buffer_shares.share_of(keys[0]).0, 1);
    host.receive(Some(keys[0]), &SealedStep::seal(&creating), NOW).unwrap();
    host.receive_locks(Some(keys[0]), &entries(&[&claim]), NOW).unwrap();
    assert_eq!(host.buffer_shares.share_of(keys[0]), (0, 0), "nothing left counted");
}

/// An entry sent twice in one frame counts once.
#[test]
fn an_entry_twice_in_one_frame_counts_once() {
    let scratch = Scratch::new("share-twice");
    let (_, sealed) = peer_entries(2);
    let (mut host, keys) = scratch.host(&[], 1);
    host.receive_locks(Some(keys[0]), &entries(&[&sealed[1], &sealed[1]]), NOW)
        .unwrap();
    assert_eq!(host.buffer_shares.share_of(keys[0]).0, 1);
    host.receive_locks(Some(keys[0]), &entries(&[&sealed[0]]), NOW).unwrap();
    assert_eq!(host.buffer_shares.share_of(keys[0]), (0, 0));
}

/// D3163's limit on parents holds for lock entries as for steps: one over it is kept and delivered nowhere (D3267).
#[test]
fn an_entry_with_more_parents_than_the_limit_is_kept_and_holds_nothing() {
    let scratch = Scratch::new("parents");
    let peer = peer();
    let (mut host, keys) = scratch.host(&peer.steps, 1);
    let mut over = peer.claim.unseal().unwrap();
    over.parents = (1..=u64::try_from(claudia_core::storage::PARENTS_LIMIT).unwrap() + 1)
        .map(|counter| Dot {
            opening: OpeningId::from_random(78),
            counter,
        })
        .collect();
    let over = SealedLock::seal(&over);
    host.receive_locks(Some(keys[0]), &entries(&[&over]), NOW).unwrap();
    assert!(host.have().locks.contains(over.id));
    assert_eq!(host.replica().unwrap().lock_entries().len(), 0);
}

/// Catch-up's lock entries go in parts, as steps do, so that no frame grows past the limit as the stream grows
/// (nothing is pruned).
#[test]
fn catch_up_sends_the_lock_entries_in_parts() {
    let scratch = Scratch::new("catch-up-parts");
    let size = peer_entries(1).1[0].bytes.len();
    let (creating, sealed) = peer_entries(crate::host::PART_BYTES / size + 2);
    let (mut host, keys) = scratch.host(&[creating], 1);
    let all: Vec<&SealedLock> = sealed.iter().collect();
    host.receive_locks(Some(keys[0]), &entries(&all), NOW).unwrap();
    let mut theirs = host.have();
    theirs.locks = claudia_core::replication::VersionVector::default();
    let (parts, _) = host.lock_catch_up(&theirs).unwrap();
    assert!(parts.len() > 1, "{} parts", parts.len());
    let bytes = |part: &LockEntries| part.entries.iter().map(|entry| entry.bytes.len()).sum::<usize>();
    for part in &parts {
        assert!(bytes(part) <= crate::host::PART_BYTES, "{}", bytes(part));
    }
    for pair in parts.windows(2) {
        assert!(
            bytes(&pair[0]) + pair[1].entries[0].bytes.len() > crate::host::PART_BYTES,
            "each part as full as the next entry lets it be"
        );
    }
    let sent: Vec<SealedLock> = parts.into_iter().flat_map(|part| part.entries).collect();
    assert_eq!(sent, sealed, "every entry, in the order stored");
}

/// No device prunes in the cut, so none sends a floor (Q9): one that comes is passed over, and its entries are taken in.
#[test]
fn a_floor_that_comes_is_passed_over_and_its_entries_are_taken_in() {
    let scratch = Scratch::new("floor");
    let peer = peer();
    let (mut host, keys) = scratch.host(&peer.steps, 1);
    let locks = LockEntries {
        entries: vec![peer.claim.clone()],
        floor: Some(vec![1, 2, 3]),
    };
    host.receive_locks(Some(keys[0]), &locks, NOW).unwrap();
    assert_eq!(host.replica().unwrap().claims(&Branch::Main).len(), 1);
    let mut theirs = host.have();
    theirs.locks = claudia_core::replication::VersionVector::default();
    let (parts, _) = host.lock_catch_up(&theirs).unwrap();
    assert!(parts.iter().all(|part| part.floor.is_none()), "none is sent");
}
