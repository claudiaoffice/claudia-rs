//! # The run tree: a B+ tree that stores the runs in document order (new in version 3)
//!
//! Version 2 kept the runs in a `Vec` and walked it from the start for every question:
//! "where is id X?", "how many visible characters come before it?", "which character is
//! the 500th?". That is one step per run, so it slows down as the document grows.
//!
//! This file keeps the same runs, in the same order, in a **B+ tree**, the structure
//! Articulated uses (it calls it "similar to a rope"):
//!
//! ```text
//!                      [inner: len 23, visible 20]
//!                      /                         \
//!     [leaf: len 11, visible 11]        [leaf: len 12, visible 9]
//!      run "hello " | run "world"  <->   run "abc" (deleted) | run "123456789"
//! ```
//!
//! * **Leaves** hold the runs, at most `MAX_RUNS` each, and are linked to their neighbours
//!   (`prev`, `next`), so walking the document in order never has to climb the tree.
//! * **Inner nodes** hold up to `MAX_CHILDREN` children.
//! * Every node knows how many characters lie below it (`len`, tombstones included) and how
//!   many of those are visible (`visible`). These two counts answer "which character is the
//!   500th?" by walking down from the root, and "how many come before X?" by walking up
//!   from X's leaf, adding up the counts of the siblings to the left. Both are one step per
//!   *level*, and a tree of a million runs has only about seven levels.
//! * A sorted map from (device id, first counter of a run) to the leaf that holds the run
//!   (`by_id`) answers "where is id X?" without walking at all. Articulated has the same
//!   map; it calls it `leafMap`.
//!
//! ## Nodes in an arena
//!
//! The nodes live in one `Vec<Node>` (an "arena") and refer to each other by their index
//! (`NodeId`), not by pointers. That is a common Rust pattern for trees whose nodes point
//! up (to the parent) and sideways (to neighbour leaves): ordinary Rust references cannot
//! easily point in circles, but numbers can.
//!
//! ## What this tree leaves out
//!
//! A textbook B+ tree also *shrinks*: it merges nodes that became too empty. Ours never has
//! to, because a run is never removed from the tree except by joining it with a neighbour
//! in the same leaf, which leaves that leaf with at least one run.

use std::collections::BTreeMap;

use crate::id_list::{ElementId, Run};

/// At most this many runs per leaf. Small numbers make the tree deeper (good for tests
/// and for seeing the tree work); real implementations use 32 to 128.
pub const MAX_RUNS: usize = 8;
/// At most this many children per inner node.
pub const MAX_CHILDREN: usize = 8;

/// A node's number in the arena.
pub type NodeId = usize;

/// A run's place in the tree: which leaf, which run of that leaf.
pub type RunAt = (NodeId, usize);

enum Kind {
    Leaf {
        runs: Vec<Run>,
        prev: Option<NodeId>,
        next: Option<NodeId>,
    },
    Inner {
        children: Vec<NodeId>,
    },
}

struct Node {
    parent: Option<NodeId>,
    /// Characters below this node, tombstones included.
    len: usize,
    /// Visible characters below this node.
    visible: usize,
    kind: Kind,
}

pub struct RunTree {
    nodes: Vec<Node>,
    root: NodeId,
    first_leaf: NodeId,
    /// (device id, first counter of a run) -> the leaf that holds that run.
    by_id: BTreeMap<(String, u64), NodeId>,
    run_count: usize,
}

impl Default for RunTree {
    fn default() -> RunTree {
        let leaf = Node {
            parent: None,
            len: 0,
            visible: 0,
            kind: Kind::Leaf {
                runs: Vec::new(),
                prev: None,
                next: None,
            },
        };
        RunTree {
            nodes: vec![leaf],
            root: 0,
            first_leaf: 0,
            by_id: BTreeMap::new(),
            run_count: 0,
        }
    }
}

impl RunTree {
    // ---------------------------------------------------------------------------------
    // Small accessors
    // ---------------------------------------------------------------------------------

    fn runs_of(&self, leaf: NodeId) -> &Vec<Run> {
        match &self.nodes[leaf].kind {
            Kind::Leaf { runs, .. } => runs,
            Kind::Inner { .. } => panic!("node {leaf} is not a leaf"),
        }
    }

    fn runs_of_mut(&mut self, leaf: NodeId) -> &mut Vec<Run> {
        match &mut self.nodes[leaf].kind {
            Kind::Leaf { runs, .. } => runs,
            Kind::Inner { .. } => panic!("node {leaf} is not a leaf"),
        }
    }

    fn children_of(&self, node: NodeId) -> &Vec<NodeId> {
        match &self.nodes[node].kind {
            Kind::Inner { children } => children,
            Kind::Leaf { .. } => panic!("node {node} is not an inner node"),
        }
    }

    fn next_leaf(&self, leaf: NodeId) -> Option<NodeId> {
        match &self.nodes[leaf].kind {
            Kind::Leaf { next, .. } => *next,
            Kind::Inner { .. } => None,
        }
    }

    fn prev_leaf(&self, leaf: NodeId) -> Option<NodeId> {
        match &self.nodes[leaf].kind {
            Kind::Leaf { prev, .. } => *prev,
            Kind::Inner { .. } => None,
        }
    }

    /// The run at `at`.
    pub fn run(&self, at: RunAt) -> &Run {
        &self.runs_of(at.0)[at.1]
    }

    /// How many runs a leaf holds.
    pub fn leaf_len(&self, leaf: NodeId) -> usize {
        self.runs_of(leaf).len()
    }

    /// Characters in the whole document, tombstones included.
    pub fn len(&self) -> usize {
        self.nodes[self.root].len
    }

    /// Visible characters in the whole document.
    pub fn visible_len(&self) -> usize {
        self.nodes[self.root].visible
    }

    pub fn run_count(&self) -> usize {
        self.run_count
    }

    /// The number of levels from the root down to the leaves (1 = the root is a leaf).
    pub fn depth(&self) -> usize {
        let mut depth = 1;
        let mut node = self.root;
        while let Kind::Inner { children } = &self.nodes[node].kind {
            node = children[0];
            depth += 1;
        }
        depth
    }

    /// The last leaf: where text appended at the very end goes.
    pub fn last_leaf(&self) -> NodeId {
        let mut node = self.root;
        while let Kind::Inner { children } = &self.nodes[node].kind {
            node = *children.last().expect("an inner node has children");
        }
        node
    }

    // ---------------------------------------------------------------------------------
    // Walking in document order (through the leaf links)
    // ---------------------------------------------------------------------------------

    /// The first run of the document.
    pub fn first_run(&self) -> Option<RunAt> {
        let mut leaf = Some(self.first_leaf);
        while let Some(l) = leaf {
            if self.leaf_len(l) > 0 {
                return Some((l, 0));
            }
            leaf = self.next_leaf(l);
        }
        None
    }

    /// The run after `at`, possibly in the next leaf.
    pub fn next_run(&self, at: RunAt) -> Option<RunAt> {
        if at.1 + 1 < self.leaf_len(at.0) {
            return Some((at.0, at.1 + 1));
        }
        let mut leaf = self.next_leaf(at.0);
        while let Some(l) = leaf {
            if self.leaf_len(l) > 0 {
                return Some((l, 0));
            }
            leaf = self.next_leaf(l);
        }
        None
    }

    /// The run before `at`, possibly in the previous leaf.
    pub fn prev_run(&self, at: RunAt) -> Option<RunAt> {
        if at.1 > 0 {
            return Some((at.0, at.1 - 1));
        }
        let mut leaf = self.prev_leaf(at.0);
        while let Some(l) = leaf {
            let n = self.leaf_len(l);
            if n > 0 {
                return Some((l, n - 1));
            }
            leaf = self.prev_leaf(l);
        }
        None
    }

    /// Every run in document order. `std::iter::successors` keeps calling `next_run` until
    /// it returns `None`.
    pub fn runs(&self) -> impl Iterator<Item = &Run> + '_ {
        std::iter::successors(self.first_run(), move |at| self.next_run(*at))
            .map(move |at| self.run(at))
    }

    // ---------------------------------------------------------------------------------
    // Finding things
    // ---------------------------------------------------------------------------------

    /// Where the character `id` is: its run, and its offset in that run.
    ///
    /// `by_id` is sorted, so "the last key that is not after (device, counter)" is the run
    /// of that device that starts at or before the counter. `range(..=key).next_back()`
    /// asks exactly that.
    pub fn locate(&self, id: &ElementId) -> Option<(RunAt, usize)> {
        let key = (id.replica.clone(), id.counter);
        let ((bunch, start), leaf) = self.by_id.range(..=key).next_back()?;
        if bunch != &id.replica {
            return None;
        }
        let index = self
            .runs_of(*leaf)
            .iter()
            .position(|r| r.bunch == *bunch && r.start == *start)?;
        let run = &self.runs_of(*leaf)[index];
        let offset = id.counter - run.start;
        (offset < run.len() as u64).then_some(((*leaf, index), offset as usize))
    }

    /// How many characters (tombstones included) come before position `offset` of the run
    /// at `at`. Walks up from the leaf, adding the counts of the siblings on the left.
    pub fn global_index(&self, at: RunAt, offset: usize) -> usize {
        let in_leaf: usize = self.runs_of(at.0)[..at.1].iter().map(Run::len).sum();
        in_leaf + offset + self.count_left_of(at.0, |n| n.len)
    }

    /// How many visible characters come before position `offset` of the run at `at`, plus
    /// one if that character itself is visible: "visible characters up to and including".
    pub fn visible_through(&self, at: RunAt, offset: usize) -> usize {
        let runs = self.runs_of(at.0);
        let in_leaf: usize = runs[..at.1]
            .iter()
            .filter(|r| !r.deleted)
            .map(Run::len)
            .sum();
        let own = if runs[at.1].deleted { 0 } else { offset + 1 };
        in_leaf + own + self.count_left_of(at.0, |n| n.visible)
    }

    /// The sum of `count` over every node left of `node`, on the way up to the root.
    /// `count` is a function passed in, so the same walk serves `len` and `visible`.
    fn count_left_of(&self, mut node: NodeId, count: impl Fn(&Node) -> usize) -> usize {
        let mut total = 0;
        while let Some(parent) = self.nodes[node].parent {
            for &child in self.children_of(parent) {
                if child == node {
                    break;
                }
                total += count(&self.nodes[child]);
            }
            node = parent;
        }
        total
    }

    /// The character number `index` (0-based), counting with `count` (all characters, or
    /// only visible ones): walks down from the root, skipping children whose count is too
    /// small. Returns its run and offset.
    fn descend(&self, mut index: usize, visible_only: bool) -> Option<(RunAt, usize)> {
        let count = |n: &Node| if visible_only { n.visible } else { n.len };
        let mut node = self.root;
        if index >= count(&self.nodes[node]) {
            return None;
        }
        loop {
            match &self.nodes[node].kind {
                Kind::Inner { children } => {
                    for &child in children {
                        let c = count(&self.nodes[child]);
                        if index < c {
                            node = child;
                            break;
                        }
                        index -= c;
                    }
                }
                Kind::Leaf { runs, .. } => {
                    for (i, run) in runs.iter().enumerate() {
                        if visible_only && run.deleted {
                            continue;
                        }
                        if index < run.len() {
                            return Some(((node, i), index));
                        }
                        index -= run.len();
                    }
                    return None;
                }
            }
        }
    }

    /// Visible character number `index`.
    pub fn nth_visible(&self, index: usize) -> Option<(RunAt, usize)> {
        self.descend(index, true)
    }

    /// Character number `index`, tombstones counted.
    pub fn nth(&self, index: usize) -> Option<(RunAt, usize)> {
        self.descend(index, false)
    }

    /// How many visible characters have a global index below `global`.
    pub fn visible_below(&self, global: usize) -> usize {
        match self.nth(global) {
            None => self.visible_len(),
            Some((at, 0)) => match self.prev_run(at) {
                None => 0,
                Some(prev) => self.visible_through(prev, self.run(prev).len() - 1),
            },
            Some((at, offset)) => self.visible_through(at, offset - 1),
        }
    }

    // ---------------------------------------------------------------------------------
    // Changing the tree
    // ---------------------------------------------------------------------------------

    /// Recount `len` and `visible` of `node` and of every node above it.
    fn update_up(&mut self, mut node: NodeId) {
        loop {
            let (len, visible) = match &self.nodes[node].kind {
                Kind::Leaf { runs, .. } => (
                    runs.iter().map(Run::len).sum(),
                    runs.iter().filter(|r| !r.deleted).map(Run::len).sum(),
                ),
                Kind::Inner { children } => children.iter().fold((0, 0), |(l, v), &c| {
                    (l + self.nodes[c].len, v + self.nodes[c].visible)
                }),
            };
            self.nodes[node].len = len;
            self.nodes[node].visible = visible;
            match self.nodes[node].parent {
                Some(parent) => node = parent,
                None => break,
            }
        }
    }

    /// Put `run` into `leaf` at position `index`. Returns where it ended up: a full leaf
    /// is split in two, and the run may land in the new half.
    pub fn insert_run(&mut self, leaf: NodeId, index: usize, run: Run) -> RunAt {
        self.by_id.insert((run.bunch.clone(), run.start), leaf);
        self.runs_of_mut(leaf).insert(index, run);
        self.run_count += 1;
        if self.leaf_len(leaf) <= MAX_RUNS {
            self.update_up(leaf);
            return (leaf, index);
        }
        let new_leaf = self.split_leaf(leaf);
        let kept = self.leaf_len(leaf);
        if index < kept {
            (leaf, index)
        } else {
            (new_leaf, index - kept)
        }
    }

    /// Cut the run at `at` at `offset`: the front stays, the back becomes its own run right
    /// after it. Returns where the back ended up.
    pub fn split_run(&mut self, at: RunAt, offset: usize) -> RunAt {
        let tail = self.runs_of_mut(at.0)[at.1].split_off(offset);
        self.insert_run(at.0, at.1 + 1, tail)
    }

    /// Mark the run at `at` as deleted.
    pub fn set_deleted(&mut self, at: RunAt) {
        self.runs_of_mut(at.0)[at.1].deleted = true;
        self.update_up(at.0);
    }

    /// Join the run at `at` with neighbours in the same leaf that it continues or that
    /// continue it. Returns the place of the joined run.
    pub fn merge_in_leaf(&mut self, at: RunAt) -> RunAt {
        let (leaf, mut index) = at;
        let runs = self.runs_of(leaf);
        if index + 1 < runs.len() && runs[index].continues_into(&runs[index + 1]) {
            let next = self.runs_of_mut(leaf).remove(index + 1);
            self.by_id.remove(&(next.bunch.clone(), next.start));
            self.runs_of_mut(leaf)[index].text.extend(next.text);
            self.run_count -= 1;
        }
        let runs = self.runs_of(leaf);
        if index > 0 && runs[index - 1].continues_into(&runs[index]) {
            let current = self.runs_of_mut(leaf).remove(index);
            self.by_id.remove(&(current.bunch.clone(), current.start));
            self.runs_of_mut(leaf)[index - 1].text.extend(current.text);
            self.run_count -= 1;
            index -= 1;
        }
        self.update_up(leaf);
        (leaf, index)
    }

    /// A leaf with too many runs gives its second half to a new leaf, which goes right
    /// after it: in the leaf links and in the parent. Returns the new leaf.
    fn split_leaf(&mut self, leaf: NodeId) -> NodeId {
        let new_leaf = self.nodes.len();
        let mid = self.leaf_len(leaf) / 2;
        let tail = self.runs_of_mut(leaf).split_off(mid);
        for run in &tail {
            self.by_id.insert((run.bunch.clone(), run.start), new_leaf);
        }
        let old_next = self.next_leaf(leaf);
        self.nodes.push(Node {
            parent: None,
            len: 0,
            visible: 0,
            kind: Kind::Leaf {
                runs: tail,
                prev: Some(leaf),
                next: old_next,
            },
        });
        if let Kind::Leaf { next, .. } = &mut self.nodes[leaf].kind {
            *next = Some(new_leaf);
        }
        if let Some(n) = old_next {
            if let Kind::Leaf { prev, .. } = &mut self.nodes[n].kind {
                *prev = Some(new_leaf);
            }
        }
        self.attach_after(leaf, new_leaf);
        self.update_up(leaf);
        self.update_up(new_leaf);
        new_leaf
    }

    /// Put `new` into the parent of `old`, right after `old`. Without a parent (`old` was
    /// the root), a new root is made above both. A parent with too many children splits.
    fn attach_after(&mut self, old: NodeId, new: NodeId) {
        let Some(parent) = self.nodes[old].parent else {
            let root = self.nodes.len();
            self.nodes.push(Node {
                parent: None,
                len: 0,
                visible: 0,
                kind: Kind::Inner {
                    children: vec![old, new],
                },
            });
            self.nodes[old].parent = Some(root);
            self.nodes[new].parent = Some(root);
            self.root = root;
            return;
        };
        self.nodes[new].parent = Some(parent);
        if let Kind::Inner { children } = &mut self.nodes[parent].kind {
            let position = children
                .iter()
                .position(|&c| c == old)
                .expect("old is a child");
            children.insert(position + 1, new);
        }
        if self.children_of(parent).len() > MAX_CHILDREN {
            self.split_inner(parent);
        }
    }

    /// An inner node with too many children gives the second half to a new inner node.
    fn split_inner(&mut self, node: NodeId) {
        let new_node = self.nodes.len();
        let tail = match &mut self.nodes[node].kind {
            Kind::Inner { children } => {
                let mid = children.len() / 2;
                children.split_off(mid)
            }
            Kind::Leaf { .. } => unreachable!("only inner nodes are split here"),
        };
        for &child in &tail {
            self.nodes[child].parent = Some(new_node);
        }
        self.nodes.push(Node {
            parent: None,
            len: 0,
            visible: 0,
            kind: Kind::Inner { children: tail },
        });
        self.attach_after(node, new_node);
        self.update_up(node);
        self.update_up(new_node);
    }

    /// Check every rule the tree must keep: counts, parents, leaf links, the id map, sizes.
    /// Only the tests call it; it panics with a message on the first broken rule.
    #[cfg(test)]
    pub fn check(&self) {
        // Counts and parents, from the root down.
        fn walk(tree: &RunTree, node: NodeId, leaves: &mut Vec<NodeId>) -> (usize, usize) {
            match &tree.nodes[node].kind {
                Kind::Leaf { runs, .. } => {
                    assert!(runs.len() <= MAX_RUNS, "leaf {node} too full");
                    leaves.push(node);
                    let len = runs.iter().map(Run::len).sum();
                    let visible = runs.iter().filter(|r| !r.deleted).map(Run::len).sum();
                    assert_eq!(
                        (tree.nodes[node].len, tree.nodes[node].visible),
                        (len, visible)
                    );
                    (len, visible)
                }
                Kind::Inner { children } => {
                    assert!(children.len() <= MAX_CHILDREN, "node {node} too full");
                    let mut sum = (0, 0);
                    for &c in children {
                        assert_eq!(tree.nodes[c].parent, Some(node), "parent of {c}");
                        let (l, v) = walk(tree, c, leaves);
                        sum = (sum.0 + l, sum.1 + v);
                    }
                    assert_eq!((tree.nodes[node].len, tree.nodes[node].visible), sum);
                    sum
                }
            }
        }
        let mut leaves = Vec::new();
        walk(self, self.root, &mut leaves);
        // The leaf links visit the same leaves in the same order.
        let mut linked = vec![self.first_leaf];
        while let Some(n) = self.next_leaf(*linked.last().unwrap()) {
            assert_eq!(
                self.prev_leaf(n),
                linked.last().copied(),
                "prev link of {n}"
            );
            linked.push(n);
        }
        assert_eq!(linked, leaves, "leaf links");
        // Every run is in the id map, pointing to its leaf, and nothing else is.
        let mut runs = 0;
        for &leaf in &leaves {
            for run in self.runs_of(leaf) {
                assert_eq!(self.by_id.get(&(run.bunch.clone(), run.start)), Some(&leaf));
                runs += 1;
            }
        }
        assert_eq!(self.by_id.len(), runs, "id map size");
        assert_eq!(self.run_count, runs, "run count");
    }
}
