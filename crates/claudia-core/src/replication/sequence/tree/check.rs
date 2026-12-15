//! The rules a run tree keeps, checked by the tests after every change.

use super::{MAX_CHILDREN, MAX_RUNS, Node, Run, RunTree};

impl RunTree {
    /// Panics on the first broken rule: counts, parents, sizes, leaf links, the map of first dots, the run count and
    /// the bound on the depth.
    pub(in crate::replication::sequence) fn check(&self) {
        let mut leaves = Vec::new();
        self.check_node(self.root, &mut leaves);
        let mut linked = vec![0];
        while let Some(next) = self.leaves[linked[linked.len() - 1]].next {
            assert_eq!(
                self.leaves[next].prev,
                linked.last().copied(),
                "the link back from leaf {next}"
            );
            linked.push(next);
        }
        assert_eq!(linked, leaves, "the leaf links follow the tree");
        let mut runs = 0;
        for &leaf in &leaves {
            for run in &self.leaves[leaf].runs {
                assert_eq!(
                    self.by_first.get(&run.first),
                    Some(&leaf),
                    "the leaf of {:?}",
                    run.first
                );
                runs += 1;
            }
        }
        assert_eq!(self.by_first.len(), runs, "the map of first dots");
        assert!(
            self.depth() <= depth_bound(runs),
            "depth {} for {runs} runs",
            self.depth()
        );
    }

    /// How many runs the tree holds.
    pub(in crate::replication::sequence) fn run_count(&self) -> usize {
        self.by_first.len()
    }

    /// The levels from the root down to the leaves: 1 when the root is a leaf.
    pub(in crate::replication::sequence) fn depth(&self) -> usize {
        let mut depth = 1;
        let mut node = self.root;
        while let Node::Inner(inner) = node {
            node = self.inners[inner].children[0];
            depth += 1;
        }
        depth
    }

    /// Checks `node` and the nodes below it, adds its leaves to `leaves` in order, and returns its visible count.
    fn check_node(&self, node: Node, leaves: &mut Vec<usize>) -> usize {
        match node {
            Node::Leaf(leaf) => {
                let runs = &self.leaves[leaf].runs;
                assert!(runs.len() <= MAX_RUNS, "leaf {leaf} is too full");
                assert!(!runs.is_empty() || self.by_first.is_empty(), "leaf {leaf} is empty");
                leaves.push(leaf);
                let visible = runs.iter().map(Run::visible_len).sum();
                assert_eq!(self.leaves[leaf].visible, visible, "the count of leaf {leaf}");
                visible
            }
            Node::Inner(inner) => {
                let children = &self.inners[inner].children;
                assert!(children.len() <= MAX_CHILDREN, "inner node {inner} is too full");
                if node != self.root {
                    assert!(
                        children.len() >= MAX_CHILDREN / 2,
                        "inner node {inner} is less than half full"
                    );
                }
                let mut visible = 0;
                for &child in children {
                    assert_eq!(self.parent(child), Some(inner), "the parent of {child:?}");
                    visible += self.check_node(child, leaves);
                }
                assert_eq!(self.inners[inner].visible, visible, "the count of inner node {inner}");
                visible
            }
        }
    }
}

/// The greatest depth a tree of `runs` runs may have: 2 + log(runs) to the base `MAX_CHILDREN / 2`, rounded down.
pub(in crate::replication::sequence) fn depth_bound(runs: usize) -> usize {
    let mut bound = 2;
    let mut reach = MAX_CHILDREN / 2;
    while reach <= runs {
        bound += 1;
        reach *= MAX_CHILDREN / 2;
    }
    bound
}
