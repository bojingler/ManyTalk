//! ADR-023 D.1's criterion harness (slice WS-W2.2): the pause of a collection over a bare heap of
//! ephemerons against the same heap with the pairs held strongly — two-slot pointer objects wired
//! as the ephemerons are —, at 10⁴ and 10⁵ pairs, in four shapes:
//!
//! - **chain**: each ephemeron's value part is the next ephemeron's key, the first key a root, the
//!   links copied and decided last first, so that every link but the first waits for its key —
//!   n − 1 deferrals, each released once (the case an unindexed fixpoint makes quadratic);
//! - **fan, keys held**: independent keys a root array holds, copied before any ephemeron is
//!   decided — no deferral, every ephemeron scanned at once;
//! - **fan through a hub**: independent keys that only one hub ephemeron's value part reaches, the
//!   hub decided after them — n deferrals released together when the hub's key is copied;
//! - **fan, keys dropped**: each key reached only through its own ephemeron's value part — n
//!   deferrals, n ephemerons cleared — against a twin that keeps everything.
//!
//! Each round builds the shape in a fresh heap without hooks (B.2's table without the tables: the
//! pairs' tag 5 application-weak), with an extra root holding every key while two collections
//! touch both semispaces, then drops that root and measures one collection: the runtime's pause
//! (`GcStats::last_pause`), the ephemerons and the twin alternating round by round. It prints each
//! pause, the medians and their ratio, which D.1 asks to stay within two, and the fixpoint's work
//! (`GcStats::ephemerons_deferred`, `ephemerons_cleared`); a timing is no assertion, so the
//! judgement is the slice's notes'. Run it on a quiet machine, in release:
//!
//! ```text
//! cargo test --release -p mt-heap --test ephemeron_costs -- --ignored --nocapture
//! ```
//!
//! `EPHEMERON_COSTS_ROUNDS` sets the rounds (default 5), `EPHEMERON_COSTS_SIZES` the sizes
//! (default `10000,100000`).

use std::time::Duration;

use mt_core::{ClassIndex, Format, Tag, WorkerId};
use mt_heap::{AllocRequest, Heap, HeapConfig, RootSet};

const W0: WorkerId = WorkerId(0);

fn class(i: u32) -> ClassIndex {
    ClassIndex::new(i).unwrap()
}

/// The four shapes of the module documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Chain,
    FanHeld,
    FanHub,
    FanDropped,
}

impl Shape {
    const ALL: [Shape; 4] = [
        Shape::Chain,
        Shape::FanHeld,
        Shape::FanHub,
        Shape::FanDropped,
    ];

    fn name(self) -> &'static str {
        match self {
            Shape::Chain => "chain",
            Shape::FanHeld => "fan, keys held",
            Shape::FanHub => "fan through a hub",
            Shape::FanDropped => "fan, keys dropped",
        }
    }
}

/// One measured collection.
#[derive(Clone, Copy, Debug)]
struct Sample {
    pause: Duration,
    copied: u64,
    deferred: u64,
    cleared: u64,
}

/// A heap large enough that building a shape never collects.
fn fresh_heap() -> Heap {
    Heap::new(HeapConfig {
        initial_words: 1 << 25,
        max_words: 1 << 28,
        workers: 1,
        ..HeapConfig::default()
    })
}

/// Allocates one object, rooted in `all` (the build never collects, but stays correct if it did).
fn alloc(heap: &mut Heap, all: &mut RootSet, request: AllocRequest) -> usize {
    let o = heap.alloc(W0, all, request).unwrap();
    all.push(o);
    all.len() - 1
}

/// A pair: an ephemeron of tag 5, or its strongly held twin, a two-slot pointer object.
fn pair(heap: &mut Heap, all: &mut RootSet, ephemeron: bool) -> usize {
    let format = if ephemeron {
        Format::Ephemeron
    } else {
        Format::Pointers
    };
    alloc(
        heap,
        all,
        AllocRequest::new(class(1), format, 2).with_tag(Tag(5)),
    )
}

/// Builds `shape` with `n` pairs and answers its roots — the shape's own, then the extra root that
/// holds every key for the warm-up, last.
fn build(heap: &mut Heap, shape: Shape, n: usize, ephemeron: bool) -> RootSet {
    let mut all = RootSet::new();
    let hub = shape == Shape::FanHub;
    let links = alloc(
        heap,
        &mut all,
        AllocRequest::pointers(class(2), n + usize::from(hub)),
    );
    let warm = alloc(heap, &mut all, AllocRequest::pointers(class(2), n + 1));
    let keys: Vec<usize> = (0..=n)
        .map(|_| alloc(heap, &mut all, AllocRequest::pointers(class(3), 0)))
        .collect();
    let pairs: Vec<usize> = (0..n + usize::from(hub))
        .map(|_| pair(heap, &mut all, ephemeron))
        .collect();
    let values: Vec<usize> = match shape {
        Shape::Chain => Vec::new(),
        _ => (0..n)
            .map(|_| alloc(heap, &mut all, AllocRequest::pointers(class(4), 1)))
            .collect(),
    };
    let hub_keys = hub.then(|| alloc(heap, &mut all, AllocRequest::pointers(class(2), n)));
    // No allocation from here on: the oops in `all` stay where they are.
    let oop = |k: usize| all[k];
    for (k, &key) in keys.iter().enumerate() {
        heap.set_slot(oop(warm), k, oop(key));
    }
    let mut roots = RootSet::new();
    roots.push(oop(links));
    match shape {
        Shape::Chain => {
            // Link k: key k, value part key k + 1; the links array lists the last link first.
            for k in 0..n {
                heap.set_slot(oop(pairs[k]), 0, oop(keys[k]));
                heap.set_slot(oop(pairs[k]), 1, oop(keys[k + 1]));
                heap.set_slot(oop(links), n - 1 - k, oop(pairs[k]));
            }
            roots.push(oop(keys[0]));
        }
        Shape::FanHeld | Shape::FanDropped => {
            for k in 0..n {
                heap.set_slot(oop(pairs[k]), 0, oop(keys[k]));
                heap.set_slot(oop(pairs[k]), 1, oop(values[k]));
                heap.set_slot(oop(links), k, oop(pairs[k]));
                if shape == Shape::FanDropped {
                    // The value part refers back to its key, which keeps nothing.
                    heap.set_slot(oop(values[k]), 0, oop(keys[k]));
                }
            }
            if shape == Shape::FanHeld {
                // The keys array — the warm-up's, which also holds the spare key n — stays.
                roots.push(oop(warm));
            }
        }
        Shape::FanHub => {
            let hub_keys = hub_keys.expect("a hub");
            for k in 0..n {
                heap.set_slot(oop(pairs[k]), 0, oop(keys[k]));
                heap.set_slot(oop(pairs[k]), 1, oop(values[k]));
                heap.set_slot(oop(links), k, oop(pairs[k]));
                heap.set_slot(oop(hub_keys), k, oop(keys[k]));
            }
            // The hub, listed last, is decided after the n others: its key, key n, is a root, and
            // its value part is the only way to the other keys.
            heap.set_slot(oop(pairs[n]), 0, oop(keys[n]));
            heap.set_slot(oop(pairs[n]), 1, oop(hub_keys));
            heap.set_slot(oop(links), n, oop(pairs[n]));
            roots.push(oop(keys[n]));
        }
    }
    roots.push(oop(warm));
    roots
}

/// One round of one variant: build, two warm-up collections with every key held, the warm-up
/// root dropped, one measured collection.
fn measure(shape: Shape, n: usize, ephemeron: bool) -> Sample {
    let mut heap = fresh_heap();
    let mut roots = build(&mut heap, shape, n, ephemeron);
    heap.collect(&mut [&mut roots]);
    heap.collect(&mut [&mut roots]);
    roots.pop();
    let before = heap.stats();
    heap.collect(&mut [&mut roots]);
    let after = heap.stats();
    Sample {
        pause: after.last_pause,
        copied: after.objects_copied - before.objects_copied,
        deferred: after.ephemerons_deferred - before.ephemerons_deferred,
        cleared: after.ephemerons_cleared - before.ephemerons_cleared,
    }
}

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort_unstable();
    v[v.len() / 2]
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn env_list(name: &str, default: &[usize]) -> Vec<usize> {
    std::env::var(name).map_or_else(
        |_| default.to_vec(),
        |v| {
            v.split(',')
                .map(|s| s.trim().parse().expect("a number"))
                .collect()
        },
    )
}

#[test]
#[ignore = "a release measurement on a quiet machine (ADR-023 D.1); run with --ignored"]
fn ephemeron_pauses_against_their_strongly_held_twins() {
    let rounds = env_list("EPHEMERON_COSTS_ROUNDS", &[5])[0];
    let sizes = env_list("EPHEMERON_COSTS_SIZES", &[10_000, 100_000]);
    println!(
        "ephemeron_costs (ADR-023 D.1): pause per collection in ms, {rounds} rounds, the two \
         variants alternating; ratio = ephemerons / twin"
    );
    for &n in &sizes {
        for shape in Shape::ALL {
            let (mut ephemerons, mut twins) = (Vec::new(), Vec::new());
            let mut work = None;
            for round in 0..rounds {
                let order = if round % 2 == 0 {
                    [true, false]
                } else {
                    [false, true]
                };
                for ephemeron in order {
                    let sample = measure(shape, n, ephemeron);
                    if ephemeron {
                        work = Some(sample);
                        ephemerons.push(sample.pause);
                    } else {
                        twins.push(sample.pause);
                    }
                    println!(
                        "  n={n:>6} {:<18} round {round} {:<10} {:>8.3} ms  copied {:>7}  \
                         deferred {:>6}  cleared {:>6}",
                        shape.name(),
                        if ephemeron { "ephemerons" } else { "twin" },
                        ms(sample.pause),
                        sample.copied,
                        sample.deferred,
                        sample.cleared
                    );
                }
            }
            let (e, t) = (median(ephemerons), median(twins));
            let work = work.expect("at least one round");
            println!(
                "n={n:>6} {:<18} ephemerons {:>8.3} ms  twin {:>8.3} ms  ratio {:.2}  \
                 (deferred {}, cleared {})",
                shape.name(),
                ms(e),
                ms(t),
                e.as_secs_f64() / t.as_secs_f64(),
                work.deferred,
                work.cleared
            );
        }
    }
}

#[test]
fn the_harness_builds_what_it_measures() {
    // The shapes at a small size, so that `cargo test` keeps the harness honest without timing:
    // the chain defers all but its first link, the held fan nothing, the hub its n spokes, the
    // dropped fan all n and clears them; the twins defer and clear nothing.
    let n = 50;
    for shape in Shape::ALL {
        let twin = measure(shape, n, false);
        assert_eq!((twin.deferred, twin.cleared), (0, 0), "{shape:?}'s twin");
        let sample = measure(shape, n, true);
        let expected = match shape {
            Shape::Chain => (n as u64 - 1, 0),
            Shape::FanHeld => (0, 0),
            Shape::FanHub => (n as u64, 0),
            Shape::FanDropped => (n as u64, n as u64),
        };
        assert_eq!((sample.deferred, sample.cleared), expected, "{shape:?}");
        if shape == Shape::FanDropped {
            assert!(
                sample.copied < twin.copied,
                "the cleared keys and value parts are not copied"
            );
        } else {
            assert_eq!(
                sample.copied, twin.copied,
                "{shape:?} keeps what its twin keeps"
            );
        }
    }
}
