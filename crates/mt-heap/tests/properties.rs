//! Property suite ported from `spikes/toy-heap` into production shape: fuzzed object graphs with
//! a shadow model across collections and save/restore at other bases, identity-hash and ID
//! stability (§2.1, §2.2), the Feistel bijection, ID exhaustion, order-free IDs, per-attempt
//! chunks (ADR-006 hook 11), `Roots` rewriting, weak slots — since slice WS-W2.1 under the weak
//! policy (ADR-023 B.2, D.6): the policy table under a policy function standing for the tables,
//! the owners traced inside attempts, the load's strong treatment —, ephemerons since slice
//! WS-W2.2 (ADR-023 D.1, D.4, D.6: the cases of the fixpoint, a chain deferred and released once
//! per link, the fixpoint against a model of reachability over random graphs, the ephemeron roots'
//! interface under a stand-in holder, kind 5 through save and load), since slice WS-W2.3 the
//! symbol table weak on allocations and compacted in its order (ADR-023 D.3, D.6), value
//! completion, gc_stress and image corruption (ADR-005).

use std::collections::{HashMap, HashSet};

use mt_core::{
    AllocationClass, AttemptId, Branch, ClassIndex, Format, ObjectId, Oop, Tag, WorkerId,
};
use mt_heap::symbols::{SymbolCounts, places};
use mt_heap::{
    AllocError, AllocRequest, AttemptError, AttemptOwner, ClassRecord, CollectionHooks, Heap,
    HeapConfig, ImageError, ImageMeta, ImmediateClasses, RootSet, Roots, SPACE_STRIDE, TagCensus,
    Visit, WeakPolicy, WeakTreatment, feistel48, feistel48_inverse, mix64, reserved_treatment,
};

const BASE_A: u64 = 0x0000_1000_0000_0000;
const BASE_B: u64 = 0x0000_7F00_0000_0000;
const W0: WorkerId = WorkerId(0);
const W1: WorkerId = WorkerId(1);

/// The semispace reservation of the suite's own heaps — [`heap`]'s, the chunk table's test's, and
/// the fuzz's and the restore test's loads — in words: 128 MiB, about nine times the largest
/// graph's live words (the fuzz's million objects under `--release`, 1.8 million words at its
/// end), where it was the default's 2 GiB (slice WS-K21). On macOS a heap made after another was
/// dropped reuses the freed blocks, whose zeroed allocation the allocator clears in full, so every
/// such heap of the default's made its 4 GiB resident — [`at_every_count`] makes four in turn —,
/// and the suite peaked at 76.6 GB under cargo's 16 test threads, 9.0 GB at one. The chunk sizes
/// are the same at either reservation (`max_words / 64` is past `CHUNK_WORDS` at both).
const MAX_WORDS: usize = 1 << 24;

fn class(i: u32) -> ClassIndex {
    ClassIndex::new(i).unwrap()
}

thread_local! {
    /// The copy threads of every heap this thread's test builds (ADR-032 G.4; [`at_every_count`]).
    static COPIES: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
}

/// The copy threads of the heaps the running test builds, created with each heap.
fn copies() -> u32 {
    COPIES.with(std::cell::Cell::get)
}

/// The test knob that sets [`at_every_count`]'s thread counts (the test's own variable; the
/// library reads none, ADR-032 A.6): a comma-separated list, such as G.4's `1,4,8,15,63,127` on the
/// owner's machines (slice WS-R1P.2).
const COUNTS_KNOB: &str = "MT_COPY_COUNTS";

/// The thread counts of [`at_every_count`]: the release machine's, 1, 4, 8 and 15, or those
/// [`COUNTS_KNOB`] lists.
fn counts() -> Vec<u32> {
    let Ok(list) = std::env::var(COUNTS_KNOB) else {
        return vec![1, 4, 8, 15];
    };
    let counts: Vec<u32> = list
        .split(',')
        .map(|n| match n.trim().parse() {
            Ok(n) if (1..=mt_heap::MAX_COPY_THREADS).contains(&n) => n,
            _ => panic!("{COUNTS_KNOB}: {n:?} is not a thread count from 1 to 4096"),
        })
        .collect();
    assert!(!counts.is_empty(), "{COUNTS_KNOB} lists no count");
    counts
}

/// ADR-032 G.4 (slice WS-R1P.1): runs `body` once for each of the release machine's thread counts,
/// 1, 4, 8 and 15 — or those `MT_COPY_COUNTS` lists ([`counts`]; slice WS-R1P.2) —, every heap it
/// builds copying with that many threads, its copy threads created with it (`mt-heap` reads no
/// environment variable, A.6: the test sets the count).
fn at_every_count(body: impl Fn()) {
    for n in counts() {
        COPIES.with(|c| c.set(n));
        body();
    }
    COPIES.with(|c| c.set(1));
}

fn heap(seed: u64, workers: u32) -> Heap {
    Heap::new(HeapConfig {
        base: BASE_A,
        initial_words: 1 << 16,
        max_words: MAX_WORDS,
        workers,
        id_key: mix64(seed),
        copy_threads: copies(),
        copy_threads_at_live_words: 0,
        ..HeapConfig::default()
    })
}

fn record(format: Format, branch: Branch, size: u32) -> ClassRecord {
    ClassRecord {
        name_symbol: Oop::NULL,
        class_object: Oop::NULL,
        format,
        branch,
        instance_size: size,
        superclass: None,
        descriptor: None,
    }
}

/// splitmix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix64(self.0)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// Shadow of one object; model references in `data` are `(index + 1) << 3`.
#[derive(Clone)]
struct MObj {
    class: u32,
    format: Format,
    hash: u32,
    id: Option<ObjectId>,
    data: Vec<u64>,
    bytes: Vec<u8>,
}

/// Random graph driver: `roots[k]` always mirrors `model[root_models[k]]`.
struct Fuzz {
    rng: Rng,
    model: Vec<MObj>,
    root_models: Vec<usize>,
    roots: RootSet,
    /// Every ID ever issued in the run (survives the death of its object).
    issued: HashSet<u64>,
}

impl Fuzz {
    fn new(seed: u64) -> Fuzz {
        Fuzz {
            rng: Rng(seed),
            model: Vec::new(),
            root_models: Vec::new(),
            roots: RootSet::new(),
            issued: HashSet::new(),
        }
    }

    fn mref(m: usize) -> u64 {
        (m as u64 + 1) << 3
    }

    /// `n` objects (5 % word, 5 % byte objects) whose slots mix nil, SmallIntegers and references
    /// to current roots; `garbage_percent` of them stay unrooted.
    fn grow(&mut self, heap: &mut Heap, worker: WorkerId, n: usize, garbage_percent: u64) {
        for _ in 0..n {
            let format = match self.rng.below(20) {
                0 => Format::Words,
                1 => Format::Bytes,
                _ => Format::Pointers,
            };
            let len = if format == Format::Pointers {
                self.rng.below(7) as usize
            } else {
                1 + self.rng.below(12) as usize
            };
            let class = self.rng.below(1000) as u32;
            let r = heap
                .alloc(
                    worker,
                    &mut self.roots,
                    AllocRequest::new(ClassIndex::new(class).unwrap(), format, len),
                )
                .unwrap();
            let (mut data, mut bytes) = (Vec::new(), Vec::new());
            for i in 0..len {
                match format {
                    Format::Bytes => {
                        let b = self.rng.next() as u8;
                        heap.set_byte(r, i, b);
                        bytes.push(b);
                    }
                    Format::Words => {
                        let v = self.rng.next();
                        heap.set_word(r, i, v);
                        data.push(v);
                    }
                    _ => {
                        let (hw, mw) = match self.rng.below(10) {
                            0..=3 => (heap.nil(), 0),
                            4..=6 => {
                                let v =
                                    Oop::small_integer((self.rng.next() >> 24) as i64 - (1 << 39))
                                        .unwrap();
                                (v, v.raw())
                            }
                            _ if self.roots.is_empty() => (heap.nil(), 0),
                            _ => {
                                let k = self.rng.below(self.roots.len() as u64) as usize;
                                (self.roots[k], Self::mref(self.root_models[k]))
                            }
                        };
                        heap.set_slot(r, i, hw);
                        data.push(mw);
                    }
                }
            }
            self.model.push(MObj {
                class,
                format,
                hash: heap.ident_hash(r),
                id: None,
                data,
                bytes,
            });
            if !self.rng.chance(garbage_percent) {
                self.roots.push(r);
                self.root_models.push(self.model.len() - 1);
            }
        }
    }

    /// `n` random stores into rooted pointer objects (cycles and back edges).
    fn mutate(&mut self, heap: &mut Heap, n: usize) {
        for _ in 0..n {
            if self.roots.is_empty() {
                return;
            }
            let k = self.rng.below(self.roots.len() as u64) as usize;
            let (r, m) = (self.roots[k], self.root_models[k]);
            if self.model[m].format != Format::Pointers || self.model[m].data.is_empty() {
                continue;
            }
            let i = self.rng.below(self.model[m].data.len() as u64) as usize;
            let (hw, mw) = if self.rng.chance(70) {
                let t = self.rng.below(self.roots.len() as u64) as usize;
                (self.roots[t], Self::mref(self.root_models[t]))
            } else {
                let v = Oop::small_integer(self.rng.below(1 << 40) as i64 - (1 << 39)).unwrap();
                (v, v.raw())
            };
            heap.set_slot(r, i, hw);
            self.model[m].data[i] = mw;
        }
    }

    fn drop_roots(&mut self, percent: u64) {
        let mut k = 0;
        while k < self.roots.len() {
            if self.rng.chance(percent) {
                self.roots.swap_remove(k);
                self.root_models.swap_remove(k);
            } else {
                k += 1;
            }
        }
    }

    /// IDs for about `percent` of the roots: a repeat answers the same ID, a first request an ID
    /// never issued before in this run, and the top 16 bits are zero.
    fn take_ids(&mut self, heap: &mut Heap, worker: WorkerId, percent: u64) {
        for k in 0..self.roots.len() {
            if !self.rng.chance(percent) {
                continue;
            }
            let id = heap.object_id(worker, self.roots[k]).unwrap();
            assert_eq!(id.reserved(), 0, "top 16 bits of an ID must be zero");
            let m = &mut self.model[self.root_models[k]];
            match m.id {
                Some(old) => assert_eq!(old, id, "ID changed"),
                None => {
                    assert!(self.issued.insert(id.raw()), "ID {id:?} issued twice");
                    m.id = Some(id);
                }
            }
        }
    }

    /// Deep comparison of everything reachable: header fields, hash, ID, contents and graph
    /// shape (a bijection between live heap objects and reachable model objects). Returns the
    /// number of reachable objects with an ID.
    fn check(&self, heap: &Heap) -> usize {
        let mut seen: HashMap<Oop, usize> = HashMap::new();
        let mut seen_m = vec![Oop::NULL; self.model.len()];
        let mut stack: Vec<(Oop, usize)> = self
            .roots
            .iter()
            .copied()
            .zip(self.root_models.iter().copied())
            .collect();
        let mut with_id = 0;
        while let Some((r, m)) = stack.pop() {
            if let Some(&pm) = seen.get(&r) {
                assert_eq!(pm, m, "{r:?} stands for two model objects");
                continue;
            }
            assert!(seen_m[m].is_null(), "model object {m} has two heap objects");
            assert!(heap.contains(r), "{r:?} is not in the active space");
            seen.insert(r, m);
            seen_m[m] = r;
            let mo = &self.model[m];
            let h0 = heap.header0(r);
            assert_eq!(
                (h0.class_index().get(), h0.format(), h0.branch()),
                (mo.class, Some(mo.format), Branch::Identity),
                "header of {m}"
            );
            assert_eq!(
                heap.len(r),
                mo.data.len().max(mo.bytes.len()),
                "length of {m}"
            );
            assert_eq!(h0.has_id(), mo.id.is_some(), "HAS_ID of {m}");
            assert_eq!(heap.ident_hash(r), mo.hash, "hash of {m} changed");
            assert_eq!(heap.peek_id(r), mo.id, "ID of {m}");
            assert_eq!(heap.attempt_of(r), None);
            with_id += mo.id.is_some() as usize;
            match mo.format {
                Format::Bytes => assert_eq!(heap.bytes(r), &mo.bytes[..], "bytes of {m}"),
                Format::Words => (0..mo.data.len())
                    .for_each(|i| assert_eq!(heap.word(r, i), mo.data[i], "word {i} of {m}")),
                _ => {
                    for (i, &mw) in mo.data.iter().enumerate() {
                        let hw = heap.slot(r, i);
                        if mw == 0 {
                            assert_eq!(hw, heap.nil(), "slot {i} of {m} should be nil");
                        } else if Oop::from_raw(mw).is_small_integer() {
                            assert_eq!(hw.raw(), mw, "slot {i} of {m}");
                        } else {
                            assert!(hw.is_reference(), "slot {i} of {m} lost its reference");
                            stack.push((hw, (mw >> 3) as usize - 1));
                        }
                    }
                }
            }
        }
        with_id
    }

    fn roots_dyn(&mut self) -> [&mut dyn Roots; 1] {
        [&mut self.roots]
    }
}

/// Alternating growth, mutation, ID requests, root drops, two collections and (every second
/// round) save/restore at a new base; the model is deep-compared after every step.
fn fuzz(seed: u64, total: usize, rounds: usize, gc_stress: bool) -> Fuzz {
    // One handle per worker thread since M2 slice 2: a second handle on this thread could not
    // park for the collections the first one leads, so the fuzz drives worker 0 alone.
    let mut heap = heap(seed, 1);
    heap.set_gc_stress(gc_stress);
    let mut fz = Fuzz::new(seed);
    let (mut collections, mut pause) = (0, std::time::Duration::ZERO);
    for round in 0..rounds {
        let worker = W0;
        fz.grow(&mut heap, worker, total / rounds, 25);
        fz.mutate(&mut heap, total / rounds / 2);
        fz.take_ids(&mut heap, worker, [0, 1, 10, 100][round % 4]);
        fz.check(&heap);
        fz.drop_roots(30);
        fz.check(&heap);
        heap.collect(&mut fz.roots_dyn());
        let with_id = fz.check(&heap);
        assert_eq!(
            heap.id_count(),
            with_id,
            "IdTable keeps entries for dead objects"
        );
        heap.collect(&mut fz.roots_dyn());
        assert_eq!(fz.check(&heap), with_id);
        if round % 2 == 1 {
            let image = heap
                .save(&mut fz.roots_dyn(), &ImageMeta::default())
                .unwrap();
            let loaded =
                Heap::load_with(&image, BASE_B + round as u64 * 2 * SPACE_STRIDE, MAX_WORDS)
                    .unwrap();
            let restored = loaded.heap;
            restored.set_gc_stress(gc_stress);
            assert_ne!(restored.base(), heap.base());
            fz.roots = RootSet { oops: loaded.roots };
            assert_eq!(fz.check(&restored), with_id);
            assert_eq!(restored.id_count(), with_id);
            assert_eq!(restored.id_generator(), heap.id_generator());
            assert_eq!(restored.hash_stream_state(W0), heap.hash_stream_state(W0));
            collections += heap.stats().collections;
            pause += heap.stats().total_pause;
            heap = restored;
        }
    }
    assert!(fz.issued.iter().all(|id| id >> 48 == 0));
    assert!(fz.issued.len() > total / 20, "the fuzz did exercise IDs");
    assert_eq!(heap.stats().discarded_refs_cleared, 0);
    collections += heap.stats().collections;
    pause += heap.stats().total_pause;
    eprintln!(
        "fuzz seed {seed}: {} objects, {} IDs issued, {} live roots, {rounds} rounds, {collections} collections, {pause:?} total pause",
        fz.model.len(),
        fz.issued.len(),
        fz.roots.len()
    );
    fz
}

#[test]
fn fuzz_10k_graphs() {
    at_every_count(|| {
        for seed in 1..=6 {
            fuzz(seed, 10_000, 8, false);
        }
    });
}

#[test]
fn fuzz_100k_graph() {
    at_every_count(|| {
        fuzz(77, 100_000, 10, false);
    });
}

#[test]
fn fuzz_1m_graph() {
    // The full million runs in release (the gate `scripts/check.sh` tests in debug, where this
    // run alone would take ten seconds).
    fuzz(
        99,
        if cfg!(debug_assertions) {
            250_000
        } else {
            1_000_000
        },
        10,
        false,
    );
}

#[test]
fn fuzz_under_gc_stress_collects_at_every_allocation() {
    at_every_count(|| {
        let fz = fuzz(5, 1_500, 4, true);
        assert!(fz.model.len() >= 1_500);
    });
}

#[test]
fn feistel_is_a_bijection_on_2p20_consecutive_inputs() {
    let key = 0x0123_4567_89AB_CDEF;
    let mut seen = HashSet::with_capacity(1 << 20);
    for x in (0..1u64 << 20).chain(ObjectId::COUNTER_LIMIT - 1000..ObjectId::COUNTER_LIMIT) {
        let y = feistel48(key, x);
        assert!(y < ObjectId::COUNTER_LIMIT, "top 16 bits must be zero");
        assert!(seen.insert(y), "collision at {x}");
        assert_eq!(feistel48_inverse(key, y), x);
    }
    assert_ne!(feistel48(key, 1), feistel48(key ^ 1, 1), "the key matters");
}

/// Spearman rank correlation of two equally long samples without ties.
fn spearman(xs: &[u64], ys: &[u64]) -> f64 {
    let n = xs.len();
    let ranks = |v: &[u64]| {
        let mut idx: Vec<usize> = (0..n).collect();
        idx.sort_by_key(|&i| v[i]);
        let mut r = vec![0f64; n];
        idx.iter()
            .enumerate()
            .for_each(|(rank, &i)| r[i] = rank as f64);
        r
    };
    let d2: f64 = ranks(xs)
        .iter()
        .zip(ranks(ys))
        .map(|(a, b)| (a - b) * (a - b))
        .sum();
    1.0 - 6.0 * d2 / (n as f64 * (n as f64 * n as f64 - 1.0))
}

#[test]
fn ids_carry_no_allocation_order() {
    at_every_count(|| {
        let mut heap = heap(0xC0FFEE, 1);
        let mut roots = RootSet::new();
        let (mut order, mut ids) = (Vec::new(), Vec::new());
        for i in 0..100_000u64 {
            let r = heap
                .alloc(W0, &mut roots, AllocRequest::pointers(class(1), 1))
                .unwrap();
            roots.push(r);
            let id = heap.object_id(W0, r).unwrap();
            assert_eq!(id.reserved(), 0);
            order.push(i);
            ids.push(id.raw());
        }
        assert_eq!(
            ids.iter().collect::<HashSet<_>>().len(),
            ids.len(),
            "IDs unique"
        );
        let rho = spearman(&order, &ids);
        eprintln!("Spearman rho(allocation order, ID) over 100 k objects = {rho:+.5}");
        assert!(rho.abs() < 0.05, "Spearman rho = {rho}");
    });
}

#[test]
fn exhaustion_is_an_error_not_a_wrap() {
    at_every_count(|| {
        let mut heap = heap(42, 2);
        heap.advance_id_high_water_mark(ObjectId::COUNTER_LIMIT - 1500); // one full block, one short
        let mut roots = RootSet::new();
        let mut issued = HashSet::new();
        for _ in 0..1500 {
            let r = heap
                .alloc(W0, &mut roots, AllocRequest::pointers(class(1), 0))
                .unwrap();
            roots.push(r);
            let id = heap.object_id(W0, r).unwrap();
            assert!(id.reserved() == 0 && issued.insert(id));
        }
        let mut other = heap.shared().clone().attach(W1);
        let r = other
            .alloc(W1, &mut roots, AllocRequest::pointers(class(1), 0))
            .unwrap();
        assert_eq!(heap.object_id(W0, r), Err(mt_heap::IdExhausted));
        assert_eq!(
            other.object_id(W1, r),
            Err(mt_heap::IdExhausted),
            "every worker is exhausted"
        );
        drop(other);
        assert_eq!(
            (
                heap.id_generator().high_water_mark(),
                heap.has_id(r),
                heap.peek_id(r)
            ),
            (ObjectId::COUNTER_LIMIT, false, None),
            "no wrap, no trace"
        );
        let existing = roots[7];
        assert_eq!(
            heap.object_id(W0, existing),
            Ok(heap.peek_id(existing).unwrap()),
            "old IDs still answer"
        );
    });
}

#[test]
fn hash_stream_is_address_independent_and_per_worker() {
    at_every_count(|| {
        let mut a = heap(7, 2);
        let mut a1 = a.shared().clone().attach(W1);
        let mut b = Heap::new(HeapConfig {
            base: BASE_B,
            ..*a.config()
        });
        let mut roots = RootSet::new();
        for i in 0..1000 {
            let ra = a
                .alloc(W0, &mut roots, AllocRequest::pointers(class(1), i % 3))
                .unwrap();
            let rb = b
                .alloc(
                    W0,
                    &mut roots,
                    AllocRequest::pointers(class(1), (i + 1) % 5),
                )
                .unwrap();
            assert_ne!(ra, rb, "different addresses");
            assert_eq!(
                a.ident_hash(ra),
                b.ident_hash(rb),
                "same stream position, same hash"
            );
            let rw = a1
                .alloc(W1, &mut roots, AllocRequest::pointers(class(1), 0))
                .unwrap();
            assert_ne!(
                a.ident_hash(rw),
                a.ident_hash(ra),
                "workers have independent streams"
            );
            roots.clear();
        }
    });
}

#[test]
fn ids_are_never_reissued_after_death_and_dead_entries_leave_the_table() {
    at_every_count(|| {
        let mut heap = heap(99, 1);
        let mut roots = RootSet::new();
        let mut issued = HashSet::new();
        for round in 0..20 {
            for _ in 0..500 {
                let r = heap
                    .alloc(W0, &mut roots, AllocRequest::pointers(class(1), 2))
                    .unwrap();
                roots.push(r);
                assert!(
                    issued.insert(heap.object_id(W0, r).unwrap()),
                    "re-issued ID"
                );
            }
            assert_eq!(heap.id_count(), 500 * (round % 2 + 1));
            if round % 2 == 1 {
                roots.clear(); // everything dies
            }
            heap.collect(&mut [&mut roots]);
            assert_eq!(
                heap.id_count(),
                roots.len(),
                "IdTable holds exactly the live ID'd objects"
            );
        }
        assert_eq!(issued.len(), 10_000);
    });
}

#[test]
fn restore_at_a_different_base_is_identical_up_to_relocation() {
    at_every_count(|| {
        let mut heap = heap(0x5EED, 2);
        let mut fz = Fuzz::new(5);
        fz.grow(&mut heap, W0, 20_000, 20);
        fz.mutate(&mut heap, 5_000);
        // Worker 1 takes the IDs through its own handle, then leaves; its stream is saved too.
        let mut h1 = heap.shared().clone().attach(W1);
        fz.take_ids(&mut h1, W1, 50);
        drop(h1);
        let image = heap
            .save(&mut fz.roots_dyn(), &ImageMeta::default())
            .unwrap();
        let with_id = fz.check(&heap);
        let loaded = Heap::load_with(&image, BASE_B, MAX_WORDS).unwrap();
        let mut restored = loaded.heap;
        let saved_roots = std::mem::replace(&mut fz.roots, RootSet { oops: loaded.roots });
        assert_eq!(fz.check(&restored), with_id);
        assert_eq!(restored.used_words(), heap.used_words());
        assert_eq!(restored.chunks().len(), heap.chunks().len());
        let (ba, bb) = (heap.base(), restored.base());
        for (ca, cb) in heap.chunks().iter().zip(restored.chunks()) {
            assert_eq!(
                (ca.start, ca.top, ca.attempt),
                (cb.start, cb.top, cb.attempt)
            );
            for (&a, &b) in saved_roots.iter().zip(fz.roots.iter()) {
                assert_eq!(a.raw() - ba, b.raw() - bb);
            }
            for (&a, &b) in heap.raw_words()[ca.start..ca.top]
                .iter()
                .zip(&restored.raw_words()[cb.start..cb.top])
            {
                let (oa, ob) = (Oop::from_raw(a), Oop::from_raw(b));
                assert!(
                    a == b || (oa.is_reference() && ob.is_reference() && a - ba == b - bb),
                    "{a:#x} vs {b:#x}"
                );
            }
        }
        assert_eq!(
            (
                restored.id_generator(),
                restored.hash_stream_state(W0),
                restored.hash_stream_state(W1)
            ),
            (
                heap.id_generator(),
                heap.hash_stream_state(W0),
                heap.hash_stream_state(W1)
            )
        );
        // Worker 1 used part of a block; the remainder is abandoned: the next counter value in the
        // restored heap is at or beyond the saved high-water mark, never a reused one.
        let r = restored
            .alloc(W0, &mut fz.roots, AllocRequest::pointers(class(1), 0))
            .unwrap();
        let id = restored.object_id(W0, r).unwrap();
        assert!(
            feistel48_inverse(restored.id_generator().key(), id.counter())
                >= heap.id_generator().high_water_mark()
        );
        assert!(!fz.issued.contains(&id.raw()));
    });
}

#[test]
fn corrupt_images_are_rejected_without_panicking() {
    let mut heap = heap(11, 1);
    let mut fz = Fuzz::new(11);
    fz.grow(&mut heap, W0, 300, 20);
    fz.mutate(&mut heap, 100);
    fz.take_ids(&mut heap, W0, 50);
    let image = heap
        .save(
            &mut fz.roots_dyn(),
            &ImageMeta {
                bytecode_version: 3,
                corpus_content_hash: [7; 32],
                flags: 1,
            },
        )
        .unwrap();
    let ok = Heap::load_with(&image, BASE_B, 1 << 20).unwrap();
    assert_eq!(
        ok.meta,
        ImageMeta {
            bytecode_version: 3,
            corpus_content_hash: [7; 32],
            flags: 1
        }
    );
    assert_eq!(ok.heap.hash_salt(), heap.hash_salt());
    assert_eq!(
        Heap::load_with(&image[8..], BASE_B, 1 << 20).err(),
        Some(ImageError::BadMagic)
    );
    assert_eq!(
        Heap::load(
            &[
                image[..8].to_vec(),
                9u64.to_le_bytes().to_vec(),
                image[16..].to_vec()
            ]
            .concat(),
            BASE_B
        )
        .err(),
        Some(ImageError::UnsupportedVersion(9))
    );
    for cut in (0..image.len()).step_by(8).chain([image.len() - 1]) {
        assert!(
            Heap::load_with(&image[..cut], BASE_B, 1 << 20).is_err(),
            "truncated at {cut} loads"
        );
    }
    assert!(
        Heap::load_with(&[&image[..], &[0; 8]].concat(), BASE_B, 1 << 20).is_err(),
        "trailing bytes"
    );
    // Every word flipped in turn: rejected or loaded consistently, never a panic. Plain word and
    // byte objects, hash fields and the builder's header fields may legitimately absorb a flip.
    let (mut rejected, mut accepted) = (0, 0);
    for pos in (0..image.len()).step_by(8) {
        for bit in [0, 3, 17, 40, 63] {
            let mut bad = image.clone();
            bad[pos + bit / 8] ^= 1 << (bit % 8);
            match Heap::load_with(&bad, BASE_B, 1 << 20) {
                Ok(_) => accepted += 1,
                Err(_) => rejected += 1,
            }
        }
    }
    eprintln!("corruption sweep: {rejected} rejected, {accepted} absorbed");
    assert!(rejected > 1000);
    // Targeted corruptions that must be rejected: the saved base, the nil root, the chunk
    // directory, collector bits and an unassigned format in the first object's header.
    let metadata = 80 + 3 * 24;
    let heap_segment =
        u64::from_le_bytes(image[80 + 24 + 8..80 + 24 + 16].try_into().unwrap()) as usize;
    let first_header = heap_segment
        + 8
        + 16 * u64::from_le_bytes(image[heap_segment..heap_segment + 8].try_into().unwrap())
            as usize;
    for (offset, bit, what) in [
        (metadata, 0, "misaligned base"),
        (metadata, 40, "base moved"),
        (metadata + 8, 3, "nil root"),
        (heap_segment + 16, 0, "chunk top"),
        (first_header, 1, "FORWARDED"),
        (
            first_header,
            0,
            "the GC mark, which a copy reads as a key's waiters (ADR-023 D.1)",
        ),
        (first_header, 13, "format"),
    ] {
        let mut bad = image.clone();
        bad[offset + bit / 8] ^= 1 << (bit % 8);
        assert!(
            matches!(
                Heap::load_with(&bad, BASE_B, 1 << 20),
                Err(ImageError::Corrupt(_))
            ),
            "{what} should be rejected"
        );
    }
}

#[test]
fn attempt_chunks_discard_reclaims_exactly_the_discarded_objects() {
    at_every_count(|| {
        let mut heap = heap(3, 2);
        let mut roots = RootSet::new();
        let alloc = |heap: &mut Heap, roots: &mut RootSet, w: WorkerId, n: usize| -> Vec<Oop> {
            (0..n)
                .map(|_| {
                    let r = heap
                        .alloc(w, roots, AllocRequest::pointers(class(2), 1))
                        .unwrap();
                    roots.push(r);
                    r
                })
                .collect()
        };
        let collected = |heap: &mut Heap, roots: &mut RootSet| {
            let before = heap.stats().objects_copied;
            heap.collect(&mut [roots]);
            heap.stats().objects_copied - before
        };
        let a = alloc(&mut heap, &mut roots, W0, 100);
        heap.begin_attempt(W0, AttemptId(1));
        assert_eq!(
            heap.end_attempt(W0, AttemptId(2)),
            Err(AttemptError::NotCurrent(W0))
        );
        let b = alloc(&mut heap, &mut roots, W0, 100);
        assert_eq!(
            heap.discard_attempt(AttemptId(1)),
            Err(AttemptError::StillOpen(W0))
        );
        heap.end_attempt(W0, AttemptId(1)).unwrap();
        let mut h1 = heap.shared().clone().attach(W1);
        h1.begin_attempt(W1, AttemptId(2));
        let c = alloc(&mut h1, &mut roots, W1, 100);
        h1.end_attempt(W1, AttemptId(2)).unwrap();
        drop(h1);
        assert_eq!(
            heap.stats().collections,
            0,
            "no collection yet, so the local oops are current"
        );
        for i in 0..100 {
            heap.set_slot(a[i], 0, b[i]); // committed objects pointing into the attempt
            heap.set_slot(c[i], 0, a[i]);
            assert_eq!(
                (
                    heap.attempt_of(a[i]),
                    heap.attempt_of(b[i]),
                    heap.attempt_of(c[i])
                ),
                (None, Some(AttemptId(1)), Some(AttemptId(2)))
            );
        }
        let ids: Vec<ObjectId> = b.iter().map(|&o| heap.object_id(W0, o).unwrap()).collect();
        assert_eq!(heap.open_attempt(), Some(AttemptId(1)));
        assert_eq!(
            heap.save(&mut [&mut roots], &ImageMeta::default()),
            Err(ImageError::AttemptOpen(AttemptId(1)))
        );
        assert!(heap.discard_attempt(AttemptId(1)).unwrap() >= 1);
        assert!(heap.commit_attempt(AttemptId(2), None).unwrap() >= 1);
        assert_eq!((heap.attempt_of(c[0]), heap.open_attempt()), (None, None));
        assert_eq!(
            collected(&mut heap, &mut roots),
            200,
            "a and c survive, b is gone"
        );
        assert_eq!(
            heap.stats().discarded_refs_cleared,
            200,
            "100 roots and 100 slots cleared"
        );
        assert_eq!(roots.iter().filter(|o| o.is_null()).count(), 100);
        for i in 0..100 {
            assert_eq!(heap.slot(roots[i], 0), heap.nil(), "a[{i}] slot cleared");
        }
        assert_eq!(heap.id_count(), 0, "IDs of discarded objects are gone");
        // Nested attempts: a child committed into its parent dies with the parent's discard; an
        // attempt open across a collection keeps its label.
        roots.retain(|o| !o.is_null());
        heap.begin_attempt(W0, AttemptId(3));
        let d = alloc(&mut heap, &mut roots, W0, 10);
        heap.begin_attempt(W0, AttemptId(4));
        let e = alloc(&mut heap, &mut roots, W0, 10);
        heap.end_attempt(W0, AttemptId(4)).unwrap();
        heap.commit_attempt(AttemptId(4), Some(AttemptId(3)))
            .unwrap();
        assert_eq!(collected(&mut heap, &mut roots), 220);
        for (k, &o) in roots.iter().enumerate() {
            assert_eq!(
                heap.attempt_of(o),
                (k >= 200).then_some(AttemptId(3)),
                "root {k}"
            );
        }
        assert_eq!(heap.current_attempt(W0), Some(AttemptId(3)));
        let f = alloc(&mut heap, &mut roots, W0, 5);
        heap.end_attempt(W0, AttemptId(3)).unwrap();
        heap.discard_attempt(AttemptId(3)).unwrap();
        assert_eq!(collected(&mut heap, &mut roots), 200, "d, e and f are gone");
        assert_eq!(
            roots.iter().filter(|o| o.is_null()).count(),
            d.len() + e.len() + f.len()
        );
        let mut fresh = Vec::new();
        for _ in 0..100 {
            let r = heap
                .alloc(W0, &mut roots, AllocRequest::pointers(class(2), 0))
                .unwrap();
            roots.push(r);
            fresh.push(heap.object_id(W0, r).unwrap());
        }
        assert!(
            fresh.iter().all(|id| !ids.contains(id)),
            "IDs of discarded objects are never re-issued"
        );
    });
}

#[test]
fn outside_attempt_allocations_survive_the_attempts_discard() {
    at_every_count(|| {
        // ADR-019 C.6 (slice M5.0): inside an open attempt — nested here — a request marked
        // `outside_attempt` is allocated in the worker's committed frame, interleaved with the
        // attempt's own allocations; a discard of the attempt takes the attempt's objects and leaves
        // the others, and the committed frame's chunk goes on serving committed allocations.
        let mut heap = heap(3, 1);
        let mut roots = RootSet::new();
        let alloc = |heap: &mut Heap, roots: &mut RootSet, outside: bool| -> Oop {
            let request = AllocRequest::pointers(class(2), 1);
            let request = if outside {
                request.outside_attempt()
            } else {
                request
            };
            let r = heap.alloc(W0, roots, request).unwrap();
            roots.push(r);
            r
        };
        let before = alloc(&mut heap, &mut roots, false);
        heap.begin_attempt(W0, AttemptId(1));
        heap.begin_attempt(W0, AttemptId(2));
        let mut inside = Vec::new();
        let mut outside = Vec::new();
        for i in 0..300 {
            if i % 3 == 0 {
                outside.push(alloc(&mut heap, &mut roots, true));
            } else {
                inside.push(alloc(&mut heap, &mut roots, false));
            }
        }
        assert!(
            inside
                .iter()
                .all(|&o| heap.attempt_of(o) == Some(AttemptId(2)))
        );
        assert!(outside.iter().all(|&o| heap.attempt_of(o).is_none()));
        assert_eq!(heap.attempt_of(before), None);
        heap.end_attempt(W0, AttemptId(2)).unwrap();
        heap.end_attempt(W0, AttemptId(1)).unwrap();
        heap.commit_attempt(AttemptId(2), Some(AttemptId(1)))
            .unwrap();
        heap.discard_attempt(AttemptId(1)).unwrap();
        let after = alloc(&mut heap, &mut roots, false);
        assert_eq!(heap.attempt_of(after), None);
        let copied = heap.stats().objects_copied;
        heap.collect(&mut [&mut roots]);
        assert_eq!(
            heap.stats().objects_copied - copied,
            1 + 100 + 1,
            "the committed objects survive, the attempt's are gone"
        );
        assert_eq!(roots.iter().filter(|o| o.is_null()).count(), 200);
        assert_eq!(heap.open_attempt(), None);
    });
}

#[test]
fn attempt_chunk_ranges_hold_exactly_the_attempts_own_allocations_across_workers() {
    at_every_count(|| {
        // ADR-019 B.8, C.2 (slice WS-T1.1): an attempt is attached to the worker that runs its
        // process and detached when the run ends, so its chunks lie on every worker that ran it. Its
        // ranges cover each object it allocated, on any worker, and nothing allocated outside it,
        // before and after a collection; a discard empties them. A worker's stamp changes with each
        // attach, detach and new attempt chunk and with each collection, and not while the attempt
        // fills a chunk it has; another worker's stamp differs (a migration).
        let attempt = AttemptId(7);
        let mut heap = heap(5, 2);
        let mut roots = RootSet::new();
        let mut own = Vec::new(); // own[k]: whether roots[k] is the attempt's allocation
        let alloc =
            |heap: &mut Heap, roots: &mut RootSet, own: &mut Vec<bool>, w, outside: bool| {
                let request = AllocRequest::pointers(class(2), 1);
                let attempts = heap.current_attempt(w).is_some() && !outside;
                let request = if outside {
                    request.outside_attempt()
                } else {
                    request
                };
                let r = heap.alloc(w, roots, request).unwrap();
                roots.push(r);
                own.push(attempts);
            };
        let ranges = |heap: &Heap| {
            let mut out = Vec::new();
            heap.attempt_chunk_ranges(attempt, &mut out);
            out
        };
        let exact = |heap: &Heap, roots: &RootSet, own: &[bool], what: &str| {
            let ranges = ranges(heap);
            for (k, (&o, &own)) in roots.iter().zip(own).enumerate() {
                let inside = ranges.iter().any(|&(s, e)| (s..e).contains(&o.raw()));
                assert_eq!(inside, own, "{what}: root {k}");
            }
        };
        alloc(&mut heap, &mut roots, &mut own, W0, false);
        let s0 = heap.attempt_stamp();
        assert!(ranges(&heap).is_empty(), "nothing allocated yet");
        heap.begin_attempt(W0, attempt);
        let s1 = heap.attempt_stamp();
        assert_ne!(s1, s0, "an attach changes the stamp");
        alloc(&mut heap, &mut roots, &mut own, W0, false);
        let s2 = heap.attempt_stamp();
        assert_ne!(s2, s1, "the attempt's first chunk changes the stamp");
        for i in 0..60 {
            alloc(&mut heap, &mut roots, &mut own, W0, i % 3 == 0);
        }
        assert_eq!(heap.attempt_stamp(), s2, "filling a chunk changes nothing");
        for i in 0..1200 {
            alloc(&mut heap, &mut roots, &mut own, W0, i % 4 == 0);
        }
        assert_ne!(
            heap.attempt_stamp(),
            s2,
            "a further attempt chunk changes it"
        );
        heap.end_attempt(W0, attempt).unwrap();
        let s3 = heap.attempt_stamp();
        alloc(&mut heap, &mut roots, &mut own, W0, false); // committed, after the detach
        let mut h1 = heap.shared().clone().attach(W1);
        h1.begin_attempt(W1, attempt);
        assert_ne!(h1.attempt_stamp(), heap.attempt_stamp(), "another worker");
        for i in 0..400 {
            alloc(&mut h1, &mut roots, &mut own, W1, i % 5 == 0);
        }
        h1.end_attempt(W1, attempt).unwrap();
        drop(h1);
        assert_eq!(heap.attempt_stamp(), s3, "W0 saw no change of its own");
        assert!(ranges(&heap).len() >= 3, "chunks on both workers");
        exact(&heap, &roots, &own, "before the collection");
        heap.collect(&mut [&mut roots]);
        assert_ne!(heap.attempt_stamp(), s3, "a collection changes the stamp");
        assert!(
            roots.iter().all(|o| !o.is_null()),
            "undecided objects survive"
        );
        exact(&heap, &roots, &own, "after the collection");
        heap.discard_attempt(attempt).unwrap();
        assert!(
            ranges(&heap).is_empty(),
            "a discarded chunk leaves the ranges"
        );
    });
}

#[test]
fn random_relabels_keep_every_labels_ranges_exact_and_in_address_order() {
    at_every_count(|| {
        // ADR-020 A.5, B.2, D.4 (slice WS-F4.3): labels take turns on a worker in a random order —
        // each turn opens a fresh chunk, so the labels' chunk positions interleave — and are
        // relabelled into one another (a merge or an establishment into a parent label whose chunks
        // lie below, between and above the child's), committed, discarded and collected at random.
        // After every step each label's ranges are in address order, hold exactly the objects its
        // shadow says it owns and nothing else, and number its chunks in the table; the relabel
        // answers how many chunks it moved. Optionally under collector stress (every 3rd allocation).
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        enum Owner {
            Committed,
            Label(AttemptId),
            Discarded,
        }
        for seed in 0..32u64 {
            let mut rng = Rng(seed);
            let mut heap = heap(seed, 1);
            if seed % 4 == 3 {
                heap.set_gc_stress_every(3);
            }
            let labels: Vec<AttemptId> = (1..=5).map(|l| AttemptId(100 * seed + l)).collect();
            let mut roots = RootSet::new();
            let mut owner: Vec<Owner> = Vec::new();
            for step in 0..300 {
                match rng.below(10) {
                    0..=5 => {
                        let label = labels[rng.below(5) as usize];
                        heap.begin_attempt(W0, label);
                        for _ in 0..=rng.below(12) {
                            let len = 1 + rng.below(200) as usize;
                            let o = heap
                                .alloc(W0, &mut roots, AllocRequest::pointers(class(2), len))
                                .unwrap();
                            roots.push(o);
                            owner.push(Owner::Label(label));
                        }
                        heap.end_attempt(W0, label).unwrap();
                        let o = heap
                            .alloc(W0, &mut roots, AllocRequest::pointers(class(2), 1))
                            .unwrap();
                        roots.push(o);
                        owner.push(Owner::Committed);
                    }
                    6 | 7 => {
                        let from = labels[rng.below(5) as usize];
                        let into = if rng.chance(20) {
                            None
                        } else {
                            Some(labels[rng.below(5) as usize]).filter(|&l| l != from)
                        };
                        let chunks = heap
                            .chunks()
                            .iter()
                            .filter(|c| c.attempt == Some(from) && !c.discarded)
                            .count();
                        assert_eq!(
                            heap.commit_attempt(from, into),
                            Ok(chunks),
                            "seed {seed} step {step}: the relabel moves every chunk of its label"
                        );
                        let to = into.map_or(Owner::Committed, Owner::Label);
                        for o in owner.iter_mut().filter(|o| **o == Owner::Label(from)) {
                            *o = to;
                        }
                    }
                    8 => {
                        let label = labels[rng.below(5) as usize];
                        heap.discard_attempt(label).unwrap();
                        for o in owner.iter_mut().filter(|o| **o == Owner::Label(label)) {
                            *o = Owner::Discarded;
                        }
                    }
                    _ => heap.collect(&mut [&mut roots]),
                }
                let chunks = heap.chunks();
                for &label in &labels {
                    let mut ranges = Vec::new();
                    heap.attempt_chunk_ranges(label, &mut ranges);
                    assert!(
                        ranges.windows(2).all(|w| w[0].1 <= w[1].0),
                        "seed {seed} step {step}: label {} in address order",
                        label.0
                    );
                    assert_eq!(
                        ranges.len(),
                        chunks
                            .iter()
                            .filter(|c| c.attempt == Some(label) && !c.discarded)
                            .count(),
                        "seed {seed} step {step}: label {}'s chunks",
                        label.0
                    );
                    for (k, (&o, &who)) in roots.iter().zip(&owner).enumerate() {
                        if o.is_null() {
                            assert_eq!(who, Owner::Discarded, "seed {seed} step {step}: root {k}");
                            continue;
                        }
                        let inside = ranges.iter().any(|&(s, e)| (s..e).contains(&o.raw()));
                        assert_eq!(
                            inside,
                            who == Owner::Label(label),
                            "seed {seed} step {step}: root {k} ({who:?}) against label {}",
                            label.0
                        );
                    }
                }
            }
        }
    });
}

#[test]
fn workers_opening_chunks_at_once_keep_the_chunk_table_sorted() {
    at_every_count(|| {
        // ADR-006 hook 11: the chunk table is sorted by `start`, and the collector finds an object's
        // chunk by halves. A worker bumps the space and appends its chunk as one step under the
        // table's lock; before, two workers opening chunks at once could append them in the
        // opposite order, and a collection under the parallel executor met an object "in no chunk"
        // (`attempts_migrate_between_workers_under_collector_stress` in `mt-interp`, slice
        // WS-T1.1). Every attempt opens a fresh chunk, so four workers running one-object attempts
        // open over a thousand while racing for the table; no collection re-sorts it meanwhile.
        let mut heap = Heap::new(HeapConfig {
            base: BASE_A,
            initial_words: 1 << 22,
            max_words: MAX_WORDS,
            workers: 4,
            copy_threads: copies(),
            copy_threads_at_live_words: 0,
            ..HeapConfig::default()
        });
        let go = std::sync::Arc::new(std::sync::Barrier::new(3));
        let workers: Vec<_> = (1..4u32)
            .map(|t| {
                let mut h = heap.shared().clone().attach(WorkerId(t));
                let go = go.clone();
                std::thread::spawn(move || {
                    let w = WorkerId(t);
                    let mut roots = RootSet::new();
                    go.wait();
                    for i in 0..400 {
                        let attempt = AttemptId(u64::from(t) << 32 | i);
                        h.begin_attempt(w, attempt);
                        let o = h
                            .alloc(w, &mut roots, AllocRequest::pointers(class(2), 1))
                            .unwrap();
                        roots.push(o);
                        h.end_attempt(w, attempt).unwrap();
                        h.commit_attempt(attempt, None).unwrap();
                        h.safepoint(&mut [&mut roots]);
                    }
                })
            })
            .collect();
        // Worker 0 waits idle, so a collection (none is due) could hold it.
        let mut none = RootSet::new();
        heap.idle(&mut [&mut none], || {
            for w in workers {
                w.join().unwrap();
            }
        });
        let chunks = heap.chunks();
        assert_eq!(
            heap.stats().collections,
            0,
            "no collection rebuilt the table"
        );
        assert!(
            chunks.len() >= 1200,
            "an attempt opens a chunk: {}",
            chunks.len()
        );
        assert!(
            chunks.windows(2).all(|c| c[0].end <= c[1].start),
            "the chunk table is sorted by start"
        );
    });
}

/// A holder with several fields, each a root.
struct Holder {
    a: Oop,
    b: Oop,
    table: HashMap<&'static str, Oop>,
}

impl Roots for Holder {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.a);
        visitor(&mut self.b);
        self.table.values_mut().for_each(visitor);
    }
}

#[test]
fn roots_are_rewritten_in_place_and_weak_slots_are_cleared() {
    at_every_count(|| {
        let mut heap = heap(8, 1);
        let mut scratch = RootSet::new();
        let make = |heap: &mut Heap, scratch: &mut RootSet, format| {
            heap.alloc(W0, scratch, AllocRequest::new(class(5), format, 3))
                .unwrap()
        };
        let a = make(&mut heap, &mut scratch, Format::Pointers);
        let b = make(&mut heap, &mut scratch, Format::Pointers);
        let dying = make(&mut heap, &mut scratch, Format::Pointers);
        let weak = make(&mut heap, &mut scratch, Format::Weak);
        let compiled = make(&mut heap, &mut scratch, Format::CompiledCode);
        heap.set_slot(a, 0, b);
        heap.set_slot(weak, 0, a);
        heap.set_slot(weak, 1, dying);
        heap.set_slot(weak, 2, Oop::small_integer(9).unwrap());
        heap.set_slot(compiled, 0, dying);
        let mut holder = Holder {
            a,
            b: Oop::small_integer(-1).unwrap(),
            table: HashMap::from([("weak", weak), ("code", compiled)]),
        };
        let (hash_a, hash_w) = (heap.ident_hash(a), heap.ident_hash(weak));
        let mut extra = vec![b];
        heap.collect(&mut [&mut holder, &mut extra]);
        assert_eq!(
            heap.stats().objects_copied,
            5,
            "a, b, weak, compiled, dying (kept by compiled code)"
        );
        assert!(
            holder.a != a
                && heap.contains(holder.a)
                && heap.contains(extra[0])
                && heap.contains(holder.table["weak"])
        );
        assert_eq!(
            holder.b,
            Oop::small_integer(-1).unwrap(),
            "immediates are untouched"
        );
        assert_eq!(heap.slot(holder.a, 0), extra[0]);
        assert_eq!(
            (
                heap.ident_hash(holder.a),
                heap.ident_hash(holder.table["weak"])
            ),
            (hash_a, hash_w)
        );
        let w = holder.table["weak"];
        assert_eq!(
            heap.slot(w, 0),
            holder.a,
            "weak slot follows the moved referent"
        );
        assert!(
            heap.slot(w, 1).is_reference() && heap.slot(w, 1) == heap.slot(holder.table["code"], 0),
            "still alive through the compiled code"
        );
        assert_eq!(heap.slot(w, 2), Oop::small_integer(9).unwrap());
        holder.table.remove("code");
        heap.collect(&mut [&mut holder, &mut extra]);
        let w = holder.table["weak"];
        assert_eq!(
            (heap.slot(w, 1), heap.stats().weak_refs_cleared),
            (heap.nil(), 1),
            "dead weak referent cleared to nil"
        );
        assert_eq!(heap.stats().objects_copied, 5 + 3);
    });
}

/// ADR-023 B.2 (slice WS-W2.1): a policy function standing for the authority tables — tags 5 and
/// 8 private regions, tag 6 a lent one, tag 7 the region of process 70 — and the runtime's
/// treatment of tag 0 and region 0's tag 2.
struct TablesStandIn {
    lent: Vec<u32>,
    /// `(pid, the tag of its region)`.
    owners: Vec<(u64, u32)>,
    /// The owners inside attempts the last collection's traced holders reported.
    reported: std::sync::Mutex<Vec<AttemptOwner>>,
}

impl CollectionHooks for TablesStandIn {
    fn census_limit(&self) -> Option<u32> {
        None
    }

    fn census_taken(&self, _: &TagCensus) {}

    fn weak_policy<'a>(&'a self, inside: &'a [AttemptOwner]) -> Box<dyn WeakPolicy + 'a> {
        *self.reported.lock().unwrap() = inside.to_vec();
        Box::new(move |tag: u32| {
            if let Some(treatment) = reserved_treatment(tag) {
                return treatment;
            }
            let owner_inside = self
                .owners
                .iter()
                .any(|&(pid, owned)| owned == tag && inside.iter().any(|o| o.pid == pid));
            if self.lent.contains(&tag) || owner_inside {
                WeakTreatment::Strong
            } else {
                WeakTreatment::Application
            }
        })
    }
}

/// A process's roots that report it inside a transaction attempt while a collection traces them
/// (ADR-023 C.3 a; what `mt_process::Process` does for a process whose attempt id is set).
struct InsideAttempt {
    pid: u64,
    roots: RootSet,
}

impl Roots for InsideAttempt {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        mt_heap::note_inside_attempt(AttemptOwner {
            pid: self.pid,
            actor: None,
        });
        self.roots.trace(visit, visitor);
    }
}

/// One weak object of `tag` with three referents nothing else reaches — an identity object, a
/// completed value embedding an identity object, and another weak object of the same tag holding
/// an identity object — and `roots[live]`, which the caller roots; pushed onto `roots`.
fn weak_fixture(heap: &mut Heap, roots: &mut RootSet, tag: u32, live: usize) {
    let mark = roots.len();
    for request in [
        AllocRequest::new(class(11), Format::Weak, 4).with_tag(Tag(tag)),
        AllocRequest::pointers(class(12), 1),
        AllocRequest::pointers(class(12), 0),
        AllocRequest::pointers(class(13), 1).in_branch(Branch::Value),
        AllocRequest::new(class(11), Format::Weak, 1).with_tag(Tag(tag)),
        AllocRequest::pointers(class(12), 0),
    ] {
        let o = heap.alloc(W0, roots, request).unwrap();
        roots.push(o);
    }
    // No allocation from here on: the oops stay where they are.
    let [weak, identity, embedded, value, inner, deep] =
        <[Oop; 6]>::try_from(&roots[mark..mark + 6]).unwrap();
    heap.set_slot(value, 0, embedded);
    heap.complete_value(value, 0x5EED).unwrap();
    heap.set_slot(inner, 0, deep);
    heap.set_slot(weak, 0, identity);
    heap.set_slot(weak, 1, value);
    heap.set_slot(weak, 2, inner);
    heap.set_slot(weak, 3, roots[live]);
    roots.truncate(mark);
    roots.push(weak);
}

#[test]
fn the_weak_policy_treats_each_weak_object_as_its_tag_decides() {
    at_every_count(|| {
        // ADR-023 B.2 (slice WS-W2.1), the policy table under a policy function standing for the
        // tables: tag 0 (the runtime's tables) allocation-weak — every unreached referent cleared,
        // the value too —; region 0's tag 2, a lent region's tag 6 and the region of a process the
        // traced roots report inside an attempt (tag 7) strong — every referent kept with what it
        // reaches, the inner weak object's referent included —; a private region's tag 5
        // application-weak — the unreached identity referents cleared, the value kept with the
        // identity object it embeds; tag 8 the same once its process's attempt has ended.
        let mut heap = heap(41, 1);
        let hooks = std::sync::Arc::new(TablesStandIn {
            lent: vec![6],
            owners: vec![(70, 7), (80, 8)],
            reported: std::sync::Mutex::new(Vec::new()),
        });
        assert!(heap.set_collection_hooks(hooks.clone() as std::sync::Arc<dyn CollectionHooks>));
        // roots[0] the live referent, roots[1 + k] the weak object of tags[k].
        let mut roots = RootSet::new();
        let live = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(14), 0))
            .unwrap();
        roots.push(live);
        let tags = [0u32, 2, 5, 6, 7, 8];
        for &tag in &tags {
            weak_fixture(&mut heap, &mut roots, tag, 0);
        }
        let mut inside = InsideAttempt {
            pid: 70,
            roots: RootSet::new(),
        };
        let before = heap.stats();
        heap.collect(&mut [&mut roots, &mut inside]);
        assert_eq!(
            hooks.reported.lock().unwrap().as_slice(),
            [AttemptOwner {
                pid: 70,
                actor: None
            }],
            "the traced holder reported its process inside an attempt"
        );
        let live = roots[0];
        for (k, &tag) in tags.iter().enumerate() {
            let weak = roots[1 + k];
            assert_eq!(heap.format(weak), Format::Weak, "tag {tag}");
            assert_eq!(
                heap.slot(weak, 3),
                live,
                "tag {tag}: a reached referent is kept"
            );
            let (identity, value, inner) =
                (heap.slot(weak, 0), heap.slot(weak, 1), heap.slot(weak, 2));
            match tag {
                0 => {
                    assert_eq!([identity, value, inner], [heap.nil(); 3], "tag 0");
                }
                2 | 6 | 7 => {
                    assert!(
                        [identity, value, inner].iter().all(|o| *o != heap.nil()),
                        "tag {tag} is strong"
                    );
                    assert_eq!(heap.format(inner), Format::Weak);
                    assert_ne!(
                        heap.slot(inner, 0),
                        heap.nil(),
                        "tag {tag}: the inner weak object, reached strongly, is decided as its tag says"
                    );
                    assert_eq!(heap.branch(value), Branch::Value);
                    assert_ne!(heap.slot(value, 0), heap.nil());
                }
                5 | 8 => {
                    assert_eq!(identity, heap.nil(), "tag {tag}: identity cleared");
                    assert_eq!(
                        inner,
                        heap.nil(),
                        "tag {tag}: the unreached weak object is gone"
                    );
                    assert_ne!(value, heap.nil(), "tag {tag}: a value referent kept");
                    assert_eq!(heap.ident_hash(value), 0x5EED);
                    assert_ne!(
                        heap.slot(value, 0),
                        heap.nil(),
                        "tag {tag}: what the kept value embeds lives with it"
                    );
                }
                _ => unreachable!(),
            }
        }
        let after = heap.stats();
        assert_eq!(
            after.weak_values_kept - before.weak_values_kept,
            2,
            "tags 5 and 8"
        );
        assert_eq!(
            after.weak_held_strongly - before.weak_held_strongly,
            6,
            "the weak objects of tags 2, 6 and 7 and the inner ones they reached"
        );
        assert_eq!(
            after.weak_refs_cleared - before.weak_refs_cleared,
            3 + 2 + 2,
            "tag 0's three, tags 5 and 8 two each"
        );
        // Process 70's attempt has ended: the next collection treats tag 7 as a private region's —
        // its identity referent and its inner weak object, which only weak slots reach now, go.
        heap.collect(&mut [&mut roots]);
        assert!(hooks.reported.lock().unwrap().is_empty());
        let tag7 = roots[1 + 4];
        assert_eq!(heap.slot(tag7, 0), heap.nil(), "tag 7 private again");
        assert_eq!(heap.slot(tag7, 2), heap.nil());
        assert_ne!(heap.slot(tag7, 1), heap.nil(), "the value still kept");
        assert_eq!(heap.slot(tag7, 3), roots[0]);
    });
}

#[test]
fn a_heap_without_hooks_applies_the_table_without_the_tables_and_clears_discarded_referents() {
    at_every_count(|| {
        // ADR-023 B.2, C.3: without hooks every tag but the reserved ones is application-weak; a
        // referent in a discarded attempt's chunk is cleared, weak or strong (§28.4), and a strong
        // weak object's slot into a discarded chunk too.
        let mut heap = heap(42, 1);
        let mut roots = RootSet::new();
        let private = heap
            .alloc(
                W0,
                &mut roots,
                AllocRequest::new(class(11), Format::Weak, 2).with_tag(Tag(9)),
            )
            .unwrap();
        roots.push(private);
        let shared = heap
            .alloc(
                W0,
                &mut roots,
                AllocRequest::new(class(11), Format::Weak, 2).with_tag(Tag(2)),
            )
            .unwrap();
        roots.push(shared);
        heap.begin_attempt(W0, AttemptId(5));
        let provisional = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(12), 0))
            .unwrap();
        roots.push(provisional);
        heap.end_attempt(W0, AttemptId(5)).unwrap();
        let kept = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(12), 0))
            .unwrap();
        roots.push(kept);
        let (private, shared, provisional, kept) = (roots[0], roots[1], roots[2], roots[3]);
        heap.set_slot(private, 0, provisional);
        heap.set_slot(private, 1, kept);
        heap.set_slot(shared, 0, provisional);
        heap.set_slot(shared, 1, kept);
        roots.remove(2);
        heap.discard_attempt(AttemptId(5)).unwrap();
        heap.collect(&mut [&mut roots]);
        let (private, shared, kept) = (roots[0], roots[1], roots[2]);
        assert_eq!(
            [heap.slot(private, 0), heap.slot(shared, 0)],
            [heap.nil(); 2],
            "a discarded allocation is never exposed through a weak slot, strong or not"
        );
        assert_eq!([heap.slot(private, 1), heap.slot(shared, 1)], [kept; 2]);
        assert_eq!(heap.stats().weak_held_strongly, 1, "region 0's");
    });
}

#[test]
fn weak_objects_keep_their_format_and_live_referents_through_save_and_load() {
    at_every_count(|| {
        // ADR-023 D.6 (slice WS-W2.1): kind 4 travels in the image; the save's collection applies the
        // session's policy — here a lent tag 6 strong, tag 5 application-weak — and the load holds
        // every weak object strongly but the runtime's (tag 0), so a referent the save kept under a
        // strong treatment survives the relocation, where B.2's table without the tables would clear
        // it.
        let mut heap = heap(43, 1);
        let hooks = std::sync::Arc::new(TablesStandIn {
            lent: vec![6],
            owners: Vec::new(),
            reported: std::sync::Mutex::new(Vec::new()),
        });
        assert!(heap.set_collection_hooks(hooks as std::sync::Arc<dyn CollectionHooks>));
        let mut roots = RootSet::new();
        for tag in [5u32, 6] {
            let weak = heap
                .alloc(
                    W0,
                    &mut roots,
                    AllocRequest::new(class(11), Format::Weak, 1).with_tag(Tag(tag)),
                )
                .unwrap();
            roots.push(weak);
            let referent = heap
                .alloc(W0, &mut roots, AllocRequest::pointers(class(12), 0))
                .unwrap();
            let weak = *roots.last().unwrap();
            heap.set_slot(weak, 0, referent);
        }
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let (private, lent) = (roots[0], roots[1]);
        assert_eq!(
            heap.slot(private, 0),
            heap.nil(),
            "the save cleared tag 5's"
        );
        assert_ne!(
            heap.slot(lent, 0),
            heap.nil(),
            "the save kept the lent one's"
        );
        let loaded = Heap::load_with(&image, BASE_B, 1 << 20).unwrap();
        let h = &loaded.heap;
        let (private, lent) = (loaded.roots[0], loaded.roots[1]);
        assert_eq!(
            [h.format(private), h.format(lent)],
            [Format::Weak; 2],
            "kind 4 restored"
        );
        assert_eq!(h.slot(private, 0), h.nil());
        let referent = h.slot(lent, 0);
        assert_ne!(
            referent,
            h.nil(),
            "the load holds the weak object strongly (D.6)"
        );
        assert_eq!(h.format(referent), Format::Pointers);
        assert_eq!(h.tag(lent), Tag(6));
    });
}

/// The spellings of the image's symbol table at the image root's special object 5, sorted, and its
/// numbers, its invariants checked (ADR-023 D.3, ADR-038 B).
fn symbol_table_of(heap: &Heap) -> (Vec<String>, SymbolCounts) {
    let counts = heap
        .check_symbols()
        .unwrap_or_else(|fault| panic!("{fault}"));
    let mut spellings: Vec<String> = heap
        .symbols()
        .into_iter()
        .map(|symbol| String::from_utf8(heap.bytes(symbol).to_vec()).unwrap())
        .collect();
    spellings.sort();
    (spellings, counts)
}

/// The slot of the symbol table's array that holds `symbol`.
fn symbol_slot(heap: &Heap, symbol: Oop) -> usize {
    use mt_core::layout::{special_objects, symbol_table};
    let table = heap.slot(heap.image_root(), special_objects::SYMBOL_TABLE);
    let array = heap.slot(table, symbol_table::SYMBOLS);
    (0..heap.len(array))
        .find(|&at| heap.slot(array, at) == symbol)
        .expect("the table holds the Symbol")
}

#[test]
fn the_symbol_table_drops_the_symbols_nothing_else_reaches_and_moves_none() {
    at_every_count(|| {
        // ADR-023 D.3 (slice WS-W2.3): the image's symbol table, special object 5 laid out as
        // `mt-boot` lays it out, is weak on allocations. A Symbol only the table holds is dropped at
        // the next collection; one a field reaches (an object the image root reaches, as a method's
        // literal frame) or a root reaches is kept, even when the array itself is a root too (a
        // grower's): its slots are never traced. Since ADR-038 (slice WS-S1) the table is hashed: a
        // dropped Symbol's slot becomes a tombstone in the same round, no kept entry moves — its
        // hash, which every collection, the image and the load keep, places it — and the capacity
        // is kept. The load's relocation, which treats the table alike (D.6), drops nothing more.
        use mt_core::layout::{special_objects, symbol_table};
        let small = |n: i64| Oop::small_integer(n).unwrap();
        let mut heap = heap(47, 1);
        let mut roots = RootSet::new();
        let names = [
            "alpha", "beta", "delta", "epsilon", "gamma", "kappa", "omega",
        ];
        for name in names {
            let symbol = heap
                .alloc(
                    W0,
                    &mut roots,
                    AllocRequest::bytes(class(30), name.len()).in_branch(Branch::Value),
                )
                .unwrap();
            heap.set_bytes(symbol, name.as_bytes());
            let hash = heap.symbol_hash(name.as_bytes());
            heap.complete_value(symbol, hash).unwrap();
            roots.push(symbol);
        }
        for len in [16, symbol_table::SLOT_COUNT, special_objects::COUNT, 1] {
            let object = heap
                .alloc(W0, &mut roots, AllocRequest::pointers(class(31), len))
                .unwrap();
            roots.push(object);
        }
        let (array, table, special, literals) = (roots[7], roots[8], roots[9], roots[10]);
        let hashes = names.map(|name| heap.symbol_hash(name.as_bytes()));
        for (i, at) in places(hashes, 16).into_iter().enumerate() {
            heap.set_slot(array, at, roots[i]);
        }
        heap.set_slot(table, symbol_table::SYMBOLS, array);
        heap.set_slot(table, symbol_table::SIZE, small(names.len() as i64));
        heap.set_slot(table, symbol_table::TOMBSTONES, small(0));
        heap.set_slot(special, special_objects::SYMBOL_TABLE, table);
        heap.set_slot(special, special_objects::SPECIAL_SELECTORS, literals);
        heap.set_slot(literals, 0, roots[2]);
        heap.set_image_root(special);
        let counts = |symbols, tombstones| SymbolCounts {
            slots: 16,
            symbols,
            tombstones,
        };
        assert_eq!(symbol_table_of(&heap).1, counts(7, 0));
        // Rooted from here on: `beta` and `omega`, and the array itself.
        roots.oops = vec![roots[1], roots[6], array];
        let at = [roots[0], roots[1]].map(|symbol| symbol_slot(&heap, symbol));
        let dropped = heap.stats().symbols_dropped;
        heap.collect(&mut [&mut roots]);
        let kept = (
            vec!["beta".to_string(), "delta".into(), "omega".into()],
            counts(3, 4),
        );
        assert_eq!(symbol_table_of(&heap), kept);
        assert_eq!(
            heap.stats().symbols_dropped - dropped,
            4,
            "alpha, epsilon, gamma, kappa"
        );
        let table = heap.slot(heap.image_root(), special_objects::SYMBOL_TABLE);
        let array = heap.slot(table, symbol_table::SYMBOLS);
        assert_eq!(roots[2], array, "the array is the same object");
        assert_eq!(
            [roots[0], roots[1]].map(|symbol| symbol_slot(&heap, symbol)),
            at,
            "the rooted Symbols themselves, each where it was"
        );
        assert_eq!(
            heap.ident_hash(roots[0]),
            hashes[1],
            "a kept Symbol keeps its hash"
        );
        heap.collect(&mut [&mut roots]);
        assert_eq!(
            symbol_table_of(&heap),
            kept,
            "a second collection drops nothing"
        );
        assert_eq!(heap.stats().symbols_dropped - dropped, 4);
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let loaded = Heap::load_with(&image, BASE_B, 1 << 20).unwrap();
        assert_eq!(
            symbol_table_of(&loaded.heap),
            kept,
            "saved and loaded alike"
        );
        assert_eq!(
            [loaded.roots[0], loaded.roots[1]].map(|symbol| symbol_slot(&loaded.heap, symbol)),
            at,
            "beta and omega, the persisted roots, are the table's entries, where they were"
        );
        // A Symbol let go of goes at the next collection; the rest stay where they are.
        roots.oops.remove(0);
        heap.collect(&mut [&mut roots]);
        let after = (vec!["delta".to_string(), "omega".into()], counts(2, 5));
        assert_eq!(symbol_table_of(&heap), after);
        assert_eq!(symbol_slot(&heap, roots[0]), at[1]);
        assert_eq!(heap.stats().symbols_dropped - dropped, 5);
    });
}

#[test]
fn a_root_that_is_no_special_objects_array_has_no_symbol_table() {
    at_every_count(|| {
        // ADR-023 D.3: only an image root laid out as `mt-boot` lays it out — exactly
        // `special_objects::COUNT` slots, slot 5 a three-slot table over a pointer array of 2^k
        // slots, `SIZE` within it — has a table the collection treats as weak; any other
        // root's objects are strong.
        use mt_core::layout::{special_objects, symbol_table};
        let mut heap = heap(53, 1);
        let mut roots = RootSet::new();
        let symbol = heap
            .alloc(W0, &mut roots, AllocRequest::bytes(class(30), 1))
            .unwrap();
        roots.push(symbol);
        for len in [4, symbol_table::SLOT_COUNT, special_objects::COUNT + 1] {
            let object = heap
                .alloc(W0, &mut roots, AllocRequest::pointers(class(31), len))
                .unwrap();
            roots.push(object);
        }
        let (array, table, root) = (roots[1], roots[2], roots[3]);
        heap.set_slot(array, 0, roots[0]);
        heap.set_slot(table, symbol_table::SYMBOLS, array);
        heap.set_slot(table, symbol_table::SIZE, Oop::small_integer(1).unwrap());
        heap.set_slot(
            table,
            symbol_table::TOMBSTONES,
            Oop::small_integer(0).unwrap(),
        );
        heap.set_slot(root, special_objects::SYMBOL_TABLE, table);
        heap.set_image_root(root);
        roots.oops.clear();
        heap.collect(&mut [&mut roots]);
        let table = heap.slot(heap.image_root(), special_objects::SYMBOL_TABLE);
        let array = heap.slot(table, symbol_table::SYMBOLS);
        assert_ne!(heap.slot(array, 0), heap.nil(), "an ordinary array: strong");
        assert_eq!(heap.stats().symbols_dropped, 0);
    });
}

/// An ephemeron of `tag` (ADR-023 D.1, format kind 5) with a key slot and `values` value-part
/// slots, all `nil`; pushed onto `roots`.
fn ephemeron(heap: &mut Heap, roots: &mut RootSet, tag: u32, values: usize) -> Oop {
    let e = heap
        .alloc(
            W0,
            roots,
            AllocRequest::new(class(15), Format::Ephemeron, 1 + values).with_tag(Tag(tag)),
        )
        .unwrap();
    roots.push(e);
    e
}

/// A plain identity object with `slots` slots, pushed onto `roots`.
fn plain(heap: &mut Heap, roots: &mut RootSet, slots: usize) -> Oop {
    let o = heap
        .alloc(W0, roots, AllocRequest::pointers(class(12), slots))
        .unwrap();
    roots.push(o);
    o
}

#[test]
fn an_ephemeron_keeps_its_value_part_only_while_its_key_is_reached_from_elsewhere() {
    at_every_count(|| {
        // ADR-023 D.1 (slice WS-W2.2) on a heap without hooks — tag 5 a private region's, so
        // application-weak, tag 2 region 0's, strong (B.2) —, the roots holding the ephemerons and
        // only what each case says: (a) a key the roots reach keeps key and value part; (c) a key
        // reached only through a surviving ephemeron's value part is kept; (b) a key only its own
        // value part reaches is not — key and value part cleared together, the value part's objects
        // gone —, and (d) neither is a key reached only through a cleared ephemeron's value part; (e)
        // an immediate key and (f) a completed value as the key never clear (the collector's defence:
        // D47 refuses a value key at the store); (g) region 0's ephemeron holds strongly; (h) a key in
        // a discarded chunk clears it at once (§28.4); and a weak slot keeps what a surviving
        // ephemeron's value part keeps — the weak pass runs after the fixpoint — and loses what a
        // cleared one held.
        let mut heap = heap(51, 1);
        let mut r = RootSet::new();
        let a = ephemeron(&mut heap, &mut r, 5, 1);
        let a_key = plain(&mut heap, &mut r, 0);
        let b = ephemeron(&mut heap, &mut r, 5, 1);
        let b_key = plain(&mut heap, &mut r, 0);
        let b_value = plain(&mut heap, &mut r, 2);
        let c = ephemeron(&mut heap, &mut r, 5, 1);
        let c_key = plain(&mut heap, &mut r, 0);
        let c_value = plain(&mut heap, &mut r, 0);
        let d = ephemeron(&mut heap, &mut r, 5, 1);
        let d_key = plain(&mut heap, &mut r, 0);
        let d_value = plain(&mut heap, &mut r, 0);
        let e = ephemeron(&mut heap, &mut r, 5, 1);
        let e_value = plain(&mut heap, &mut r, 0);
        let f = ephemeron(&mut heap, &mut r, 5, 1);
        let f_key = heap
            .alloc(
                W0,
                &mut r,
                AllocRequest::pointers(class(13), 0).in_branch(Branch::Value),
            )
            .unwrap();
        r.push(f_key);
        let f_value = plain(&mut heap, &mut r, 0);
        let g = ephemeron(&mut heap, &mut r, 2, 1);
        let g_key = plain(&mut heap, &mut r, 0);
        let g_value = plain(&mut heap, &mut r, 0);
        let h = ephemeron(&mut heap, &mut r, 5, 1);
        let h_value = plain(&mut heap, &mut r, 0);
        let weak = heap
            .alloc(
                W0,
                &mut r,
                AllocRequest::new(class(11), Format::Weak, 3).with_tag(Tag(5)),
            )
            .unwrap();
        r.push(weak);
        heap.begin_attempt(W0, AttemptId(9));
        let h_key = plain(&mut heap, &mut r, 0);
        heap.end_attempt(W0, AttemptId(9)).unwrap();
        // No allocation from here on: the oops stay where they are.
        heap.complete_value(f_key, 0xE7E7).unwrap();
        let pairs = [
            (a, a_key, c_key),
            (b, b_key, b_value),
            (c, c_key, c_value),
            (d, d_key, d_value),
            (e, Oop::small_integer(7).unwrap(), e_value),
            (f, f_key, f_value),
            (g, g_key, g_value),
            (h, h_key, h_value),
        ];
        for (eph, key, value) in pairs {
            heap.set_slot(eph, 0, key);
            heap.set_slot(eph, 1, value);
        }
        heap.set_slot(b_value, 0, b_key);
        heap.set_slot(b_value, 1, d_key);
        heap.set_slot(weak, 0, c_key);
        heap.set_slot(weak, 1, b_key);
        heap.set_slot(weak, 2, b_value);
        r.oops = vec![a, a_key, b, c, d, e, f, g, h, weak];
        heap.discard_attempt(AttemptId(9)).unwrap();
        let before = heap.stats();
        heap.collect(&mut [&mut r]);
        let after = heap.stats();
        let nil = heap.nil();
        let [a, a_key, b, c, d, e, f, g, h, weak] = <[Oop; 10]>::try_from(&r[..]).unwrap();
        for eph in [a, b, c, d, e, f, g, h] {
            assert_eq!(heap.format(eph), Format::Ephemeron, "kind 5 is kept");
        }
        assert_eq!(heap.slot(a, 0), a_key, "(a) its key is a root");
        let c_key = heap.slot(a, 1);
        assert_ne!(c_key, nil, "(a) its value part is kept");
        assert_eq!(heap.slot(c, 0), c_key, "(c) reached through a's value part");
        assert_ne!(heap.slot(c, 1), nil, "(c) its value part is kept");
        assert_eq!([heap.slot(b, 0), heap.slot(b, 1)], [nil; 2], "(b) cleared");
        assert_eq!([heap.slot(d, 0), heap.slot(d, 1)], [nil; 2], "(d) cleared");
        assert_eq!(heap.slot(e, 0), Oop::small_integer(7).unwrap(), "(e)");
        assert_ne!(heap.slot(e, 1), nil, "(e) never clears");
        assert_eq!(heap.ident_hash(heap.slot(f, 0)), 0xE7E7, "(f)");
        assert_ne!(heap.slot(f, 1), nil, "(f) never clears");
        assert!(
            heap.slot(g, 0) != nil && heap.slot(g, 1) != nil,
            "(g) region 0 holds strongly"
        );
        assert_eq!([heap.slot(h, 0), heap.slot(h, 1)], [nil; 2], "(h) cleared");
        assert_eq!(
            heap.slot(weak, 0),
            c_key,
            "kept by a's surviving value part"
        );
        assert_eq!(
            [heap.slot(weak, 1), heap.slot(weak, 2)],
            [nil; 2],
            "b's key and value part gone with b"
        );
        assert_eq!(
            after.ephemerons_cleared - before.ephemerons_cleared,
            3,
            "b, d and h"
        );
        assert_eq!(after.weak_held_strongly - before.weak_held_strongly, 1, "g");
    });
}

#[test]
fn a_chain_of_ephemerons_defers_and_releases_each_once() {
    at_every_count(|| {
        // ADR-023 D.1: n ephemerons in a chain — each value part the next key —, copied and decided
        // last link first, so that every link but the first waits for its key: the first key a root,
        // n − 1 deferrals, each released once by the copy of its key, every link kept; the same chain
        // without its first key rooted defers all n and clears all n.
        for rooted in [true, false] {
            let n = 1_000;
            let mut heap = heap(52, 1);
            let mut r = RootSet::new();
            let links = plain(&mut heap, &mut r, n);
            let mut keys = Vec::new();
            for _ in 0..=n {
                keys.push(plain(&mut heap, &mut r, 0));
            }
            let mut chain = Vec::new();
            for _ in 0..n {
                chain.push(ephemeron(&mut heap, &mut r, 5, 1));
            }
            // No allocation from here on.
            for (k, &eph) in chain.iter().enumerate() {
                heap.set_slot(eph, 0, keys[k]);
                heap.set_slot(eph, 1, keys[k + 1]);
                heap.set_slot(links, n - 1 - k, eph);
            }
            r.oops = vec![links];
            if rooted {
                r.push(keys[0]);
            }
            let before = heap.stats();
            heap.collect(&mut [&mut r]);
            let after = heap.stats();
            let links = r[0];
            let deferred = after.ephemerons_deferred - before.ephemerons_deferred;
            let cleared = after.ephemerons_cleared - before.ephemerons_cleared;
            if rooted {
                assert_eq!((deferred, cleared), (n as u64 - 1, 0));
                for k in 0..n {
                    let eph = heap.slot(links, n - 1 - k);
                    assert_ne!(heap.slot(eph, 0), heap.nil(), "link {k} kept");
                    if k + 1 < n {
                        let next = heap.slot(links, n - 2 - k);
                        assert_eq!(
                            heap.slot(eph, 1),
                            heap.slot(next, 0),
                            "link {k} reaches the next"
                        );
                    }
                }
            } else {
                assert_eq!((deferred, cleared), (n as u64, n as u64));
                for k in 0..n {
                    let eph = heap.slot(links, k);
                    assert_eq!([heap.slot(eph, 0), heap.slot(eph, 1)], [heap.nil(); 2]);
                }
            }
        }
    });
}

/// The model of one node of [`the_ephemeron_fixpoint_agrees_with_a_model_of_reachability`]'s
/// graphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Node {
    Plain,
    /// An ephemeron; `true` for region 0's, which holds strongly.
    Ephemeron(bool),
    /// A weak object; `true` for region 0's.
    Weak(bool),
}

/// A model slot: `None` nil, `Some(Err(n))` the SmallInteger `n`, `Some(Ok(i))` node `i`.
type MSlot = Option<Result<usize, i64>>;

#[test]
fn the_ephemeron_fixpoint_agrees_with_a_model_of_reachability() {
    at_every_count(|| {
        // ADR-023 D.1 against a model: random graphs of plain objects, ephemerons and weak objects,
        // private (tag 5, application-weak) and region 0's (strong), with immediates among their
        // slots and keys; the model's survivors are the least fixpoint of the strong edges — a weak
        // object's slots none unless it is strong, an ephemeron's slots once its key is an immediate
        // or a survivor. After one collection every node survives exactly when the model says — read
        // through an allocation-weak registry (tag 0), which keeps nothing —, every surviving
        // ephemeron is whole or cleared and every surviving weak slot kept or cleared as the model
        // says, and no ephemeron was deferred twice.
        for seed in 0..40u64 {
            let mut rng = Rng(seed * 7_919 + 3);
            let n = 60 + rng.below(240) as usize;
            let mut heap = heap(60 + seed, 1);
            let mut all = RootSet::new();
            let registry = heap
                .alloc(
                    W0,
                    &mut all,
                    AllocRequest::new(class(11), Format::Weak, n).with_tag(Tag(0)),
                )
                .unwrap();
            all.push(registry);
            let mut nodes = Vec::with_capacity(n);
            let mut slots: Vec<Vec<MSlot>> = Vec::with_capacity(n);
            for _ in 0..n {
                let strong = rng.chance(15);
                let node = match rng.below(10) {
                    0..=3 => Node::Plain,
                    4..=7 => Node::Ephemeron(strong),
                    _ => Node::Weak(strong),
                };
                let tag = |s: bool| if s { 2 } else { 5 };
                let (format, len, tag) = match node {
                    Node::Plain => (Format::Pointers, rng.below(4) as usize, 5),
                    Node::Ephemeron(s) => (Format::Ephemeron, 1 + rng.below(3) as usize, tag(s)),
                    Node::Weak(s) => (Format::Weak, 1 + rng.below(3) as usize, tag(s)),
                };
                let o = heap
                    .alloc(
                        W0,
                        &mut all,
                        AllocRequest::new(class(16), format, len).with_tag(Tag(tag)),
                    )
                    .unwrap();
                all.push(o);
                nodes.push(node);
                slots.push(vec![None; len]);
            }
            // No allocation from here on.
            for i in 0..n {
                for k in 0..slots[i].len() {
                    let slot = match rng.below(10) {
                        0 => None,
                        1 => Some(Err(rng.below(100) as i64)),
                        _ => Some(Ok(rng.below(n as u64) as usize)),
                    };
                    slots[i][k] = slot;
                    let oop = match slot {
                        None => heap.nil(),
                        Some(Err(v)) => Oop::small_integer(v).unwrap(),
                        Some(Ok(j)) => all[1 + j],
                    };
                    heap.set_slot(all[1 + i], k, oop);
                }
                heap.set_slot(all[0], i, all[1 + i]);
            }
            let roots: Vec<usize> = (0..n).filter(|_| rng.chance(8)).collect();
            // The model: the least fixpoint.
            let mut live = vec![false; n];
            for &i in &roots {
                live[i] = true;
            }
            loop {
                let mut changed = false;
                for i in 0..n {
                    if !live[i] {
                        continue;
                    }
                    let traced = match nodes[i] {
                        Node::Plain | Node::Ephemeron(true) | Node::Weak(true) => true,
                        Node::Ephemeron(false) => match slots[i][0] {
                            Some(Ok(key)) => live[key],
                            _ => true,
                        },
                        Node::Weak(false) => false,
                    };
                    if traced {
                        for slot in &slots[i] {
                            if let Some(Ok(j)) = *slot
                                && !live[j]
                            {
                                live[j] = true;
                                changed = true;
                            }
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
            let mut held = RootSet::new();
            held.push(all[0]);
            for &i in &roots {
                held.push(all[1 + i]);
            }
            drop(all);
            let before = heap.stats();
            heap.collect(&mut [&mut held]);
            let after = heap.stats();
            let registry = held[0];
            let nil = heap.nil();
            let now = |i: usize| heap.slot(registry, i);
            let expect = |slot: MSlot| match slot {
                None => nil,
                Some(Err(v)) => Oop::small_integer(v).unwrap(),
                Some(Ok(j)) => now(j),
            };
            let mut cleared = 0;
            let mut ephemerons = 0;
            for i in 0..n {
                assert_eq!(
                    now(i) != nil,
                    live[i],
                    "seed {seed}: node {i} ({:?})",
                    nodes[i]
                );
                if !live[i] {
                    continue;
                }
                let o = now(i);
                let whole: Vec<Oop> = slots[i].iter().map(|&s| expect(s)).collect();
                let actual: Vec<Oop> = (0..slots[i].len()).map(|k| heap.slot(o, k)).collect();
                match nodes[i] {
                    Node::Plain | Node::Ephemeron(true) | Node::Weak(true) => {
                        assert_eq!(actual, whole, "seed {seed}: node {i} whole")
                    }
                    Node::Ephemeron(false) => {
                        ephemerons += 1;
                        let reached = match slots[i][0] {
                            Some(Ok(key)) => live[key],
                            _ => true,
                        };
                        if reached {
                            assert_eq!(actual, whole, "seed {seed}: ephemeron {i} kept");
                        } else {
                            cleared += 1;
                            assert!(
                                actual.iter().all(|&o| o == nil),
                                "seed {seed}: ephemeron {i} cleared"
                            );
                        }
                    }
                    Node::Weak(false) => {
                        for (k, &slot) in slots[i].iter().enumerate() {
                            let kept = match slot {
                                Some(Ok(j)) => live[j],
                                _ => true,
                            };
                            let want = if kept { expect(slot) } else { nil };
                            assert_eq!(actual[k], want, "seed {seed}: weak {i} slot {k}");
                        }
                    }
                }
            }
            assert_eq!(
                after.ephemerons_cleared - before.ephemerons_cleared,
                cleared,
                "seed {seed}"
            );
            assert!(
                after.ephemerons_deferred - before.ephemerons_deferred <= ephemerons,
                "seed {seed}: each ephemeron deferred at most once"
            );
        }
    });
}

/// A root holder standing in for slice WS-W2.3's ledger (ADR-023 D.4): pairs `(tag, key, value
/// part)` it names as ephemeron roots while a collection traces it — tracing them strongly at
/// any other time —, and what it is told after each fixpoint: its reached pairs written back, its
/// unreached ones dropped unread.
struct StandInHolder {
    pairs: std::sync::Mutex<Vec<(u64, Oop, Vec<Oop>)>>,
    unreached: std::sync::Mutex<Vec<u64>>,
}

impl mt_heap::EphemeronRootHolder for StandInHolder {
    fn settle(&self, settled: &[mt_heap::SettledEphemeronRoot<'_>]) {
        let mut pairs = self.pairs.lock().unwrap();
        for pair in settled {
            let k = pairs.iter().position(|p| p.0 == pair.tag).unwrap();
            match pair.key {
                Some(key) => {
                    pairs[k].1 = key;
                    pairs[k].2 = pair.value_part.to_vec();
                }
                None => {
                    assert!(pair.value_part.is_empty() && !pair.reached());
                    pairs.remove(k);
                    self.unreached.lock().unwrap().push(pair.tag);
                }
            }
        }
    }
}

/// The stand-in's root set: its holder, shared with the collection, and its strong roots.
struct StandInRoots {
    holder: std::sync::Arc<StandInHolder>,
    strong: RootSet,
}

impl Roots for StandInRoots {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        self.strong.trace(visit, visitor);
        let holder: std::sync::Arc<dyn mt_heap::EphemeronRootHolder> = self.holder.clone();
        let mut pairs = self.holder.pairs.lock().unwrap();
        match mt_heap::EphemeronRoots::open(&holder) {
            Some(mut roots) => {
                for (tag, key, values) in pairs.iter() {
                    roots.name(*tag, *key, values);
                }
            }
            None => {
                for (_, key, values) in pairs.iter_mut() {
                    visitor(key);
                    values.iter_mut().for_each(&mut *visitor);
                }
            }
        }
    }
}

#[test]
fn a_root_holder_names_ephemeron_roots_and_learns_which_keys_were_not_reached() {
    at_every_count(|| {
        // ADR-023 D.4 (slice WS-W2.2's interface, for WS-W2.3's idle actors): a stand-in holder names
        // pairs — a key it does not trace, a value part traced only once the key is reached — and,
        // after the fixpoint, learns which keys were not reached: (1) a key a strong root reaches,
        // (2) a key only its own value part reaches, (3) a key reached only through a heap
        // ephemeron's value part whose key is a root, (4) a key reached only through pair 1's value
        // part, (5) a key reached only through its own value part and pair 2's (unreached with 2),
        // (6) an immediate key, (7) a key in a discarded chunk. The reached pairs come back
        // relocated, and the holder writes them back; a weak slot of an unreached key is cleared in
        // the same collection. Outside a collection — an image save's enumeration of its persisted
        // roots — the holder traces its pairs strongly, and they travel in the image.
        let mut heap = heap(53, 1);
        let mut r = RootSet::new();
        let k1 = plain(&mut heap, &mut r, 0);
        let v1 = plain(&mut heap, &mut r, 1);
        let k2 = plain(&mut heap, &mut r, 0);
        let v2 = plain(&mut heap, &mut r, 2);
        let k3 = plain(&mut heap, &mut r, 0);
        let v3 = plain(&mut heap, &mut r, 0);
        let k4 = plain(&mut heap, &mut r, 0);
        let k5 = plain(&mut heap, &mut r, 0);
        let v6 = plain(&mut heap, &mut r, 0);
        let heap_eph = ephemeron(&mut heap, &mut r, 5, 1);
        let heap_key = plain(&mut heap, &mut r, 0);
        let weak = heap
            .alloc(
                W0,
                &mut r,
                AllocRequest::new(class(11), Format::Weak, 2).with_tag(Tag(5)),
            )
            .unwrap();
        r.push(weak);
        heap.begin_attempt(W0, AttemptId(4));
        let k7 = plain(&mut heap, &mut r, 0);
        heap.end_attempt(W0, AttemptId(4)).unwrap();
        // No allocation from here on.
        heap.set_slot(v1, 0, k4);
        heap.set_slot(v2, 0, k2);
        heap.set_slot(v2, 1, k5);
        heap.set_slot(heap_eph, 0, heap_key);
        heap.set_slot(heap_eph, 1, k3);
        heap.set_slot(weak, 0, k2);
        heap.set_slot(weak, 1, k4);
        let seven = Oop::small_integer(7).unwrap();
        let holder = std::sync::Arc::new(StandInHolder {
            pairs: std::sync::Mutex::new(vec![
                (1, k1, vec![v1]),
                (2, k2, vec![v2]),
                (3, k3, vec![v3, seven]),
                (4, k4, vec![]),
                (5, k5, vec![k5]),
                (6, seven, vec![v6]),
                (7, k7, vec![v1]),
            ]),
            unreached: std::sync::Mutex::new(Vec::new()),
        });
        let mut stand_in = StandInRoots {
            holder: holder.clone(),
            strong: RootSet {
                oops: vec![k1, heap_eph, heap_key, weak],
            },
        };
        drop(r);
        heap.discard_attempt(AttemptId(4)).unwrap();
        heap.collect(&mut [&mut stand_in]);
        let mut unreached = holder.unreached.lock().unwrap().clone();
        unreached.sort_unstable();
        assert_eq!(unreached, [2, 5, 7], "pairs 2, 5 and 7 were not reached");
        let pairs = holder.pairs.lock().unwrap().clone();
        let [k1, heap_eph, _, weak] = <[Oop; 4]>::try_from(&stand_in.strong[..]).unwrap();
        let pair = |tag: u64| pairs.iter().find(|p| p.0 == tag).unwrap().clone();
        assert_eq!(pair(1).1, k1, "pair 1's key relocated with the root");
        let v1 = pair(1).2[0];
        let k4 = heap.slot(v1, 0);
        assert_eq!(pair(4).1, k4, "pair 4 reached through pair 1's value part");
        assert_eq!(
            pair(3).1,
            heap.slot(heap_eph, 1),
            "pair 3 reached through a heap ephemeron's value part"
        );
        assert_eq!(pair(3).2[1], seven);
        assert_eq!(pair(6).1, seven, "an immediate key is reached");
        assert!(heap.contains(pair(6).2[0]));
        assert_eq!(
            heap.slot(weak, 0),
            heap.nil(),
            "the unreached key's weak slot cleared"
        );
        assert_eq!(
            heap.slot(weak, 1),
            k4,
            "a reached pair's key keeps its weak slot"
        );
        // A second collection: every pair left is reached again, nothing more is dropped.
        heap.collect(&mut [&mut stand_in]);
        assert_eq!(holder.unreached.lock().unwrap().len(), 3);
        assert_eq!(holder.pairs.lock().unwrap().len(), 4);
        // An image save: its collection names the pairs; its enumeration of the persisted roots,
        // outside the collection's root tracing, traces them strongly, after the strong roots.
        let image = heap
            .save(&mut [&mut stand_in], &ImageMeta::default())
            .unwrap();
        let loaded = Heap::load_with(&image, BASE_B, 1 << 20).unwrap();
        let tags: Vec<u64> = holder.pairs.lock().unwrap().iter().map(|p| p.0).collect();
        assert_eq!(tags, [1, 3, 4, 6]);
        // The four strong roots, then each pair's key and value part: 1 (k1, v1), 3 (k3, v3, 7),
        // 4 (k4) and 6 (7, v6).
        let persisted = &loaded.roots;
        assert_eq!(persisted.len(), 4 + 2 + 3 + 1 + 2);
        assert_eq!(
            persisted[4], persisted[0],
            "pair 1's key is the strong root k1"
        );
        assert_eq!(
            loaded.heap.slot(persisted[5], 0),
            persisted[9],
            "v1 reaches pair 4's key"
        );
        assert_eq!([persisted[8], persisted[10]], [seven; 2]);
    });
}

#[test]
fn ephemerons_keep_their_format_and_live_referents_through_save_and_load() {
    at_every_count(|| {
        // ADR-023 D.6 (slice WS-W2.2): kind 5 travels in the image; the save's collection applies the
        // session's policy — a lent tag 6 strong, tag 5 application-weak —, so of two ephemerons
        // whose key only their own value part reaches, the private one is cleared and the lent one
        // kept; and the load holds every ephemeron strongly, so the kept one survives the relocation,
        // where B.2's table without the tables would clear it — as the loaded heap's own collection
        // then does. An ephemeron is never a value's: completion refuses it, and so does the loader.
        let mut heap = heap(54, 1);
        let hooks = std::sync::Arc::new(TablesStandIn {
            lent: vec![6],
            owners: Vec::new(),
            reported: std::sync::Mutex::new(Vec::new()),
        });
        assert!(heap.set_collection_hooks(hooks as std::sync::Arc<dyn CollectionHooks>));
        let mut r = RootSet::new();
        for tag in [5u32, 6] {
            ephemeron(&mut heap, &mut r, tag, 1);
            plain(&mut heap, &mut r, 0);
            plain(&mut heap, &mut r, 1);
            let [eph, key, value] = <[Oop; 3]>::try_from(&r[r.len() - 3..]).unwrap();
            heap.set_slot(value, 0, key);
            heap.set_slot(eph, 0, key);
            heap.set_slot(eph, 1, value);
            r.oops.truncate(r.len() - 2);
        }
        let image = heap.save(&mut [&mut r], &ImageMeta::default()).unwrap();
        let (private, lent) = (r[0], r[1]);
        assert_eq!(
            [heap.slot(private, 0), heap.slot(private, 1)],
            [heap.nil(); 2],
            "the save cleared tag 5's"
        );
        assert_ne!(heap.slot(lent, 0), heap.nil(), "the save kept the lent one");
        let loaded = Heap::load_with(&image, BASE_B, 1 << 20).unwrap();
        let mut h = loaded.heap;
        let (private, lent) = (loaded.roots[0], loaded.roots[1]);
        assert_eq!(
            [h.format(private), h.format(lent)],
            [Format::Ephemeron; 2],
            "kind 5 restored"
        );
        assert_eq!(h.slot(private, 0), h.nil());
        let key = h.slot(lent, 0);
        assert_ne!(key, h.nil(), "the load holds the ephemeron strongly (D.6)");
        assert_eq!(
            h.slot(h.slot(lent, 1), 0),
            key,
            "its value part reaches its key"
        );
        assert_eq!(h.tag(lent), Tag(6));
        let mut held = RootSet {
            oops: loaded.roots.clone(),
        };
        h.collect(&mut [&mut held]);
        assert_eq!(
            h.slot(held[1], 0),
            h.nil(),
            "without hooks tag 6 is private: cleared by the loaded heap's collection"
        );
        let mut r = RootSet::new();
        let value_eph = h
            .alloc(
                W0,
                &mut r,
                AllocRequest::new(class(15), Format::Ephemeron, 2).in_branch(Branch::Value),
            )
            .unwrap();
        assert_eq!(
            h.complete_value(value_eph, 1),
            Err(mt_heap::CompletionError::Ephemeron)
        );
        assert!(!h.is_completed(value_eph));
        r.push(value_eph);
        let forged = h.save(&mut [&mut r], &ImageMeta::default()).unwrap();
        assert_eq!(
            Heap::load_with(&forged, BASE_A, 1 << 20).err(),
            Some(ImageError::Corrupt("an ephemeron in the value branch"))
        );
    });
}

#[test]
fn value_completion_sets_hash_and_tag_and_survives_relocation() {
    at_every_count(|| {
        let mut heap = heap(21, 1);
        let mut roots = RootSet::new();
        let v = heap
            .alloc(
                W0,
                &mut roots,
                AllocRequest::pointers(class(9), 2)
                    .in_branch(Branch::Value)
                    .with_tag(Tag::subdivision(5).unwrap()),
            )
            .unwrap();
        let i = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(9), 0))
            .unwrap();
        roots.extend([v, i]);
        assert_eq!(
            (heap.branch(v), heap.is_completed(v), heap.tag(v)),
            (Branch::Value, false, Tag(5))
        );
        assert_eq!(
            heap.complete_value(i, 1),
            Err(mt_heap::CompletionError::NotValueBranch)
        );
        heap.complete_value(v, 0xFEED_FACE).unwrap();
        assert_eq!(
            (heap.is_completed(v), heap.ident_hash(v), heap.tag(v)),
            (true, 0xFEED_FACE, Tag::VALUE)
        );
        assert_eq!(
            heap.complete_value(v, 1),
            Err(mt_heap::CompletionError::AlreadyCompleted)
        );
        heap.set_tag(i, Tag::subdivision(7).unwrap());
        heap.collect(&mut [&mut roots]);
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let loaded = Heap::load_with(&image, BASE_B, 1 << 20).unwrap();
        for (h, r) in [(&heap, &roots.oops), (&loaded.heap, &loaded.roots)] {
            assert_eq!(
                (
                    h.is_completed(r[0]),
                    h.ident_hash(r[0]),
                    h.tag(r[0]),
                    h.header0(r[0]).branch()
                ),
                (true, 0xFEED_FACE, Tag::VALUE, Branch::Value)
            );
            assert_eq!(h.tag(r[1]), Tag(7));
        }
    });
}

/// ADR-016 §2 and the ADR-001 amendment: completion computes the reference-free mark (FORMAT
/// bit 14) from the slots' marks in one pass, byte and word values always qualify, an identity
/// reference anywhere below a value leaves it clear, the collector and the image keep it, and
/// the loader rejects a mark that a value's slots do not support.
#[test]
fn reference_free_marks_follow_completion_and_survive_collection_and_images() {
    at_every_count(|| {
        let mut heap = heap(23, 1);
        let mut roots = RootSet::new();
        let value = |heap: &mut Heap, roots: &mut RootSet, slots: &[Oop]| -> Oop {
            let v = heap
                .alloc(
                    W0,
                    roots,
                    AllocRequest::pointers(class(9), slots.len()).in_branch(Branch::Value),
                )
                .unwrap();
            for (k, &s) in slots.iter().enumerate() {
                heap.set_slot(v, k, s);
            }
            heap.complete_value(v, 7).unwrap();
            roots.push(v);
            v
        };
        // Root 0: a value over an identity object (the first object copied into the image).
        let identity = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(8), 0))
            .unwrap();
        roots.push(identity);
        let over_identity = value(&mut heap, &mut roots, &[identity]);
        roots.oops.swap(0, 1);
        assert!(!heap.is_reference_free(over_identity));
        // nil (an identity object in this heap) counts as reference-free by definition.
        let nil = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(8), 0))
            .unwrap();
        roots.push(nil);
        heap.set_nil(nil);
        let one = Oop::small_integer(1).unwrap();
        let a = Oop::character(97).unwrap();
        let flat = value(&mut heap, &mut roots, &[one, a, nil]);
        assert!(heap.is_reference_free(flat));
        assert!(heap.header0(flat).completed() && heap.header0(flat).reference_free());
        // Byte and word values qualify at once; construction storage never carries the mark.
        let text = heap
            .alloc(
                W0,
                &mut roots,
                AllocRequest::bytes(class(10), 5000).in_branch(Branch::Value),
            )
            .unwrap();
        roots.push(text);
        assert!(
            !heap.is_reference_free(text),
            "construction storage is unmarked"
        );
        heap.complete_value(text, 3).unwrap();
        let words = heap
            .alloc(
                W0,
                &mut roots,
                AllocRequest::new(class(11), Format::Words, 1).in_branch(Branch::Value),
            )
            .unwrap();
        roots.push(words);
        heap.complete_value(words, 4).unwrap();
        assert!(heap.is_reference_free(text) && heap.is_reference_free(words));
        // A deep chain of values: each completion reads only its own slots' marks.
        let mut chain = flat;
        for _ in 0..1000 {
            chain = value(&mut heap, &mut roots, &[chain, text]);
        }
        assert!(heap.is_reference_free(chain));
        // One identity reference anywhere below poisons every value above it.
        let mut poisoned = over_identity;
        for _ in 0..10 {
            poisoned = value(&mut heap, &mut roots, &[flat, poisoned]);
            assert!(!heap.is_reference_free(poisoned));
        }
        // Identity objects never carry the mark, even read-only ones.
        let literal = heap
            .alloc(
                W0,
                &mut roots,
                AllocRequest::pointers(class(8), 1).with_tag(Tag::VALUE),
            )
            .unwrap();
        roots.push(literal);
        assert!(!heap.is_reference_free(literal));
        assert!(heap.keeps_reference_free(one) && heap.keeps_reference_free(nil));
        assert!(!heap.keeps_reference_free(literal) && !heap.keeps_reference_free(Oop::NULL));
        let expected: Vec<bool> = roots
            .oops
            .iter()
            .map(|&o| heap.is_reference_free(o))
            .collect();
        assert!(expected.iter().filter(|&&m| m).count() > 1000);
        // The collector copies the mark with the header; the image saves and restores it.
        heap.collect(&mut [&mut roots]);
        let after_gc: Vec<bool> = roots
            .oops
            .iter()
            .map(|&o| heap.is_reference_free(o))
            .collect();
        assert_eq!(after_gc, expected);
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let loaded = Heap::load_with(&image, BASE_B, 1 << 22).unwrap();
        let restored: Vec<bool> = loaded
            .roots
            .iter()
            .map(|&o| loaded.heap.is_reference_free(o))
            .collect();
        assert_eq!(restored, expected);
        // A mark the slots do not support is a corrupt image: set it on the first object copied,
        // the value over an identity object.
        let heap_segment =
            u64::from_le_bytes(image[80 + 24 + 8..80 + 24 + 16].try_into().unwrap()) as usize;
        let first_header = heap_segment
            + 8
            + 16 * u64::from_le_bytes(image[heap_segment..heap_segment + 8].try_into().unwrap())
                as usize;
        let mut forged = image.clone();
        forged[first_header + 1] |= 1 << 6;
        assert_eq!(
            Heap::load_with(&forged, BASE_B, 1 << 22).err(),
            Some(ImageError::Corrupt(
                "reference-free mark on an object that is not a reference-free value"
            ))
        );
    });
}

/// The byte offset in `image` of the H0 word of the completed value whose H1 is `hash` with
/// [`Tag::VALUE`]: its H1 found once at a word boundary (the segments are 8-byte aligned).
fn header_of_value(image: &[u8], hash: u32) -> usize {
    let h1 = mt_core::Header1::new(hash, Tag::VALUE).raw().to_le_bytes();
    let found: Vec<usize> = (8..image.len() - 7)
        .step_by(8)
        .filter(|&k| image[k..k + 8] == h1)
        .collect();
    assert_eq!(found.len(), 1, "the H1 of hash {hash:#x} occurs once");
    found[0] - 8
}

/// `image` with the format kind (FORMAT bits 8–13, the low six bits of H0's second byte) of the
/// object whose H0 is at `h0` set to `kind`.
fn with_kind(image: &[u8], h0: usize, kind: u8) -> Vec<u8> {
    let mut forged = image.to_vec();
    forged[h0 + 1] = (forged[h0 + 1] & !0x3F) | kind;
    forged
}

/// ADR-021 E.4 b and the ADR-001 amendment of slice WS-A11.3: completion gives a byte value whose
/// bytes are all ASCII the format kind `variableByteAscii`, and no other object; the kind reads
/// as `Bytes`, the collector and the image keep it, the loader rejects it on bytes that are not
/// all ASCII and on construction storage, and a completed value of the plain kind whatever its
/// bytes — an image of layout 8's — is valid.
#[test]
fn ascii_kind_follows_completion_and_survives_collection_and_images() {
    at_every_count(|| {
        let mut heap = heap(25, 1);
        let mut roots = RootSet::new();
        let nil = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(8), 0))
            .unwrap();
        roots.push(nil);
        heap.set_nil(nil);
        let mut long = b"0123456789abcdef".repeat(1024);
        long.push(0x7F);
        let mut late = vec![b'a'; 16];
        late.push(0x80);
        // (bytes, whether all ASCII); each completed with the hash 0xA5C1_0000 + its position.
        let cases: Vec<(Vec<u8>, bool)> = vec![
            (Vec::new(), true),
            (b"abc".to_vec(), true),
            (b"exactly8".to_vec(), true),
            (long, true),
            ("h\u{e9}llo".as_bytes().to_vec(), false),
            (late, false),
            (vec![0xFF], false),
            (vec![0x7F; 9], true),
        ];
        let mut values = Vec::new();
        for (k, (bytes, _)) in cases.iter().enumerate() {
            let v = heap
                .alloc(
                    W0,
                    &mut roots,
                    AllocRequest::bytes(class(10), bytes.len()).in_branch(Branch::Value),
                )
                .unwrap();
            heap.set_bytes(v, bytes);
            assert!(!heap.is_ascii(v), "construction storage is the plain kind");
            heap.complete_value(v, 0xA5C1_0000 + k as u32).unwrap();
            roots.push(v);
            values.push(v);
        }
        for (v, (bytes, ascii)) in values.iter().zip(&cases) {
            assert_eq!(heap.is_ascii(*v), *ascii, "{bytes:?}");
            assert_eq!(heap.header0(*v).ascii(), *ascii);
            assert_eq!(heap.format(*v), Format::Bytes, "the kind reads as Bytes");
            assert_eq!(heap.bytes(*v), &bytes[..]);
            assert!(heap.is_reference_free(*v) && heap.is_completed(*v));
        }
        // Words, pointer values and byte identity objects never take the kind, nor do immediates.
        let words = heap
            .alloc(
                W0,
                &mut roots,
                AllocRequest::new(class(11), Format::Words, 1).in_branch(Branch::Value),
            )
            .unwrap();
        heap.complete_value(words, 4).unwrap();
        roots.push(words);
        let pointers = heap
            .alloc(
                W0,
                &mut roots,
                AllocRequest::pointers(class(9), 0).in_branch(Branch::Value),
            )
            .unwrap();
        heap.complete_value(pointers, 5).unwrap();
        roots.push(pointers);
        let buffer = heap
            .allocator(W0, &mut [&mut roots])
            .alloc_bytes(
                class(3),
                b"ascii",
                Tag::RUNTIME,
                AllocationClass::Application,
            )
            .unwrap();
        roots.push(buffer);
        assert!(!heap.is_ascii(words) && !heap.is_ascii(pointers) && !heap.is_ascii(buffer));
        assert!(!heap.is_ascii(Oop::small_integer(1).unwrap()) && !heap.is_ascii(Oop::NULL));
        let expected: Vec<bool> = roots.oops.iter().map(|&o| heap.is_ascii(o)).collect();
        assert_eq!(expected.iter().filter(|&&a| a).count(), 5);
        // The collector copies the kind with the header; the image saves and restores it.
        heap.collect(&mut [&mut roots]);
        let after_gc: Vec<bool> = roots.oops.iter().map(|&o| heap.is_ascii(o)).collect();
        assert_eq!(after_gc, expected);
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let loaded = Heap::load_with(&image, BASE_B, 1 << 22).unwrap();
        let restored: Vec<bool> = loaded
            .roots
            .iter()
            .map(|&o| loaded.heap.is_ascii(o))
            .collect();
        assert_eq!(restored, expected);
        for (k, (bytes, _)) in cases.iter().enumerate() {
            assert_eq!(loaded.heap.bytes(loaded.roots[k + 1]), &bytes[..]);
        }
        // The kind on bytes that are not all ASCII — the first byte, the last of a partial word —
        // or on construction storage is a corrupt image.
        let corrupt = Some(ImageError::Corrupt(
            "ASCII kind on an object that is not an all-ASCII byte value",
        ));
        for k in [4, 5, 6] {
            let h0 = header_of_value(&image, 0xA5C1_0000 + k);
            assert_eq!(
                image[h0 + 1] & 0x3F,
                1,
                "a non-ASCII value has the plain kind"
            );
            let forged = with_kind(&image, h0, Format::BYTES_ASCII_KIND);
            assert_eq!(Heap::load_with(&forged, BASE_B, 1 << 22).err(), corrupt);
        }
        let abc = header_of_value(&image, 0xA5C1_0001);
        let mut storage = image.clone();
        // COMPLETED and REFERENCE_FREE cleared: construction storage of the ASCII kind.
        storage[abc] &= !(1 << 4);
        storage[abc + 1] &= !(1 << 6);
        assert_eq!(Heap::load_with(&storage, BASE_B, 1 << 22).err(), corrupt);
        // A completed ASCII value of the plain kind, as a binary of layout 8 wrote it, is valid and
        // reads as before: "not known to be all ASCII".
        let old = with_kind(&image, abc, Format::Bytes as u8);
        let reloaded = Heap::load_with(&old, BASE_B, 1 << 22).unwrap();
        let twin = reloaded.roots[2];
        assert!(!reloaded.heap.is_ascii(twin) && reloaded.heap.is_completed(twin));
        assert_eq!(reloaded.heap.bytes(twin), b"abc");
        assert!(
            reloaded.heap.is_ascii(reloaded.roots[4]),
            "the others keep theirs"
        );
    });
}

#[test]
fn byte_word_and_overflow_length_objects() {
    at_every_count(|| {
        let mut heap = heap(4, 1);
        let mut roots = RootSet::new();
        let s = heap
            .allocator(W0, &mut [&mut roots])
            .alloc_bytes(
                class(3),
                b"ManyTalk!",
                Tag::RUNTIME,
                AllocationClass::Application,
            )
            .unwrap();
        roots.push(s);
        assert_eq!(
            (
                heap.len(s),
                heap.object_words(s),
                heap.bytes(s),
                heap.byte(s, 8)
            ),
            (9, 4, &b"ManyTalk!"[..], b'!')
        );
        heap.set_byte(s, 0, b'm');
        heap.set_byte(s, 1, b'A');
        assert_eq!(heap.bytes(s), b"mAnyTalk!");
        let w = heap
            .alloc(W0, &mut roots, AllocRequest::words(class(3), 2))
            .unwrap();
        roots.push(w);
        heap.set_word(w, 1, u64::MAX);
        assert_eq!((heap.word(w, 0), heap.word(w, 1)), (0, u64::MAX));
        let big_len = mt_core::Header0::MAX_SIZE as usize + 1;
        let big = heap
            .alloc(W0, &mut roots, AllocRequest::bytes(class(3), big_len))
            .unwrap();
        roots.push(big);
        assert!(heap.header0(big).overflow_length());
        assert_eq!(
            (heap.len(big), heap.object_words(big)),
            (big_len, 3 + big_len / 8)
        );
        heap.set_byte(big, big_len - 1, 0xAB);
        heap.collect(&mut [&mut roots]);
        assert_eq!(
            (
                heap.bytes(roots[0]),
                heap.word(roots[1], 1),
                heap.len(roots[2]),
                heap.byte(roots[2], big_len - 1)
            ),
            (&b"mAnyTalk!"[..], u64::MAX, big_len, 0xAB)
        );
        assert_eq!(
            heap.alloc(
                W0,
                &mut roots,
                AllocRequest::bytes(class(3), mt_heap::MAX_LEN + 1)
            ),
            Err(AllocError::LengthTooLarge(mt_heap::MAX_LEN + 1))
        );
    });
}

#[test]
fn units_of_byte_and_word_objects_read_and_update_whole() {
    at_every_count(|| {
        // ADR-019 D.1 (WS-T2.2): shared byte and word objects stripe by their 64-bit units, which the
        // protocol reads and updates whole: a word object's words, the words holding a byte object's
        // bytes (little-endian). An update keeps the bits its mask leaves out, and a byte object's
        // bytes past its end stay zero whatever the mask selects.
        let mut heap = heap(4, 1);
        let mut roots = RootSet::new();
        let s = heap
            .allocator(W0, &mut [&mut roots])
            .alloc_bytes(
                class(3),
                b"ManyTalk!",
                Tag::RUNTIME,
                AllocationClass::Application,
            )
            .unwrap();
        roots.push(s);
        let w = heap
            .alloc(W0, &mut roots, AllocRequest::words(class(3), 2))
            .unwrap();
        roots.push(w);
        assert_eq!((heap.units(s), heap.units(w)), (Some(2), Some(2)));
        assert_eq!(heap.unit_seqcst(s, 0), u64::from_le_bytes(*b"ManyTalk"));
        assert_eq!(heap.unit_seqcst(s, 1), u64::from(b'!'));
        heap.update_unit_seqcst(s, 1, u64::MAX, u64::MAX);
        assert_eq!(heap.unit_seqcst(s, 1), 0xFF, "past the end stays zero");
        assert_eq!(heap.byte(s, 8), 0xFF);
        heap.update_unit_seqcst(s, 0, 0xFF << 8, u64::from(b'A') << 8);
        assert_eq!(heap.bytes(s), b"MAnyTalk\xFF");
        heap.update_unit_seqcst(w, 1, 0xFFFF, 0x1234_5678);
        assert_eq!(heap.word(w, 1), 0x5678, "the mask selects");
        assert_eq!(heap.unit_seqcst(w, 1), 0x5678);
        let p = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(3), 1))
            .unwrap();
        assert_eq!(heap.units(p), None, "a pointer object has no units");
    });
}

#[test]
fn class_table_oops_are_roots_and_immediates_resolve() {
    at_every_count(|| {
        let mut heap = heap(12, 1);
        let mut roots = RootSet::new();
        let name = heap
            .allocator(W0, &mut [&mut roots])
            .alloc_bytes(
                class(0),
                b"Point",
                Tag::RUNTIME,
                AllocationClass::Application,
            )
            .unwrap();
        let nil = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(0), 0))
            .unwrap();
        heap.set_nil(nil);
        let symbol_class = heap
            .classes_mut()
            .define(record(Format::Bytes, Branch::Identity, 0))
            .unwrap();
        let point = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: name,
                superclass: Some(symbol_class),
                ..record(Format::Pointers, Branch::Value, 2)
            })
            .unwrap();
        heap.classes_mut().set_immediates(ImmediateClasses {
            small_integer: Some(symbol_class),
            ..ImmediateClasses::default()
        });
        let p = heap
            .allocator(W0, &mut [&mut roots])
            .instantiate(point, 0, Tag::RUNTIME, AllocationClass::Admission)
            .unwrap();
        heap.set_image_root(p);
        assert_eq!(
            (
                heap.len(p),
                heap.branch(p),
                heap.class_index(p),
                heap.slot(p, 0)
            ),
            (2, Branch::Value, point, nil)
        );
        assert_eq!(
            heap.allocator(W0, &mut [&mut roots]).instantiate(
                class(77),
                0,
                Tag::RUNTIME,
                AllocationClass::Application
            ),
            Err(AllocError::NoSuchClass(class(77)))
        );
        assert_eq!(
            (
                heap.class_index_of(Oop::small_integer(3).unwrap()),
                heap.class_index_of(Oop::character(65).unwrap()),
                heap.class_index_of(Oop::NULL)
            ),
            (Some(symbol_class), None, None)
        );
        assert_eq!(heap.alloc_stats().count, [2, 1, 0, 0]);
        heap.collect(&mut [&mut roots]);
        assert_eq!(heap.slot(heap.image_root(), 1), heap.nil());
        // An image's root is its special-objects array (ADR-038 B), which `p` is not: it travels as
        // a root beside it.
        let p = heap.image_root();
        roots.push(p);
        heap.set_image_root(heap.nil());
        let image = heap.save(&mut [&mut roots], &ImageMeta::default()).unwrap();
        let loaded = Heap::load_with(&image, BASE_B, 1 << 20).unwrap();
        for (h, p) in [
            (&heap, *roots.oops.last().unwrap()),
            (&loaded.heap, *loaded.roots.last().unwrap()),
        ] {
            let rec = h.classes().get(point).unwrap();
            assert_eq!(
                (
                    h.bytes(rec.name_symbol),
                    rec.superclass,
                    rec.branch,
                    h.classes().len()
                ),
                (&b"Point"[..], Some(symbol_class), Branch::Value, 2)
            );
            assert_eq!(h.classes().immediates().small_integer, Some(symbol_class));
            assert_eq!((h.slot(p, 1), h.class_index(h.nil())), (h.nil(), class(0)));
        }
    });
}

#[test]
fn allocation_faults_and_out_of_memory_are_errors() {
    at_every_count(|| {
        let mut heap = Heap::new(HeapConfig {
            base: BASE_A,
            initial_words: 1 << 10,
            max_words: 1 << 12,
            copy_threads: copies(),
            copy_threads_at_live_words: 0,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        heap.inject_allocation_failure(AllocationClass::Settlement, 1);
        let ok = heap.alloc(
            W0,
            &mut roots,
            AllocRequest::pointers(class(1), 0).in_class(AllocationClass::Settlement),
        );
        assert!(ok.is_ok());
        assert_eq!(
            heap.alloc(
                W0,
                &mut roots,
                AllocRequest::pointers(class(1), 0).in_class(AllocationClass::Application)
            )
            .map(|_| ()),
            Ok(()),
            "other classes are unaffected"
        );
        assert_eq!(
            heap.alloc(
                W0,
                &mut roots,
                AllocRequest::pointers(class(1), 0).in_class(AllocationClass::Settlement)
            ),
            Err(AllocError::InjectedFault(AllocationClass::Settlement))
        );
        assert!(
            heap.alloc(
                W0,
                &mut roots,
                AllocRequest::pointers(class(1), 0).in_class(AllocationClass::Settlement)
            )
            .is_ok(),
            "one shot"
        );
        let mut n = 0;
        let err = loop {
            match heap.alloc(W0, &mut roots, AllocRequest::words(class(1), 100)) {
                Ok(o) => {
                    roots.push(o);
                    n += 1;
                }
                Err(e) => break e,
            }
        };
        assert!(
            matches!(
                err,
                AllocError::OutOfMemory {
                    requested_words: 102,
                    ..
                }
            ),
            "{err}"
        );
        assert!(
            n >= 30 && heap.stats().collections >= 1,
            "{n} objects before OOM, {} collections",
            heap.stats().collections
        );
        roots.clear();
        assert!(
            heap.alloc(W0, &mut roots, AllocRequest::words(class(1), 100))
                .is_ok(),
            "usable after a failed allocation"
        );
        assert_eq!(heap.epoch(), heap.stats().collections);
        assert!(!heap.in_progress());
    });
}

#[test]
fn gc_throughput_100k_live_objects() {
    let mut heap = heap(1234, 1);
    let mut roots = RootSet::new();
    let mut rng = Rng(1);
    for _ in 0..100_000 {
        let r = heap
            .alloc(W0, &mut roots, AllocRequest::pointers(class(1), 3))
            .unwrap();
        for i in 0..3 {
            if rng.chance(60) && !roots.is_empty() {
                let t = roots[rng.below(roots.len() as u64) as usize];
                heap.set_slot(r, i, t);
            }
        }
        roots.push(r);
    }
    let before = heap.stats().objects_copied;
    heap.collect(&mut [&mut roots]);
    let copied = heap.stats().objects_copied - before;
    let mut best = std::time::Duration::MAX;
    for _ in 0..5 {
        heap.collect(&mut [&mut roots]);
        best = best.min(heap.stats().last_pause);
    }
    let bytes = heap.used_words() as f64 * 8.0;
    eprintln!(
        "GC: {copied} live objects, {bytes:.0} bytes, best pause {best:?}, {:.0} MB/s, {:.1} ns/object",
        bytes / best.as_secs_f64() / 1e6,
        best.as_nanos() as f64 / copied as f64
    );
    assert_eq!(copied, 100_000);
    assert!(best < std::time::Duration::from_secs(2));
}

#[test]
fn a_resized_objects_length_travels_in_the_image_and_a_corrupt_one_is_refused() {
    // D205 (slice WS-PF6; RV-PF6's finding 4): H0's RESIZED and the length in the dropped tail
    // travel with an object through the save's collection and the load, and the loader refuses an
    // image whose RESIZED object holds no valid length — a tail slot overwritten, a byte object's
    // dropped count of zero —, as it refuses the other marks it validates.
    let corrupt = Some(ImageError::Corrupt(
        "RESIZED on an object without a valid logical length",
    ));
    let mut heap = heap(56, 1);
    let mut r = RootSet::new();
    let array = plain(&mut heap, &mut r, 10);
    let bytes = heap
        .alloc(W0, &mut r, AllocRequest::bytes(class(13), 20))
        .unwrap();
    r.push(bytes);
    let nil = heap.nil();
    heap.set_logical_len(array, 3, nil);
    heap.set_logical_len(bytes, 10, nil);
    assert_eq!((heap.logical_len(array), heap.logical_len(bytes)), (3, 10));
    let image = heap.save(&mut [&mut r], &ImageMeta::default()).unwrap();
    let loaded = Heap::load_with(&image, BASE_B, 1 << 20).unwrap();
    let (a, b) = (loaded.roots[0], loaded.roots[1]);
    assert_eq!((loaded.heap.len(a), loaded.heap.logical_len(a)), (10, 3));
    assert_eq!((loaded.heap.len(b), loaded.heap.logical_len(b)), (20, 10));
    // The tail's length slot overwritten: no valid length.
    heap.set_slot(r[0], 9, nil);
    let forged = heap.save(&mut [&mut r], &ImageMeta::default()).unwrap();
    assert_eq!(Heap::load_with(&forged, BASE_B, 1 << 20).err(), corrupt);
    // A sound oop object again (its length put back), the byte object's dropped count zeroed.
    heap.set_slot(r[0], 9, Oop::small_integer(3).unwrap());
    heap.set_byte(r[1], 19, 0);
    let forged = heap.save(&mut [&mut r], &ImageMeta::default()).unwrap();
    assert_eq!(Heap::load_with(&forged, BASE_B, 1 << 20).err(), corrupt);
    // A sound byte object again, the oop object retagged region 0's (tag 2): a shared object is
    // never resized (the review's re-check), so its RESIZED is refused too.
    heap.set_byte(r[1], 19, 10);
    let fine = heap.save(&mut [&mut r], &ImageMeta::default()).unwrap();
    assert!(Heap::load_with(&fine, BASE_B, 1 << 20).is_ok());
    heap.set_tag(r[0], Tag(2));
    let forged = heap.save(&mut [&mut r], &ImageMeta::default()).unwrap();
    assert_eq!(Heap::load_with(&forged, BASE_B, 1 << 20).err(), corrupt);
}
