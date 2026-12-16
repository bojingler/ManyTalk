//! The step's fetch: the frame's bytecodes located once per activation rather than at every step
//! (slice WS-T0; ADR-036 A.1's T0, question 7 (b), the administrator's decision D164 (7)).
//!
//! Until WS-T0 every step located the frame's bytecodes object again — `rt_bytes`, the barrier's
//! trusted bytes accessor, `SharedHeap::format` and `SharedHeap::bytes`, each with the heap's
//! locate of the object and its header's decode —, 13 to 14 % of `Plain`'s time and of the two
//! programs' (WS-J0A's division, `crates/mt-conformance/benches/RESULTS.md`). Now the interpreter
//! keeps the places of the bytecodes it ran last ([`CodePlaces`]): a step finds its frame's
//! bytecodes object's place by the object and reads the bytes there (`SharedHeap::bytes_there`:
//! two compares of the place's stamp and a borrow of the space's words), and locates the object
//! only when it has no valid place for it — on entering a method whose place another evicted, and
//! after a round of the handshake.
//!
//! **Why no place is read stale, by construction.**
//!
//! - *Objects move only in a round of the handshake* (ADR-034 A.5; ADR-011 A.2): a collection, a
//!   compaction and the frozen region's re-form all run inside one, while every other worker is
//!   parked or held, and each round bumps the heap's epoch before anything moves. A place
//!   (`mt_heap::BytesAt`) carries the epoch it was read in and the heap it was read in, and
//!   `bytes_there` answers its bytes only while both are still the heap's; a place read before a
//!   collection is therefore never read after it, whichever frame change, process switch, quantum
//!   or stop came between, so no refresh point needs a hook of its own.
//! - *No place is kept from inside an open round*: a worker runs on between a round's opening and
//!   its own park at the next poll, and an object it locates then may move before it runs again
//!   under the same epoch, so `SharedHeap::bytes_and_place` answers such a read's bytes with no
//!   place (`BytesAt::NOWHERE`), and the next step locates the object again. (The collector-stress
//!   tests of the parallel executor, `mt-interp/tests/executor.rs`, found a first version that
//!   kept those places.)
//! - *A place is keyed by the object it was read for*, the frame's own `bytecodes` oop compared at
//!   every step: a send, a return, a non-local return, an unwind, a resumption, a process switch or
//!   a change of a frame's code through `thisContext` names another object, or the same one, whose
//!   place is the same. Addresses are not reused between rounds (allocation only bumps), so an oop
//!   names one object for a place's whole life.
//! - *No slice outlives its step's decode*: `fetch` answers a slice borrowed from `&Heap`, and the
//!   step decodes the instruction (a copy) before it hands the heap on mutably to `exec`, where an
//!   allocation may collect; the borrow checker refuses anything else. The places themselves are
//!   plain data and borrow nothing.
//! - *The answer is `rt_bytes`'s*: a miss locates the object as `rt_bytes` does — the same tests of
//!   a byte object, the same error for anything else (`VmError::Layout("byte object")`), the same
//!   panic for a reference outside the heap — and a byte object's format and length are fixed at
//!   its allocation. A compiled method's bytecodes are a completed `ByteArray` value besides, which
//!   no one writes; the bytes are read from the heap at every step all the same, as before.
//!
//! No `unsafe` here; `mt-heap`'s accessor reuses its one byte-view block (ADR-007).

use mt_core::Oop;
use mt_heap::{BytesAt, Heap};

use crate::VmError;

/// The ways of [`CodePlaces`]: a power of two, so that a way's index is the hash's top bits. The
/// slice's counts (the measuring build `interp-stats`, untimed): with 64 ways and an index of the
/// address's own bits, 10 to 23 % of the frame changes of `Plain`, the compiler and json located
/// their object again — the methods of a loop sharing ways —, with 256 ways and a multiplicative
/// hash 0.0, 3.5 and 2.5 %.
const WAYS: usize = 256;

/// The places of the bytecodes objects a worker ran last (slice WS-T0): a direct-mapped table of
/// [`WAYS`] ways, each an object and its place, so that a send and its return find both methods'
/// places without locating either again. 16 KiB a worker, a way a line; it holds no root (the oops
/// are keys only, compared and never dereferenced, and a round's epoch invalidates every place).
pub(crate) struct CodePlaces {
    ways: [Way; WAYS],
}

/// One way of [`CodePlaces`]: an object and its place, one cache line.
#[derive(Clone, Copy)]
#[repr(C, align(64))]
struct Way {
    /// The bytecodes object, [`Oop::NULL`] in a way never filled.
    oop: Oop,
    /// Its place, [`BytesAt::NOWHERE`] in a way never filled.
    at: BytesAt,
}

const _: () = assert!(std::mem::size_of::<Way>() == 64);

impl CodePlaces {
    /// The objects the ways name, as keys (ADR-037's retention check; slice WS-Y3).
    pub(crate) fn keys(&self) -> impl Iterator<Item = Oop> + '_ {
        self.ways.iter().map(|w| w.oop).filter(|o| *o != Oop::NULL)
    }

    /// No place known.
    pub(crate) fn new() -> CodePlaces {
        CodePlaces {
            ways: [Way {
                oop: Oop::NULL,
                at: BytesAt::NOWHERE,
            }; WAYS],
        }
    }

    /// The way of the object `oop`: the top bits of its address times the 64-bit golden ratio
    /// (Fibonacci hashing), which spreads the bytecodes objects of a loop's methods, laid out
    /// near one another, over the ways.
    #[inline(always)]
    fn way(oop: Oop) -> usize {
        (oop.raw().wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - WAYS.trailing_zeros())) as usize
    }

    /// The bytes of the bytecodes object `oop` — `rt_bytes(heap, oop)`'s answer —, read at its
    /// known place, or located first.
    #[inline(always)]
    pub(crate) fn fetch<'h>(&mut self, heap: &'h Heap, oop: Oop) -> Result<&'h [u8], VmError> {
        let way = Self::way(oop);
        let known = &self.ways[way];
        if known.oop == oop
            && let Some(code) = heap.bytes_there(&known.at)
        {
            // A hit is the object's own bytes, where a fresh locate finds them (the review of the
            // slice). `rt_bytes` counts nothing in the measuring build `interp-stats`, so its
            // debug build counts what its release build counts.
            debug_assert!(
                crate::runtime::rt_bytes(heap, oop).is_ok_and(|fresh| std::ptr::eq(fresh, code)),
                "a stale place of the bytecodes object {oop:?}"
            );
            return Ok(code);
        }
        self.locate(heap, oop, way)
    }

    /// A miss: the object located as `rt_bytes` locates it, its place kept in its way (no place
    /// while a round is open).
    #[inline(never)]
    fn locate<'h>(&mut self, heap: &'h Heap, oop: Oop, way: usize) -> Result<&'h [u8], VmError> {
        // The measuring build `interp-stats`: a place located.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::CodeLocates);
        let Some((code, at)) = heap.bytes_and_place(oop) else {
            return Err(VmError::Layout("byte object"));
        };
        self.ways[way] = Way { oop, at };
        Ok(code)
    }
}

impl Default for CodePlaces {
    fn default() -> CodePlaces {
        CodePlaces::new()
    }
}

#[cfg(test)]
mod tests {
    use mt_core::{Branch, Format, WorkerId};
    use mt_heap::{AllocRequest, ClassRecord, HeapConfig, RootSet};

    use super::*;
    use crate::runtime::rt_bytes;

    /// Slice WS-T0: the fetch answers `rt_bytes`'s bytes and errors, finds a known place again,
    /// and locates the object anew after a collection moved it.
    #[test]
    fn the_fetch_answers_rt_bytes_and_locates_again_after_a_collection() {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 12,
            max_words: 1 << 16,
            ..HeapConfig::default()
        });
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let mut roots = RootSet::new();
        let alloc = |heap: &mut Heap, roots: &mut RootSet, request: AllocRequest| {
            let oop = heap.alloc(WorkerId(0), roots, request).unwrap();
            roots.push(oop);
            oop
        };
        let a = alloc(
            &mut heap,
            &mut roots,
            AllocRequest::new(class, Format::Bytes, 3),
        );
        heap.set_bytes(a, &[0x05, 0x06, 0x40]);
        let b = alloc(
            &mut heap,
            &mut roots,
            AllocRequest::new(class, Format::Bytes, 2),
        );
        heap.set_bytes(b, &[0x07, 0x40]);
        let pointers = alloc(&mut heap, &mut roots, AllocRequest::pointers(class, 1));
        let mut places = CodePlaces::new();
        for oop in [a, b, a, b, a] {
            assert_eq!(
                places.fetch(&heap, oop).unwrap(),
                rt_bytes(&heap, oop).unwrap()
            );
        }
        for oop in [pointers, Oop::NULL, Oop::small_integer(5).unwrap()] {
            assert_eq!(
                places.fetch(&heap, oop).unwrap_err(),
                rt_bytes(&heap, oop).unwrap_err()
            );
        }
        heap.collect(&mut [&mut roots]);
        let (a, b) = (roots[0], roots[1]);
        assert_eq!(places.fetch(&heap, a).unwrap(), &[0x05, 0x06, 0x40]);
        assert_eq!(places.fetch(&heap, b).unwrap(), &[0x07, 0x40]);
    }

    /// The bytes of the `j`-th object of [`a_worker_fetching_through_rounds_of_every_kind`]: 1
    /// to 90 bytes, each object's own.
    fn content(j: usize) -> Vec<u8> {
        (0..1 + (j * 7) % 90)
            .map(|k| (j * 31 + k * 7 + 1) as u8)
            .collect()
    }

    /// The review of slice WS-T0: worker 1 fetches its byte objects through `CodePlaces` while
    /// worker 0 leads copies, compactions and quiescences, one after another; after each round
    /// worker 1 replaces about half of the temporaries laid out between its objects, so that a
    /// compaction slides the objects over another's former words. Every fetch answers the
    /// object's own bytes. A compaction is what exposes a place kept from inside an open round
    /// (worker 1 runs on between the round's opening and its park): a copy leaves the old
    /// semispace's bytes where they were. Without `bytes_and_place`'s open-round rule this test
    /// failed three runs in three in a debug build (the hit path's assertion) and three in three
    /// in a release build (2026-12-01; the reviewer's form, at 3 000 rounds in debug, one in
    /// three, before the assertion).
    #[test]
    fn a_worker_fetching_through_rounds_of_every_kind() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        const OBJECTS: usize = 48;
        let rounds = if cfg!(debug_assertions) {
            10_000
        } else {
            30_000
        };
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 14,
            max_words: 1 << 20,
            workers: 2,
            ..HeapConfig::default()
        });
        let class = heap
            .classes_mut()
            .define(ClassRecord {
                name_symbol: Oop::NULL,
                class_object: Oop::NULL,
                format: Format::Pointers,
                branch: Branch::Identity,
                instance_size: 0,
                superclass: None,
                descriptor: None,
            })
            .unwrap();
        let mut other = Arc::clone(heap.shared()).attach(WorkerId(1));
        let done = Arc::new(AtomicBool::new(false));
        let ready = Arc::new(AtomicBool::new(false));
        let worker = {
            let (done, ready) = (Arc::clone(&done), Arc::clone(&ready));
            std::thread::spawn(move || {
                other.register_idle_thread();
                let mut roots = RootSet::new();
                let mut seed = 0x1234_5678_u64;
                let mut coin = move || {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    seed & 1 == 0
                };
                let bytes = |other: &mut Heap, roots: &mut RootSet, len: usize| {
                    let request = AllocRequest::new(class, Format::Bytes, len);
                    other.alloc(WorkerId(1), roots, request).unwrap()
                };
                // Root 2j is the checked object j, root 2j + 1 a temporary beside it.
                for j in 0..OBJECTS {
                    let data = content(j);
                    let object = bytes(&mut other, &mut roots, data.len());
                    other.set_bytes(object, &data);
                    roots.push(object);
                    let temporary = bytes(&mut other, &mut roots, 24 + j);
                    roots.push(temporary);
                }
                ready.store(true, Ordering::Release);
                let mut places = CodePlaces::new();
                let mut seen = other.epoch();
                let mut passes = 0u64;
                while !done.load(Ordering::Acquire) {
                    for _ in 0..8 {
                        for j in 0..OBJECTS {
                            let got = places.fetch(&other, roots[2 * j]).unwrap();
                            assert_eq!(got, &content(j)[..], "object {j} at pass {passes}");
                        }
                    }
                    passes += 1;
                    other.safepoint(&mut [&mut roots]);
                    if other.epoch() != seen {
                        seen = other.epoch();
                        for j in 0..OBJECTS {
                            if coin() {
                                roots[2 * j + 1] = bytes(&mut other, &mut roots, 8 + j % 40);
                            }
                        }
                    }
                }
                passes
            })
        };
        while !ready.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        let mut heap = heap;
        let mut mine = RootSet::new();
        for round in 0..rounds {
            match round % 5 {
                0 | 2 => heap.collect(&mut [&mut mine]),
                1 | 3 => heap.collect_compacting(&mut [&mut mine]),
                _ => drop(heap.stop_world(&mut [&mut mine])),
            }
            std::thread::yield_now();
        }
        done.store(true, Ordering::Release);
        let passes = worker.join().unwrap();
        assert!(passes > 0, "worker 1 fetched nothing");
        assert!(
            heap.epoch() >= rounds,
            "{} rounds of {rounds}",
            heap.epoch()
        );
    }
}
