//! The run tree (P2P design, decision 10): the runs of a sequence in order, in a B+ tree whose nodes count the
//! visible characters below them.
//!
//! Leaves hold runs and are linked to their neighbours; inner nodes hold children. "Which is visible character
//! number n?" walks down from the root, "how many visible characters come before this one?" walks up from its leaf,
//! and "where is this dot?" asks a map from each run's first dot to its leaf: each one step per level, never one per
//! run. Nodes live in two arenas and name each other by index.
//!
//! The tree never shrinks, and need not: a run leaves a leaf only by joining a neighbour in it, so no leaf becomes
//! empty, and tombstones stay. Every leaf holds a run and every inner node but the root at least half of
//! [`MAX_CHILDREN`], so the depth is at most 2 + log(runs) to the base `MAX_CHILDREN / 2`.

use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};

use super::run::{Run, as_offset};
use crate::replication::Dot;

/// At most this many runs in a leaf.
pub(super) const MAX_RUNS: usize = 16;
/// At most this many children of an inner node.
pub(super) const MAX_CHILDREN: usize = 16;

/// Where a run is: its leaf and its index in the leaf.
pub(super) type RunAt = (usize, usize);

/// A node of the tree: a leaf or an inner node, by its index in its arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Node {
    Leaf(usize),
    Inner(usize),
}

#[derive(Debug, Clone, Default)]
struct Leaf {
    runs: Vec<Run>,
    visible: usize,
    parent: Option<usize>,
    prev: Option<usize>,
    next: Option<usize>,
}

#[derive(Debug, Clone)]
struct Inner {
    children: Vec<Node>,
    visible: usize,
    parent: Option<usize>,
}

/// Where the runs of a leaf went after a run was put into it: a full leaf gives its back half to a new leaf.
pub(super) struct Placement {
    leaf: usize,
    split: Option<(usize, usize)>,
}

impl Placement {
    /// Where the run that had `index` in the leaf, counted after the insert, is now.
    pub(super) fn at(&self, index: usize) -> RunAt {
        match self.split {
            Some((new_leaf, kept)) if index >= kept => (new_leaf, index - kept),
            _ => (self.leaf, index),
        }
    }
}

/// The runs of one sequence, tombstones included, in document order.
#[derive(Debug, Clone)]
pub(super) struct RunTree {
    leaves: Vec<Leaf>,
    inners: Vec<Inner>,
    root: Node,
    /// The first dot of every run, and the leaf that holds the run.
    by_first: BTreeMap<Dot, usize>,
}

impl Default for RunTree {
    fn default() -> Self {
        Self {
            leaves: vec![Leaf::default()],
            inners: Vec::new(),
            root: Node::Leaf(0),
            by_first: BTreeMap::new(),
        }
    }
}

impl RunTree {
    /// The run at `at`.
    pub(super) fn run(&self, at: RunAt) -> &Run {
        &self.leaves[at.0].runs[at.1]
    }

    /// How many runs `leaf` holds.
    pub(super) fn leaf_len(&self, leaf: usize) -> usize {
        self.leaves[leaf].runs.len()
    }

    /// The visible characters of the whole sequence.
    pub(super) fn visible_len(&self) -> usize {
        self.visible(self.root)
    }

    /// The first run of the sequence. Leaf 0 is always the first leaf, and only empty when the tree is.
    pub(super) fn first_run(&self) -> Option<RunAt> {
        (self.leaf_len(0) > 0).then_some((0, 0))
    }

    /// The run after `at`.
    pub(super) fn next_run(&self, at: RunAt) -> Option<RunAt> {
        if at.1 + 1 < self.leaf_len(at.0) {
            return Some((at.0, at.1 + 1));
        }
        self.leaves[at.0].next.map(|next| (next, 0))
    }

    /// The run before `at`.
    pub(super) fn prev_run(&self, at: RunAt) -> Option<RunAt> {
        if at.1 > 0 {
            return Some((at.0, at.1 - 1));
        }
        self.leaves[at.0].prev.map(|prev| (prev, self.leaf_len(prev) - 1))
    }

    /// The last leaf, where a run put at the very end goes.
    pub(super) fn last_leaf(&self) -> usize {
        let mut node = self.root;
        loop {
            match node {
                Node::Leaf(leaf) => return leaf,
                Node::Inner(inner) => node = self.inners[inner].children[self.inners[inner].children.len() - 1],
            }
        }
    }

    /// The run that holds `dot`, tombstone or not, and the character's offset in it.
    pub(super) fn locate(&self, dot: Dot) -> Option<(RunAt, usize)> {
        let (first, &leaf) = self.by_first.range(..=dot).next_back()?;
        let index = self.leaves[leaf].runs.iter().position(|run| run.first == *first)?;
        let run = &self.leaves[leaf].runs[index];
        (first.device == dot.device && dot.counter <= run.last_counter())
            .then(|| ((leaf, index), as_offset(dot.counter - first.counter)))
    }

    /// The first dot of the run that starts next after `dot` in the order of dots, of any device.
    pub(super) fn first_after(&self, dot: Dot) -> Option<Dot> {
        self.by_first
            .range((Excluded(dot), Unbounded))
            .next()
            .map(|(first, _)| *first)
    }

    /// How many visible characters come before the character at `offset` of the run at `at`.
    pub(super) fn visible_before(&self, at: RunAt, offset: usize) -> usize {
        let runs = &self.leaves[at.0].runs;
        let in_leaf: usize = runs[..at.1].iter().map(Run::visible_len).sum();
        let in_run = if runs[at.1].deleted { 0 } else { offset };
        in_leaf + in_run + self.visible_left_of(Node::Leaf(at.0))
    }

    /// Visible character number `index`, from 0: its run and its offset in the run.
    pub(super) fn nth_visible(&self, mut index: usize) -> Option<(RunAt, usize)> {
        if index >= self.visible_len() {
            return None;
        }
        let mut node = self.root;
        while let Node::Inner(inner) = node {
            (node, index) = self.child_holding(inner, index)?;
        }
        let Node::Leaf(leaf) = node else { return None };
        for (position, run) in self.leaves[leaf].runs.iter().enumerate() {
            if index < run.visible_len() {
                return Some(((leaf, position), index));
            }
            index -= run.visible_len();
        }
        None
    }

    /// Puts `run` into `leaf` at `index`.
    pub(super) fn insert_run(&mut self, leaf: usize, index: usize, run: Run) -> Placement {
        self.by_first.insert(run.first, leaf);
        self.leaves[leaf].runs.insert(index, run);
        if self.leaf_len(leaf) > MAX_RUNS {
            return Placement {
                leaf,
                split: Some(self.split_leaf(leaf)),
            };
        }
        self.recount_from(Node::Leaf(leaf));
        Placement { leaf, split: None }
    }

    /// Cuts the run at `at` at `offset`. Returns where its front and its back are now.
    pub(super) fn split_run(&mut self, at: RunAt, offset: usize) -> (RunAt, RunAt) {
        let back = self.leaves[at.0].runs[at.1].split_off(offset);
        let placement = self.insert_run(at.0, at.1 + 1, back);
        (placement.at(at.1), placement.at(at.1 + 1))
    }

    /// Makes the run at `at` a tombstone.
    pub(super) fn set_deleted(&mut self, at: RunAt) {
        self.leaves[at.0].runs[at.1].deleted = true;
        self.recount_from(Node::Leaf(at.0));
    }

    /// Joins the run at `at` with the neighbours in its leaf that continue it or that it continues. Returns where
    /// the joined run is.
    pub(super) fn join_neighbours(&mut self, at: RunAt) -> RunAt {
        let (leaf, mut index) = at;
        let runs = &self.leaves[leaf].runs;
        if index + 1 < runs.len() && runs[index].is_continued_by(&runs[index + 1]) {
            self.absorb_next(leaf, index);
        }
        let runs = &self.leaves[leaf].runs;
        if index > 0 && runs[index - 1].is_continued_by(&runs[index]) {
            index -= 1;
            self.absorb_next(leaf, index);
        }
        (leaf, index)
    }

    fn absorb_next(&mut self, leaf: usize, index: usize) {
        let next = self.leaves[leaf].runs.remove(index + 1);
        self.by_first.remove(&next.first);
        self.leaves[leaf].runs[index].text.extend(next.text);
    }

    fn visible(&self, node: Node) -> usize {
        match node {
            Node::Leaf(leaf) => self.leaves[leaf].visible,
            Node::Inner(inner) => self.inners[inner].visible,
        }
    }

    fn parent(&self, node: Node) -> Option<usize> {
        match node {
            Node::Leaf(leaf) => self.leaves[leaf].parent,
            Node::Inner(inner) => self.inners[inner].parent,
        }
    }

    fn set_parent(&mut self, node: Node, parent: usize) {
        match node {
            Node::Leaf(leaf) => self.leaves[leaf].parent = Some(parent),
            Node::Inner(inner) => self.inners[inner].parent = Some(parent),
        }
    }

    /// The visible characters in the nodes left of `node`, on the way up to the root.
    fn visible_left_of(&self, mut node: Node) -> usize {
        let mut total = 0;
        while let Some(parent) = self.parent(node) {
            let children = &self.inners[parent].children;
            total += children
                .iter()
                .take_while(|&&child| child != node)
                .map(|&child| self.visible(child))
                .sum::<usize>();
            node = Node::Inner(parent);
        }
        total
    }

    /// The child of `inner` that holds its visible character number `index`, and that character's number in it.
    fn child_holding(&self, inner: usize, mut index: usize) -> Option<(Node, usize)> {
        for &child in &self.inners[inner].children {
            let visible = self.visible(child);
            if index < visible {
                return Some((child, index));
            }
            index -= visible;
        }
        None
    }

    /// Counts the visible characters of `node` and of every node above it again.
    fn recount_from(&mut self, node: Node) {
        let mut parent = match node {
            Node::Leaf(leaf) => {
                self.leaves[leaf].visible = self.leaves[leaf].runs.iter().map(Run::visible_len).sum();
                self.leaves[leaf].parent
            }
            Node::Inner(inner) => Some(inner),
        };
        while let Some(inner) = parent {
            self.inners[inner].visible = self.inners[inner]
                .children
                .iter()
                .map(|&child| self.visible(child))
                .sum();
            parent = self.inners[inner].parent;
        }
    }

    /// A full leaf gives its back half to a new leaf right after it. Returns the new leaf and how many runs stayed.
    fn split_leaf(&mut self, leaf: usize) -> (usize, usize) {
        let new_leaf = self.leaves.len();
        let kept = self.leaf_len(leaf) / 2;
        let back = self.leaves[leaf].runs.split_off(kept);
        for run in &back {
            self.by_first.insert(run.first, new_leaf);
        }
        let next = self.leaves[leaf].next;
        self.leaves.push(Leaf {
            runs: back,
            visible: 0,
            parent: None,
            prev: Some(leaf),
            next,
        });
        self.leaves[leaf].next = Some(new_leaf);
        if let Some(next) = next {
            self.leaves[next].prev = Some(new_leaf);
        }
        self.attach_after(Node::Leaf(leaf), Node::Leaf(new_leaf));
        self.recount_from(Node::Leaf(leaf));
        self.recount_from(Node::Leaf(new_leaf));
        (new_leaf, kept)
    }

    /// Puts `new` into the parent of `old`, right after it; without a parent, a new root goes above both. A parent
    /// with too many children is split.
    fn attach_after(&mut self, old: Node, new: Node) {
        let Some(parent) = self.parent(old) else {
            let root = self.inners.len();
            self.inners.push(Inner {
                children: vec![old, new],
                visible: 0,
                parent: None,
            });
            self.set_parent(old, root);
            self.set_parent(new, root);
            self.root = Node::Inner(root);
            return;
        };
        self.set_parent(new, parent);
        let children = &mut self.inners[parent].children;
        let position = children
            .iter()
            .position(|&child| child == old)
            .map_or(children.len(), |index| index + 1);
        children.insert(position, new);
        if children.len() > MAX_CHILDREN {
            self.split_inner(parent);
        }
    }

    /// A full inner node gives its back half of children to a new inner node right after it.
    fn split_inner(&mut self, inner: usize) {
        let new_inner = self.inners.len();
        let kept = self.inners[inner].children.len() / 2;
        let back = self.inners[inner].children.split_off(kept);
        for &child in &back {
            self.set_parent(child, new_inner);
        }
        self.inners.push(Inner {
            children: back,
            visible: 0,
            parent: None,
        });
        self.attach_after(Node::Inner(inner), Node::Inner(new_inner));
        self.recount_from(Node::Inner(inner));
        self.recount_from(Node::Inner(new_inner));
    }
}

#[cfg(test)]
pub(super) mod check;
