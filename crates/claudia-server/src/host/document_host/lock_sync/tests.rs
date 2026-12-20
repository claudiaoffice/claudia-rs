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
        let folder = DocumentFolder::open(&self.0).unwrap();
        let mut host = DocumentHost::open(folder, &Settings::default(), NOW, |_| Ok(MemoryStore::default()))
            .unwrap()
            .0;
        for step in steps {
            host.receive(None, step, NOW).unwrap();
        }
        let keys = (0..connections)
            .map(|_| {
                let (key, have) = host.attach_connection();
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
    assert_eq!(host.replica.claims(&Branch::Main).len(), 1, "it holds here");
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
fn an_entry_waits_for_its_steps_and_goes_on_when_it_is_delivered() {
    let scratch = Scratch::new("waits");
    let peer = peer();
    let (mut host, keys) = scratch.host(&[], 2);
    let output = host
        .receive_locks(Some(keys[0]), &entries(&[&peer.claim]), NOW)
        .unwrap();
    assert_eq!(locks_to(&output.connections, keys[1]), []);
    assert!(!host.have().locks.contains(peer.claim.id));
    let step = host.receive(Some(keys[0]), &peer.steps[0], NOW).unwrap();
    assert_eq!(
        locks_to(&step.connections, keys[1]),
        [peer.claim.id],
        "delivered with its step"
    );
    assert_eq!(
        locks_to(&step.connections, keys[0]),
        [peer.claim.id],
        "to every connection, as which brought it is not kept"
    );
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
    assert_eq!(host.replica.lock_entries().len(), 0);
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
    let (locks, acknowledgements) = host.lock_catch_up(&theirs).unwrap();
    assert_eq!(locks.entries, [peer.claim.clone(), peer.release.clone()]);
    assert_eq!(locks.floor, None, "nothing is pruned");
    assert_eq!(acknowledgements.len(), 1, "its own, sent for the release");
    let (none, _) = host.lock_catch_up(&host.have()).unwrap();
    assert_eq!(none, LockEntries::default());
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
        acknowledgements_to(&caught_up, keys[1]).len(),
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
    for entry in host.replica.history().steps().to_vec() {
        third.receive(entry, &AllowAll).unwrap();
    }
    let creating = host.replica.history().steps()[0].id;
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
    let (_, sealed) = peer_entries(crate::host::BUFFER_SHARE_STEPS);
    let (mut host, keys) = scratch.host(&[], 2);
    let (last, waiting) = sealed.split_last().unwrap();
    for entry in waiting {
        let output = host.receive_locks(Some(keys[0]), &entries(&[entry]), NOW).unwrap();
        assert_eq!(output.connections, []);
    }
    assert_eq!(host.buffer_shares.share_of(keys[0]).0, waiting.len());
    assert_eq!(host.replica.locks_buffered(), waiting.len());
    let output = host.receive_locks(Some(keys[0]), &entries(&[last]), NOW).unwrap();
    assert!(
        matches!(output.connections.as_slice(), [(key, ConnectionEvent::AskAnew(_))] if *key == keys[0]),
        "{:?}",
        output.connections
    );
    assert_eq!(host.replica.locks_buffered(), 0, "dropped");
    assert_eq!(host.buffer_shares.share_of(keys[0]), (0, 0));
}

/// Entries that waited and are delivered by their step count no more in the share; one brought again by another
/// connection is asked of it anew when the share is dropped.
#[test]
fn lock_entries_delivered_by_their_step_leave_the_share_and_one_brought_again_is_asked_anew() {
    let scratch = Scratch::new("share-delivered");
    let (creating, sealed) = peer_entries(2);
    let (mut host, keys) = scratch.host(&[], 2);
    host.receive_locks(Some(keys[0]), &entries(&[&sealed[0], &sealed[1]]), NOW)
        .unwrap();
    host.receive_locks(Some(keys[1]), &entries(&[&sealed[0]]), NOW).unwrap();
    assert_eq!(host.buffer_shares.share_of(keys[0]).0, 2);
    assert_eq!(host.buffer_shares.share_of(keys[1]).0, 0, "brought again: counted once");
    assert_eq!(host.buffer_shares.bringers(sealed[0].id), [keys[0], keys[1]]);
    host.receive(Some(keys[1]), &creating, NOW).unwrap();
    assert_eq!(host.buffer_shares.share_of(keys[0]), (0, 0), "delivered");
    assert_eq!(host.replica.locks_buffered(), 0);
}
