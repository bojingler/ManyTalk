//! The bounded model check of the sliding compaction's waits (ADR-034 A.4, E.4; slice WS-RC1): "a
//! bounded model check of the slides' waits (`stateright`, `compact_model.rs` beside
//! `copy_model.rs`), its ground truth the words each slide reads and writes, generated from object
//! layouts (objects crossing regions, a large object over several), never the waits' own formula:
//! no slide writes a word before it is read, every region slides, no state is stuck." Since slice
//! WS-RC6 (the administrator's decision D132, A.4 as amended 2026-11-21) it checks **the shadow
//! slides** too: a region the plan's cut makes a shadow slides into a buffer of a bounded pool and
//! is copied back once its waits allow.
//!
//! # What is checked
//!
//! Each layout is a row of objects laid back to back from word 0, each live or dead, in regions
//! of [`R`] words (the compaction's 2 048, scaled down). The ground truth is the layout's alone:
//! every live object moves to the live words before it (A.8's layout), each word of the heap holds
//! a token naming its object and offset, and a region's slide is its live objects, those whose
//! first word lies in it, each read whole and written to its destination. The waits are the
//! implementation's: `mt_heap::compact::plan_slides`, A.4's sweep, given each region's first
//! object and where it goes — facts of the layout —, answers how many regions each waits for,
//! which it unblocks and, at a cap, which are shadows. The model then runs the slides as the
//! compaction's job does: [`THREADS`] threads each take any ready region (stealing makes every
//! order possible), move its objects one at a time — an object's move one step, so that two
//! threads' moves interleave —, and lower the counts of the regions it unblocks one at a time, a
//! count that reaches zero making its region ready.
//!
//! **A shadow** (D132), as `compact.rs`'s job runs one: an idle thread takes the lowest shadow not
//! yet taken or slid in place, with a free buffer of the pool (any order of the takes against the
//! other steps); it moves the region's objects into the buffer one at a time, lowers the counts of
//! the regions it unblocks, then joins: where the region's waits are done its copy back is ready,
//! else the waits' end will make it so. A shadow whose waits end before a thread takes it slides
//! in place, as without shadows. A copy back moves the objects from the buffer to their
//! destinations one at a time, then returns the buffer. The lowering that reaches zero and the
//! join are each one step, as the shadow state's compare-and-swap makes them.
//!
//! - **(W)** no slide writes a word before it is read: a move — in place, or a copy back — never
//!   writes over a word that still holds a live object's token whose object has not been read,
//!   every object read from the heap holds its own tokens, and every object a copy back reads
//!   from its buffer holds its own;
//! - **(S)** no state is stuck: every terminal state has every region slid, every shadow copied
//!   back or slid in place, every buffer back in the pool and the heap's live words laid out as
//!   the layout says.
//!
//! # Seeded defects
//!
//! [`Defect::WaitsOneShort`] counts every region's waits one short (the compaction's own seeded
//! defect, E.4's first row) and breaks (W); [`Defect::UnblockOneShort`] leaves the last region out
//! of every unblocked range, so that a count never reaches zero, and breaks (S). The shadows'
//! (D132, the compaction's own): [`Defect::ShadowNotJoined`] makes a shadow's copy back ready at
//! its slide's end, its waits not awaited, and breaks (W); [`Defect::BufferReleasedEarly`] returns
//! a shadow's buffer at its slide's end, before its copy back, and breaks (W).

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

/// A seeded defect of the plan or of the shadows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Defect {
    /// Every region that waits counts one wait short.
    WaitsOneShort,
    /// Every range a region unblocks leaves out its last region.
    UnblockOneShort,
    /// A shadow's copy back is ready at its slide's end, its waits not awaited (D132).
    ShadowNotJoined,
    /// A shadow's buffer goes back to the pool at its slide's end, before its copy back (D132).
    BufferReleasedEarly,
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
    /// Per region, whether the plan made it a shadow (D132).
    shadow: Vec<bool>,
    /// The buffers of the pool.
    buffers: u8,
    /// The defect seeded.
    defect: Option<Defect>,
}

/// The plan `plan_slides` fills for a layout: the facts it reads, the answers it writes.
struct Plan<'a> {
    regions: &'a [Vec<Obj>],
    waits: Vec<u32>,
    unblock: Vec<(u32, u32)>,
    chain: Vec<u32>,
    shadow: Vec<bool>,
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

    fn set_waits(&mut self, j: usize, waits: u32, _from: u32, _to: u32) {
        self.waits[j] = waits;
    }

    fn set_unblock_from(&mut self, i: usize, from: u32) {
        self.unblock[i].0 = from;
    }

    fn set_unblock_to(&mut self, i: usize, to: u32) {
        self.unblock[i].1 = to;
    }

    fn set_chain(&mut self, j: usize, chain: u32) {
        self.chain[j] = chain;
    }

    fn chain(&self, j: usize) -> u32 {
        self.chain[j]
    }

    fn set_shadow(&mut self, j: usize) {
        self.shadow[j] = true;
    }

    // Two of the model's regions, as the compaction's buffer is two of its own.
    fn buffer_words(&self) -> usize {
        2 * R
    }
}

impl Layout {
    /// The layout of `objects` — each its words and whether it is live — with `defect` seeded
    /// into its plan, its shadows cut at `cap` (`usize::MAX`: none) with a pool of `buffers`.
    fn new(objects: &[(usize, bool)], defect: Option<Defect>, cap: usize, buffers: u8) -> Layout {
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
            unblock: vec![(0, 0); n],
            chain: vec![0; n],
            shadow: vec![false; n],
        };
        let cap = if buffers == 0 { usize::MAX } else { cap };
        plan_slides(&mut plan, dest, cap);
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
        let shadow = plan.shadow;
        Layout {
            heap,
            live: dest,
            expected,
            regions,
            waits,
            unblock,
            shadow,
            buffers,
            defect,
        }
    }

    /// Whether some region waits for another (a layout worth checking).
    fn waits_somewhere(&self) -> bool {
        self.waits.iter().any(|&w| w > 0)
    }

    /// The regions the plan made shadows.
    fn shadows(&self) -> usize {
        self.shadow.iter().filter(|&&s| s).count()
    }

    /// Where the `j`-th region's write range begins.
    fn w_start(&self, j: usize) -> usize {
        self.regions[j][0].dest
    }
}

/// Where a region's slide stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Pc {
    /// Its count is not zero (a shadow: not yet taken, or taken and its copy back not ready).
    Waiting,
    /// Its count reached zero: any idle thread may take it and slide it in place.
    Ready,
    /// Thread `thread` moves its object `next` in place.
    Moving { thread: u8, next: u8 },
    /// Thread `thread` lowers the count of the region at position `next` of its range.
    Unblocking { thread: u8, next: u8, shadow: bool },
    /// A shadow: thread `thread` moves its object `next` into its buffer (D132).
    Buffering { thread: u8, next: u8 },
    /// A shadow whose unblocking ended: thread `thread` joins.
    Joining { thread: u8 },
    /// A shadow slid into its buffer whose copy back is ready: any idle thread may take it.
    BackReady,
    /// Thread `thread` copies its object `next` back.
    CopyingBack { thread: u8, next: u8 },
    /// Slid, or copied back.
    Done,
}

/// A shadow's state, as `compact.rs`'s `Region::shadow` holds it (D132).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Sh {
    /// Not a shadow.
    None,
    /// Not yet taken.
    Planned,
    /// Taken with buffer `b`, its slide into it running.
    Taken(u8),
    /// Slid into buffer `b`, its waits not yet done.
    Slid(u8),
    /// Its waits done, its slide into buffer `b` not yet.
    Ready(u8),
    /// Its waits ended before a thread took it: it slides in place.
    InPlace,
    /// Its copy back from buffer `b` ready or running, or done.
    Back(u8),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct State {
    heap: Vec<u16>,
    waits: Vec<u8>,
    pc: Vec<Pc>,
    sh: Vec<Sh>,
    /// The pool's buffers' words.
    buffers: Vec<Vec<u16>>,
    /// The buffers free, a bit each.
    free: u8,
    /// The first shadow a thread may still take, a position in the list of shadows.
    cursor: u8,
    /// The objects read, a bit each.
    moved: u64,
    /// A move wrote over a word not yet read, or read a word another move had overwritten.
    broke: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Action {
    /// A thread takes a ready region, or a ready copy back.
    Take { thread: u8, region: u8 },
    /// An idle thread takes the next shadow with a free buffer (D132).
    TakeShadow { thread: u8 },
    /// A region's next step: a move, a count lowered, the join, a copy back's move.
    Step(u8),
}

struct CompactModel {
    layout: Layout,
    threads: u8,
    /// The shadows, positions in the layout's regions, ascending.
    shadows: Vec<usize>,
}

impl CompactModel {
    fn new(layout: Layout, threads: u8) -> CompactModel {
        let shadows = (0..layout.regions.len())
            .filter(|&j| layout.shadow[j])
            .collect();
        CompactModel {
            layout,
            threads,
            shadows,
        }
    }

    fn busy(s: &State, thread: u8) -> bool {
        s.pc.iter().any(|pc| match *pc {
            Pc::Moving { thread: t, .. }
            | Pc::Unblocking { thread: t, .. }
            | Pc::Buffering { thread: t, .. }
            | Pc::Joining { thread: t }
            | Pc::CopyingBack { thread: t, .. } => t == thread,
            _ => false,
        })
    }

    /// The next shadow a thread would take from the cursor, those not planned passed.
    fn next_shadow(&self, s: &State) -> Option<(usize, usize)> {
        (s.cursor as usize..self.shadows.len())
            .map(|c| (c, self.shadows[c]))
            .find(|&(_, j)| s.sh[j] == Sh::Planned)
    }

    /// After a region's last move, or its last count lowered: the next count, or the end (a
    /// shadow's: its join).
    fn after(&self, region: usize, thread: u8, next: usize, shadow: bool) -> Pc {
        let (_, to) = self.layout.unblock[region];
        if next < to {
            Pc::Unblocking {
                thread,
                next: next as u8,
                shadow,
            }
        } else if shadow {
            Pc::Joining { thread }
        } else {
            Pc::Done
        }
    }

    /// The region `d`'s count reached zero: as `Job::waits_done`.
    fn waits_done(&self, s: &mut State, d: usize) {
        let seeded = self.layout.defect == Some(Defect::ShadowNotJoined);
        match s.sh[d] {
            Sh::None => s.pc[d] = Pc::Ready,
            Sh::Planned => {
                s.sh[d] = Sh::InPlace;
                s.pc[d] = Pc::Ready;
            }
            Sh::Taken(b) => s.sh[d] = Sh::Ready(b),
            Sh::Slid(b) => {
                s.sh[d] = Sh::Back(b);
                s.pc[d] = Pc::BackReady;
            }
            Sh::Back(_) if seeded => {}
            sh => unreachable!("a region's waits end once: {sh:?}"),
        }
    }

    /// An object `o` written at its destination: (W)'s check over the words it overwrites.
    fn write(s: &mut State, o: &Obj, words: &[u16]) {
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
    }

    /// An object read: every word its own token, (W)'s other check.
    fn check_read(s: &mut State, o: &Obj, words: &[u16]) {
        if words
            .iter()
            .enumerate()
            .any(|(offset, &t)| t != token(o.number, offset))
        {
            s.broke = true;
        }
    }
}

impl Model for CompactModel {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let layout = &self.layout;
        let n = layout.regions.len();
        vec![State {
            heap: layout.heap.clone(),
            waits: layout.waits.clone(),
            pc: (0..n)
                .map(|j| {
                    if layout.waits[j] == 0 {
                        Pc::Ready
                    } else {
                        Pc::Waiting
                    }
                })
                .collect(),
            sh: (0..n)
                .map(|j| match (layout.shadow[j], layout.waits[j]) {
                    (false, _) => Sh::None,
                    // Only under `WaitsOneShort`: ready at once, it slides in place.
                    (true, 0) => Sh::InPlace,
                    (true, _) => Sh::Planned,
                })
                .collect(),
            buffers: vec![vec![0; 2 * R]; usize::from(layout.buffers)],
            free: ((1u16 << layout.buffers) - 1) as u8,
            cursor: 0,
            moved: 0,
            broke: false,
        }]
    }

    fn actions(&self, s: &State, out: &mut Vec<Action>) {
        let idle: Vec<u8> = (0..self.threads).filter(|&t| !Self::busy(s, t)).collect();
        for (region, pc) in s.pc.iter().enumerate() {
            match pc {
                Pc::Ready | Pc::BackReady => {
                    for &thread in &idle {
                        out.push(Action::Take {
                            thread,
                            region: region as u8,
                        });
                    }
                }
                Pc::Moving { .. }
                | Pc::Unblocking { .. }
                | Pc::Buffering { .. }
                | Pc::Joining { .. }
                | Pc::CopyingBack { .. } => out.push(Action::Step(region as u8)),
                Pc::Waiting | Pc::Done => {}
            }
        }
        if s.free != 0 && self.next_shadow(s).is_some() {
            for &thread in &idle {
                out.push(Action::TakeShadow { thread });
            }
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let layout = &self.layout;
        let mut s = last.clone();
        match action {
            Action::Take { thread, region } => {
                let r = region as usize;
                s.pc[r] = match s.pc[r] {
                    Pc::Ready => Pc::Moving { thread, next: 0 },
                    Pc::BackReady => Pc::CopyingBack { thread, next: 0 },
                    pc => unreachable!("{pc:?}"),
                };
            }
            Action::TakeShadow { thread } => {
                let (c, j) = self.next_shadow(&s).expect("a shadow to take");
                let b = s.free.trailing_zeros() as u8;
                s.free &= !(1 << b);
                s.sh[j] = Sh::Taken(b);
                s.cursor = c as u8 + 1;
                s.pc[j] = Pc::Buffering { thread, next: 0 };
            }
            Action::Step(region) => {
                let r = region as usize;
                match s.pc[r] {
                    Pc::Moving { thread, next } => {
                        let o = layout.regions[r][next as usize];
                        let words: Vec<u16> = s.heap[o.start..o.start + o.size].to_vec();
                        Self::check_read(&mut s, &o, &words);
                        Self::write(&mut s, &o, &words);
                        s.moved |= 1 << o.number;
                        let next = next as usize + 1;
                        s.pc[r] = if next < layout.regions[r].len() {
                            Pc::Moving {
                                thread,
                                next: next as u8,
                            }
                        } else {
                            self.after(r, thread, layout.unblock[r].0, false)
                        };
                    }
                    Pc::Buffering { thread, next } => {
                        let (Sh::Taken(b) | Sh::Ready(b)) = s.sh[r] else {
                            unreachable!("{:?}", s.sh[r])
                        };
                        let o = layout.regions[r][next as usize];
                        let words: Vec<u16> = s.heap[o.start..o.start + o.size].to_vec();
                        Self::check_read(&mut s, &o, &words);
                        let at = o.dest - layout.w_start(r);
                        s.buffers[b as usize][at..at + o.size].copy_from_slice(&words);
                        s.moved |= 1 << o.number;
                        let next = next as usize + 1;
                        s.pc[r] = if next < layout.regions[r].len() {
                            Pc::Buffering {
                                thread,
                                next: next as u8,
                            }
                        } else {
                            self.after(r, thread, layout.unblock[r].0, true)
                        };
                    }
                    Pc::Unblocking {
                        thread,
                        next,
                        shadow,
                    } => {
                        let d = next as usize;
                        // As the compaction's `fetch_sub(1) == 1`: the region whose count
                        // reaches zero is handed on.
                        let old = s.waits[d];
                        s.waits[d] = old.wrapping_sub(1);
                        if old == 1 {
                            self.waits_done(&mut s, d);
                        }
                        s.pc[r] = self.after(r, thread, d + 1, shadow);
                    }
                    Pc::Joining { .. } => {
                        let (Sh::Taken(b) | Sh::Ready(b)) = s.sh[r] else {
                            unreachable!("{:?}", s.sh[r])
                        };
                        if layout.defect == Some(Defect::BufferReleasedEarly) {
                            s.free |= 1 << b;
                        }
                        let ready = matches!(s.sh[r], Sh::Ready(_))
                            || layout.defect == Some(Defect::ShadowNotJoined);
                        if ready {
                            s.sh[r] = Sh::Back(b);
                            s.pc[r] = Pc::BackReady;
                        } else {
                            s.sh[r] = Sh::Slid(b);
                            s.pc[r] = Pc::Waiting;
                        }
                    }
                    Pc::CopyingBack { thread, next } => {
                        let Sh::Back(b) = s.sh[r] else {
                            unreachable!("{:?}", s.sh[r])
                        };
                        let o = layout.regions[r][next as usize];
                        let at = o.dest - layout.w_start(r);
                        let words: Vec<u16> = s.buffers[b as usize][at..at + o.size].to_vec();
                        Self::check_read(&mut s, &o, &words);
                        Self::write(&mut s, &o, &words);
                        let next = next as usize + 1;
                        if next < layout.regions[r].len() {
                            s.pc[r] = Pc::CopyingBack {
                                thread,
                                next: next as u8,
                            };
                        } else {
                            if layout.defect != Some(Defect::BufferReleasedEarly) {
                                s.free |= 1 << b;
                            }
                            s.pc[r] = Pc::Done;
                        }
                    }
                    pc => unreachable!("{pc:?}"),
                }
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
                let pool = ((1u16 << m.layout.buffers) - 1) as u8;
                !out.is_empty()
                    || (s.pc.iter().all(|&pc| pc == Pc::Done)
                        && s.sh
                            .iter()
                            .all(|sh| matches!(sh, Sh::None | Sh::InPlace | Sh::Back(_)))
                        && s.free == pool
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
    let checker = CompactModel::new(layout, threads)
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
const BY_HAND: usize = 6;

/// The layouts checked: written by hand — objects crossing regions, a large object over three and
/// over four regions, garbage at the start, in the middle and between every two survivors, a dense
/// prefix, a near-whole slide (WS-RC5's finding: a few dead words at the base, every region then
/// waiting for the one below it) — and generated from seeds, each with a region that waits.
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
        // A near-whole slide: two dead words at the base, then a live run over six regions.
        vec![
            (2, false),
            (4, true),
            (4, true),
            (4, true),
            (4, true),
            (4, true),
            (4, true),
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
        if Layout::new(&objects, None, usize::MAX, 0).waits_somewhere() {
            out.push(objects);
        }
    }
    out
}

/// A cut and a pool: the cap in regions and the buffers.
type Cut = (usize, u8);

/// The cuts and pools the shadows are checked at (D132): a cap of one or two regions, so that the
/// small layouts' chains pass it, with one buffer — taken again by shadow after shadow — and two.
const CUTS: &[Cut] = &[(1, 1), (1, 2), (2, 1)];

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
            let found = check(Layout::new(objects, None, usize::MAX, 0), threads);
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

/// D132: with the plan's shadows at every cut and pool of [`CUTS`], every layout that has a shadow
/// keeps (W) and (S) — every region slid once, every shadow copied back or slid in place, every
/// buffer back, the heap laid out —, at two threads, at three over the hand-written ones.
#[test]
fn the_shadows_and_their_copies_back_hold_on_every_layout() {
    let (mut states, mut checked, mut shadows) = (0, 0, 0);
    for (k, objects) in layouts().iter().enumerate() {
        for &(cap, buffers) in CUTS {
            let layout = Layout::new(objects, None, cap, buffers);
            if layout.shadows() == 0 {
                continue;
            }
            checked += 1;
            shadows += layout.shadows();
            let threads = if k < BY_HAND {
                [THREADS, 3].as_slice()
            } else {
                &[THREADS]
            };
            for &threads in threads {
                let found = check(layout.clone(), threads);
                states += found.states;
                assert!(
                    found.broken.is_empty(),
                    "layout {k} {objects:?}, cap {cap}, {buffers} buffers, {threads} threads: \
                     {found}"
                );
            }
        }
    }
    assert!(checked >= 50, "{checked} layouts with shadows");
    eprintln!(
        "compact_model, shadows: {checked} layouts and cuts, {shadows} shadows, {states} states"
    );
}

/// Each seeded defect, the property its counterexample must break on some layout, and the cut and
/// pool it is checked at (none for the plan's own defects).
const SEEDED: &[(Defect, &str, Option<Cut>)] = &[
    (Defect::WaitsOneShort, PROPERTY_W, None),
    (Defect::UnblockOneShort, PROPERTY_S, None),
    (Defect::ShadowNotJoined, PROPERTY_W, Some((1, 2))),
    (Defect::BufferReleasedEarly, PROPERTY_W, Some((1, 1))),
];

#[test]
fn every_seeded_defect_is_found() {
    let mut missed = Vec::new();
    for &(defect, property, cut) in SEEDED {
        let mut found_on = 0;
        for objects in layouts() {
            let layout = match cut {
                None => Layout::new(&objects, Some(defect), usize::MAX, 0),
                Some((cap, buffers)) => {
                    let layout = Layout::new(&objects, Some(defect), cap, buffers);
                    if layout.shadows() == 0 {
                        continue;
                    }
                    layout
                }
            };
            let found = check(layout, THREADS);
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
