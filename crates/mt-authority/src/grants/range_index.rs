//! The grant table's **range index** (ADR-022 J row 4, slice WS-A12.2; ADR-002's grant tree as
//! amended; ADR-018 B.2, B.4 step 4): the range parts of the live grants, kept apart from a
//! region's subtree grants, one tree per identity hash of their target objects, ordered by first
//! slot. An access to an object with lent ranges, a structural operation on it and an
//! establishment over its slots find the grants over their own slots in O(log n + m) — m the
//! parts that share a slot with them — where M4's list per identity hash was walked whole at
//! each: as long as the family when every member holds one slot of one Array, 80–101 µs a member
//! at 10 000 members against 15–18 at 2 000 (`family_costs`' `parks` rows; ADR-021's notes of
//! slices P1.1 and P1.2, which located the walk).
//!
//! **The shape.** A treap per identity hash: a binary search tree keyed by `(first slot, lease,
//! part)` — `part` the place of the range among the grant's parts, so that a union of
//! ranges over one object keeps one node per part — whose priorities are a hash of the key, so a
//! tree's shape depends on its keys alone and every run builds the same trees. Each node also
//! keeps the greatest end (`first + len`) in its subtree, which makes the tree an interval tree:
//! the live ranges of one object may overlap — read-only grants overlap freely, and a delegated
//! sub-lease lies inside the lease it is delegated from (§4.15.2) —, so a query cannot stop at the
//! neighbours of its first slot the way A11.1's registration index does (ADR-021 E.4 e; there the
//! valid ranges of an object are pairwise disjoint), and prunes instead every subtree that ends at
//! or before the slots it asks about. A zero-length part is indexed — it counts for its
//! subdivision, B.4 step 4 — and never reported: it shares no slot with anything (§4.13.3).
//!
//! **Allocation-free acceptance and return** (ADR-018 B.3 step 4, B.6; §27.6.8). The nodes of every
//! tree live in one arena, a freed node chained into a free list through its `left` link; the
//! tables' step 2 secures a tree's entry and the arena's room ([`RangeIndex::reserve_tree`],
//! [`RangeIndex::reserve`]), so that [`RangeIndex::insert`] at the acceptance point allocates
//! nothing, and [`RangeIndex::remove`] never does: a return runs inside a settlement. A tree's
//! entry stays when its last part leaves, as the per-hash lists of M4 did, so that a later
//! acceptance over the same object finds it reserved. Once more than half of the entries are of
//! empty trees, step 2 drops these ([`RangeIndex::forget_emptied`]): they would else stay for every
//! object that was ever lent.
//!
//! **No oops.** A node names its grant by lease and part; the grant table confirms a node's target
//! against the grant's coverage, which the tables trace as their roots — the index adds no root,
//! and a collection leaves it as it is (keys hold no address).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::ops::ControlFlow;

use mt_core::LeaseIdx;

use crate::tables::IdHasher;

/// No node: an empty subtree, the end of the free list.
const NIL: u32 = u32::MAX;

/// A node's key: the part's first slot, its grant's lease and its place among the grant's parts.
type Key = (u32, LeaseIdx, u32);

/// One range part of a live grant (see the module documentation).
#[derive(Clone, Copy, Debug)]
pub(crate) struct RangeNode {
    /// The first logical slot of the part (0-based; a named slot `k` is `NAMED_SLOTS + k`,
    /// ADR-018 C.7).
    pub(crate) first: u32,
    /// Its number of slots: 0 is indexed but shares no slot with anything.
    pub(crate) len: u32,
    /// The grant's lease.
    pub(crate) lease: LeaseIdx,
    /// The place of this part in the grant's coverage.
    pub(crate) part: u32,
    /// The treap priority, a hash of the key.
    prio: u32,
    /// The left subtree (smaller keys), or the next free node of a freed one.
    left: u32,
    /// The right subtree (greater keys).
    right: u32,
    /// The greatest `first + len` in the node's subtree.
    max_end: u64,
}

impl RangeNode {
    fn key(&self) -> Key {
        (self.first, self.lease, self.part)
    }

    /// One past the part's last slot.
    pub(crate) fn end(&self) -> u64 {
        u64::from(self.first) + u64::from(self.len)
    }
}

/// The range parts of the live grants by identity hash (see the module documentation).
#[derive(Debug)]
pub(crate) struct RangeIndex {
    /// Each tree's root by the identity hash of its targets (`NIL` once emptied).
    roots: HashMap<u32, u32, BuildHasherDefault<IdHasher>>,
    /// Every tree's nodes, the freed ones chained from `free`.
    nodes: Vec<RangeNode>,
    /// The first freed node, `NIL` when none is free.
    free: u32,
    /// How many nodes are free.
    free_count: usize,
    /// How many parts are indexed.
    live: usize,
    /// How many of `roots` are `NIL`: trees that a plan has secured, or whose last part has left.
    emptied: usize,
}

/// So many entries of empty trees may always stay.
const EMPTIED_KEPT: usize = 64;

impl Default for RangeIndex {
    fn default() -> RangeIndex {
        RangeIndex {
            roots: HashMap::default(),
            nodes: Vec::new(),
            free: NIL,
            free_count: 0,
            live: 0,
            emptied: 0,
        }
    }
}

/// The priority of a node: a hash of its key (splitmix64's finaliser), so that a tree's shape
/// depends on its keys only and is balanced in expectation.
fn priority((first, lease, part): Key) -> u32 {
    let mut x = ((u64::from(lease.slot) << 32) | u64::from(first))
        ^ ((u64::from(lease.generation) << 32) | u64::from(part))
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 32) as u32
}

impl RangeIndex {
    /// How many range parts are indexed.
    pub(crate) fn len(&self) -> usize {
        self.live
    }

    /// Secures the entry of the tree of identity hash `hash` (B.3 step 2), so that an
    /// [`insert`](Self::insert) into it allocates nothing.
    pub(crate) fn reserve_tree(&mut self, hash: u32) {
        self.roots.entry(hash).or_insert_with(|| {
            self.emptied += 1;
            NIL
        });
    }

    /// Drops the entries of the trees that are empty, once they are more than half of all and more
    /// than [`EMPTIED_KEPT`]: in constant time for each part that left. Allocates nothing. For step 2,
    /// before a plan secures its own. Another plan may have secured an entry that goes here and not
    /// be accepted yet; its acceptance makes sure of its entries once more.
    pub(crate) fn forget_emptied(&mut self) {
        if self.emptied > EMPTIED_KEPT.max(self.roots.len() / 2) {
            self.roots.retain(|_, root| *root != NIL);
            self.emptied = 0;
        }
    }

    /// How many trees have an entry, the empty ones among them.
    #[cfg(test)]
    pub(crate) fn entries(&self) -> usize {
        self.roots.len()
    }

    /// Secures room for `parts` more nodes (B.3 step 2), the free ones counted.
    pub(crate) fn reserve(&mut self, parts: usize) {
        self.nodes.reserve(parts.saturating_sub(self.free_count));
    }

    /// Indexes the range part `part` of the grant of `lease`, slots `first..first + len` of an
    /// object of identity hash `hash`. Allocates nothing after [`reserve_tree`](Self::reserve_tree)
    /// and [`reserve`](Self::reserve) secured the tree and the node: the acceptance point's.
    pub(crate) fn insert(&mut self, hash: u32, first: u32, len: u32, lease: LeaseIdx, part: u32) {
        let node = RangeNode {
            first,
            len,
            lease,
            part,
            prio: priority((first, lease, part)),
            left: NIL,
            right: NIL,
            max_end: u64::from(first) + u64::from(len),
        };
        let at = if self.free == NIL {
            let at = u32::try_from(self.nodes.len())
                .ok()
                .filter(|&at| at != NIL)
                .expect("fewer than 2^32 - 1 range parts live at once");
            self.nodes.push(node);
            at
        } else {
            let at = self.free;
            self.free = self.nodes[at as usize].left;
            self.free_count -= 1;
            self.nodes[at as usize] = node;
            at
        };
        let root = self.roots.get(&hash).copied();
        self.emptied -= usize::from(root == Some(NIL));
        let root = self.insert_at(root.unwrap_or(NIL), at);
        // Not by `insert` alone, which makes room for one more also where the key is there.
        match self.roots.get_mut(&hash) {
            Some(entry) => *entry = root,
            None => {
                self.roots.insert(hash, root);
            }
        }
        self.live += 1;
    }

    /// Removes the range part `part` of the grant of `lease` that starts at `first` from the tree
    /// of identity hash `hash`; `false` when it is not indexed. Allocates nothing: a return runs
    /// inside a settlement (B.6, §27.6.8).
    pub(crate) fn remove(&mut self, hash: u32, first: u32, lease: LeaseIdx, part: u32) -> bool {
        let Some(&root) = self.roots.get(&hash) else {
            return false;
        };
        let (root, removed) = self.remove_at(root, (first, lease, part));
        if let Some(entry) = self.roots.get_mut(&hash) {
            *entry = root;
        }
        if removed == NIL {
            return false;
        }
        self.emptied += usize::from(root == NIL);
        let free = self.free;
        let node = &mut self.nodes[removed as usize];
        node.left = free;
        node.right = NIL;
        self.free = removed;
        self.free_count += 1;
        self.live -= 1;
        true
    }

    /// Visits, in key order, the parts of positive length in the tree of identity hash `hash`
    /// that share a slot with `a..b` — `first < b && a < first + len` —, until `f` breaks. Every
    /// subtree that ends at or before `a`, or begins at or after `b`, is pruned: O(log n + m).
    pub(crate) fn visit_overlapping<B>(
        &self,
        hash: u32,
        a: u64,
        b: u64,
        f: &mut impl FnMut(&RangeNode) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match self.roots.get(&hash) {
            Some(&root) if a < b => self.overlapping_at(root, a, b, f),
            _ => ControlFlow::Continue(()),
        }
    }

    fn overlapping_at<B>(
        &self,
        t: u32,
        a: u64,
        b: u64,
        f: &mut impl FnMut(&RangeNode) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        if t == NIL {
            return ControlFlow::Continue(());
        }
        let n = &self.nodes[t as usize];
        if n.max_end <= a {
            return ControlFlow::Continue(());
        }
        self.overlapping_at(n.left, a, b, f)?;
        if u64::from(n.first) >= b {
            return ControlFlow::Continue(());
        }
        if n.len > 0 && n.end() > a {
            f(n)?;
        }
        self.overlapping_at(n.right, a, b, f)
    }

    /// Visits, in key order, the parts of positive length in the tree of identity hash `hash`
    /// whose first slot is `lo` or above, until `f` breaks: O(log n + m).
    pub(crate) fn visit_from<B>(
        &self,
        hash: u32,
        lo: u32,
        f: &mut impl FnMut(&RangeNode) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match self.roots.get(&hash) {
            Some(&root) => self.starting_at(root, lo, f),
            None => ControlFlow::Continue(()),
        }
    }

    fn starting_at<B>(
        &self,
        t: u32,
        lo: u32,
        f: &mut impl FnMut(&RangeNode) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        if t == NIL {
            return ControlFlow::Continue(());
        }
        let n = &self.nodes[t as usize];
        if n.first >= lo {
            self.starting_at(n.left, lo, f)?;
            if n.len > 0 {
                f(n)?;
            }
        }
        self.starting_at(n.right, lo, f)
    }

    /// The greatest end of node `t`'s subtree, recomputed from its own part and its children's.
    fn update(&mut self, t: u32) {
        let n = self.nodes[t as usize];
        let mut max_end = n.end();
        if n.left != NIL {
            max_end = max_end.max(self.nodes[n.left as usize].max_end);
        }
        if n.right != NIL {
            max_end = max_end.max(self.nodes[n.right as usize].max_end);
        }
        self.nodes[t as usize].max_end = max_end;
    }

    /// Splits the subtree `t` into the nodes keyed below `key` and the rest.
    fn split(&mut self, t: u32, key: Key) -> (u32, u32) {
        if t == NIL {
            return (NIL, NIL);
        }
        let n = self.nodes[t as usize];
        if n.key() < key {
            let (l, r) = self.split(n.right, key);
            self.nodes[t as usize].right = l;
            self.update(t);
            (t, r)
        } else {
            let (l, r) = self.split(n.left, key);
            self.nodes[t as usize].left = r;
            self.update(t);
            (l, t)
        }
    }

    /// Joins the subtrees `a` and `b`, every key of `a` below every key of `b`.
    fn merge(&mut self, a: u32, b: u32) -> u32 {
        if a == NIL {
            return b;
        }
        if b == NIL {
            return a;
        }
        if self.nodes[a as usize].prio >= self.nodes[b as usize].prio {
            let r = self.merge(self.nodes[a as usize].right, b);
            self.nodes[a as usize].right = r;
            self.update(a);
            a
        } else {
            let l = self.merge(a, self.nodes[b as usize].left);
            self.nodes[b as usize].left = l;
            self.update(b);
            b
        }
    }

    /// Inserts node `at` into the subtree `t`; answers the subtree's root.
    fn insert_at(&mut self, t: u32, at: u32) -> u32 {
        if t == NIL {
            return at;
        }
        let (node, here) = (self.nodes[at as usize], self.nodes[t as usize]);
        if node.prio > here.prio {
            let (l, r) = self.split(t, node.key());
            self.nodes[at as usize].left = l;
            self.nodes[at as usize].right = r;
            self.update(at);
            return at;
        }
        if node.key() < here.key() {
            let l = self.insert_at(here.left, at);
            self.nodes[t as usize].left = l;
        } else {
            let r = self.insert_at(here.right, at);
            self.nodes[t as usize].right = r;
        }
        self.update(t);
        t
    }

    /// Removes the node keyed `key` from the subtree `t`: the subtree's new root and the removed
    /// node (`NIL` when none has the key).
    fn remove_at(&mut self, t: u32, key: Key) -> (u32, u32) {
        if t == NIL {
            return (NIL, NIL);
        }
        let n = self.nodes[t as usize];
        match key.cmp(&n.key()) {
            Ordering::Equal => (self.merge(n.left, n.right), t),
            Ordering::Less => {
                let (l, removed) = self.remove_at(n.left, key);
                self.nodes[t as usize].left = l;
                if removed != NIL {
                    self.update(t);
                }
                (t, removed)
            }
            Ordering::Greater => {
                let (r, removed) = self.remove_at(n.right, key);
                self.nodes[t as usize].right = r;
                if removed != NIL {
                    self.update(t);
                }
                (t, removed)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deterministic generator for the tests (xorshift64*; std only, ADR-007).
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    /// One indexed part as the model keeps it: `(hash, first, len, lease, part)`.
    type Part = (u32, u32, u32, LeaseIdx, u32);

    impl RangeIndex {
        /// Checks every tree: keys in order, priorities a heap, the greatest ends right; answers
        /// the number of nodes reachable from the roots.
        fn check(&self) -> usize {
            fn walk(
                ix: &RangeIndex,
                t: u32,
                lo: Option<Key>,
                hi: Option<Key>,
                prio: u32,
            ) -> (usize, u64) {
                if t == NIL {
                    return (0, 0);
                }
                let n = ix.nodes[t as usize];
                assert!(lo.is_none_or(|lo| n.key() > lo), "keys in order");
                assert!(hi.is_none_or(|hi| n.key() < hi), "keys in order");
                assert!(n.prio <= prio, "priorities form a heap");
                let (cl, ml) = walk(ix, n.left, lo, Some(n.key()), n.prio);
                let (cr, mr) = walk(ix, n.right, Some(n.key()), hi, n.prio);
                let max_end = n.end().max(ml).max(mr);
                assert_eq!(n.max_end, max_end, "the greatest end of the subtree");
                (1 + cl + cr, max_end)
            }
            let empty = self.roots.values().filter(|&&root| root == NIL).count();
            assert_eq!(self.emptied, empty, "the empty trees counted");
            self.roots
                .values()
                .map(|&root| walk(self, root, None, None, u32::MAX).0)
                .sum()
        }

        fn overlapping(&self, hash: u32, a: u64, b: u64) -> Vec<(u32, u32, LeaseIdx, u32)> {
            let mut seen = Vec::new();
            let _ = self.visit_overlapping(hash, a, b, &mut |n| {
                seen.push((n.first, n.len, n.lease, n.part));
                ControlFlow::<()>::Continue(())
            });
            seen
        }

        fn from(&self, hash: u32, lo: u32) -> Vec<(u32, u32, LeaseIdx, u32)> {
            let mut seen = Vec::new();
            let _ = self.visit_from(hash, lo, &mut |n| {
                seen.push((n.first, n.len, n.lease, n.part));
                ControlFlow::<()>::Continue(())
            });
            seen
        }
    }

    /// The model's answer to `visit_overlapping`, in key order: an empty interval meets nothing.
    fn model_overlapping(
        model: &[Part],
        hash: u32,
        a: u64,
        b: u64,
    ) -> Vec<(u32, u32, LeaseIdx, u32)> {
        let mut out: Vec<_> = model
            .iter()
            .filter(|&&(h, first, len, ..)| {
                h == hash
                    && len > 0
                    && a < b
                    && u64::from(first) < b
                    && a < u64::from(first) + u64::from(len)
            })
            .map(|&(_, first, len, lease, part)| (first, len, lease, part))
            .collect();
        out.sort_by_key(|&(first, _, lease, part)| (first, lease, part));
        out
    }

    #[test]
    fn the_trees_answer_what_a_walk_over_every_part_answers() {
        // Random inserts and removals over a few colliding hashes, overlapping and nested
        // ranges, zero-length parts and named-space parts: after every step the trees keep their
        // invariants and answer each query as a walk over the model does.
        let mut rng = Rng(0x5EED_1234_ABCD_0042);
        let mut index = RangeIndex::default();
        let mut model: Vec<Part> = Vec::new();
        let mut next_lease = 0u32;
        for step in 0..4_000 {
            if model.is_empty() || rng.below(3) != 0 {
                let hash = rng.below(4) as u32;
                let first = if rng.below(10) == 0 {
                    crate::fresh::NAMED_SLOTS + rng.below(8) as u32
                } else {
                    rng.below(200) as u32
                };
                let len = match rng.below(6) {
                    0 => 0,
                    1 => rng.below(150) as u32,
                    _ => 1 + rng.below(4) as u32,
                };
                let lease = LeaseIdx::new(next_lease, rng.below(3) as u32);
                let part = rng.below(3) as u32;
                next_lease += 1;
                index.reserve_tree(hash);
                index.reserve(1);
                index.insert(hash, first, len, lease, part);
                model.push((hash, first, len, lease, part));
            } else {
                let at = rng.below(model.len() as u64) as usize;
                let (hash, first, _, lease, part) = model.swap_remove(at);
                assert!(index.remove(hash, first, lease, part));
                assert!(!index.remove(hash, first, lease, part), "once");
            }
            if step % 37 == 0 {
                assert_eq!(index.check(), model.len());
                assert_eq!(index.len(), model.len());
            }
            let hash = rng.below(5) as u32;
            let a = u64::from(rng.below(220) as u32);
            let b = a + rng.below(30);
            assert_eq!(
                index.overlapping(hash, a, b),
                model_overlapping(&model, hash, a, b),
                "slots {a}..{b} of hash {hash} at step {step}"
            );
            let whole = (0, u64::MAX);
            assert_eq!(
                index.overlapping(hash, whole.0, whole.1),
                model_overlapping(&model, hash, whole.0, whole.1)
            );
            let lo = crate::fresh::NAMED_SLOTS;
            let mut named: Vec<_> = model
                .iter()
                .filter(|&&(h, first, len, ..)| h == hash && len > 0 && first >= lo)
                .map(|&(_, first, len, lease, part)| (first, len, lease, part))
                .collect();
            named.sort_by_key(|&(first, _, lease, part)| (first, lease, part));
            assert_eq!(index.from(hash, lo), named);
        }
        // Every part removed: the trees empty, every node free and reused afterwards.
        for (hash, first, _, lease, part) in model.drain(..) {
            assert!(index.remove(hash, first, lease, part));
        }
        assert_eq!((index.check(), index.len()), (0, 0));
        let nodes = index.nodes.len();
        assert_eq!(index.free_count, nodes);
        index.insert(1, 3, 1, LeaseIdx::new(0, 9), 0);
        assert_eq!(index.nodes.len(), nodes, "a freed node is reused");
        assert_eq!(index.overlapping(1, 3, 4).len(), 1);
    }

    #[test]
    fn a_visit_stops_where_the_visitor_breaks() {
        let mut index = RangeIndex::default();
        for k in 0..10 {
            index.insert(7, k, 1, LeaseIdx::new(k, 0), 0);
        }
        let mut seen = 0;
        let flow = index.visit_overlapping(7, 0, 10, &mut |n| {
            seen += 1;
            if n.first == 3 {
                ControlFlow::Break(n.lease)
            } else {
                ControlFlow::Continue(())
            }
        });
        assert_eq!(flow, ControlFlow::Break(LeaseIdx::new(3, 0)));
        assert_eq!(seen, 4, "in key order, up to the break");
        assert_eq!(index.overlapping(8, 0, 10), [], "another hash's tree");
        assert_eq!(index.overlapping(7, 5, 5), [], "an empty interval");
    }

    #[test]
    fn insertion_after_reservation_and_removal_allocate_nothing() {
        // B.3 step 4 and B.6 (§27.6.8): the acceptance point inserts into reserved room, a
        // return removes inside a settlement.
        let mut index = RangeIndex::default();
        for hash in [1, 2] {
            index.reserve_tree(hash);
        }
        index.reserve(10_000);
        {
            let _zone = mt_core::NoAllocZone::enter();
            for k in 0..10_000u32 {
                index.insert(1 + k % 2, k, 1, LeaseIdx::new(k, 0), 0);
            }
            for k in (0..10_000u32).rev() {
                assert!(index.remove(1 + k % 2, k, LeaseIdx::new(k, 0), 0));
            }
            for k in 0..10_000u32 {
                index.insert(1 + k % 2, k, 1, LeaseIdx::new(k, 1), 0);
            }
        }
        assert_eq!(index.check(), 10_000);
    }

    #[test]
    fn the_entries_of_empty_trees_go_once_they_are_the_greater_part() {
        // An object that was lent once would else keep its entry for the session.
        let mut index = RangeIndex::default();
        let trees = |keep: bool| (0..1_000u32).filter(move |hash| (hash % 10 == 0) == keep);
        for hash in 0..1_000 {
            index.reserve_tree(hash);
            index.reserve(1);
            index.insert(hash, hash, 1, LeaseIdx::new(hash, 0), 0);
        }
        for hash in trees(false) {
            assert!(index.remove(hash, hash, LeaseIdx::new(hash, 0), 0));
        }
        assert_eq!((index.check(), index.entries()), (100, 1_000));
        index.forget_emptied();
        assert_eq!((index.check(), index.entries()), (100, 100));
        for hash in trees(true) {
            let part = (hash, 1, LeaseIdx::new(hash, 0), 0);
            assert_eq!(index.overlapping(hash, 0, 1_000), [part]);
        }
        // A few may stay, and as many as there are others.
        for (secured, entries) in [(64, 164), (100, 200), (101, 100)] {
            (2_000..2_000 + secured).for_each(|hash| index.reserve_tree(hash));
            index.forget_emptied();
            assert_eq!((index.check(), index.entries()), (100, entries));
        }
    }

    #[test]
    fn ten_thousand_unit_ranges_of_one_object_are_found_in_logarithmic_depth() {
        // ADR-022 J row 4: `parks`' shape — one unit range per member over one Array, installed
        // in slot order and returned in slot order — keeps the tree shallow, so a member's access
        // visits a few dozen nodes, not the family.
        let mut index = RangeIndex::default();
        let k = 10_000u32;
        for j in 0..k {
            index.insert(0xAB, j, 1, LeaseIdx::new(j, 0), 0);
        }
        fn depth(ix: &RangeIndex, t: u32) -> usize {
            if t == NIL {
                0
            } else {
                let n = ix.nodes[t as usize];
                1 + depth(ix, n.left).max(depth(ix, n.right))
            }
        }
        let root = index.roots[&0xAB];
        let d = depth(&index, root);
        assert!(d <= 64, "depth {d} for {k} parts");
        let mut visited = 0;
        let _ = index.visit_overlapping(0xAB, 4_321, 4_322, &mut |n| {
            visited += 1;
            assert_eq!(n.first, 4_321);
            ControlFlow::<()>::Continue(())
        });
        assert_eq!(visited, 1);
        for j in 0..k {
            assert!(index.remove(0xAB, j, LeaseIdx::new(j, 0), 0));
        }
        assert_eq!(index.check(), 0);
    }
}
