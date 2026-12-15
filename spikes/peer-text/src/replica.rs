//! # A replica: one device's copy of the document, with its full history
//!
//! The id list (`id_list.rs`) only knows how to place characters. This file adds what a
//! peer needs around it:
//!
//! * **operations** ("ops"): the messages that travel between peers. Following the sketch,
//!   an op says *who* (author), *what* (the command, sent as JSON) and *when*;
//!   here "when" is a Lamport timestamp, a counter, not a time of day;
//! * the **history**: every op this replica has applied, in the order it applied them;
//! * a **version vector**: for each device, how far we have its ops. Two peers that meet
//!   exchange version vectors and then send each other exactly what the other lacks;
//! * a **waiting room** (`pending`) for ops that arrive before an op they depend on.
//!
//! ## Ops as runs (new in version 2)
//!
//! An insert op carries a whole run of text: "insert 'the' after X". It uses as many
//! counters (and Lamport timestamps) as it has characters, so its characters get the ids
//! `first`, `first + 1`, ... A keystroke is simply a run of one. A delete op carries a list
//! of id ranges and uses one counter.
//!
//! ## Why a Lamport timestamp and not the clock?
//!
//! Wall clocks on different machines disagree, and an offline laptop can drift for days.
//! A Lamport timestamp is a counter with one rule: every new op gets a number greater
//! than every op its device has seen so far. So if you typed after seeing my character,
//! your op has the larger number, whatever the clocks say.

use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

use serde::{Deserialize, Serialize};

use crate::id_list::{ElementId, IdList, IdRange};

/// The command inside an op. An `enum` in Rust is a type with several variants, each of
/// which can carry its own data (like a tagged union).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Command {
    /// "Insert `text` right after the character `after`" (`None` = at the start).
    Insert {
        after: Option<ElementId>,
        text: String,
    },
    /// "Delete these characters".
    Delete { targets: Vec<IdRange> },
}

/// One operation, as it is stored in the history and sent over the network.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Op {
    /// The op's first id: device id + counter. For an insert, it is also the id of the
    /// first new character. Counters of one device go 1, 2, 3, ... without gaps.
    pub id: ElementId,
    /// The Lamport timestamp of the op (of its first character, for an insert).
    pub lamport: u64,
    /// The person's name, as typed with `--name`. Shown to people; not used for merging.
    pub author: String,
    pub command: Command,
}

impl Op {
    /// How many counters (and timestamps) the op uses: one per inserted character, or one
    /// for a delete.
    pub fn size(&self) -> u64 {
        match &self.command {
            Command::Insert { text, .. } => text.chars().count() as u64,
            Command::Delete { .. } => 1,
        }
    }

    /// The last counter this op uses.
    pub fn last_counter(&self) -> u64 {
        self.id.counter + self.size() - 1
    }
}

/// How far we have each device's ops: `{"3fa9c1": 12, "b07e11": 4}` means "all of
/// 3fa9c1's counters up to 12, all of b07e11's up to 4".
pub type VersionVector = HashMap<String, u64>;

pub struct Replica {
    /// This device's random id (fresh every time the program starts).
    pub replica_id: String,
    /// The person's name.
    pub author: String,
    /// The last counter this device used.
    counter: u64,
    /// The greatest Lamport timestamp seen so far, from anyone.
    lamport: u64,
    /// The document itself.
    list: IdList,
    /// The full history: every applied op, in the order it was applied. That order always
    /// respects dependencies (an op comes after everything it refers to), which is why we
    /// can send a slice of it to another peer and they can apply it front to back.
    history: Vec<Op>,
    /// The version vector: for each device, the last counter applied.
    applied: VersionVector,
    /// Ops that arrived too early, waiting for what they depend on.
    pending: Vec<Op>,
}

impl Replica {
    /// A new, empty document copy on this device.
    pub fn new(author: &str) -> Replica {
        Replica::with_id(author, &random_device_id())
    }

    /// Same, with a chosen device id (the tests use this to get predictable ids).
    pub fn with_id(author: &str, replica_id: &str) -> Replica {
        Replica {
            replica_id: replica_id.to_string(),
            author: author.to_string(),
            counter: 0,
            lamport: 0,
            list: IdList::default(),
            history: Vec::new(),
            applied: HashMap::new(),
            pending: Vec::new(),
        }
    }

    // `&self` borrows the replica read-only; the caller keeps ownership.
    pub fn list(&self) -> &IdList {
        &self.list
    }

    pub fn text(&self) -> String {
        self.list.text()
    }

    pub fn history(&self) -> &[Op] {
        &self.history
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// The greatest Lamport timestamp seen. Locks use it to order competing claims.
    pub fn lamport(&self) -> u64 {
        self.lamport
    }

    /// The version vector, copied, to send in a hello message.
    pub fn version_vector(&self) -> VersionVector {
        self.applied.clone()
    }

    // ---------------------------------------------------------------------------------
    // Local edits: the person typing on this device.
    // ---------------------------------------------------------------------------------

    /// Make a new op of our own that uses `size` counters and timestamps: they continue
    /// right after the last ones we used or saw.
    fn next_op(&mut self, command: Command, size: u64) -> Op {
        let op = Op {
            id: ElementId {
                replica: self.replica_id.clone(),
                counter: self.counter + 1,
            },
            lamport: self.lamport + 1,
            author: self.author.clone(),
            command,
        };
        self.counter += size;
        self.lamport += size;
        op
    }

    /// Type one character right after `after`. Returns the op, so the caller can send it.
    pub fn local_insert(&mut self, after: Option<ElementId>, ch: char) -> Op {
        self.local_insert_text(after, &ch.to_string())
    }

    /// Insert a whole run of text right after `after`: one op, however long the text.
    pub fn local_insert_text(&mut self, after: Option<ElementId>, text: &str) -> Op {
        let size = text.chars().count() as u64;
        assert!(size > 0, "an insert needs at least one character");
        let op = self.next_op(
            Command::Insert {
                after,
                text: text.to_string(),
            },
            size,
        );
        // Our own op only refers to things we have, so applying it cannot fail.
        // `expect` stops the program with this message if that assumption were ever wrong.
        self.apply(op.clone())
            .expect("a local insert refers to a known character");
        op
    }

    /// Delete one character. Returns the op to send.
    pub fn local_delete(&mut self, target: ElementId) -> Op {
        self.local_delete_many(vec![target])
    }

    /// Delete several characters in one op; their ids are packed into ranges.
    pub fn local_delete_many(&mut self, targets: Vec<ElementId>) -> Op {
        let targets = IdRange::pack(targets);
        let op = self.next_op(Command::Delete { targets }, 1);
        self.apply(op.clone())
            .expect("a local delete refers to known characters");
        op
    }

    // ---------------------------------------------------------------------------------
    // Remote ops: what arrives from other peers.
    // ---------------------------------------------------------------------------------

    /// The last counter of `device` that we have applied (0 if we never heard of it).
    fn applied_up_to(&self, device: &str) -> u64 {
        *self.applied.get(device).unwrap_or(&0)
    }

    /// Do we have the character `id`? Because a device's ops are applied in counter order,
    /// "we have its counter" is the same as "we have it", and the version vector answers
    /// that without searching the list.
    fn knows(&self, id: &ElementId) -> bool {
        id.counter <= self.applied_up_to(&id.replica)
    }

    /// Can this op be applied now? Two conditions:
    /// 1. it is the next op of its device (ops of one device are applied in counter order);
    /// 2. everything it refers to is already here.
    fn ready(&self, op: &Op) -> bool {
        if op.id.counter != self.applied_up_to(&op.id.replica) + 1 {
            return false;
        }
        match &op.command {
            Command::Insert { after, .. } => after.as_ref().is_none_or(|a| self.knows(a)),
            Command::Delete { targets } => targets
                .iter()
                .all(|r| r.last() <= self.applied_up_to(&r.replica)),
        }
    }

    /// Take in an op from another peer. It may be applied at once, wait in `pending`, or be
    /// ignored because we have it already (peers pass ops on, so duplicates are normal).
    ///
    /// Returns every op that got applied by this call, in order. That can be more than one:
    /// an op that arrives may free others that were waiting for it. The caller passes these
    /// on to the other peers ("anyone who has it" can deliver it).
    pub fn receive(&mut self, op: Op) -> Vec<Op> {
        let duplicate = op.last_counter() <= self.applied_up_to(&op.id.replica)
            || self.pending.iter().any(|p| p.id == op.id);
        if duplicate {
            return Vec::new();
        }
        self.pending.push(op);

        let mut applied_now = Vec::new();
        // Keep going as long as some waiting op is ready: applying one op can make others
        // ready that were waiting for it. `while let` repeats while the pattern matches.
        while let Some(index) = self.pending.iter().position(|p| self.ready(p)) {
            let op = self.pending.remove(index);
            self.apply(op.clone())
                .expect("a ready op refers only to known characters");
            applied_now.push(op);
        }
        applied_now
    }

    /// Apply one op to the document and record it in the history.
    fn apply(&mut self, op: Op) -> Result<(), crate::id_list::MissingId> {
        match &op.command {
            Command::Insert { after, text } => {
                let chars: Vec<char> = text.chars().collect();
                // `after.as_ref()` turns `&Option<ElementId>` into `Option<&ElementId>`.
                self.list
                    .insert_run(after.as_ref(), op.id.clone(), op.lamport, &chars)?;
            }
            Command::Delete { targets } => {
                for range in targets {
                    self.list.delete_range(range)?;
                }
            }
        }
        // Lamport rule: remember the greatest timestamp seen.
        self.lamport = self.lamport.max(op.lamport + op.size() - 1);
        self.applied
            .insert(op.id.replica.clone(), op.last_counter());
        self.history.push(op);
        Ok(())
    }

    /// Everything we have that a peer with version vector `theirs` does not.
    ///
    /// This is what makes "anyone who has it" work: the ops need not be ours. If C was
    /// offline while A typed, and B has A's ops, B sends them to C.
    pub fn missing_for(&self, theirs: &VersionVector) -> Vec<Op> {
        self.history
            .iter()
            .filter(|op| op.last_counter() > *theirs.get(&op.id.replica).unwrap_or(&0))
            .cloned()
            .collect()
    }
}

/// A random 6-hex-digit device id, using only the standard library.
///
/// `RandomState` is the random seed that Rust's `HashMap` uses against attacks; each one
/// is freshly random, so hashing nothing with it gives us a random number.
fn random_device_id() -> String {
    let random = RandomState::new().build_hasher().finish();
    format!("{:06x}", random & 0xff_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type a whole string at the start of the document, one op per character.
    fn type_text(r: &mut Replica, text: &str) -> Vec<Op> {
        let mut after = None;
        let mut ops = Vec::new();
        for ch in text.chars() {
            let op = r.local_insert(after.clone(), ch);
            after = Some(op.id.clone());
            ops.push(op);
        }
        ops
    }

    /// Make `to` catch up with `from`, the way two peers do when they meet.
    fn sync(from: &Replica, to: &mut Replica) {
        for op in from.missing_for(&to.version_vector()) {
            to.receive(op);
        }
    }

    #[test]
    fn two_people_typing_at_once_end_up_with_the_same_text() {
        let mut a = Replica::with_id("Ana", "aaaaaa");
        let mut b = Replica::with_id("Ben", "bbbbbb");
        type_text(&mut a, "hello");
        type_text(&mut b, "world");
        sync(&a, &mut b);
        sync(&b, &mut a);
        assert_eq!(a.text(), b.text());
        // The two words are not mixed letter by letter.
        assert!(a.text() == "helloworld" || a.text() == "worldhello");
        // Each word is one run on both copies, although it arrived as five ops.
        assert_eq!(a.list().runs().count(), 2);
        assert_eq!(b.list().runs().count(), 2);
    }

    #[test]
    fn a_run_op_counts_one_counter_per_character() {
        let mut a = Replica::with_id("Ana", "aaaaaa");
        let first = a.local_insert_text(None, "hello");
        assert_eq!(first.last_counter(), 5);
        let next = a.local_insert(Some(first.id.clone()), '!');
        assert_eq!(next.id.counter, 6);
        assert_eq!(a.version_vector()["aaaaaa"], 6);
    }

    #[test]
    fn ops_arriving_in_the_wrong_order_wait_for_what_they_need() {
        let mut a = Replica::with_id("Ana", "aaaaaa");
        let mut b = Replica::with_id("Ben", "bbbbbb");
        let ops = type_text(&mut a, "abc");
        // Deliver them backwards: "c" and "b" must wait until "a" arrives.
        assert!(b.receive(ops[2].clone()).is_empty());
        assert!(b.receive(ops[1].clone()).is_empty());
        assert_eq!(b.pending_len(), 2);
        assert_eq!(b.receive(ops[0].clone()).len(), 3);
        assert_eq!(b.text(), "abc");
        assert_eq!(b.pending_len(), 0);
    }

    #[test]
    fn an_op_received_twice_is_applied_once() {
        let mut a = Replica::with_id("Ana", "aaaaaa");
        let mut b = Replica::with_id("Ben", "bbbbbb");
        let op = a.local_insert_text(None, "xyz");
        assert_eq!(b.receive(op.clone()).len(), 1);
        assert!(b.receive(op).is_empty());
        assert_eq!(b.text(), "xyz");
    }

    #[test]
    fn an_offline_peer_catches_up_from_someone_who_is_not_the_author() {
        // A and B work together; C is offline.
        let mut a = Replica::with_id("Ana", "aaaaaa");
        let mut b = Replica::with_id("Ben", "bbbbbb");
        let mut c = Replica::with_id("Cem", "cccccc");
        type_text(&mut a, "from A ");
        sync(&a, &mut b);
        // C types offline.
        type_text(&mut c, "from C ");
        // A goes away. C comes back and meets only B: B passes on A's work.
        sync(&b, &mut c);
        sync(&c, &mut b);
        assert!(c.text().contains("from A"));
        // Later A meets B and gets C's work, again not from its author.
        sync(&b, &mut a);
        assert_eq!(a.text(), b.text());
        assert_eq!(b.text(), c.text());
    }

    #[test]
    fn concurrent_deletes_and_inserts_next_to_them_converge() {
        let mut a = Replica::with_id("Ana", "aaaaaa");
        let mut b = Replica::with_id("Ben", "bbbbbb");
        let ops = type_text(&mut a, "abc");
        sync(&a, &mut b);
        // Both delete "b"; A also types after "b", B types before it.
        let b_char = ops[1].id.clone();
        a.local_delete(b_char.clone());
        a.local_insert(Some(b_char.clone()), 'X');
        b.local_delete(b_char);
        b.local_insert(Some(ops[0].id.clone()), 'Y');
        sync(&a, &mut b);
        sync(&b, &mut a);
        assert_eq!(a.text(), b.text());
        assert_eq!(a.text().len(), 4); // a, c, X and Y; "b" is gone once.
    }

    #[test]
    fn one_delete_op_can_remove_characters_of_several_devices() {
        let mut a = Replica::with_id("Ana", "aaaaaa");
        let mut b = Replica::with_id("Ben", "bbbbbb");
        let hello = a.local_insert_text(None, "hello");
        sync(&a, &mut b);
        let bang = b.local_insert(Some(hello.id.clone()), '!');
        sync(&b, &mut a);
        // Delete "h", "!" and "e" in one op.
        let op = a.local_delete_many(vec![
            hello.id.clone(),
            bang.id.clone(),
            ElementId {
                replica: "aaaaaa".into(),
                counter: 2,
            },
        ]);
        assert!(matches!(&op.command, Command::Delete { targets } if targets.len() == 2));
        sync(&a, &mut b);
        assert_eq!(a.text(), "llo");
        assert_eq!(b.text(), "llo");
    }

    /// A small deterministic random generator (xorshift), so the test needs no crate and
    /// gives the same run every time.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    #[test]
    fn three_peers_with_random_edits_and_random_meetings_converge() {
        for seed in 1..=200 {
            let mut rng = Rng(seed * 7919);
            let mut peers = [
                Replica::with_id("Ana", "aaaaaa"),
                Replica::with_id("Ben", "bbbbbb"),
                Replica::with_id("Cem", "cccccc"),
            ];
            for _ in 0..60 {
                let who = rng.below(3) as usize;
                if rng.below(4) == 0 {
                    // Two random peers meet and sync in one direction.
                    let other = rng.below(3) as usize;
                    if other != who {
                        let ops = peers[other].missing_for(&peers[who].version_vector());
                        for op in ops {
                            peers[who].receive(op);
                        }
                    }
                    continue;
                }
                // A random edit at a random visible position: a delete of one or two
                // characters, or an insert of a run of one to three letters.
                let text_len = peers[who].text().chars().count() as u64;
                let p = &mut peers[who];
                if text_len > 1 && rng.below(3) == 0 {
                    let mut first = None;
                    for _ in 0..=rng.below(text_len - 1) {
                        first = p.list().visible_after(first.as_ref());
                    }
                    let first = first.unwrap();
                    let mut targets = vec![first.clone()];
                    if rng.below(2) == 0 {
                        if let Some(second) = p.list().visible_after(Some(&first)) {
                            targets.push(second);
                        }
                    }
                    p.local_delete_many(targets);
                } else {
                    let mut anchor = None;
                    for _ in 0..rng.below(text_len + 1) {
                        anchor = p.list().visible_after(anchor.as_ref());
                    }
                    let len = 1 + rng.below(3);
                    let text: String = (0..len)
                        .map(|_| (b'a' + rng.below(26) as u8) as char)
                        .collect();
                    p.local_insert_text(anchor, &text);
                }
            }
            // At the end everybody meets everybody.
            for _ in 0..2 {
                for i in 0..3 {
                    for j in 0..3 {
                        if i != j {
                            let ops = peers[j].missing_for(&peers[i].version_vector());
                            for op in ops {
                                peers[i].receive(op);
                            }
                        }
                    }
                }
            }
            assert_eq!(peers[0].text(), peers[1].text(), "seed {seed}");
            assert_eq!(peers[1].text(), peers[2].text(), "seed {seed}");
        }
    }
}
