# ADR-032: Parallel copying as the one collector: the stopped workers and parked copy threads copy in the same stop, the serial copy its one-thread setting; a start-up tune-in for thread count and placement; the 5 % heap rule under a ceiling; the semispaces' spacing

Status: Proposed (2026-11-11; defaults apply until the owner decides). Written by the owner's
decision D93, which chose ADR-031 E step 2's outcome, parallel copying alone, and asked for the
build's design before anything is built. Documents only; no code changed. Date: 2026-11-11. Spec:
§3.2, §29, §29.1, §34.4. ADR-001, -011, -024, -025, -026, -027, -030 (off-ramp 1, WS-R1P), -030A,
-031; roadmap decisions D82, D84, D85, D92, D93; [the engine plan](../engine-plan.md).

## Context

**The owner's words, verbatim.**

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
their resolution at the end), then the owner's answers to its open questions, then the slices of
H. Nothing here adds a barrier, a level, or a second collector.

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
| Stores and loads (the physical accessors under ADR-002's barrier) | unchanged; no collector barrier | nothing | unchanged |
| The safepoint poll (the attention word) | unchanged | nothing | unchanged |
| A parked worker's wait (`Heap::park_if_requested`) | each look also reads the job slot: two relaxed loads (`JobSlot::help`) | nothing: the loop runs only inside a stop | kept |
| An idle worker's entry (`WorkerSlot::go_idle`) | a mutex taken and `thread::current()` stored at **every** idle entry | a lock and two reference-count updates per idle entry, not measured | the handle registered on the thread that uses the `Heap`, once: at `run_worker`'s start and on the session's own thread, again only when a `Heap` moves to another thread (`attach` runs on worker 0's thread before the handle moves into `mt-worker-i`, `session.rs`, so it cannot register there): nothing per entry |
| An idle worker's exit (`wake` → `wake_helping`) | the copy joined only while a leader holds the slot | nothing outside a stop | kept |
| The reference executor's quantum end | nothing | nothing | one addition per quantum to E.7's step counter, never per step |
| The session (`Session::open_with`) | `set_copy_threads(workers)`, once | nothing | B's configuration, once; the copy threads created lazily, after a round and never in it (B.4); the prelude at a machine's first start only (D.4) |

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

**No second runtime.** The number of copying threads is a value the leader reads when a collection
starts; no interpreter code tests it, and the binary has one interpreter and one copy. The tune-in
prelude (D) sets that value at start-up: the owner's "decide in a prelude", without two runtimes.

**"The existing GC rests for cases where parallel collector can't win."** That case is the copy at
one thread: the same code with no helpers. On the release machine the one-thread run was 1 to 4 %
faster than main's serial copy on rung 10 (58.55 against 59.22 ms, 216.69 against 222.74, 393.74
against 397.86, today's rule) and 2 to 3 % slower on rung 11 (S 3.93 against 3.85 ms, F 5.26 against
5.12). So nothing is kept beside it (A.2), and the owner's doubt ("this might even be contestible")
is answered: there is one collector, and too few cores means its one-thread setting.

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
until WS-R1P.2 ports the job to the arm, at one thread first (question 1).

**A.3 Work, forwarding and termination** (the prototype's, kept unless named).

- *Forwarding.* A thread claims an object by a compare-and-swap of its from-space H0 to a busy mark
  (`BUSY`: the GC mark and FORWARDED with address 0, which no other header carries during a copy),
  copies it into a chunk of its own, then stores the forwarding header with release; a loser waits
  for the header. A key deferred ephemerons wait on is released by the claim's winner alone, the
  index under a lock (ADR-023 D.1).
- *Work.* Each thread keeps scan ranges: whole objects copied and not yet scanned (its frontier, a
  Cheney scan pointer per open chunk) and pieces of 256 slots of a larger pointer object, on a
  private stack that takes no lock. The prototype hands work to idle threads through **one shared
  pool under one mutex**, read at 15 threads at most. The owner's machines run 63 and 127 workers
  by default (ADR-025's table of the machines); no reading exists of one lock under that many
  threads. **The build keeps the private stack and shards the pool**: when another thread is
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
  (G.4).
- *The serial steps between phases* run on the leader while the others wait for the next phase
  (A.5).

**A.4 Copy chunks, their tails, and the join.** In the prototype each thread fills copy chunks of
its own, one open chunk per attempt label, carved off the to-space's bump pointer by
compare-and-swap; a thread's chunk is the serial copy chunk divided by the thread count (at least
64 words), so the open chunks' tails at the end come to about one serial chunk per label. At the
end the threads' chunks, sorted, are the chunk table.

- *Labels apart from threads* (the build). Committed objects keep per-thread chunks. An object of
  an attempt's label is copied into that label's one open chunk, shared by the threads, each
  taking its words by an atomic add on the chunk's top, the chunk sized and refilled as the serial
  copier sizes a label's. Labelled objects are those of attempts open at the collection, few next to
  committed ones, so the shared top costs little (a judgement, read by G.3's attempt rows); a
  label's tails stay one chunk's, its ranges as few as the serial copy's (A.1 item 4), and
  Windows' commit before a copy counts per-thread tails once and per-label tails once a label
  (`copy_bound`, F item 4). Without it, 127 threads could leave about 127 × 512 KiB, 63.5 MiB, of
  tails per live label (derived from A.4's chunk size below).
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

**A.6 Where the prototype and the earlier records disagree.**

- ADR-030's sketch of P8.5 parallelised "only `scan_all`'s copy ... over the parked workers". The
  prototype also runs the scans inside the weak policy's settlement and after the ephemeron roots,
  and seats the held idle workers too (the leader unparks them so that they do not sleep out the
  2 ms idle slice, `PARALLEL_IDLE_SLICE`).
- ADR-030 B.3 judged that "parallel copiers reach about half to two thirds of linear at this core
  count". Rung 10 read 0.6 to 0.7 of linear at 15; the image read 0.25 to 0.28 (3.7 to 4.1 times
  at 15), below that judgement, its serial steps the reason.
- ADR-031 B row 2 and ADR-030 P keep "the existing collector ... the reference executor's always".
  C.3 departs from that if the owner agrees (question 2): the reference executor's collection may
  copy with threads, its collection points kept deterministic by accounting.
- ADR-031 J.2 fixed `--heap-limit` as a held threshold below 32 GiB; E.8 and E.9 amend both.
- The prototype's test knob `MANYTALK_GC_THREADS` spawned N − 1 threads for each collection and was
  read by `SharedHeap::new`, so it reached every heap a `cargo test` binary made; the build keeps
  parked threads (B.4) and makes the variable the documented override (D.4), read by `manytalk`'s
  session alone, never by `mt-heap`.

### B. Who copies (item 2)

**B.1 The stopped workers.** As in the prototype: a parked worker takes a seat from its safepoint's
spin, a held idle worker from its managed wait. They are on a core already, which is why the
prototype measured well with them.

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
order is a judgement; WS-P9.2 reads it on the owner's machines.

**B.4 Their life and their cost when idle.** Created once and lazily, joined at exit; never per
collection and never inside a pause, since a pool of 15, 63 and 127 threads takes 132, 656 and
1 300 µs until every thread runs on the release machine, 188, 867 and 1 761 µs on the owner's Linux
machine and 372, 1 450 and 2 998 µs on the owner's Windows machine (ADR-025 `spawn`), a tenth or
more of a whole `run --eval '0'` (10.73, 19.56 and 21.30 ms, ADR-025 S3). They are created by the
prelude when it runs, or else after the round of the first collection whose live words pass 32 MiB
(about 11 ms of serial copy at 0.33 ms per MB; a judgement): before that the leader and the stopped
workers copy, and a short run never creates them. Between collections each is parked: no
processor time, a small stack (256 KiB, a judgement: the copy is iterative) and its lane's
buffers, kept for reuse. The leader wakes them when it opens the round,
before it waits for the workers to park, so the wake overlaps the stop: a park/unpark round trip
costs 2.96 µs on the release machine, 4.80 on the Linux machine and 0.70 on the Windows machine
(ADR-025 `wake`, two wakes per round trip). Stopped workers without a seat wait as today (256 looks,
then yield); on x86 a spinning SMT sibling shares a core with a copy thread, and whether such a
worker should block instead is to be verified by WS-P9.2 (default: today's wait).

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

**C.4 The image's save and load** run the one-thread setting (A.2): only `manytalk build` saves, so
its pause is on no program's path.

**C.5 The rule's clock.** A heap rule that reads wall-clock time (D92's) is not deterministic. Under
the reference executor its time inputs become counts (E.7).

### D. Thread count and placement under a memory-bandwidth bound (item 4)

**D.1 Which numbers exist and which do not.**

| Exists | Where |
|---|---|
| The parallel copy on the release machine at 1, 4, 8 and 15 workers, on rung 10's three heaps and rung 11's programs | WS-P8.5 |
| The serial collector's pause per MB live on all three machines: the release machine 0.309 to 0.345 ms, the owner's Linux machine 0.291 to 0.403, the owner's Windows machine 0.647 to 0.807 on its heap arm and 0.311 to 0.353 with `zeroed-semispaces` | ADR-025 S3 (set A's heap rows) |
| The Windows heap arm's collector after ADR-027 B.1: 0.34 to 0.44 ms per MB live | ADR-027's Context |
| Streaming reads and copies at 1, 8 and one thread a core on all three machines; one L3 slice's link on Windows | ADR-025 S3 (below) |
| SMT's yield on a streaming read: 1.12 (Linux), 1.03 (Windows); k workers on k/2 cores' both threads 1.02 to 1.81 times k cores' time (Linux), 1.13 to 1.76 (Windows) | ADR-025 S4 |
| Where Windows runs the default 63 workers: 95 to 97 % in processor group 0 | ADR-024's notes of N2.1 |

**Not read anywhere:** any parallel copy on x86-64; any copy above 15 threads; any placement of
copying threads; dedicated copy threads, or a QoS class for them, on the release machine; heaps
shaped against parallel copying (a long chain); and the heap rule of E.

**The streams (ADR-025 S3, GB/s, median):**

| | Release machine | Owner's Linux machine | Owner's Windows machine |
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
  is the owner's 22:43 remark in numbers, and why the thread count is tuned rather than fixed.

**D.3 Placement, per platform.** Only copy threads are placed; the workers are not pinned (their
placement is scheduler work, ADR-028 M row 3b).

- *macOS.* No hard affinity for a user process. Copy threads run at the QoS class
  `QOS_CLASS_USER_INTERACTIVE` (D.8), which the system schedules on performance cores first; the
  release machine has 12 performance and 4 efficiency cores, and its default 15 workers include the
  efficiency cores (ADR-025 item 6). A 256-slot piece bounds what a slow lane holds at a phase's
  end.
- *Linux.* `sched_setaffinity` per copy thread (D.8). Named placements, read from `/sys` as
  `tools/machine.py topology` reads them: `spread` (one thread a core, round-robin over the L3
  slices, SMT siblings last) and `compact` (fill one slice, then the next). The owner's Linux
  machine is one NUMA node. On a machine with several nodes the to-space's pages are first touched
  by whoever copies into them; an interleave policy for the semispaces is a later question, not
  designed here.
- *Windows.* `SetThreadGroupAffinity` per copy thread, so that a copy thread may sit in the
  processor group the default 63 workers leave nearly idle (Windows packs them into one group of
  its choosing: 95 to 97 % of group 0 in ADR-024's probe): that group's four slices' links are
  bandwidth the stopped workers cannot reach. The same named placements, over both groups. Seeing
  the second group at all takes a foreign function (D.8): `available_parallelism` answers 64.
- *SMT.* Siblings are taken only when k exceeds the cores placed, since a sibling adds at most 3 to
  12 % on a streaming read (D.1).

**D.4 The tune-in prelude** (the owner's suggestion; the primary mechanism by the owner's 22:47).

- *What it measures.* The real copy (the build's job, its real copy threads and placements) on a
  **scratch heap** of its own: two semispaces apart from the program's heap, filled with a synthetic
  graph built in Rust of S = max(128 MiB, 2 MiB per logical processor the process may use), at most
  1/32 of physical memory, in fixed shares: 60 % small bushy objects of 2 to 8 slots in trees of
  fan-out 4 (the image's shape), 35 % pages of 1 000 slots holding 16-slot arrays (rung 10's), 5 %
  one linked chain (the worst case); the shares are a judgement, which WS-P9.1 checks by the
  prediction's error on the counted samples. Both semispaces are touched by an untimed copy each
  way first (so no trial pays first-touch faults); then timed copies alternate directions. Per
  trial: the copy's time per live MiB.
- *The trials, bounded.* A first pass, one run each: k on a ladder (1 on a quarter of S, then 2,
  4, 8, 12, 16, 24, 32, 48, 64, 96, 127, up to the processors the process may use), on x86 at each
  placement of D.3 that differs from k = 8 up (below, `spread` alone), stopping when two steps in
  a row gain less than 5 %. A second pass: the best three settings, three runs each, interleaved
  (A B C A B C). At most 40 trials.
- *Its choice.* The smallest k whose median rate is within 10 % of the best median, with that
  trial's placement; fewer threads disturb less and leave fewer stragglers (both numbers
  judgements). It records the choice, its predicted time per live MiB and the one-thread rate.
- *Its budget* (derived, unmeasured; both machines' per-thread rates from D.2, the build of the
  scratch heap a guess). The release machine: the first pass about 0.1 s (128 MiB at 0.33 ms per MB
  is 44 ms at one thread; 23, 12, 6.5, 5 and 4.6 ms at 2 to 15 threads), the second pass about
  0.05 s, building and touching 2 × 128 MiB about 0.1 s: about 0.25 s. A 128-thread machine: the
  first pass about 0.3 s at two placements (256 MiB at about 3 GB/s a thread, 0.7 of linear), the
  second about 0.05 s, the build and the first touch of 2 × 256 MiB at 178 to 207 µs per MiB about
  0.25 s: about 0.6 s. The cap: 0.5 s plus 4 ms per logical processor (0.56 s and 1.01 s), past
  which the prelude stops, caches nothing and runs with the default.
- *It blocks the start*, once per machine key: it is a prelude, and running it beside the program
  would let the program's mutators disturb the trials (and the trials the program) and would need
  every real collection to stop them first. *After a failure* (busy, unstable, over budget) it
  backs off: the cache records the failure and its time, and the next attempts come after one hour,
  then one day, then only on `--gc-tune now` or `manytalk tune`. A start that finds a valid entry
  reads one small file.
- *On a busy machine.* The prelude reads the machine's processor time used by other processes over
  50 ms before and after its trials, where the system offers it (D.8). Above 10 % (a judgement;
  D55's 1 % is a measuring limit, too strict for a start-up), or with the chosen trial's
  repetitions spread by more than 15 %, or the choice less than 1.5 times the one-thread rate, it
  fails as above. At most one process tunes at a time (an exclusive lock file in the cache's
  directory); the others use the default and do not wait.
- *Its cache, per machine.* A file per key in the user's cache directory (`~/Library/Caches` on
  macOS, `$XDG_CACHE_HOME` on Linux, `%LOCALAPPDATA%` on Windows, under `manytalk/gc-tune/`),
  written atomically (a temporary file renamed). The key: the processor's name, the logical and
  physical cores, the core types, the L3 slices and NUMA nodes, the processor groups, the physical
  memory, the system's name and version, the processors the process may use at start (`taskset`,
  `start /affinity`, a cgroup's quota through `available_parallelism`), the ManyTalk version and a
  collector version the build bumps whenever the copy changes; whatever D.8's functions cannot read
  on a system is left out of its key. A changed key tunes again; nothing expires by age. *The file
  is data*: read with a size limit, its fields checked and clamped (k within 1 and the processors
  the process may use, a known placement name, a positive finite rate); anything else is ignored as
  a missing entry.
- *Overrides*, in this order: the option, the environment, the cache, the default. `--gc-threads N`
  (`MANYTALK_GC_THREADS`; N = 1 is the serial setting), `--gc-placement NAME` (`spread`, `compact`,
  `none`; `MANYTALK_GC_PLACEMENT`), `--gc-tune off|auto|now` (`MANYTALK_GC_TUNE`; `off` uses the
  default, `auto` the cache or a tune-in, `now` tunes again and rewrites the cache), and `manytalk
  tune`, which runs the prelude alone and prints its table. Runtime options for `run`, `test`,
  `serve` and `verify --fixpoint`, before or after the command, as `--heap-limit` is. They are read
  by `manytalk`'s session alone: the library's `HeapConfig::default()` and `cargo test` never tune
  and never see the variables, and the test harnesses that start `manytalk` set
  `MANYTALK_GC_TUNE=off` so that a developer's cache does not reach a test.
- *How its result is validated without risking a real pause.* (1) Inside the prelude: repetitions,
  their spread, and the choice against the one-thread rate, all on the scratch heap. (2) The method,
  once per kind of machine and never on a user's run: WS-P9.1 and WS-P9.2 compare the prelude's
  choice with an exhaustive grid of thread counts and placements on the counted samples, in
  measuring holds; the method is accepted where the choice's longest pause per sample lies within
  10 % of the grid's best (a proposal; the owner sets it, question 5). (3) At run time, observation
  alone (D.5), which can catch a prediction that was too optimistic and never a choice that was
  merely not the best: only (2) can, offline.

**D.5 Online: observation only.** The alternative, tuning from the first real collections (trying
k on real pauses and keeping the best), is refused by the owner's 22:47: a trial on a real
collection can make that pause longer than the setting known to be good. It is also confounded,
since each real collection copies another heap. What stays online: every collection records the
threads that joined, its pause, its live words and its serial steps (cheap counters in `GcStats`,
nothing per allocation). When the observed time per live MiB exceeds the prelude's prediction by
more than twice on at least 4 of the last 8 full collections over 64 MiB live (below that the serial
steps dominate, A.5; both numbers judgements), the runtime marks the cache entry to tune again at
the next start and reports it once through `RuntimeDiagnostics collections`. **It changes nothing
during the run**: a fallback to fewer threads would itself be a setting untried in the conditions
that caused the mismatch. Question 6 states the alternative the integrator's reading of the
22:47 word allows, a fall back to the stopped workers alone, and that it can lengthen a pause, the
risk the owner named.

**D.6 The default without a cache** (the prelude off, failed or not yet run): k = min(the
processors the process may use − 1, 16), placed `spread` where placement exists. On the release
machine that is 15, the count WS-P8.5 read to pass D92 on every counted sample; 8 would not (the
1 GiB churn's 54.50 and 55.74 ms). Under the parallel executor the stopped workers take its seats
first (B.3); under the reference executor 15 is the leader and 14 copy threads, which WS-P9.1 reads
before the default is accepted (the prototype read 15 workers, not 15 threads beside one worker).
On the 128-thread machines it is 16, **not shown to pass**: WS-P9.2's grid decides that default
(D.2 says more threads can be slower there), and until it reads the record claims nothing for
x86-64.

**D.7 Recommendation.** The prelude, cached per machine, primary; observation alone online; placed
copy threads on Linux and Windows, QoS on macOS. What the recommendation still needs: the x86-64
readings of WS-P9.2, where the copy is expected to meet the bandwidth (D.2), told to the owner a day
ahead.

**D.8 The foreign functions it needs** (ADR-007: the runtime crates are `std` only, and a platform's
functions are reached through `mt-platform`'s safe wrappers, each added by the owner's decision;
today that crate is empty off Windows, ADR-024 B.0). Every one below is optional: without it the
build runs, and the column says what is lost. Question 13 puts the list to the owner.

| System | Function | For | Where | Without it (`std` only) |
|---|---|---|---|---|
| macOS | `pthread_set_qos_class_self_np` | copy threads on performance cores (D.3) | `mt-platform`, a new `macos` module | the system places the copy threads, efficiency cores possible |
| macOS | `sysctlbyname` (`hw.memsize`, `hw.perflevelN.physicalcpu`, `machdep.cpu.brand_string`, `kern.osproductversion`) | the default ceiling (E.8); the cache's key (D.4) | `mt-platform`, `macos` | a fixed default ceiling (question 9); a key from `available_parallelism` alone |
| macOS | `host_statistics` (`HOST_CPU_LOAD_INFO`) | the prelude's busy check | `mt-platform`, `macos` | no busy check; the trials' spread alone |
| macOS | `madvise` | memory given back (E.3) | `mt-platform`, `macos` | the threshold shrinks, the pages stay |
| Linux | `sched_setaffinity` | placement (D.3) | `mt-platform`, a new `linux` module | placement `none` |
| Linux | `madvise` | memory given back (E.3) | `mt-platform`, `linux` | as on macOS |
| Linux | none: `/sys`, `/proc/cpuinfo`, `/proc/meminfo`, `/proc/stat`, `/proc/self/status`, `/sys/fs/cgroup/memory.max` read as files | topology, the processor's name, memory, busy check, the processors allowed, a cgroup's limit | `manytalk` | nothing lost |
| Windows | `SetThreadGroupAffinity` | placement, both groups (ADR-024's row "a foreign function D52 did not list") | `mt-platform`, `windows` | placement `none`, one group |
| Windows | `GetLogicalProcessorInformationEx` | cores, L3 slices, groups | `mt-platform`, `windows` | `available_parallelism` alone (64) |
| Windows | `GetActiveProcessorCount` | both groups' processors | `mt-platform`, `windows` | one group's 64 |
| Windows | `GetSystemTimes` (in each group, as `tools/machine.py cpu` reads it) | the prelude's busy check | `mt-platform`, `windows` | the trials' spread alone |
| Windows | `GlobalMemoryStatusEx`, `QueryInformationJobObject` | the default ceiling; a Job Object's limit | `mt-platform`, `windows` | a fixed default ceiling; a job's limit unseen |
| Windows | `VirtualFree` with `MEM_DECOMMIT` (the function is linked already, for the release) | memory given back (E.3) | `mt-platform`'s `Reservation` | as on macOS |

The fallible reservation of E.9 needs no foreign function (`std::alloc::alloc_zeroed`, in
`mt-heap`, which opts in to `unsafe` already). ADR-007 and ADR-024 B.0 are amended with the
functions the owner approves.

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
before three exist, the prelude's prediction for the setting in force, or without one (no cache,
`--gc-tune off`) the median of the collections so far. The target share s* = 2.5 % (half of D92's
5 %, a margin for lag and estimate; a judgement, question 7). The budget that meets it: from
ĉL ÷ (ĉL + B ÷ r̂) = s*, B* = r̂ × ĉL × (1 − s*) ÷ s*. Then B = max(B*, floor), the floor
max(L, initial − L) (a threshold of at least twice the live words and at least the initial
threshold), and last B = min(B, bound − L), so the ceiling's bound (E.8) wins where the floor
passes it; once L itself reaches the bound, a request that does not fit after a collection is out
of memory, as today. **The floor is not today's space rule**: that rule doubles the whole threshold
once the top passes half of it (`threshold_after`), so it holds anywhere from two to four times the
live words (at 20 MiB live a 25 MiB threshold becomes 50; the floor gives 40); the floor is its
lower end.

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

**E.4 Requested collections are kept out of the rate.** Their pauses count in D92's time in pauses
and in ĉ; their intervals do not cut r̂; they change B only through L (the floor and the ceiling).
`collectGarbage` in a loop (S's 128 such collections) cannot grow the heap, as today ("A requested
collection never grows it by time").

**E.5 The first collections.** After the load the threshold is today's, max(capacity, 2 × the
image): 25 MiB for the kernel image (ADR-031 G.5). The first full collection gives r̂; ĉ is the
prelude's prediction until three collections exist (without one, E.2's median of those so far),
which keeps the first collection after a growth (whose to-space pages are new, F item 3) from
inflating it where a prediction exists.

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
  not today's rule (E.2): F at 15 workers gets about twice its survivors (up to 22.9 MiB) where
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
executor the 512 MiB and 1 GiB samples **pass by the run's length**, which ADR-031's E step 1 left
to the owner: question 14, where the integrator's recommendation, already given to the owner, is
that such a pass does not count for the pause number, which G.1 then reads from a collection of
that heap at that setting. Where B* passes the floor is allocation-heavy code on a small live heap,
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
  lease, the fatal error in plain code); a limit below the image stays a usage error. The unit
  changes what today's lines mean: `docs/getting-started.md`'s `--heap-limit 64M` and the tests of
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
  the ceiling is clamped to it, and a `--heap-limit` above 4 GiB with it is a usage error.

**E.9 The address space** (a load-bearing layout constant; the amendments below).

- *`SPACE_STRIDE`*, the distance between the two semispaces' virtual bases, rises from 2³⁶ (64 GiB,
  which keeps `--heap-limit` below 32 GiB) to **2⁴² (4 TiB)**: a ceiling up to about 4 TiB, past
  any machine in sight (the owner's Linux machine has 896 GB). References stay virtual, `base + 8 ×
  index` (ADR-006 hook 10); an oop carries 61 bits of address (`Header0::forwarding`), so 2⁴⁴ + 2 ×
  2⁴² is far inside. `SharedHeap::locate` writes the stride's shift as a literal `>> 36`; the build
  derives it from the constant (`SPACE_STRIDE.trailing_zeros()`), which changes no instruction.
  The stride costs no memory: it numbers oops, it reserves nothing.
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
  commit charge is what the ceiling counts there, a quarter of physical memory (the owner's machine
  has 255.3 GiB, equal to its commit limit). Giving pages back adds a decommit to `mt-platform`'s
  `Reservation` (E.3; D.8).
- *The image format is untouched* (format 1, bytecode 2): an image stores its saved base and words
  and is relocated at load (`Heap::load_configured`), whose check `used × 8 ≥ SPACE_STRIDE` only
  relaxes. No object's layout changes, so the runtime layout version stays 10.
- *The placement feature* (ADR-025's amendment) puts its second semispace a stride above the first
  (`space/placement.rs`); the larger constant flows through unchanged.

### F. What else the build carries or leaves (item 6; the owner's to decide, question 10)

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
   µs per MiB on the release, Linux and Windows machines (ADR-025 S3), against a copy's 330 or so.
   *Recommendation: carry it*: after a collection that raised the threshold's high-water mark, one
   copy thread, after the round's release, touches the idle semispace up to the next copy's expected
   bound (the live words, grown as the last collections read them grow, and the tails); on Windows
   it commits (the reservation's own `commit_to`) and touches. It touches a page by an atomic add of
   zero to one of its words, which faults the page in and changes no value, and it works in slices
   of 256 KiB that the leader cancels and waits for, as for E.3's give-back, after it takes the lead
   and before it opens a round: so it never runs across a copy, and one longer than an interval
   (8 GiB at Linux's 178 µs per MiB, about 1.4 s) stops partway, the copy faulting in the rest. It
   costs that background time once per growth and no memory the next copy would not take.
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
definitions are WS-P8.2's, with one addition that waits for question 14: a cell without a loop
collection is read for the pause number from a collection of that sample's heap at the same
setting (its setup's, or one the sample requests after the loop), as the integrator recommends,
and passes the share by the run's length only.

- *The release machine (D39 binds there)*: each sample under the build's default (the prelude's
  choice and the rule); the parallel executor at its default 15 workers and at 1, 4, 8 and 15 copy
  threads; the reference executor with its copy threads; `--gc-threads 1`; and at WS-P8.5's held
  heaps under `--heap-fixed`, so the readings compare. Main's binary in the same rounds as control.
- *The owner's Linux and Windows machines*, told a day ahead: the same samples at the machines'
  default workers (127 and 63), at D.6's default and at the prelude's choice, and a grid of copy
  threads (8, 16, 32, 63, 127) by placement (`spread`, `compact`, `none`), which is also D.4's check
  of the prelude and what decides D.6's x86 default.

**G.2 `gc_costs`.** The existing sections on the build: `heap` (pauses over live heaps of 10 MB to
1 GB at 1, 4 and 15 workers), `roots`, `rate`, `serial`, `burst`, `soak`, and `ladder`'s grids P10
and P11 (the counted samples). New rows:

| Row | What it reads |
|---|---|
| `prelude` | the prelude's time, its trials and its choice; start-up with the cache and without, beside `run --eval nil` |
| `rule` | the threshold and the share interval by interval over a sample that grows a live set, holds it, then drops it: growth, hysteresis, shrinking and memory given back; rung 1's large-buffer cells, where the floor does not bind |
| `shapes` | a long chain (the copy's worst shape); many weak objects and ephemerons; many IDs: the serial steps of A.5 where they are large |
| `idle` | an idle `serve` for 60 s: its processor time with the copy threads parked |
| `oversubscribed` | k copy threads while k busy processes run: a preempted copy thread that holds work delays a phase's end |

**G.3 "The interpreter pays nothing", read.** The guard rows at two layouts (ADR-028 L.3; L0 and
L1), the build against its base: `platform_costs --only interp` (the reference executor and one
worker), `tx_costs --only plain`, the reference suite, `family_costs --only scaling` at 1 and 15
workers, and `tx_costs`' rows of attempts (`rollback`, the ownership test over an attempt's
ranges, A.1 item 4); F item 1 apart. Their tolerance is the owner's to set after reading (ADR-031
L.2); layout alone moves these rows (WS-P7.2; D75).

**G.4 The gate's correctness checks.** `cargo test -p mt-heap` at 1, 4, 8 and 15 copy threads, and
at 63 and 127 on the owner's machines; the image suite under both executors at those counts; GC
stress at 15 threads; the aligned comparison (`MANYTALK_GC_STRESS=10000`) against the oracle,
`Copier` in the test build (A.2): every collection's words, survivors up to isomorphism, IDs, weak
referents and ephemerons cleared; C.3's determinism test over the reference seeds main repeats,
under the rule and under `--heap-fixed`; the restore test with the job at one thread doing the save
and the relocation; a bounded model check of the job slot, the seats and the phases' end with
seeded defects (`stateright`, as `family_model`); an oversubscription soak with more copy threads
than cores; the stage gates 6 to 8 at 1 000 seeds on both machines at the release; and an
independent review of the copy and its termination before WS-R1P.1 merges (ADR-031 B row 13's
form). **A prerequisite**:
`ToolSessionTest>>testClosesABusyActorWhoseTurnThenSettles` fails on main under `--parallel` at
15 workers (first failing seeds 714, 115 and 11 over 3 000; WS-P8.5's notes), a race of main's
that the integrator gave a slice of its own; it is fixed before G.4's suites can read the build.

### H. Slices, order and the release (item 8)

| Slice | What | Size | After |
|---|---|---|---|
| (main's race) | `ToolSessionTest`'s race under `--parallel` (G.4's prerequisite), the integrator's slice of its own | S | now |
| WS-R1P.1 | One collector off the reservation arm (A, B, C): the job the shipped copy, the one-thread setting for the save and the load (the restore test), `Copier` kept for the tests as the oracle; the private stacks and donation deques; labels' shared chunks, the merged join and the chunk size; exact accounting (the threshold, the TLAB size, the diagnostics); the handle registered on the `Heap`'s thread; the lazily created copy threads; `--gc-threads` and `MANYTALK_GC_THREADS` in the session; the reference executor's copy threads; the model check and the determinism test | M to L | the owner's answers; the race |
| WS-R1P.2 | Windows' reservation arm runs the job, at one thread first, then in parallel (F item 4), with `copy_bound`'s count; `Copier` leaves the shipped build; checked on the owner's Windows machine, told a day ahead | M | WS-R1P.1 |
| WS-R1P.3 | The heap rule and the ceiling (E): the rule, hysteresis and giving pages back (cancelled before a round; the decommit's safety argument), requested collections kept out, the reference executor's counts, `--heap-limit` as the ceiling, `--heap-fixed` counted from the top, `--zeroed-semispaces` kept at 2 GiB, `SPACE_STRIDE` and the fallible reservation; the to-space touched ahead (F item 3); the getting-started example and `heap_limit.rs` | M | WS-R1P.1 |
| WS-R1P.4 | The prelude (blocking, bounded, backing off), its cache and overrides, placement, the observer (D); the foreign functions the owner approves (D.8, question 13) in `mt-platform` | M | WS-R1P.1; WS-R1P.2 for Windows' placement |
| WS-R1P.5 | Stale stack slots (F item 1), in `mt-interp` | S | any time |
| WS-P9.1 | The release machine's readings (G.1 to G.3), D.6's reference default among them | M | WS-R1P.1 to WS-R1P.4 |
| WS-P9.2 | The owner's Linux and Windows machines (G.1, D.4's check, D.6's x86 default, B.3's seat order, B.4's wait) | M | WS-P9.1; told a day ahead |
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
  accounting, if the owner agrees; its collection points change once, from today's rule to E.7's,
  and two of rung 10's samples then pass by the run's length (question 14).
- Memory adapts: twice the live words is the floor, the rule grows the heap for allocation-heavy
  code, and memory is given back after a sustained quiet period where the system's function is
  approved; the default ceiling is a quarter of physical memory, `--heap-limit` its override,
  `--heap-fixed` the study's hold.
- A start-up cost once per machine (about 0.25 s on the release machine, 0.6 s on the 128-thread
  machines, derived), a small cache file per user, and parked copy threads in every process whose
  heap passes 32 MiB or that tuned.
- Foreign functions on macOS and Linux for the first time, each the owner's to approve (D.8).
- The concurrent collector stays parked (D93) with ADR-030, ADR-030A and ADR-031's readings; the
  JIT's design round (J0) comes after this build's release.

## Amendments to earlier records (applied by the slices named, each with its date)

- **ADR-001**, its implementation notes of M2 slice 2 ("into one of two spaces `SPACE_STRIDE`
  apart"; the default `max_words`): the stride 2⁴², the session's reservation from the ceiling
  (WS-R1P.3).
- **ADR-007**: the foreign functions the owner approves (D.8) in its list and `mt-platform`'s
  scope beyond Windows (WS-R1P.4); its note of 2026-11-06 on the reservation's lent slice, for the
  decommit (WS-R1P.3).
- **ADR-011** A.2 step 1 (the reservation and `max_words`; "the `--heap-max` flag is not wired
  yet"): as ADR-001's (WS-R1P.3). The handshake's rustdoc (`mt_heap::handshake`, a round's step
  3: "the collector traces every lent root set") gains the copy's seats (WS-R1P.1).
- **ADR-024** B.0 ("nothing of it compiles for macOS"): `mt-platform`'s macOS and Linux modules
  (WS-R1P.4). B.6: the commit bound, the larger reservation, the decommit (WS-R1P.2, WS-R1P.3).
- **ADR-027** B.1 (ii): the views of a parallel copy on the reservation arm (WS-R1P.2); B.2's
  switch kept at 2 GiB (WS-R1P.3).
- **ADR-031**: J.2's `--heap-limit` becomes the ceiling and its hold `--heap-fixed` (WS-R1P.3); B
  row 2 for the reference executor (WS-R1P.1, if question 2 is answered so); an outcome note, "D93:
  parallel copying alone, built as ADR-032", by the integrator at this record's merge.
- **ADR-030A**: status Parked (D93), beside ADR-030's (D84), by the integrator at this record's
  merge.
- **[The engine plan](../engine-plan.md)**, by the integrator at this record's merge: section 6's R
  rows become R0 (done: ADR-030 and ADR-030A parked, ADR-031's evidence, D93's outcome), **R1P**
  (this record's build and its release, L) and "R1 to R4, the concurrent collector: parked by D93,
  reopened if heaps grow well beyond the counted ones or the numbers tighten"; section 5's order
  becomes this build, then J0; section 3's "the reference executor stays the interpreter with
  today's stop-the-world collector" becomes "with the stop-the-world copy, its collection points
  deterministic per seed (ADR-032 C)".
- **`docs/roadmap.md`**, the collector's bullet, by the integrator at this record's merge: "then the
  build, the reference executor keeping today's stop-the-world collector" becomes "then the build
  (ADR-032), the reference executor's collection points kept per seed".
- **`docs/architecture.md`**: the shared heap's *Rounds* paragraph and the parked collector's note
  (WS-R1P.1, WS-R1P.3); `docs/development.md`'s rows for the new options and `manytalk tune`
  (WS-R1P.3, WS-R1P.4); `docs/getting-started.md` beside the runtime options and its `64M`
  example; `README.md`'s status and `CHANGELOG.md` with each slice.

## Open questions (the owner's; defaults apply until decided)

1. **One code in the shipped build, the existing copier the tests' oracle** (A.2): the job for
   every shipped copy, its one-thread setting for the image's save and load; `Copier` compiled for
   tests alone and checked against. *Recommended: yes.* Otherwise `Copier` stays shipped as the
   one-thread path (Cheney's order, both texts shipped); or it goes entirely, and the job is
   checked only against itself.
2. **The reference executor copies with threads** (B.2, C.3 (a)), its collection points kept per
   seed by exact accounting and checked over the seeds main itself repeats. *Recommended: yes.*
   Otherwise (b): one thread there, and `manytalk run`'s default keeps today's pauses.
3. **Copy threads beside the stopped workers** (B): parked, created lazily once a heap passes 32 MiB
   or the prelude runs, at most k − 1, placed by D.3. *Recommended: yes.* Otherwise only the
   stopped workers copy, as the prototype did.
4. **The tune-in prelude** (D.4): it blocks the first start of a machine key (about 0.25 s on the
   release machine, 0.6 s on the 128-thread machines, derived; capped at 0.56 s and 1.01 s), at
   most 40 trials, backs off after a failure, and is overridden by option, environment and
   `manytalk tune`. *Recommended: yes.* Otherwise it runs beside the program with the default in
   force until it ends: no start pays, but its trials and the program disturb each other and every
   real collection must stop it first.
5. **The prelude's acceptance** (D.4's validation, (2)): its choice within 10 % of the best grid
   setting's longest pause per counted sample. *Recommended: that number*, the owner's to set.
6. **Online: observation only** (D.5): a mismatch marks the cache to tune again and is reported,
   nothing changes during the run. *Recommended: yes.* The alternative, the integrator's reading of
   the 22:47 word: a fall back to the stopped workers alone after a mismatch, which can lengthen
   a pause, the risk the owner named.
7. **The rule's numbers** (E.2, E.3): a target of 2.5 % under D92's 5 %; a floor of twice the live
   words; shrinking after four intervals under 1 %, at most halving; giving pages back at 25 % and
   64 MiB. *Recommended: these*, each a judgement the owner may change.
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
    unchanged. *Recommended: yes.* Any power of two from 2⁴⁰ (1 TiB, enough for the owner's
    machines) costs the same.
13. **The foreign functions** (D.8): on macOS `pthread_set_qos_class_self_np`, `sysctlbyname`,
    `host_statistics` and `madvise`; on Linux `sched_setaffinity` and `madvise`; on Windows
    `SetThreadGroupAffinity`, `GetLogicalProcessorInformationEx`, `GetActiveProcessorCount`,
    `GetSystemTimes`, `GlobalMemoryStatusEx`, `QueryInformationJobObject` and `VirtualFree` with
    `MEM_DECOMMIT`; each in `mt-platform` behind a safe wrapper, ADR-007 and ADR-024 B.0 amended.
    *Recommended: all.* Each one refused leaves its row's `std`-only fallback: unplaced copy
    threads, a fixed ceiling, no busy check, or pages kept.
14. **A pass by the run's length** (E.6, G.1): a counted sample with no collection in its loop (the
    1 GiB churn held at 4 GiB in WS-P8.2; the 512 MiB and 1 GiB churn under E.7's counts).
    *Recommended*, as the integrator has already recommended to the owner: it does not count as
    passing the pause number, which is then read from a collection of that heap at the same setting.

## Review findings and their resolution (2026-11-11)

An independent review of f9a6f305 found 1 blocking, 9 major and 17 minor findings. Each was checked
against the sources named in it; none was refused.

| Finding | Resolution | Where |
|---|---|---|
| X1 foreign functions never named | fixed: a list per system, where each lives, its `std`-only fallback; an owner question; ADR-007 and ADR-024 B.0 amended | D.8, question 13, amendments |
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
