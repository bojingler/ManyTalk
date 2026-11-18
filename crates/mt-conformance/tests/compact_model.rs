//! The bounded model check of the sliding compaction's waits (ADR-034 A.4, E.4; slice WS-RC1): "a
//! bounded model check of the slides' waits (`stateright`, `compact_model.rs` beside
//! `copy_model.rs`), its ground truth the words each slide reads and writes, generated from object
//! layouts (objects crossing regions, a large object over several), never the waits' own formula:
//! no slide writes a word before it is read, every region slides, no state is stuck."
//!
//! # What is checked
//!
//! Each layout is a row of objects laid back to back from word 0, each live or dead, in regions
//! of [`R`] words (the compaction's 2 048, scaled down). The ground truth is the layout's alone:
//! every live object moves to the live words before it (A.8's layout), each word of the heap holds
//! a token naming its object and offset, and a region's slide is its live objects, those whose
//! first word lies in it, each read whole and written to its destination. The waits are the
//! implementation's: `mt_heap::compact::plan_slides`, A.4's two sweeps, given each region's first
//! object and where it goes — facts of the layout —, answers how many regions each waits for and
//! which it unblocks. The model then runs the slides as the compaction's job does: [`THREADS`]
//! threads each take any ready region (stealing makes every order possible), move its objects one
//! at a time — an object's move one step, so that two threads' moves interleave —, and lower the
//! counts of the regions it unblocks one at a time, a count that reaches zero making its region
//! ready.
//!
//! - **(W)** no slide writes a word before it is read: a move never writes over a word that still
//!   holds a live object's token whose object has not moved, and every object it reads holds its
//!   own tokens;
//! - **(S)** no state is stuck: every terminal state has every region slid and the heap's live
//!   words laid out as the layout says.
//!
//! # Seeded defects
//!
//! [`Defect::WaitsOneShort`] counts every region's waits one short (the compaction's own seeded
//! defect, E.4's first row) and breaks (W); [`Defect::UnblockOneShort`] leaves the last region out
//! of every unblocked range, so that a count never reaches zero, and breaks (S).

use std::collections::BTreeMap;
use std::fmt;

use mt_heap::compact::{SlidePlan, plan_slides};
use stateright::{Checker, Model, Property};

/// The model's region, in words.
const R: usize = 4;

/// The threads that slide: two over every layout, three over the hand-written ones.
const THREADS: u8 = 2;

const PROPERTY_W: &str = "(W) no slide writes a word before it is read";
const PROPERTY_S: &str = "(S) no state is stuck: every region slides, the heap laid out";

/// A seeded defect of the plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Defect {
    /// Every region that waits counts one wait short.
    WaitsOneShort,
    /// Every range a region unblocks leaves out its last region.
    UnblockOneShort,
}

/// A live object of a layout: its first word, its words and where it goes.
#[derive(Clone, Copy, Debug)]
struct Obj {
    number: usize,
    start: usize,
    size: usize,
    dest: usize,
}

/// A word's token: its object's number and its offset (0: a dead word).
fn token(number: usize, offset: usize) -> u16 {
    ((number as u16 + 1) << 6) | offset as u16
}

/// The object a token names, if any.
fn object_of(token: u16) -> Option<usize> {
    (token != 0).then(|| (token >> 6) as usize - 1)
}

/// A layout, its ground truth and the implementation's plan of its slides.
#[derive(Clone, Debug)]
struct Layout {
    /// The heap before: every live word's token, the dead words 0.
    heap: Vec<u16>,
    /// The live words.
    live: usize,
    /// The heap's live words after, as the layout says.
    expected: Vec<u16>,
    /// The regions that hold an object, ascending: each one's live objects in address order.
    regions: Vec<Vec<Obj>>,
    /// Per region of `regions`, the waits `plan_slides` counted.
    waits: Vec<u8>,
    /// Per region, the regions it unblocks, positions in `regions`.
    unblock: Vec<(usize, usize)>,
}

/// The plan `plan_slides` fills for a layout: the facts it reads, the answers it writes.
struct Plan<'a> {
    regions: &'a [Vec<Obj>],
    waits: Vec<u32>,
    wait: Vec<(u32, u32)>,
    unblock: Vec<(u32, u32)>,
}

impl SlidePlan for Plan<'_> {
    fn regions(&self) -> usize {
        self.regions.len()
    }

    fn first(&self, j: usize) -> usize {
        self.regions[j][0].start
    }

    fn new_first(&self, j: usize) -> usize {
        self.regions[j][0].dest
    }

    fn set_waits(&mut self, j: usize, waits: u32, from: u32, to: u32) {
        self.waits[j] = waits;
        self.wait[j] = (from, to);
    }

    fn waits(&self, j: usize) -> (u32, u32) {
        self.wait[j]
    }

    fn set_unblock(&mut self, j: usize, from: u32, to: u32) {
        self.unblock[j] = (from, to);
    }
}

impl Layout {
    /// The layout of `objects` — each its words and whether it is live — with `defect` seeded
    /// into its plan.
    fn new(objects: &[(usize, bool)], defect: Option<Defect>) -> Layout {
        let (mut at, mut dest) = (0, 0);
        let mut heap = Vec::new();
        let mut expected = Vec::new();
        let mut by_region: BTreeMap<usize, Vec<Obj>> = BTreeMap::new();
        for (number, &(size, live)) in objects.iter().enumerate() {
            assert!((2..64).contains(&size), "an object has two words or more");
            if live {
                by_region.entry(at / R).or_default().push(Obj {
                    number,
                    start: at,
                    size,
                    dest,
                });
                for offset in 0..size {
                    heap.push(token(number, offset));
                    expected.push(token(number, offset));
                }
                dest += size;
            } else {
                heap.extend(std::iter::repeat_n(0, size));
            }
            at += size;
        }
        let regions: Vec<Vec<Obj>> = by_region.into_values().collect();
        let n = regions.len();
        let mut plan = Plan {
            regions: &regions,
            waits: vec![0; n],
            wait: vec![(0, 0); n],
            unblock: vec![(0, 0); n],
        };
        plan_slides(&mut plan, dest);
        let waits = plan
            .waits
            .iter()
            .map(|&w| {
                let w = if defect == Some(Defect::WaitsOneShort) {
                    w.saturating_sub(1)
                } else {
                    w
                };
                u8::try_from(w).expect("a small layout")
            })
            .collect();
        let unblock = plan
            .unblock
            .iter()
            .map(|&(from, to)| {
                let (from, to) = (from as usize, to as usize);
                if defect == Some(Defect::UnblockOneShort) && to > from {
                    (from, to - 1)
                } else {
                    (from, to)
                }
            })
            .collect();
        Layout {
            heap,
            live: dest,
            expected,
            regions,
            waits,
            unblock,
        }
    }

    /// Whether some region waits for another (a layout worth checking).
    fn waits_somewhere(&self) -> bool {
        self.waits.iter().any(|&w| w > 0)
    }
}

/// Where a region's slide stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pc {
    /// Its count is not zero.
    Waiting,
    /// Its count reached zero: any idle thread may take it.
    Ready,
    /// Thread `thread` moves its object `next`.
    Moving { thread: u8, next: u8 },
    /// Thread `thread` lowers the count of the region at position `next` of its range.
    Unblocking { thread: u8, next: u8 },
    /// Slid.
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct State {
    heap: Vec<u16>,
    waits: Vec<u8>,
    pc: Vec<Pc>,
    /// The objects moved, a bit each.
    moved: u64,
    /// A move wrote over a word not yet read, or read a word another move had overwritten.
    broke: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Action {
    /// A thread takes a ready region.
    Take { thread: u8, region: u8 },
    /// A region's next object moves.
    Move(u8),
    /// A region lowers the next count of its range.
    Unblock(u8),
}

struct CompactModel {
    layout: Layout,
    threads: u8,
}

impl CompactModel {
    fn busy(s: &State, thread: u8) -> bool {
        s.pc.iter().any(|pc| {
            matches!(pc, Pc::Moving { thread: t, .. } | Pc::Unblocking { thread: t, .. } if *t == thread)
        })
    }

    /// After a region's last move, or its last count lowered: the next count, or done.
    fn after(&self, region: usize, thread: u8, next: usize) -> Pc {
        let (_, to) = self.layout.unblock[region];
        if next < to {
            Pc::Unblocking {
                thread,
                next: next as u8,
            }
        } else {
            Pc::Done
        }
    }
}

impl Model for CompactModel {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let layout = &self.layout;
        vec![State {
            heap: layout.heap.clone(),
            waits: layout.waits.clone(),
            pc: layout
                .waits
                .iter()
                .map(|&w| if w == 0 { Pc::Ready } else { Pc::Waiting })
                .collect(),
            moved: 0,
            broke: false,
        }]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        for (region, pc) in s.pc.iter().enumerate() {
            match pc {
                Pc::Ready => {
                    for thread in 0..self.threads {
                        if !Self::busy(s, thread) {
                            out.push(Action::Take {
                                thread,
                                region: region as u8,
                            });
                        }
                    }
                }
                Pc::Moving { .. } => out.push(Action::Move(region as u8)),
                Pc::Unblocking { .. } => out.push(Action::Unblock(region as u8)),
                Pc::Waiting | Pc::Done => {}
            }
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = last.clone();
        match action {
            Action::Take { thread, region } => {
                s.pc[region as usize] = Pc::Moving { thread, next: 0 };
            }
            Action::Move(region) => {
                let region = region as usize;
                let Pc::Moving { thread, next } = s.pc[region] else {
                    unreachable!()
                };
                let o = self.layout.regions[region][next as usize];
                // Read the object whole: every word its own token.
                let words: Vec<u16> = s.heap[o.start..o.start + o.size].to_vec();
                if words
                    .iter()
                    .enumerate()
                    .any(|(offset, &t)| t != token(o.number, offset))
                {
                    s.broke = true;
                }
                // Write it to its destination: no word holding an unmoved object's token.
                for (offset, &t) in words.iter().enumerate() {
                    let at = o.dest + offset;
                    if let Some(other) = object_of(s.heap[at])
                        && other != o.number
                        && s.moved & (1 << other) == 0
                    {
                        s.broke = true;
                    }
                    s.heap[at] = t;
                }
                s.moved |= 1 << o.number;
                let next = next as usize + 1;
                s.pc[region] = if next < self.layout.regions[region].len() {
                    Pc::Moving {
                        thread,
                        next: next as u8,
                    }
                } else {
                    self.after(region, thread, self.layout.unblock[region].0)
                };
            }
            Action::Unblock(region) => {
                let region = region as usize;
                let Pc::Unblocking { thread, next } = s.pc[region] else {
                    unreachable!()
                };
                let d = next as usize;
                // As the compaction's `fetch_sub(1) == 1`: the region whose count reaches zero is
                // ready.
                let old = s.waits[d];
                s.waits[d] = old.wrapping_sub(1);
                if old == 1 {
                    s.pc[d] = Pc::Ready;
                }
                s.pc[region] = self.after(region, thread, d + 1);
            }
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(PROPERTY_W, |_, s: &State| !s.broke),
            Property::always(PROPERTY_S, |m: &CompactModel, s: &State| {
                let mut out = Vec::new();
                m.actions(s, &mut out);
                !out.is_empty()
                    || (s.pc.iter().all(|&pc| pc == Pc::Done)
                        && s.heap[..m.layout.live] == m.layout.expected[..])
            }),
        ]
    }
}

/// What a search found: the properties broken, with their counterexamples' lengths.
struct Found {
    states: usize,
    broken: Vec<(&'static str, usize)>,
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} states, broken: {:?}", self.states, self.broken)
    }
}

fn check(layout: Layout, threads: u8) -> Found {
    let checker = CompactModel { layout, threads }
        .checker()
        .spawn_bfs()
        .join();
    let broken = checker
        .discoveries()
        .into_iter()
        .map(|(name, path)| (name, path.into_actions().len()))
        .collect();
    Found {
        states: checker.unique_state_count(),
        broken,
    }
}

/// A small deterministic generator.
struct Rng(u64);

impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// The hand-written layouts, the first of [`layouts`].
const BY_HAND: usize = 5;

/// The layouts checked: written by hand — objects crossing regions, a large object over three and
/// over four regions, garbage at the start, in the middle and between every two survivors, a dense
/// prefix — and generated from seeds, each with a region that waits.
fn layouts() -> Vec<Vec<(usize, bool)>> {
    let mut out: Vec<Vec<(usize, bool)>> = vec![
        // Objects crossing regions, garbage between.
        vec![
            (3, false),
            (2, true),
            (3, true),
            (2, false),
            (5, true),
            (2, true),
            (3, false),
            (5, true),
            (2, true),
        ],
        // A large object over three regions after garbage, small survivors after it.
        vec![
            (2, true),
            (3, false),
            (2, false),
            (11, true),
            (2, true),
            (3, true),
            (2, true),
        ],
        // Garbage first: every region's destination lies far below it.
        vec![
            (6, false),
            (6, false),
            (2, true),
            (3, true),
            (2, true),
            (5, true),
            (2, true),
        ],
        // A dense prefix, then a dead word's region with survivors after it.
        vec![
            (4, true),
            (2, true),
            (2, true),
            (3, true),
            (2, false),
            (3, true),
            (6, true),
            (2, true),
        ],
        // A large object over four regions, garbage on both sides.
        vec![
            (3, false),
            (2, true),
            (2, false),
            (15, true),
            (2, false),
            (3, true),
            (2, true),
        ],
    ];
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    while out.len() < 100 {
        let count = 6 + rng.next(4) as usize;
        let objects: Vec<(usize, bool)> = (0..count)
            .map(|_| {
                let size = [2, 2, 3, 3, 4, 5, 6, 9][rng.next(8) as usize];
                (size, rng.next(3) != 0)
            })
            .collect();
        if Layout::new(&objects, None).waits_somewhere() {
            out.push(objects);
        }
    }
    out
}

#[test]
fn the_slides_waits_hold_on_every_layout() {
    let mut states = 0;
    for (k, objects) in layouts().iter().enumerate() {
        let threads = if k < BY_HAND {
            [THREADS, 3].as_slice()
        } else {
            &[THREADS]
        };
        for &threads in threads {
            let found = check(Layout::new(objects, None), threads);
            states += found.states;
            assert!(
                found.broken.is_empty(),
                "layout {k} {objects:?}, {threads} threads: {found}"
            );
            assert!(
                found.states > 2,
                "layout {k}: the search explored it: {found}"
            );
        }
    }
    eprintln!(
        "compact_model: {} layouts, {states} states",
        layouts().len()
    );
}

/// Each seeded defect and the property its counterexample must break on some layout.
const SEEDED: &[(Defect, &str)] = &[
    (Defect::WaitsOneShort, PROPERTY_W),
    (Defect::UnblockOneShort, PROPERTY_S),
];

#[test]
fn every_seeded_defect_is_found() {
    let mut missed = Vec::new();
    for &(defect, property) in SEEDED {
        let mut found_on = 0;
        for objects in layouts() {
            let found = check(Layout::new(&objects, Some(defect)), THREADS);
            if found.broken.iter().any(|(name, _)| *name == property) {
                found_on += 1;
            }
        }
        eprintln!("seeded {defect:?}: broke {property} on {found_on} layouts");
        if found_on == 0 {
            missed.push(format!("{defect:?} ({property})"));
        }
    }
    assert!(
        missed.is_empty(),
        "seeded defects not found:\n{}",
        missed.join("\n")
    );
}
