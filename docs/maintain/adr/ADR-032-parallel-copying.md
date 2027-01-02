# ADR-032: Parallel copying as the one collector: the stopped workers and parked copy threads copy in the same stop, the serial copy its one-thread setting; a start-up tune-in for thread count and placement; the 5 % heap rule under a ceiling; the semispaces' spacing

Status: Accepted as built (2026-11-17, the administrator's decision D111, at release 0.4.0; proposed
2026-11-11). Written by the administrator's decision D93, which chose ADR-031 E step 2's outcome,
parallel copying alone, and asked for the build's design before anything is built. Documents only;
no code changed. Date: 2026-11-11. Spec: §3.2, §29, §29.1, §34.4. ADR-001, -011, -024, -025, -026,
-027, -030 (off-ramp 1, WS-R1P), -030A, -031; roadmap decisions D82, D84, D85, D92, D93; [the engine
plan](../archive/engine-plan.md). Amendment E.11, the low-space signal, accepted by the administrator's
decision D200 (2026-12-17; slice WS-K97), not built yet.

## Context

**The administrator's words, verbatim.**

- D92 (2026-11-11): "I agree to the 50ms and the 5%." And: "regarding the memory ceiling: a quarter
  of physical memory would be fine as a default, if --heap-limit can go beyond (which I understood
  is currently not the case). The rest is fine, please go on that way."
- D93 (2026-11-11), after reading WS-P8.2's counted reading and WS-P8.5's prototype: "Yes, a shorter
  stop is acceptable in place of no stop at all. ManyTalk was not meant to provide realtime
  serivices. The claim was more that an application (and this is a broad spektrum vor an
  Application Development Platform) would rarely need to pause for GC. This would not include
  syncronization cost which would just slow down the Application and may eventually be egalized by
  level 0 gains."
- D93, the question left open: "we said that the existing GC rests for cases where prallel
  collector can't win (not enough cores available). However this might even be contestible. It is
  not yet clear to me how both GC can co-exist. For the interpreter this might eventually come at an
  additional cost if not two different runtimes that decide in a prelude."
- 2026-11-11 22:43: "parallel copying is likely very platform dependent as it will be memory
  bandwidth bound. Apple silicon's unified memory architecture usually has higher bandwidths and
  can gain to more threads. On Windows and Linux we'll have the Threadripper platform with memory
  channel per chiplet and the possibility to nail cores for this. You should consider this and
  eventually plan for a tune-in prelude when the VM is started."
- 2026-11-11 22:47, on tuning from real collections: "\"tuning from the first real collections
  instead\" is risky as it can increase the pause above threshold." This record takes it as a
  constraint (D.5): no real collection runs a trial setting.
- 2026-11-11 23:47, on the prelude: "Tune-in should be a simple count-up of cores, eventually pinned
  to chiplets. This should not take more than some ms and prelude is not critical." D.4 is that
  count-up.
- 2026-11-11 23:51, on the same: "Tune-up should also determine the minimum memory size needed to
  improve with parallel copy (overhead break-even). This should avoid the cache problem." D.4's
  break-even volume and the count per collection.

**What the evidence round read** (`crates/mt-conformance/benches/RESULTS.md`, "The collector
study's counted reading" and "The collector study's parallel copying on a branch"; ADR-031's notes
of WS-P8.2 and WS-P8.5). Against D92's numbers, per counted sample:

- *Today's collector* passes on rung 11's eight programs (the longest pause at most 12.10 ms, the
  time in pauses at most 2.06 %) and fails both on rung 10's three heaps at every heap where the
  loop collects, under today's rule at both executors and held (56.26 to 432.69 ms; 7.13 to
  21.28 %); held at 4 GiB the 1 GiB churn passes by the run's length alone.
- *The prototype* (branch `ws-p8.5`, 51f5bec0: today's copy run by the stopped workers in the same
  stop) brings rung 10 within both numbers at 15 workers under both rules (the loop's longest pause
  6.6 to 41.6 ms, 1.4 to 3.7 %), at 8 workers but for the 1 GiB heap (54.5 and 55.7 ms), at 4
  workers at 128 MiB under today's rule alone, at one worker nowhere. The pause's speed-up against
  its own one-thread run: 3.7 to 3.9 at 4, 6.6 to 7.3 at 8, 8.8 to 10.3 at 15 (rung 10); 3.1 to
  3.2, 3.8 to 4.4 and 3.7 to 4.1 on rung 11's 12.4 MiB image, where 15 to 36 % of a pause of about
  1 ms stays serial. At one thread the parallel code is within 1 to 4 % of main's serial copy.

**What this record is.** ADR-030's off-ramp 1 ("WS-R1P, a parallel `scan_all` (size M), no
barrier, no flag") as D93 takes it, with D92's heap rule: a design, reviewed (its findings and
their resolution at the end), then the administrator's answers to its open questions, then the
slices of H. Nothing here adds a barrier, a level, or a second collector.

## Decision

### A. One collector, and what the interpreter pays (item 1)

**A.1 The integrator's claim, checked against the prototype's code.** The claim: serial and
parallel copying are the same collector in the same stop, so the interpreter pays nothing and needs
no second runtime. In the prototype the parallel copy replaces `SharedHeap::copy` inside
`collect_world`, under the same round of the handshake (`Heap::lead`): the same world stop, roots,
weak policy, ephemeron fixpoint, symbol table and chunk partition. Every change on a mutator's path
(`git diff af4a54a6 ws-p8.5`):

| Path | In the prototype | What the running mutator pays | In the build |
|---|---|---|---|
| Allocation (`alloc_with`, the TLAB refill, `reserve_after_collecting`) | unchanged | nothing | unchanged; the threshold it compares with is set otherwise (E.6), read as before |
| Stores and loads (the physical accessors under ADR-002's barrier) | unchanged; no collector barrier | nothing | the store site, a no-op (ADR-033 B.8; slice WS-Z0): the three physical stores of an oop slot call it, its body behind features no shipped build enables, the shipped text unchanged |
| The safepoint poll (the attention word) | unchanged | nothing | unchanged |
| A parked worker's wait (`Heap::park_if_requested`) | each look also reads the job slot: two relaxed loads (`JobSlot::help`) | nothing: the loop runs only inside a stop | kept |
| An idle worker's entry (`WorkerSlot::go_idle`) | a mutex taken and `thread::current()` stored at **every** idle entry | a lock and two reference-count updates per idle entry, not measured | the handle registered on the thread that uses the `Heap`, once: at `run_worker`'s start and on the session's own thread, again only when a `Heap` moves to another thread (`attach` runs on worker 0's thread before the handle moves into `mt-worker-i`, `session.rs`, so it cannot register there): nothing per entry |
| An idle worker's exit (`wake` → `wake_helping`) | the copy joined only while a leader holds the slot | nothing outside a stop | kept |
| The reference executor's quantum end | nothing | nothing | one addition per quantum to E.7's step counter, never per step |
| The session (`Session::open_with`) | `set_copy_threads(workers)`, once | nothing | B's configuration, once; the count-up of D.4 at every start, a few ms, which creates the copy threads it chooses (B.4) |

So the claim holds for what the interpreter executes, once the idle entry's store moves out of the
entry (an argument from the code; G.3 reads it at two layouts, since a listing proves nothing,
ADR-030A's fact 11). What is not nothing are four indirect effects, each read:

1. **The layout a copy leaves.** The prototype's order is not Cheney's, even at one thread. The
   mutator's own time moved by −4.9 to +1.4 % on rung 10, −0.9 to +1.3 % on rung 11, and −25 to
   −30 % in one cell, the forked churn at 128 MiB (not examined, D75). It can go either way; G.3
   reads it.
2. **Collection counts through today's threshold rule**, which reads the to-space's top (with the
   copy's chunk tails) and, through `busy`, the pause: T1 collected 6 times against main's 16, F at
   15 workers 58 against 41. E replaces both readings.
3. **The method cache emptied after every collection** (WS-P8.1a: 490 to 510 slot loads to refill):
   unchanged, paid per collection, so a rule that collects more or less often moves it (F item 2).
4. **An attempt's address ranges.** `Attempt::owns` tests an oop against its attempt's ranges one
   by one (`mt-process`'s `attempt.rs`), and the prototype opens one chunk per thread per label,
   so a label copied by many threads comes back in many ranges. A.4 keeps a label's chunks shared
   by the threads, so its ranges stay as few as the serial copy's; G.3 reads the attempt rows.

**No second runtime.** The number of copying threads is a value the leader computes when a
collection starts, from the last collection's live words and two numbers the prelude found at
start-up (D.4); no interpreter code tests it, and the binary has one interpreter and one copy: the
administrator's "decide in a prelude", without two runtimes.

**"The existing GC rests for cases where parallel collector can't win."** That case is the copy at
one thread: the same code with no helpers. On the release machine the one-thread run was 1 to 4 %
faster than main's serial copy on rung 10 (58.55 against 59.22 ms, 216.69 against 222.74, 393.74
against 397.86, today's rule) and 2 to 3 % slower on rung 11 (S 3.93 against 3.85 ms, F 5.26 against
5.12). So nothing is kept beside it (A.2), and the administrator's doubt ("this might even be
contestible") is answered: there is one collector, and too few cores means its one-thread setting.

**A.2 One code in the shipped build, the existing copier kept as the tests' oracle.** The shipped
build runs the parallel copy's job for every copy; with no helpers it runs on one thread and has no
race, so its order is fixed by the heap alone. The image's **save** and the loader's
**relocation** both run it at one thread, so that a saved heap and its restored image lay their
objects out alike, as properties' restore test
(`restore_at_a_different_base_is_identical_up_to_relocation`) asserts. *To be verified by
WS-R1P.1*: the prototype passed that test with `Copier` doing both (it failed under
`MANYTALK_GC_THREADS=8` until `gc_par::SerialCopy` kept the save serial), never with the job at
one thread doing both. The price is the one-thread run's 2 to 3 % on the image's small heap
(above).

**`crate::gc::Copier` stays, compiled for tests alone** (`cfg(test)` and a test feature for the
integration tests), as the collector's oracle: the engine plan's section 3 makes today's collector
the reference work is checked against, and ADR-030 O.5 kept it so. G.4's aligned comparison
checks the job at every thread count against `Copier`'s collection of the same heap (the words
copied, the survivors' graph up to isomorphism, every ID, the weak referents and ephemerons
cleared), not against the job's own one-thread setting. The cost is two texts of the copy in the
repository, one of them never shipped. Windows' reservation arm runs `Copier` in the shipped build
until WS-R1P.2 ports the job to the arm, at one thread first (question 1). *(Done 2026-11-13: since
WS-R1P.2 no shipped build copies with `Copier`; its notes at the end.)*

**A.3 Work, forwarding and termination** (the prototype's, kept unless named).

- *Forwarding.* A thread claims an object by a compare-and-swap of its from-space H0 to a busy mark
  (`BUSY`: the GC mark and FORWARDED with address 0, which no other header carries during a copy),
  copies it into a chunk of its own, then stores the forwarding header with release; a loser waits
  for the header. A key deferred ephemerons wait on is released by the claim's winner alone, the
  index under a lock (ADR-023 D.1).
- *Work.* Each thread keeps scan ranges: whole objects copied and not yet scanned (its frontier, a
  Cheney scan pointer per open chunk) and pieces of 256 slots of a larger pointer object, on a
  private stack that takes no lock. The prototype hands work to idle threads through **one shared
  pool under one mutex**, read at 15 threads at most. The administrator's machines run 63 and 127
  workers by default (ADR-025's table of the machines); no reading exists of one lock under that
  many threads. **The build keeps the private stack and shards the pool**: when another thread is
  hungry, a busy thread moves the older half of its stack into a donation deque of its own, behind
  its own mutex, and a hungry thread steals from the others' donation deques (a judgement, which
  G.4's readings at 63 and 127 threads check). A thread's own work stays lock-free, as in the
  prototype whose one-thread run was read; the prototype's pool remains the measured reference.
- *Termination.* A phase ends when every thread that joined it is idle and no work is left; only a
  busy thread adds work, so the state cannot be undone. With donation deques the end is decided on
  a count of idle threads and a check of every deque, and ADR-031 C.2's lesson applies: a count
  that a hand-in and a pop within one look can fool is not enough, so the decision reads a monotone
  counter of work handed out. The job slot's publish, seat-taking and retract (`users` and
  `seats`, sequentially consistent) and the phases' end are model-checked with seeded defects
  (G.4). *Amended 2026-12-17 (slices WS-K98, WS-K99):* the slot holds the job's address and its
  entry, the entry stored first as the slot's claim (one job at a time), by a publish never
  inlined (the note "the job slot's entry word").
- *The serial steps between phases* run on the leader while the others wait for the next phase
  (A.5).

**A.4 Copy chunks, their tails, and the join.** In the prototype each thread fills copy chunks of
its own, one open chunk per attempt label, carved off the to-space's bump pointer by
compare-and-swap; a thread's chunk is the serial copy chunk divided by the thread count (at least
64 words), so the open chunks' tails at the end come to about one serial chunk per label. At the
end the threads' chunks, sorted, are the chunk table.

- *Labels apart from threads* (the build). Committed objects keep per-thread chunks. An object of
  an attempt's label is copied into that label's one open chunk, shared by the threads: a thread
  takes its words by a compare-and-swap of the chunk's top that never passes the chunk's end, and
  pushes the copied object's range onto its own stack as scan work once the object is written, so
  a shared chunk needs no frontier of its own. An object that does not fit sends the thread to the
  label's refill, under a mutex of the label taken only then: the first thread there carves a new
  chunk off the to-space, sized as the serial copier sizes a label's (its tail paid from K15's
  budget under a limit), records it for the chunk table and installs it as the label's open chunk;
  a thread that finds a new chunk installed retries there. An object larger than a chunk gets a
  chunk of its own, as in the serial copy. The chunks' final tops are read at the join, when every
  thread has left. Labelled objects are those of attempts open at the collection, few next to
  committed ones, so the shared top costs little (a judgement, read as a pause by G.2's `shapes`
  row and as mutator time by G.3's attempt rows); a
  label's tails stay one chunk's, its ranges as few as the serial copy's (A.1 item 4), and
  Windows' commit before a copy counts per-thread tails once and per-label tails once a label
  (`copy_bound`, F item 4). Without it, 127 threads could leave about 127 × 512 KiB, 63.5 MiB, of
  tails per live label (derived from A.4's chunk size below). *(Amended by slice WS-R1P.10,
  2026-11-17: the shared top did not cost little for one large label. One attempt's graph of
  128 MiB open at the collection paused 65 ms at one copy thread and 381 ms at 15, the threads
  trying the word 9.3 times per object at 15. So with helpers a thread claims the unclaimed
  labelled objects a scan item references, holds them in a batch of at most 256 objects or 8 192
  words, and places them in blocks: one compare-and-swap of the top for as many as fit in the
  open chunk, a refill only when a block's first object does not fit, the block's range pushed
  once as scan work. A thread that holds claims never waits for one. The chunks, ranges and tails
  are what one object at a time would make, and `copy_bound` is unchanged. One thread places each
  object as before. Its notes at the end.)*
- *The join grows with the heap.* Merging and sorting the chunks (`join`) was the largest serial
  step on rung 10: 0.16 to 0.98 ms at 15 threads, about 33 000 chunks at 1 GiB. Its count grows with
  the live words over the chunk size, so at the 16 GiB a default ceiling allows on the release
  machine (E.8) it would be about 16 times 1 GiB's (an extrapolation, labelled so; not read). The
  build: each thread's chunks are ascending (one monotone bump pointer), so a k-way merge replaces
  the sort; and a thread's chunk grows with the last live heap, `max(serial chunk ÷ threads, live
  words ÷ 16 384)`, capped at the serial chunk (65 536 words), which keeps the table near 33 000
  chunks up to 16 GiB live and leaves at most threads × 512 KiB of committed tails (derived).
- *The tails and the threshold.* The tails are why the prototype's collections fell elsewhere
  (WS-P8.5's finding: the image's serial copy ends exactly at half of the 25 MiB threshold, the
  parallel copy's open tails above it, so the threshold doubled at the first collection). E.6 reads
  the live words exactly instead of the top, so tails move no collection.
- *Under a heap limit* the tails are spent from K15's tail budget, shared by the threads, as the
  prototype does (`Job::chunk_for`).

**A.5 What stays serial, and what parallelising it would buy** (WS-P8.5's per-step medians, ms per
collection).

| Step | Rung 10, 15 threads | Rung 11, 15 threads | In the build |
|---|---|---|---|
| Roots (on the leader: the weak policy's reports and the ephemeron roots' naming are its thread's) | 0.07 to 0.08 | 0.070 to 0.096 (S, T1 to T5); 0.399 (F); 0.303 (F1) | Serial. Each stopped worker could trace its own lent roots, with the reports and the naming kept per thread and merged; that buys at most the roots' time, up to about 0.4 ms of F's 1.42 ms (derived), which no D92 number needs. Later, on a reading that asks for it |
| `join` (the chunks merged and sorted) | 0.16 to 0.98 | 0.055 to 0.112 | A.4's merge and chunk size |
| Symbol table's compaction | 0.06 to 0.07 | 0.021 to 0.097 | Serial |
| Weak policy, ephemerons' fixpoint outside the scans, weak pass, `IdTable` rebuild, tag census | under 0.01 each | under 0.01 each | Serial; G.2's `shapes` row reads heaps with many weak objects, ephemerons and IDs first, since these heaps hold few |
| `prep` (the job published, idle workers unparked) | 0.03 to 0.06 | up to 0.024 | B.4 wakes the copy threads before the copy |

The serial share was 0.0 to 6.5 % of the pause on rung 10 and 15 to 36 % on rung 11, where pauses
are about 1 ms and every counted program is already within both numbers.

*Amended 2026-11-18 (ADR-034 A.6; slice WS-RC1):* a sliding compaction runs in the same round on the
same job, its serial steps on the leader: the roots twice (to mark, then to rewrite, before any
slide), the discarded chunks forwarded to 0, the symbol table settled in place, the weak policy and
the weak pass over the marked weak objects in place, the ephemerons' fixpoint by the bitmap, the
`IdTable` rekeyed from the old table (new(k) for every marked key) and the chunk table rebuilt from
the old one, the stripes' totals scanned and the regions' two sweeps of waits (A.4); its marking,
summary, slides and the clearing of its bitmap are phases of the job.

*Amended 2026-12-22 (ADR-038 H (d); slice WS-S3):* the symbol table's row above is no serial step
any more where the table is large. Since the table is hashed (ADR-038 B) no entry moves and a slot
depends on no other, so its pass is one more phase of the job, in the copy after the fixpoint's last
scan and before the helpers are let go, in the compaction after the marking's last phase; the leader
stores the two counts. A small table, a collection at one thread and a re-form's rebuild stay on the
leader (ADR-038's notes of slice WS-S3). Since slice WS-S3b the copy's first step moves no array
either: the leader reserves the array's place, and the pass reads its slots in from-space (ADR-038's
notes of slice WS-S3b). Since slice WS-S3c the leader that settles a small table alone, in the copy
and in a re-form's rebuild, does so once the job is finished and while the helpers leave it, and waits
for them after the pass (ADR-038's notes of slice WS-S3c).

**A.6 Where the prototype and the earlier records disagree.**

- ADR-030's sketch of P8.5 parallelised "only `scan_all`'s copy ... over the parked workers". The
  prototype also runs the scans inside the weak policy's settlement and after the ephemeron roots,
  and seats the held idle workers too (the leader unparks them so that they do not sleep out the
  2 ms idle slice, `PARALLEL_IDLE_SLICE`).
- ADR-030 B.3 judged that "parallel copiers reach about half to two thirds of linear at this core
  count". Rung 10 read 0.6 to 0.7 of linear at 15; the image read 0.25 to 0.28 (3.7 to 4.1 times
  at 15), below that judgement, its serial steps the reason.
- ADR-031 B row 2 and ADR-030 P keep "the existing collector ... the reference executor's always".
  C.3 departs from that if the administrator agrees (question 2): the reference executor's
  collection may copy with threads, its collection points kept deterministic by accounting.
- ADR-031 J.2 fixed `--heap-limit` as a held threshold below 32 GiB; E.8 and E.9 amend both.
- The prototype's test knob `MANYTALK_GC_THREADS` spawned N − 1 threads for each collection and was
  read by `SharedHeap::new`, so it reached every heap a `cargo test` binary made; the build keeps
  parked threads (B.4) and makes the variable the documented override (D.4), read by `manytalk`'s
  session alone, never by `mt-heap`.

### B. Who copies (item 2)

**B.1 The stopped workers.** As in the prototype: a parked worker takes a seat from its safepoint's
spin, a held idle worker from its managed wait. They are on a core already, which is why the
prototype measured well with them. (Slice WS-PF7: a stopped worker whose stop lasts sleeps, and
every seat offer wakes it; the amendment at the end.)

**B.2 Copy threads beside them.** Under the reference executor there is no other worker, and under
`--workers 2` there is one: neither gains from the stopped workers alone. So the runtime keeps a
**pool of copy threads**, at most k − 1 for the tuned count k (D), which take the seats the stopped
workers do not. They serve both executors. Copy threads touch no Smalltalk state and make no
scheduling decision; they run only inside a stop.

**B.3 Seats.** A collection offers k − 1 seats; the copy never waits for a seat to be taken (a
thread that is not scheduled in time simply does not join), and a joined thread leaves when the job
ends. Which thread takes a seat first follows placement (D.3): on macOS, which offers no affinity,
the stopped workers first, then the copy threads; on Linux and Windows the pinned copy threads
first where the placement asks for cores the workers do not occupy, else the stopped workers. That
order is a judgement; WS-P9.2 reads it on the administrator's machines.

**B.4 Their life and their cost when idle.** Created once and lazily, joined at exit; never per
collection and never inside a pause, since a pool of 15, 63 and 127 threads takes 132, 656 and
1 300 µs until every thread runs on the release machine, 188, 867 and 1 761 µs on the
administrator's Linux machine and 372, 1 450 and 2 998 µs on the administrator's Windows machine
(ADR-025 `spawn`). Against a whole `run --eval '0'`, 10.73, 19.56 and 21.30 ms from start to exit
(ADR-025 S4), the release machine's 15 cost about 1.2 % (132 of 10 730 µs) and a pool of 127 about 9
to 14 % on each machine. The count-up (D.4) creates them step by step at every start and keeps those
of the count it chooses, so a start creates only as many as its knee needs, inside the count-up's
few milliseconds. Under `--gc-threads` there is no count-up, and they are created after the round of
the first collection whose live words pass 32 MiB (about 11 ms of serial copy at 0.33 ms per MB; a
judgement): before that the leader and the stopped workers copy. Between collections each is
parked: no
processor time, a small stack (256 KiB, a judgement: the copy is iterative) and its lane's
buffers, kept for reuse. The leader wakes them when it opens the round,
before it waits for the workers to park, so the wake overlaps the stop: a park/unpark round trip
costs 2.96 µs on the release machine, 4.80 on the Linux machine and 0.70 on the Windows machine
(ADR-025 `wake`, two wakes per round trip). Stopped workers without a seat wait as today (256 looks,
then yield); on x86 a spinning SMT sibling shares a core with a copy thread, and whether such a
worker should block instead is to be verified by WS-P9.2 (default: today's wait).

*Amended 2026-11-19 (slice WS-E10.2):* the count k may change at run time (D.4's amendment). A
higher count's copy threads are made after the setting's stop, never inside a round, where the
heap makes copy threads at all (past 32 MiB live), placed as the pool places every copy thread. A
lower count creates nothing and stops nothing: the threads beyond it stay parked, since a round
wakes only the seats it needs, and a later higher count wakes them again.

**B.5 What it buys.** The reference executor and few-worker runs copy with k threads; under the
parallel executor nothing changes but the seat order. `manytalk run` runs the reference executor by
default (`--reference (the default)`), so without copy threads every default run would keep today's
pauses: 420.38 ms (today's rule) and 410.69 ms (held at 2 GiB) on the 1 GiB churn at the reference
executor (WS-P8.2).

### C. Determinism where it matters (item 3)

**C.1 What must not vary between runs of a seed under the reference executor**: where collections
fall, which weak referents are cleared, which ephemerons are cleared, and the image save's layout.

**C.2 What a parallel copy varies, and what it does not.** The survivors are fixed by reachability,
and so is everything decided from them: the weak policy decides by tag, the ephemerons' fixpoint has
one answer, the symbol table compacts in byte order, IDs follow their objects, the tag census is a
set. The prototype's checks agree: aligned by `MANYTALK_GC_STRESS=10000`, F's 2 900 collections
copied exactly the serial collector's words at 1, 4, 8 and 15 threads; S's first 955 did (past that
point main's own two runs differ); the suite passed at every thread count. **What varies is the
layout**: which thread wins a claim decides where an object lands, so the to-space's top varies with
the tails, and today's rule, reading the top, moves collections ("the first one or two at 4 to 15
[threads equal], the rest apart").

**C.3 The choice.**

- **(a) Determinism by accounting** (recommended, question 2). Every input of the heap rule is a
  count the copy makes exactly: the live words (the lanes' copied words summed) and the words
  carved since the last collection (the from-space's top less the last copy's top: under one worker
  the mutator's own TLAB tails are part of the program's run). The next collection is placed as a
  budget above the copy's top (the threshold set to top + budget, E.6), so the copy's tails neither
  add nor take allocation. Two more readings of the top go the same way: `GcStats`' `words_copied`
  and `lastLiveWords` (`RuntimeDiagnostics collections`) report the exact live words, and the
  mutators' TLAB size, which reads the threshold (`chunk_words_for`: a sixteenth of it per worker
  below 64 Ki words, so for thresholds under 8 MiB), reads the logical threshold L + B instead of
  the absolute index. Under a heap limit or `--heap-fixed` (E.8) the bound is counted the same way:
  allocation may carve the bound less L above the copy's top, so out-of-memory falls at the same
  word whatever the tails; K15's tail budget still keeps the copy inside the reservation.
  Collection points then depend on the program and the seed alone, at any thread count. *Cost*:
  none at run time (the lanes count their words already); two diagnostics' meanings change.
  *To be verified by WS-R1P.1*: that no structure keyed by address lets its iteration order reach
  the program or the scheduler. Those seen while reading are lookups only (the `IdTable`, the
  interpreter's `resized` table, the weak tables of reconstructed exceptions); the method cache is
  emptied at every collection. *The test*: main itself does not repeat everything (S's collections
  differ between two runs of main after the 955th, WS-P8.5), so it first runs main twice and keeps
  what main repeats; then each such reference seed of the stage gates, at one and at N copy
  threads, under today's rule's replacement and under `--heap-fixed`, gives the same sequence of
  (cause, words carved before it, live words, weak referents cleared, ephemerons cleared, Symbols
  dropped) and the same checkpoint traces.
- **(b) One thread under the reference executor.** Deterministic layout as well. *Cost*: no
  reference run gains, and `manytalk run`'s default stays at today's pauses (B.5).
- **(c) A deterministic parallel layout**, for instance survivors placed in from-space order after a
  parallel mark and a prefix sum. *Cost*: a second pass over the live heap and a different locality
  (layout alone moved one cell's mutator by 25 to 30 %, A.1); no reading. Not recommended.
  *Amended 2026-11-18 (ADR-034; slice WS-RC1):* built beside the copy, for memory, not in its
  place: the sliding compaction (`--gc-compact always`) is this layout in place — a parallel mark,
  prefix sums over regions and blocks, the survivors slid down in address order —, the same at any
  thread count, so its collection points follow the program and the seed as the copy's do.

**C.4 The image's save and load** run the one-thread setting (A.2): only `manytalk build` saves, so
its pause is on no program's path.

**C.5 The rule's clock.** A heap rule that reads wall-clock time (D92's) is not deterministic. Under
the reference executor its time inputs become counts (E.7).

### D. Thread count and placement under a memory-bandwidth bound (item 4)

**D.1 Which numbers exist and which do not.**

| Exists | Where |
|---|---|
| The parallel copy on the release machine at 1, 4, 8 and 15 workers, on rung 10's three heaps and rung 11's programs | WS-P8.5 |
| The serial collector's pause per MB live on all three machines: the release machine 0.309 to 0.345 ms, the administrator's Linux machine 0.291 to 0.403, the administrator's Windows machine 0.647 to 0.807 on its heap arm and 0.311 to 0.353 with `zeroed-semispaces` | ADR-025 S3 (set A's heap rows) |
| The Windows heap arm's collector after ADR-027 B.1: 0.34 to 0.44 ms per MB live | ADR-027's Context |
| Streaming reads and copies at 1, 8 and one thread a core on all three machines; one L3 slice's link on Windows | ADR-025 S3 (below) |
| SMT's yield on a streaming read: 1.12 (Linux), 1.03 (Windows); k workers on k/2 cores' both threads 1.02 to 1.81 times k cores' time (Linux), 1.13 to 1.76 (Windows) | ADR-025 S4 |
| Where Windows runs the default 63 workers: 95 to 97 % in processor group 0 | ADR-024's notes of N2.1 |

**Not read anywhere:** any parallel copy on x86-64; any copy above 15 threads; any placement of
copying threads; dedicated copy threads, or a QoS class for them, on the release machine; heaps
shaped against parallel copying (a long chain); and the heap rule of E.

**The streams (ADR-025 S3, GB/s, median):**

| | Release machine | The administrator's Linux machine | The administrator's Windows machine |
|---|---:|---:|---:|
| Read, 1 thread | 83.3 | 45.8 | 62.5 |
| Read, 8 threads | 271.8 | 164.9 | 70.1 |
| Read, one thread a core (16, 64, 64) | 284.2 | 168.8 | 325.7 |
| Copy, 1 thread | 147.5 | 49.5 | 74.2 |
| Copy, 8 threads | 336.4 | 152.4 | 77.6 |
| Copy, one thread a core (16, 64, 64) | 344.2 | 106.3 | 358.1 |

Windows put the eight threads on one L3 slice, whose link carries about 66 GB/s; Linux spread them.
On Linux one thread a core copies *less* than eight threads (106.3 against 152.4).

**D.2 Is the copy bandwidth-bound?** Derived from the numbers above, labelled so:

- *The release machine, 15 threads.* The 1 GiB churn's loop pause, 38.40 ms (mean, today's rule)
  for 143 335 098 live words, is 29.9 GB/s of data copied (2.91 GB/s at one thread). Even counted
  three times (read, written, read again to scan) that is about a quarter of the machine's 344.2
  GB/s copy, and the speed-up still rose from 8 to 15 threads. **A judgement: at 15 threads the copy
  is not bandwidth-bound there**; its losses are the serial steps and the uneven lanes (the busiest
  thread copied up to three times the idlest's words at 128 MiB).
- *The Threadripper machines.* One thread copies about 2.5 to 3.4 GB/s of live data on Linux (0.291
  to 0.403 ms per MB) and 2.3 to 2.9 GB/s on Windows' heap arm after ADR-027 (0.34 to 0.44). If
  their parallel copy scaled as the release machine's did at 15 (10.25 of 15), each thread would ask
  about 5 to 7 GB/s of traffic counted three times, so 32 threads 165 to 220 GB/s: past one L3
  slice's link (66 to 78 GB/s) once about 10 to 15 copying threads crowd a slice, and past Linux's
  106 to 152 GB/s in total from about 15 to 30 threads (an extrapolation, not a reading). **So on
  these machines placement over the slices matters, and on Linux more threads can be slower.** This
  is the administrator's 22:43 remark in numbers, and why the thread count is tuned rather than
  fixed.

**D.3 Placement, per platform.** Only copy threads are placed; the workers are not pinned (their
placement is scheduler work, ADR-028 M row 3b). *Amendment 2026-11-20 (slice WS-N5, ADR-024's
section "Windows' processor groups for the workers"; the administrator's decision D123):* shipped
builds leave the workers' placement to Windows at every count; only the measuring build
`worker-groups` places them by group (each given a whole group, never a processor, Windows placing
it within the group), by the rule `MANYTALK_WORKER_GROUPS` names. The copy threads' placement here
is unchanged.

- *macOS.* No hard affinity for a user process. Copy threads run at the QoS class
  `QOS_CLASS_USER_INTERACTIVE` (D.8), which the system schedules on performance cores first; the
  release machine has 12 performance and 4 efficiency cores, and its default 15 workers include the
  efficiency cores (ADR-025 item 6). A 256-slot piece bounds what a slow lane holds at a phase's
  end.
- *Linux.* `sched_setaffinity` per copy thread (D.8). Named placements, read from `/sys` as
  `tools/machine.py topology` reads them: `spread` (one thread a core, round-robin over the L3
  slices, SMT siblings last) and `compact` (fill one slice, then the next). The administrator's
  Linux machine is one NUMA node. On a machine with several nodes the to-space's pages are first
  touched by whoever copies into them; an interleave policy for the semispaces is a later question,
  not designed here.
- *Windows.* `SetThreadGroupAffinity` per copy thread, so that a copy thread may sit in the
  processor group the default 63 workers leave nearly idle (Windows packs them into one group of
  its choosing: 95 to 97 % of group 0 in ADR-024's probe): that group's four slices' links are
  bandwidth the stopped workers cannot reach. The same named placements, over both groups. Seeing
  the second group at all takes a foreign function (D.8): `available_parallelism` answers 64.
- *SMT.* Siblings are taken only when k exceeds the cores placed, since a sibling adds at most 3 to
  12 % on a streaming read (D.1).

*Amendment 2026-11-13 (slice WS-R1P.4; the integrator's word):* the order is made around the
processor of the thread that makes the copy threads' pool, the session's start thread, which leads
the count-up's copies (`Topology::order_around`, `mt_platform::current_processor`: on Linux
`/proc/thread-self/stat` read as a file). The leader's core, both its SMT threads, is left out;
`compact` starts at the leader's slice and `spread` ends at it. A copy thread pinned to the
leader's processor or to its sibling shared one core with the unpinned leader, and Linux left the
leader there: in 2 of 120 starts the count-up found no break-even (the slice's notes). The leader
stays unpinned. **A residual**: the order is made once, so the leader of a later collection, which
is whichever worker leads it, may still run on a copy thread's core. One untimed look put it at
about 2 % of a 264 MiB collection at 16 threads; it is WS-P9.2's to read. Windows keeps the plain
order (its thread's processor would take `GetCurrentProcessorNumberEx`, which D.8 does not list),
and macOS names no processors. *(Ended for Windows 2026-11-13 by D98, the administrator: "Ok for
GetCurrentProcessorNumberEx on Windows." Since slice WS-R1P.6 `current_processor` reads the
leader's group and number there with `GetCurrentProcessorNumberEx` (D.8's table), and the order is
made around it as on Linux, the leader's core left out, the leader still unpinned; the residual of
a later collection's leader stands there too. macOS still names no processors.)*
*Amendment 2026-11-13 (the integrator's rulings on the review's n2 and n3):* where the build's
collections copy serially (Windows' reservation arm until WS-R1P.2, `PARALLEL_COPY` false) the
default placement is `none`: its one copy thread does the work between rounds alone. And no
processor appears twice in an order, whatever `/sys`'s lists say. *(Ended 2026-11-13 with the serial
arm: since WS-R1P.2 the arm counts up and places as every platform does; `PARALLEL_COPY` is gone.)*
*As built (slice WS-N5, 2026-11-19; ADR-024's section "Windows' processor groups for the workers",
item 4; a statement, no code changed):* **at the default workers no copy thread is woken.** A
collection offers k − 1 seats and wakes only the copy threads the stopped workers leave
(`SharedHeap::copy_threads_wanted`: k − 1 less the stopped workers), and the count-up's cap, min(the
cores, the processors `available_parallelism` answers) less one (D.4's amendment), is at most the
default workers, so its k − 1 seats never outnumber the default's stopped workers: at most 62 seats
against 62 stopped workers on the administrator's Windows machine, 62 against 126 on the
administrator's Linux machine, 14 against 14 on the release machine. So under the parallel executor
at its default the stopped workers copy alone, where the workers run: on Windows packed into one
processor group in N2.1's reading (ADR-024's notes of N2.1), four of the eight L3 slices — over
both groups, one to a core, in the readings of 2026-11-20 (ADR-024's section on the workers' groups,
item 9). **The premise above, a copy
thread in "the processor group the default 63 workers leave nearly idle", does not hold as built**:
the copy threads copy under the reference executor and in runs with fewer workers than the knee,
where at most a few workers run, and under `compact`, the count-up's default, a knee of 8 or 16 (46
of WS-P9.2's 48 counting starts) places every one of them in the leader's group, the other group
reached only by `spread` or a knee above 31. Spreading the workers over the groups (ADR-028 M row
3b; ADR-024's section) would carry the parallel executor's copies to both groups; by D123 only the
measuring build `worker-groups` does, and Windows' own placement put the default 63 over both groups
in the readings of 2026-11-20.

**D.4 The tune-in prelude: a count-up of cores at every start** (the administrator, 2026-11-11
23:47: "Tune-in should be a simple count-up of cores, eventually pinned to chiplets. This should not
take more than some ms and prelude is not critical.").

- *What it does.* At every start of `run`, `test`, `serve` and `verify --fixpoint`, before the image
  loads, the session copies a scratch heap of its own (two small semispaces apart from the
  program's, holding a synthetic graph built in Rust: trees of small objects of 2 to 8 slots and a
  few pages of 1 000 slots; the mix a judgement) with 1, 2, 4 and 8 threads, then more. On the
  release machine by four up to its cores less one (12, 15), the copy threads at the QoS of D.3;
  on the Threadripper machines 1, 2, 4 and 8 threads on the cores of one L3 slice, then one slice
  (eight cores) more at each step, 16, 24 and on to 64, every thread pinned to a core of its slice
  where D.8's functions allow (Linux; Windows over both processor groups when it can see them),
  SMT siblings never. It stops at the knee, after two steps in a row whose rate (live words copied
  per ms) gained less than 5 % each (a judgement), or at the cores available, and takes the last
  step that gained. A step creates its threads only when the count-up reaches it, and the threads
  of the count chosen stay as the copy threads (B.4).
  *Amendment 2026-11-13 (as built by slice WS-R1P.4; the review's m3):* the steps double from two
  threads, 2, 4, 8, … and the cap last (2, 4, 8, 15 on the release machine; 2, 4, 8, 16, 32, 63 on
  a 64-core Threadripper), on a copy beyond the cache (D95), and the first step whose rate passes
  the best so far by less than 5 % ends the count-up: D.4's "two steps in a row" read for steps
  that double. The cap is min(the cores, the processors `available_parallelism` answers) less one
  (the review's m2: that count honours a cgroup's processor quota).
  *Amendment 2026-11-13 (the integrator's ruling on the review's M1, not the administrator's
  decision):* the scratch heap's touched footprint, both semispaces at about twice the copy and its
  tails, may not exceed the session's own heap ceiling as the session computes it (`--heap-limit`,
  twice `--heap-fixed`, else a quarter of the memory or a cgroup's or Job Object's limit), and the
  knee's copy is at most 256 MiB, a judgement that also keeps a malformed cache report from a
  semispace past `SPACE_STRIDE`. A copy beyond the cache that does not fit under either bound is
  not made: the V₀ sweep runs alone if its own scratch fits, else nothing runs, and the knee is
  D.6's count (`#memory`). When the budget runs out before the knee's first step, the knee is
  D.6's count too, no longer two.
  *Amendment 2026-11-14 (the administrator's decision D105; slice WS-R1P.7): the mix gains salt.*
  The administrator: "Re 1: my understanding of the reading is that the scrap heap does not match
  "real heaps" to pick up 15 threads. This is, however, still an observation of this particular
  machine and should not be over-generalized and "a floor of 8" would likely be a bad idea on
  another Apple silicon model. My suggestion is to scatter in a significant number of very small
  objects as "salt" and have a look if that works for Linux and Windows as well." No floor or cap is
  set and the knee's rule is unchanged. The scratch graph's trees and pages stay as built and a
  share of its words, `count_up::SALT_PERMILLE` per mille, is salt: pointer objects of 0 to 3 slots
  (uniform, their slots `nil`), a tree's salt allocated in equal parts after each of its pages and
  leaves and hung in the free slots of its pages, so that it is live, reached from the trees and
  scattered in address order, every share building share 0's trees object for object. The share
  is decided on readings, not a priori (D102's principle): **0 as committed**, the graph as built,
  until the integrator sets an interim share from the release machine's readings and the
  administrator decides after slice WS-P9.2's on the Linux and Windows machines. A measuring build
  reads the share at run time (the feature `count-up-salt`, never shipped:
  `MANYTALK_COUNT_UP_SALT=<per mille>`, 0 to 700, for every plan `CountUpPlan::for_machine` makes),
  so that each machine reads the same shares without rebuilding; `CountUp::graph` reports the graph
  as built and its building time. The release machine's readings: `benches/RESULTS.md`, "The
  count-up's salt on the release machine"; the slice's notes at the end.
- *Its budget: a few milliseconds.* The count-up stops at 5 ms of wall time (a judgement within the
  administrator's "some ms") and takes the last step reached. What fits: the one-thread copy runs at
  about 0.31 to 0.40 ms per MB live on all three machines (ADR-025 S3), so a scratch heap of 4 MiB
  of live data copies in about 1.4 ms at one thread, and the steps after it in about as much again
  together while the copy scales (derived). Building the heap and one untimed copy that touches
  both semispaces take the rest (not measured; WS-P9.1 reads the whole). Creating threads costs, by
  ADR-025 S4, 132 µs for 15 on the release machine and 656 to 1 450 µs for 63 on the three
  machines, so a count-up to 64 on the Threadripper machines spends about a millisecond on threads
  alone. One run a step, no repetition. The break-even sweep below shares the budget.
  *Amendment 2026-11-12 (D95; slice WS-R1P.4):* the administrator, 06:03: "We can raise the budet
  for the tune-in to 10ms. No problem." The budget is 10 ms; and by the administrator's 06:00 (D95)
  V₀ is found first and the knee counted on a copy of max(V₀, a size beyond the largest cache) — the
  slice's notes. *Amendment 2026-11-13 (D96, D97; slice WS-R1P.4):* the administrator: "We should
  keep the tune-in in the start-up path." and "A tune-in of 100 ms would still be acceptable (anyway
  program intialization may still take much longer on the application side)." So the count-up stays
  in the start-up path, its budget is 100 ms, and on Linux its scratch heap's two semispaces are
  advised for huge pages (D.8's `madvise`; the slice's notes).
- *The break-even volume* (the administrator's 23:51). Before the count-up, a doubling sweep over
  the scratch heap's size, 64 KiB, 128 KiB and on to the count-up's 4 MiB, copies each size at one
  and at two threads and stops at the first size where two beat one by more than 10 % (a judgement):
  that size is V₀, the smallest copy volume whose coordination (the job published, a thread woken,
  the phases' ends) the second thread pays back. The sweep's copies add up to less than the
  count-up's own (each size half the next, most of them below the break-even), so both fit the
  5 ms. A sweep that reaches 4 MiB without a winner sets V₀ to 4 MiB and k to 1 beyond it until a
  later start finds otherwise.
- *The count per collection.* The leader chooses each collection's threads from the volume it
  expects to copy, the previous collection's live words L (an exact count; the image's at the first
  collection): k = 1 below V₀, and above it k = min(knee, ⌊L ÷ V₀⌋), so that every thread has at
  least a break-even's worth of copying (the rule a judgement). Seats follow k (B.3).
  *Amended 2026-12-22 (slice WS-S3c):* L leaves out the symbol table's array, headers and slots. No
  copy moves it as work to share since slice WS-S3b (ADR-038 H (d); a compaction may slide it, one
  move on one thread), and with 4 to 8 slots a Symbol it stood for more than a third of L in today's
  image, which asked for a third more threads than the copy has work for. The live words that the
  statistics, the heap rule and the copy chunks read hold it as before.
- *Where V₀ can lie on the release machine* (labelled: anchors, not a reading of V₀). WS-P8.5's
  rung 11 copied 12.4 MiB (the image) to about 23 MiB of live data, and its pause already fell 3.1
  to 3.2 times at 4 workers and 3.8 to 4.4 times at 8, about 1.5 to 3 MiB a thread; so the
  break-even for two threads lies well below 12 MiB there. The fixed costs per collection read
  there (`prep` up to 0.024 ms and `join` 0.021 to 0.065 ms at 8 and 15 threads on S and F) are
  worth some 100 to 300 KiB of one-thread copying at 0.33 ms per MB (derived), which puts V₀ of the
  order of a few hundred KiB to a few MiB; the sweep reads it.
- *What a scratch heap of a few MiB reads* (the trade-off, plainly). It sits in the caches. The
  Threadripper PRO 9985WX has eight L3 slices of 32 MB, 256 MB in all (ADR-025's table of the
  machines). The release machine's last-level cache size is not in the repository: `RESULTS.md`
  records only that its first level ends at 128 KiB, and its dependent-load chase reads 13.64 ns at
  16 MiB, 26.28 at 32 MiB and 52.98 at 64 MiB against 94.66 at 256 MiB (ADR-025 S3), caches
  reaching some tens of MiB by latency. A scratch heap beyond those caches would cost tens of ms at
  one thread (256 MB at 0.33 ms per MB, about 85 ms). So the count-up reads the copy's parallel
  efficiency on cached data and its fixed costs per collection (the job published, the threads
  woken, the phases' ends), not the memory's bandwidth. *A judgement on what that means for the
  knee*: on the Threadripper machines it may come later than a large heap's would (Linux's memory
  copies less at one thread a core than at eight, D.1, which a cached copy does not see), and
  earlier where the fixed costs weigh on a copy of a few hundred µs; on the release machine, whose
  copy did not look bandwidth-bound at 15 threads (D.2), the two knees may lie close. **The prelude
  is not critical**: its count need only be good enough, and the grid's readings set the bounds it
  counts within (D.6).
- *How the break-even answers the cache question.* Small copies, which sit in the caches in a real
  heap as on the scratch heap, are measured where they live: V₀ is read on copies of the size it
  governs, so the caches do not distort it, and a copy below it stays on one thread. The knee
  matters only for copies above V₀ × knee, most of them larger than the caches, where it is still
  a cached reading applied to uncached copies: **that remains a judgement**, which WS-P9.1's and
  WS-P9.2's grids check on rung 10's heaps (question 5).
- *Nothing is kept between starts*: no per-machine file, no key, no back-off and no busy check. A
  start on a busy machine may count up short, and the next start counts again.
  *Amendment 2026-11-14 (the administrator's decision D107; slice WS-R1P.7):* "3: it is ok that a
  busy machine results in a different tune-in as the machine can well also stay busy. So a CLI
  override would be a better idea to handle this." A busy start counts up as it finds the machine
  and nothing counts again during the run; the override is `--gc-threads <n>` (or
  `MANYTALK_GC_THREADS`), which skips the count-up, and the CLI help and `docs/understand/architecture.md`
  name it for a start on a busy machine. Determinism is
  untouched, checked against C.3 (a): the knee and V₀ may differ from start to start and the count
  from collection to collection, but every input of where collections fall is an exact count (the
  live words, the words carved, the logical threshold and TLAB size, out of memory in exact words
  under a limit), the survivors and the weak, ephemeron and symbol outcomes are the same at any
  count (C.2), and the count itself follows L, an exact count; only the layout and the tails
  differ, which nothing observable reads.
- *Overrides*: `--gc-threads N` (N copy threads, no count-up; N = 1 the serial setting) and
  `--gc-placement NAME` (`spread`, `compact`, `none`), and the environment's `MANYTALK_GC_THREADS`
  and `MANYTALK_GC_PLACEMENT`, the option first. Runtime options for `run`, `test`, `serve` and
  `verify --fixpoint`, before or after the command, as `--heap-limit` is, read by `manytalk`'s
  session alone: `HeapConfig::default()` and `cargo test` never count up, and the test harnesses
  that start `manytalk` set `MANYTALK_GC_THREADS` so that their many short runs pay none.
  `RuntimeDiagnostics collections` reports the count-up's steps, rates and choice.
- *How its result is checked without risking a real pause*: the count-up copies only its scratch
  heap; its choices are compared offline, once per kind of machine, with the grid of WS-P9.1 and
  WS-P9.2 (question 5); at run time, observation alone (D.5).

*Amended 2026-11-19 (the administrator's choice of the System reporter's collector knobs; slice
WS-E10.2; D120):* the count is no longer fixed for the session. `RuntimeDiagnostics copyThreads: N`
(the web tools' *Tunables* row, `system.set`) sets it while the session runs, with `--gc-threads
N`'s meaning: 1 to the processors the process may use less one (the start's count always taken),
V₀'s rule off. The world is stopped for the change, so it applies from the next collection on,
never inside one. The start's count again brings the start's V₀ back. It is refused under the
reference executor with a Level 0 form (question 2's scope as amended: every copy at one thread,
so that a seed repeats). The knee stays what the start found, reported by
`copyThreads`; `RuntimeDiagnostics heap` reports the count in force (the notes of slice WS-E10.2).

**D.5 Online: observation only.** The alternative, tuning from the first real collections (trying
k on real pauses and keeping the best), is refused by the administrator's 22:47: a trial on a real
collection can make that pause longer than the setting known to be good. It is also confounded,
since each real collection copies another heap. What stays online: every collection records the
threads that joined, its pause, its live words and its serial steps (cheap counters in `GcStats`,
nothing per allocation), and `RuntimeDiagnostics collections` reports them beside the count-up's
rate. It flags a mismatch when the observed time per live MiB exceeds the count-up's by more than
a factor, on at least 4 of the last 8 full collections over 64 MiB live (below that the serial
steps dominate, A.5). On a cached scratch heap that ratio is above 1 for every heap larger than the
caches, so the factor is set from WS-P9.1's readings of the counted samples, not guessed now.
**It changes nothing during the run**, and nothing persists to the next start: a fall back to
fewer threads would itself be a setting untried in the conditions that caused the mismatch.
Question 6 states the alternative the integrator's reading of the 22:47 word allows, a fall back
to the stopped workers alone, and that it can lengthen a pause, the risk the administrator named.
*Amendment 2026-11-12 (the integrator's ruling; slice WS-R1P.4):* built as ratios only — every
observed collection's slowdown in `GcStats`, `RuntimeDiagnostics copyThreads` and `gc-log` — and
no flag yet: the factor's place is `count_up::OBSERVER_FACTOR`, `None` until WS-P9.1 sets it from
its readings; the flag is then reported, and nothing changes during a run either way.
*Measuring build only, D108 (the administrator's decision of 2026-11-14; slice WS-R1P.9).* The
administrator: "Please try more threads on real collections as you suggest as a last check. Then we
leave it as it is and refer to  --gc-threads." For this check alone D.5's observation-only rule is
set aside, and only in the measuring build `count-up-knobs` under `MANYTALK_GC_PROBE=1`
(`count_up::GcProbe`); **the shipped build keeps D.5 as written**: it compiles none of the probe,
holds no such name, and its `__TEXT,__text` is byte for byte that of slice WS-R1P.8's shipped
build (ab285a65, whose code main 2017d6c9 keeps but for four lines of rustdoc).
The probe considers the collections the observer compares — full, 64 MiB live or more, under a
count-up that read a step —, so never a requested collection, an image's save, the count-up's own
copies, `--gc-threads`, the reference executor with a Level 0 form or D.6's fallback; and,
by the integrator's addition, never a collection whose from-space holds an open attempt's chunk
not discarded (read before the count is fixed: a superset of the collections that copy an open
attempt's objects, whose A.4 contention made G.2's single-attempt graph slower at 15 threads than
at eight), which is neither probe nor comparison and copies at the count in use. **Upward only**:
the first observed collection at the knee k is the comparison and arms the count-up's next step
(8 → 15 on the release machine), capped at its cap; the next full collection whose L is 64 MiB or
more copies at that step, and is kept where its live words copied per nanosecond of pause pass
the comparison's by at least `KNEE_GAIN` (5 %, the count-up's own rule) — its count is then the
count in use for every collection after it, requested ones too, its reading the next comparison,
and the step after it is tried the same way up to the cap —; otherwise the count goes back to k
and the probe stops for the session (a probe that cannot be compared, its copy under 64 MiB live
or fewer threads offered than its step, likewise). One collection of each, fixed before any
reading: rung 10's 512 MiB and 1 GiB heaps have exactly two observed full collections under the
reference executor. **The confound**: in a heap's growth the two differ in size (rung 10's 1 GiB
churn: 20.0 Mi words at eight against 123.0 Mi at 15), and size alone made eight threads 5.7 %
faster a word there (0.492 against 0.464 ns), more than `KNEE_GAIN`, so a keep in the growth may
be flattered; the readings set each keep beside the size-matched grid. V₀'s rule stays. **Its
cost**: one collection a session at the step's count when it loses; its copy threads beyond the
count in use are made after the comparison's round, never inside a pause (B.4), placed as the
pool places every copy thread, and stay parked when it loses. Reported by `GcStats` (`probes`,
`probes_kept`, `probe_in_use`, `last_probe`, `probes_passed`), `gc-log` and `RuntimeDiagnostics
copyThreads`' twelfth field; nothing persists. The readings: the slice's notes at the end and
`benches/RESULTS.md`; whether a probe ships is the administrator's. **It does not** (D109,
2026-11-14: "I follow your recommendation regading the probe question."): it stays in the measuring
build, and the release's documents refer to `--gc-threads` for large heaps.

**D.6 The bounds the grid sets.** The count-up counts between a floor and a cap per kind of machine,
which the grids of WS-P9.1 and WS-P9.2 set (question 5). Until they read: the floor 1, the cap the
cores available less one. The release machine's readings already show that 15 passes D92 on every
counted sample and 8 does not (the 1 GiB churn's 54.50 and 55.74 ms, WS-P8.5), so where WS-P9.1
finds the count-up stopping below 15 there, the release machine's floor becomes 15. Under the
reference executor 15 is the leader and 14 copy threads, which WS-P9.1 reads too (the prototype
read 15 workers, not 15 threads beside one worker). On the x86 machines no reading exists, and
WS-P9.2's grid sets their floor and cap (D.2 says more threads can be slower there): until it
reads, the record claims nothing for x86-64. When the count-up cannot run (one core available, or
its scratch heap refused), k = min(the processors the process may use − 1, 16), placed `spread`
where placement exists. *Amendment 2026-11-13 (the integrator's rulings on the review's M1 and
m1):* the same count where the copy beyond the cache does not fit its bounds (D.4's amendment) or
the budget runs out before the knee's first step, and for one core as written here (the build had
kept the knee 1 there); the count-up's result stays on that pool, so that
`RuntimeDiagnostics copyThreads` reports why.

**D.7 Recommendation.** The count-up at every start, within a few milliseconds and between the
grid's bounds; observation alone online; placed copy threads on Linux and Windows, QoS on macOS.
What it still needs: the x86-64 readings of WS-P9.2, where the copy is expected to meet the
bandwidth (D.2), told to the administrator a day ahead.

**D.8 The foreign functions it needs** (ADR-007: the runtime crates are `std` only, and a platform's
functions are reached through `mt-platform`'s safe wrappers, each added by the administrator's
decision; today that crate is empty off Windows, ADR-024 B.0). Every one below is optional: without
it the build runs, and the column says what is lost. Question 13 puts the list to the administrator.

| System | Function | For | Where | Without it (`std` only) |
|---|---|---|---|---|
| macOS | `pthread_set_qos_class_self_np` | copy threads on performance cores (D.3) | `mt-platform`, a new `macos` module | the system places the copy threads, efficiency cores possible |
| macOS | `sysctlbyname` (`hw.memsize`, `hw.perflevelN.physicalcpu`) | the default ceiling (E.8); the performance cores, which the count-up takes first (D.4) | `mt-platform`, `macos` | the same values from `/usr/sbin/sysctl -n` run as a process at each start (`std::process`; its cost a few ms, not measured); refused that too, a fixed 4 GiB ceiling and a count-up over `available_parallelism` with no core types |
| macOS | `madvise` | memory given back (E.3) | `mt-platform`, `macos` | the threshold shrinks, the pages stay |
| Linux | `sched_setaffinity` | placement (D.3) | `mt-platform`, a new `linux` module | placement `none` |
| Linux | `madvise` | memory given back (E.3); since D97 also huge pages over the count-up's scratch heap alone (`MADV_HUGEPAGE`) | `mt-platform`, `linux` | as on macOS; the scratch heap's pages stay small |
| Linux | none: `/sys`, `/proc/meminfo`, `/proc/self/status`, `/sys/fs/cgroup/memory.max` read as files | the cores and L3 slices the count-up adds by, memory, the processors allowed, a cgroup's limit | `manytalk` | nothing lost |
| Windows | `SetThreadGroupAffinity` | placement, both groups (ADR-024's row "a foreign function D52 did not list") | `mt-platform`, `windows` | placement `none`, one group |
| Windows | `GetLogicalProcessorInformationEx` | cores, L3 slices, groups: the count-up slice by slice | `mt-platform`, `windows` | a count-up by twos over `available_parallelism` (64), unpinned |
| Windows | `GetActiveProcessorCount` | both groups' processors | `mt-platform`, `windows` | one group's 64 |
| Windows | `GlobalMemoryStatusEx`, `QueryInformationJobObject` | the default ceiling; a Job Object's limit | `mt-platform`, `windows` | a fixed default ceiling; a job's limit unseen |
| Windows | `VirtualFree` with `MEM_DECOMMIT` (the function is linked already, for the release) | memory given back (E.3) | `mt-platform`'s `Reservation` | as on macOS |
| Windows | `GetCurrentProcessorNumberEx` (D98, 2026-11-13) | the processor of the thread that leads the count-up's copies, around which the copy threads' order is made (D.3's amendment) | `mt-platform`, `windows` | the plain order: copy thread 0 may be pinned to the leader's core |
| macOS | `mmap` (anonymous, private), `munmap` (D130, 2026-11-21) | the semispaces as fresh mappings, backed as touched and returned when the heap is dropped (E.9's reservation; slice WS-K30) | `mt-platform`, `mapping` (`Mapping`) | the allocator's zeroed allocation, as before D130: a freed block a page of which was touched is handed to the next heap and cleared whole (a second default heap 4.1 GiB resident) |
| Linux | `mmap` (anonymous, private), `munmap` (D130, 2026-11-21) | as on macOS | `mt-platform`, `mapping` (`Mapping`) | the allocator's zeroed allocation, which glibc maps afresh at this size: nothing lost |

*Amendment 2026-11-13 (D97; slice WS-R1P.4):* Linux's `madvise` advises `MADV_HUGEPAGE` over the
count-up's scratch heap alone, before anything touches it. It is the function this table approved,
with another advice, so nothing is added; ADR-007's note of 2026-11-13 says so. The copy threads'
order around the leader (D.3's amendment) reads `/proc/thread-self/stat` as a file, Linux's row of
files. And macOS's `hw.perflevel0.physicalcpu` is no longer read (the review's m3): nothing
counted the performance cores, and the QoS class places the copy threads on them first (D.3).
*Amendment 2026-11-13 (D98; slice WS-R1P.6):* the administrator: "Ok for GetCurrentProcessorNumberEx
on Windows." The function joins Windows' rows above (`kernel32`, declared by hand and linked with
`kind = "raw-dylib"` as the others are), wrapped by `current_processor`: it fills a
`PROCESSOR_NUMBER` (4 bytes, its size asserted in a test), whose number relative to the group is
the bit of the group's affinity mask that `GetLogicalProcessorInformationEx`'s records and
`SetThreadGroupAffinity` use. It cannot fail; without it the order is the plain one. Nothing else
is added, and the leader stays unpinned.
*Amendment 2026-11-21 (D130; slice WS-K30):* the administrator chose "Allow mmap/munmap
(Recommended)" when told that on macOS a heap made after another was dropped in the same process
had its semispaces cleared whole by the allocator. `mmap` (anonymous, private, readable and
writable) and `munmap` join macOS's and Linux's rows above (declared by hand from `libSystem` and
the C library, as the others are), behind `mt_platform::Mapping`: `n` fresh words, zero until
written, lent through one wide pointer of 16 bytes (A.1's offset bound: the box it replaces had
that size), returned with `munmap` when dropped. For the semispaces alone, and the loader's
from-space, a space too, which the image is decoded into and copied from once; the class table,
the side tables and the collector's scratch stay the allocator's. Unlike the rows before it, a
refusal is no fallback: a mapping the system refuses is a refused reservation (E.9, below), and
the fallback, the allocator's zeroed path, serves only the systems without the function, Windows
among them, where only the measuring build `zeroed-semispaces` takes the type and keeps its
meaning (ADR-025 V4). Nothing changes on Windows' reservation arm.

The fallible reservation of E.9 needs no foreign function (`std::alloc::alloc_zeroed`, in
`mt-heap`, which opts in to `unsafe` already) — until D130, which makes it a mapping on macOS and
Linux (the amendment above). ADR-007 and ADR-024 B.0 are amended with the functions the
administrator approves.

### E. The heap rule (item 5; D92)

**E.1 Inputs, per collection, none counted on the allocation path.** L: the live words the copy
copied, exactly. t: the copy's top (L and its tails). A: the words mutators carved since the last
collection (the from-space's top at this one's start less the last copy's t). P: the pause. M: the
mutators' wall time from the last collection's end to this one's start (what `busy` reads today
through `last_collection_end`). The cause: `full` (a full space) or `requested`
(`RuntimeDiagnostics collectGarbage`, the test runner's collection, the actor table's, GC stress).

**E.2 The rule.** From full collections the allocation rate r̂ = A ÷ M over the interval since the
last full collection, a requested collection inside it not cutting it; the mean of the last three
intervals. From every collection the pause per live word ĉ = P ÷ L, the median of the last three;
before three exist, the median of the collections so far (the count-up's rate, read on a cached
scratch heap, would understate it, D.4). The target share s* = 2.5 % (half of D92's
5 %, a margin for lag and estimate; a judgement, question 7). The budget that meets it: from
ĉL ÷ (ĉL + B ÷ r̂) = s*, B* = r̂ × ĉL × (1 − s*) ÷ s*. Then B = max(B*, floor), the floor
max(L, initial − L) (a threshold of at least twice the live words and at least the initial
threshold), and last B = min(B, bound − L), so the ceiling's bound (E.8) wins where the floor
passes it; once L itself reaches the bound, a request that does not fit after a collection is out
of memory, as today. **The floor is not today's space rule**: that rule doubles the whole threshold
once the top passes half of it (`threshold_after`), so it holds anywhere from two to four times the
live words (at 20 MiB live a 25 MiB threshold becomes 50; the floor gives 40); the floor is its
lower end.

*Amended 2026-11-18 (ADR-034 B.1, C.2; slice WS-RC2):* the bound is the threshold's bound in
force — half the ceiling under `--gc-compact never`; under `auto`, the default, the copying bound
(half the ceiling less the last copy's tails, a TLAB tail a worker and half the next copy's tails
as ADR-034 B.2's test counts them, an open label's chunk among them) while the heap copies, and C′
(the ceiling × 16 384 ÷ 16 744) from a switch to its return; C′ under
`always` —, and ĉ is read per method, the median of the last three of each, the rule taking the one
of the method the heap is in (the other's while that one has none); κ is both's. *Amended
2026-11-19 (the administrator's decision D116; ADR-034 B.3; slice WS-RC2d):* under `auto` the bound
is C′ from the start; the copying bound divides its pages and the method it is in (ADR-034 B.2).

**E.3 Shrinking and hysteresis.** A larger budget is taken at once. A smaller one only after four
full intervals in a row read below 1 % in pauses with no growth among them, and then by at most
half per collection, never below the floor. When a shrink lowers the threshold's high-water mark by
at least 25 % and 64 MiB, the pages of the idle semispace above the new bound and its tails are
given back after the round's release, by one copy thread, in slices of 2 MiB (`madvise` on macOS
and Linux; `VirtualFree` with `MEM_DECOMMIT` on Windows' reservation arm; D.8), and the active
one's after the next flip. All four numbers are judgements (question 7). **Never across a round**:
a page given back under a running copy would lose what the copy wrote into it, so a leader, once
it holds the lead and before it opens the round, cancels the give-back and waits for it to stop
at its slice's end (the workers still run meanwhile; no pause pays it). On Windows a decommit
breaks the `Reservation`'s lent slice's argument ("nothing is decommitted before the drop", the
`// SAFETY:` comment of `carved_words`; ADR-007's note of 2026-11-06): the decommit runs only above
the bump pointer of a space that was reset, after its committed mark is lowered by a release
store, while no view of it exists (the idle semispace between rounds); the comment and ADR-007's
note are amended (WS-R1P.3).

*Amended 2026-11-18 (ADR-034 B.2, B.4, C.5; slice WS-RC2):* while the heap compacts the give-back
after a shrink applies to both semispaces above the new threshold and its tails, inside the pause
that shrank it (mutators carve the active semispace between rounds, so the background give-back's
argument does not hold for it); the idle semispace holds no touched page while the heap compacts,
its pages given back inside every pause that leaves the bound at C′ (`auto`'s switch, a copy while
switched), and a requested compaction gives the idle one's back before it and the active one's above
the threshold after it, by the same argument: in the pause, the work between rounds cancelled and
joined, the words above the semispace's bump pointer.

*Amended 2026-11-18 (the administrator's decision D113; ADR-034 B.2, C.5; slice WS-RC2b):* a shrink
is not the only trigger while the heap compacts: while `auto` has switched it, every pause whose
threshold lies within the copying bound gives the same pages of both semispaces back, shrink or
none, so that ADR-034 B.2's test can pass and the heap return; E.3's numbers are unchanged and gate
only the shrink's give-back.

**E.4 Requested collections are kept out of the rate.** Their pauses count in D92's time in pauses
and in ĉ; their intervals do not cut r̂; they change B only through L (the floor and the ceiling).
`collectGarbage` in a loop (S's 128 such collections) cannot grow the heap, as today ("A requested
collection never grows it by time").

**E.5 The first collections.** After the load the threshold is today's, max(capacity, 2 × the
image): 25 MiB for the kernel image (ADR-031 G.5). The first full collection gives r̂ and ĉ. A
collection into to-space pages no copy had touched (F item 3) reads a larger ĉ; E.2's median of
three outvotes it once two later collections exist, and before that it errs on the side of a
smaller share and more memory; F item 3's pre-touch makes it rare.

**E.6 What it replaces.** (1) The space branch of `threshold_after` (twice the threshold when the
top passes half of it) becomes the floor, reading L instead of the top: the chunk tails can no
longer tip it (WS-P8.5's finding, A.4). (2) `busy` (the threshold doubled when mutators ran less
than eight pauses, up to the initial threshold times the workers) goes: the rule reads the pause
explicitly, so a shorter pause gives a smaller heap at the same share, instead of fewer doublings
by accident (WS-P8.5's second finding: F at 15 workers kept 50 MiB and collected 58 times where
main grew to 100 MiB and 41). (3) The cap `initial × workers` goes; the ceiling bounds. (4) The
trigger is placed as a budget above the copy's top, `threshold := t + B` (C.3).

**What it predicts on the counted samples (derived, labelled so; WS-P9.1 reads them).** B* passes
the floor (L) only when r̂ × ĉ × 39 > 1, so for programs allocating more than 1 ÷ (39ĉ) words a
second. With ĉ about 2.4 to 2.8 ns per live word at one thread (0.309 to 0.345 ms per MB, ADR-025
S3; S's 3.85 ms for 1.64 million words) and 0.27 to 0.58 ns at 15 threads (rung 10's 38.40 ms for
143.3 million words; the image's 0.95 ms for 1.64 million), that is above about 9 to 11 million
words a second at one thread and 44 to 95 million at 15.

- *Rung 11.* Its programs allocate 2.7 to 8.5 million words a second at the reference executor and
  up to 14.2 million at 15 workers (F; T3 10.2; WS-P8.0d's census), and 0.072 to 0.21 words a step
  (S 0.072, F 0.084, T3 0.21), so r̂ × κ × 39 is 0.31 to 0.89 under E.7's counts: **the floor
  governs at every setting and executor**. The rule still moves its thresholds, since the floor is
  not today's rule (E.2): F at 15 workers gets about twice its survivors (at most 22.5 MiB at 15
  workers and 22.8 at the reference executor, WS-P8.0d's grid A11) where
  today's rule gave 100 MiB and the prototype's 50, so more collections of about 1.4 ms; at the
  prototype's rate of pauses that stays well under s*, and WS-P9.1 reads it.
- *Rung 10.* It allocates 148 words an iteration (its 1 024-byte buffer, 130 words with the header,
  and a 16-slot Array, 18; WS-P8.0e's sample) in 71 steps, 296 million words in 2 000 000
  iterations over 3.0 to 3.2 s of mutator time at 15 workers (WS-P8.5): about 94 million words a
  second, 2.08 words a step.

| Heap (live words) | Parallel executor, 15 threads (ĉ from WS-P8.5's mean pauses) | Reference executor, E.7's counts |
|---|---|---|
| 128 MiB (19.4 M) | ĉ 0.345 ns, B ≈ 1.27 L: about 12 loop collections of about 6.7 ms, 2.5 % | B ≈ 8.9 L: one loop collection |
| 512 MiB (72.5 M) | ĉ 0.311 ns, B ≈ 1.14 L: about 4 of about 22.5 ms, 2.5 % | B ≈ 8.9 L, 645 M words, more than the loop's 296 M: no loop collection |
| 1 GiB (143.3 M) | ĉ 0.268 ns, B* ≈ 0.98 L, so the floor, B = L: about 2 of about 38.4 ms, about 2.4 % (the prototype's reading at 2 GiB) | no loop collection; the threshold about 10 L, 10.7 GiB, inside the 16 GiB bound |

So under the parallel executor the rule meets the share at s* where the copy meets the pause; it
cannot shorten a pause (at 8 threads the 1 GiB heap's 54.5 ms stays 54.5 ms). Under the reference
executor the 512 MiB and 1 GiB samples have no loop collection: they pass the share by the run's
length, and their pause number is read, by G.1's definition, from the collection each requests
after its loop, which at the default 15 threads should read as the prototype's loop collections
did at 15 workers, 22.8 to 24.6 ms and 38.8 to 41.6 ms (WS-P8.5; a prediction, not a reading).
Question 14 asks the administrator to confirm that a pass by the run's length does not count for the
pause number. Where B* passes the floor is allocation-heavy code on a small live heap,
which today's rule serves worst: rung 1's loop at the reference executor collects with 12.5 MiB
free after the load (ADR-031 G.5) and spends 26.8 % of elapsed in pauses at 1 024 B × 2 000 000,
70.5 % at 65 536 B × 200 000 and 75.3 % at 1 MiB × 20 000 (`RESULTS.md`, rung 1's grid A; not
counted, D92).

**E.7 Under the reference executor: counts for time** (C.5). M becomes the interpreter steps run
since the last collection, which the executor adds to a counter at each quantum's end (one addition
per quantum, not per step); P becomes L × κ, κ = 0.11 steps per copied word, a constant of the
build derived from two release-machine readings (about 2.5 ns per word copied at one thread, 0.33 ms
per MB; about 23 ns a plain step, WS-P7.4's samples as the engine plan quotes them). The rule is
then E.2 in those units: collections fall where the program and the seed put them, at any
copy-thread count, and on any machine whose ceiling the run does not reach (the ceiling follows
physical memory). κ is a constant: it is the release machine's and follows neither another
machine's costs nor the different costs of different steps. It is one thread's, so a reference heap
is larger than the parallel executor's for the same program, on the safe side of the share (rung
10: about ten times its live words, the table above). The alternative is the floor and the ceiling
alone, with no time at all (question 8).

**E.8 The ceiling and `--heap-limit`.**

- *The default ceiling* is a quarter of physical memory (D92), counted as **the heap's memory, both
  semispaces**, in what the system holds for them: touched pages on macOS and Linux, committed
  memory on Windows. A semispace's pages stay touched, or committed, after a copy (`Space::reset`
  keeps them), so a heap holds about twice its highest threshold, and the threshold's bound is half
  the ceiling: 16 GiB on the release machine (128 GiB). Physical memory is read from `hw.memsize`,
  `/proc/meminfo` (a cgroup's `memory.max` if lower) and `GlobalMemoryStatusEx`'s physical total (a
  Job Object's limit if lower), through D.8's functions; where none answers, the ceiling is a fixed
  4 GiB (a quarter of 16 GiB; a judgement). The alternative counts the threshold alone, today's
  unit: a 32 GiB threshold and up to about 64 GiB held on the release machine (question 9).
- *`--heap-limit SIZE` becomes the ceiling*, in the same unit, any size the address space allows
  (E.9), above or below the quarter. The rule adapts below it; at it, a request that does not fit
  after a collection is `OutOfMemory` with J.2's two cases unchanged (`ResourceExhausted` under a
  lease, the fatal error in plain code); a limit below the image stays a usage error. *Amended
  2026-12-17 (the administrator's decision of 2026-12-17, D199; slice WS-K96):* J.2's cases are
  three: in plain code the fatal error ends the main process as before, and any other process,
  reported, whose creator meets `ResourceExhausted` where it observes it (ADR-011 C.3). The unit
  changes what today's lines mean: `docs/learn/getting-started.md`'s `--heap-limit 64M` and the tests of
  `crates/manytalk/tests/heap_limit.rs` at `32M` (under the new unit a 16 MiB bound, below the
  25 MiB the load's threshold takes) move to `--heap-fixed` or to twice their size (WS-R1P.3).
- *The study's fixed hold survives as `--heap-fixed SIZE`*: today's `--heap-limit` (the rule
  inert, allocation bounded at SIZE, the reservation twice SIZE), with one change: the threshold
  is held as a budget above the copy's top, SIZE less the live words, and out of memory falls when
  the live words and the words carved since reach SIZE (C.3). WS-P8.5's held cells read 21
  collections against main's 20 because today's hold is an absolute index the tails move; counted
  this way its collections fall at the same words at any thread count, and C.3's test covers it.
  For the benches' held cells and runs whose collection points must not depend on the rule. Both
  options together are a usage error. The study's records read `--heap-limit X` as
  `--heap-fixed X` (a note in `RESULTS.md`'s commands; `gc_costs` renamed by WS-R1P.3).
- *Windows' `--zeroed-semispaces`* commits both semispaces whole when the heap is made (ADR-027
  B.2, `HeapConfig::zeroed_semispaces`), so a reservation that follows the ceiling would commit
  twice the ceiling at once. Under that option the reservation stays today's 2 GiB per semispace,
  which by E.9's form (the reservation equals the ceiling) allows a ceiling of 2 GiB, a threshold
  of at most 1 GiB; a `--heap-limit` above 2G with it is a usage error. The option still commits
  its 4 GiB at the heap's creation, whatever the ceiling: ADR-027 B.2's price, unchanged.
  *Amended 2026-11-20 (ADR-034 C.6; the administrator's decision D125; slice WS-RC4):* each
  semispace is half the ceiling under the option, so that it commits the ceiling, 2 GiB at most.

*Amended 2026-11-18 (ADR-034 B.1, B.2, C.1, C.3; slice WS-RC2):* the ceiling keeps its unit and
counts the compaction's side tables' touched pages in it. Under `--gc-compact never` the bound stays
half the ceiling and a ceiling below twice the image is refused; under `auto`, the default, a
collection's copy runs only where it fits under the ceiling in touched pages (ADR-034 B.2's test),
the threshold's bound is the copying bound while the heap copies and C′, about 0.978 of the
ceiling, while it compacts, so that `--heap-limit` holds a live set up to about 0.98 of itself, and
a ceiling is refused only below the image and its side tables (about 1.02 times the image), a
ceiling below twice the image loading already switched; `--heap-fixed` copies under `auto` and,
under `always`, compacts at the same collection points, holding about 1.02 times SIZE instead of
twice it, its reservation still twice SIZE. *Amended 2026-11-18 (slice WS-RC2; the review's re-check
of ADR-034's build):* "a request that does not fit after a collection" is the request of the worker
that led that collection, and it is carved inside that round, after the collection and before the
other workers are released (`reserve_after_collecting`), so that their TLAB refills cannot take
the room first; out of memory falls where C.3 counts it, the bound less the live words, whatever
the workers do once released. Before, the request was carved after the release and could be out
of memory, `ResourceExhausted` under a lease, though it fitted: a bug, fixed under every setting.
*Amended 2026-11-19 (the administrator's decision D116; ADR-034 B.2, B.3; slice WS-RC2d):* under
`auto` the threshold's bound is C′ from the start, so a live set past about a quarter of the
ceiling compacts at E.2's floor of twice its words where it copied with a squeezed budget, and a
ceiling below about four times the image loads already switched (its threshold past the copying
bound).
*Amended 2026-11-20 (ADR-034 C.6; the administrator's decisions D124 and D125; slice WS-RC4):* on
Windows' reservation arm the unit's "committed memory" is held, not the touched pages alone: the
copy's commit ahead, a copy chunk for every attempt label, and the carves' 16 MiB steps had
committed pages the marks never counted, twice the ceiling under `never` with a thousand
attempts open. A pause whose charge passes the ceiling gives the excess back, and a copy commits
ahead within the room left (ADR-034 C.6, ADR-024 B.6 as amended).

**E.9 The address space** (a load-bearing layout constant; the amendments below).

- *`SPACE_STRIDE`*, the distance between the two semispaces' virtual bases, rises from 2³⁶ (64 GiB,
  which keeps `--heap-limit` below 32 GiB) to **2⁴² (4 TiB)**: a ceiling up to about 4 TiB, past
  any machine in sight (the administrator's Linux machine has 896 GB). References stay virtual,
  `base + 8 × index` (ADR-006 hook 10); an oop carries 61 bits of address (`Header0::forwarding`),
  so 2⁴⁴ + 2 × 2⁴² is far inside. `SharedHeap::locate` writes the stride's shift as a literal `>>
  36`; the build derives it from the constant (`SPACE_STRIDE.trailing_zeros()`), which changes no
  instruction. The stride costs no memory: it numbers oops, it reserves nothing.
- *The reservation follows the ceiling.* Today every heap reserves 2 GiB per semispace
  (`HeapConfig::default`'s `max_words` of 2²⁸ words). The session's heap reserves twice the
  threshold's bound per semispace (K15's form, room for the copy's tails), so the reservation equals
  the ceiling: 32 GiB per semispace on the release machine by default. The library's default stays
  2 GiB, since a `cargo test` binary holds many heaps (ADR-011 A.2 step 1's note).
- *On Linux and macOS* a semispace is a zeroed allocation, backed as it is touched. A mapping
  larger than memory and swap may be refused under Linux's default overcommit heuristic, and
  strict overcommit may refuse even the default (general knowledge, labelled). `vec![0; n]`
  (`zeroed_words`) aborts the process on a refusal, so the build reserves through
  `std::alloc::alloc_zeroed`, which answers null instead (no foreign function; `mt-heap` opts in to
  `unsafe` already): a refused `--heap-limit` is a usage error naming the refusal, and a refused
  default is halved until the system grants it, down to today's 2 GiB, the ceiling lowered with it
  and said once (to be verified by WS-R1P.3).
- *On Windows* (ADR-024 B.6, ADR-027 B.1 (ii)) the reservation reserves address space for the larger
  `max_words` and commits nothing; the 16 MiB commit steps ahead of the carves stay, and
  `commit_for_copy`'s bound (`copy_bound`: today the from-space's top and a copy chunk per label)
  counts the committed tails once for each copying thread and a label's tails once (A.4). The
  commit charge is what the ceiling counts there, a quarter of physical memory (the administrator's
  machine has 255.3 GiB, equal to its commit limit). Giving pages back adds a decommit to
  `mt-platform`'s `Reservation` (E.3; D.8).
- *The image format is untouched* (format 1, bytecode 2): an image stores its saved base and words
  and is relocated at load (`Heap::load_configured`), whose check `used × 8 ≥ SPACE_STRIDE` only
  relaxes. No object's layout changes, so the runtime layout version stays 10.
- *The placement feature* (ADR-025's amendment) puts its second semispace a stride above the first
  (`space/placement.rs`); the larger constant flows through unchanged.

**E.10 The idle trigger** *(added 2026-12-15 by the administrator's decision D189; slice WS-K92,
round GC0's M1; the notes of slice WS-K92 below)*. E.2 places every collection where allocation
crosses the budget, so in an interactive image the words one request leaves make a later request
meet the stop: at the default heap 35 in 1 000 of the administrator's MCP requests, at 1 GiB a
stop of 41 to 80 ms (ADR-031's notes of slice WS-GC1). Beside the rule, one collection of the
global heap when the image has been quiet for a while:

- *Quiet*: no worker stepping a process — a worker is busy from a scheduling decision that found
  work to the next that found none, so an idle worker's wake, the parallel executor's 2 ms slice,
  is no work —, no runnable process and no request in progress, for T (0.5 s); then, read once
  the gap is due, no pending actor turn (a message queued, or a sender waiting for room, behind a
  turn). A request in progress is the host's count: `manytalk mcp`'s and `serve --project
  --mcp`'s supervising process tells its child how many of the client's requests the image owes
  an answer, a request waiting for nothing the scheduler sees (an approval in the client's
  dialog) included.
- *Worthwhile*: the words allocated since the last collection — exactly, the TLABs' published
  tops, not E.1's chunk-granular A, of which a worker's first allocation after a collection carves
  a whole TLAB — reach half of B, or a tenth of L where the predicted pause is 10 ms or more (the
  administrator's ruling of 2026-12-15 on three rules simulated over TESSERA's sequence with M0:
  "half" alone, WS-GC1's M1A; "half or grown 10 %", the brief's; and this one. At the default heap
  a stop is 0.4 to 0.8 ms, and the growth test bought 0.5 fewer stops inside a thousand requests
  for nine times the collections; at 1 GiB it removed a third of them for about 1 s of CPU an
  hour. The figures are in the notes of slice WS-K92).
- *Fits*: the predicted pause, L times the median pause per copied word of the last three idle
  collections, is at most 100 ms. An idle copy is the fastest kind (a copy inside a request is
  slower per word, 0.6 to 0.9 ns against 0.31 to 0.35 ns at 1 GiB, WS-GC1), so the in-request
  copies' rate would keep a large heap unfit for good before its first idle collection, at 110 to
  290 million live words every decision. Before the first, an idle-copy default stands in: 2.64 ns
  a word at one thread (E.6's one-thread copy) over the threads the collection would copy with,
  0.33 ns at eight, round GC0's idle copies at 1 GiB (the review's S3). And the fastest of the last
  three collections of any cause the trigger saw at its decisions takes the idle rates' place where
  it is less: idle rates read under a load that has passed would otherwise predict past the bound
  for ever, no idle collection running to correct them (slice WS-K92's first replays, beside two
  checks, read 85 ns a word at the default heap and planned two copy threads at 1 GiB). On a
  machine whose copy is slower than the default the first idle collection may pass the bound
  once; it then measures the rate.
- *Once a gap*: a gap, from the image turning quiet to its turning busy again, is decided once by
  one worker — a collection, or none because it is not worthwhile, does not fit, or a turn is
  pending. The collection leaves nothing allocated, so the next needs the image busy and
  allocating again. A timer due within the predicted pause puts the decision off within the gap.
- *The memory backstop*: after 180 s quiet, where the idle semispace holds 64 MiB or more of
  touched pages (E.3's give-back's least amount) and the setting is not ADR-034's `never`, one
  requested compaction (ADR-034 B.4), which gives those pages back. Its quiet runs on its own
  clock, from the start of the last gap that followed work that allocated words or a request in
  progress (the review's S1): a wake that allocates nothing — a periodic timer's, the endpoint's
  backstop wake of WS-K89, a workspace's — ends a gap but not the backstop's quiet. It is decided
  once a clock. It has no fits bound: after minutes of quiet a request that meets it is rare, and
  it waits the stop's length. Its price is B.4's: the next copy touches those pages first, inside
  its own stop.
- *Where it runs*: the executor's idle path, under both executors, asks the scheduler
  (`mt_sched::quiet`); the worker that claims the gap leads an ordinary stop of A.3 with its
  interpreter's roots, no process in hand, as the deadlock report's quiescence does. To the rule
  the collection is a requested one (E.4): kept out of r̂, its pause in ĉ and in D92's share, B
  moved only through L. A process that becomes runnable during the stop waits as at any stop; the
  trigger reads inside the round whether a wake was queued, a sleep's deadline passed or a worker
  took a process after its last look (the gap moved), and counts those waits. Its counts —
  collections, waits, the backstop's, the gaps not worthwhile, unfit or with a turn pending, the
  decisions put off, the last and the longest idle collection's predicted pause and pause — are
  `RuntimeDiagnostics idleTrigger`'s (primitive `idleTriggerStats`; the review's S2), and the
  measuring build `gc-log` records each idle collection under the cause `idle` with
  `idle_predicted_ns` and `idle_waited`. A worker that finds another's round came first while it
  waited to lead gives the decision up rather than stop the image again at once.
- *The surface*: `--gc-idle off|on|SETTING`, SETTING
  `<T ms>:<quarter|half|grown10[@ms][+…]>:<fits ms>[:once][:<backstop s>]`, `MANYTALK_GC_IDLE` in
  its absence (WS-GC1's prototype knob's form), `on` being
  `500:half+grown10@10:100:180`; on by default under `serve` and `mcp`, off under `run`, `test` and
  `verify --fixpoint`, whose collection points stay where allocation and E.7's counts put them.
- *Its cost*: nothing on the allocation path; with the trigger on one relaxed load per scheduling
  decision and a few loads per idle slice; at a gap's decision the ledger's scan of its actors,
  the chunk table's sum and the rule's lock. Off, nothing. An image that wakes on its own — a
  poll — is never quiet for T, and the trigger then does nothing: M1 has its effect with M0, the
  endpoint that waits without polling (WS-K89), and not without it.
- *What a program sees*: when a collection happens, which §29 leaves to the implementation — a
  weak reference cleared, a Symbol dropped, `RuntimeDiagnostics collections` counting one more —,
  only under the two commands that turn it on, or where it is asked for.

**E.11 Low space: the almost-out-of-memory signal** *(proposed 2026-12-17 by slice WS-K97, a design
round after WS-K95's bounded look; **accepted by the administrator's decision D200 (2026-12-17)**,
its questions as recommended and every registered MCP client and browser tab told, E.11.9 and
E.11.10; built by slices WS-LS0, WS-LS1, WS-LS2 and WS-LS4 on 2026-12-18, WS-LS3 not built, their
notes at E.11.11; spec §27.6, §29.1, §31; ADR-011 A.1, ADR-018 C.6, ADR-034 B.2, ADR-037
A.3 and E.3; this section's number is not the slice WS-E11, whose amendment of the same day, at the
end of this record, counts E's collections by trigger and which E.11 reads)*. The heap has one
memory signal today, the out of memory of a request that does not fit after a collection (E.8):
`ResourceExhausted` under a lease (ADR-018 C.6), otherwise a fatal error of the process, which the
administrator's decision of 2026-12-17, about 11:12 (D199) turns, for a process other than the main
one, into a catchable exhaustion where the process was created ("not in the task, but merely where
it was created. So 'Task 0' would end the program fatally in any case"). Before that point nothing
tells anyone: WS-K95 found a program whose live set nearly filled `--heap-fixed 24M` collecting back
to back, each collection freeing about 0.6 % of the heap's room in about 2 ms, 98 % of the time in
collections at one worker, a run of a second taking minutes or never ending, and under `--heap-limit
24M` every collection compacting (16 104 compactions). On WS-K95's option "declare out-of-memory
once collections free almost nothing several times in a row" the administrator said, 2026-12-17
about 11:14: "this is a good idea. But maybe not actually out-of-memory, but something like
almost-out-of-memory", and about 11:15: "We may even have a less strict trigger for
almost-out-of-memory". So: a signal, not an error; an early, looser trigger; the strict one
("collections free almost nothing") its second level.

**E.11.1 The readings, none on the allocation path.** At the end of every collection of the global
heap, inside the leader's round where E's rule reads (`SharedHeap::rule_after`, both methods): L,
the live words the collection left (the semispace's, the frozen region apart); the **bound**, the
most words the threshold may reach, as E.2 caps B with it, the frozen region's words R counted once
(the amendment of slice WS-FC1) — under a ceiling (C − R)/2 under `never`
(`HeapConfig::bound_words`) or C′ of C − R under `auto` and `always` (`compacting_bound_words`,
D116), under `--heap-fixed` SIZE − R; the **room**, bound − L, the words the next collection can
free at most; the occupancy x = L ÷ bound; and the cause's class: *allocation-driven* — a full
space, and under `--low-latency` the stop a full space 3 asks when it was needed (finding F1 below)
— or *requested* (the program's `collectGarbage`, the test runner's, the actor table's, the idle
trigger's, GC stress, a save, the count-up's scratch heap, a requested compaction, the code
garbage's). A fixed heap takes no rule step (`gc-log` writes no `gc-rule:` line for it) but has
every reading. A heap with neither a ceiling nor a fixed size — the library's default, every `cargo
test` heap — has no bound and no signal. Local collections (ADR-037 D) are not read: they free a
domain's own words, and every global stop takes space 3 (E.3 (a)), so L after a stop counts the
local survivors. The pause and the mutators' time since the last collection (E.1's P and M; E.7's
counts under the reference executor) are read for the report, never for a decision (E.11.3). *Copy
and compaction* read alike, L the method's own; under a ceiling and `auto` a heap compacts once E's
floor, twice L with the frozen region's words, passes the copying bound (D116) — in the counts from
x of 0.1 to 0.16 at 40M to 64M —, so every heap in low space under a ceiling compacts, its pause per
word 1.6 to 2.9 times the copy's (ADR-034's notes of WS-P10.1): the same x costs more time there,
which the report shows and no level reads. *The default growth* is a ceiling like any other, a
quarter of physical memory: the same readings, reached by a leak or a working set that outgrows the
machine.

**E.11.2 The early level, low space ("almost out of memory").** The heap enters **low space** at a
collection of any cause that leaves x ≥ 3/4, a quarter of the bound or less free, and leaves it at a
collection that leaves x ≤ 0.6, 40 % free. Entering is one signal (E.11.4); the gap between the two
levels is the hysteresis, so a heap that hovers about 3/4 is one episode.

- *Why occupancy and not time.* Squeak, Pharo, VisualWorks and the JVM read free space too, but at
  the edge: Squeak's `lowSpaceThreshold` is an absolute reserve of about 400 KB (a 4 MB reserve
  caused trouble, the squeak-dev list, March 2013), VisualWorks' hard low-space limit at most 250
  000 bytes, and Java's memory pools notify when the usage left after a collection passes a
  threshold the program sets (general knowledge). Their signal lies nearer E.11.3's critical than
  this level; **3/4 rests on the counts alone** (below). Occupancy reads words alone, so under the
  reference executor an episode begins at the same collection of every run of a seed (E.7) and a
  loaded machine does not move it: on the second build machine where the counts below were taken (32
  cores, load averages of 28 to 84 from other work), comfortable runs read 50 to 70 % of their time
  in pauses, so no share of time could tell them from a thrash there. And the three forms the
  integrator named for a looser trigger — the room after a full collection below a share, the live
  words approaching the bound, collections coming faster with less freed each — are one reading: the
  room after a collection is what the next collection can free and the inverse of the collections
  per word allocated; a trend over several collections adds a delay and noise and names nothing
  more.
- *Why 3/4.* Past x = 1/2 the ceiling squeezes E.2's floor (B < L), so collections come more often
  than the rule wants; at 3/4, B is L/3, three times the floor's frequency. In the counts (E.11.6)
  every ordinary run stays at or below x = 0.22. The reproducer's time against a roomy heap (48M)
  rises with x: 2 to 5 times at 0.69 to 0.72 (a loaded machine's spread), 4 to 6 times at 0.85, 18
  to 24 times at 0.96, without end at 1.0; 3/4 lies where the rise turns steep, with a quarter of
  the bound left to act in, and a leak passes it 8 to 18 % into its run (earlier under
  `--low-latency`), long before its out of memory. ADR-034 E.1 (d)'s tight grid at 1.25 times a
  sample's peak live words, a supported setting (rung 11's share 2 to 5 % there), lies at about 0.82
  and is signalled, as is a one-off burst past 3/4: so the low level's words state a fact and advise
  nothing (E.11.4); at 1.5 and 1.9 times (about 0.69 and 0.54, derived) nothing is signalled.

**E.11.3 The strict level, critical ("collections free almost nothing").** While in low space, the
heap becomes **critical** after **5 allocation-driven collections in a row each leaving less than
2 % of the bound free**, and returns to low space at a collection that leaves 5 % or more (to normal
by E.11.2). Requested collections neither count nor break the row: a program's `collectGarbage` in a
loop never makes a heap critical, as E.4 keeps it out of the rate. Entering is one signal. The
level reads words alone, for E.11.2's reasons; the share of time in pauses over the row's intervals
(E.7's counts under the reference executor) is reported with it and decides nothing. The numbers
are Java's GC overhead limit's free share (`GCHeapFreeLimit`, 2 %; its five collections in a row,
general knowledge) without its time share (`GCTimeLimit`, 98 %), and the counts place them: the
runs that finish at 3 to 5 % free never have one collection under 3 %; those that never finish have
thousands in a row under 2 %, and every leak's last stretch 45 to 1 014 (3 744 under
`--low-latency`). Critical states that the heap is at its bound, not that the program thrashes: a
slow allocator that sits at 98 % is critical with little time in collections, which the report's
share shows.

**E.11.4 The signal, standard Smalltalk first (D6).**

*What Smalltalk systems do.* Squeak (and Pharo, from it) installs a low-space watcher: a process
that waits on a semaphore the virtual machine signals when free memory falls below
`lowSpaceThreshold`, an absolute reserve kept so that the watcher and a debugger can still run, then
sends `freeSomeSpace` to the registered "memory hogs" and, if that frees nothing, interrupts the
process that was running with a "Space is low" notifier (`SmalltalkImage >> lowSpaceWatcher`, in
its trunk of 2023; a later trunk moves it into a class `LowSpaceWatcher` with `registerCleaner:`,
whose comment notes that swapping can degrade a system long before the semaphore is signalled — the
gap E.11.3 fills here). The process interrupted is the one preempted at the signal, often not the
one that ran away (Andreas Raab on the squeak-dev list, April 2005). VisualWorks' `MemoryPolicy`, an
object a program may replace, runs a low-space process that collects, compacts or grows below its
hard low-space limit (the lesser of `maxHardLowSpaceLimit`, 250 000 bytes, and a quarter of free
space, `lowSpacePercent`, as an ESUG talk on its defaults gives them), up to `memoryUpperBound`, and
notifies the user when none of that helps. Both signal a watcher, never the allocating code; neither
turns low space into an error. Go's soft memory limit caps the collector at half the CPU rather
than failing; Java's Parallel collector fails with "GC overhead limit exceeded", and G1 does since
JDK-8212084 (resolved in 2025, https://bugs.openjdk.org/browse/JDK-8212084; E.11.5). The squeak-dev
threads are https://lists.squeakfoundation.org/pipermail/squeak-dev/2013-March/169788.html and
https://lists.squeakfoundation.org/pipermail/squeak-dev/2005-April/090156.html; the rest is
recalled from the systems' sources and documentation, general knowledge where not quoted.

*The ManyTalk form.* Three parts, no syntax (D6: class-side messages and a wait, Squeak's shape):

1. **The reporter, always.** At each entry into low space and into critical, one line on standard
   error under `run`, `test`, `serve` and `mcp`, written after the round's release, never inside the
   stop, at most one a minute per level (the counts carry the rest). The low level's line states a
   fact, since a supported tight ceiling or a one-off burst meets it (E.11.2): `manytalk: low space:
   82 % of the heap's bound live after a collection (37.0 of 45.1 MiB, --heap-limit 64M; ADR-032
   E.11)`. The critical line states the row and the time share it read, and advises: `manytalk:
   critical: 5 collections in a row left under 2 % of the heap's bound free (0.6 %; 98 % of the time
   since in collections); give the program more memory or let it free some`. `RuntimeDiagnostics
   lowSpace` (a primitive of the *diagnostics* category, `corpus/PRIMITIVES.md`) answers a read-only
   record `{ state. signals. episodes. criticals. liveWords. boundWords. roomWords. lowestRoomWords.
   inRow. sinceMillis. waiting. changes }` — `#normal`, `#low` or `#critical`, the signals (entries)
   and episodes so far, the last collection's words, the least room since the episode began, the
   critical row's length, the episode's age in wall-clock milliseconds (a diagnostic, no decision
   reads it, and it differs between runs of a seed) and the processes waiting (part 2). `gc-log`
   marks the collection that enters or leaves a level (`low_space=enter|leave|critical`); the System
   view's "The heap now" shows the state, the episodes and the least room, and `test`'s results file
   names the episodes of its run.
2. **The watcher, by choice** (Squeak's low-space watcher, in the form of slice WS-K89's
   `awaitEventAfter:`, `corpus/PRIMITIVES.md`'s `processAwaitEvent`). `RuntimeDiagnostics
   awaitLowSpaceAfter: aCount` answers the heap's signal count, a SmallInteger, at once when it is
   not `aCount`; otherwise it parks the calling process (wait kind `#lowSpace`) with no GC point
   between the comparison and the park. The send is re-executed when the process is woken: it
   compares again and parks again when the count has not moved, so a delayed or spurious wake — one
   that finds a waiter that already saw the new count — costs a comparison, and a signal between a
   watcher's last answer and its next send is never lost, since the count it passes is the one it
   last saw. *Who wakes it*: the executor, comparing the heap's signal count (one relaxed load) with
   the one it last acted on at its scheduling points and waking the `#lowSpace` waiters when it
   moved — so a signal from any collection, whoever led it (an idle worker's E.10 collection, an
   image's save, the test runner's), wakes them after its round, never inside a stop, and under the
   reference executor at the same step of every run of a seed. Any process may watch: a `Task`
   forked for it, an actor's helper, the main process between its work items. What it may do: free
   what it owns or ask an owner to (in ManyTalk a cache lives in its owner's domain, so a watcher
   sends the owning actor a message or sets a shared storage's flag — Squeak's `freeSomeSpace`, with
   ownership), stop accepting work (a server's admission may read `lowSpace`'s state per request
   instead), request a compacting collection, save; then read `lowSpace` for the details. A process
   that waits for low space waits for allocation alone: with every process parked the executor
   reports the deadlock as today (the wait is no pending service). Like every park it is a
   cancellation point; it is forbidden inside a transaction, as `awaitEventAfter:` is. Its
   registration form, `watchLowSpace`, which raises a process's event count at every level change,
   entries and exits (the record's last field, `changes`, counts them), is E.11.10's.
3. **Not the allocating process, and not the main process unasked.** The process whose request
   led the collection that crossed the line is whoever allocated then, rarely the program's hog —
   Squeak's interrupt of the preempted process shows the cost —, and a signal there would make every
   allocation site — inside a primitive, a transaction's attempt, a Level 0 shell — a place where
   handler code runs. An asynchronous resumable signal in the main process at its next cancellation
   poll (a `LowSpaceWarning`, a `Warning`, delivered outside attempts and masks) is the in-process,
   ANSI-shaped form; it needs a delivery mechanism the runtime does not have, and the main process
   is not where a server's state lives. It is kept as question 3's option, not proposed.

*What the form gives up and gains against Squeak's and VisualWorks'.* Given up: a reserve kept for
the handler at the very edge (the low level fires with a quarter of the bound left, and §27.6's
reserves keep failure reporting allocation-free, but a watcher that allocates much at critical may
meet the out of memory); a threshold a program sets at run time, as VisualWorks' replaceable
`MemoryPolicy` allows (the values are `mt-heap`'s constants; question 1); and the interrupt that
stops a runaway (E.11.5 leaves the end to E.8's out of memory). Gained: two levels, an early one
and the edge; hysteresis, so a hovering heap is one episode; every watcher woken, not one process
interrupted; and words alone, so a seed repeats its episodes.

Everything here is a diagnostic in §31's sense: when an episode begins depends on the
implementation's collection points and the bound the session chose, outside the Level 0
refinement guarantee; an application that sheds work on it decides on timing the implementation
chooses, which is the honest status of any memory signal.

*How it relates to D199 and the main process.* The signal never ends anything. A program heading
for its bound meets, in order: low space (signalled, its watchers woken); critical (signalled
again); and, if it goes on, the out of memory of a request that does not fit after a collection,
E.8's, unchanged — `ResourceExhausted` under a lease; for a process other than the main one, by
D199, its end, reported, and a catchable exhaustion where its creator observes it; for the main
process ("Task 0") the program's fatal end, whose report names the low-space episode it ended in.
The signal is the heap's, not a process's: the heap is shared, and so is its room.

**E.11.5 The harder bound: whether critical ends in an out of memory.**

- *For* (the JVM's choice: its Parallel collector's, G1's since JDK-8212084). A thrash makes almost
  no progress: between two collections the 24M runs' remaining tasks together replaced 1 to 44 of
  their Arrays, and never finished; a leak spends most of its life at under 2 % free before its out
  of memory (E.11.6: 65 to 84 % of its collections, 0.5 to 29 s, past x = 0.98). Refusing the
  request that leads the row's fifth collection as out of memory, on E.8's paths (under D199 a
  task's end and its creator's catchable exhaustion), would end that stretch there: the refused
  task's words return, and the others may finish.
- *Against.* (1) The administrator's words: "maybe not actually out-of-memory". (2) The outcome a
  bound changes is time, not memory: the ceiling already ends every leak by its real out of memory
  (every leak run counted below ended so), and a working set that fits at 98 % may still finish. (3)
  The request that leads the collection is a lottery: under D199 the main process ending fatally
  when it happened to allocate then, while a task was the hog; a server would lose its session to a
  policy, not to a refusal. (4) A time share, which a bound would need so as to spare a slow program
  that sits near full (Java's 98 %), moves with the machine's load: the counts read 50 to 70 % in
  comfortable runs on a loaded machine. (5) The early signal now comes at most 18 % into a leak's
  run, and the critical line tells the user what is wrong at once, which is what WS-K95 found
  missing.
- ***Recommended, and decided by D200: never; critical is a second signal.*** The alternative, had
  the administrator chosen it (question 2), is specified so that it can be built at once: at
  critical, with the row's intervals at least half in pauses (E.7's counts under the reference
  executor), the request that leads the next allocation-driven collection is refused as out of
  memory on E.8's paths, the row starting again after each refusal, so refusals fall at least five
  collections apart; a setting turns it off.

**E.11.6 The counts behind the values** (untimed, on a second build machine, 32 cores, other work
beside: so collections and words count, times only show the order of things; release builds of main
86601f54 with `gc-log`; WS-K95's reproducer, 64 tasks each keeping 64 Arrays of 200 words and
replacing one per round, 20 000 rounds, a 30 s limit; the suite; a `serve` soak; a leak).

| Run | x, the occupancy (largest) | Room after a collection (median) | Longest row under 2 % | Outcome |
|---|---|---|---|---|
| The suite, reference and parallel, default ceiling; `--low-latency` | 0.0002 or less | about 100 % | 0 | passed |
| The suite, `--parallel --heap-limit 48M` / `40M`; reference at 48M | 0.116 / 0.157; 0.108 | 91 / 89 %; 93 % | 0 | passed |
| The determinism gate's interleaving rows, `--heap-fixed` 3 MiB above the image (21844K), seeds 1 to 3 and parallel | 0.21 to 0.22 | — (2 requested collections) | 0 | passed |
| `tools/serve_soak.py`, 4 sessions, 3 minutes (the idle trigger on): default, `--low-latency`, `--heap-limit 64M`, `40M` | 0.0002 or less, the same, 0.038, 0.077 | 94 to 100 % | 0 | about 6 200 requests each, no error |
| Reproducer, default heap, 1 and 16 workers | 0.0001 | about 100 % | 0 | 0.4 to 0.9 s |
| Reproducer, `--heap-fixed 48M` / `--heap-limit 48M` | 0.24 / 0.25 | 76 % | 0 | 0.5 to 1.3 s |
| Reproducer, `--heap-fixed 32M` / `--heap-limit 32M`, `never` at 48M | 0.50 / 0.52, 0.48 | 48 to 53 % | 0 | 1.1 to 2.1 s |
| Reproducer, `--heap-fixed 28M` / `--heap-limit 28M` (also `--low-latency`) | 0.69 / 0.72 | 28 to 35 % | 0 | 2.1 to 4.1 s; 7.3 s |
| Reproducer, `--heap-fixed 26M` (1, 4, 16 workers, reference, `--low-latency`) | 0.85 | 15 to 20 % | 0 | 4.0 to 8.1 s |
| Reproducer, `--heap-fixed 25M` | 0.96 | 3.3 to 5.4 % | 0 (none under 3 %) | 18 to 24 s |
| Reproducer, `--heap-fixed 24M`, 23M, 22M; `--heap-limit 24M` | 1.00 | 0.3 to 1.7 % | 3 746 to 15 685 | never finishes; 7 to 28 tasks out of memory |
| A leak (one task keeps one Array of 100 words in 51, once in 6), `--heap-limit 64M` at 1 and 16 workers, reference and `--low-latency`, `--heap-fixed 48M`, `--heap-limit 256M` | 1.00 | — | from x = 0.98 to the end | out of memory in every run, 0.8 to 42 s |

In the leaks the low level would begin at the 2nd to 70th of 66 to 3 793 collections, 8 to 18 % into
the run (0.26 s of 3.2, 0.66 of 4.8, 2.8 of 35.5; 2 % under `--low-latency`, whose global
stops came late); x passed 0.98 at 16 to 35 % of the collections,
the rest — 65 to 84 % of them (99 % under `--low-latency`, F1), 0.5 to 29 s — thrashing until the
out of memory. Under the reproducer every tight run passed 3/4 within its first 3 to 30
collections, as its live set is built at once.

**E.11.7 Findings beside the question.**

- **F1: under `--low-latency` the stop a full space 3 asks is a requested collection.** On main the
  interpreter's local route (`mt-interp`'s `local_route.rs`, `alloc_low_latency`), finding space 3
  carved out (`LocalRefused::Full`), calls `Heap::collect`, recorded and ruled `requested`; with
  slice WS-E11 merged it calls `Heap::collect_for_local_space`, still `Cause::Requested` to the rule
  and the method, counted under the trigger `LocalSpaceFull` alone. In the counts these stops are
  1 913 of 2 039 global stops at `--heap-fixed 26M` and 16 workers, and 3 705 of 3 793 in the leak
  at `--heap-limit 64M`, which ran 42 s against 7 s without the switch. They are allocation-driven,
  and E.11 reads them so: without that, the full stops among them still make the row, but late
  (the review RV-K97's replays of E.11.2 and E.11.3: under `--reference --low-latency --heap-fixed
  24M` critical at the 996th stop against the 58th with them read, at 4 workers the 112th against
  the 105th, the leak under the switch at the 180th). No new cause: the build passes WS-E11's
  trigger into the rule step's readings (`Readings`, beside the cause), or steps E.11 in
  `Heap::lead_as` after the collection, and counts a `LocalSpaceFull` stop only where it was needed
  — its leader found space 3 carved out at its round's start, F3 (a) —; WS-LS1 comes after WS-E11.
  Whether E.2's rate reads them too is question 5.
- **F2: a TLAB is sized from the threshold, not from the room** (WS-K95's suspicion, confirmed).
  `Heap::chunk_words` (`alloc.rs`) takes `chunk_words_for(capacity, max_words, workers)`
  (`space.rs`): a sixteenth of the logical threshold L + B per worker. Its comment's aim, "N
  workers' open chunks do not fill the space between them", holds while B is near L (E.2's floor);
  under a fixed heap or a ceiling near the live words B is a few per cent of L, so one to three
  workers' first refills take the whole room, the next worker's refill finds none and leads a
  collection while the others' chunks are nearly empty, and their rest is dropped (`forget_chunks`).
  Counted (words a run's program allocated over the words its collections found carved; two runs
  each): at `--heap-fixed 24M` 0.29 to 0.38 at 4 workers and 0.25 to 0.32 at 16, at `--heap-limit
  24M` and 4 workers 0.11 to 0.23, against 0.96 to 0.99 at one worker; at 25M and 4 workers 0.67 to
  0.82; WS-K95's run of 11 666 collections against 715 at one worker read 0.06. An experiment (built
  in scratch, never committed) bounding a TLAB at a quarter of the room per worker, B ÷ 4 ÷ workers
  with B the threshold less the live words, read 0.63 to 0.68 at 4 workers and 0.86 to 0.91 at 16 at
  24M, 0.79 to 0.80 at `--heap-limit 24M`, 0.92 to 0.95 at 25M and 4 workers (its runs 9 to 15 s
  against 16 to 26), the default heap and `--heap-limit 28M` unchanged; at one worker 0.91 to 0.92
  against 0.96 to 0.99 and at 25M and 16 workers 0.86 to 0.89 against 0.94 to 0.95. *Where the cap
  nears the object* it wastes: at 24M and 4 workers the room is about 4 400 words and the cap 274,
  so a chunk holds one 202-word Array and leaves 27 % of itself — hence 0.63 to 0.68 at 4 workers
  against 0.86 to 0.91 at 16 —, the same at 16 workers where the cap is smaller still at 25M. The
  fix, a slice of its own: `chunk_words_for` takes the budget too, min(today's size, B ÷ 4 ÷
  workers) within `[64, CHUNK_WORDS]`, B from the live words the leader stores at each collection
  (`SharedHeap::live`); a request above half that size gets a chunk of its own size, as a request
  above today's size does (`reserve`'s dedicated chunk); one worker's chunk is not bounded without
  `--low-latency` (F3 (c)); the slice reads a quarter against a half. The size is today's wherever
  B ≥ L/3 (the cap then lies above (L + B) ÷ 16 ÷ workers), and below that too where `max_words`
  ÷ 64 or `CHUNK_WORDS` binds today. The counts on main 86601f54 at 25M did not repeat WS-K95's
  11 666 (314, 500 and 1 012 collections at 4 workers in three runs of its program, reading 0.49 to
  0.87, and 0.94 to 0.97 with the experiment): the waste is a race between the workers' first
  refills, its size the scheduling's.
- **F3: space 3 has F2's fault, three times** (the review RV-K97). (a) The local route's stop
  (`local_route.rs`'s `heap.collect`) loops `while !lead`, so a worker that parked through another
  worker's round leads a stop of its own anyway: N domains refused at once give N stops, the later
  ones freeing nothing — and once F1 counts them, counting toward critical. The route should carve
  again after a round it parked through and lead only if still refused, as
  `reserve_after_collecting` does for the global carve. (b) A domain's chunk doubles towards the
  budget (`local_refill`) and its carve is refused when it is larger than the room (`local_chunk`'s
  `space.acquire(words, room)`), so the domain stops with room left; it should take the room, as the
  TLAB's last chunk does (`reserve`'s `min(room)`). (c) Under `--low-latency` one worker's TLAB,
  unbounded by F2's fix, takes the whole room (`reserve`, and the carve inside the round,
  `reserve_after_collecting`), starving the domains; F2's bound applies there at one worker too.
  Their price in the counts: under the switch 2 039 stops against 1 046 at `--heap-fixed 26M` and 16
  workers, 1 213 against 614 (7.3 s against 2.3) at `--heap-limit 28M` and 4 workers.
- *Beside them*: WS-K95's defect, a process other than the main one ending in a fatal error without
  its report (ADR-011 A.1), is WS-K96's for 0.8.2; D199's creator-side exhaustion builds on it.

**E.11.8 Slices, sizes and forcing tests.**

| Slice | What | Size | Forcing tests (each fails on main) |
|---|---|---|---|
| WS-LS0 | F2 and F3: the TLAB bounded by the room, a request above half of it in its own chunk; space 3's stop led only when still refused, a domain's chunk taking the room, one worker's TLAB bounded under `--low-latency` | S–M | an `mt-heap` test: a fixed heap whose room holds fewer than four of today's chunks, four workers' allocators in turn allocating objects of 202 words: words allocated per collection at least 0.8 of the room (main about 0.3); the default heap's chunk sizes unchanged; a `--low-latency` leg: four domains refused at once lead one stop, not four, and a domain whose chunk is larger than the room fills the room before it stops |
| WS-LS1 | E.11.1 to E.11.3 in `mt-heap`'s rule step (fixed heaps too), WS-E11's `LocalSpaceFull` read as allocation-driven where needed, the counters, `RuntimeDiagnostics lowSpace`, the reporter's lines, `gc-log`'s marks; `docs/use/cli.md`, `corpus/PRIMITIVES.md`, `RuntimeDiagnostics`' class comment, the architecture's `mt-heap` and session parts, the CHANGELOG | M | the reproducer under `--reference --heap-fixed 24M` at seed 1: low within its first 10 collections and critical within 40 (a replay of the counts: the 5th and the 24th), each line once; at 28M and at the default: never; 200 `collectGarbage` in a heap held at x 0.99: low, never critical; a heap held between 0.7 and 0.8: one episode, dropped below 0.6 and raised again: two; under `--reference --low-latency --heap-fixed 24M` critical within 100 global stops (the 58th in the replay; the 996th while the space-3 stop reads as requested); the suite at the default and at `--heap-limit 48M`: no episode (in `scripts/check.sh`'s suite legs, a guard on E.11.2's margin) |
| WS-LS2 | E.11.4 part 2: `awaitLowSpaceAfter:` in `awaitEventAfter:`'s form, wait kind `#lowSpace`, the executor's wake at its scheduling points, the deadlock rule; E.11.10's registration, `watchLowSpace` and `unwatchLowSpace` (withdrawn by `unwatchAll` too), and `lowSpaceChanges`; the System view's row; `corpus/PRIMITIVES.md`, the class comment, `docs/use/web-tools.md`, the CHANGELOG | S–M | an SUnit test: a `Task` waiting is woken once by a heap pushed past 3/4 (an image-level `--heap-fixed` run, the test runner's leg), at the same step at every run of a seed under the reference executor; a watcher behind a signal answers at once; a process registered with `watchLowSpace` and waiting in `awaitEventAfter:forMillis:` is woken by an entry and by an exit; a wake that finds the count unmoved parks again; a signal from an idle worker's collection wakes a watcher; every process parked with a watcher among them reports the deadlock |
| WS-LS3 | Not built: D200 decided question 2 as never (E.11.5) | — | — |
| WS-LS4 | E.11.10: the endpoint's low-space notice (its kind, the coalescing per workspace, no gate, the watch task, the `notices` count, a workspace opened in low space), `image_info`'s field, the round's and `probe:`'s comparison; the tabs' `system.lowSpace` push and the page's banner; the workflow skill's text; `docs/use/claude-code.md`, `docs/use/web-tools.md`, the plugin's references, the class comments, the CHANGELOG | S–M | E.11.10's: `McpEndpointTest` and `ToolSessionTest` from a stubbed reading, and a `manytalk mcp` test under `--heap-fixed` that keeps and drops an Array, `missedWakes` 0 |

WS-LS0 is independent and may come first; WS-LS1 comes after WS-E11, then WS-LS2, then WS-LS4. Not
in 0.8.2
(the administrator's plan). The values are the record's judgements in E.2's sense: constants of
`mt-heap` beside `TARGET_SHARE`, the administrator's to change.

**E.11.9 The decisions (D200, 2026-12-17).** The administrator, about 13:46: "I am fine with every
default from ws-k97. However, 'built like the existing MCP event wait' brings me to the idea that
this should also be told to any registered MCP client." Every question was decided as recommended,
and the clients are told (E.11.10):

1. *The levels and their values*: low at x ≥ 3/4, left at x ≤ 0.6; critical after 5
   allocation-driven collections in a row under 2 % free, left at 5 %; the forcing tests' bounds
   from the counts (E.11.8). *Decided as proposed.*
2. *The harder bound* (E.11.5): *decided: never; critical is a second signal.* WS-LS3 is not built.
3. *The program's form*: *decided: the reporter and the watcher's await in `awaitEventAfter:`'s
   form* (E.11.4 parts 1 and 2); the asynchronous `LowSpaceWarning` stays an option for later.
4. *The reporter's lines under `run` and `test`*: *decided: on standard error, at most one a
   minute per level, the low level's a statement and the critical one's advice.*
5. *F1 and E.2*: *decided: E.11 reads the space-3 stop, keyed on WS-E11's trigger, needed stops
   only; E.2 follows in the young space's next slice (D197), read there.*
6. *The names*: *decided: `lowSpace`, `awaitLowSpaceAfter:`, `#low`, `#critical`*, and E.11.10's
   `watchLowSpace`, `unwatchLowSpace` and `system.lowSpace` in the same vocabulary.

**E.11.10 Telling the clients: the MCP endpoint and the browser tools (D200).** Every MCP client
registered with the session's endpoint (ADR-035; `manytalk mcp`, `serve --mcp`) is told each level's
entry and exit, and so is every browser tab.

- *Which message.* What the endpoint sends, and what Claude Code does with each (ADR-035 K.4's
  table and ADR-035 E.11):
  - The protocol's logging notification (`notifications/message`, at a level per E.11 level): the
    endpoint sends none (ADR-035 E.11), revision 2026-07-28 deprecates it, and nothing says Claude
    Code shows it to the model. Not taken.
  - `notifications/resources/updated` on a resource the client subscribes to (a `manytalk://heap`):
    Claude Code subscribes to no resource in either era, and the 2026-07-28 form
    (`subscriptions/listen`) reaches no model either (K.4). Not taken.
  - **A notice** (K.4 item 1), the endpoint's channel for "something the model should know": it
    heads the reply to the workspace's next call and reaches the model, pull for every client, as
    the gap notice (`gapNotice:why:`, a notice of no target) already does; and it rides the push
    paths notices have, the watch task (item 5), which completes with it, and the `notices` tool
    that the plugin's prompt hook calls between turns (item 7), which counts it. **Taken.**
    `image_info` (and `manytalk://image`) shows the present state beside, for a client that asks.
- *Who is registered.* A client registered with the endpoint is one with a workspace open (C.4):
  the notices, the watch task and the hook's counts are a workspace's, and an MCP client reaches
  the image's state through one. Over stdio that is the one client of the process; over HTTP a
  legacy session (`Mcp-Session-Id`) or a 2026-07-28 caller is registered by the workspaces it
  opened — every holder of the MCP token is one client there (D.3), and each workspace is told. A
  client with no workspace open has nowhere a notice could wait; it reads `image_info`. D145's grant
  does not matter: it concerns replacing other writers' code, and the notice grants nothing and
  carries no authority, so every open workspace is told, whichever Claude Code session opened it,
  or none. A workspace opened while the heap is in low space or critical is told the present state
  with its first reply.
- *Rate: every entry and every exit, coalesced per workspace.* The exit matters to a model: told
  that the heap is low, it would otherwise go on reporting it or holding back. The endpoint keeps
  per workspace the state it last delivered; at a level change it replaces that workspace's
  undelivered low-space notice, if any, by one of the present state, and a workspace whose state is
  back where it was delivered gets none. So a reply heads at most one, however many changes came
  between two calls, and nothing more limits it: the reporter's minute is standard error's alone.
- *What it carries* (§31: the level and counts, no process, object, class, address or text of the
  program's): `{ kind: "lowSpace", state, since, episodes, criticals, liveWords, boundWords,
  lowestRoomWords }` — `low`, `critical` or `normal`, the change's time as the other notices give
  theirs, the counts of `RuntimeDiagnostics lowSpace` — and one line of text: `low space: 82 % of
  the heap's bound live after a collection (37.0 of 45.1 MiB; episode 2)`, `critical: 5 collections
  in a row left under 2 % of the heap's bound free`, `low space ended: 41 % of the heap's bound
  live`. A statement, no instruction: results are data (D.7), and what Claude does with it is the
  skill's. It never holds a call: the notice gate (item 2) is for changes to code a workspace
  depends on, so a workspace whose only undelivered notice is a low-space one is not refused
  `dependenciesChanged`. A new kind among notices and a new field of `image_info` are additions;
  the slice weighs them under ADR-035 E.10's rule (the toolset increments where it reads them as a
  changed shape).
- *How it rides the endpoint's event wait (WS-K89), without a poll.* At its start the endpoint
  registers its process as a low-space watcher, `RuntimeDiagnostics watchLowSpace`, in the form of
  `sharedWatchCell` (`corpus/PRIMITIVES.md`): every later level change — an entry or an exit —
  signals the process (`Scheduler::signal_event`), raising its event count and ending its `Processor
  awaitEventAfter:forMillis:` in `McpEndpoint >> awaitEventAfter:over:`; `unwatchLowSpace` and
  `Processor unwatchAll` withdraw it. The signal comes from the executor, at the scheduling points
  where it compares the heap's count of level changes (one relaxed load; the wake of E.11.4 part 2's
  waiters, which count entries alone, beside it), so a change made by any collection — an idle
  worker's E.10 collection, a save's, one inside another client's request — reaches the endpoint
  after its stop. The endpoint's round compares that count, answered by a primitive without
  allocating (`RuntimeDiagnostics lowSpaceChanges`, a SmallInteger), with the one it handled last,
  and when it moved reads `lowSpace` and posts the notice to every open workspace; `probe:`, the
  backstop's allocation-free look, compares the same count, so a signal missed is found within
  `backstopMillis` and counted in `missedWakes`, as every input is.
- *The browser tools' tabs: told too.* A tab's session polls its socket and pumps between polls
  (`ToolSession >> pump`); the pump compares the same count with the one it pushed last — a load,
  nothing allocated while it is unchanged — and pushes `{ "event": "system.lowSpace", "data": {
  state, episodes, criticals, liveWords, boundWords, lowestRoomWords } }` at each change, and the
  present state with `session.attached` when it is not `normal`, so a tab that reattaches learns it.
  The page shows a banner over the tools while the state is `low` or `critical`, as it does while
  an approval waits, and the System view's row (E.11.4 part 1). An MCP workspace's own session
  (`waitsForEvents`) needs nothing: the endpoint tells its client.
- *The skill* (ADR-035 K.4 item 8; `claude-code/`'s workflow skill): on a low-space notice, tell
  the user once and go on; on critical, tell the user that the image is at its memory bound and
  that a larger `--heap-limit` at the next start, or less held in the image (closed workspaces,
  results not kept), would help, and act on neither unasked; on its end, nothing. A watch task's
  result that is only a low-space notice wakes Claude to report it, never to act.
- *Forcing tests* (each fails on main): in `Mcp-Server`, `McpEndpointTest` over the recording
  transport with the endpoint's low-space reading stubbed (a fixture's seam): a change heads the
  next reply of every open workspace with exactly one low-space notice; two changes between calls
  head one, of the present state; a workspace whose only pending notice is one is not gated; a watch
  task completes with it; `notices` counts it; a workspace opened in low space is told with its
  first reply; an exit is told. End to end, a `manytalk mcp` test under `--heap-fixed` a few MiB
  above the image's words: a workspace's evaluation keeps an Array that brings the heap past 3/4
  and a later reply heads the `low` notice; the Array dropped and `RuntimeDiagnostics
  collectGarbage` evaluated, the next reply heads `normal`; the endpoint's `missedWakes` stays 0. In
  `Web-Tools`, `ToolSessionTest`: the pump pushes `system.lowSpace` once per change from a stubbed
  reading, and `session.attached` carries a state that is not `normal`.

**E.11.11 Build notes (slices WS-LS0 to WS-LS4, 2026-12-18; where the build departs).**

- *WS-LS0.* F2's bound is `space::room_chunk_words`, a quarter of B divided among the workers; the
  dedicated chunk for a request above half the bounded size applies only where the bound took the
  size below today's, so the default heap is unchanged (its forcing test asserts the size equal).
  The quarter against the half: in the forcing test's scenario (a fixed heap whose room holds 2.5
  of today's 1 024-word chunks, four workers taking turns with 202-word objects) both read 0.97 of
  the room per collection, main's sizing 0.24; the quarter is kept for its bound on the tails (a
  quarter of the room, against a half). F3 (a): `Heap::collect_for_local_space` answers whether it
  led; the route carves again after a stop it parked through. F3 (b): the carve takes the room's
  whole granules; a pooled chunk is still looked up at the full size. The slow path of the TLAB's
  refill reads one more atomic, the live words; the bump is unchanged.
- *WS-LS1.* The step runs in `Heap::lead_as` after the collection, the trigger at hand; the young
  space's stop counts as allocation-driven where its leader finds, at the round's start, less than
  a granule of room for space 3 and no pooled chunk (`SharedHeap::local_carved_out`). The record
  appends two elements to E.11.4's twelve, `enteredAt` and `criticalAt`, the heap's collection
  count at the last entry into each level, which the forcing tests' replay reads. The reproducer
  (its main process watching `lowSpace` and cancelling the tasks at critical) under `--reference
  --heap-fixed 24M` at seed 1 is low at the 1st collection and critical at the 5th on this build
  (the replay of E.11.6 read the 5th and the 24th), under `--low-latency` critical at the 61st
  stop, back to low at the 63rd (the forcing tests read the entries, not the state at the end); at
  28M and the default never (since slice WS-K100 the test reads 30M: with a grown kernel image 28M
  read 0.748, and the next test classes passed 3/4; since 0.9.2 the tests take their bounds from the
  image file's size: 24M had come to hold less than the reproducer's Arrays, and the grown image of
  one commit made the main process the one that ran out of memory; since 0.10.0 E.11.10's test
  does so too: at 24M the fresh image's live words had come to 0.595 of the bound, 0.25 for 0.9.2). The low line names the default ceiling as "the default
  ceiling of N, a quarter of memory". `test`'s results file carries `low_space` of the run's
  session (a `--jobs` run's shards report on standard error). The suite's guard runs in
  `check.sh`'s reference leg and in the parallel interpreter's leg, which now runs under
  `--heap-limit 48M`, rather than in a leg of its own. Since 2027-01-02 that ceiling is the image file's
  size and 28 MiB: the image had grown to 36 MiB, and the 12 left entered low space with 63 workers.
- *WS-LS2.* The executor's poll is at every scheduling decision (`Executor::run_one`, after the
  timers), two relaxed loads; the waiters and watchers are the scheduler's lists, a settled process
  leaving them. The forcing tests are Rust tests over the kernel image
  (`crates/mt-facilities/tests/low_space.rs`) rather than SUnit; "a signal from an idle worker's
  collection wakes a watcher" has no test of its own: the poll reads the heap's counts whatever
  worker led the collection, which the waiting Task's test shows with the main process leading.
  The new rows keep the young space's default escape class (`Freeze`). The same slice counts the
  job slot's refused claims (RV-K99's nit; A.3): `RuntimeDiagnostics copyThreads`' twelfth field,
  the measuring build's probe record moved to the thirteenth.
- *WS-LS4.* The notice's fields are E.11.10's; the toolset stays 2 (a new notice kind and a new
  `image_info` field are additions under ADR-035 E.10). A watch task's result that is only a
  low-space notice says so and asks Claude to report, not act; a reply headed only by such a
  notice begins `Notices:` alone. The tests' seams are `stubLowSpace:` on `McpEndpoint` and
  `ToolSession`.

### F. What else the build carries or leaves (item 6; the administrator's to decide, question 10)

1. **Stale stack slots** (WS-P8.0c's finding): materialising a frame copies its temporaries into the
   `Context` and leaves the stack slots as they were, which `Process::trace` still reads, so rung 4a
   kept iteration 1's buffer alive for the whole loop. It is retention, not a wrong answer, and how
   much it keeps elsewhere is not read. *Recommendation: carry it* as its own small slice in
   `mt-interp` (clear the copied slots, or trace only the slots in use), with rung 11's copied words
   before and after. It touches materialisation, a mutator path, so G.3's guard rows read it apart.
2. **The method cache emptied at every collection** (WS-P8.1a: 490 to 510 slot loads to refill,
   about 1 to 2 µs at 2 to 4 ns a load, derived). *Recommendation: leave it.* Forwarding its entries
   instead would move that work into the pause, and how the caches survive a move belongs to the
   JIT's inline caches (the engine plan, stream J).
3. **First-touch faults.** The first collection that copies the 1 GiB heap into a to-space no
   collection had touched (held at 2 GiB), or only smaller ones had (today's rule), took 45.8 to
   74.0 ms at 8 and 15 workers against 38.8 to 55.7 ms for the loop's (WS-P8.5), the held cell's
   67.7 and 74.0 ms beyond 50 ms; first touch costs 50.5, 178.2 and 207.3
   µs per MiB on the release, Linux and Windows machines (ADR-025 S4), against a copy's 330 or so.
   *Recommendation: carry it*: after a collection that raised the threshold's high-water mark, one
   copy thread, after the round's release, touches the idle semispace up to the next copy's expected
   bound (the live words, grown as the last collections read them grow, and the tails); on Windows
   it commits (the reservation's own `commit_to`) and touches. It touches a page by an atomic add of
   zero to one of its words, which faults the page in and changes no value, and it works in slices
   of 256 KiB that the leader cancels and waits for, as for E.3's give-back, after it takes the lead
   and before it opens a round: so it never runs across a copy, and one longer than an interval
   (8 GiB at Linux's 178 µs per MiB, about 1.4 s) stops partway, the copy faulting in the rest. It
   costs that background time once per growth and no memory the next copy would not take.
   *Amended 2026-11-18 (ADR-034 C.5; slice WS-RC2):* nothing is touched ahead of the idle
   semispace while the heap compacts; the compaction's side tables are touched ahead between rounds
   instead as the threshold grows, by the same thread in the same slices, and given back on
   `auto`'s return to the copy and after a requested compaction.
   *Amended 2026-11-24 (the administrator's decision D138; ADR-033 H.5; slice WS-FC6):* the next
   copy's expected bound adds the live words' growth since the last collection after a full-space
   collection alone; after a requested one (a program's request, a save's, a requested
   compaction's copy under `never`, a re-form's, `collectCodeGarbage`) it is the live words and the tails. A request falls where the
   program asked, not where its growth led, so its growth says nothing of the next interval's: at
   rung 10's 1 GiB under the reference executor with the frozen code region the setup's request
   touched 530 MiB that no copy used (ADR-033's notes of slice WS-FC5). A live set that grows
   after a request pays its new pages' first touch in its next full collection, as before this
   item; the touch-ahead after that collection is as it was. `plan_compacting_pages` estimates no
   growth (the side tables are touched to the threshold's index) and is unchanged.
4. **The Windows path.** The prototype kept the serial copy on the reservation arm, whose views are
   one thread's, taken again after every carve. *Recommendation: carry it.* On the arm each copying
   thread views the to-space again after each of its carves and after taking each work item: an item
   is published (through a deque, release and acquire) after its objects were carved and written,
   so a view taken after it covers them; the from-space is viewed once per collection, as today.
   Without it Windows' collections stay serial, about 390 to 505 ms for the 1 GiB churn's 1.147 GB
   live at ADR-027's 0.34 to 0.44 ms per MB (derived), and fail D92 on rung 10. The port carries
   A.4's labels and `copy_bound`'s count of tails, and comes first at one thread, since the shipped
   build's last use of `Copier` is the arm's (A.2).

### G. The evidence that will accept the build (item 7)

**G.1 D92's numbers, per counted sample** (rung 10's three heaps and rung 11's eight programs; the
controls not counted; each sample's status recorded before its reading, ADR-031 L.2). The
definitions are WS-P8.2's, with one addition, fixed here before any reading (ADR-031 L.2): **a
cell without a loop collection is read for the pause number from a collection the sample requests
after its loop**, at the same setting: a steady-state collection of the same heap, both semispaces
touched by then. Its setup's collection, the first copy into a to-space no collection had touched
(on the prototype 45.8 to 74.0 ms at 8 and 15 workers, 67.7 and 74.0 held, where the loop's read
38.8 to 41.6 at 15), is shown beside it, marked "setup, first touch, not counted". Such a cell
passes the share by the run's length only, and its pause number never by it: question 14, as the
integrator recommended to the administrator on 2026-11-11 at 16:12. F item 3's pre-touch is part of
the build read (question 10); the setup's reading beside shows what it leaves of first touch, and
were the administrator to leave pre-touch out, the build read would be that one.

- *The release machine (D39 binds there)*: each sample under the build's default (the count-up's
  choice and the rule); the parallel executor at its default 15 workers and at 1, 4, 8 and 15 copy
  threads; the reference executor with its copy threads; `--gc-threads 1`; and at WS-P8.5's held
  heaps under `--heap-fixed`, so the readings compare. Main's binary in the same rounds as control.
- *The administrator's Linux and Windows machines*, told a day ahead: the same samples at the
  machines' default workers (127 and 63) and at the count-up's choice, and a grid of copy threads
  (8, 16, 24, 32, 48, 63, 127) by placement (`spread`, `compact`, `none`), which checks the count-up
  and sets D.6's bounds there.

**G.2 `gc_costs`.** The existing sections on the build: `heap` (pauses over live heaps of 10 MB to
1 GB at 1, 4 and 15 workers), `roots`, `rate`, `serial`, `burst`, `soak`, and `ladder`'s grids P10
and P11 (the counted samples). New rows:

| Row | What it reads |
|---|---|
| `prelude` | the count-up's and the sweep's time, steps, knee and V₀ over many starts (their spread from start to start), the count each collection took, and start-up with and without it (`--gc-threads`), beside `run --eval nil` |
| `rule` | the threshold and the share interval by interval over a sample that grows a live set, holds it, then drops it: growth, hysteresis, shrinking and memory given back; rung 1's large-buffer cells, where the floor does not bind |
| `shapes` | a long chain (the copy's worst shape); many weak objects and ephemerons; many IDs: the serial steps of A.5 where they are large; many attempts open at a collection (a thousand held at a checkpoint) and one attempt's large graph: the shared label chunks' contention, as pause, against the same heap committed |
| `idle` | an idle `serve` for 60 s: its processor time with the copy threads parked |
| `oversubscribed` | k copy threads while k busy processes run: a preempted copy thread that holds work delays a phase's end |

**G.3 "The interpreter pays nothing", read.** The guard rows at two layouts (ADR-028 L.3; L0 and
L1), the build against its base: `platform_costs --only interp` (the reference executor and one
worker), `tx_costs --only plain`, the reference suite, `family_costs --only scaling` at 1 and 15
workers, and `tx_costs`' rows of attempts (`rollback`, the ownership test over an attempt's
ranges, A.1 item 4); F item 1 apart. Their tolerance is the administrator's to set after reading
(ADR-031 L.2); layout alone moves these rows (WS-P7.2; D75).

**G.4 The gate's correctness checks.** `cargo test -p mt-heap` at 1, 4, 8 and 15 copy threads, and
at 63 and 127 on the administrator's machines, the count set through the heap's own configuration
(`HeapConfig::copy_threads`, 1 by default, which the session fills from the options; a test helper
builds each heap at each count, since `mt-heap` reads no environment variable, A.6); the image suite
under both executors at those counts; GC stress at 15 threads; the aligned comparison
(`MANYTALK_GC_STRESS=10000`) against the oracle, `Copier` in the test build (A.2): every
collection's words, survivors up to isomorphism, IDs, weak referents and ephemerons cleared; C.3's
determinism test over the reference seeds main repeats, under the rule and under `--heap-fixed`; the
restore test with the job at one thread doing the save and the relocation; a bounded model check of
the job slot, the seats and the phases' end with seeded defects (`stateright`, as `family_model`);
an oversubscription soak with more copy threads than cores; the stage gates 6 to 8 at 1 000 seeds on
both machines at the release; and an independent review of the copy and its termination before
WS-R1P.1 merges (ADR-031 B row 13's form). *Amended 2026-11-18 (ADR-034 E.4; slice WS-RC1):* the
gate also checks the sliding compaction: `cargo test -p mt-heap` runs it against the layout oracle
and `Copier` at the counts with E.4's seeded defects, `compact_model.rs` model-checks its waits, and
step 1d runs GC stress, the aligned comparison and C.3's determinism test under `--gc-compact
always`, a seed's copy at one thread compared with its compactions. **A prerequisite**:
`ToolSessionTest>>testClosesABusyActorWhoseTurnThenSettles` fails on main under `--parallel` at
15 workers (first failing seeds 714, 115 and 11 over 3 000; WS-P8.5's notes), a race of main's
that the integrator gave a slice of its own; it is fixed before G.4's suites can read the build.

### H. Slices, order and the release (item 8)

| Slice | What | Size | After |
|---|---|---|---|
| (main's race) | `ToolSessionTest`'s race under `--parallel` (G.4's prerequisite), the integrator's slice of its own | S | now |
| WS-R1P.1 | One collector off the reservation arm (A, B, C): the job the shipped copy, the one-thread setting for the save and the load (the restore test), `Copier` kept for the tests as the oracle; the private stacks and donation deques; labels' shared chunks, the merged join and the chunk size; exact accounting (the threshold, the TLAB size, the diagnostics); the handle registered on the `Heap`'s thread; the lazily created copy threads; `--gc-threads` and `MANYTALK_GC_THREADS` in the session; the reference executor's copy threads; the model check and the determinism test | M to L | the administrator's answers; the race |
| WS-R1P.2 | Windows' reservation arm runs the job, at one thread first, then in parallel (F item 4), with `copy_bound`'s count; `Copier` leaves the shipped build; checked on the administrator's Windows machine, told a day ahead | M | WS-R1P.1 |
| WS-R1P.3 | The heap rule and the ceiling (E): the rule, hysteresis and giving pages back (cancelled before a round; the decommit's safety argument), requested collections kept out, the reference executor's counts, `--heap-limit` as the ceiling, `--heap-fixed` counted from the top, `--zeroed-semispaces` kept at 2 GiB, `SPACE_STRIDE` and the fallible reservation; the to-space touched ahead (F item 3); the getting-started example and `heap_limit.rs` | M | WS-R1P.1 |
| WS-R1P.4 | The count-up prelude within its few milliseconds and the grid's bounds, its overrides, placement, the observer (D); the foreign functions the administrator approves (D.8, question 13) in `mt-platform` | M | WS-R1P.1; WS-R1P.2 for Windows' placement |
| WS-R1P.5 | Stale stack slots (F item 1), in `mt-interp` | S | any time |
| WS-P9.1 | The release machine's readings (G.1 to G.3), D.6's reference default among them | M | WS-R1P.1 to WS-R1P.4 |
| WS-P9.2 | The administrator's Linux and Windows machines (G.1, D.4's check, D.6's x86 default, B.3's seat order, B.4's wait) | M | WS-P9.1; told a day ahead |
| WS-H | The release: documents, the gates on both machines (G.4) | S, and the gates | WS-P9.2 |

About L in all, ADR-030's estimate for WS-R1P (M) grown by the rule, the prelude, Windows'
arm and the oracle.
**The release**: 0.4.0, one minor version over 0.3 (a collector's new behaviour, its memory use and
new options), as ADR-030 X.1 proposed for a collector release (question 11).

## Consequences

- One collector in the shipped build: the serial copy is the one-thread setting, the save and the
  load use it, and no mode or flag reaches the interpreter; `Copier` stays in the tests as the
  oracle. The idle entry's store moves out of the entry.
- Collections stay stop-the-world and shorter. On the release machine's counted samples the
  prototype met D92 at 15 workers; at 8 the 1 GiB heap missed 50 ms by 4.5 to 5.7 ms; nothing on
  x86-64 is read yet, and the x86 default waits for WS-P9.2.
- The reference executor copies with threads and keeps its collection points per seed by exact
  accounting, if the administrator agrees; its collection points change once, from today's rule to
  E.7's, and two of rung 10's samples then have no loop collection (G.1, question 14).
- The reference executor's heap costs memory: κ assumes one thread while the default copies with
  15, so E.7 sizes its heap for a pause the copy threads cut by about ten. The 1 GiB churn reaches
  a threshold of about 10.7 GiB, about 21 GiB held in both semispaces, under `manytalk run`'s
  default, where the parallel executor's rule holds about 2.1 GiB, about 4.3 GiB held (E.6,
  derived).
- Memory adapts: twice the live words is the floor, the rule grows the heap for allocation-heavy
  code, and memory is given back after a sustained quiet period where the system's function is
  approved; the default ceiling is a quarter of physical memory, `--heap-limit` its override,
  `--heap-fixed` the study's hold.
- A count-up at every start, in its start-up path (D96), within a budget of 5 ms, 10 ms since D95
  and 100 ms since D97: about 10 ms on the release machine and 32 ms on the administrator's Linux
  machine as read by slice WS-R1P.4, against `run --eval '0'`'s 10.73 ms on the release machine
  (ADR-025 S4). The copy threads it chooses stay parked in every process; no file is kept.
- Foreign functions on macOS and Linux for the first time, each the administrator's to approve
  (D.8).
- The concurrent collector stays parked (D93) with ADR-030, ADR-030A and ADR-031's readings; the
  JIT's design round (J0) comes after this build's release.

## Amendments to earlier records (applied by the slices named, each with its date)

- **ADR-001**, its implementation notes of M2 slice 2 ("into one of two spaces `SPACE_STRIDE`
  apart"; the default `max_words`): the stride 2⁴², the session's reservation from the ceiling
  (WS-R1P.3).
- **ADR-007**: the foreign functions the administrator approves (D.8) in its list and
  `mt-platform`'s scope beyond Windows (WS-R1P.4); its note of 2026-11-06 on the reservation's lent
  slice, for the decommit (WS-R1P.3); `GetCurrentProcessorNumberEx`, by D98 (WS-R1P.6).
- **ADR-011** A.2 step 1 (the reservation and `max_words`; "the `--heap-max` flag is not wired
  yet"): as ADR-001's (WS-R1P.3). The handshake's rustdoc (`mt_heap::handshake`, a round's step
  3: "the collector traces every lent root set") gains the copy's seats (WS-R1P.1).
- **ADR-024** B.0 ("nothing of it compiles for macOS"): `mt-platform`'s macOS and Linux modules
  (WS-R1P.4); Windows' `GetCurrentProcessorNumberEx`, by D98 (WS-R1P.6). B.6: the commit bound,
  the larger reservation, the decommit (WS-R1P.2, WS-R1P.3).
- **ADR-027** B.1 (ii): the views of a parallel copy on the reservation arm (WS-R1P.2); B.2's
  switch kept at 2 GiB (WS-R1P.3).
- **ADR-031**: J.2's `--heap-limit` becomes the ceiling and its hold `--heap-fixed` (WS-R1P.3); B
  row 2 for the reference executor (WS-R1P.1, if question 2 is answered so); an outcome note, "D93:
  parallel copying alone, built as ADR-032", by the integrator at this record's merge.
- **ADR-030A**: status Parked (D93), beside ADR-030's (D84), by the integrator at this record's
  merge.
- **[The engine plan](../archive/engine-plan.md)**, by the integrator at this record's merge: section 6's R
  rows become R0 (done: ADR-030 and ADR-030A parked, ADR-031's evidence, D93's outcome), **R1P**
  (this record's build and its release, L) and "R1 to R4, the concurrent collector: parked by D93,
  reopened if heaps grow well beyond the counted ones or the numbers tighten"; section 5's order
  becomes this build, then J0; section 3's "the reference executor stays the interpreter with
  today's stop-the-world collector" becomes "with the stop-the-world copy, its collection points
  deterministic per seed (ADR-032 C)".
- **`docs/maintain/roadmap.md`**, the collector's bullet, by the integrator at this record's merge: "then the
  build, the reference executor keeping today's stop-the-world collector" becomes "then the build
  (ADR-032), the reference executor's collection points kept per seed".
- **`docs/understand/architecture.md`**: the shared heap's *Rounds* paragraph and the parked collector's note
  (WS-R1P.1, WS-R1P.3); `docs/maintain/development.md`'s rows for the new options (WS-R1P.3, WS-R1P.4);
  `docs/learn/getting-started.md` beside the runtime options and its `64M` example; `README.md`'s status
  and `CHANGELOG.md` with each slice.

## Open questions (the administrator's; defaults apply until decided)

1. **One code in the shipped build, the existing copier the tests' oracle** (A.2): the job for
   every shipped copy, its one-thread setting for the image's save and load; `Copier` compiled for
   tests alone and checked against. *Recommended: yes.* Otherwise `Copier` stays shipped as the
   one-thread path (Cheney's order, both texts shipped); or it goes entirely, and the job is
   checked only against itself.
2. **The reference executor copies with threads** (B.2, C.3 (a)), its collection points kept per
   seed by exact accounting and checked over the seeds main itself repeats. *Recommended: yes.*
   Otherwise (b): one thread there, and `manytalk run`'s default keeps today's pauses.
3. **Copy threads beside the stopped workers** (B): parked, created by the count-up at start (under
   `--gc-threads`, once a heap passes 32 MiB), at most k − 1, placed by D.3. *Recommended: yes.*
   Otherwise only the stopped workers copy, as the prototype did.
4. **The prelude as a count-up with a break-even** (D.4; the administrator's 23:47 and 23:51): at
   every start a doubling sweep of scratch sizes finds V₀, the smallest copy two threads do faster
   than one, and a count-up of 1, 2, 4, 8 threads and then more (on the Threadripper machines slice
   by slice, pinned where D.8 allows; on macOS by QoS) finds the knee, both within 5 ms on a scratch
   heap of at most 4 MiB; each collection then copies with min(knee, ⌊L ÷ V₀⌋) threads, one below
   V₀; nothing kept between starts; overridden by `--gc-threads` and `--gc-placement` or their
   environment variables. *Recommended: yes.* The
   alternative: count up only when a heap first passes 32 MiB (after that round, never in a pause),
   so that short runs pay nothing, the leader and the stopped workers copying alone until then.
5. **How the count-up's choice is checked** (D.4, D.6): WS-P9.1 and WS-P9.2 compare its knees and
   V₀ over repeated starts, and the counts collections took, with a grid of thread counts and
   placements on the counted samples (rung 11's small copies for V₀, rung 10's heaps for the knee),
   and the grid sets the floor and cap it counts within (on the release machine a floor of 15 if it
   stops short of the 15 read to pass); the count-up is accepted where its choice's longest pause
   per sample lies within 10 % of the grid's best. *Recommended: this check and that number*, the
   administrator's to set; the prelude is not critical, the grid decides the defaults.
6. **Online: observation only** (D.5): a mismatch is reported, nothing changes during the run and
   nothing persists. *Recommended: yes.* The alternative, the integrator's reading of the 22:47
   word: a fall back to the stopped workers alone after a mismatch, which can lengthen a pause, the
   risk the administrator named.
7. **The rule's numbers** (E.2, E.3): a target of 2.5 % under D92's 5 %; a floor of twice the live
   words; shrinking after four intervals under 1 %, at most halving; giving pages back at 25 % and
   64 MiB. *Recommended: these*, each a judgement the administrator may change.
8. **The reference executor's rule** (E.7): counts for time (steps and copied words at κ = 0.11).
   *Recommended: yes.* Otherwise the floor and the ceiling alone there.
9. **The ceiling's unit and `--heap-limit`** (E.8): the heap's memory, both semispaces, so the
   default quarter means a threshold of at most an eighth of physical memory, and a fixed 4 GiB
   where no function reads the memory; `--heap-limit` the ceiling; today's hold renamed
   `--heap-fixed`, counted from the copy's top. *Recommended: yes.* Otherwise the threshold's unit
   (up to half of physical memory held), or `--heap-limit` kept as the hold and the ceiling given a
   new option.
10. **What the build carries** (F): stale stack slots carried (WS-R1P.5); the method cache's flush
    left; the to-space touched ahead carried; Windows' parallel path carried. *Recommended: as
    written.*
11. **The release** (H): 0.4.0 at the end of the build, the gates on both machines. *Recommended:
    yes.* And the engine plan's order: this build, then J0 (the JIT's design round). *Recommended:
    yes.*
12. **`SPACE_STRIDE` = 2⁴²** (E.9), the shift derived, the image format and runtime layout
    unchanged. *Recommended: yes.* Any power of two from 2⁴⁰ (1 TiB, enough for the administrator's
    machines) costs the same.
13. **The foreign functions** (D.8): on macOS `pthread_set_qos_class_self_np`, `sysctlbyname` and
    `madvise`; on Linux `sched_setaffinity` and `madvise`; on Windows `SetThreadGroupAffinity`,
    `GetLogicalProcessorInformationEx`, `GetActiveProcessorCount`, `GlobalMemoryStatusEx`,
    `QueryInformationJobObject` and `VirtualFree` with `MEM_DECOMMIT`; each in `mt-platform` behind
    a safe wrapper, ADR-007 and ADR-024 B.0 amended. *Recommended: all.* Each one refused leaves its
    row's `std`-only fallback: unplaced copy threads, a count-up not by slice, a fixed ceiling, or
    pages kept. **`sysctlbyname` matters most**: without
    it and without its fallback the release machine's ceiling drops from 32 GiB to a fixed 4 GiB (a
    2 GiB threshold), which invalidates E.6's reference predictions (the 1 GiB churn's threshold
    capped near 2 GiB instead of about 10.7, so its loop collects). If it is refused, the
    recommendation is its fallback, `sysctl` run as a process at each start, over the fixed size.
14. **A pass by the run's length** (E.6, G.1): a counted sample with no collection in its loop (the
    1 GiB churn held at 4 GiB in WS-P8.2; the 512 MiB and 1 GiB churn under E.7's counts).
    *Recommended*, as the integrator recommended to the administrator on 2026-11-11 at 16:12: it
    does not count for the pause number, which is read from a collection the sample requests after
    its loop at the same setting (both semispaces touched), the setup's first-touch collection shown
    beside it, marked and not counted; the share alone may pass by the run's length.

## Review findings and their resolution (2026-11-11)

An independent review of f9a6f305 found 1 blocking, 9 major and 17 minor findings. Each was checked
against the sources named in it; none was refused.

| Finding | Resolution | Where |
|---|---|---|
| X1 foreign functions never named | fixed: a list per system, where each lives, its `std`-only fallback; a question for the administrator; ADR-007 and ADR-024 B.0 amended | D.8, question 13, amendments |
| M1 the handle stored on the wrong thread | fixed: confirmed in `session.rs` (`attach` on worker 0's thread); registered at `run_worker`'s start and again when a `Heap` moves | A.1 |
| M2 pre-touch and give-back race a round | fixed: cancelled and waited for after the lead is taken, before the round opens; the touch an atomic add of zero; the decommit's safety argument amended | E.3, F item 3 |
| M3 `--heap-fixed` not reproducible | fixed: the hold counted as a budget above the copy's top, out of memory in exact words, both in C.3's test | C.3, E.8, G.4 |
| M4 the default contradicts D.2, misses 50 ms | fixed: 15 on the release machine (read to pass), 16 on x86 decided by WS-P9.2, the reference default read by WS-P9.1 | D.6, G.1, H |
| M5 the prelude's budget and failure mode | fixed: estimates per machine, at most 40 trials, a fixed mix, a back-off; it blocks the start, the background form answered as question 4's alternative; the observer's limit stated | D.4, question 4 |
| M6 `--zeroed-semispaces` commits twice the ceiling | fixed: 2 GiB under that option, the ceiling clamped | E.8 |
| M7 no prediction for rung 10 | fixed: per sample and executor; the run's length its own question | E.6, G.1, question 14 |
| M8 the oracle lost | fixed: `Copier` kept for the tests, the aligned comparison against it | A.2, G.4, question 1 |
| M9 chunks per thread per label | fixed: a label's chunk shared by the threads; Windows' bound counts it once; the attempt rows read | A.1, A.4, E.9, G.3 |
| m1 per-quantum counter, threads at every start | fixed: both in A.1's table; the pool created lazily | A.1, B.4 |
| m2 the floor is not today's rule | fixed: said so, with its effect on rung 11 | E.2, E.6 |
| m3 rung 11's rates at 15 workers | fixed: 14.2 and 10.2 million words a second added; the conclusion holds | E.6 |
| m4 B.5's range includes 15 workers | fixed: the reference cells, 420.38 and 410.69 ms | B.5 |
| m5 F item 4's live size | fixed: 1.147 GB, 390 to 505 ms | F item 4 |
| m6 ĉ before three collections | fixed: the median of the collections so far | E.2 |
| m7 "on any machine" | fixed: the ceiling and κ's limits stated | E.7 |
| m8 Windows' unit, the clamp, the old examples | fixed: physical memory counted in commit; the bound applied last; the example and tests moved | E.2, E.8 |
| m9 `vec![0; n]` aborts | fixed: `alloc_zeroed`, a halving default | E.9 |
| m10 "group 1"; the 64 of `available_parallelism` | fixed: the group the workers leave idle; the second group through D.8 | D.3, D.8 |
| m11 Q6's attribution | fixed: the integrator's reading, and its risk | D.5, question 6 |
| m12 a mutex on every push and pop | fixed: private stacks, donation deques | A.3 |
| m13 one-thread layout untested | fixed: "to be verified", the restore test in G.4 | A.2, G.4 |
| m14 prerequisites | fixed: the race as G.4's prerequisite; the arm ported before `Copier` leaves; WS-R1P.1 M to L | G.4, H |
| m15 the roadmap's sentence | fixed: in the amendments, for the integrator | amendments |
| m16 other readings of the top | fixed: `words_copied` and the TLAB size read the exact counts | C.3 |
| m17 seeds, the cache file, the variable | fixed: only what main repeats; the file validated; the variable read by the session alone | C.3, D.4, A.6 |

The re-check of 12c4bc90 found X1, M1 to M4, M6 to M9 and the minor findings resolved, M5 in part,
and one major and seven minor findings more; each was checked against its source and fixed. In the
same revision the administrator's word of 2026-11-11 23:47 replaced the cached prelude by a count-up
at every start (D.4): the rows above on M5 and on the cache file (m17) describe the design it
replaced.

| Finding | Resolution | Where |
|---|---|---|
| M5 (rest) a cache that cannot persist | superseded by the administrator's 23:47: no cache is kept, the count-up runs at every start within a few ms, so a read-only or thrown-away directory changes nothing | D.4, question 4 |
| The administrator's 23:51 (the overhead break-even) | applied: a doubling sweep finds V₀ within the same budget; each collection copies with min(knee, ⌊L ÷ V₀⌋) threads, one below V₀; the cache question answered for small copies, the knee for large ones still a judgement; determinism checked against C.3 (a); V₀ placed on the release machine from WS-P8.5's anchors, labelled | D.4, questions 4 and 5 |
| The administrator's 23:47 (the prelude a count-up) | applied: a count-up of cores at every start, slice by slice on the Threadripper machines, within 5 ms on a 4 MiB scratch heap that reads cached copying (the caches named or said absent); no cache, back-off or busy check; the grid sets its bounds | D.4 to D.7, questions 4 to 6, D.8 |
| N1 the pause reading of a cell without a loop collection | fixed before any reading: a collection the sample requests after its loop; the setup's first-touch collection beside it, marked; pre-touch in force in the build read | G.1, E.6, question 14 |
| N2 the shared label chunk's design and cost | fixed: scan work pushed per copied object, a refill under the label's mutex, its contention read as pause in `shapes`; the contention found and fixed by slice WS-R1P.10, batch claims with helpers, one push a block | A.4, G.2 |
| N3 `--zeroed-semispaces`' ceiling | fixed: a 2 GiB ceiling, a 1 GiB threshold, `--heap-limit` above 2G refused | E.8 |
| N4 "a tenth or more" | fixed: 1.2 % for the release machine's 15, 9 to 14 % for 127; ADR-025 S4 | B.4 |
| N5 F's survivors | fixed: 22.5 and 22.8 MiB from WS-P8.0d's grid A11 | E.6 |
| N6 a test API for the thread count | fixed: `HeapConfig::copy_threads` and a test helper | G.4 |
| N7 refusing `sysctlbyname` | fixed: its effect on the ceiling and on E.6 stated; `sysctl` as a process the recommended fallback | D.8, question 13 |
| N8 the reference executor's memory | fixed: about 10.7 GiB of threshold, about 21 GiB held, for the 1 GiB churn | Consequences |

## Implementation notes of slice WS-R1P.5 (ADR-032 F item 1; D94; 2026-11-12)

**F item 1 is done** (2026-11-12 00:24 CET, commit 9c04c176 and this note's). Built:
`Interpreter::materialise` sets the value-stack slots its frame's temporaries leave
(`base..base + num_temps`) to `nil` in the step that copies them into the `Context`, after the
copy and before `Frame::context` is set, so that `Process::trace`, which reads the whole value
stack, keeps nothing alive through them (`blocks.rs`, "Materialisation rules"; the rustdoc of
`Frame` and of `Process::trace` say so).

**Cleared, not skipped in the trace.** Skipping the moved ranges would walk the frames at every
collection and leave stale addresses in slots a collection no longer updates; Level 0 copies a
frame's whole region, those slots included, into the issue's snapshot (`issue.temps`, ADR-022
C.7), a record the attempt table traces, so a skipped slot would reach the collector as a
reference into a space it had left. Clearing costs `num_temps` word stores into the process's own
vector at materialisation, keeps the trace as it was, and leaves every slot a valid reference.

**The readers of those slots after materialisation**, each checked: `Process::temp_location`
answers the `Context`, and with it every read and write of a temporary (`read_temp`,
`write_temp`, `exec`'s temporary instructions, `arm_cleanup`'s cleanup block), `Context>>tempAt:`
and `tempAt:put:`, through which every reflective view of a frame reads (the tools have no view
of a value stack); the diagnostics
(`frame_context`, the unhandled error's frame list, `level0-bound`'s records) read frame records
only. Otherwise the slots are read only as part of the frame's region: Level 0's issue snapshot,
its acceptance's search for the deferred reference (D.5), its rewind (`level0_restore`) and broader
Level 0's recovery (ADR-028 D.4), which write the snapshot back. No materialisation falls between
an issue and its rewind: its four occasions are barriers that resolve every live slot first —
`thisContext` (E.1 row 8), a signal (row 9), a block's creation (row 11 with D.2) and
`contextSender`, a `ProcessState` primitive the gate stops — in the chain as well (ADR-028 I.1),
so a frame materialised at a rewind was materialised at its issue and its snapshot holds `nil`
there. A transaction's entry checkpoint keeps the stack's height, not its contents (ADR-019 C.4);
only `materialise` sets `Frame::context` and nothing resets it, and a context of a frame older
than an attempt is allocated outside the attempt's chunks (C.3), so an abort or a retry never
returns a frame to its cleared stack slots. Native frames, whose own temporaries the transaction,
family and access frames read at `base`, are never materialised. A callee's arguments are slots of
its caller's operand area, which the callee's return cuts off.

**The interpreter's path.** The fix adds one fill of `num_temps` words to `materialise`, which
already allocates the `Context` and makes 9 + `num_temps` initialising stores; no heap store and
no barrier. `exec.rs` and the stores (`write_temp`, `rt_set_slot`, the modes' paths) are
unchanged; in the shipped release builds of 79938907 and 9c04c176 (archives, target directories of
their own; SHA-256 0d7a10d9… and ed724799…) `step::<Plain>` sits at the same address with the same
7 296 bytes and the same instructions (external addresses aside), as do the other modes' steps,
`send_at::<Plain>` and `create_block`; `materialise` stays out of line, 1 148 bytes to 1 336.
G.3's guard rows, which read this mutator path apart, are WS-P9.1's.

**Tests.** `interp.rs`'s `materialising_a_frame_clears_the_stack_slots_its_temporaries_leave`
(the process's trace reaches no object through a temporary's old slot once the `Context`'s slot
is overwritten) and `run.rs`'s `a_materialised_frames_stack_slots_keep_nothing_alive` (end to end,
the reference executor and two workers: a `WeakArray`'s referent that only the old slot held is
cleared by `RuntimeDiagnostics collectGarbage`); both fail without the fix, the second printing
`#(false true)`. J.3's census test (`gc_census.rs`) counts steps, loads, stores and allocations,
not copied words, and a stack slot's store is none of them: no hand count of it changes.

**The reading** (untimed: one `gc-log` run of each sample and executor, no hold), rung 4a at one
cell, 1 024 B × 2 000 000 iterations at `--heap-limit 64M` (b = 130 words), beside rung 1's same
cell, the reference executor and 15 workers, `gc_costs`' doit text; `gc-log` binaries from
archives of 79938907 (8562f409…) and 9c04c176 (ac23adfe…), the image built by each (799cccac…,
the same). Every loop collection, 40 of 4a and 38 of rung 1 per executor:

| Commit | rung 1, words | rung 4a, words | 4a − rung 1 | WS-P8.0c's hand count |
|---|---:|---:|---:|---|
| 79938907 (before) | 1 629 451 | 1 629 672 | +221 | 22 + b + 69 |
| 9c04c176 (after) | 1 629 451 | 1 629 542 | +91 | 22 + 69 |

130 words fewer, b, in every one, under both executors. **Departure**: the brief's reading, rung
4a at one cell, in place of F item 1's rung 11 (its copied words not read here).

## Implementation notes of slice WS-R1P.1 (ADR-032 A, B, C, G.4; D94; 2026-11-12)

Built on branch `ws-r1p.1` from main 79938907, from the prototype of slice WS-P8.5 (51f5bec0).
Untimed throughout: no hold, no timed table (WS-P9.1 reads).

**What was built, by section.**

- *One collector* (A.2). `mt_heap::gc_par` is the shipped copy off Windows' reservation arm,
  `cfg(any(not(windows), feature = "zeroed-semispaces"))`. The arm,
  `cfg(all(windows, not(feature = "zeroed-semispaces")))`, keeps `Copier` (`mt_heap::copier`, moved
  out of `gc.rs` unchanged but for its word count) until WS-R1P.2, and compiles no copy thread.
  `Copier` is compiled for `cfg(test)`, for the never-shipped feature `copier-oracle` (`mt-heap`'s
  and `manytalk`'s) and for the arm; `HeapConfig::copy_threads` 0 selects it for every copy of a
  heap where it is compiled (`--gc-threads 0` in the oracle build). The serial steps both copies
  share — the ephemeron key's state, the symbol table's compaction, the weak pass — are one text
  in `gc.rs`. The save copies at one thread (`Cause::Save`, logged `requested`), and so does the
  load's relocation. With no helper a pointer object's slots are scanned whole, in copy order;
  pieces of 256 slots exist only to spread work over threads.
- *A.2's "to be verified"*: properties' `restore_at_a_different_base_is_identical_up_to_relocation`
  passes with the job at one thread doing both the save and the relocation, and so does every other
  heap-building test of `tests/properties.rs` with the heap's collections at 1, 4, 8 and 15 threads
  (`at_every_count`). The one-thread order is not Cheney's (A.1 item 1, as D94 question 1 accepted):
  the kernel image the build saves holds the same 159 084 objects as main's in 26 copy chunks
  against 25.
- *Work and termination* (A.3; minor finding 12). A private stack per thread, no lock; a donation
  deque per thread behind its own mutex, filled with the older half of the stack while another
  thread is idle and the deque is empty, a single range split in two; a busy thread takes its own
  deque back, then steals one range, then goes idle. **A departure in mechanism**, said here: the
  end is not decided by a count of idle threads and a check of every deque against a monotone
  counter of work handed out, but by one word, `generation << 32 | registered << 16 | busy`: a
  thief raises `busy` by a compare-and-swap refused at zero *before* it pops, an owner goes idle
  only with its own deque empty (only busy owners donate), and the phase ends when `busy` reaches
  zero, which nothing raises again; the leader then waits until every helper that registered has
  left. No look can be fooled by a hand-in and a pop (ADR-031 C.2's lesson), so no counter is
  needed. `mt-conformance/tests/copy_model.rs` checks it (below).
- *Labels' shared chunks* (A.4, N2). A label's open chunk is one word, `(start + 1) << 20 | used`;
  a thread takes an object's words by a compare-and-swap of `used` that never passes the chunk
  (the serial copy chunk, 65 536 words at the default reservation). A refill takes the label's
  mutex, carves a chunk off the to-space, and installs it by a compare-and-swap of the word, which
  fixes the old chunk's top (only claims race it); an object larger than the chunk, or whose tail
  the budget under a heap limit cannot pay, gets a chunk of its own, as in the serial copy. A
  labelled object's range is pushed as scan work once it is written. The oracle test reads the
  kept label's ranges at most one more than the oracle's at every thread count. *Since slice
  WS-R1P.10* (A.4's amendment) a copy with helpers claims a scan item's labelled objects in a
  batch and takes their words in blocks, `Job::label_block`: one compare-and-swap of `used` for
  the leading objects that fit, the refill installing the new chunk with as many as fit in it;
  one push of scan work a block. `label_target`, the one-thread path, is the block of one object.
- *The join and the chunk size* (A.4). A thread's committed chunk is
  `min(serial, max(serial ÷ k, L ÷ 16 384))`, at least 64 words, L the last copy's live words (the
  image's after the load); the threads' and the labels' ascending lists are merged k ways.
- *Exact counts* (C.3; minor finding 16). The heap keeps a logical threshold (`capacity_words`:
  the live words and the budget the rule placed above them), which the rule, the TLAB size
  (`chunk_words_for`) and the diagnostics read, and the index allocation compares with, the copy's
  top plus that budget, at most the reservation (`SharedHeap::place_threshold`). The rule is
  today's (`threshold_after`, until WS-R1P.3), reading the live words the copy counted; the load
  sets the logical threshold to `max(initial, 2L)`. `GcStats`' `words_copied` and
  `last_live_words` (`RuntimeDiagnostics collections`' `lastLiveWords`) are the copied words;
  `Copier` counts them too. **Under a heap limit** the threshold stays the absolute limit, today's
  hold: its collection points still move with the tails until WS-R1P.3 counts `--heap-fixed` from
  the copy's top (E.8).
- *Threads* (B, A.1, A.6, N6, M1). `HeapConfig::copy_threads` (1 by default) and
  `copy_threads_at_live_words` (32 MiB by default; 0 creates the threads with the heap). A
  collection offers k − 1 seats; the leader wakes, between opening the round and waiting for the
  workers, `min(created, k − 1 − stopped workers)` copy threads, so the stopped workers come first
  (B.3's order on macOS); the copy threads (`mt-copy-i`, 256 KiB stacks, `std::thread::park`) are
  created after the round of the first collection whose live words reach the mark, as many as
  `k − 1 − stopped workers`, and joined when the heap is dropped; a held idle worker's registered
  thread is unparked after the publish. The idle thread is registered at `attach`, at
  `Executor::run_worker`'s start and on the session's thread (`Session::over_with`); nothing is
  stored per idle entry. `--gc-threads N` (1 to 4 096) and `MANYTALK_GC_THREADS`, the option
  first, are read by `manytalk`'s session alone; `mt-heap` reads no environment variable. The test
  knob `MANYTALK_GC_EAGER=1` (the session's) sets the mark to 0.
- *The default thread count, until WS-R1P.4* (D.6): `min(available_parallelism − 1, 16)`, at least
  1: **15 on the release machine** (leader and 14 helpers). Below the 32 MiB mark the reference
  executor copies on its one worker, so the image's small heap and the suite run as before under
  `--reference`; the parallel executor's stopped workers copy from the first collection.
- *`gc-log`* records per collection the weak slots, ephemerons and Symbols cleared and, for the
  parallel copy, its threads, its steps and the busiest and idlest thread's words (`ParLog`);
  `threshold_after_words` is the logical threshold.

**The interpreter pays nothing: the proof, untimed** (A.1; the brief).

- `gc-census`: rungs 1 and 2 match their hand counts exactly, with no method lookup per
  iteration; rungs 4 and 10 match on execution's counts. *Amended (slice WS-MC1a, 2026-11-20; the
  integrator's ruling, in line with D75):* rung 1's lookups are bounded by its five sends an
  iteration and reported rather than forbidden: the method cache, direct-mapped by (ClassIndex,
  selector oop address), made two of its sends collide once WS-MC1a's corpus moved the layout —
  2 lookups an iteration, 87 lookup loads; execution's counts stay exact.
- The default build's `__TEXT,__text`, by normalised disassembly (addresses and immediates dropped,
  call targets by name; `objdump -d -C`), against main 79938907's: `mt_interp::exec::step::<M>` for
  every mode (`Plain`, `InAttempt`, `Level0`, `Level0Chain`, `Speculative`), `send_at::<M>` and the
  allocator's `reserve` and `open_chunk` are instruction for instruction main's; `alloc_with` holds
  248 instructions against 250, the same loads and stores in another register allocation and block
  order (the threshold's one acquire load as before). `park_if_requested` and the managed wait's
  wake hold the job slot's look, two relaxed loads per look, inside a stop only.
- **A finding on the way**: inline, `CopyThreads` moved `SharedHeap`'s `active` and `threshold` to
  offsets 256 and 264, past an acquire load's immediate (`LDAPUR`, at most 255), and `reserve` and
  `alloc_with` took an `add` before each of those loads; boxed, the offsets are 200 and 208 and the
  code is main's. A field added to `SharedHeap` can do this again.

**The census and the method cache** (the integrator's ruling of 2026-11-12, option 1, exact).
`gc_census`' J.3 test failed on rung 3 alone on the first build: 128 loads an iteration against 41.
The placement build's cache counters read 2 misses and 2 evictions an iteration (2 062 at 1 000
iterations, 6 062 at 3 000), and the same test passed under the `copier-oracle` build with
`MANYTALK_GC_THREADS=0` (the serial copy's layout for the load and every copy). A copy's layout
moves the selectors, and the method cache, direct-mapped and indexed by `selector.raw() >> 3`,
turns that into lookups at every send of a pair that share an entry: two of rung 3's loop sends do
in the job's one-thread layout. Under several copy threads the layout, and with it the lookups per
iteration, may change from one collection to the next. The census now counts a lookup that fills
the cache apart (`lookups`) with its loads (path `lookup`, `lookuploads`, never in `loads`), and
J.3's test asserts every rung exactly on execution's counts and reports the lookups (rung 3: 2
lookups and 87 loads an iteration; rungs 1 and 2 assert none). **For WS-P9.1** (G.3's layout
effects): the cache's conflicts are a layout effect of the mutator's time. **Open, for later**: an
index independent of addresses (ADR-026 B.5's simulations compared address- and hash-indexed
caches). The cache is not changed here.

**C.3's "to be verified": structures keyed by address.** Read in the runtime crates: the `IdTable`
(lookups; the save writes its pairs sorted by address, at one thread), the interpreter's `resized`
table (lookups, rekeyed after every collection), the boundary walk's visited set (membership), the
witness log's filters (direct-mapped by the object's address: a miss after a move makes a
duplicate, which the hit's comparison absorbs), and the method cache (direct-mapped by the
selector's address: hits and misses, the lookups above; restricted Level 0's summary byte and its
predictor record live at the cache's entry index). No iteration order of an address-keyed
structure reaches the program or the scheduler, but one lookup structure's *state* does: the method
cache's, through Level 0 (the amendment below).

**Question 2's scope, amended (the integrator's ruling, 2026-11-12).** D94 question 2 holds for the
flag-off reference executor: its collection points and traces repeat at any thread count (below).
Under the reference executor with a Level 0 form they did not. Conformance-LevelZero under
`--reference --level0`, `MANYTALK_GC_STRESS=1000`, seeds 1 to 300, one process per seed: main
79938907 run twice repeats all 300; the build at 1 against 15 copy threads (eager) agreed on 249
and differed on 51, in the words carved between two collections from about the 53rd of 63 (the
copied words equal) and, on seed 47, in a passing test's checkpoint trace
(`LevelZeroHashTest>>testACodeChangeDropsTheResultAtAcceptance`); under `--level0=broad` 254 agreed
and 46 differed, in the words carved alone. One seed at 15 threads, eight runs under load: seven
equal to one thread, one not. The cause is the layout, not a race: the oracle build at its two
deterministic one-thread layouts — `Copier`'s and the job's, the same rule — differed on seeds 12,
13, 16, 33 and 47. Restricted and broader Level 0 keep a method's summary byte and candidacy at
its method cache entry, direct-mapped by `selector.raw() >> 3`, so the sends a layout makes share
an entry decide when a method is reclassified and whether it is a candidate; the attempts change
the allocation and the schedule, never an outcome. **So under the reference executor with either
Level 0 form the session copies at one thread whatever `--gc-threads` says**
(`RuntimeOptions::copy_threads`; the option's help says so): the job's one-thread layout is the
same at every run, and a seed repeats (the test below). Flag-off, the reference executor copies
with threads, as decided. **Open, to lift the restriction**: a method cache index independent of
addresses, an interpreter change for the administrator to decide later, its cost on the send path to
be read (ADR-026 B.5's simulations compared address- and hash-indexed caches).

**The checks G.4 names for this slice.**

- *The model check* (`mt-conformance/tests/copy_model.rs`, `stateright`, run by `cargo test`): the
  job slot — publish, seat-taking, retract; three helpers, two seats, two rounds: 3 041 states —
  holds (no helper inside a freed job, at most the seats, no stuck state), and the phases' end —
  four threads, a budget of four items: 28 599 states — holds (no work left once the busy count is
  zero and it stays zero, the leader goes on after every helper left, no work lost). Eight seeded
  defects are each found: a load of the job before raising `users` and a retract that does not
  wait (U), seats unchecked (S), a pop before the busy count is raised, idle with its own deque, a
  raise at zero and a join at zero (E), a leader that does not wait for the helpers (D).
- *The oracle* (`mt_heap`'s `copy_tests`, the unit tests): one heap of 40 000 objects (sharing,
  cycles, objects of 600, 9 000 and 70 000 slots, bytes, words, weak objects of three treatments,
  ephemerons, values, IDs, a kept and a discarded attempt label) collected twice by `Copier` and
  by the job at 1, 4, 8 and 15 threads: the same objects and words copied, weak referents, values,
  ephemerons and discarded references cleared, the graph equal up to isomorphism with every ID,
  the same logical threshold; a workload whose space fills (120 000 allocations, 8 or more
  collections) collects at the same allocations at every count and under the oracle; the stopped
  workers take the seats, a held idle one unparked; the copy threads appear only past the mark. 40
  release runs of these tests passed.
- *The aligned comparison* (image level; the oracle build `copier-oracle` + `gc-log`,
  `MANYTALK_GC_THREADS=0` against the parallel copy at 1, 4, 8 and 15 threads, the copy threads
  with the heap, the reference executor; each collection's cause, words carved since the last
  — the first one's left out, as it holds the load's top —, words copied, weak slots, ephemerons
  and Symbols cleared): under `MANYTALK_GC_STRESS=10000` S (the suite, seed 1) equal over the 501
  collections the oracle repeats of 1 150 (818 606 577 words), F (the fixpoint) over all 2 900
  (5 814 566 444 words); without the stress, where the threshold places them, S equal over the
  143 the oracle repeats of 147 and F over all 55. The suite passed (1 727) and the fixpoint found
  0 differences in every run.
- *The determinism test* (C.3; minor finding 17): the stage gates' interleaving selection under
  the reference executor, seeds 1 to 300, each in its own process with `gc-log` and the results'
  checkpoint traces: main 79938907 run twice repeats all 300; the build at 1 and at 15 threads
  (eager) gives the same collections and the same results and traces on all 300 — no collection
  falls in those runs at the default threshold (18 900 traces), and 13 972 collections under
  `MANYTALK_GC_STRESS=1000`. The amended scope's test: Conformance-LevelZero under `--reference`
  with each Level 0 form, `MANYTALK_GC_STRESS=1000`, seeds 1 to 300, the build run twice asking
  for 15 copy threads: the same on all 300 under each form (18 902 and 30 099 collections, 2 400
  and 4 800 traces), every collection at one thread.
- *The image suite under both executors* (release build, the copy threads with the heap): 1 727
  passed, 0 failed, 130 skipped under the reference executor at 4, 8 and 15 threads and under the
  parallel executor at 15 workers, with and without the eager threads; under
  `MANYTALK_GC_STRESS=2000` at 15 workers (5 175 collections, 5 168 of them copied by 15 threads)
  and under the reference executor at 15 threads (5 263 collections, 5 255 by 15). G.4's
  prerequisite, H's "(main's race)", `ToolSessionTest>>testClosesABusyActorWhoseTurnThenSettles`
  under `--parallel`, is done by slice WS-K16 (main 4301d012), onto which this branch is rebased
  for its final `scripts/check.sh`.
- *The weak, ephemeron and symbol-table behaviour*: the oracle test's counts, `tests/properties.rs`'
  weak, ephemeron and symbol-table tests at every count, and the aligned comparison's per-collection
  counts.

**The smoke** (untimed, one run each, under the measuring lock; no timing read). Rung 10 through
main's bench (`gc_costs --only ladder --grid a10`, the reference executor and 15 workers, the
copy's default 15 threads): every cell ran, and all 62 loop collections of its churn and its
unchanged control copied WS-P8.0e's hand count — forked, 19 359 525, 72 491 914 and 143 335 098
words for the churn over 128 MiB, 512 MiB and 1 GiB and its controls 23 or 24 words fewer; in the
doit's frame the churn its control plus 24 —, the reference executor's loop collections copied by
15 threads (the copy threads past the 32 MiB mark). The same churn, this slice's own text of the
sample, under the reference executor and at 1, 4, 8 and 15 workers: every loop collection copies
the same words at every count (19 359 408, 72 491 796 and 143 334 980), at 15 threads each. S (the
suite, seed 1) at 1, 4, 8 and 15 workers: 1 727 passed, 143 to 151 collections, each copied by as
many threads as workers (the image's heap lies below the mark, so no copy thread is made); F (the
fixpoint) at the same counts: 0 differences, 55 to 57 collections, 56 of 57 at 15 threads at 15
workers.

**Findings** besides the above. The census unit test
`initialising_ageing_and_the_collectors_exclusion` fails when `mt-heap`'s whole library suite runs
with `gc-census` (another test's collection rebuilds the census's global record of births); alone,
as `scripts/check.sh` runs it, it passes. Older than this slice; not fixed.

**Left for the slices after.** WS-R1P.2: the job on the reservation arm (one thread first, then the
copy threads), `copy_bound`'s count of tails, `Copier` out of the shipped build. WS-R1P.3: the
heap rule, the reference executor's step counter and κ, `--heap-fixed` counted from the copy's
top (the limit's collection points still follow the tails), the ceiling and `--heap-limit`'s
meaning, `SPACE_STRIDE`, the fallible reservation, the to-space touched ahead. WS-R1P.4: the
count-up and the break-even V₀, the count per collection, placement and QoS, the observer, the
foreign functions; until then every collection offers the same k − 1 seats however small.

**G.4's independent review and its fixes (2026-11-12, 02:39).** The review of b07c16b3 found no
blocking finding, one major and seven minor ones; each was checked against the code and fixed or
recorded here.

- *M1, a panic inside a parallel phase hung instead of failing*: the panicking thread never lowered
  the job slot's `users`, the other threads' waits (the idle wait, a claimed header's, the
  leader's wait for `left`) never looked at the job's end, so the retract waited for ever and the
  copy threads' round never ended (the review's probe: at 4 and 15 threads the collection never
  returned). **The policy now**: a panic inside a copy with helpers aborts the process, on the
  leader and on every helper, with a message naming the panic (`gc_par::or_abort`): the from-space
  is partly forwarded, so nothing can resume or undo the collection. A copy at one thread unwinds
  as the serial copy's did, and the copy threads' round ends on any unwinding of the leader
  (`WokenRound`). The probe is a test (`copy_tests`): a child process per count, at 4 and 15
  threads, ends by `SIGABRT` with the message, and at one thread the panic unwinds.
- *m1, one phase modelled*: `copy_model.rs` adds a model of consecutive phases with stale helpers
  — `left` reset per phase, the hand-in before the count, the exit when the job is finished, the
  registration by a compare-and-swap of the word read —, 2 294 states, its properties (no
  registration in an ended phase, the leader goes on after every helper of the phase handed in, no
  stuck state) holding, and a seeded defect for each: `left` never reset and a hand-in after the
  count (both break the hand-in property), no exit (stuck), a registration by an add on a stale
  reading (a revived phase). Twelve seeded defects in all, each found.
- *m2, a leader copying alone used the many-thread layout* (69 chunks against 5 on the review's
  synthetic heap below the mark): a round's copy takes at most the leader, its stopped workers and
  the copy threads it woke (`Heap::lead`), so a leader with no helper copies at one thread's
  chunk. The kernel image's chunk count was not re-checked after the fix.
- *m3, the to-space could run out without a heap limit*: every copy now pays its chunks' tails
  from the budget the heap limit's copy had (the reservation less the from-space's carved words),
  so no interleaving of threads and labels carves past the reservation; anything else that fails
  there aborts with M1's message. **An older limit, recorded**: the serial `Copier` without a heap
  limit has no budget and ran out in the review with about 300 kept labels (a full copy chunk per
  label) in a small reservation; it is the tests' oracle and the reservation arm's copy until
  WS-R1P.2, which ports the budget with the job.
- *m4, the claim's first load of a header was relaxed*: now acquire. Relaxed was sound — no thread
  reads a copy through an address it loaded during a phase; each object is scanned by the thread
  that copied it or got its range through a deque's mutex — but acquire keeps it so if that
  changes. Its cost on the copy loop is not read here (no timing in this slice; WS-P9.1).
- *m5*: the label word's bounds are asserted for every copy (the chunk below `2^20` words, the
  reservation below `2^44`).
- *m6*: `GcStats::last_copy_threads` and `gc-log`'s `threads=` count the threads that copied an
  object, not the seats taken.
- *m7, woken copy threads spin through the whole stop* (their look at the slot, 256 spins then a
  yield, until the round ends, also while the leader traces roots and runs the serial steps):
  unchanged; **a reading for WS-P9.1** (`idle` and `oversubscribed` rows, G.2).

After the fixes: the oracle tests and `tests/properties.rs` at every count, 20 release runs of the
oracle tests, the model check and `scripts/check.sh` pass (the hand-back's commit). The re-check
added m8: the abort's message is written by a write that cannot panic (`eprintln!` panics on a
closed standard error, which would unwind out of the abort and bring the hang back); the abort
test also runs a child whose standard error is closed.

## Implementation notes of slice WS-R1P.3 (ADR-032 E, F item 3; D94; 2026-11-12)

Built on branch `ws-r1p.3` from main 5ba8cbda, with WS-R1P.4's `mt_platform::physical_memory` and
give-back wrappers (`give_back`, `take_back`, `Reservation::decommit_from`) taken from its branch
(the integrator's split of 2026-11-12: WS-R1P.4 the foreign functions, this slice their calls and
the heap's safety argument). Untimed throughout: no hold, no timed table (WS-P9.1 reads).

**What was built, by section.**

- *The rule* (E.1 to E.5; `mt_heap::rule`). `Rule::after` takes each collection's readings — the
  cause, L the copied words, A the from-space's top at the start less the last copy's top, P, M —
  and answers B: r̂ the mean of the last three full intervals (a requested collection inside one
  adds its A and M to it, E.4), ĉ the median of the last three collections (of those so far before
  three exist, E.5), s* = 2.5 %, B* = r̂ × ĉL × 39, B = max(B*, max(L, initial − L)), a smaller B
  taken only after four full intervals in a row read below 1 % in pauses with no growth among
  them and then at most halved (E.3), a requested collection's B the last one raised to the floor,
  and last min(B, bound − L). The next collection is placed at the copy's top plus B
  (`SharedHeap::place_threshold`, E.6 (4)); `gc-log`'s `threshold_after_words` is L + B. Today's
  space branch, `busy` and the cap of the initial threshold per worker are gone (E.6 (1) to (3)).
  The image's load keeps today's threshold, max(capacity, 2L) at most the bound (E.5), and starts
  the rule's clock there. The rule's state is boxed in `SharedHeap` (`gc::RuleCell`), so that the
  allocation path's fields keep their offsets: a test asserts `active` and `threshold` lie within
  an acquire load's immediate (WS-R1P.1's finding).
- *The clock* (E.7, C.5). `HeapConfig::clock`: `Steps` under the reference executor, where the
  executor's `run_quanta` adds each quantum's steps once (`SharedHeap::add_steps`, a load of the
  clock and, under it, one relaxed add; nothing per step) and P is κL, κ = 0.11; `Wall` under the
  parallel executor; **`Off`, the library's default**: the floor and the bound alone, and no
  shrinking, since no share is read. *A departure in scope*, said here: `HeapConfig::default()`
  is every `cargo test` heap's and the image builder's; under a wall clock their collection points
  would follow the machine's timing, and no executor adds steps there, so they keep a clock-free
  rule, the session choosing the clock (as it chooses the copy threads, D.4).
- *The ceiling and the options* (E.8). `HeapConfig::ceiling_words` (the heap's memory over both
  semispaces; the threshold's bound half of it; `HeapConfig::with_ceiling` reserves the ceiling
  per semispace) and `HeapConfig::fixed_words` (`HeapConfig::fixed`, today's hold) replace
  `limit_words`. The session's default ceiling is a quarter of `mt_platform::physical_memory()`
  (32 GiB on the release machine: a 16 GiB threshold bound, 32 GiB reserved per semispace), 4 GiB
  where nothing answers, at most half the stride. `--heap-limit SIZE` is the ceiling, below
  4096G; `--heap-fixed SIZE` the hold, below 2048G, counted from the copy's top: its logical
  threshold SIZE, B = SIZE − L, and allocation after a collection bounded at the copy's top plus
  SIZE − L, so out of memory falls when L and the words carved since reach SIZE (M3); under a
  ceiling the same with the bound. Both options together are a usage error, whichever comes
  second; so is either one below the image, named in its unit (`ImageError::BelowHeapLimit`:
  twice the image for a ceiling). Under Windows' `--zeroed-semispaces` the reservation stays 2 GiB
  a semispace and the ceiling at most that; `--heap-limit` above 2G with it is refused (N3). The
  serial `Copier`'s tail budget applies under either option, as it did under the limit.
- *The address space* (E.9). `SPACE_STRIDE` is 2⁴², its shift `SPACE_SHIFT` derived
  (`trailing_zeros`) in `locate`; the image format (1) and the runtime layout (10) are unchanged.
  The reservation is fallible: `space::try_zeroed_words` allocates through
  `std::alloc::alloc_zeroed` and answers `None` on a null; Windows' `Reservation` refusal and the
  measuring builds' allocations answer it too; `SharedHeap::try_new` reports
  `ReservationRefused`, `Heap::load_configured` `ImageError::ReservationRefused`, and the session
  makes a refused `--heap-limit` or `--heap-fixed` a usage error naming the refusal and halves a
  refused default down to 2 GiB, saying the lowered ceiling once a process.
- *The work between rounds* (E.3, F item 3, M2; `mt_heap`'s `background`). A collection's leader
  plans it inside its round (`plan_pages`) and posts it before the round closes; copy thread 0
  runs it after the release; a leader cancels and joins it once it holds the lead, before it opens
  a collection's round (`Heap::lead`), and the heap's drop before its spaces are freed. *Touched
  ahead*: when the next copy's expected extent — L, grown as the last two collections read L
  grow, and the tails (a copy chunk a copying thread and one more), at most the threshold and its
  tails — passes what the idle semispace has had touched by 1 MiB or more, the thread touches the
  rest in slices of 256 KiB, after taking back what a give-back left there (`take_back`). *Given
  back*: a shrink that lowers the threshold's high-water mark (an index) by a quarter and 64 MiB
  marks both semispaces; the idle one's pages above the new threshold and the tails are given back
  at once, in slices of 2 MiB from the top down, the other's after the next flip (E.3). What each
  semispace has had touched is a mark per semispace — the highest top a copy or the mutators
  reached, the touches, lowered by a give-back.
- *Who runs it when no copy thread exists* (WS-R1P.4's question through the integrator): copy
  thread 0, created on demand after the round through `CopyThreads::ensure(1)`, so also at
  `--gc-threads 1` or a knee of 1; such a thread takes no seat, since a round wakes the copy
  threads its k − 1 seats need. On Windows' reservation arm, whose copy is serial until WS-R1P.2,
  the copy threads take no seat at all (`copy_threads_wanted` answers 0 there), so the thread the
  work creates never spins in a round.

**Departures in mechanism.**

- *The touch is a compare-and-swap of a word with its own value*, not F item 3's "atomic add of
  zero": LLVM lowers an idempotent read-modify-write (`fetch_add(0)`, `fetch_or(0)`) to a fenced
  load on x86-64, which faults the page in for reading only; the zero page a read fault maps would
  still fault on the copy's first store. The compare-and-swap writes, changes no value and loses no
  concurrent store. The property F item 3 asks for holds.
- *The give-back's trigger is per semispace*: E.3's "pages of the idle semispace above the new
  bound and its tails ... and the active one's after the next flip", with a mark of what each has
  had touched, so that nothing above what a semispace ever touched is advised.
- *The pre-touch's trigger* is the expected extent past the touched mark rather than "a collection
  that raised the threshold's high-water mark": the same collections in practice (the idle
  semispace's mark is what its last copy and its mutators reached), and the first collections
  after a load, which E.5 says pre-touch makes rare, are covered too.

**Its safety argument** (E.3; ADR-007's note of this date). `Space::give_back` is `unsafe`: the
words are the idle semispace's, above its bump pointer, and until a carve or a commit takes them
again no view of them is used, nothing stores into them, carves or commits the space, and it is
not freed. The heap keeps that: mutators carve and store into the active semispace alone; only a
collection's copy carves the idle one, inside a round, which the leader opens only after it has
cancelled and joined the work; no view of the idle semispace outlives an operation; the heap's
drop joins the work before its fields drop. On Windows the call is `Reservation::decommit_from`,
which refuses carved words above its bytes and lowers the committed prefix first; the comments of
`carved_words`, `committed_words`, the `committed` field and the type say so. Off Windows it is
`madvise`, whose words read their value or zero afterwards; nothing reads them before a copy
writes them. `take_back` changes no value and runs on the same thread before a touch.

**The checks.**

- *Unit tests* (`mt_heap::rule`): growth taken at once at B*; the floor, twice the live words and
  the initial threshold; the bound; shrinking after four quiet intervals, at most halving, never
  below the floor, an interval at 1 % or more counting again; requested collections kept out of
  the rate and not cutting an interval; the first collections' median so far; counts with κ (rung
  10's 2.08 words a step give 8.94 L). `lib.rs`: `busy` gone, the floor against today's doubling,
  `--heap-fixed` held at 1 and 15 workers and bounding allocation, a ceiling's arithmetic and
  bound, the tail budget near the fixed heap, the load under each option and its usage errors,
  the allocation path's offsets, the touch ahead, a quiet heap's shrink and give-back
  (`madvise` read on the release machine), the work cancelled and joined; `space.rs`: a refused
  reservation answers `None`. The session: the halving of a refused default (an injected refusal).
  `heap_limit.rs`: every case of slice WS-K15 under `--heap-fixed 32M` and under `--heap-limit
  64M` (the same 32 MiB bound), a ceiling of 64 GiB opening and a refusal never an abort.
- *C.3's determinism test, extended* (`copy_tests`): under the rule on counts, its budget past the
  floor, and under a fixed heap, collections fall at the same allocations at 1, 4, 8 and 15
  threads and under the oracle. At the image level, the stage gates' interleaving selection under
  the reference executor, seeds 1 to 300, each in its own process with `gc-log` (WS-R1P.1's
  procedure): main 5ba8cbda run twice repeats all 300; the build at 1 and at 15 copy threads
  (eager) gives the same collections and the same results and traces on all 300 under the rule at
  the default ceiling (no collection falls; 18 900 traces), under `--heap-limit 32M` (600
  collections) and under `--heap-fixed 16M` (600), and under `MANYTALK_GC_STRESS=1000` in each of
  the three (13 972 collections each). Allocation-heavy doits whose budget passes the
  floor under counts — rung 1's buffer loop (B 14.31 L, 12 collections) and rung 10's churn over
  128 MiB (8.20 L) — repeat the same collections at 1 and 15 threads, twice each.
- *E.6's predictions*, one untimed `gc-log` run each on the release machine (the default heap:
  the rule, the default ceiling, 15 copy threads; rung 10 with a requested collection after its
  loop):

| Sample | E.6's prediction | Read |
|---|---|---|
| Rung 10, 128 MiB, 15 workers | B ≈ 1.27 L, about 12 loop collections | B 1.00 to 1.60 L, 10 loop collections |
| Rung 10, 512 MiB, 15 workers | B ≈ 1.14 L, about 4 | B 1.00 to 1.18 L, 4 |
| Rung 10, 1 GiB, 15 workers | B = L (the floor), about 2 | B = L, 2 |
| Rung 10, 128 MiB, reference | B ≈ 8.9 L, one loop collection | **3**: B 5.91, 6.93, 8.20 L |
| Rung 10, 512 MiB, reference | no loop collection | **1**: the setup left B = 1.42 L; 5.81 L after it |
| Rung 10, 1 GiB, reference | none; the threshold about 10 L (10.7 GiB) | none; the threshold **5.41 L (5.9 GiB)** |
| Rung 11, reference (S, T1 to T5, F, F1) | the floor at every program | the floor (B 1.00 to 1.17 L) but **T3, B 1.20 to 1.23 L**; F at most 45.9 MiB, twice its 22.9 |
| Rung 11, 15 workers | the floor; F about twice its survivors | the floor (1.00 to 1.11 L) but **F, B up to 3.26 L** (69.2 MiB) |

  *Where they differ.* (1) The reference executor's rung 10: E.2's r̂ is the mean of the last three
  full intervals, and the setup's intervals — building the retained heap, fewer words a step than
  the loop's 2.08 — stay in it for the loop's first collections; the setup's requested collection
  keeps the budget its last full collection set (E.4). E.6 took the loop's rate alone. So the
  128 MiB heap collects three times in its loop, the 512 MiB heap once, and the 1 GiB heap's
  threshold is about half the predicted one; its pause number, as question 14 decided, is read
  from the collection it requests after its loop (copied by 15 threads in this run), never passed
  by the run's length. (2) Rung 11's T3 at the reference executor and F at 15 workers pass the
  floor: the rule's A is the words carved — the TLAB tails and allocation outside the steps
  included —, so T3 read about 0.28 words a step where the census counted 0.21 (E.6's r̂κ39 0.90
  becomes about 1.2); at 15 workers r̂ counts fifteen workers' carved words over the wall time and
  ĉ on a 13 to 22 MiB heap carries the per-collection fixed costs (A.5). Both stay below the
  share s*, which WS-P9.1 reads. (3) Against today's rule the floor collects more often, as E.6
  said: F 124 collections at the reference executor (main 55) and 89 at 15 workers (main 41), S's
  full collections 46 and 48.

**E.9's "to be verified".** On the release machine no ceiling the parser admits is refused:
`--heap-limit 4095G` (two semispaces of 4 095 GiB of address space) opens and runs, so the
refusal is checked by a reservation past every address space (`try_zeroed_words` of 2⁵⁸ bytes
answers `None`, no abort) and the halving by the session's test with an injected refusal (32 GiB
refused down to 4 GiB: three halvings, said once; a refusal at 2 GiB answered as the error).
Linux's overcommit heuristic, where E.9 expects a refusal of a ceiling past memory and swap, is
not read in this round (no remote machine); WS-P9.2's runs there meet it.

**For WS-R1P.2 on Windows.** Compiled and clippy-clean for both Windows targets, not run: the
reservation's refusal answered (`Reservation::with_commit_limit`'s error, no longer
`handle_alloc_error`); the touch's commit before it (`Space::touch`: `commit_to`); the give-back
through `decommit_from` from the top down and its recommit by the next carve or the copy's commit
ahead; the default ceiling from `GlobalMemoryStatusEx`; `--zeroed-semispaces` at 2 GiB and the
refusal of a larger `--heap-limit` with it; `copy_threads_wanted`'s 0 on the arm, to lift when the
arm runs the job; `copy_bound`'s count of a parallel copy's tails. `lib.rs`'s
`a_quiet_heap_shrinks_and_gives_its_pages_back` and `heap_limit.rs` are the tests to run there.

**The review's three minor findings (an independent review of dffe8263, 2026-11-12), fixed.**

- *m1, a panic in the work between rounds* left the task running, so the next collection's leader
  and the heap's drop would have waited for ever: the task now runs under A.3's abort policy, its
  own message naming the work between rounds (`background`'s `or_abort`: `gc_par::or_abort`'s
  speaks of a copy's forwarded from-space); a child-process test reads the abort and the message.
- *m2, the marks kept by the plan*: what each semispace had touched and given back was set when
  the work was planned, so a cancelled touch left marks above what was done and the copy could
  write given-back pages before a take-back. A task is now a list of steps — take back, touch,
  give back —, each recording how far it got when it ends, done or cancelled; the next
  collection's leader, after its cancellation and join, keeps the marks by those records, then by
  what its copy and the mutators reached. The active semispace's given-back pages below the
  threshold and its tails — which a copy past the expected extent wrote, and its mutators will
  carve — are taken back first by the next task. A copy can still write a given-back page before
  its take-back (a growth past the touch ahead); `madvise`'s pages keep what is stored after the
  call, and the take-back follows between rounds.
- *m3, `--zeroed-semispaces` with `--heap-fixed`* committed four times the fixed heap at once: a
  fixed heap above 1 GiB is refused with the switch, as a ceiling above 2 GiB is, either option
  first (a Windows-only CLI test).

## Implementation notes of slice WS-R1P.4 (ADR-032 D; D94; 2026-11-12)

Built on branch `ws-r1p.4` from main 5ba8cbda, 2026-11-12 03:36 to 04:20 CET, rebased onto main
4779c28a (WS-R1P.3), reworked for D95 from 06:00, paused at 06:16 and resumed at 23:14 (rebased onto
main 04484c9e, D95's 10 ms), finished on 2026-11-13 from 04:41 for D96 and D97 (rebased onto main
e283d45b; the last part below, "D96, D97 and the defect"). Untimed throughout: no hold, no timed
table; the readings below are untimed runs on the release machine and, the machine not held quiet,
on the administrator's Linux machine, WS-P9.1's and WS-P9.2's to read properly.

**The foreign functions** (D.8; question 13 "all"), each in `mt-platform` behind a safe wrapper,
each optional — where a call fails, the wrapper answers D.8's `std`-only fallback (ADR-007's note
of 2026-11-12, ADR-024 B.0's amendment):

| Wrapper | macOS | Linux | Windows | Fallback |
|---|---|---|---|---|
| `physical_memory`, `memory` | `sysctlbyname("hw.memsize")` | `/proc/meminfo`, the cgroup's `memory.max` (v2, the group and its parents) or `memory.limit_in_bytes` (v1), as files | `GlobalMemoryStatusEx`, the Job Object's process or job limit (`QueryInformationJobObject`) | macOS `/usr/sbin/sysctl -n` as a process; else `None`, the caller's fixed 4 GiB |
| `topology` | `hw.physicalcpu` (`hw.perflevel0.physicalcpu` until the review's m3) | `/sys/devices/system/cpu` and `Cpus_allowed_list`, as files | `GetLogicalProcessorInformationEx(RelationAll)`, else `GetActiveProcessorCount(ALL_PROCESSOR_GROUPS)` | `available_parallelism`'s processors, unpinnable |
| `ThreadPlacement` | `pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE)` on the thread | `sched_setaffinity` of the thread | `SetThreadGroupAffinity` through the `JoinHandle`'s handle, either group | the thread where the system puts it (counted as refused) |
| `give_back`, `take_back` | `madvise` `MADV_FREE_REUSABLE`, `MADV_FREE_REUSE` | `madvise` `MADV_DONTNEED` | — | 0 bytes given back, the pages kept |
| `Reservation::decommit_from` | — | — | `VirtualFree` with `MEM_DECOMMIT` | the error; the pages stay committed |

`physical_memory()` came first (3cb81d8b) and the give-back's wrappers second (5fd8069c), both
taken by WS-R1P.3, which owns the heap's argument for the decommit (`unsafe fn`, its contract in
its rustdoc: no slice lent over the words above the bound is used and no other thread commits or
carves until they are committed again) and the give-back's use (E.3; the integrator's split).
`mt-heap` and `manytalk` depend on `mt-platform` on every platform. **The Linux module is compiled
where it runs**: the release machine has no Linux target installed, so `linux.rs`
(`sched_setaffinity`) and the file reads were type-checked and linted here in a scratch copy of the
crate with the macOS and Linux `cfg`s swapped, then built, linted and tested on the administrator's
Linux machine (below); the parsers they lean on — CPU lists, `/sys`'s cores and L3 slices under an
allowed list, `/proc/meminfo`, the cgroup files, and Windows' processor records over two groups —
are portable and tested on fixtures here.

**The count-up as the administrator's D95 orders it** (D.4; `mt_heap::count_up`,
`RuntimeOptions::copy_setting`). The administrator, 2026-11-12 06:00: "I did not really fix a floor
of 15 threads. What I said was that determining the minimum size for applying any paralellism needs
to be determined first and the spin-up has to happen with that size. If this is really 64 KiB on the
Mac than we may need to refine: a value beyond the cache size." And 06:03: "We can raise the budet
for the tune-in to 10ms. No problem." (A floor of 15, which the integrator had asked for on a
misreading of D94's question 5, was built and dropped before the merge; nothing of it remains.)
At every start of `run`, `test`, `serve` and `verify --fixpoint`, before the image loads: the
topology read, a `CopyPool` placed as the placement says, then on a scratch heap of its own (a
base two strides above the default heap's):

- *First V₀*: sizes from 64 KiB doubling to 4 MiB; at each, the idle semispace's pages touched
  (`Space::touch`), then three runs at one thread and three at two, interleaved, the medians
  compared; the first size where two copy in less than 90 % of one's time is V₀, as the words the
  copy copied (the graph grows by whole trees, a little past the size asked). No winner by 4 MiB
  sets V₀ to 4 MiB and the knee to 1.
- *Then the knee, on a copy beyond the cache*: the copy is max(V₀, the largest cache the machine
  reports and a quarter more — `Topology::cache_bytes`: on macOS the larger of `hw.l3cachesize`
  and the performance cores' L2, `hw.perflevel0.l2cachesize`, 16 MiB on the release machine, so
  20 MiB copied; on Linux `/sys`'s largest cache level of the first processor; on Windows the
  processor records' largest cache; 32 MiB assumed where none is reported), so that its two
  semispaces, two and a half times the cache, cannot stay in it. Its steps double from two
  threads — 2, 4, 8, 15 on the release machine, 2, 4, 8, 16, 32, 63 on a 64-core Threadripper —,
  two the baseline since V₀ found two beating one on a smaller copy (one thread is not read
  here: at 20 MiB it alone took 6 to 8 ms); **a step gains when its rate passes the best so far
  by 5 %, and the first that does not ends the count-up** (D.4's "two steps in a row" read for
  steps that double). The steps' copy is not touched ahead (its touch took about 0.85 ms), so the
  step of two pays about 0.45 ms of first touch, some 12 % of it, which favours the step of four
  as much.
- *The budget*: 100 ms of wall time since D97 (10 ms until then, the readings of this paragraph
  and the next two taken under it) from the scratch heap's creation, threads included (D.4's 5
  amended by the administrator's 06:03); looked at before each sweep size, before the knee's copy
  and each step, and once a tree while the graph grows; the last step that gained is kept, and two
  when it ran out after V₀ and before a step (D.6's count since the integrator's ruling of
  2026-11-13, below). A step that starts within the budget runs to its end.
- *The scratch graph* (the mix a judgement): trees of about 80 pointer objects of 2 to 8 slots,
  built level by level, four pages of 1 000 slots among each tree's leaves, a page referring to an
  earlier tree every 64th slot, `nil` between: about 87 % of the words in pages, so that 20 MiB
  builds in about 2.2 ms (6 ms with the small objects alone; the copy reads alike, 6.3 against
  8.3 ms at one thread and scaling to 15 threads either way); the trees' roots are the heap's
  roots. A first graph built by popping the most recent unlinked objects made a chain, and the
  copy did not scale past two threads; a mix with the pages as roots spent about 10 % of the copy
  in the leader's roots step.
- *Threads*: a step creates its copy threads when the count-up reaches it (`CopyThreads::ensure`,
  placed at each thread's start, on Windows through its handle just after its creation); the knee's
  `knee − 1` stay, the others end (`retire_from`), and the pool is lent to the heap the image's
  load makes (`CopyPool::lend`, thread-local for the load's call, so `mt-boot`'s open path is
  unchanged); `SharedHeap`'s `copiers` is an `Arc` for it (the same size and place, so the
  allocation path's offsets are unchanged).
- *The floor and cap* (D.6): 1 and the cores less one, held in `CountUpPlan`, no fixed floor (D95);
  the grids read them.
- *When it does not run*: under `--gc-threads` or a usable `MANYTALK_GC_THREADS` (the count given,
  the copy threads created after the first collection past 32 MiB live, B.4); under the reference
  executor with a Level 0 form (one thread, as WS-R1P.1 built); on a machine where D.6's count is 1;
  on Windows' reservation arm until WS-R1P.2 (`mt_heap::PARALLEL_COPY`, removed by WS-R1P.2,
  whose arm counts up). A refused scratch heap takes D.6's fallback, placed `spread`, and since
  2026-11-13 so do one core, a copy beyond the cache over its bounds and a budget spent before
  the knee's first step (the review's findings, below).

*V₀ re-examined* (D95's "if this is really 64 KiB"; one untimed experiment of the mix above, five
runs a size, the medians): two threads against one read 0.92 at 71 KiB, 0.76 at 143 KiB and
286 KiB, 0.68 at 537 KiB and 0.57 at 1 MiB with the caches warm, and 0.90, 0.76, 0.75, 0.71 and
0.69 after streaming 128 MiB through the caches before each run. So **64 KiB does not quite hold**:
at 71 KiB two threads gain 8 to 10 %, at the criterion's edge; from about 128 KiB on they gain a
quarter, whether or not the copy's data is in the caches — a small copy is bound by the copy's
fixed costs (the job published, a thread woken, the phases' ends), not by memory. An earlier mix of
small objects alone read 1.00 at 78 KiB and 0.91 cold at 131 KiB, 0.62 at 268 KiB. The prelude
reads V₀ as 72 or 143 KiB (below).

*The release machine, untimed* (20 starts in a row of the release build of 852f0d95, the machine
at 7 % CPU): **the count-up took 10.09 to 10.93 ms** (its last step starting within the 10 ms and
ending past them), **V₀ 143 KiB** (18 367 words; 16 starts) **or 72 KiB** (9 198 words; 4 starts),
**the knee 8** (16 starts, ended `#knee`) **or 15** (4 starts, `#cores`); the 20 MiB copy (2 623 356
words) read 3.55 to 3.73 ms at two threads, 1.70 to 1.91 at four, 1.10 to 1.59 at eight and 1.18 to
1.52 at fifteen: beyond the cache the copy scales to eight and about holds to fifteen, where the
2 MiB cached copy of the first build stopped at four. **The start as a whole** (`run --eval nil`,
20 starts interleaved): 26.81 ms median with the count-up against 13.28 ms under `--gc-threads 15`,
so about 13.5 ms: the count-up's 10.6 ms and about 3 ms more after it — the release of the scratch
heap's memory paid by the image's load, as the first build's bounded look found (leaking the
scratch heap removed most of it then); not changed here, a lever for WS-P9.1. A debug binary's
count-up reaches the budget before its first step and keeps two threads.

*The budget against the steps on the release machine* (from 23:25; a scratch copy of the build at
50a4553b printing each phase, 20 starts, the machine at about 25 % CPU from other work; untimed):
the sweep ended at 0.2 to 0.5 ms, the 20 MiB graph was built by 2.4 to 2.8 ms, the step of two took
3.62 to 3.78 ms (ending at 6.1 to 6.6), four 1.70 to 1.75, eight 1.09 to 1.48 and fifteen 1.07 to
1.40, the step of fifteen starting at 9.0 to 9.7 ms; the count-up ended at **10.24 to 11.19 ms
(median 10.59), past its 10 ms in all 20 starts**, the scratch heap's release 0.01 to 0.10 ms of it.
The overrun is the last step's, which a look at the budget before each step cannot see. Three stop
rules tried in the same copy, 20 starts each, interleaved: a step started only when the last step's
pause still fits — never over (6.35 to 9.25 ms), but the step of four, predicted at the step of
two's 3.7 ms, was refused in 9 of 20 starts, which kept two threads; that pause scaled by the
threads (a step that scales) — over in 17 of 20; a step gaining less than 25 % ending the count-up
(the integrator's example) — over in 20 of 20, since the step of eight gains 15 to 60 % over four
and the step of fifteen is still read. With the budget lifted the knee was **8 at 16, 20, 64 and
128 MiB alike** (five starts each; at 128 MiB the steps 24.6 to 25.0, 10.7 to 11.1, 5.8 to 6.1 and
5.9 to 7.3 ms): fifteen threads never beat eight by 5 % on this mix, so the copy's size does not
move the knee here. At 16 MiB, the cache's own size (its two semispaces twice the L2), the four
steps fit: 8.68 to 9.21 ms. So on the release machine **the count-up comes inside its budget by not
reading the cap's step or by a copy of the cache's size, not by a stop rule on the gain**; which, or
a bound of the budget and one step (at most 1.2 ms here), is the integrator's to say. Unchanged
here.

*The knee and the mix*: WS-P8.5's prototype copied the counted 1 GiB churn in 54.5 ms with eight
workers and within 50 ms with fifteen (D93), while this mix's knee is 8 at every size read: its
words lie 87 % in pages of 1 000 slots, a copy bound by bandwidth sooner than heaps of small
objects. Should WS-P9.1's grid find fifteen better on rung 10's heaps (question 5's check, within
10 % of the grid's best), the mix is the lever, at the cost of its build time (about 6 ms for 20 MiB
with few pages, above).

*The administrator's Linux machine* (2026-11-12 23:19 to 23:28; builds, lint and tests on a clone of
the branch at d299637a and 50a4553b; the count-up's own readings untimed, the machine not held
quiet): `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test -p mt-heap`
passed (73, 35 and 1); `cargo test -p mt-platform` failed twice in `give_back`'s granules — `last -
first` computed before the comparison underflowed for a slice holding no 64 KiB boundary, which that
machine's allocator gives and the release machine's had not —, fixed (50a4553b, with a leg that
fails without the fix on the release machine too), then 15 passed. `topology()` read `/sys`: 64
cores and 128 processors, eight slices of eight cores, each core's siblings N and N + 64,
`cache_bytes` 32 MiB (so a 40 MiB copy), the process allowed 0-127; `physical_memory()` 876.6 GiB,
no cgroup limit; fifteen threads pinned by `sched_setaffinity` in each order, every one where the
order said (compact 0 to 14; spread 0, 8, …, 56, then 1, 9, …). **The count-up there ends by its
budget before its first step, in every start**: knee 2, V₀ 143 KiB (72 once), 11.0 to 11.8 ms in 14
of 15 starts (13.5 once), because the 40 MiB graph reaches only 33 to 36 MiB by 10 ms — 4 KiB pages,
some ten thousand first touches — and the scratch heap's release takes 1.0 to 1.8 ms more. With the
budget lifted (the instrumented copy, three starts): the graph built by 10.6 to 12.4 ms, the steps
of 2 13.0 to 13.3 ms, 4 5.0 to 5.5, 8 3.1 to 3.2, 16 2.1 to 2.4 and 32 2.8 to 3.0 (no gain), so
**the knee 16 at 38 to 41 ms**, and the release 4.7 to 7.3 ms after it. On the Threadripper machines
D95's copy beyond the cache and the 10 ms budget do not fit together: as built, such a machine
copies every collection with two threads at most. *(Decided 2026-11-13: D97's 100 ms and huge pages
over the scratch heap, "D96, D97 and the defect" below.)* **Open, for the administrator or the
integrator before WS-P9.2** (nothing of it built): a budget of their own for such machines; D.6's
fixed count (16 there) when the budget ends before the first step, in place of two; the scratch
semispaces with transparent huge pages (`madvise` `MADV_HUGEPAGE`; that machine's setting is
`madvise`), cutting the first touches; the scratch heap released off the start's path; or, where the
slices are many, a count-up on a copy that fits one, the grid setting its bounds. Windows' arm, once
WS-R1P.2 counts up there, meets the same 4 KiB pages.

**Each collection's count** (D.4): `HeapConfig::copy_break_even_words` holds V₀ and
`copy_threads` the knee; `SharedHeap::collection_threads` gives one thread below V₀ of the last
copy's live words L and min(knee, ⌊L ÷ V₀⌋) above it (`count_up::per_collection_threads`; since
slice WS-S3c without the symbol table's array, `SharedHeap::note_live`);
`GcStats::last_planned_threads` and `gc-log`'s `planned=` record it. **C.3 checked under the
count-up** (on the first build, before D95; the gc-log build of 54aead4e from an archive, SHA-256
036b7409…, its image 14875201…):
the stage gates' interleaving selection under the reference executor, seeds 1 to 300, under
`MANYTALK_GC_STRESS=1000`, each seed run at one copy thread and twice with the count-up at its
start: the same collections (cause, words carved, live words, weak, ephemeron and Symbol counts)
and the same results and checkpoint traces on all 300 — 13 976 collections and 18 900 traces —,
first with eight processes at once (the count-ups short: 92 % of the collections offered one
thread), then two at once, where the collections copied with 4 (46 %), 8 (38 %), 12 (5 %) and 2
threads under knees and counts that differed from start to start. **Re-run after D95** (2026-11-12
23:21 to 23:24; the gc-log build of d299637a from an archive, SHA-256 61b86c53…, its image
3cf31d9a…): the same 300 seeds the same way, all 300 alike with eight processes at once and with
two — 13 976 collections and 18 900 traces each time —, the collections copying with 4 (60 %), 2
(25 %), 3, 1, 7, 6, 8 and 5 threads at eight at once and with 8 (78 %), 4 (11 %), 15, 14, 13, 7, 1
and 12 at two.

**Placement** (D.3; the integrator's ruling of 2026-11-12, and since 2026-11-13 the order around the
leader, D.3's amendment and below): one order for the count-up and the copy threads, the placement's
— copy thread *i* on the *i*-th processor of `Topology::order(placement)`: `compact` fills an L3
slice's cores, then the next slice's, SMT siblings after every core; `spread` takes one core of each
slice in turn, siblings last; the leader and the workers are never placed. **The default is
`compact` where the count-up runs** (D.4's order on the Threadripper machines: 1, 2, 4, 8 on one
slice, then a slice a step — the administrator's "eventually pinned to chiplets", 23:47) **and
`spread` where it does not** (D.6); `--gc-placement` and `MANYTALK_GC_PLACEMENT` override both.
WS-P9.2's grid decides the Threadripper default. On macOS `compact` and `spread` both set the copy
threads' `QOS_CLASS_USER_INTERACTIVE` and `none` sets nothing; every thread took the class here.
Windows' placement is compiled and linted here for both targets, its runs WS-R1P.2's and WS-P9.2's.

**The observer** (D.5, as amended above): every full collection over 64 MiB live with a count-up
to compare with records its slowdown — nanoseconds per live word over the count-up's at the
threads that copied it, the reading of the most threads not above them —, the last one's in
`GcStats::last_slowdown_permille`, a window of the last eight; `RuntimeDiagnostics copyThreads`
and `gc-log` (`slowdown_permille=`, `mismatch=`) report it. No flag until WS-P9.1 sets
`OBSERVER_FACTOR`; nothing changes during a run and nothing persists.

**The report** (the integrator's ruling of 2026-11-12, a departure in name): D.4 and D.5 say
`RuntimeDiagnostics collections` reports the count-up; that record stays as it is (positional,
asserted key for key by `ToolSessionTest` and read by `gc_costs` and the web tools), and
`RuntimeDiagnostics copyThreads` (primitive `copyThreadStats`, §31; the specification names no
selector of `RuntimeDiagnostics`, so no revision note) answers `{ knee. breakEvenWords. placement.
countUpMicros. ended. steps. lastThreads. lastPlanned. observed. lastSlowdownPermille. mismatch }`;
`InspectorPrimitivesTest` checks its shape under both executors and one thread under the reference
executor with a Level 0 form.

**The harnesses**: `crates/manytalk/tests` start the binary through `common::manytalk_command`,
which sets `MANYTALK_GC_THREADS` to D.6's fixed count unless the environment sets it (D.4), so
their runs pay no count-up and copy as before this slice; `run.rs`'s
`the_session_counts_its_copy_threads_up_at_its_start` removes it. The benches are WS-P9.1's. The
measuring builds see the scratch heap: `gc-log` records none of its copies (`Cause::CountUp`), the
census counts its allocations unless the count is given.

**For WS-R1P.2 and WS-P9.2 on the administrator's machines.** Windows: the processor records on the
real machine (two groups, eight slices; `topology().source` `GetLogicalProcessorInformationEx`, 64
cores, 128 processors), `SetThreadGroupAffinity` in the second group, the memory and a Job
Object's limit, `decommit_from`'s test, and — once WS-R1P.2 ports the job and the arm counts up —
the count-up's time with up to 63 threads created (ADR-025 S4: 1.45 ms for 63 there) against its
100 ms, its 40 MiB copy with 4 KiB pages (no huge pages there: Windows' large pages need the right
to lock pages in memory, a setting), and **whether a woken pinned copy thread preempts the
leader on its processor there** (the defect below: Windows keeps the plain order, so a leader on
copy thread 0's processor or its sibling is possible; `GetCurrentProcessorNumberEx` would take the
administrator's word). Linux: the time of reading `/sys` (two files a core and a slice's cache
files), a cgroup's memory limit where one is set, and `madvise`'s give-back under a heap; both: the
knee and V₀ over repeated starts against the grid (question 5), `compact` against `spread` as the
default, the residual of a later collection's leader on a copy thread's core (D.3's amendment), and
whether a pinned copy thread meets a spinning worker on its core (B.3, B.4).

**D96, D97 and the defect** (2026-11-13, 04:41 to the merge; untimed throughout, the administrator's
Linux machine idle but not held quiet). The administrator, 2026-11-13 (D96): "We should keep the
tune-in in the start-up path." On its scratch heap: "This should be one single allocation call and a
size larger than the core cache." And (D97): "A tune-in of 100 ms would still be acceptable (anyway
program intialization may still take much longer on the application side)." On the scratch heap's
memory: "There should be a way to allocate a fixed buffer of real memory. Maybe we should go that
route (for the scrap heap only)."

- *The start-up path* (D96): as built, a start waits until the count-up has ended; nothing runs in
  the background. The scratch heap is the heap's own two semispaces, each one zeroed allocation of
  twice the count-up's copy and a little more (40.5 MiB each on the release machine, 80.5 MiB each
  on the administrator's Linux machine), backed as the graph and the copies touch them.
- *The budget* (D97): `count_up::BUDGET` is 100 ms; its tests count their synthetic overheads from
  it. Within it the count-up ends by its knee on both machines read (below), no longer by its
  budget. A debug binary's count-up on the release machine reaches the budget after the step of
  eight (107.7 to 109.3 ms, five starts) and keeps eight threads.
- *Huge pages for the scratch heap alone* (the integrator's reading of the administrator's "fixed
  buffer of real memory"): `mt_platform::advise_huge_pages`, `madvise(MADV_HUGEPAGE)` over whole
  granules on Linux (D.8's amendment), through `Space::advise_huge_pages`, over both semispaces when
  the scratch heap is made and before anything touches them. A refusal is ignored; macOS (16 KiB
  pages, no such advice) and Windows (large pages need the right to lock pages in memory, a setting
  that is not ours) advise nothing; the session's heap is never advised. Memory filled ahead
  (`MADV_POPULATE_WRITE`) saved nothing in the integrator's reading of 04:05, since the system
  clears every page either way, so it is not built; locked memory and reserved huge pages would
  need settings changed. **Its effect, read in the build** (an instrumented copy that can skip the
  advice, 30 starts each, interleaved, 05:02): the count-up in 30.3 ms (27.2 to 36.7) with it
  against 43.8 ms (38.2 to 56.6) without, the whole start 58.2 against 71.3 ms; the integrator's
  reading had 31.9 against 44.9 ms, the scratch heap's release 0.5 against 5.4 ms of it.
- *The steps from two are kept*: counting from four is not adopted, since the budget now allows
  the copy at two threads beyond the cache, the knee's baseline.

*The defect.* In 2 of 120 starts as built (the integrator's reading of 04:05), the sweep found no
break-even up to 4 MiB, and the session kept the knee 1. **Its cause**, read with an instrumented
copy that prints the leader's processor, each copy thread's and the time from its wake to its
start (04:53 to 04:56): compact pinned copy thread 0 to processor 0, and the count-up's leader,
unpinned, sometimes ran on processor 0 or on its SMT sibling 64. On processor 0 the two share it:
the woken copy thread does not preempt the running leader and leaves its park only after the copy
(joined 1). On 64 the two share one core, and two threads copy no faster than one. Linux leaves
the leader where it is, since the copy thread is parked between copies and the leader's processor
shows no imbalance. Forced there before the count-up, the leader found no break-even in 30 of 30
starts on processor 0 and in 20 of 30 on 64 (the other ten V₀ 4 MiB), and none in 60 on
processors 1 and 40; unforced, it started on processor 0 in 1 of 60 starts, V₀ then 4 MiB. Copy
threads pinned to their L3 slice's processors instead of one did not cure it (the leader forced
onto 0: the knee 4 in 17 of 30, V₀ mostly 2 MiB, once no break-even). **The fix**
(`Topology::order_around`, D.3's amendment): the order is made around the processor of the thread
that makes the pool, read from `/proc/thread-self/stat` (`current_processor`), its core left out,
`compact` from its slice and `spread` up to it. The leader stays unpinned, and D.4's rule for a
sweep without a winner is unchanged. **The result**: 300 unforced starts of the release build of
5dac21f2 (SHA-256 0606bbe1…, its image 3cf31d9a…; 05:01) all ended by their knee, none without a
break-even; forced as above (30 starts each, the instrumented copy), none without a break-even on
processor 0 or on 64, the knee 16 in 26 and 8 in 4 of each. V₀ over the 300: 71 KiB in 75, 143 KiB
in 126 and 286 KiB in 99, none larger. The forced starts read V₀ at 537 KiB to 1 MiB in 52 of 60:
forcing the leader moves it onto an idle processor, which before the fix read the same on
processors 1 and 40 (537 KiB to 1 MiB in 54 of 60). The same order changed the knee's spread: 16 in
224, 32 in 62 and 8 in 14 of the 300, where the build before the fix read 16 in all 60 that found
a break-even. The step of 32 now spans the leader's slice and three more and took 1.74 to 2.11 ms
in the 62, 2.6 to 3.2 ms in most others; WS-P9.2's grid decides that machine's bounds.

*The residual* (the integrator's item): the order is made once, when the pool is, and the leader
of a later collection is whichever worker leads it. One untimed look (05:02; the reference
executor, `MANYTALK_GC_THREADS=16`, the copy threads created with the heap, `compact`, 264 MiB live,
the mean of ten requested collections, ten runs each): the one worker pinned after the pool was
made onto copy thread 0's processor, 32.42 ms (30.78 to 34.48), against 31.70 ms (31.05 to 34.01)
pinned onto its own. About 2 % at that size; WS-P9.2's to read, nothing built for it. Windows keeps
the plain order: whether a woken pinned copy thread preempts the leader there is WS-R1P.2's to
check on the administrator's Windows machine.

*The readings* (untimed, the code as built after all of the above):

| | The administrator's Linux machine | The release machine |
|---|---|---|
| Starts read | 300 (05:01) | 40 (05:03; the machine at about 8 % CPU) |
| The count-up's time, median (range) | 31.62 ms (25.00 to 43.19; 5 % and 95 % 29.29, 36.74) | 10.31 ms (9.99 to 18.90; 10.07, 12.62) |
| Why it ended | the knee in 300 | the knee in 37, the cores in 3 |
| The knee | 16 in 224, 32 in 62, 8 in 14 | 8 in 36, 15 in 3, 4 in 1 |
| V₀ | 71 KiB in 75, 143 KiB in 126, 286 KiB in 99 | 143 KiB in 39, 71 KiB in 1 |
| The steps, median ms | 2: 9.47; 4: 4.82; 8: 2.72; 16: 2.19; 32: 2.77; 63: 4.48 | 2: 3.47; 4: 1.71; 8: 1.15; 15: 1.29 |
| `run --eval nil`, the count-up against a fixed count, median | 54.65 against 22.12 ms (`MANYTALK_GC_THREADS=16`, 40 rounds) | 25.98 against 12.61 ms (`MANYTALK_GC_THREADS=15`, 20 rounds) |

So the count-up adds about 32.5 ms to a start on the administrator's Linux machine and 13.4 ms on
the release machine. The release machine's binary is the release build of the same tree (SHA-256
b0c6d4fb…); none of its 40 starts ended without a break-even. Its copy threads have no processor
numbers there, so its order is unchanged: the QoS class alone. The Linux machine's work directory
was removed at the end.

**The review's findings** (2026-11-13 from 06:00; an independent review of ab563704: no blocking
finding, one major, three minor, five nits; the rulings are the integrator's, not the
administrator's):

- *M1, the scratch's memory unbounded.* `CountUpPlan::ceiling_bytes` carries the session's own
  ceiling (`RuntimeOptions::heap_ceiling_bytes`: `--heap-limit`, twice `--heap-fixed`, else the
  default's quarter of the memory or a cgroup's or Job Object's limit). `count_up::footprint_bytes`,
  both semispaces at the copy and two serial chunks each, may not exceed it, and the knee's copy is
  at most `MAX_KNEE_COPY_BYTES`, 256 MiB; `beyond_cache_words` saturates. A copy beyond the cache
  over either bound is not made (`Ended::Memory`, `#memory`): the sweep runs alone on a scratch
  sized for it, or, if that does not fit either, nothing runs and no scratch heap is made. The
  knee is then D.6's count, and so it is when the budget runs out before the knee's first step
  (it was two). Tested on synthetic timings (the ceiling, 256 MiB and a malformed report, a sweep
  over the ceiling, the budget before the first step and inside the sweep), on a real scratch
  heap with a malformed cache report, and by `run.rs` under `--heap-limit 32M` where the copy
  beyond the cache needs more (`#memory`, `#spread`, no step).
- *m1, one core.* `CountUp::falls_back` names the four cases (one core, a refusal, `#memory`, the
  budget before the first step); its knee is `CountUpPlan::fallback`, the session's
  `default_gc_threads`, no copy thread is kept, and the session places the count `spread` on a
  pool of its own with the V₀ its sweep found. Two cores with SMT copy at three again.
- *m2, the cap.* min(the topology's cores, `available_parallelism`) less one.
- *m3, D.4's body.* Amended above for the doubling steps and the stop rule as built.
  `Topology::performance_cores` and its `sysctl` are removed (nothing counted them);
  `slice_cores`' rustdoc names its one user, `spread`'s round-robin.
- *n1:* `CopyPool::record_count_up` keeps the result on the fallback pool, so its reason is
  reported. *n2:* `none` is the default placement where the build copies serially. *n3:*
  `Topology::order` places no processor twice (a test with `/sys` lists that disagree). *n4:* the
  knee's copy is touched ahead too, inside the budget. *n5:* `CopyPool::lend`'s rustdoc states its
  one-heap-at-a-time contract.
- *Outside the slice*, recorded by the integrator: on macOS `calloc` zeroes a freed block it
  reuses in full, so a second default heap made after one is dropped costs 4.1 GiB.

*The readings again* (untimed, the tree at ab3d3106; the release machine's release build
dee7bcfe…, the administrator's Linux machine's 17072de1…, the image 3cf31d9a… on both):

| | The administrator's Linux machine (60 starts, 06:08) | The release machine (20 starts, 06:08) |
|---|---|---|
| The count-up's time, median (range) | 36.13 ms (27.35 to 40.05) | 10.57 ms (10.27 to 11.16) |
| Why it ended | the knee in 60 | the knee in 17, the cores in 3 |
| The knee | 32 in 35, 16 in 19, 8 in 6 | 8 in 17, 15 in 3 |
| V₀ | 71 KiB in 18, 143 KiB in 37, 286 KiB in 5 | 143 KiB in 14, 71 KiB in 5, 286 KiB in 1 |
| The step of two, median | 8.03 ms (9.47 at 05:01) | 3.00 ms (3.47 at 05:03) |
| `run --eval nil` against a fixed count, median | 58.93 against 22.47 ms (20 rounds) | 26.24 against 12.65 ms (20 rounds) |

The touch ahead (n4) takes the first touch out of the step of two (1.4 to 1.5 ms on the Linux
machine, 0.47 ms on the release machine) and puts its own into the budget. **It does not explain
the knee's spread**: read against a scratch copy without that touch, interleaved (60 starts each,
06:09), the knee was 32 in 33, 16 in 19 and 8 in 8 with it and 32 in 42, 16 in 17 and 8 in 1
without, the count-up 36.9 against 35.7 ms. The spread moves between sessions on that machine
(32 in 62 of 300 at 05:01), WS-P9.2's to read.

*The footprint on the release machine* (`/usr/bin/time -l`, peak memory footprint, five runs
each, all alike within 1.5 MiB): `run --heap-limit 64M --eval nil` 145.5 MiB with the count-up
against 42.1 MiB with `MANYTALK_GC_THREADS=15`; under `--heap-limit 32M` (`#memory`, the sweep
alone) 82.6 against 42.1 MiB. A scratch copy that leaks the scratch heap instead of freeing it
read 86 and 43 MiB, so the scratch's own pages stay within their bound (about 44 MiB at 64M).
The rest is the session's heap reusing the scratch's freed blocks, which `calloc` zeroes in full:
the observation outside the slice above.

*The footprint fixed* (2026-11-13 from 06:40; the integrator's ruling: the regression is this
slice's, to be fixed without a new foreign function). Two freed blocks of the scratch heap were
reused by the session's zeroed allocations, which macOS's `calloc` clears in full on reuse. The
first was the semispaces. The second, found here, was the scratch heap's class table, a 40 MiB
block of a million records that the image loader's own table took over. Built:

- `count_up_held` answers the scratch heap's two semispace blocks apart from the heap object
  (`SharedHeap::take_spaces`, once its handle is gone). Their pages are given back with the
  existing `give_back` (`Space::give_back`: `MADV_FREE_REUSABLE` on macOS, `MADV_DONTNEED` on
  Linux), and the blocks are held as a `HeldScratch`, which frees them when dropped. `count_up`
  frees them at once; the pool's handover (`CopyPool::lend`) is unchanged.
- **The order where the count-up and the session meet** (`RuntimeOptions::copy_setting`,
  `Session::open_with`; the rustdoc of `count_up_held`): first the topology is read and the pool
  placed. Then the count-up runs and ends with its scratch heap dropped, its blocks' pages given
  back and the copy threads past the knee retired. Then the image's load makes the session's heap
  under `lend`, its semispaces and the loader's from-space fresh allocations. Only then are the
  held blocks freed (`CopySetting::scratch`).
- The scratch heap's class table holds 8 records (`SharedHeap::try_with_copiers` takes the table),
  so no 40 MiB block is freed at all.

**The peak memory footprint on the release machine** (`/usr/bin/time -l`, `run --eval nil`,
five rounds interleaved, medians, 06:42; the release build 4c73c249…):

| | With the count-up | `MANYTALK_GC_THREADS=15` | Before this change, with the count-up |
|---|---:|---:|---:|
| No limit | 45.7 MiB | 42.2 MiB | 83.0 MiB |
| `--heap-limit 64M` | 45.7 MiB | 42.1 MiB | 145.5 MiB (83.0 with the blocks held alone) |
| `--heap-limit 32M` (`#memory`) | 42.3 MiB | 42.1 MiB | 82.6 MiB |

The 3.5 MiB left is the count-up's own peak, its 20 MiB copy's two semispaces before the image
loads. The count-up's time (20 starts, 06:42) was 10.95 ms median (10.62 to 11.60), against
10.57 ms at 06:08: the give-back's 0.4 ms. The knee was 8 in 19 starts and 15 in 1, V₀ 143 KiB in
19 starts. The whole start was 24.01 ms against 12.67 ms with the fixed count; it was 26.24 ms at
06:08, so the load clears 2.2 ms less.

*On the administrator's Linux machine* the order changed the same way: `MADV_DONTNEED` at the
count-up's end, the blocks unmapped after the load. glibc maps a block this large afresh and never
clears it on reuse, so nothing was reused there. With the release build fd25349b… (20 starts, 06:43)
the count-up took 32.77 ms median (28.91 to 37.11); the knee was 16 in 16 starts and 8 in 4. The
whole start was 55.07 ms against 22.19 ms with `MANYTALK_GC_THREADS=16`. The maximum resident set
was 96.6 against 40.2 MiB (five rounds): the count-up's own two semispaces of its 40 MiB copy
beyond the L3 slice, before the image loads, as the bound of M1 allows.

## Implementation notes of slice WS-R1P.2 (ADR-032 A.2, F item 4; D94; 2026-11-12 and 13)

Built on branch `ws-r1p.2` from main 04484c9e, compiled, linted and documented for both Windows
targets on the release machine and run there off the arm (2026-11-12), rebased onto main 9530d917
(WS-R1P.4) and run on the administrator's Windows machine (2026-11-13, below). Untimed throughout:
no hold, no timed table (WS-P9.2 reads).

**What was built, by section.**

- *The job on the reservation arm* (F item 4). `mt_heap::gc_par`'s copy is compiled on every
  platform, one text. On the arm, `cfg(all(windows, not(feature = "zeroed-semispaces")))`, each
  copying thread keeps its own view of the to-space in its lane (`Lane::to`), and `Job::cover`
  views the to-space again when an index the thread is about to use lies past its view: the words
  it took for an object — its own carve, or words of an attempt label's chunk another thread
  carved and installed (the label's open word, acquire and release, A.4) — and a range it took
  from another thread's donation deque (the deque's mutex). A deferred ephemeron another thread
  copied, released to it through the ephemeron index's mutex, is viewed again unconditionally
  (`Job::view_again`; its size is read from its header), and so is the leader after each scan
  phase, whose helpers carved (their `left` count, acquire), and after the job for the serial
  steps (the job's retraction waits for every helper). Each such index reached the thread through
  a synchronisation that follows its carve, so the bump pointer the new view reads (acquire)
  covers it; an index past it is a broken argument that the borrow's bounds check stops. The
  from-space is viewed once per collection, and an object's body is copied as one subslice of each
  view (as `Copier::fwd` did on the arm).
- *One thread first, then in parallel* (question 1's order): the first commit kept the arm at one
  thread; the next lifted it and `copy_threads_wanted`'s 0 there, so the arm's copy threads —
  among them the one the work between rounds creates — take seats as on every platform.
- *The commit ahead* (E.9, A.4). `gc_par::copy_bound(from_top, threads, lane chunk, labels, label
  chunk)`: the from-space's carved words, a committed chunk's tail for each copying thread and the
  serial chunk once for each label not discarded, committed by `Space::commit_for_copy` before
  anything is copied; with k threads at most k × 512 KiB above the from-space's words for committed
  state (derived). A carve past it commits on demand, several threads carving at once
  (`Reservation::carve`: its compare-and-swap follows its commit). The job's tail budget of
  WS-R1P.1's m3, the reservation less the from-space's carved words, comes with the job, so on the
  arm too no interleaving of threads and labels carves past the to-space.
- *`Copier` out of the shipped build* (A.2): compiled for `cfg(test)` and the never-shipped
  `copier-oracle` alone; its code for the arm's views stays, so the oracle runs in Windows' tests
  (`copy_tests`, now compiled on every platform). **Its older limit is no longer shipped**: without
  a heap limit it pays its chunks' tails from no budget, so about 300 kept labels, a full copy
  chunk each, could run its to-space out (WS-R1P.1's m3); only the tests and the oracle build meet
  it now.
- *Off the arm* a view is `&Space`, `cover` and `view_again` are nothing and a lane's view a
  marker of no size, so the code is the one it was (below).
- *The test knob* `MT_COPY_COUNTS` (G.4): `copy_tests` and `tests/properties.rs`'s
  `at_every_count` copy at the counts it lists, comma-separated, else at 1, 4, 8 and 15; the test
  code's own variable, the library reads none (A.6).

**A departure in mechanism**, said here: F item 4 says each copying thread "views the to-space
again after each of its carves and after taking each work item". The build views again when an
index it is about to use lies past its view, which every carve and taken item it uses does when it
is needed, and unconditionally where the index's extent is not known before the read (a released
ephemeron) or many threads carved (the leader after a phase). The argument is F item 4's; a
thread's own work and its own deque's ranges, which its view covers already, cost no load.

**The checks on the release machine** (untimed; the arm itself is not run here).

- `cargo test -p mt-heap`: the unit tests (64) and `tests/properties.rs` (35) at 1, 4, 8 and 15
  threads; with `MT_COPY_COUNTS=63,127` the oracle tests of `copy_tests` and the 35 property tests
  at 63 and 127 threads; a malformed knob fails naming it.
- `cargo clippy -p mt-heap --all-targets -- -D warnings` for macOS and both Windows targets, the
  arm's copy and its copy tests compiled there.
- *Off the arm the code is main's*: the release `manytalk` of main 04484c9e and of this branch,
  each built from a `git archive` in a target directory of its own, compared by normalised
  disassembly (`objdump -d -C`; addresses and immediates dropped, call targets by name): all 256
  `mt_heap` functions and 5 274 of the binary's 5 276 are instruction for instruction main's, the
  other two (`Interpreter::ensure_actor_symbols` and `ensure_outcome_symbols`) differing only in a
  constant's offset within its page. A first build had `Job::fwd` at 879 instructions against
  876, and the leader's roots and weak settlement in another register allocation, where `fwd` had
  hoisted the view into a local across the deferred index's lock and `clear_ephemeron` across its
  loop; reading the view at each use, `self.to` off the arm as before, restored them.

**The rebase onto WS-R1P.4** (2026-11-13 from 07:09, onto main 9530d917). The conflicts were the
copier's `cfg` in `lib.rs` (WS-R1P.4's kept the arm), the CHANGELOG and this record's end, all
mechanical; `gc_par.rs` merged by itself. Then WS-R1P.4's serial-arm rules were lifted, as its
notes asked: `mt_heap::PARALLEL_COPY` is removed with its two uses, so `RuntimeOptions::counts_up`
counts up on the arm too (D.4, D96, D97) and `gc_placement`'s default is `compact` with the
count-up and `spread` without it on every platform; the `none` default of the review's n2 (the
integrator's ruling of 2026-11-13) ended with the serial copy. D.3's amendment and WS-R1P.4's
"when it does not run" are marked, and `docs/maintain/development.md`'s `none` says so. On the arm the
count-up's scratch heap is two reservations: its touch commits ahead (`Space::touch`), its
give-back is the decommit (`Space::give_back`, `Reservation::decommit_from`), and no huge pages
are advised (Windows' large pages need the right to lock pages, a setting); nothing of `count_up`
changed for it.

**Three fixes on the way**, each a commit of its own:

- *The count-up's run test under load* (WS-R1P.4's `tests/run.rs`,
  `the_session_counts_its_copy_threads_up_at_its_start`; b8f8ae19). `scripts/check.sh` failed once
  on the release machine: the test expected the debug binary's count-up to reach the knee's first
  step within its 100 ms. Alone it does (about 110 ms, `#budget` after the step of eight, three
  runs); beside the file's 16 other tests, with a Spotlight index taking over 100 % CPU, the budget
  ended inside the sweep in 3 of 4 runs — V₀ 0, `#budget`, no step, D.6's count 15 placed
  `spread`, the fallback D.6 and the review's m1 order. The test accepts that case now (`#budget`
  with no step: `spread`, V₀ 0 or within the sweep) and asserts the rest as before. **Under load it
  therefore checks the count-up's wiring and D.6's fallback rather than the knee's path**; the
  decision's logic stays covered by `count_up`'s unit tests on synthetic timings (the integrator's
  ruling, 2026-11-13).
- *The same test's V₀ range* (419c23a2): V₀ is the words the sweep's copy copied, and the scratch
  graph grows by whole trees a little past the size asked, so a break-even at the sweep's last
  size reads a little more than 4 MiB: 527 208 words against 524 288 on the administrator's Windows
  machine, where a debug binary beside the other tests found it there. The range is
  `SWEEP_FIRST_WORDS..=SWEEP_LAST_WORDS + SWEEP_FIRST_WORDS`, a tree being well under the first
  size.
- *`SharedHeap`'s layout on the arm* (A.1; WS-R1P.1's finding; bbb04907). WS-R1P.1's
  `the_allocation_paths_fields_stay_within_a_loads_offset` failed on the administrator's Windows
  machine: a `Space` holds its reservation's fields there, 56 bytes against 32, and the compiler's
  layout put `config`, `classes`, the rule and `copiers` first and `active` at 272, `threshold` at
  280, past an acquire load's immediate offset (`LDAPUR`, at most 255) on Windows' ARM64 build —
  read with a diagnostic copy of the test there, never committed. On the arm alone `SharedHeap` is
  `repr(C)` now (`cfg_attr` of the arm's own `cfg`): `spaces` first, `active` at 112, `threshold`
  at 120, the struct 944 bytes against 936. Off the arm nothing changes.

**On the administrator's Windows machine** (2026-11-13, 08:52 to 09:30; the administrator, through
the integrator: "The Windows machine is now yours."; a clone of the branch from a bundle sent over
ssh, Rust 1.99.1 by an override of the work directory; the two fixes above applied to the clone
before the runs below; untimed throughout, every timing data, never a measurement). Item by item:

- *The builds*: the release `manytalk` (SHA-256 48e21843…), the oracle build `copier-oracle` +
  `gc-log` (c79edda2…) and the `gc-log` build (5692909d…), each in a target directory of its own;
  the kernel image 3cf31d9a…, the release machine's and the administrator's Linux machine's image
  byte for byte, its fixpoint 0 differences (7 093 methods, 7 979 blocks).
- *`cargo test -p mt-heap` at 1, 4, 8, 15, 63 and 127 copy threads* (`MT_COPY_COUNTS`): the unit
  tests (84), `tests/ephemeron_costs.rs` (1) and `tests/properties.rs` (35) passed — the copy
  against the oracle (`copy_tests`) and `at_every_count` at all six counts —, after the layout's
  fix above.
- *`cargo test -p mt-platform`*: 32 passed — the reservation's commit, its carve by eight threads
  at once, the decommit above the bytes kept, the processor records and a pinned thread, the
  physical memory.
- *`heap_limit.rs` and `a_quiet_heap_shrinks_and_gives_its_pages_back`*: 8 passed and passed
  (the ceiling of 64 GiB opens; 4 095 GiB a semispace twice is granted there). `cargo test -p
  manytalk`: 139 passed, 1 ignored, among them the Windows-only CLI test of `--zeroed-semispaces`'
  caps and the count-up's run test (after its fix above).
- *The aligned comparison* (G.4; the oracle build, `MANYTALK_GC_THREADS=0` twice against the
  parallel copy at 1, 4, 8, 15, 63 and 127 threads, the copy threads with the heap, the reference
  executor, `MANYTALK_GC_STRESS=10000`): S (the suite, seed 1) equal over the 957 collections the
  oracle repeats of 1 153 (1 573 412 992 words), F (the fixpoint) over all 2 902
  (5 825 042 784 words), at every count; the suite passed (1 728) and the fixpoint found 0
  differences in every run; the collections were copied by the threads asked, or one or two fewer
  where a seat was not taken in time (S at 63: 904 of 1 153 at 63; F at 127: 125 to 127).
- *The image suite under both executors* (the release build, the copy threads with the heap):
  1 728 passed, 0 failed, 130 skipped under the reference executor at 15, 63 and 127 threads and
  under the parallel executor at 15 workers and at its default, 63 workers and the count-up's
  count. *GC stress at 15 threads* (`MANYTALK_GC_STRESS=2000`, the `gc-log` build): 1 728 passed
  under either executor, 5 193 collections at 15 workers (5 190 of them copied by 15 threads, the
  others by 14 or 12) and 5 263 under the reference executor (all by 15).
- *The refused reservation* (E.9): `--heap-limit 4095G` is granted there (8 TiB of a process's
  128 TiB), so a scratch probe outside the repository took its own address space first — 127.99 TiB
  in reservations of 4 TiB down to 1 GiB until the system refused one (`os error 8`) — and then
  asked `SharedHeap::try_new` for a heap of an 8 GiB ceiling: `ReservationRefused` ("the system
  refused to reserve 17179869184 bytes for the heap's two semispaces"), no abort; released, the
  same heap opened.
- *The touch's commit, the give-back and its recommit* (E.3):
  `a_quiet_heap_shrinks_and_gives_its_pages_back` (the touch between rounds commits before it
  touches; a shrink decommits the idle semispace above the threshold, the next carve commits
  again) and `mt-platform`'s `a_reservation_decommits_above_the_bytes_kept`; the count-up's
  scratch heap does both at every start.
- *The default ceiling* (E.8): `GlobalMemoryStatusEx` answers 274 175 221 760 bytes (255.3 GiB),
  no Job Object limit, so a quarter, 63.8 GiB a semispace's reservation. A start inside a Job
  Object of the runner's own with a process memory limit of 256 MiB read the limit
  (`mt_platform::memory`'s `limit` 268 435 456), a ceiling of 64 MiB, and the count-up's copy
  beyond the cache did not fit it: `#memory`, D.6's 16 placed `spread`; at 1 GiB it counted up
  (`#knee`, 8).
- *`--zeroed-semispaces`* (ADR-027 B.2, E.8): it runs by default and under `--heap-limit 2G` and
  `--heap-fixed 1G`; `--heap-limit 3G` and `--heap-fixed 2G` with it are usage errors, exit status
  2, either option first.
- *The processor records* (D.8): `GetLogicalProcessorInformationEx` reads two groups of 64
  processors, 64 cores, two threads each (2c and 2c + 1 in a group), and eight L3 slices of eight
  cores, four a group, each slice's cache 32 MiB. `compact` fills group 0's 32 cores, then group
  1's, siblings last; `spread` takes one core of each slice in turn.
- *Copy threads pinned in the second group* (D.3): 63 copy threads placed `compact` through their
  handles (`ThreadPlacement::on_spawn`, `SetThreadGroupAffinity`) all took their processors (63
  placed, none refused), 31 in group 1, created and pinned in 0.78 ms. Spinning, read from outside
  with the raw processor counters (WMI's, named by NUMA node and index: one node of 128), each of
  the 63 processors the order names ran at 100 %, those of group 1 among them.
- *The negative control* (ADR-027 B.1 "Tests"): with `Job::cover` made a no-op on the arm (a local
  change, reverted), `a_copy_past_its_to_space_bound_borrows_again_after_each_carve` panicked at
  the view's bound.
- *The count-up there* (D.4, D96, D97; 300 starts of the release build, `run --eval` of
  `RuntimeDiagnostics copyThreads`, the machine idle): **25.4 ms median (24.2 to 30.9; 95 % within
  29.0)** against its 100 ms, with 4 KiB pages and no huge pages; **every start ended by its knee**,
  the knee 8 in 242 and 16 in 58; **V₀ 71 KiB (9 198 words) in 225, 143 KiB in 74, 286 KiB in 1**;
  the 40 MiB copy beyond the 32 MiB slice at 2, 4, 8, 16 and 32 threads, the steps' medians 6.0,
  3.4, 2.1, 2.1 and 2.5 ms. The step of 63 was never reached (the count-up stops after 16 or 32),
  so no count-up created 63 threads; created and pinned alone they take 0.78 ms (above).
- *Whether a woken pinned helper preempts the unpinned leader* (WS-R1P.4's defect): in the 300
  unforced starts none ended without a break-even. Forced — the start's main thread, the
  count-up's leader, pinned to one processor before it runs (`SetThreadGroupAffinity` on that one
  thread of a suspended child, the process's affinity unchanged; 30 starts each) — it reproduces:
  on copy thread 0's processor (group 0, processor 0) 28 of 30 found no break-even (V₀ 4 MiB, the
  knee 1), on its SMT sibling 16 of 30, on a processor no copy thread takes (group 1, processor 63)
  none (`#knee` in 30). **Not fixed**: the order around the leader would read its processor with
  `GetCurrentProcessorNumberEx`, which D.8 does not list and which takes the administrator's word.
- *The footprint* (`run --eval nil`, five rounds interleaved, the medians of the peak working set
  and the peak commit after exit): with the count-up 92.2 MiB and 168.8 MiB, against 41.9 MiB and
  118.9 MiB with `MANYTALK_GC_THREADS=15`; under `--heap-limit 64M` (`#memory`, the sweep alone)
  42.1 and 127.4 MiB against 41.9 and 118.9 MiB. The 50 MiB are the count-up's own two
  semispaces of its 40 MiB copy before the image loads, as on the administrator's Linux machine
  (96.6 against 40.2 MiB) and as the bound of M1 allows; the start took 45.3 ms against 18.0 ms.

**For WS-P9.2 on the administrator's Windows machine**: the count-up's time, knee and V₀ read in
holds (question 5's grid; the knee 8 or 16 here, against 16 or 32 on the administrator's Linux
machine); `compact` against `spread` as the default; the preemption as a decision for the
administrator — whether the order is made around the leader there, which takes
`GetCurrentProcessorNumberEx` (D.8's list) — with its natural rate (0 in 300 starts here); the
residual of a later collection's leader; the footprint's 50 MiB before the load. The stage gates at
1 000 seeds stay the release's (WS-H).

## Implementation notes of slice WS-R1P.6 (ADR-032 D.3, D.8; D98; 2026-11-13)

Built on branch `ws-r1p.6` from main 3cb70fee on 2026-11-13 from 10:05, run on the administrator's
Windows machine from 10:17 to 10:20 (the clone WS-R1P.2 left, the branch brought over as a git
bundle by ssh, Rust 1.99.1 by the work directory's override). Untimed throughout: every timing
below is data, never a measurement.

**What was built.** The administrator, 2026-11-13 (D98): "Ok for GetCurrentProcessorNumberEx on
Windows." `mt-platform`'s `windows` module declares `GetCurrentProcessorNumberEx` (`kernel32`,
`raw-dylib`) beside `SetThreadGroupAffinity`; its `PROCESSOR_NUMBER` (`WORD Group; BYTE Number;
BYTE Reserved;`) is asserted at 4 bytes, and the call, which cannot fail, stands in one `unsafe`
block of a safe wrapper. `current_processor` answers `Some(Processor { group, number })` on
Windows, so `ThreadPlacement::new` makes the order around the leader there as on Linux
(`Topology::order_around`, unchanged): the leader's core, both its threads, left out, `compact`
from the leader's slice. The leader stays unpinned, and no other function is added (D.3's and
D.8's amendments, ADR-007's note and ADR-024 B.0's amendment of this date).

**What `number` means, confirmed.** `PROCESSOR_NUMBER`'s number is documented as the processor's
number relative to its group, and a `GROUP_AFFINITY` mask names a group's processors by those
numbers' bits; the topology's processors are those bits of `GetLogicalProcessorInformationEx`'s
records, and `pin_thread` sets the same bit. On the administrator's Windows machine the new test
`a_pinned_thread_reads_its_processor_back_in_every_group` pinned one thread to each of the
topology's processors (`pin_thread`), made it wait once after the pin, and read the processor
back with the new wrapper: all 128, in both groups, read back their own group and number. The
placement's own test reads each placed thread's processor back too, and finds the maker's core
outside the order.

**On the administrator's Windows machine.**

- *The tests*: `cargo test -p mt-platform` 34 passed (with the two new tests above);
  `cargo test -p mt-heap --lib count_up` 14 passed; the count-up's run test of
  `crates/manytalk/tests/run.rs`, `the_session_counts_its_copy_threads_up_at_its_start`, passed.
  The release binary built from the branch's first commit (SHA-256 1cb76ec9…); the kernel image
  3cf31d9a…, WS-R1P.2's byte for byte.
- *100 normal starts* (WS-R1P.2's `run --eval` of `RuntimeDiagnostics copyThreads`, the start's
  main thread unpinned): the count-up **25.4 ms median (24.1 to 30.0; 95 % within 28.8)**;
  **every start ended by its knee, none `#noBreakEven`**; the knee 8 in 63 and 16 in 37; V₀
  9 198 words in 93 and 18 367 in 7; the steps' medians 6.0, 3.4, 2.1, 2.1 and 2.4 ms at 2, 4,
  8, 16 and 32 threads, as WS-R1P.2 read them before the fix.
- *The leader held* (the start's main thread pinned to one processor before it runs, 30 starts
  each): on copy thread 0's former processor (group 0, processor 0) **0 of 30 `#noBreakEven`**
  (28 of 30 before the fix), the knee 8 in 20 and 16 in 10; on its SMT sibling (0, 1) **0 of 30**
  (16 of 30 before), the knee 8 in 20 and 16 in 10; on a processor of the second group (1, 0),
  which the plain order gave copy thread 32, **0 of 30**, the knee 8 in 23 and 16 in 7, V₀ 18 367
  words in 21, 36 683 in 5 and 9 198 in 4. The count-up's medians 25.4, 25.2 and 26.3 ms.
- *The first copy threads' processors* (a probe of the slice's own, outside the repository: one
  start held on (0, 0), its threads listed from outside about 600 ms after its start while its
  doit loops, each thread's name and group affinity read through a handle of query rights alone):
  the main thread on (0, 0) alone; the seven copy threads the knee of 8 kept, `mt-copy-0` to
  `mt-copy-6`, each pinned to one processor, (0, 2), (0, 4), … (0, 14): slice 0's seven other
  cores, **none on the leader's core** (0, 0) and (0, 1). Held on (0, 1), the fifteen of a knee of
  16 sat on (0, 2) to (0, 30); held on (1, 0), the seven on (1, 2) to (1, 14), the order begun in
  the leader's own slice of the second group. Since a thread pinned so runs on its processor (the
  test above), none of them copies on the leader's core.

**Findings.** None blocking. With the leader held in the second group, V₀ read 18 367 words in
most starts, against 9 198 with it in group 0: data for WS-P9.2's readings, not looked into.
`scripts/check.sh` failed once on the release machine, other jobs compiling beside it, in
`mt-heap`'s `the_count_up_runs_on_a_scratch_heap`: the debug build's budget ran out before the
knee's first step (that step alone about 39 ms of the 100 ms there), so the count-up fell back to
D.6's count with no copy thread kept, which the test did not allow. It now asserts that fallback
where the result falls back, as the count-up's run test does since WS-R1P.2 (the integrator's
ruling of 2026-11-13), and the rest as before; a commit of its own, in WS-R1P.4's file. Not this
slice's change: macOS's code is the same with and without it.

**Left for WS-P9.2**: the residual of a later collection's leader on a copy thread's core (D.3's
amendment), now on Windows too; the count-up's time, knee and V₀ read in holds. The clone on the
administrator's Windows machine is left at this branch's last commit, its build directories removed.

## Implementation notes of slice WS-P9.1 (ADR-032 G.1 to G.3, D.5, question 5; 2026-11-13 and 14)

The release machine's readings of the build, main 3cb70fee, beside its base, main 79938907, under
the measuring lock and the quiet-window protocol: eighteen holds from 2026-11-13 12:44 to
2026-11-14 01:05, the Mac in the administrator's use (quiet starts up to 2 h 33 min; the
integrator's split of the plan at 16:44 and the repeat rule of WS-P8.2 and WS-P8.5). Every number
below is in `benches/RESULTS.md`, "The collector's build on the release machine (ADR-032 G.1 to G.3,
WS-P9.1)", with the method, the holds and the binaries' hashes. This slice reads; no floor, cap or
tolerance is proposed (D95; ADR-031 L.2).

**What was built.** Bench code in `gc_costs`, and one line outside it:

- *Grids G10 and G11* in the `ladder` section, adapted from WS-P8.5's grids P10 and P11 (branch
  `ws-p8.5`, never merged): rung 10's churn and its unchanged control, rung 11's eight programs,
  each under G.1's conditions (`--conds`) beside the base's binary in every round, each binary over
  its own image and corpus. **G.1's addition, fixed before any reading**: rung 10's sample requests
  one collection after its loop's readings, the retained heap still live, for the cells without a
  loop collection (question 14). A counting build's rung 10 reads `RuntimeDiagnostics copyThreads`
  after its loop, so each start's knee and V₀ are known.
- *G.2's new rows* `prelude`, `rule`, `shapes`, `idle` and `oversubscribed`.
- *`mt-platform` a dependency of `mt-conformance` on every platform* (its own commit; the
  integrator's word: `mt-conformance` is not shipped), so that `prelude`'s child process runs the
  library's count-up placed as the session places it: the sweep's medians, which `copyThreads` does
  not report. Its figures are labelled the bench's own count-up, never the session's start; the
  public API of `mt_heap` reached them as it stands.
- *D.5's factor* (below), `count_up::OBSERVER_FACTOR`, with its unit test and rustdoc, and the texts
  that said it was unset (`GcStats`, `gc_log`, `RuntimeDiagnostics class >> copyThreads`' comment,
  `corpus/PRIMITIVES.md`).

**G.1, per counted sample at the build's default** (the reference executor, the count-up's choice,
the rule; the base in brackets): rung 11's eight programs pass both numbers (the longest pause 1.28
to 2.84 ms, the share 0.16 to 0.60 %; the base 4.16 to 10.83 ms, 0.27 to 2.07 %); rung 10's churn
over 128 MiB passes (14.83 ms, 0.84 %; 61.59 ms, 13.22 %) and over 512 MiB (32.87 ms, 1.04 %; 232.67
ms, 12.89 %); **over 1 GiB it fails the pause number, 74.52 ms** (411.34 ms, 20.46 %), its share
passing by the run's length. At 15 workers and 15 copy threads (`par-15`) and under the reference
executor at 15 (`ref-15`) every counted sample passes both numbers; at 15 workers with the count-up
the 1 GiB churn fails (58.49 ms).

**Question 5.** The count-up chose a knee of 8 in 95 of 100 prelude starts and 8 of 9 counting
starts of the 1 GiB churn, 15 in the rest (once 4). On rung 10's three heaps its choice lies outside
10 % of the grid's best, which is 15 threads at every heap: 1.21, 1.37 and 1.46 times; every start
that chose 15 lay within 10 % of its own grid's best and every start that chose 8 outside it. **On
the 1 GiB churn the choice fails D92 where a larger count passes**: 58.01 to 58.49 ms at 15 workers
and 66.35 to 74.52 ms under the reference executor at a knee of 8, against 39.99 and 44.31 ms at 15.
On rung 11 the choice lies within 10 % on most programs; the misses are single collections of 10 to
16 ms among 1 to 2 ms ones. V₀ read 72 to 286 KiB and no counted collection fell below it. The
candidates for the administrator — as built, a floor of 15 on the release machine, 8, and the
count-up's mix (WS-R1P.4's lever, not read) — and what each reads are in `RESULTS.md`; the choice is
the administrator's.

**D.5's amendment: the factor is 2 500 per mille** (the integrator's word of 2026-11-13, after the
readings). On the counted samples at the count-up's choice the observer read 549 to 1 854 per mille
(167 collections of the first reading, p95 1 113, the highest the 128 MiB churn under the reference
executor at a knee of 4) and 549 to 1 813 in the kept repeat with the held heaps (165, p95 1 163);
rung 11's heaps stay below 64 MiB. 2.5 times keeps the flag silent on every counted sample here;
WS-P9.2 checks it on the x86-64 machines and may change it. **Its blind spot**: it compares a
collection with the count-up's own prediction, so a count chosen too low reads as on time — the 1
GiB churn at a knee of 8 reads about 1.0 times its prediction and still fails 50 ms. Question 5's
grid finds that case; the observer cannot.

**G.2.** The prelude: the session's count-up 11.09 ms median over 100 starts (10.14 to 12.44), V₀
143 KiB in 84 and 72 KiB in 16; the bench's own count-up 11.12 ms, its sweep's copies about 0.32 ms
(derived). The rule: B ÷ L about 7.3 under the reference executor's counts and 1.0 to 2.7 at 15
workers while growing; the share of an interval 1.25 % and 3.10 % (medians; at most 1.76 and 3.83 %)
against the base's 13 to 15 %; after the drop four quiet intervals and then halving steps down to
272 MiB (reference) and 64 to 110 MiB (15 workers). The resident set does not show the pages given
back (`ps`'s RSS keeps `MADV_FREE_REUSABLE` pages until the system takes them); a footprint reading
would. Shapes: a chain of 128 MiB pauses 45 to 50 ms at any count (the copy's worst shape, G.2); the
IDs read as their control and the weak objects and ephemerons scale to 8 threads (14.15 ms at one,
7.42 at 8). **One attempt's 128 MiB graph collected inside its attempt pauses 65 ms at one copy
thread, 87 at 4, 153 at 8 and 381 at 15**, against 49 down to 5 ms committed, the whole of it in the
parallel scan with even lanes: every object of the one label placed by a compare-and-swap on its
shared chunk word (A.4) is the suspected cause, not root-caused and not fixed here (the integrator
plans the fix). Idle servers: 190 to 220 ms of processor time a minute with the count-up's copy
threads parked, as at `--gc-threads 1` and as the base. Oversubscribed: 15 copy threads beside 15
busy threads 34.5 ms against 9.2 alone; the count-up started beside 15 busy threads chose one thread
and copied 103 to 116 ms a collection (D.4's "a start on a busy machine may count up short"). The
existing sections as they stand: about 0.05 ms of pause per MB live at every size and worker count;
the soak's pauses 2.14 % of its tests' time.

**G.3** (ADR-026 A.1's guard rows, three rounds, the six builds alternating; ρ the build's median
over the base's at L0 and L1): the reference suite 0.990 / 1.009; `tx_costs`' C.1 loop 1.005 /
1.011, its attempt rows 0.967 to 1.043; the interpreter's dispatch rows within about 2 % but `loop`
(1.021 / 1.012) and `Plain` (1.019 / 1.020) under the reference executor and `send` at L1 (1.034);
the allocating rows faster (0.30 to 0.89); the scaling rows 0.934 to 1.079. F item 1 apart, 5ce7f0f8
reads 0.973 to 1.037 against the base on every row, `Plain` 1.010 / 1.006. Their tolerance is the
administrator's.

**Start-up** (D96, D97): `run --eval nil` 24.46 ms with the count-up against 13.12 ms at
`--gc-threads 15` (the base 12.98): 11.35 ms a start.

**Departures.** (1) The plan's holds were split once (2026-11-13 16:44) so that none passes its
bound at that day's repeat rate; the commands' arguments unchanged but `--conds` and `--programs`.
(2) `ref-15` carries the session's knob `MANYTALK_GC_EAGER=1`: as built, `--gc-threads 15` under the
reference executor makes its copy threads only past 32 MiB live (B.4), so rung 11 would have copied
at one thread. (3) By WS-P8.2's and WS-P8.5's repeat rule (the integrator's word): H1 kept 6 of its
15 rounds marked and its repeat H1r none, H1r kept; H3 kept 29 of its 50 runs marked and its repeat,
split by conditions into H3ra and H3rb, 15 of 50, the repeat kept; both readings reported. (4) The
rule row's dropped phase runs 30 000 000 iterations under the reference executor and 12 000 000 at
15 workers, so that its shrinks show (the smoke's reading). (5) G.3's `tx_costs` reads
`plain,rollback` (A.1's guard command): the owned writes and reads of `rollback` are the ownership
test of A.1 item 4.

**Left for WS-P9.2** (the administrator's Linux and Windows machines): the same grids at the
machines' default workers and the count-up's choice; question 5 there; the factor checked there; the
single-attempt contention on x86-64; D.3's residual of a later collection's leader; B.3's seat order
and B.4's wait; the footprint before the load. The stage gates at 1 000 seeds are WS-H's.

## Implementation notes of slice WS-R1P.7 (ADR-032 D.4, D105, D107; 2026-11-14)

The administrator's decision D105 (2026-11-14), verbatim: "Re 1: my understanding of the reading is
that the scrap heap does not match "real heaps" to pick up 15 threads. This is, however, still an
observation of this particular machine and should not be over-generalized and "a floor of 8" would
likely be a bad idea on another Apple silicon model. My suggestion is to scatter in a significant
number of very small objects as "salt" and have a look if that works for Linux and Windows as well."
And D107: "3: it is ok that a busy machine results in a different tune-in as the machine can well
also stay busy. So a CLI override would be a better idea to handle this."

**What was built** (0d82c022; D.4's amendment): the salt in `Scratch`'s growth — pointer objects of
0 to 3 slots (`SALT_MAX_SLOTS`; uniform, their slots `nil`), a tree's share allocated in equal parts
after each of its pages and leaves and hung in its pages' free slots, its own generator so that
every share builds share 0's trees; the share one constant, `count_up::SALT_PERMILLE`, **0 as
committed** (the integrator's word: the interim share is the integrator's from these readings, the
administrator's after WS-P9.2), at most `MAX_SALT_PERMILLE` (700, what a tree's pages' free slots
hold with a fifth to spare); `CountUpPlan::salt_permille`; `CountUp::graph`, the graph as built and
its building time. The measuring knob: the features `count-up-salt` of `mt-heap`, `manytalk` and
`mt-conformance`, never shipped, `MANYTALK_COUNT_UP_SALT` read in `CountUpPlan::for_machine`;
check.sh lints it; the shipped binary does not hold the variable's name (its release build's bytes
searched: none; the knob build's: one). `gc_costs --salts` reads each counting condition of grids
G10 and G11 and the `prelude` row at each share and refuses a binary without the knob. The unit test
`the_salt_is_live_scattered_and_at_its_share` at 100, 250, 500 and 700 per mille on a real scratch
heap: the share within one point, every word allocated copied by a collection of the roots (live), 0
to 3 slots, every page and leaf followed by salt in address order and no run of salt above three
times a place's share, the trees and pages of share 0 object for object; read: within 0.05 per mille
of the share, the copied words equal to the allocated. D107: the CLI help of `manytalk` and of
`run`, `test`, `serve` and `verify`, `docs/understand/architecture.md` and D.4.

**The readings** (`benches/RESULTS.md`, "The count-up's salt on the release machine"; five holds
2026-11-14 02:44 to 05:14, one knob build for every condition, the shares 0, 100, 250 and 500 per
mille fixed before any reading and approved by the integrator):

- *The knee.* The session's count-up chose 15 in 11, 1, 6 and 32 of 100 starts at 0, 100, 250 and
  500 per mille; over rung 10's starts in 17, 0, 0 and 19 of 48. **No share makes 15 the usual
  choice**, and 100 and 250 make 8 nearly certain.
- *Rung 10 against `par-15` and `ref-15`* (question 5): no share within 10 % of the grid's best at
  any heap by D94's check (1.26 to 1.44 times `par-15`, 1.32 to 1.58 times `ref-15`); the `gc-log`
  starts that chose 15 read 0.87 to 1.01 times the best, those that chose 8 1.22 to 1.58 times. The
  1 GiB churn fails 50 ms at every share (67.12 to 72.73 ms under the build's default, 58.58 to
  59.41 at 15 workers), where 15 threads pass (41.18 and 46.13 ms).
- *Rung 11*: every program passes both numbers at every share, its longest pauses and time in pauses
  as at share 0 within single collections; V₀ (9 146 to 67 207 words) far below its copies.
- *Cost*: the knee's graph builds in 2.17, 3.04, 4.27 and 6.11 ms; the count-up takes 11.46, 13.41,
  15.54 and 18.60 ms and `run --eval nil` 23.88, 25.68, 27.93 and 31.04; inside the 100 ms budget
  (D97).
- *The observer*: 521 to 1 604 per mille at every share, below the factor of 2 500.

**Findings.** (1) The slice's hypothesis — that the copy's work per object, not the small objects'
share of the words, moves the knee — is not borne out: salt raised the graph's objects a word from
0.019 to 0.152, past rung 10's 0.054 to 0.057 and the image's 0.098, and the knee stayed at 8. (2)
An observation, not root-caused (D75): the knee's copy of 20 MiB takes about 1.1 to 1.5 ms at eight
threads, and the step of 15 is no faster than eight at any share, while rung 10's heaps copy 1.24 to
1.46 times faster at 15 than at eight; on this machine the knee seems bounded by the copy's
shortness rather than its mix. The copy's size is D95's; a look at it is not this slice's. (3) The
salt's slots are `nil` (the integrator's limit): it adds per-object work, no reference to trace. A
judgement: salt with references is worth a later look only together with a longer knee copy; not
built. **The share proposed: 0, the graph as built**; the interim share is the integrator's, the
administrator's after WS-P9.2 reads the same shares on the Linux and Windows machines.

**Departures.** (1) F, rung 11's fixpoint, is read in two holds, `default@0`, `@100`, `@250` and
then `default@0`, `@500`, `ref-15`, so that neither passes 45 minutes (the plan as approved);
`default@0` is read in both. (2) H3's first start was voided by its floor and restarted once, as the
round's rules allow. (3) `docs/maintain/development.md` gained the measuring build's row and check.sh its
clippy step. (4) `CountUp` gained `graph` and `CountUpPlan` `salt_permille`: public fields of
`mt-heap`'s count-up, which the session and the bench fill through `CountUpPlan::for_machine`.

## Implementation notes of slice WS-R1P.8 (ADR-032 D.4, after D105; 2026-11-14)

The integrator's brief after WS-R1P.7's finding 2 (on the knee's copy of about 20 MiB, 15 threads
were no faster than eight at any salt share): read whether the knee copy is too short, a cost
fixed per copy hiding 15 threads' gain — **(i) length**, with its remedies (a) a longer knee copy
and (b) the knee from the marginal rate —, and, added by the integrator before the first hold,
**(ii) reference density** (the scratch's pages refer to earlier trees every 64th slot) and **(iii)
slots holding a shared object** (a real heap's empty slots refer to `nil`, which the copy forwards
slot by slot; the scratch's are null words). This slice reads; nothing shipped changes, and D.4's
rule is not amended (the administrator's after the readings).

**What was built** (b699116d, 3fcb5f1c, ab285a65): one measuring feature, `count-up-salt` renamed
`count-up-knobs` (never shipped; check.sh lints it), with three knobs beside the salt's, each read
in `CountUpPlan::for_machine`: `MANYTALK_COUNT_UP_KNEE_TIMES=<n>` (1 to 16;
`CountUpPlan::knee_times` and `knee_words`, the copy as built times n, cut at `MAX_KNEE_COPY_BYTES`
and the session's ceiling, never lifted past either, never below the copy as built);
`MANYTALK_COUNT_UP_REF_STRIDE=<k>` (a divisor of 64; `CountUpPlan::ref_stride`, the same objects
built and references added from a generator of their own); `MANYTALK_COUNT_UP_NIL=1`
(`CountUpPlan::nil_stand_in`: one empty object installed as the scratch heap's `nil` before its
graph, which the allocator then fills every pointer slot with and the copy forwards as a real heap's
`nil` — `gc_par`'s `fwd` has no fast path for `nil`, which the collection forwards first as the
heap's root). `Graph::refs`, `slots` and `nil`. `beyond_cache_words`, `BUDGET`, `KNEE_GAIN` and
every other constant are unchanged; the shipped binary holds none of the knobs' names. `gc_costs
--knobs` lists variants; the `prelude` row adds the knee's copy, a start's peak memory
(`/usr/bin/time`) and remedy (b), computed by the bench from two copies' steps paired start by start
(no second size knob: the slice's choice).

**The readings** (`benches/RESULTS.md`, "The knee copy's length, references and nil on the release
machine"; hold H1, 2026-11-14 06:42:43 to 07:20:34, ten variants fixed before any reading: the copy
as built 1×, 2×, 4× and 8× at stride 64, strides 8 and 1 at 1× and 4×, the scratch's own `nil` at
1× and 4×). The verdicts on this machine:

- **(i) Length: not borne out.** (a) 2×, 4× and 8× made 15 the choice in 18, 26 and 17 of 100
  prelude starts (13 as built) and 3, 6 and 3 of rung 10's 24 (8 as built); the step of 15's rate
  over eight's is 0.94 to 1.01 at every length. Cost: the count-up 11.62, 22.90, 44.55 and 86.27
  ms at 1× to 8× (no `#budget`), a start's peak memory footprint 45.7, 89.2, 176.1 and 350.0 MiB.
- **(b), the knee from the marginal rate: no remedy.** With the fixed cost cancelled, the marginal
  rate of 15 over eight's is 0.96 to 1.05 and the rule over the steps' medians takes 8 at all nine
  pairs; it takes 15 in 23 to 49 of 100 pairs from the noise of a difference alone, at 30.25 to
  115.55 ms a start.
- **(ii) Reference density: not borne out.** Rung 10 is not dense in non-nil references (0.055 to
  0.067 a word against the scratch's 0.033); strides 8 and 1 (0.128 and 0.889 a word) leave the
  step of 15 no faster than eight (0.89 to 0.99): 15 in 7 to 20 of 100, 1 to 4 of rung 10's 24.
- **(iii) Slots holding a shared object: not borne out.** Rung 10's density is in references to
  `nil` (0.84 to 0.89 reference slots a word); the scratch's own `nil` (0.962) lengthens the steps
  and leaves 15 no faster than eight (0.92, 1.00): 15 in 8 and 25 of 100, 1 and 4 of rung 10's 24.
- No variant brings rung 10's choice within 10 % of the grid's best (1.24 to 1.51 times `ref-15`
  by the most), and the 1 GiB churn fails 50 ms at every variant (66.30 to 66.88 ms).

**An observation, unexplained** (D75): rung 10's heaps copy 20.5 to 27.6 MiB per ms at `par-15`
against 15.5 to 18.7 at `par-8` (WS-P9.1), while every scratch variant tops out at about 16 to 22
MiB per ms from eight threads on. Not read: the objects' size and shape; the from-space's layout and
locality (a churned heap's survivors scattered by earlier parallel copies, against a scratch traced
in about its allocation order); the session's heap against a fresh scratch.

**Departures.** (1) The integrator added hypotheses (ii) and (iii), their knobs and six variants
before the first hold. (2) **Holds H2 and H3 (rung 11 at `1x`, `8x` and `1x+s1`) were skipped** on
the integrator's word after H1: they protect rung 11 from a variant that would ship, and no variant
is a candidate; H2's driver was stopped in its pre-wait, no lock taken. (3) The feature was renamed
(WS-R1P.7's notes and section keep its name at 0d82c022). Every knob stays in the measuring feature,
for WS-P9.2's `prelude` row on the x86-64 machines; the shipped constants are unchanged.

## Implementation notes of slice WS-R1P.9 (ADR-032 D.5, D108; 2026-11-14)

The administrator's decision D108 (2026-11-14), verbatim: "Please try more threads on real
collections as you suggest as a last check. Then we leave it as it is and refer to  --gc-threads."

**What was built** (8a2e5e0a, cc99a530; D.5's paragraph "measuring build only, D108"): in the
measuring feature `count-up-knobs`, never shipped, under `MANYTALK_GC_PROBE=1`, the probe
`count_up::GcProbe` with `ProbeReading`, `ProbeOutcome`, `next_step` and `PROBE_KNOB`; the heap
consults it where a collection takes its count (`SharedHeap::collection_threads`) and after the
observer (`collect_world`, `probe_after`), and makes its threads after the comparison's round
(`ensure_probe_threads`, in `Heap::lead` after the round closes, B.4's place). `GcStats` gains
`probes`, `probes_kept`, `probe_in_use`, `last_probe` and `probes_passed`; `gc-log` the probe's
fields and `probe_passed=1`; `RuntimeDiagnostics copyThreads` a twelfth field `{ inUse. armed.
ended. probes. passed }` with the variable set (`mt-interp` gains the feature, `manytalk`'s turns it
on; the corpus is unchanged). `gc_costs --knobs off,probe` and G10's lines read it. Nine unit tests
on synthetic timings (kept, back, the cap and a Threadripper's steps, no probe where the rules
exclude one, void, an open attempt's collection, rung 10's 1 GiB churn as WS-R1P.8 read it, the
knob, the steps); check.sh lints `mt-interp` with the feature and runs the count-up's tests with it.
**The shipped build is unchanged**: every line is behind the feature, its binary holds no probe
name, and its `__TEXT,__text` is byte for byte the shipped build's of WS-R1P.8 (b7172b74…, ab285a65,
whose code main 2017d6c9 keeps but for four lines of rustdoc); the image is the same (459b2d5e…).

**Fixed before any reading, with the integrator**: the comparison is one collection of each — the
last observed collection at the count in use against the probe, live words copied per nanosecond
of pause, kept at `KNEE_GAIN` (5 %) or more —, since rung 10's 512 MiB and 1 GiB heaps have two
observed full collections under the reference executor; the confound of size stated (5.7 % from
size alone in WS-R1P.8's log of the 1 GiB growth); the threads made on demand outside a pause and
left parked when the probe loses; and the integrator's addition: no probe and no comparison in a
collection whose from-space holds an open attempt's chunk not discarded (a superset of the
collections that copy an open attempt's objects, the only fact known before the count is fixed),
for A.4's contention in G.2's single-attempt graph (153 ms at eight, 381 at 15).

**The readings** (`benches/RESULTS.md`, "More threads tried on real collections on the release
machine"; hold H1, 2026-11-14 09:18:23 to 09:36:05, rung 10 at `default@off`, `default@probe`,
`par@off`, `par@probe`, `par-8`, `par-15` and `ref-15`; hold H2, 09:38:42 to 10:01:05, rung 11 but
F; every probe start read 0 collections passed, rung 10 opening no attempt):

- **The 1 GiB churn passes 50 ms with the probe on**: 42.61 ms under the build's default (64.05
  off, `ref-15` 41.72) and 37.34 ms at 15 workers (57.14 off, `par-8` 56.84, `par-15` 37.94), on
  the pause number. Over the eight starts at the default the counted collection copied at 15 in
  six and at eight in two, the two whose probe went back: **a pass in six of eight starts**.
- **Flattered by size in the growth** (1 GiB, the reference executor): the probe is the growth's
  939 MiB copy against its 153 MiB one, on which 15 threads gain nothing (the probe's twins, the
  same collection in `default@off` and `ref-15`, 1.002), while the larger copy alone is 7.1 %
  faster a word: gains of 1.038 to 1.088 straddle `KNEE_GAIN`, kept in five of seven starts. The
  collections after it scale (the counted one 1.53 times faster at 15), so the outcome is **a
  coin toss whose winning side is right**.
- **Deflated by position in the loop** (128 MiB, the reference executor): the comparison is the
  loop's first collection, whose survivors are the setup's compact copy, and the probe the second,
  1.54 times slower at equal threads; the probe read 0.854 to 0.890 and went back in all seven
  starts where its twins read 1.348: **seven false losses**, harmless here (13.25 ms) but question
  5's miss stays (1.23 times `ref-15`).
- **Real everywhere else**: at 512 MiB under the reference executor (twins 1.367, kept 7 of 7)
  and at 15 workers at every heap (truth 1.19 to 1.51, kept 23 of 23); question 5 is then within
  10 % of `par-15` at every heap and of `ref-15` at 512 MiB and 1 GiB.
- **Rung 11 makes no probe**: its heaps stay below 64 MiB, so 660 collections a condition read 0
  observed, 0 probes, 0 passed; every program passes both numbers (H2 disturbed: 37 of 75 runs
  kept marked). Under the variable the suite reads 1 727 passed and **1 known failure**,
  `InspectorPrimitivesTest`'s pin of `copyThreads`' eleven fields, which the twelfth breaks
  (accepted by the integrator as documented; the corpus unchanged).

**What WS-P9.2 must read** (`benches/RESULTS.md`): the same grid at the machine's counts, each
keep and each going back beside its truth on its own collection and on the counted ones; a keep
is harmful only where the steady-state collections are slower at the step, which D.2 expects on
Linux's memory past about 15 to 30 threads.

**Departures.** (1) `par-8` joined H1 before its first reading (the integrator's size-matched
truth names it): the chain was stopped in its pre-wait, no lock taken, and restarted. (2) **H3
(F) and H2's repeat were skipped** on the integrator's word (2026-11-14 10:46): on rung 11 the
probe cannot fire, so they would only read the noise between two runs of the same collector; F is
not read under the probe, H2's numbers are labelled disturbed, and H3's driver was stopped in its
pre-wait after 45 minutes, no lock taken. (3) The
reference executor's truth is read on each probe's twin collections (the same index of the same
sample, which the steps clock places at the same words) rather than by size: at 128 MiB both
collections are 148 MiB and differ 1.5 times in speed at equal threads by their position. (4) The
copy's rate per word is a pause's live words over its pause, the observer's measure; nothing of
`gc_par` changed.

## Implementation notes of slice WS-P9.2, Part B on Windows (ADR-032 G.1, H; 2026-11-14 and 15)

The administrator, 2026-11-14 18:22: "The Windows machine is now available ahead of time and yours."
Part B read the build, main 5203bcd9, beside its base, main 79938907, on the administrator's Windows
machine (64 cores, 128 logical processors in two groups, the default 63 workers, the count-up's
steps 2 to 63) in fourteen holds from 2026-11-14 18:34 to 23:59, under D55's 1 % and with ProBalance
off, by Part A's plan as the integrator approved it. Every number is in `benches/RESULTS.md`, "The
collector's build on the administrator's Windows machine", with the method, the holds, the binaries'
hashes and the commands. Nothing was built and nothing in the repository's code changed; no floor,
cap, default or tolerance is proposed (D95, D108).

**The readings, against D92's numbers and question 5:**

- **G.1 at the build's default**: every counted sample passes but rung 10's 1 GiB churn, which fails
  the pause number at **96.43 ms** (61.66 to 96.43 over its starts at knees of 8, 4 and 8); at 63
  workers with the count-up it fails at 80.21 ms. **At 63 copy threads every counted sample passes
  both numbers** (`par-63` 9.32 to 18.38 ms on rung 10, `ref-63` 12.74 to 18.83), and so do 16 and
  32 threads; 8 threads fail the 1 GiB churn (65.56 ms).
- **Question 5 fails on every rung 10 heap**: the grid's best is 32 threads at 128 MiB and 63 at 512
  MiB and 1 GiB, the count-up's choice 1.66, 2.70 and 4.36 times it; no single start lies within 10
  %, a knee of 16 coming closest. The count-up chose 8 in 34 of H1's 48 counting starts and 16 in
  12. On rung 11 the choice lies within 10 % on S, T2, T5 and F1 and outside on T1, T3, T4 and F.
- **ADR-033 E.5**: at the count-up's knee the largest live heap copied under 50 ms is 553 MiB, R
  about 19 to 21 MiB/ms; at 63 threads 2 175 MiB, R growing with the heap to 86 MiB/ms at 4 337 MiB.
- **D105's salt and WS-R1P.8's knobs**: salts 250 and 500 and the knee copy at two and four times
  make 16 the usual knee, none 32 or 63; the count-up takes 25 ms as built (D97's 100 ms), 47 at
  salt 500, 104 to 110 at four times and ends by the budget at eight times. **H13** (the plan's
  rule: a knee of 16 lies within 10 % of the grid's best at 128 MiB): every start that chose 16
  passes the 1 GiB churn (35.1 to 37.7 ms) and every one that chose 8 fails it (59.5 to 62.0), so
  salt 500 and the four times' copy with its own `nil` pass on all three `gc-log` starts.
- **WS-R1P.9's probe (not shipped, D109)**: at 1 GiB its last probe goes back in every start under
  both executors, and the churn fails as without it (61.48 and 60.61 ms). The growth deflates it:
  the growth's 939 MiB copy is slower at 16 threads than at 8 in the count-up's own sessions (0.59),
  while the counted collection is 1.81 times faster at 16. At 512 MiB it keeps 16 under the
  reference executor (real) and goes back at 63 workers; at 128 MiB the release machine's false
  losses under the reference executor recur, and at 63 workers a keep of 32 from 16 is flattered
  (0.98 on the counted collection). **The probe's twins differ by condition here**: under
  `--gc-threads` the growth copies 2.5 times slower than in the count-up's own sessions at the same
  count, the steady state alike, so the verdicts follow the count-up's own sessions.
- **The observer's factor**: the flag stayed down in every start, but 29 of 321 observed collections
  read past 2 500 per mille (at most 4 051), every one at 16 threads; at 8 at most 2 365. The factor
  stands as the integrator set it; whether a longer session at a knee of 16 would raise the flag is
  not read.
- **B.3/B.4's proxy** (`parw<k>-k`, no worker left waiting): with 63 − k workers waiting a
  collection pauses 0 to 13 % longer than with none at 16 and 32 threads, a reading and no change.
- **D.3's residual**: the leader pinned onto copy thread 0's core reads 4 to 5 % longer at 16 copy
  threads and nothing at 63, inside the starts' spread. **V₀ by group**: 18 367 words in 84 of 100
  starts with the leader in group 1, 9 198 in 82 to 89 in group 0, the knee unmoved.
- **The single-attempt graph** pauses twice as long at 4 and 8 threads as at one inside its attempt
  (113.70 and 109.37 against 55.91 ms) and back to one thread's at 63; committed it scales to 32.
  **Idle servers** with 62 parked copy threads read 94 to 172 ms a minute, as the others. **The
  footprint before the load**: the count-up adds about 50 MiB of working set and commit and 27 ms to
  `run --eval nil`.

**Departures.** (1) The plan's H12 was split, with the integrator's approval: `h12-seats` (B.3/B.4)
and `h12b-probe`, which reads the fixed counts 8, 16, 32 and 63 under both executors in the probe's
own rounds, on the measuring build, so that each keep's truth stands beside it. (2) WS-R1P.9 merged
before Part B, so C is main 5203bcd9 and the probe ran (the integrator's brief). (3) H13 added the
variant as built (`0`) as the same rounds' control. (4) ProBalance's `OocOn` before H1 was read by
hand: the driver read Process Lasso's file, which is UTF-16, as absent; fixed for H2 onward. (5) The
probe's reference twins are taken from the count-up's own sessions first, `ref-<n>` beside, for the
confound above; under the parallel executor the growth's probes find no fixed count's collection of
their size within 25 %, read as no match. (6) Part A's tools were copied and fixed in the slice's
scratch: a quote in a `${…:?…}` message that bash 3.2 read as a string, the bench's path (cargo
prints it with backslashes on Windows) and the UTF-16 file above.

**Not looked into (D75)**: why the knee stays at 8 or 16 where 63 threads copy fastest, why the
growth's copies are slow and lose from threads (and slower under `--gc-threads`), why one attempt's
graph pauses longest at 4 and 8 threads, why D.3's sample copies slower at 63 than at 16, and why V₀
doubles with the leader in group 1.

## Implementation notes of slice WS-P9.2, Part B on Linux (ADR-032 G.1, H; 2026-11-15)

The administrator, 2026-11-14: "Sunday for quite Linux and Windows machines is fine."; 2026-11-15
01:12: "The linux machine is now silent." Part B read the build, main 5203bcd9, beside its base,
main 79938907, on the administrator's Linux machine (the Windows machine's processor, 64 cores and
128 logical processors in one group and one NUMA node, the default 127 workers, the count-up's steps
2 to 63) in thirteen holds from 01:14 to 06:38, under D55's 1 % (every reading at or below 0.14 %),
by Part A's plan with the Windows half's approved departures. Every number is in
`benches/RESULTS.md`, "The collector's build on the administrator's Linux machine", with the method,
the holds, the binaries' hashes (the images the release machine's) and the commands. Nothing was
built and nothing in the repository's code changed; no floor, cap, default or tolerance is proposed
(D95, D108).

**The readings, against D92's numbers and question 5:**

- **G.1 at the build's default**: every counted sample passes but rung 10's 1 GiB churn, which fails
  the pause number at **84.29 ms** (29.44 at a knee of 32, 84.28 and 84.29 at 8); at 127 workers
  with the count-up it fails at 135.75 ms. **At 63 copy threads every counted sample passes both
  numbers** (`par-63` 15.56 to 40.40 ms on rung 10, `ref-63` 15.52 to 26.85), and so do 32 threads;
  **16 threads fail the 1 GiB churn here (68.93 ms; 34.31 on Windows)**, 8 fail 512 MiB and 1 GiB.
  Rung 10's pauses run 1.7 to 2.5 times the Windows machine's at the same count.
- **Question 5 fails on every rung 10 heap at 127 workers** (1.86, 1.56 and 3.36 times the grid's
  best, 32 threads at 128 MiB and 63 at 512 MiB and 1 GiB); under the build's default it holds at
  512 MiB (1.05). Start by start the knee is 32 or 8 here (32 in 22 and 8 in 19 of H1's 48 counting
  starts, 16 in 6, one `noBreakEven` start at 1), not Windows' 8 or 16: under the default every
  start that chose 32 lies within 10 % and every one that chose 8 outside. On rung 11 the choice
  lies within 10 % on S, T1, F and F1 and outside on T2 to T5, the grid's best 16 or 32.
- **ADR-033 E.5**: at a knee of 8 the largest live heap copied under 50 ms is 553 MiB under the
  default and 283 MiB at 127 workers, R about 7 to 17 MiB/ms; at a knee of 32 2 175 and 1 094 MiB, R
  13 to 51; at 63 threads 2 175 MiB, R growing to 50 MiB/ms at 4 337 MiB.
- **D105's salt and WS-R1P.8's knobs**: as built the `prelude` row's knee is 16 in 72 and 52 of 100
  starts; the salts and the knee copy at two times keep 16 the usual knee, none makes 32 or 63
  usual; the count-up takes 30.7 to 33.4 ms as built against D97's 100 ms (about 34 ms of a start),
  39.9 to 59.0 at the salts, 62.6 at two times, and **every variant at four or eight times ends by
  the budget in every start**. **H13 did not run, by its rule**: a knee of 16 reads 1.127 times the
  grid's best at 128 MiB (Windows 1.099, which ran it); the integrator kept the rule.
- **WS-R1P.9's probe (not shipped, D109)**: under the default at 1 GiB its probe from 16 goes back
  in every start and the churn fails with it on as off (54.10 and 50.78 ms), though 32 threads are
  1.86 times faster on the counted collection; the growth deflates it as on Windows, the twins'
  confound milder (1.24 times). At 512 MiB it keeps 32 from 16 in every start (real) and the pause
  number halves (21.27 against 40.36 ms); at 127 workers the starts that kept 63 pass 1 GiB (31.11,
  32.94 ms) and the one that kept 16 from 8 fails it (73.51). `ref-63` reads 26.65 ms in the same
  rounds.
- **The observer's factor**: the flag stayed down in every start; 8 of 330 observed collections read
  past 2 500 per mille (at most 2 852), every one at 8 threads, where on Windows they were at 16.
- **B.3/B.4's proxy** (`parw<k>-k`, no worker left waiting): with 127 − k workers waiting a
  collection pauses 11 to 46 % longer than with none (Windows 0 to 13 % at 63 workers), the most at
  16 threads, and still 15 to 18 % at the cap; a reading and no change.
- **D.3's residual**: none reads here; the leader pinned onto copy thread 0's processor or its
  sibling collects 15 to 19 % faster at 16 threads than left to the scheduler, and within 7 % at 63.
- **The single-attempt graph** pauses 1.5 to 1.7 times as long at 4 and 8 threads as at one inside
  its attempt, as on Windows; committed it scales to 32. **Idle servers** with 62 parked copy
  threads read 70 to 80 ms a minute, as the others. **The footprint before the load**: the count-up
  adds about 57 MiB of resident set and 34 ms to `run --eval nil`.

**Departures.** (1) As on Windows, H12 was split (`h12-seats`, here with `parwcap-cap` as the plan
says, and `h12b-probe` with the fixed counts beside) and C is main 5203bcd9 with the probe. (2) The
chain was started at 00:44 behind a not-before gate of 08:00:00; on the administrator's word at
01:12 the integrator lifted it, and the waiting chain was stopped at its gate by its stop file (no
hold begun, no lock taken) and started again at 01:13. (3) H13 did not run, by its rule; for the
comparison with Windows the 1 GiB churn is read by the knee from H1's starts. (4) The tables of
question 5, E.5 and the probe split by the knee or the copying threads where the knee differs start
by start, in the slice's scratch tools beside Part A's. (5) Part A's tools were copied and fixed in
the slice's scratch: the build directory made absolute (Linux's relative target directory sent
cargo's output under the source tree), the detached start of `linux.sh` no longer holding ssh open,
the bash 3.2 quote, a TERM handler in the hold driver (the tree stopped and the lock released), a
not-before gate in `chain.sh`.

**Not looked into (D75)**: why the knee is 32 or 8 here start by start, why rung 10 pauses 1.7 to
2.5 times the Windows machine's at the same count, why waiting workers cost so much more here, why a
pinned leader collects faster than an unpinned one, why D.3's sample copies slower at 63 than at 16,
and why one attempt's graph pauses longest at 4 and 8 threads.

## Implementation notes of slice WS-H6.1 (ADR-032 H; D94 question 11, D107 to D109; 2026-11-15)

The documents and the version of release 0.4.0 (the administrator, 2026-11-15 10:04: "Please go on
with WS-H."), on branch `ws-h6.1` from main a5ffc043, 2026-11-15 from 10:07. Slice WS-H6.2 adds
G.4's checks to the release gate beside it and owns `scripts/release-gate.sh`, its test and the
gate's documents; the CHANGELOG's cut, `README.md`, `SECURITY.md`'s table, the gates, the acceptance
and the tag are the integrator's. No collector code changed; untimed throughout.

**The version** (`0.3.0` → `0.4.0`, "ManyTalk 0.3" → "ManyTalk 0.4" where a text names the current
series): `Cargo.toml` and its 18 members in `Cargo.lock`; `corpus/System/StagedConformance.class.st`
(the record's `'0.4.0'`, its comments, the statement's heading); `corpus/Conformance-Statement/`
(`StagedConformanceTest`'s three asserts and comment, `package.st`, the two describer fixtures'
comments); `crates/manytalk`: `USAGE`'s rustdoc example, `tests/cli.rs`' version line and
`tests/statement.rs`' print string; `tools/tests/test_package.py` (the version line, two archive
names) and `test_package_zip.py`; `docs/maintain/development.md`'s `manytalk version` row;
`docs/maintain/conformance.md`'s results schema example and the staged-conformance statement, its heading
"of ManyTalk 0.4" with `tools/spec_matrix.py`'s `STATEMENT_HEADING` (WS-D's file, a commit of its
own, as for 0.3); `docs/learn/getting-started.md`'s opening, archive names, section 14 and its anchor;
`docs/understand/architecture.md`'s debugger row, `docs/use/glossary.md`'s statement row and `corpus/README.md`'s
`Conformance-Statement` row. `manytalk --version` prints `manytalk 0.4.0 (image format 1, bytecode
2, runtime layout 10)`: **the image format, the bytecode and the runtime layout are 0.3.0's**
(E.9). From `v0.3.0` to a5ffc043 `crates/mt-bytecode/src/layout.rs` and
`crates/mt-core/src/layout.rs` are unchanged and `crates/mt-heap/src/image.rs` changed in its
error variants and the save's call alone (WS-K15, WS-R1P.1, WS-R1P.3), no format constant; the
kernel image's bytes differ from 0.3.0's by the statement's string, the corpus's changes and the
one-thread copy's layout (A.2).

**Left alone, with the reasons**: `scripts/release-gate.sh` and `tools/tests/test_release_gate.py`
(WS-H6.2's, the version lines included), `docs/maintain/conformance.md`'s "The release gate" (its lines
naming 0.3.0: step 8's paragraph, table row 8 and its test; WS-H6.2 edits the section),
`docs/maintain/development.md`'s `release-gate.sh` row (WS-H6.2's); `CHANGELOG.md`, `README.md` (its status,
paragraph, archive commands and the statement's link anchor `#…-of-manytalk-03`, which the
heading's rename makes `-04`), `SECURITY.md`'s table, `docs/maintain/roadmap.md`, `docs/understand/history.md`, the
ADRs' records and `RESULTS.md`'s sections (the integrator's or the administrator's);
`CONTRIBUTING.md`'s list of releases and "ADR-028 for 0.3.0" in "The release" (adjacent to the gate
list, WS-H6.2's; the sixth release is the integrator's to add); and every line naming 0.3.0 as
history — the architecture's and getting-started's section names of `RESULTS.md` ("ManyTalk 0.3:
…"), "a round after 0.3.0" in getting-started's limits, `tools/tests/helpers.py` and
`test_stage_plan.py`'s gate history, `conformance/samples/results-sample.json`'s `0.0.0`.

**The documents** (Part A; every name cited read in the code on the base):

- `docs/learn/getting-started.md`: section 13, the collector in 0.4 — the copy in the same stop, the
  count-up at every start and its cost on the three machines (11, 27 and 34 ms of a start; 3.5, 50
  and 57 MiB before the image loads), `RuntimeDiagnostics copyThreads` with a real start's record,
  the heap rule, the ceiling, `--heap-limit` and `--heap-fixed` (moved from section 3, which
  points there) — and `--gc-threads` (and `MANYTALK_GC_THREADS`) for its two cases, each an advice
  with its readings, not a default (D95, D108): a busy machine (D107; WS-P9.1's `oversubscribed`
  row) and large live heaps, from about half a GiB live the cores less one, 15 on the release
  machine and 63 on the administrator's Windows and Linux machines (the 1 GiB churn 74.52, 96.43 and
  84.29 ms at the default against 44.31, 18.83 and 26.85 ms at that count, every counted sample
  passing both numbers there; RESULTS.md's WS-P9.1 and two WS-P9.2 sections). Section 14 "What
  0.4 leaves out" gains the collector's known limits; sections 14 and 15 renumbered.
- `crates/manytalk/src/cli.rs`: every help text's `--gc-threads` entry (the general help, which
  the Windows build prints too, and `run`, `test`, `serve`, `verify`) gains "from about half a GiB
  live, give the cores less one (D109)" beside D107's line; pinned in its help test and in
  `tests/cli.rs` on the binary's `--help` and `help run`.
- `docs/understand/architecture.md`: mt-heap's row of the layers; the parked collector's note (released as
  0.4; ADR-033 and ADR-034 designed, not built); the copy threads made by the count-up or, under
  `--gc-threads`, after the first collection past 32 MiB live; large live heaps beside D107's
  busy start; the probe in the measuring build alone (D109); the salt 0 as shipped, the count-up
  left as it stands (D108); the observer's factor and its blind spot.
- `docs/use/glossary.md`: break-even volume, ceiling, copy thread, count-up, heap rule, knee, observer.
- `docs/maintain/conformance.md` (the statement, above), `docs/use/web-tools.md` (the Collections section's and
  `diag.collections`' `lastLiveWords` as the copy's exact count, C.3; `copyThreads` read in the
  workspace), `CONTRIBUTING.md` (`mt-platform`'s foreign calls on macOS and Linux since D94; the
  weak compare-and-swaps in retry loops are twelve, the copy's three among them, each read).

**Findings, not changed** (rustdoc outside the brief's files): `manytalk`'s `default_gc_threads`
("until slice WS-R1P.4's count-up chooses the count") and `HeapConfig::copy_threads` (the same
clause) describe D.6's count as interim, where it is the count-up's fallback and `--gc-threads`'
absence of one; `mt-interp`'s `copy_thread_stats` says the mismatch is "`false` while its factor
is unset", set to 2 500 per mille since WS-P9.1. G.2's single-attempt contention (WS-P9.1's
`shapes` row: 65 ms at one copy thread, 381 ms at 15) is not fixed on the base; it is named among
the known limits below and in getting-started's.

**Drafts for the integrator** (not in the files):

- *`README.md`'s status row*: "| The parallel copying collector: ManyTalk 0.4 | — | done
  (2026-11-xx): ManyTalk 0.4 for macOS and Windows — the language, the tools, Level 0's two forms
  and the formats 0.3.0's, with ADR-032's collector: one stop-the-world collector whose copy the
  stopped workers and the heap's copy threads make together, the serial copy its one-thread
  setting and kept in the tests as the oracle; the reference executor copying with threads, its
  collection points repeating per seed by exact counts; a count-up at every start choosing the
  threads per collection (about 11 ms of a start on the release machine, 27 and 34 ms on the
  owner's 64-core machines), `--gc-threads` and `--gc-placement` its overrides; a heap rule keeping
  pauses near 2.5 % of the time under a ceiling of a quarter of physical memory, `--heap-limit` the
  ceiling and `--heap-fixed` the hold; foreign functions on macOS and Linux for the copy threads'
  placement, the memory and the pages given back (D.8). On every counted sample but one the
  default meets the owner's 50 ms and 5 % on all three machines read (rung 11's eight programs at
  most 8.03 ms and 1.00 %; rung 10's churn over 128 and 512 MiB at most 32.87 ms); the churn over
  1 GiB passes at the cores less one (18 to 44 ms) and not at the count-up's choice (74.52 to
  96.43 ms), for which the documents advise `--gc-threads` (D108, D109). The corpus's <n> tests:
  <passed> passed and <skipped> skipped; the release gate <…>; ADR-032 accepted as built <D…>;
  tagged `v0.4.0` with both archives |".
- *`README.md`'s paragraph*, replacing "ManyTalk 0.3 implements …" in its first sentences:
  "ManyTalk 0.4 implements the reference language — stages 1 to 6 under both executors, Level 0
  disabled — in every execution without `--level0`, with restricted Level 0 behind `--level0` and
  broader Level 0 behind `--level0=broad` as in 0.3. What it adds is its collector (ADR-032):
  collections still stop the world, but the stopped workers and the heap's own copy threads copy
  the survivors together, a count-up at every start choosing how many, so that on the release
  machine a loop churning a 512 MiB live heap pauses 32.87 ms a collection where 0.3 paused
  232.67 ms; from about half a GiB live `--gc-threads` with the cores less one is the advice
  (the README's link to the getting-started guide, section 13)." The statement's link becomes
  `docs/maintain/conformance.md#the-staged-conformance-statement-of-manytalk-04`; the archive commands and
  line 191's "statement of ManyTalk 0.3" name 0.4; the baseline's sentence names the candidate's
  section.
- *The CHANGELOG cut's first line*: "ManyTalk 0.4 (ADR-032's build, the engine plan's step R1P):
  the parallel copying collector — one stop-the-world collector whose copy the stopped workers and
  the heap's copy threads make together, a count-up at every start choosing its threads, a heap
  rule under a ceiling of a quarter of physical memory — with the language, the tools and Level
  0's two forms as in 0.3; for macOS on Apple Silicon and Windows 11 on x86_64, with image format
  1, bytecode 2 and runtime layout 10 as in 0.3. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13) on
  both platforms; the archives `manytalk-0.4.0-macos-arm64.tar.gz` and
  `manytalk-0.4.0-windows-x86_64.zip`, which replace 0.3.0's as the supported series' (D45), hold
  `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`, `corpus/`, `spec/` and the documents,
  each with its SHA-256 beside it. The release gate over 1000 seeds <…>."
- *The cut's Known limits*, the collector's bullets beside 0.3's carried forward:
  - **The count-up's choice on large heaps.** Its knee is read on a copy of some tens of MiB and
    stopped mostly at 8 on the release machine, at 8 or 16 on the administrator's Windows machine
    and at 8, 16 or 32 on the administrator's Linux machine, where rung 10's churn over 1 GiB live
    fails the 50 ms pause at the build's default (74.52, 96.43 and 84.29 ms) and passes at the cores
    less one (44.31, 18.83 and 26.85 ms under the reference executor); question 5's check (the
    choice within 10 % of the grid's best) fails on rung 10's heaps on all three machines, but for
    the Linux machine's 512 MiB under the default (1.05 times). From about half a GiB live give
    `--gc-threads` the cores less one (15 on the release machine, 63 on a 64-core Threadripper;
    `MANYTALK_GC_THREADS` alike): an advice from three machines' readings, not a default (D108,
    D109). A start on a busy machine counts up short and keeps that count for the
    session: give `--gc-threads` there too (D107).
  - **The probe of more threads is not shipped** (D109): trying the next count up on a session's
    own full collections passed the 1 GiB churn in six of eight starts on the release machine, but
    its one-collection comparison was flattered by a heap's growth and deflated by a collection's
    place in a loop, and on the x86-64 machines its 1 GiB probe under the default went back in
    every start; it stays in the measuring build `count-up-knobs` (`MANYTALK_GC_PROBE=1`).
  - **Zoning and sliding compaction are designed and not built**: ADR-033 (zones by age and by
    provenance, the store site's contract of D101) and ADR-034 (sliding compaction, D102, D104),
    both Proposed, come after 0.4.0 and before the JIT's design round. Every collection copies the
    whole live heap, so a pause grows with it: 18 to 44 ms for 1 GiB at the cores less one.
  - **One attempt's large graph** collected while its attempt is open pauses longer with more
    threads — 65 ms at one copy thread and 381 ms at 15 for 128 MiB on the release machine, 1.5 to
    2 times one thread's at 4 and 8 on the x86-64 machines —, the suspected cause the threads'
    contention on the attempt's shared copy chunk (A.4); not fixed.
  - **The count-up's cost**: every start of `run`, `test`, `serve` and `verify --fixpoint` pays
    about 11 ms on the release machine and 27 and 34 ms on the administrator's Windows and Linux
    machines, and holds 3.5, 50 and 57 MiB more before the image loads; `--gc-threads` skips it.
  - **The reference executor's heap** is sized for one thread's pause (κ = 0.11, E.7), so it holds
    more memory than the parallel executor's for the same program, and under a Level 0 form it
    copies at one thread whatever `--gc-threads` says (the method cache's address-indexed entries;
    question 2's scope as amended).
- *`SECURITY.md`'s supported versions*:
  "| 0.4.x — `main`, from which ManyTalk 0.4 is cut (version `0.4.0`, ADR-032 H as the owner's
  decision D94, question 11, took it) | yes: security fixes land on `main` and ship in the next
  0.4.x archive |" and "| 0.3.x — ManyTalk 0.3, the tag `v0.3.0` | no: its support ended with the
  cut of 0.4.0; upgrade to 0.4.x |" above the 0.2.x, 0.1.x and milestone rows as they stand (whose
  "upgrade to" names the series of their own cut). Optional, for its known limits: a session's
  heap may grow to its ceiling, a quarter of physical memory by default, before an allocation
  fails; `--heap-limit` bounds it.
- *A CHANGELOG line under `[Unreleased]`*, should the cut want one: "Slice WS-H6.1 (ADR-032 H; D94,
  D107 to D109): the documents and the version of ManyTalk 0.4 — the version 0.4.0 everywhere but
  the release gate's (WS-H6.2's); a collector section in `docs/learn/getting-started.md` with
  `--gc-threads` for a busy machine and for large live heaps, the CLI help's advice beside D107's,
  the architecture, the glossary, the web tools and the statement of 0.4."

**The checks** (the release machine, 2026-11-15). `python3 -I tools/docs_check.py` and
`tools/spec_matrix.py --check` green. `scripts/check.sh` green on 842455b1 under the measuring lock
(10:31:26 to 10:55:18): the cargo tests' counts line for line and the image suite's equal to the
base's (WS-P9.2's log of 5e42ee1a) — 1 858 tests, 1 728 passed and 130 skipped under both
executors; `Conformance-LevelZero` 82, 48 passed and 34 skipped under `--level0` and 82 passed
under `--level0=broad`, under both. The fixpoint over the whole corpus: 7 093 methods, 7 979
blocks, 0 differences. `scripts/release-gate.sh --dry-run` lists its 21 steps; step 8's version
check, run alone, fails as expected until slice WS-H6.2's gate is merged — against the gate's
0.3.0 at `Cargo.toml`'s 0.4.0, and against 0.4.0 at the CHANGELOG's `## [0.4.0]` heading alone,
the cut's. The release `manytalk` built in the worktree, SHA-256
923628f1a6e2a0e5a6e144fe0105e37b6e10f89dc3c11ddd2e33156e30c30643 (a build elsewhere embeds other
source paths), prints `manytalk 0.4.0 (image format 1, bytecode 2, runtime layout 10)`; the kernel
image it builds, byte-identical twice, SHA-256
018ae522d36fc508657b8dcb8cbfd34e9c806450700fed4ed5f5f6d7f629a297 (corpus hash 6c473973…). After
842455b1 the tree changed by these notes alone.

## Implementation notes of slice WS-H6.2 (ADR-032 G.4, H; 2026-11-15)

Built on branch `ws-h6.2` from main a5ffc043 (the administrator, 2026-11-15 10:04: "Please go on with WS-H.",
the administrator's Windows machine and its share made available the same day). Untimed throughout:
every time below is data. No change to the collector's code.

**What was built.** The release gate's **step 1d**, numbered as the stage gates' companion after
steps 1 to 1c (`scripts/release-gate.sh`; `docs/maintain/conformance.md`, "The collector's checks (step
1d)"), runs G.4's checks that steps 1 to 1c and `scripts/check.sh` do not, at **the machine's
counts** — `tools/gc_checks.py counts` (new) reads `tools/machine.py`'s facts: 1, 4, 8, the cores
less one and, where that is more, the logical processors less one, so 1, 4, 8, 15 on the release
machine and 1, 4, 8, 63, 127 on the administrator's Windows machine —, each part a step of its own
in the summary with its limit, log, wall time and peak, every copy count's copy threads with the
heap (`MANYTALK_GC_EAGER=1`). Step 0 builds the oracle (`copier-oracle`, `gc-log`, into
`target/oracle`); `release_version=0.4.0` (H, D94 question 11), with `test_release_gate.py`'s pins.
Where each item of G.4 runs:

- `cargo test -p mt-heap` at the counts: `gc-heap-tests`, with `MT_COPY_COUNTS` and the stage
  gates' test threads, the test profile as G.4 names it (step 7 runs the same at 1, 4, 8, 15);
- the image suite under both executors at those counts: `gc-suite-reference-K`,
  `gc-suite-parallel-K` (`--gc-threads K`, the parallel executor at its default workers);
- GC stress at the cores less one: `gc-stress-reference`, `gc-stress-parallel`
  (`MANYTALK_GC_STRESS=2000`);
- the aligned comparison against the oracle: `gc-aligned-suite`, `gc-aligned-fixpoint`
  (`tools/gc_checks.py aligned`, `MANYTALK_GC_STRESS=10000`, `Copier` twice and every count at once,
  every collection's record compared and their number);
- C.3's determinism test under the rule and under `--heap-fixed`: `gc-determinism-rule` (with
  `MANYTALK_GC_STRESS=1000`) and `gc-determinism-fixed` (`--heap-fixed 16M`), `tools/gc_checks.py
  determinism` over the interleaving rows' seeds 1..300, each seed at one copy thread twice, at the
  cores less one and under the count-up;
- the restore test: inside `gc-heap-tests` (`tests/properties.rs`), and step 7;
- the model check: step 7 (`copy_model.rs`, run whole by `cargo test`);
- the oversubscription soak: `gc-oversubscribed`, the stage-6 soak's selection under the parallel
  executor and `MANYTALK_GC_STRESS=2000` at twice the logical processors' copy threads, seeds
  1..min(N, 100);
- the stage gates 6 to 8 at 1 000 seeds: steps 1 to 1c; the independent review: done before
  WS-R1P.1 merged.

**The rehearsals** (the step alone through the gate's own step runner, `--seeds 100`): every part
passed on both machines, in 775 s on the release machine (10:55 to 11:08, under the measuring lock)
and 1 484 s on the administrator's Windows machine (a clone from a bundle over the share, detached
through WMI, 10:39 to 11:05, the job with its builds 1 541 s); the soak the longest part, 255 s and
755 s. Both machines copied the same words in the same collections: the suite's 947 collections
1 556 869 529 words and the fixpoint's 2 902 collections 5 824 916 360 words, at every count and
under the oracle. The determinism test: 300 seeds alike four ways under each setting on both, 13 976
collections and 18 900 traces under the rule, 600 collections under the fixed heap. The numbers per
part are in `docs/maintain/conformance.md`. Afterwards the Windows work directory (its toolchain override
unset) and the share's folder were removed, and no process of the slice was left there.

**Departures.**

1. *The aligned comparison reads every collection of a suite without the tests whose allocation
   depends on time*, where WS-R1P.1 and WS-R1P.2 compared over the collections the oracle's two
   runs repeated (501 and 957 of about 1 150). That prefix is not a sound verdict for a gate: in
   this slice's first probe the oracle's runs agreed on 958 and both counts' runs parted at 957;
   in another the one-thread runs and the multi-thread runs parted at 501, split by their speed.
   Per class, three runs each at one copy thread under `MANYTALK_GC_STRESS=1000`, only `BorrowTest`,
   `HttpServerTest` and `ToolSessionTest` gave other collections from run to run; the parting at 501
   lies in `MethodCompilerTest`, whose linear-time test, as `ParserTest`'s and one of
   `BorrowTest`'s, times itself by the wall clock less the collections' pauses. With those three tests and the two
   classes left out the oracle repeated every collection in eleven of eleven runs on the release
   machine and in the rehearsal on Windows, and every count was equal to it in all of them. The
   suite is selected by `--filter Package.Class>>` from the corpus (`manytalk test` excludes
   nothing); a renamed exclusion fails the step. Since slice WS-K26 (2026-11-20) the suite also
   leaves out a test whose allocation depends on the run's own settings, WS-E10.2's test of the
   collector's run-time settings (that slice's notes at the end of this record).
2. *The determinism test runs the oracle build* for its gc-log, whose copy at one thread or more is
   the shipped job, and adds the count-up as a fourth run of each seed (WS-R1P.4's form).
3. *The heap's tests run in the test profile*, not `--release`: under `--release` two of `mt-heap`'s
   unit tests that are not G.4's fail on the release machine —
   `space::tests::spaces_hand_out_chunks_below_the_limit` (`try_zeroed_words(1 << 55).is_none()`)
   and the timing-dependent `count_up::tests::a_malformed_cache_runs_the_sweep_alone` —, a finding
   for the collector's stream, not looked into here (D75) and not fixed (the collector's code).

**Findings.** (1) The suite under `MANYTALK_GC_STRESS` is not a function of the seed alone at one
copy thread (departure 1): five tests read the clock or the network; no collector's difference. (2)
On the release machine the heap's tests peak at 73 GB resident (cargo's 16 test threads); on the
administrator's Windows machine 2.2 GB committed at 47; a reading. (3) At 63 and 127 threads a
collection is now and then copied by one or two threads fewer than offered (WS-R1P.2's reading).

## Implementation notes of slice WS-P9.3 (ADR-032 H's WS-H; 2026-11-15)

The §34.4 baseline of release 0.4.0 on its candidate, main d8c09b63 (the version 0.4.0, WS-H6.1's
merge, and three rustdoc fixes), measured on the release machine (the administrator, 2026-11-15
10:04: "Please go on with WS-H."), as WS-P6.3 measured 0.3.0's. Measuring and documents only; no
code changed. The sections are in `crates/mt-conformance/benches/RESULTS.md`: "ManyTalk 0.4: the
§34.4 baseline (release candidate d8c09b63)", the one `tools/baseline_check.py` reads from now on,
written as WS-P6.3's (`L0 (L1)` beside 0.3.0's), and "ManyTalk 0.4: restricted's and broad's idle
rows on the release candidate (d8c09b63)", whose heading does not name the baseline. The records
stay in the slice's scratch directory on the release machine (ADR-025 E).

**The builds** (each binary a `git archive` of the commit in a tree of its own, its image built by
its own binary; without the lock, four jobs, while WS-H6.2's rehearsal held it): L0 the commit as
Cargo builds it (`manytalk` `e8ec3609…`, code sections `39d55966…` against 0.3.0's `be3a0f2f…`), L1
`-C metadata=placement-1` (`c6b24a36…`), and for G.5 (ii) `placement-2`, `-3`, `-4`; every tree
builds the kernel image `018ae522…`, WS-H6.1's, and e4b4bfb's tree is byte for byte WS-P6.3's (the
toolchain unchanged). **The seed moved `step::<Plain>` by 4 bytes only** (page offset 14 628 to
14 632; `send_at::<Plain>` stays at 9 216), where 0.3.0's moved it from 14 336 to 1 008: another
offset within its page, so L1 is the reseeded build by the rule fixed before any reading, and
`fn-32` is not used (the integrator's ruling of 11:09). Its reshuffle of the dispatch loop is small,
which the `reshuffle` column carries.

**The holds** (the plan sent to the integrator before the first and approved at 11:09, the first
started on the integrator's word of 11:10 after WS-H6.2's rehearsal of the gate passed; each
`MEASURING` and `HOLD`, a quiet start of 60 s below 5 % outside the lock, the floor, a settle guard
per command, a marked command repeated once, 300 s between holds): H1 11:41–12:21 (39.9 min, floor
2.79 %), G1 12:27–12:54 (27.5, 3.46 %), H2 13:02–14:01 (59.0, 4.22 %), H3 14:07–14:37 (29.3,
2.78 %), H4 14:43–15:13 (29.9, 2.76 %), and H2.r1 15:21–15:28 (6.7, 2.60 %); 192.2 minutes of the
lock, every command exit 0. H2 reached its bound (both `scaling` runs and `conflict@L0` marked and
run again) and deferred `recovery@L0` and `layers-members` at both layouts, which ran in the
remainder hold H2.r1 with `recovery@L1` again (the integrator's approval of 14:02). Kept marked
after two tries: `tm_costs` and `commit_clock` at both layouts (H1) and `recovery@L1` (H2.r1). H1's
start waited for the integrator's `scripts/check.sh` (11:13 to 11:38). The repeats and marks are in
the section's holds table.

**The checks** (D39, D46), the recorded `measured` numbers cold at L0: **10.18×, 8.81×, 5.52×**
against 8×, 7× and 5×; at L1, the reshuffle, 10.17×, 8.60×, 5.03×; warm 10.81×, 9.14×, 5.98×
(10.78×, 8.97×, 5.88×); 0.3.0's 9.40×, 8.43×, 5.35× (9.62×, 8.48×, 5.41×).
`tools/baseline_check.py`: green without `--with-benches`; and with it, on the release machine under
the lock after the holds (15:31 to 15:35), its rerun of the gate's `family_costs --runs 3 --only
scaling` reads 9.77×, 8.79× and 5.24×, each passing; `python3 -I tools/docs_check.py` green.

**Part 2, the flag's rows the release states**: `restricted`'s idle cost on the `Plain` loop (G.5
(ii)) **+3.29 %**, the median of five placements (+3.14 to +3.80 % per placement; all 15 readings
median +3.29 %, +2.49 to +4.39 %), at L0 +3.29 % and at L1 +3.29 %, against 0.3.0's +2.72 % (+2.57
to +3.67 %; L0 +2.72 %, L1 +3.09 %): the two versions' per-placement ranges meet, so not beyond its
recorded spread, at their upper end. D76 accepted about 3 % for 0.3.0's release alone; by D82 the
idle costs are read again in the tuning and are no longer a condition of the next release, so the
row is reported and published. `idle-broad` on the `Plain` loop, `broad` − `restricted` paired,
−4.00 to +0.13 % over three sizes and two layouts (0.3.0: −1.23 to +0.42 %); `restricted` − off in
its runs +2.25 to +7.02 %, median +3.79 % (0.3.0: +2.90 to +4.72 %, +3.52 %). Its times are µs since
WS-P7.2's vernier; 0.3.0's ms are converted to µs in the table (the integrator's ruling of 11:09).

**The flag-off rows against 0.3.0's** ("Rows beyond 0.3.0's range", the list): 203 of 537 values lie
beyond 0.3.0's range, **98 by 3 % or more** (18 up, 80 down, the sign the value's own). The
collector explains `gc_costs`' — 53 of the 203, 38 of the 98, every one of those lower: the parallel
copy in the same stop at the count-up's threads and the heap rule (A, B, D, E; WS-P9.1's reading of
the sections as they stand) —, a pause per MB live of 0.05 to 0.06 ms against 0.30 to 0.34 (1 GB:
49.8 ms on one worker against 352.8), the soak's pauses 1.93 % of its tests against 4.98 %; and the
stack band's two allocating rows, `Array` 0.88 to 0.91 and `garbage` 0.29 to 0.30 of 0.3.0's time
(WS-P9.1's G.3: "the allocating rows faster"). The rest are named without a cause (D75):
`family_costs`' member and establishment rows, `tx_costs`' few-ns rows, `tm_costs`, the failures'
rows, the warm checks. One finding outside the list: **`tx_costs`' `Plain` loop at an environment of
1 280 bytes reads about 8 % above its other two sizes at both layouts** (L0 3 138 ms against 2 906
and 2 877; e4b4bfb alike at the three sizes), where `level0_costs`' `Plain` loop at that size does
not; named, not dug into. The other dispatch rows read 0.966 to 1.032 of 0.3.0's at the same layout;
no layout landed in the stack band.

**Departures**: (1) G.5 (ii) over five placements, beyond the brief's "both layouts", so that it
compares with D76's reading (approved at 11:09). (2) The stack band's four invocations moved from H1
to H3, so that H1 keeps inside its bound. (3) The remainder hold H2.r1 (approved at 14:02). (4)
`scripts/check.sh` not run: the integrator's word of 15:30 (the branch changes documents only; the
release gate on this Mac reruns the benches against the section); `tools/docs_check.py` is the
check. (5) The `--quick` smoke outside the holds was stopped during its third command when the word
came (about 2 minutes of it; the checks' doits and `plain-0` exited 0); the tables' code was tested
over WS-P6.3's records instead, and each hold's parts rendered after it.

**Verification**: `tools/baseline_check.py` with and without `--with-benches` and `python3 -I
tools/docs_check.py`, as above and in the hand-back. No process of the slice is left running and no
lock of it is held.

## Implementation notes of slice WS-P9.3, the second run (ADR-032 H's WS-H; D110; 2026-11-16)

The baseline measured again on the release candidate main 2db0c934 (the administrator's decision
D110, 2026-11-16: "Re-measure (Recommended)"), after the release gate on ae519580 failed its step 5
twice over: `tools/baseline_check.py`'s rule (a file under `corpus/` changed since d8c09b63:
re-measure) and its bench rerun of the third check, 4.96× against 5×. Since d8c09b63 main gained
slices WS-K17's and WS-K18's fixes of two corpus tests that run only under the flag
(`Level0ProgressTest`'s busy-writer and thrash tests, `Level0Fixture`), tool tests' fixes and
documents. The section is "ManyTalk 0.4: the §34.4 baseline (release candidate 2db0c934)", the one
`tools/baseline_check.py` reads from now on, with the first run kept above it as "ManyTalk 0.4: the
§34.4 baseline, its first run (d8c09b63)" and its idle rows' section unchanged. Measuring and
documents only; no code changed.

**The builds** (2026-11-16, 03:37 to 03:39, each a `git archive` of 2db0c934 in a tree of its own):
**every `manytalk` is byte for byte the first run's and ae519580's** — L0 `e8ec3609…`, L1
`c6b24a36…` (the seed moving `step::<Plain>` 14 628 to 14 632 again), both fault-injection builds,
the measuring build, and e4b4bfb's —; the kernel image is `a09bcee6…` (d8c09b63's `018ae522…`,
ae519580's `ac1927d7…`), the two tests' classes. So the first run, the gate on ae519580 and this run
time the same machine code. A run on ae519580 was built and stopped in its quiet start, before any
hold, when WS-K18's fix was coming (2026-11-16 01:09, the integrator's word).

**The holds** (the first run's plan, H1 to H4; each `MEASURING` and `HOLD`, a quiet start outside
the lock, the floor, a settle guard per command, a marked command repeated once, 300 s between
holds): H1 04:20–05:05 (45.1 min, floor 3.34 %), H2 05:14–05:53 (38.7, 3.71 %), H3 06:05–06:38
(33.1, 2.60 %), H4 06:49–07:18 (29.4, 3.65 %); 146.2 minutes of the lock, every command exit 0,
nothing deferred, so no remainder hold. H1's quiet start waited 41 minutes (contactsd, searchpartyd
and Spotlight, left alone); H4's first floor was refused at 06:44 (median 10.56 %, Spotlight) and
the lock taken again at 06:48. Kept marked after their two tries: `tm_costs@L0`, `commit_clock` at
both layouts (H1), `futures-loops@L1`, `classSide@L1` (H3), `gc-burst@L0` (H4). G1, the flag's idle
rows, was not run again (the integrator: only if a hold had room); they are the first run's, on the
same binaries.

**The checks** (D39, D46), the recorded `measured` numbers cold at L0: **9.66×, 8.84×, 5.27×**
against 8×, 7× and 5×; at L1, the reshuffle, reported and never checked, 9.99×, 8.63×, 4.93×; warm
10.95×, 9.09×, 6.01× (10.62×, 8.93×, 5.79×). `tools/baseline_check.py`: green without
`--with-benches`; with it, on the release machine under the lock after the holds (07:30 to 07:34),
its rerun of the gate's `family_costs --runs 3 --only scaling` reads 9.85×, 8.71× and 5.54×, each
passing; `python3 -I tools/docs_check.py` green.

**The third check across the runs** (the section's table, every reading on the same binaries, D110:
published, not judged): at L0 the first run's doits 5.52× (1 280 and 2 560 bytes 5.48×, 5.61×), its
scaling bench 5.55×, its `--with-benches` rerun 5.24×; the gate on ae519580 4.96×; this run's doits
5.27× (5.62×, 5.60×), scaling 5.53×, `--with-benches` 5.54× — 4.96× to 5.62× over 11 readings, the
highest 13.3 % over the lowest; at L1 4.93× to 5.57× over 8. D110 accepts a gate's bench rerun under
5× as noise at the limit while the recorded baseline's check passes.

**The flag-off rows against 0.3.0's**: 205 of 537 values lie beyond 0.3.0's range, 90 by 3 % or more
(11 up, 79 down), the collector's `gc_costs` rows 54 of the 205 and 38 of the 90, every one of those
lower (ADR-032 A, B, D, E; a pause per MB live of 0.05 to 0.06 ms against 0.30 to 0.34), the stack
band's allocating rows `Array` and `garbage` faster (0.29 to 0.91 of 0.3.0's), the rest named
without a cause (D75). **`tx_costs`' `Plain` loop at an environment of 1 280 bytes reads 7.8 to
9.4 % above its other two sizes at both layouts** again (the first run 8.0 to 8.6 %), named, not dug
into.

**Departures**: G1 not run again (the integrator's word); `scripts/check.sh` not run (documents
only; the integrator's word; check.sh was green on 2db0c934 at 03:14–03:36); everything else as the
first run. No process of the slice is left running and no lock of it is held.

## Verification at the release (0.4.0, 2026-11-17; the administrator's decision D111)

The release gate, `scripts/release-gate.sh --seeds 1000`, on main 423e4ce3, whose code and corpus
are release candidate 2db0c934's: on the release machine with `--with-benches`, 2026-11-16 19:16
to 23:50, every step passed — the stage gates 6 to 8 over 1000 seeds, step 1d's checks of G.4 at
1, 4, 8 and 15 copy threads, the fixpoint, the statement under each form, the baseline (the
recorded checks 9.66×, 8.84× and 5.27×, the benches' rerun 10.39×, 8.82× and 5.21×), the
browser checks, the quickstart, check.sh, the version and the archive. From a git clone on the
administrator's Windows machine (D52), 2026-11-16 19:49 to 2026-11-17 01:20, every step passed, step
1d at 1, 4, 8, 63 and 127 copy threads among them, but one seed of stage 8's broad soak:
`Level0OperandTest>>testAReturnIsResolvedFirst` at seed 237, and with it the differential's one
disagreement. Slice WS-K19 read it as the test's assumption, not the runtime's (ADR-022 C.7, C.8:
an attempt a rewind abandoned passes `#level0Resolving` until its shell is back), failing at
v0.3.0 too (3 in 20 000 seeds under load, 0.4.0 2); its test fix follows the release. Two earlier
such tests were fixed before this gate (WS-K17, WS-K18; D110). The administrator, 2026-11-17:
"Accept, release now (Recommended)" and "ADR-031 and ADR-032 (Recommended)": this record and ADR-031
are accepted as built, with the departures in the slices' notes and the amendments made at the
merges; 0.4.0 is tagged with both archives.

## Implementation notes of slice WS-K21 (ADR-032 D.4, D.6, E.9, G.4; 2026-11-17)

On branch `ws-k21` from main 5719aea6 (the administrator, 2026-11-17: this cleanup before
WS-R1P.10), on the release machine. Tests and comments only: no shipped code path changed, and the
release binary built from the branch is byte for byte 0.4.0's (`manytalk` `e8ec3609…`). WS-H6.2's
departure 3 and finding 2 answered:

**The three tests under `--release`.** Run whole, `cargo test -p mt-heap --release` failed three
of the unit tests on the release machine, the third not named before; none is the collector's.

1. `space::tests::spaces_hand_out_chunks_below_the_limit`: `try_zeroed_words(1 << 55)`'s answer
   was dropped unread, so the optimiser removed the zeroed allocation with its free and took it
   as granted — LLVM's rule for an allocation nothing observes —, and `is_none()` read `false`
   without asking the system; alone it fails too. Each answer now passes through
   `std::hint::black_box`, so the system is asked in both profiles (E.9's refusal). The heap's
   own reservations are kept and used, so no shipped path is exposed.
2. `count_up::tests::a_malformed_cache_runs_the_sweep_alone`: beside the other tests a second
   thread joins late, and the sweep found no size where two threads beat one by
   `BREAK_EVEN_GAIN` — `NoBreakEven`, the knee 1 (D.4) —, an end the test refused, where it
   accepted `Memory` (V₀ found, the copy beyond the cache too large, D.6's count) and `Budget` (a
   debug build's). It now accepts the third with its own knee and V₀ and still asserts what the
   malformed report must leave: no step read, no copy thread kept. The decision stays covered on
   synthetic timings (`a_copy_past_256_mib_counts_no_knee`). Alone it passes.
3. `count_up::tests::the_count_up_runs_on_a_scratch_heap`: a V₀ found at the sweep's last size is
   the copy as copied (`count`: the graph grows by whole trees, a little past the size asked),
   527 208 words against `SWEEP_LAST_WORDS`' 524 288, which the test's bound refused. The bound
   is now the sweep's largest copy.

After the change: the whole unit suite under `--release` 300 times in a row, and 150 times in each
of two instances at once, no failure; under the test profile 40 times, none; `cargo test -p
mt-heap` and `cargo test -p mt-heap --release` green (97 and 94 unit tests, the doc test, the 35
properties, `ephemeron_costs`).

**The 73 GB.** `/usr/bin/time -l` on the test binaries (the test profile): the property suite
peaked at **76.6 GB resident under cargo's 16 test threads**, 9.0 GB at one; the unit tests at
18.9 and 6.5 GB; `ephemeron_costs` at 4.3 GB. Each property test alone on the suite's `heap()` —
semispaces of `1 << 28` words, the default's 2 GiB — read 4.34 GB, and 8.7 GB where two heaps
live at once (the fuzz, the restore test); with `MT_COPY_COUNTS=1`, one heap, the same test read
next to nothing, and with `1,4` 4.34 GB again. So the cause is WS-R1P.4's macOS finding:
`at_every_count` builds the heap four times in turn, a heap made after one was dropped reuses its
freed blocks, and the allocator clears a reused block of a zeroed allocation in full, where a fresh
one is zero without a touch; 16 threads holding one or two such heaps make the peak. It is the
suite's own oversized setup (its largest graph, the fuzz's million objects under `--release`, is
1.8 million words at its end), so it is fixed in the test: the suite's heaps reserve `MAX_WORDS`,
`1 << 24` words (128 MiB), for `heap()`, the chunk table's test and the two loads that took the
default (`Heap::load_with`). The chunk sizes are the same at either reservation (`max_words / 64`
past `CHUNK_WORDS`). The suite now peaks at 5.5 GB (18.2 s against 22.4 s), and the heap's tests
as a whole at the unit tests' 19.0 GB: two of G.4's copy tests read 4.4 GB each alone through
`copy_tests::config()`'s 2 GiB semispaces and 512 MiB initial threshold, left as they are, since
they are G.4's checks and the reading is the same allocator's, not a defect.

## Implementation notes of slice WS-R1P.10 (ADR-032 A.4, G.2, G.3, G.4; 2026-11-17)

On branch `ws-r1p.10` from main 163d7565 (the administrator, 2026-11-17: "So WS-R1P.10 is next."),
on the release machine. The limit was 0.4.0's, read by WS-P9.1 (G.2's `shapes` row): one attempt's
graph of 128 MiB, collected while the attempt was open, paused 65 ms at one copy thread and 381 ms
at 15. The same graph committed paused 49 ms down to 5 ms.

**The cause: the label word's compare-and-swap.** It was found with a counting build that is never
committed (its diff against 163d7565 is the scratch's `probe/counting-163d7565.patch`). The counts
are per collection of the graph, 933 939 labelled objects, the median of the five timed
collections. They need no quiet machine; the times in this paragraph are the counting build's own
and indicate only.

| copy threads | 1 | 4 | 8 | 15 |
|---|---:|---:|---:|---:|
| tries of the label word per labelled object | 1.00 | 2.94 | 4.54 | 9.34 |
| failed tries per labelled object | 0.00 | 1.94 | 3.54 | 8.34 |
| the claim's share of the scan's thread time (timers on) | 10 % | 45 % | 86 % | 94 % |
| the label's mutex, ms of thread time (timers on) | 0 | 3.3 | 18.0 | 83.9 |

The other candidates were weighed by two variants of the counting build:
- **Private label chunks** (ranges and tails not kept), each object's range still pushed as scan
  work: 68, 16.6, 9.1 and 6.1 ms at 1, 4, 8 and 15. That is the committed graph's scaling, so the
  push per object (N2) and the deques' traffic are not the cause.
- **The same, plus one compare-and-swap per object** on the label's word: 68, 50, 163 and 369 ms,
  the limit itself. So the cause is the word's contention, not false sharing in the to-space (the
  objects went to private chunks) and not the mutex (1.8 % at 15).
- Busy waits for another thread's claim: none to speak of (0 to 3 a collection).

**The fix: batch claims** (A.4 as amended above; `gc_par`'s module notes). With helpers a thread
scanning an item claims each unclaimed labelled object its slots reference (its H0 `BUSY`) and holds
it in a batch of at most 256 objects or 8 192 words. When the batch is full, the label changes or
the item ends, it places the batch in blocks: `Job::label_block` takes as many of the leading
objects as fit in the open chunk by one compare-and-swap of its word. A refill happens only when a
block's first object does not fit; it installs the new chunk with as many as fit in it. Each block's
range is pushed once as scan work after its objects are written. One thread keeps placing each
object by itself (`label_target`, the block of one object), and a copy without labels scans as
before; `lane_target` and `label_target` are inlined into `fwd` as they were. `LabelSlot` has a
cache line of its own (128 bytes), so threads placing different labels do not share one. After the
fix (the scratch's `probe/counting-078330a2.patch`): 0.0048 tries per labelled object at 15 threads,
226 objects a block.

**A.4's invariants, kept.**
- *Ranges.* A label gets a new chunk only where one object at a time would get one, so its chunks
  and ranges are what the per-object claim made: 271 label chunks a collection at 1, 4, 8 and 15
  threads, as before. The oracle test and a new test of a large label graph
  (`a_labels_large_graph_is_copied_in_batches_as_the_oracle_copies_it`) read the label's ranges at
  most one more than the oracle's at every count.
- *Holes.* A chunk's words below its top stay whole objects back to back; both tests walk every
  chunk.
- *Tails.* A refill leaves the old chunk's tail smaller than the object that did not fit, paid from
  K15's budget as before (`chunk_for`).
- *Windows' bound.* `copy_bound` is unchanged and still counts one label chunk's tail a label.
- *Determinism* (below).

**Deadlock freedom** (the integrator's question). A thread that holds claims never waits for a
claim. In `Job::gather` a slot whose object is `BUSY` — claimed by another thread, or by this one
earlier in its batch — goes into the lane's `waiting` list, and the thread goes on to the next slot.
It waits only in `Job::flush`, after its batch is placed, through `fwd`'s wait for the forwarding
header, and then it holds no claim. While a thread holds claims it does only things that do not
wait for a claim:
- compare-and-swaps of headers;
- copying a committed object it claims into its own chunk at once;
- the ephemeron index's mutex, which nobody holds while waiting;
- the label word's compare-and-swap, which fails only when another thread's succeeded;
- the label's mutex, whose holder carves and installs a chunk without waiting.

So the waits form no cycle. A waiting thread waits at most for the rest of one scan item of the
holder's copy: at most 256 labelled objects, or 8 192 words plus the one object that passed the cap,
and the committed objects that item's slots reference, each copied at once. Before the fix it
waited for one object. At 15 threads the graph's collections left 0 to 5 slots waiting. A holder the
system deschedules delays its waiters, as one claim's holder did before; the oversubscription soak
(32 copy threads) passes. `tests/copy_model.rs`'s new claims model checks this. It has two threads,
five objects (one larger than a chunk), a chunk of three words and a cap of two, and 1 615 states.
- (K): no state is stuck.
- (H): a chunk holds whole objects back to back.
- (R): a new chunk comes only when an object does not fit.
- The seeded defects: a wait for a claim while holding one breaks (K) in four steps; a block taken
  without the fit breaks (H); a refill without its second reading of the word breaks (R).

**Determinism (C.3)** (the integrator's question). At one thread nothing changes: the save's and the
load's layout is byte for byte main's (the kernel image's SHA-256 e6e34639… from both builds). With
helpers, batch claims change only where an object lands. C.3's test reads, per collection:
- its cause;
- the words carved before it;
- the words copied, each object's own words summed by the lanes;
- the weak slots, ephemerons and Symbols cleared, which reachability and tags decide in the serial
  steps.

It also reads the results and the checkpoint traces. None of these reads a layout. The next
collection is placed a budget above the copy's top, whatever the tails. `tools/gc_checks.py
determinism` runs each of seeds 1..300 twice at one copy thread, then at the cores less one (15 on
the release machine) and under the count-up's choice, and all 300 agree in every run: under the
heap rule (13 973 collections, 18 900 traces; the count-up chose 4, 8 or 2 threads for 11 968 of
them) and under `--heap-fixed 16M` (600 collections).

**The checks** (G.4; the brief's step 3):
- `copy_model.rs` with the claims model;
- `cargo test -p mt-heap` in debug and `--release`;
- `tools/gc_checks.py heap-tests --counts 1,4,8,15`: 134 passed;
- `aligned`, the suite less its five time-dependent tests: 947 collections, 1 557 758 372 words,
  equal to the oracle at 1, 4, 8 and 15;
- `aligned`, the fixpoint: 2 904 collections, 5 831 037 114 words, 0 differences;
- `determinism` (above);
- GC stress at 15 under both executors: 1 728 passed;
- an oversubscription soak at 32 copy threads, seeds 1..20: 901 passed;
- clippy `-D warnings` on macOS and both Windows targets, default and all features.

**The readings** (`benches/RESULTS.md`, "One attempt's large graph: batch claims on the release
machine"). Before is 163d7565 (0.4.0's code) and after is 078330a2, each built from a `git archive`,
every binary's SHA-256 recorded there. Both are read at L0 and G.3 also at L1, in two holds under
the lock. They follow the administrator's rule for this slice's holds (2026-11-17): a start after 60
s below 8 %, every run's background recorded, a run read at 5 % or more marked and kept, never
repeated. H1 started so after two pre-waits found no 60 s below 5 %. H2 kept 5 % at first; its
pre-wait found no start in 45 minutes (13 spans begun at 2.7 to 4.4 %, each broken at its next
reading, 5.2 to 9.3 %). The administrator then relaxed H2's start as H1's: after its restart the
machine idled at 3 to 7 %, `fileproviderd` at about one core.

| G.2 `shapes`, one attempt's graph (H1), ms | 1 | 4 | 8 | 15 | the count-up |
|---|---:|---:|---:|---:|---:|
| inside the attempt, before | 64.7 | 85.8 | 156.9 | 375.0 | 266.4 |
| inside the attempt, after | 65.9 | 13.6 | 7.37 | 5.19 | 7.21 |
| committed, after over before | 1.013 | 1.008 | 1.011 | 0.952 | 1.061 |

- G.2's `heap` row at 128 MiB, 512 MiB and 1 GiB (H2, ten invocations alternating): after over
  before 0.997 to 1.013 in every cell, so the committed path has not moved.
- G.2's `shapes` row, a thousand open attempts (H2): 8 to 16 % shorter with helpers; their
  committed control moved by −3.0 to +3.5 %.
- G.3's attempt rows (H2, L0 and L1): ρ₀ 0.981 to 1.013 and ρ₁ 0.987 to 1.021, no row above 1 + σ
  (σ 0.011 to 0.049). The mutator's time in attempts has not moved.
- **A finding**: one copy thread inside an open attempt reads about 2 % longer after the fix (65.91
  against 64.72 ms for the graph, in both of H1's rounds; 13.82 against 13.54 for the open
  attempts), the committed rows at one thread 1.3 and 1.4 %. One thread places each object as
  before, but `fwd`'s code is not 0.4.0's, since `Lane` and `Job` gained fields. After one bounded
  look (the machine code compared) it is reported as measured, not hunted further: the
  administrator's rule of 2026-11-08 on transient layout costs.

**The x86-64 readings** (added by the integrator, 2026-11-17). The prepared job ran on the
administrator's Windows machine from 21:53 to 22:17, on the two archives with Rust 1.99.1. Both
holds started at once under WS-P9.2's driver: ProBalance off, floors 0.045 and 0.055 %, every run's
bracket 0.1 to 0.3 %, none marked, neither void. Inside its attempt the graph paused 55, 113, 109,
79, 59 and 53 ms at 1, 4, 8, 16, 32 and 63 copy threads before the fix, and 57, 17, 10.1, 5.9, 4.2
and 4.6 ms after (the means of the two holds' medians; at the count-up's choice 21.3 and 4.8 ms). So
the limit is gone there too. From 16 threads on, the graph inside its attempt pauses less than the
same graph committed (6.9, 6.1 and 7.9 ms at 16, 32 and 63). The committed graph moved by −5.1 to
+0.3 %, the largest at 4 threads (15.2 to 14.5 ms) in both holds. One thread inside an open attempt
reads 2.4 % slower after the fix, as on the release machine, while the committed graph at one thread
reads 0.995. All of it is read, not looked into (D75). The table and every binary's SHA-256 are in
RESULTS.md. A run on the administrator's Linux machine would need the same two archives and runs,
the job's paths without `.exe`, a detached start over the remote link in place of Windows' process
creation, and a window on that machine; it is not prepared.

## Implementation notes of slice WS-E10.2 (ADR-032 B, D.4; 2026-11-19)

**What was built.** The copy threads in force and V₀ in force live beside the heap rule's state, in
the boxed `RuleCell` (`gc::Settings`), so that `SharedHeap`'s fields keep their offsets. They start
as `HeapConfig::copy_threads` and `copy_break_even_words`; every reader in the collector goes
through `SharedHeap::copy_threads` and `copy_break_even_words`: the per-collection count, the next
copy's tails and the probe of the measuring build. `WorldStop::set_copy_threads` changes them, so
the change happens inside a quiescence round of the same handshake a collection leads. No collection
is under way then, and a collection reads one value from its start to its end. The start's
`HeapConfig` is left as it was.

**What happens to the parked copy threads.** When N rises, `SharedHeap::prepare_copy_threads`
makes the threads after the stop. It counts every other worker as stopped, since they take their
seats first, and does so only where the heap makes copy threads at all (its last live words past
`copy_threads_at_live_words`, B.4). Below that mark the next collections copy with the leader and
the stopped workers, as at the start. When N falls, nothing is made and nothing stopped: `wake`
wakes only the seats the round needs, so the threads beyond N stay parked, at no cost but their
stacks (B.4), until a higher N wakes them again.

**Refusals**, each before any change and named in its text (`SettingRefused`): a count of 0 or above
the processors the process may use less one (`SharedHeap::copy_threads_maximum`; the review's m2),
the start's count always taken, so that `--gc-threads` keeps its range of 1 to 4 096; the reference
executor with a Level 0 form (`HeapConfig::serial_copies`), where every copy stays at one thread
(question 2's scope as amended); and the oracle's serial copy, a start's count of 0, which the test
builds alone have. The bound came with the review: the copying bound and the work between rounds
count a copy chunk per thread, so at a 32 MiB ceiling 64 threads drove the copying bound to 0 (every
heap switched) and under `never` held 1.59 C; 15 threads from the start hold 1.27 C there, a
pre-existing effect of small ceilings the bound does not change.

**The switch decided again** (the review's n1): the copying bound moves with the count, so the
setter decides `auto`'s switch again by the rule both setters share (ADR-034's notes of this slice):
an unswitched heap whose threshold, carved words or touched pages lie past the new, lower bound is
switched, and the switch is counted.

**Who may set it** (the administrator's decision D120): any code of the image; `SECURITY.md` says
so, the run-time count bounded as above; no capability and no further slice.

**Readings.** `RuntimeDiagnostics copyThreads` keeps the start's knee and V₀ (the count-up's or
`--gc-threads`'), and the new `RuntimeDiagnostics heap` (primitive `heapStats`) reports the count
and V₀ in force. Tests: `mt-heap`'s `settings_tests.rs` checks the count at a stop, the next
collection offered it, a fall leaving the threads parked, the start's V₀ restored, and each
refusal. The corpus tests are `InspectorPrimitivesTest` and `ToolSessionTest`'s `system.set`.

**A finding, not this slice's.** `InspectorPrimitivesTest >>
testCopyThreadsReportTheCountThePlacementAndTheObserver` fails under `--level0 --gc-compact always`
on main as on this branch: the knee is the session's count there, not 1. The test assumes every
Level 0 form copies at one thread, while `always` gives compactions the count (ADR-034 A.8,
question 7). The gate does not run that combination.


## Implementation notes of slice WS-K26 (ADR-032 G.4; 2026-11-20)

Built on branch `ws-k26` from main bbb12601. The runs were made on the administrator's Linux
machine (64 cores, 128 logical processors), each commit built from a `git archive` of its own:
the release build for the image, step 0's oracle build (`copier-oracle`, `gc-log`) for the runs,
with the commit's own `tools/gc_checks.py` and `gc_aligned_excluded`. Untimed: correctness runs,
no measurement. No change to the collector's code or to the test's assertions.

**The finding** (WS-P10.2's untimed part on both of the administrator's x86-64 machines): on main
bbb12601 step 1d's `gc-aligned-suite-compact` failed at 2, 4, 63 and 127 copy threads. The oracle
repeated its 957 collections; every count gave 959, equal to the oracle up to collection 850, a
requested one, with 1 700 437 words live where the oracle's had 1 700 386. The plain form,
`gc-aligned-suite`, not run on main before, fails as well: 958 collections, parting at the same
collection.

**The commit.** Every first-parent merge from d86c47f5 to bbb12601 that changes code or a class of
the corpus was compared over the suite in both forms at 2 and 4 copy threads; the others change
neither, and bbb12601's code and corpus are d4f315d4's (WS-AP1). Equal at d86c47f5, 72bf9b2c
(WS-RC2d), 099d5d83 (WS-K25), c56982ae (WS-E10.1) and 87f5ee05 (WS-K24), 948 to 951 collections;
parting from df2b3c02 (WS-E10.2) on, in both forms at both counts: df2b3c02 and a63d9657
(WS-E10.2b) at collection 849 of 955, bbb12601 at 850 of 957.

**The test**: WS-E10.2's
`InspectorPrimitivesTest>>testTheCollectorSettingsChangeAtRunTimeAndRefuseBeforeAnyChange`. Where
the run copies with threads (the count in force above 0) it sets the copy threads to 2 — 3 where
the run started at 2 — and requests a collection; where the run does not start under `never` it
sets the compaction to `always` and requests another. The oracle's runs (`Copier`, count 0, under
`never`) take neither branch. Collection 850 is the first branch's: its record says `planned=3
threads=3` in the runs at 2 threads and `planned=2 threads=2` in those at 4, in both forms; under
`--gc-compact always` the second branch's collection follows it. After them the counts'
collections have the oracle's causes and carved words but other live words: GC stress collects at
every 10 000th allocation of each worker, and the test allocated otherwise in the counts' runs, so
each later collection fell at another point of the program. With the test left out (`--exclude`)
the oracle and every count gave the same collections in both forms at 2 and 4: 957 at bbb12601,
955 at df2b3c02. The test's allocation depends on the run's settings by design, the case
`docs/maintain/conformance.md`'s rule names: a test to leave out, not a finding about the copy or the
compaction. WS-RC2d's compaction test branches on the setting too but allocates alike: every
comparison above is equal with it kept.

**The fix.** The test is `gc_aligned_excluded`'s sixth entry (`scripts/release-gate.sh`), with the
reason beside it, in `docs/maintain/conformance.md`'s list and in departure 1 of WS-H6.2 above; its comment
says so; `tools/gc_checks.py`'s `--exclude` help names the run's settings beside time, and
`test_gc_checks.py` counts six exclusions and checks that the class's other tests stay. Rewriting
the test so that it allocated alike under every setting was not chosen: by WS-E10.2's design the
oracle's count of 0 refuses the copy-thread change and a session under `never` keeps its setting,
so the branches the test checks cannot run in the oracle's runs, and a form that ran alike would
drop their assertions.

**At the fix's commit** (de1c12cf; the gate's shape, every count in one comparison): the suite at
2, 4, 63 and 127 copy threads, the oracle repeating its 957 collections and every count giving
them, 1 625 608 950 words copied, and live in the form `--gc-compact always`, every collection a
compaction; the fixpoint's 2 973 collections, 6 159 279 570 words, at every count in both forms.
`InspectorPrimitivesTest` passes whole under `never` and `always`, as do `test_gc_checks.py` and
`test_release_gate.py`.

## Implementation notes of slice WS-K30 (ADR-032 D.8, E.9; D130; 2026-11-21)

On branch `ws-k30` from main a895e3fc, moved to 88b20485 when the administrator decided D130
(2026-11-21: "Allow mmap/munmap (Recommended)"), on the release machine and, for builds, tests and
footprints while the release machine was held quiet, on the administrator's Linux machine. The
item came from the review of WS-R1P.4 (2026-11-13), which saw it outside its slice; WS-K21 met the
same cause in the property suite and fixed it in the test (its notes above). Footprints only,
untimed throughout: D75's bound on cost digging is about timings.

**The cause, confirmed** (a probe outside the repository, the allocator's zeroed path alone, two
blocks of 2 GiB made, freed and made again): on macOS a freed block one page of which was touched
is kept by the allocator and handed to the next zeroed allocation of a size it fits, which clears
it whole, 4 098 MiB resident at the second pair where an untouched pair stays at 2 MiB; giving the
pages back with `madvise` before the free does not prevent it; and the freed blocks stay resident
in the allocator after the free. Linux's glibc (2.43) maps such blocks afresh and unmaps them when
freed: the second pair at 2 MiB, every page returned.

**Where it shows** (peak footprint under `/usr/bin/time -l`, the release binary of a895e3fc, each
case twice, the readings equal within 2 MiB). A ManyTalk process makes a second large heap after
dropping one in four places:

| Path | Heaps | Peak footprint |
|---|---|---|
| `run`, `test`, `serve`, `mcp` without an image (`ensure_image` builds it) or under a project (`build_for` builds it always), then the session | the build's default heap (2 GiB semispaces), then the session's | 4 235 MiB where the session's semispaces are 1.5 to 2 GiB each (`--heap-limit 1536M` to `2G`, or the default ceiling, a quarter of memory, on a machine of 6 to 8 GiB); 180 MiB at the release machine's default 32 GiB, 1 GiB, 2.1 GiB and more (the allocator reuses a block for a request of 75 % of its size to its size) |
| the same with an image | the count-up's scratch heap, then the session's | 46 MiB: the scratch blocks are held until the load is done (the integrator's ruling of 2026-11-13), and the scratch heap's class table is small |
| `inspect`, `verify` | one default heap each (the load's, and `verify`'s build) | 45 and 119 MiB: no second semispace pair |
| the tests' harness | every test that makes a heap of the default's after another on its thread | the heap's unit tests 44.7 GiB, `mt-conformance`'s `tx_grants` 63.6 GiB, the property suite 5.2 GiB (WS-K21's 128 MiB semispaces) |

**What was built** (D130; the amendment to D.8 above; ADR-007's note of this date).

- `mt_platform::Mapping` (`mapping.rs`): `n` fresh words, zero until written, lent as `AtomicU64`s
  through one wide pointer of 16 bytes and returned with `munmap` when dropped; `mmap` with
  `PROT_READ | PROT_WRITE` and `MAP_PRIVATE | MAP_ANON` at an address the system chooses; `n == 0`
  makes an empty value with no call. A refusal (`MAP_FAILED`, or a byte count past `isize::MAX`) is
  an error. Elsewhere — Windows, any other system — the global allocator's zeroed allocation.
- `mt-heap`'s semispaces off Windows' reservation arm are a `Mapping` (`space.rs`' `words`, the type
  in place of `Box<[AtomicU64]>`): the same 16 bytes, so `SharedHeap`'s layout is unchanged (A.1's
  test of the allocation path's fields, which a 24-byte prototype had failed), and the words are
  dereferenced as the box's were, no branch added to a word access. `Space::try_new`'s refusal is
  the mapping's (E.9): `SharedHeap::try_new` answers it as before.
- **The loader's from-space** (`Heap::load_configured`) is a `Mapping` too: the image is decoded
  into it in place (`space::loader_words`, `space::words_mut`) where a `Vec` was decoded and then
  cast into a box, so no space holds a box and `Words` needs no second arm (a second arm would cost
  a field or a branch). It is a space, the from-space of the load's one copy, and it is returned
  when the load is done. `Space::over` copies a vector into such words, for the tests and the empty
  spaces a heap's teardown puts in place. On Windows' reservation arm the loader's words are the
  same zeroed allocation as before, made through `try_zeroed_words` instead of `vec!`.
- **The measuring build `placement`** (`space/words.rs`): its lent words lie in a `Mapping`, larger
  by 2 MiB and the offset while one is set; its words were the allocator's before. On Windows its
  file serves only with `zeroed-semispaces`, where `Mapping` is the zeroed allocation it was.
- **Windows** is unchanged: the reservation arm makes its semispaces with `Reservation`, and the
  measuring build `zeroed-semispaces` keeps its meaning — the process heap commits each semispace
  whole when it makes it —, `Mapping`'s fallback there being the allocation it had (ADR-025 V4).

**A departure: the class table's block.** The class table (`ClassTable::default`, 2²⁰ records of
40 bytes, 40 MiB) stays the allocator's zeroed allocation, as do the compaction's side tables
(kept between compactions since WS-RC2c) and the collector's scratch: D130 approved the mappings
for the semispaces alone. So on macOS a default heap made after another was dropped still clears
the freed 40 MiB block whole — the second heap's 42 MiB where the first's is 2 MiB, against 4 138
MiB before the slice. Making it a mapping is the administrator's to widen D130; the count-up's
scratch heap already avoids it with a small table of its own (D.4). The test
`the_class_tables_block_is_the_one_remainder` holds the remainder to that block.

**Before and after** (the release machine, peak footprint under `/usr/bin/time -l`: a895e3fc's
release binary, and the branch's at 76035d4c, read after the holds of 2026-11-21, each case twice,
the readings within 2 MiB; the test binaries of the test profile under cargo's 16 test threads):

| Case | Before | After |
|---|---|---|
| build, then a session with 2 GiB semispaces (`run --heap-limit 2G` without an image) | 4 235 MiB | 150 MiB |
| the same with 1 GiB and with 4 GiB semispaces | 180 MiB | 149 and 150 MiB |
| the same at the default ceiling | 180 MiB | 150 MiB |
| `test --filter AsciiKindTest --heap-limit 2G` without an image | 4 234 MiB | 155 MiB |
| `test --filter AsciiKindTest` with an image | 65 MiB | 53 MiB |
| `mcp --list-tools` without an image | 181 MiB | 149 MiB |
| `run` with an image; `build`; `inspect`; `verify` | 47; 110; 45; 119 MiB | 45; 109; 44; 119 MiB |
| a second default heap in one process (resident set; the probe) | 4 138 MiB | 42 MiB |
| the heap's unit tests | 44.7 GiB | 2.6 GiB |
| `mt-conformance`'s `tx_grants` | 63.6 GiB | 1.6 GiB |
| the property suite | 5.2 GiB | 1.0 GiB |

A process that builds and then loads now peaks about 30 MiB lower than before at every ceiling:
the build's heap returns its touched semispace pages when it is dropped, and the loader's
from-space, a mapping, returns the image's words after the load (`test` with an image, 12 MiB
less, about the image's 13 MiB of words, is most likely the latter: the loader's freed vector,
kept by the allocator; not traced further). The 42 MiB of a second default heap are the class
table's block (below).

**The tests** (`crates/mt-heap/tests/fresh_semispaces.rs`, macOS and Linux; the resident set as
`ps -o rss=` reports it, the benches' reading; each case in a fresh process of its own, the test
binary started again for that test alone, comparing readings of its own): a second default heap
is resident as the first, within the class table's block and 32 MiB; a dropped heap returns at
least the 256 MiB of objects it touched less 32 MiB; three default heaps in turn make no more
resident than the class table's block, 32 MiB and their objects (the departure). On main 88b20485
with the file copied in, all three fail on the release machine: the second heap 4 132 MiB, three
heaps 4 136 MiB, the dropped heap returning 0 of its 272 MiB. A first form ran the cases one after
another in one process under a lock, and on main two of them passed: the case run first left the
freed blocks resident, so the next found them resident already and read nothing more — hence a
process each. `mt-platform`'s own: a mapping reads zero, takes writes, is 16 bytes and
page-aligned; a refused mapping is an error.

**On Linux** (the administrator's Linux machine, Ubuntu 26.04, glibc 2.43): `cargo fmt --check`,
`cargo clippy --workspace --all-targets -D warnings`, the same over `mt-heap`'s measuring build
`placement`, `manytalk`'s `placement` and `gc-log` and `mt-heap`'s `heap-verify` with
`barrier-verify`, `cargo doc --workspace --no-deps` under `-D warnings`, and `cargo test
--workspace` (every binary green) and the heap's unit tests under `heap-verify` on the branch.
On the release machine after the holds: `fresh_semispaces` green on the branch (and failing on
main, above), and `scripts/check.sh` (below). The Linux arm compiles only there: the release
machine has no `x86_64-unknown-linux-gnu` target installed. Its footprints (maximum resident set
under GNU `time -v`, release binaries of 88b20485 and the branch, each case twice) are unchanged,
as glibc mapped the blocks afresh already: a build then a session with 2 GiB semispaces 194 and
197 MiB before, 192 and 198 after; at the default ceiling 192 and 196, 198 and 201; `mcp
--list-tools` without an image 187 and 196, 198 and 198; `run` with an image 92 to 99 MiB before
and 94 to 100 after over six runs each, the count-up's spread (43 to 44 MiB both with
`--gc-threads 1`, no count-up).

## Amendment (ADR-033 slice WS-FC1: the heap rule and the count-up with the region, 2026-11-22)

ADR-033's stage C in the shipped build (the administrator's decisions D135, D136; G.2, H.8):

- **E.2's floor** counts the frozen region's words with the live ones — max(L + R, initial −
  (L + R)), R the region's words (`Rule::floor_extra`, set by the load that formed it) —, so that
  collections fall where they fall without the region; L, B* and ĉ stay the semispace's own
  readings. **E.5's first collection after the load** places E.5's index over the live and the
  region's words, less the region's (the review's M1), so that the first budget too is the base's.
  A **ceiling and a fixed heap** count the region's words once (`HeapConfig::region_words`): the
  threshold's bound under `never` is half the ceiling less R, a fixed heap less R its budget. R is
  0 at `--gc-frozen-code off`, the default until slice WS-FC4, where nothing changes. Whether B*
  should also count R in its pause term is slice WS-FC5's bounded look (H.5's first effect).
- **D.4's scratch heap** lies four strides above the default base, past the default heap's
  semispaces, region and empty fourth space (A.2's move), on macOS and Linux whether a session
  forms the region or not; on Windows two strides until slice WS-FC2, four since (its amendment
  below).
- **A.2's oracle**, the serial copy (`Copier`, `copier-oracle`), refuses a heap with the region by
  an assertion naming it until slice WS-FC4 teaches it the address test and the outward list.

## Amendment (ADR-033 slice WS-FC4: A.2's oracle with the frozen code region, 2026-11-24)

ADR-033 H.8 for slice WS-FC4: **A.2's oracle, the serial copy** (`Copier`, `copier-oracle`,
`--gc-threads 0`), knows the frozen code region as the parallel copy does, and the assertion that
refused a heap with one is gone (WS-Z5's departure 1 closed). A reference into the region is left
as it is (the address test, `space::in_region_range`, before the forwarding read); the region's
outward list is a root after the class table, each slot forwarded and stored back, counted with
the roots; a weak referent, an ephemeron's key and a Symbol in the region count as reached; the
region's `IdTable` entries are the collection's, which carries them over; and at an image's load
the serial copy relocates the region's slots, the load's roots, as the parallel copy does. G.4's
aligned comparison and C.3's determinism test therefore run with the region formed, the release
gate's step 1d at both settings (`tools/gc_checks.py --gc-frozen-code on|off`). `mt-heap`'s
`frozen_tests` compare `Copier` with the parallel copy at 1, 4, 8 and 15 threads (or
`MT_COPY_COUNTS`) on a heap whose load formed the region: the same counts, roots visited and graph
through the region, the region's words as the load formed them. At `--gc-frozen-code off` nothing
changes.

## Implementation notes of slice WS-K37 (ADR-032 A.1, D.8; 2026-11-24)

On branch `ws-k37` from main 33c61197, on the release machine (builds, tests and untimed readings,
the machine shared with other slices); 09:39 to 10:03.

**A.1's layout in every build.** Two failures of the measuring build `placement` (ADR-025 H.4)
were recorded on main as follow-ups: A.1's test of the allocation path's fields
(`the_allocation_paths_fields_stay_within_a_loads_offset`) and `cargo clippy --all-features` on
macOS. Neither was WS-K30's (D130), and both had gone on main before the slice, with WS-FC1, as
read on macOS at 88b20485 (before D130), c06c4845 (WS-K30's merge), d5120ee6 (WS-Z5's) and
9198abd4 (WS-FC1's):

- under `placement` a `Space` is 48 bytes, the lent words beside the mapping that holds them
  (`space/words.rs`), against 32; the compiler's layout put `active` at 264 and `threshold` at 272,
  past A.1's 248, at each of the first three commits, before D130 as after it. WS-FC1's `repr(C)`
  off Windows put them at 192 and 200;
- under `--all-features`, WS-Z5's measuring feature `frozen` beside `placement`,
  `SharedHeap::placement_addresses` mapped four spaces into a pair (E0308), from WS-Z5's merge until
  WS-FC1's 76a0d358.

One build was still the compiler's to lay out: Windows' measuring build `zeroed-semispaces`, which
neither `cfg_attr` reached. Read for both Windows targets by a compile-time probe (an array whose
length is the offset, so that the compiler's error names it; never committed), `active` and
`threshold` lay at 232 and 240 there, at 264 and 272 with `placement` and at 280 and 288 under
`--all-features`: past the reach, in builds whose tests no gate runs. `SharedHeap` is `repr(C)` in
every build now — there 64 and 72, 96 and 104 with `placement` —, the shipped builds' layouts
unchanged (128 on macOS and Linux, 112 on Windows' reservation arm; 192 and 128 under
`placement`). ADR-025 H.4's purpose is kept: the measuring build changes where the words lie and a
`Space`'s size, and in the declared order nothing else, where the compiler's layout could reorder
every field around a larger `Space`.

A.1's test is a constant assertion in `mt-heap`'s tests now (`const _: () = assert!(…)`),
evaluated wherever the tests compile: `scripts/check.sh`'s `cargo clippy --all-targets` for
Windows' two targets on the Mac checks the bound in every feature set it lints there,
`--all-features` among them, which the old attributes fail.

**The `calloc` item read again** (the roadmap's smaller item, from the review of WS-R1P.4 and the
notes of WS-K21): two default heaps made one after the other in one process, the first touching
4 MiB of its semispace, each dropped before the next — a probe outside the repository, the release
profile, the resident set (`ps -o rss=`) after each step, the peak under `/usr/bin/time -l`, the
wall time of each step; untimed, twice each, the machine near idle (4 % busy):

| | main before D130 (88b20485) | main (33c61197) |
|---|---|---|
| the first heap made | 0.02 to 0.06 ms, 2.6 MiB resident | 0.01 to 0.07 ms, 2.6 MiB resident |
| the second heap made | 154 to 155 ms, 4 139 MiB resident | 1.6 to 1.8 ms, 42.7 MiB resident |
| the process's peak (maximum resident set) | 4 139 MiB | 46.9 MiB |

The 4.1 GiB went with D130. What remains are two of the allocator's zeroed allocations, which
macOS's `calloc` clears whole where a later heap's request reuses the freed block: the class
table's 40 MiB as the heap is made (WS-K30's departure), and, where heaps compact, the side tables
over the semispace's reservation (ADR-034 A.2, A.3: the bitmap, the block offsets, the region
records, the shadow pool) at the later heap's first compaction. With `Compaction::Always` and one
collection each (the machine then 94 % busy), the first heap's compaction added 2.2 MiB resident in
0.4 to 1.0 ms, the second's 45.7 MiB in 3.8 to 3.9 ms, the peak 93 MiB. The roadmap's item is
reworded to that remainder; mappings for these tables would widen D130, the administrator's to
decide.

## Implementation notes of slice WS-K41 (ADR-032 A.1, D.4; 2026-11-24)

On branch `ws-k41` from main b71d1aeb, on the release machine (builds and tests only, the machine
shared with other slices); from 12:09.

**A.1's assertion in every build** (WS-K37's review, n6). WS-K37 left the constant assertion on
`SharedHeap`'s offsets in `mt-heap`'s `#[cfg(test)] mod tests`, so a build without the tests —
`cargo check`, `cargo build`, a release — never evaluated it. It is a crate-level
`const _: () = assert!(…)` beside `SharedHeap` now, evaluated by every build of `mt-heap` at every
feature set. Checked: a bound tightened to 8 bytes for the probe (never committed) failed a plain
`cargo check -p mt-heap` with the assertion's message; with the bound as written, `cargo clippy
--all-targets` on macOS at the default, `placement` and `--all-features`, and `cargo check` and
`cargo clippy --all-targets` for `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc` with
`zeroed-semispaces,placement`, all clean.

**The count-up's copies in `gc-log`** (Batch H's review, n3; D.4). The measuring build records
nothing of the count-up's copies of its scratch heap (`Cause::CountUp`), but the heap rule's trace
(ADR-033 H.5, slice WS-FC5's probe) still wrote a `gc-rule:` line, `clock=off`, for each of them,
so the lines did not count the records' collections. `Rule::after_in` takes a `logged` flag, false
for those copies; ADR-033's note of this slice says the rest.

## Amendment (ADR-033 slice WS-FC2: A.1's offsets, D.4's scratch heap on Windows, 2026-11-25)

The frozen code region compiles on Windows since slice WS-FC2 (ADR-033 H.3; ADR-024 B.6 as
amended), so `SharedHeap` holds four spaces there too, in its declared order (`repr(C)`):

- **A.1's offsets.** `active` lies at 224 on Windows' reservation arm (four `Space`s of 56 bytes;
  112 before), at 128 in the measuring build `zeroed-semispaces` (four of 32) and at 192 with
  `placement` beside it (four of 48), all within the bound of 248 that the crate-level assertion
  checks (slice WS-K41). **One build is let off the assertion**: `placement` on the reservation
  arm, whose `Space` holds its reservation's lent words beside the reservation, 64 bytes, puts
  `active` at 256 and `threshold` at 264. The bound is the AArch64 `LDAPUR`'s reach (at most 255);
  that build runs on x86-64 alone, where no immediate offset bounds a load, Windows' ARM64 build
  is compiled and never run (ADR-024 A.5), and `placement` is never shipped, so the assertion's
  condition is `cfg!(all(windows, feature = "placement", not(feature = "zeroed-semispaces")))` or
  the bound. Every other build, the shipped ones among them, is checked as before; check.sh's
  Windows lints (the default features and `--all-features`, which takes `zeroed-semispaces`) never
  build the exempted one.
- **D.4's scratch heap** lies four strides above the default base on Windows too, past the
  default heap's semispaces, region and fourth space (the amendment of slice WS-FC1 above; two
  strides there until WS-FC2).


## Implementation notes of slice WS-K88 (ADR-032 A.3's policy over the stop, D.4's test knob; 2026-12-13)

On branch `ws-k88` from main afed6bd7, on the release machine (builds and tests, untimed), from
13:47; the administrator's Windows and Linux machines' first runs of main (WS-AVW, WS-AVL) found
both.

**A.3's abort, the whole stop's.** A.3 (slice WS-R1P.1's review, M1) aborts a parallel copy's
panic, since its other threads wait for a phase's end the unwinding thread would never give; a
compaction's helpers do the same (ADR-034 A.9). A round's leader had no such rule: a panic between
the round's open and its close — the region verifier's fault after a collection (ADR-033 G.8), a
quiescence round's work — unwound to the session's drop, which joined workers still spinning for
the round's release, and the process hung (WS-AVL: every seeded defect at 4, 15 and 127 workers,
gdb on the hung process). Where the JIT compiles (macOS on arm64, Windows on x86-64) the same runs
aborted with "panic in a function that cannot unwind" only because the doit's `RuntimeDiagnostics
collectGarbage` was a send of compiled code through `mt_jit`'s `helper_send`, an `extern "C"`
function (read on the release machine from the abort's backtrace); with `--jit off` the release
machine hung as Linux did. So A.3's rule now holds over the stop: `handshake::or_abort_in_stop`
runs the leader's part of `Heap::lead` from the open to the close and, with another worker
stopped, ends the process on a panic in every build — the panic hook's lines first, then
`mt-heap: worker N panicked inside a collection's round, K other workers stopped: <message>; …
so the process aborts`, by a write that cannot panic — and `WorldStop`'s drop does the same for a
panic that unwinds a `Heap::stop_world`. The leader's frame lies inside a JIT helper's, so this
abort comes first on every platform. A leader alone (the reference executor, one worker, the
count-up's scratch heap) unwinds as before, as a one-thread copy does under A.3: nothing waits for
it, and the heap's tests read their checks' panics so (`copy_tests`'
`a_panic_inside_a_parallel_copy_aborts_the_process` at one thread, `compact_tests`' seeded
defects under `unwind_here`, `slide_tests`' and `reform`'s `should_panic` tests); no test catches
a panic with another worker stopped. Tests: `mt-heap`'s
`a_panic_inside_a_stop_with_another_worker_stopped_aborts` (a collection's round, a quiescence
round and a world stop, each in a child process held to a minute, SIGABRT and the line), and
`crates/manytalk/tests/frozen.rs`' two-faults test under `--jit on` and `--jit off`.

**D.4's test knob** (`count_up::BREAK_EVEN_KNOB`, `MANYTALK_COUNT_UP_BREAK_EVEN=<words>`, from
the sweep's first size to its last; read by every build, by the session alone): V₀ fixed, the
sweep not run, the knee counted as after a sweep that found it. D.4's order checks whether the
knee's copy beyond the cache fits only after the sweep found V₀, so `run.rs`'s count-up test,
which shows a 32 MiB ceiling ending the count-up at `#memory` placed `spread`, reached that path
only where two threads beat one by 10 % that day: on the Windows machine at `opt-level` 1 beside
the binary's other tests no size did in 1 run of 3, and the count-up ended at `#noBreakEven`
first. The session's order is unchanged; the test sets the knob for that run alone, and a unit
test (`a_fixed_break_even_runs_no_sweep_and_reaches_the_knees_part`) shows the knob's V₀ reaching
`Memory` under a probe whose sweep would end at `NoBreakEven`. Not a tuning: `--gc-threads` stays
the override for a start (D107).

## Implementation notes of slice WS-K92 (ADR-032 E.10, the idle trigger; D189; 2026-12-15)

On branch `ws-k92` from main d69daec8, on the release machine (builds, tests and replays
untimed).

**What is built.** `mt_sched::quiet` keeps the quiet beside the scheduler, boxed and present only
with a setting: one busy flag a worker thread (the secondary pool's included), a busy count, the
host's requests in progress, when the image last turned quiet, the gap's serial and the gaps the
ordinary trigger and the backstop decided, the last three idle pauses per word and the counts
(`IdleReport`). `Executor::run_one` reports each scheduling decision (`note_pick`: one relaxed
load unless the worker's state changes, nothing with the trigger off); `Executor::idle_wait`, the
idle path of both executors, looks first (`collect_if_quiet`): the cheap test (`idle_due`), the
claim (a compare-and-swap of the gap's mark), the ledger's scan (`Ledger::has_pending_turns`),
the heap's reading (`Heap::idle_reading`: L, B, the exact words allocated since — the chunk
table's published tops above the copy's top, this worker's TLAB published first —, the idle
semispace's marks), worthwhile and fits (`IdleSetting`), a timer due within the prediction, the
image still quiet, then `Heap::collect_idle`, a requested collection (or, for the backstop, a
requested compaction) whose `inside` reads in the round whether a process waited
(`Scheduler::idle_waited`). `manytalk`: `--gc-idle` and `MANYTALK_GC_IDLE`
(`RuntimeOptions::gc_idle`, `idle_default` set by `serve` and `mcp`); the supervisor's
`{"requests": n}` control line (`requests_word`, sent on a change between none and some, before
the line that makes a request; over HTTP from the proxy's tracker), which the child's
demultiplexer keeps and the `mcp` and `serve` bodies hand to the scheduler between two slices.

**Why it is safe.** The collection is one §29 allows at any point (a stop-the-world moving
collection); the leader holds no process, and its interpreter's roots are the ones its idle wait
lends to every collection, which trace the scheduler's, the ledger's and the world's state once per
collection. The other workers are stopped as at every stop (A.3), a host thread between two slices
as for any collection a pool worker leads. Nothing changes for `run`, `test` and `verify
--fixpoint` unless asked for, so no test's collection counts, weak references or seeded collection
points move.

**Tests.** `mt-sched`'s `quiet` tests: the setting's forms and refusals; the worthwhile tests and
the ruling's `grown10@10`; the prediction's idle rates, the last collection's and the fallback; a
gap due after T and decided once, given back and due again, a busy worker ending the gap, a claim
that fails once a worker turned busy; a request in progress holding the quiet off and the quiet
counting from its end; the backstop after its own quiet, once a gap, wanted only with the pages
and a collector that gives them back; a wake or a passed deadline during the stop counted as a
wait; off keeping nothing. `mt-heap`'s `idle` tests: the reading's exact words and A afresh after
the idle collection, which `inside` reads; the backstop's compaction giving the idle semispace
back, a copy under `never`. `mt-ledger`: a queued message is a pending turn, an active turn alone
none. `manytalk`: the child told the requests in progress and its demultiplexer keeping them;
`run.rs`'s `the_idle_trigger_collects_once_a_quiet_gap` (both executors, off by default under
`run`, the knob and its refusal) and `the_idle_triggers_backstop_compacts_once_a_long_quiet_gap`.

**The review** (2026-12-15, of 1a44e278; the core — the quiet, the requested stop, once a gap by a
compare-and-swap, no loop, the surface — found sound and safe). Fixed: *S1*, the backstop's quiet
reset by every wake, the endpoint's and the workspaces' backstop wakes of WS-K89 among them, so it
never came due: it now runs on its own clock (above; `Scheduler::note_activity`, tested with a
periodic wake that allocates nothing, which lets it come due, and with one that allocates or has a
request, which keeps restarting it). *S2*, the counts readable only by tests:
`RuntimeDiagnostics idleTrigger` and `gc-log`'s idle records. *S3*, fits off for good at large
heaps before the first idle collection: the idle-copy default per thread. *Nit 3*, a process a
worker took between the last look and its busy mark waited uncounted: the wait's test inside the
round reads the busy count and the gap too. *Nit 4*, a worker that parked through another's round
while it waited to lead collected again at once: it gives up (`Heap::collect_idle` answers
`None`). *Nit 8*, getting-started's `--gc-idle on` under `test`. Noted, unchanged: *nit 6*, a
pending turn declines its gap for good, so an actor whose turn waits on something outside with
messages queued behind it keeps every gap declined — such an image is not quiet as E.10 reads
quiet; *nit 7*, a decision put off for a timer gives the gap back, so each idle worker looks again
at each idle slice (a claim, the ledger's scan, the chunk table's sum) until the timer fires, at
most the predicted pause, 100 ms.

**The worthwhile rule** (the administrator's ruling of 2026-12-15, over WS-GC1's simulation of
TESSERA's 6 601 calls and of the agent mixes with M0, four workers with the JIT on; per thousand
requests: stops inside a request and their ms; collections an hour and their CPU):

| Heap, workload | half (GC1's M1A) | half or grown 10 % | half, or grown 10 % at ≥ 10 ms (default) |
|---|---|---|---|
| default, TESSERA | 3.3, 1.9 ms; 7.2/h, 29 ms/h | 2.8, 1.6 ms; 61/h, 247 ms/h | 3.3, 1.9 ms; 7.2/h, 29 ms/h |
| default, TESSERA scaled | 549, 328 ms; 83/h, 347 ms/h | 537, 321 ms; 129/h, 530 ms/h | as half |
| 1 GiB, TESSERA | 0, 0; 0.0/h, 13 ms/h | 0, 0; 0.6/h, 208 ms/h | as half or grown 10 % |
| 1 GiB, TESSERA scaled | 3.8, 174 ms; 1.7/h, 634 ms/h | 2.5, 116 ms; 4.6/h, 1 670 ms/h | as half or grown 10 % |
| default, browse / edit / eval | 4.7 / 4.9 / 0 | 0.1 / 4.6 / 0, 56–67/h | as half |
| 1 GiB, browse / edit / eval | 0 / 0 / 0, 32–78 ms/h | 0 / 0.1 / 0, 172–398 ms/h | as half or grown 10 % |

At the default heap a stop is 0.4 to 0.8 ms, so the growth test's half a stop fewer in a thousand
requests did not pay for nine times the collections; at 1 GiB, where a stop is 41 to 80 ms, it
removes a third of the stops inside requests for about 1 s of CPU an hour. The 10 ms is the
knob's parameter (`grown10@N`).

**Readings** (untimed, the measuring copy `k92-measure`: GC1's collection timeline copied from
ws-gc1, not merged; M0 stood in for by GC1's quiet credit, ws-gc1 48e7720c and 89b70fe5, its
quiet read as GC1's prototype read it — no request in progress for T, no worker busy at the
decision —, since the endpoint and every open workspace's session poll every 20 ms; four workers,
the JIT on; GC1's driver `tools/mcp_replay.py` and its reading `tools/mcp_gc_sim.py baseline`,
copied to the slice's scratch).

*R1, under load* (2026-12-15 01:05 to 01:20, six replays side by side beside two full checks;
stops inside a request / quiet / idle, of the 200 requests of the administrator's tools 1000 to
1199, gaps capped at 10 s):

| Arm | inside / quiet / idle | collections/h | the trigger | predicted ÷ actual |
|---|---|---|---|---|
| M0 (the stand-in), trigger off | 5 / 2 / 0 | 28 | — | — |
| M0 + the default | 1 / 0 / 25 | 103 | 25 collections, 85 gaps not worthwhile | median 1.00 (0.06–18) |
| M0 + half or grown 10 % | 1 / 0 / 69 | 278 | 69, 40 not worthwhile | median 1.00 (0.33–4.9) |

GC1's prototypes over the same requests on a quiet machine: today 8 / 31 / 0, M0's placement
6 / 1 / 0, M0 + M1A 2 / 0 / 9. No request arrived during an idle collection. Under the load some
idle copies ran at 85 ns a word against 3 to 5 quiet, which put the default's prediction past
10 ms and turned the growth test on; and at 1 GiB the start's count-up, reading the loaded
machine, chose two copy threads (stops of 160 to 995 ms), so every one of the 1 GiB arms'
decisions was unfit and none collected. That second reading is why the rate now takes the fastest
recent collection where it is less than the idle median: a rate read under a load, or the
in-request copies' before the first idle collection, would otherwise keep the trigger unfit for
good, no idle collection running to correct it.


*R2, WS-K89's endpoint* (2026-12-15 08:32 to 08:39, untimed; the merge `k92-r2` of ws-k92
7b47e55e and ws-k89 401efcd1 with the timeline, the real M0, no stand-in; `--gc-threads 8`, so
the count-up's mood is out of it; seven replays side by side). No floor: none came in the hour
before — the release machine, on its battery, was in maintenance sleeps and dark wakes from
07:23 to 09:11, which `caffeinate -i` did not hold off — and the integrator took the replays
untimed. The machine slept again 08:39 to 09:08 and the drivers were stopped at the cap, so the
runs cover the first 74 of the 170 requests of the administrator's tools (seed 9, gaps capped at
10 s) and 50 of the 100 of `evalbig` at 1 GiB (seed 31); about five minutes awake. The counts:

| Arm | stops inside a request | idle collections | waits | requests during one | not worthwhile / deferred | predicted ÷ actual, median (range) | idle pause, median / longest |
|---|---|---|---|---|---|---|---|
| default heap, off | 2 | 0 | — | — | — | — | — |
| default heap, the default | 0 | 3 | 0 | 0 | 283 / 0 | 6.8 (0.48–53) | 1.9 / 12.9 ms |
| default heap, half or grown 10 % | 0 | 34 | 0 | 0 | 252 / 0 | 2.3 (0.16–30) | 1.8 / 13.8 ms |
| 1 GiB, off | 7 | 0 | — | — | — | — | — |
| 1 GiB, the default | 3 | 13 | 0 | 0 | 123 / 268 | 1.28 (0.53–1.90) | 82 / 110 ms |
| 1 GiB, half | 3 | 6 | 0 | 0 | 144 / 34 | 1.56 (0.55–2.01) | 83 / 98 ms |

No idle collection had a process waiting, and no request arrived during one; none was unfit.
The stops inside a request fell from 2 to 0 at the default heap and from 7 to 3 at 1 GiB (their
ms from 37.8 to 9.5 a request under the default, 5.5 under half), the stops left being those of
the evaluations that allocate more than the budget, as WS-GC1 found. The pauses are not a timing
reading — three 1 GiB arms of eight copy threads each and the sleeps' dark wakes beside them:
each 1 GiB idle collection copied the same 134 million words in 42 to 48 or in 80 to 93 ms, by
turns, and the prediction (the median of the last three idle rates, or the fastest recent
collection's) followed a turn late; one of the 13 took 110 ms against 84 predicted, past the
100 ms bound, so the bound is the prediction's and not a promise the stop keeps under a
contended machine. At the default heap the ratio is the seed's: the first prediction, 330 ps a
word at eight threads, read 36 µs for a 1.9 ms stop — the stop's fixed part, which a pause per
word does not carry, is all of a small heap's stop and harmless below the bound. With WS-K89's
endpoint each of its 1 s wakes ends a gap, so a quiet image decides about once a second (the
not-worthwhile counts: a claim, the ledger's scan, the chunk table's sum each), and the
endpoint's timer, due within an 85 ms prediction about one second in twelve, puts decisions off
(nit 7's looks: 268 in the default's run).

*The backstop under WS-K89's endpoint*: the seventh replay, `evalbig` at 1 GiB, 8 requests 14 s
apart, `--gc-idle 500:half:100:10` (the backstop at 10 s). It came due once, its own clock
reading 11.3 s of quiet while the gap's read 0.52 s (the 1 s wakes; the review's S1), and
compacted the 134 million words in 91.6 ms (44 predicted, the copy's rate), no process waiting;
it did not come again, the idle semispace given back and no collection touching it after.

## Note (ADR-037 E.3 (a), slice WS-Y3, 2026-12-16): the copy takes space 3

Under `--low-latency` every collection copies (A to C) and takes ADR-037's space 3 with it: the
copy treats the space as one more from-space (`gc::source` names an object's space, and a local
object is never labelled — the copy's forwarding word is its own), the ephemerons' deferral keys
a local key apart (`LOCAL_KEY`), and the leader empties the space, its tables and its pool before
it releases the round (`SharedHeap::local_after_stop`). The tail budget and Windows' commit bound
count space 3's carved words. The words a domain escapes lower the threshold at the escape
(ADR-037's build notes 3), and a domain that finds space 3 carved out asks a global stop. E.10's
idle trigger counts global words as before; the local spaces' words are not in its measure.

## Note (ADR-037, slice WS-Y3b, 2026-12-16): E.10 reads the escapes; the ceiling counts space 3

Under `--low-latency` E.10's reading (`SharedHeap::idle_reading`) adds to the words allocated since
the last collection the words the local space debited from the threshold since it — the escaped
words, a whole freeze's, the orphans' past their allowance —, which the heap rule counts as global
at the escape though no global chunk holds them: before, the reading saw the global chunks alone, a
few words a request under the switch, so the trigger never found a gap worth a collection while the
escapes lowered the threshold to a stop inside a request (the recorded MCP sequence W1 under the
switch: no idle stop, its threshold stops inside requests; with the reading, none inside a request
after the setup and two idle stops, ADR-037's notes of WS-Y3b). And the copy's to-space reservation
holds what a stop copies out of space 3: space 3's carve and the mutators' share the allocation
bound (ADR-037 A.3 as built; the review RV-Y3's F1).

## Amendment (slice WS-E11: E's collections counted by trigger and by pause, 2026-12-17)

E.1's cause stays the collector's input, as before. Beside it, each collection is counted once by
its **trigger**, what asked for it, and once by its **pause**, for the System view's group C (the
counters' plan of 2026-12-15):

- *The triggers* (`mt_heap::Trigger`): the heap rule's threshold (a full space, `Cause::Full`); a
  request (`collectGarbage`, `collectGarbageCompacting`, `collectCodeGarbage`, the test runner's,
  GC stress, the actor table's); E.10's idle collection; an image's save; E.10's memory backstop;
  and ADR-037's space 3 carved out to the allocation bound — a refill refused, whose allocation asks
  a global stop that empties the space (A.3, build notes 1; only under `--low-latency`). The plan
  reserved that slot for M3; it is real since WS-Y3 and named by what it is, `localSpaceFull`.
- *The pause buckets* (`PAUSE_BOUNDS`): below 1 ms, 1 to 10, 10 to 50, 50 to 100, 100 ms and more,
  of the pause `GcStats::last_pause` records (the stop's whole: the copy or the compaction, the
  pages given back in it, a re-form's mark); 50 ms and more is the timed holds' measure of a
  hiccup.
- *Where*: by the collection's leader at its end, inside its round (`Heap::lead_as`; `lead` names
  its cause's trigger), two relaxed increments — so each set sums to the collections, read with no
  collection between (`SharedHeap::collection_counts`; the primitive reads them before it
  allocates). A leader that knows more names its trigger: `collect_idle` the idle collection's and
  the backstop's, `collect_for_local_space` the local route's. The trigger reaches neither the rule
  nor the method: E.10's collections are requested ones to the rule (E.4) as before, and only their
  count moves.
- *Kept in the rule's box* (`RuleCell`'s `TriggerCounts`), not in `GcStats`: eleven more words of
  `GcStats` inside `SharedHeap` moved the fields the interpreter's step and the allocation path load
  (a load's offset in `step::<Plain>`, 0x4c0 to 0x518, in the slice's first listing), as the notes
  of WS-R1P.1 found for the rule itself; boxed with the rule, `SharedHeap`'s layout is main's.

`RuntimeDiagnostics collections` appends the eleven counts after its five (`byThreshold` to
`byLocalSpaceFull`, `pausesBelow1Ms` to `pausesFrom100Ms`; twelve since 2027-01-01, with
`byLayoutChange` before the pauses: the collections that give instances another shape, §28.3); `diag.system` groups them as `triggers`
and `pauses` with the hiccups, and shows E.10's counts (`idleTrigger`) beside them. Forcing tests:
`mt-heap`'s `every_collection_counts_once_by_trigger_and_by_pause` (each trigger, both sums, the
bounds), the idle tests' triggers, `InspectorPrimitivesTest` and `ToolSessionTest` (a request
counted, the sums of one reading). The route's own refusal has no forcing test through the
interpreter (none on main either: the heap's `a_carved_out_space_refuses_and_a_stop_empties_it`
reads the refusal, and the stop's trigger is `collect_for_local_space`'s, which the heap's test
counts).

## Note (A.3, slices WS-K98 and WS-K99, 2026-12-17): the job slot's entry word

**The defect** (WS-K98; batch BC's check, `compact_noregion`'s segmentation fault in
`JobSlot::enter` from a stopped worker's idle wait; its cause read by the review RV-K99). Since
WS-R1P.1 the job slot published the address of the leader's `&'static dyn Helpable`, a fat
reference on the leader's stack, its lifetime transmuted; a helper read the reference's two words
through that address. The source stored both words before the sequentially consistent (release)
store that published the address: no data race, no undefined behaviour. The compiler moved one: in
the heap verifier's build (`heap-verify`), with `SharedHeap::in_parts` inlined into `verify_heap`,
AArch64's load/store pair optimizer (LLVM 23.1.1's) merged the vtable word's store with a later
store of the frame (the guard that retracts, the next word) into `stp x10, x9, [x29, #-0xb8]`
after the release store `stlur x8, [x24, #0x80]`; built with `-C
llvm-args=-aarch64-enable-ldst-opt=false`, the same source stores the word first (`stur x9, [x29,
#-0xb8]` before both `stlur`s). A helper that entered between the two, the leader preempted there
on a loaded machine, called through a vtable of 0. The shipped builds' three sites (the copy, the
compaction, the re-form's mark) stored both words before the publish, the pass having found no pair
there; since WS-K87 the verifiers' scans publish through the same slot.

**Elsewhere** (RV-K99's scan of the default and the verifying build against the same builds without
the pass, every function with an ordered operation): three other stores moved across an ordered
operation, none read by another thread — two in the standard library's `mpmc::list::Channel::recv`
(a store of the frame paired past a release store), one spill in
`Interpreter::materialise_invocation` paired above an acquire load (`ldapurb`). Nothing to change
for them; the pass's move is a defect only where another thread reads the moved store, as the job
slot's helpers did.

**Upstream** (2026-12-18): reported as
[llvm/llvm-project#253694](https://github.com/llvm/llvm-project/issues/253694), with a reduced
test case of ten IR lines and its mirror for an acquire load: `AArch64LoadStoreOptimizer` checks the
instructions between a pair with `MachineInstr::mayAlias` alone, which ignores atomic ordering. It
reproduces with LLVM 23.1.5 (rustc 1.100.1's), 23.1.7, 23.1.8 and main (24.0.0git, 2026-12-17);
WS-K99's form stands until a rustc carries the fix.

**As built** (WS-K99, from WS-K98's proposal, after RV-K99). The slot holds four words on its cache
line: the job's own address, its entry (`join::<H>`, a function that takes part in a job of type
`H` under `or_abort_job`), `users` and `seats`. `publish::<H>` claims the slot by a compare-and-swap
of the entry from null, then stores the seats and the address (each sequentially consistent, the
address's store the release a helper's acquire reads); it is never inlined, and the leader writes
its job before the call: the call's only stores are the slot's ordered words, and a call handed the
job's address, which it keeps, is a boundary no store of the caller's is moved past, so no plain
store is left beside the release store for the pass to pair across it. A helper raises `users`,
loads the address, takes a seat, loads the entry and calls it with the address; the retract clears
the address, waits until `users` is zero, clears the seats, then the entry, the claim. No caller
transmutes a lifetime any more; a helper reads nothing of the leader's frame but the job.

**One job at a time, enforced.** Two heaps that share the copy threads (`CopyPool::lend`, which
names it unsupported but memory-safe) share the slot. With one word a second publish only replaced
the first; with two, heap X's address beside heap Y's entry would be a call of one job's code on
another's frame. The claim excludes it: a publish that finds the entry set stores nothing and
answers `false`, and its leader runs the job without helpers and does not retract (ADR-032's jobs
never wait for a seat, so this is the job of a round whose seats nobody took).

**The orderings.** A helper's load of the address reads one publish's address store; that
publish's entry store (its claim) is sequenced before it, so the helper's entry load, after its
address load, reads that entry or a later one. The entry is cleared, and the next publish's entry
stored, only after this job's retract saw `users` at zero, which it reached by reading this helper's
decrement (a release read by the wait's acquire), sequenced after its entry load; so the entry load
reads neither. A helper therefore calls the entry stored with the address it loaded, even when a
later job of another type sits at the same frame address, and never a null entry (`enter` asserts
it in debug builds). The seats and the users are as before (A.3; the model's (S), (U)).

**The model.** `copy_model.rs`'s job slot gains the entry word: each round's job of another type,
its claim (the entry) stored before the seats and the address, cleared after the retract's wait, a
helper loading it after its seat, and the property (P), a helper takes part through its job's own
entry. Two seeded defects break (P): `EntryAfterAddress` (the leader stores the entry after the
address, the order the compiler made of the reference's two words) and `EntryClearedBeforeWait`
(the retract clears the entry with the address). Seventeen seeded defects in all. The model takes
the job as built before the publish's first step and has one leader, whose claim always succeeds;
the moved store is outside its steps, and the call boundary is what keeps it out of the code.

## Amendment (B.1, slice WS-PF7: a seat offer wakes the stopped workers that sleep, 2026-12-18)

A stopped worker's wait sleeps once its spins and yields are spent (ADR-011's amendment of slice
WS-PF7): parked or held, it raises its slot's `sleeping` flag, fences, looks at the release and at
the job slot again (`JobSlot::offered`: an address and a seat left, sequentially consistent) and
parks when neither holds. Every seat offer — the copy's, the compaction's, the re-form's mark, the
region verifier's parts — wakes it after the publish: `WorkerSlot::wake_for_seats` (before it
`unpark_if_held`, which unparked a held worker's thread alone) fences, then unparks a slot whose flag
is raised, taking it down, and otherwise a held slot's thread as before, so that a held worker
asleep in its managed wait's park still joins from the start. The publish stores sequentially
consistent, so the offer and the sleeper's second look are the same Dekker pair as the release's
(no offer is slept through: `copy_model.rs`' property (O), with the seeded defect
`OfferWakesHeldOnly`). The copy still never waits for a seat (B.3): a sleeper woken late, or a
sleeper of another heap that shares the copy threads, which its own heap's offer alone wakes, simply
does not join. A retract wakes nobody.

**The readings** (RESULTS.md, WS-PF7; ws-pf7 cd08dacd against main c52e00f6, L0 and L1): the
verifying compact form at 15 workers kept its wall (0.995–0.998) with system time 0.13 of base's on
the Mac and 0.08–0.09 on Windows; at 127 workers on Windows wall 0.975 and system time 0.04; the
ordinary parallel run (63 workers), par15 and scal15 within 1 % of wall. Not flagged by the rule,
but reported: the medians of G.5's 10 µs bodies inside a transaction read 15–17 % less speed-up on
Windows at both layouts, and outside 3.5–4.6 % less. Neither is the mechanism's: the review
(RV-PF7) counted no stop of another worker and no sleep in either row; the inside row's times are
bimodal in both arms (226–257 and 275–318 ms; the slow mode 5 of 13 tries for base, 9 of 14 for
this slice, p = 0.26), its cause unknown, and the outside row's 3.5 % is unexplained. The Mac's
par and scal15 rows were not read (the second hold cancelled).

## Amendment (A, B.3, C.4, E: the copy gives instances another shape, 2027-01-01)

§28.3 asks that instances follow their class when its instance variables change. The collection for
it (`Cause::Reshape`, `Trigger::Reshape`) runs inside a clean stop (ADR-011's amendment of the same
day) that its asker leads, after the asker's other changes: `WorldStop::collect_with`, with what
`Heap::lead_as` does for every collection, the copy threads woken and the work between rounds
cancelled before.

- **The copy** takes the plan (`mt_core::reshape`) as it takes a re-form's map. An instance is
  claimed as every object is, then placed in its new shape by `Job::reshape`: named slots by the map,
  an added one the from-space's `nil`, which the scan forwards as every slot; indexed slots behind
  them; the length in the header or in its own word, as the new one needs; a resized object's tail
  kept and its logical length moved by the same difference; a stand-in (`REMOTE`) left as it is.
  Under batch claims (A.4) it is placed at once, in a block of its own: that waits for no claim.
- **Two forms of the code**, by a const parameter of `Job`: a collection without a plan is compiled
  as it was. One test more for each object would have been cheap too, but would have needed a reading.
- **The budget of chunk tails** (`chunk_for`) pays each chunk whole but for its first object and gets
  nothing back. That is right while the budget, the reservation less what was carved, is at least
  what is copied. With a plan the room is what `WorldStop::room_for` tested, which may be a few chunks
  beside the objects. So a full chunk gives back what the objects after its first one took. What is
  carved and what is left to copy never pass the room together, whatever the threads' interleaving;
  the debug builds assert it. Where large objects leave so much of their chunks empty that the rest is
  used up, each object after them gets a chunk of its own, as in an ordinary copy without budget:
  correct, and a long chunk table.
- **The room** is tested before anything changes. Needed are the new sizes, which the walk adds up, a
  64th of them for the ends of chunks, and a chunk for each thread and label. That has to fit the
  reservation; what stays has to fit the bound of E.8, or the next allocation would fail; a given
  ceiling has to hold both semispaces, in B.2's unit (ADR-034), after the pages above the two tops
  were given back where that helps. The copy may use all that these limits leave; on Windows the
  test commits what is needed and as much again as the objects where the system grants it, and the
  copy carves nothing beyond. That is enough for every end of a chunk: each is shorter than the
  object that found no room there. A default ceiling (`HeapConfig::ceiling_is_default`) may be passed during
  the stop, by the administrator's decision of 2027-01-01. Only a heap whose objects then take more
  than the copying bound passes it; such a heap compacts from there on, and gives the idle semispace
  back in the same pause (ADR-034 C.5).
- **The heap rule** reads it as a requested collection (E.4).

The oracle `Copier` knows the plan too, and gets the same budget. The tests compare what becomes of
an instance with the plan slot by slot, and the parallel copy with the serial one, at 1, 4, 8 and 15
threads over seeded hierarchies with labels, weak objects, ephemerons, IDs, resized objects and
stand-ins, and beside a frozen region whose outward slots alone name the instances.

The copy counts the instances that it gave another shape, by class. The asker tells the count, and
the heap verifier of the test builds finds as many after the copy, and none in the frozen region. So
an instance that the copy left in its old shape shows at once, also where nothing uses it.
