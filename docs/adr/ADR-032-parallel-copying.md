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
barrier, no flag") as D93 takes it, with D92's heap rule: a design, reviewed next, then the owner's
answers (the last section), then the slices of H. Nothing here adds a barrier, a level, or a second
collector.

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
| An idle worker's entry (`WorkerSlot::go_idle`) | a mutex taken and `thread::current()` stored at **every** idle entry | a lock and two reference-count updates per idle entry, not measured | the thread's handle stored once, at `attach`: nothing per entry |
| An idle worker's exit (`wake` → `wake_helping`) | the copy joined only while a leader holds the slot | nothing outside a stop | kept |
| The session (`Session::open_with`) | `set_copy_threads(workers)`, once | nothing | B's configuration, once |

So the claim holds for what the interpreter executes, once the idle entry's store moves to
`attach` (an argument from the code; G.3 reads it at two layouts, since a listing proves nothing,
ADR-030A's fact 11). What is not nothing are three indirect effects, each read:

1. **The layout a copy leaves.** The prototype's order is not Cheney's, even at one thread. The
   mutator's own time moved by −4.9 to +1.4 % on rung 10, −0.9 to +1.3 % on rung 11, and −25 to
   −30 % in one cell, the forked churn at 128 MiB (not examined, D75). It can go either way; G.3
   reads it.
2. **Collection counts through today's threshold rule**, which reads the to-space's top (with the
   copy's chunk tails) and, through `busy`, the pause: T1 collected 6 times against main's 16, F at
   15 workers 58 against 41. E replaces both readings.
3. **The method cache emptied after every collection** (WS-P8.1a: 490 to 510 slot loads to refill):
   unchanged, paid per collection, so a rule that collects more or less often moves it (F item 2).

**No second runtime.** The number of copying threads is a value the leader reads when a collection
starts; no interpreter code tests it, and the binary has one interpreter and one copy. The tune-in
prelude (D) sets that value at start-up: the owner's "decide in a prelude", without two runtimes.

**"The existing GC rests for cases where parallel collector can't win."** That case is the copy at
one thread: the same code with no helpers. On the release machine the one-thread run was 1 to 4 %
faster than main's serial copy on rung 10 (58.55 against 59.22 ms, 216.69 against 222.74, 393.74
against 397.86, today's rule) and 2 to 3 % slower on rung 11 (S 3.93 against 3.85 ms, F 5.26 against
5.12). So nothing is kept beside it (A.2), and the owner's doubt ("this might even be contestible")
is answered: there is one collector, and too few cores means its one-thread setting.

**A.2 One code: the one-thread setting replaces the serial copier.** The build keeps the parallel
copy's job as the only copy and removes `crate::gc::Copier`'s body. With no helpers the job runs on
one thread and has no race, so its order is fixed by the heap alone. The image's **save** and the
loader's **relocation** both run it at one thread, so a saved heap and its restored image lay their
objects out alike, as properties' restore test
(`restore_at_a_different_base_is_identical_up_to_relocation`) asserts; the prototype failed that
test under `MANYTALK_GC_THREADS=8` and kept the save serial with `gc_par::SerialCopy`, which the
build keeps under another name. The price is the one-thread run's 2 to 3 % on the image's small
heap (above). The alternative, keeping `Copier` as the one-thread path, keeps Cheney's order and two
texts of the copy to keep in step (question 1).

**A.3 Work, forwarding and termination** (the prototype's, kept unless named).

- *Forwarding.* A thread claims an object by a compare-and-swap of its from-space H0 to a busy mark
  (`BUSY`: the GC mark and FORWARDED with address 0, which no other header carries during a copy),
  copies it into a chunk of its own, then stores the forwarding header with release; a loser waits
  for the header. A key deferred ephemerons wait on is released by the claim's winner alone, the
  index under a lock (ADR-023 D.1).
- *Work.* Each thread keeps scan ranges: whole objects copied and not yet scanned (its frontier, a
  Cheney scan pointer per open chunk) and pieces of 256 slots of a larger pointer object. The
  prototype hands work to idle threads through **one shared pool under one mutex**, read at 15
  threads at most. The owner's machines run 63 and 127 workers by default (ADR-025's table of the
  machines); no reading exists of one lock under that many threads. **The build gives each thread a
  deque of its own, a thief taking the older half**, as the scheduler's workers have (a mutex deque
  per worker with batch stealing, ADR-011 A.2; a judgement, which G.4's readings at 63 and 127
  threads check). The prototype's pool remains the measured reference.
- *Termination.* A phase ends when every thread that joined it is idle and no work is left; only a
  busy thread adds work, so the state cannot be undone. With deques the end is decided on a count of
  idle threads and a check of every deque, and ADR-031 C.2's lesson applies: a count that a hand-in
  and a pop within one look can fool is not enough, so the decision reads a monotone counter of work
  handed out. The job slot's publish, seat-taking and retract (`users` and `seats`, sequentially
  consistent) and the phases' end are model-checked with seeded defects (G.4).
- *The serial steps between phases* run on the leader while the others wait for the next phase
  (A.5).

**A.4 Copy chunks, their tails, and the join.** Each thread fills copy chunks of its own, one open
chunk per attempt label, carved off the to-space's bump pointer by compare-and-swap; a thread's
chunk is the serial copy chunk divided by the thread count (at least 64 words), so the open chunks'
tails at the end come to about one serial chunk. At the end the threads' chunks, sorted, are the
chunk table.

- *The join grows with the heap.* Merging and sorting the chunks (`join`) was the largest serial
  step on rung 10: 0.16 to 0.98 ms at 15 threads, about 33 000 chunks at 1 GiB. Its count grows with
  the live words over the chunk size, so at the 16 GiB a default ceiling allows on the release
  machine (E.8) it would be about 16 times 1 GiB's (an extrapolation, labelled so; not read). The
  build: each thread's chunks are ascending (one monotone bump pointer), so a k-way merge replaces
  the sort; and a thread's chunk grows with the last live heap, `max(serial chunk ÷ threads, live
  words ÷ 16 384)`, capped at the serial chunk (65 536 words), which keeps the table near 33 000
  chunks up to 16 GiB live and leaves at most threads × labels × 512 KiB of tails (derived).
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
- The prototype's test knob `MANYTALK_GC_THREADS` spawned N − 1 threads for each collection; the
  build keeps parked threads (B.4) and makes the variable the documented override (D.4).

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

**B.4 Their life and their cost when idle.** Created once at start-up (the prelude runs on them),
joined at exit; never per collection, since a pool of 15, 63 and 127 threads takes 132, 656 and
1 300 µs until every thread runs on the release machine, 188, 867 and 1 761 µs on the owner's Linux
machine and 372, 1 450 and 2 998 µs on the owner's Windows machine (ADR-025 `spawn`). Between
collections each is parked: no processor time, a small stack (256 KiB, a judgement: the copy is
iterative) and its lane's buffers, kept for reuse. The leader wakes them when it opens the round,
before it waits for the workers to park, so the wake overlaps the stop: a park/unpark round trip
costs 2.96 µs on the release machine, 4.80 on the Linux machine and 0.70 on the Windows machine
(ADR-025 `wake`, two wakes per round trip). Stopped workers without a seat wait as today (256 looks,
then yield); on x86 a spinning SMT sibling shares a core with a copy thread, and whether such a
worker should block instead is to be verified by WS-P9.2 (default: today's wait).

**B.5 What it buys.** The reference executor and few-worker runs copy with k threads; under the
parallel executor nothing changes but the seat order. `manytalk run` runs the reference executor by
default (`--reference (the default)`), so without copy threads every default run would keep today's
pauses: 410.69 to 432.69 ms on the 1 GiB churn (WS-P8.2).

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
  add nor take allocation. `RuntimeDiagnostics collections`' `lastLiveWords` reports the exact live
  words instead of the top. Collection points then depend on the program and the seed alone, at any
  thread count. *Cost*: none at run time (the lanes count their words already); one diagnostic's
  meaning changes. *To be verified by WS-R1P.1*: that no structure keyed by address lets its
  iteration order reach the program or the scheduler. Those seen while reading are lookups only (the
  `IdTable`, the interpreter's `resized` table, the weak tables of reconstructed exceptions); the
  method cache is emptied at every collection. The test: each reference seed of the stage gates' run
  twice, at one and at N copy threads, gives the same sequence of (cause, words carved before it,
  live words, weak referents cleared, ephemerons cleared, Symbols dropped) and the same checkpoint
  traces.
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
  `QOS_CLASS_USER_INTERACTIVE`, which the system schedules on performance cores first; the release
  machine has 12 performance and 4 efficiency cores, and its default 15 workers include the
  efficiency cores (ADR-025 item 6). A 256-slot piece bounds what a slow lane holds at a phase's
  end.
- *Linux.* `sched_setaffinity` per copy thread. Named placements, read from `/sys` as
  `tools/machine.py topology` reads them: `spread` (one thread a core, round-robin over the L3
  slices, SMT siblings last) and `compact` (fill one slice, then the next). The owner's Linux
  machine is one NUMA node. On a machine with several nodes the to-space's pages are first touched
  by whoever copies into them; an interleave policy for the semispaces is a later question, not
  designed here.
- *Windows.* `SetThreadGroupAffinity` per copy thread, so that a copy thread may sit in processor
  group 1, which the default 63 workers barely use: its four slices' links are bandwidth the stopped
  workers cannot reach. The same named placements, over both groups.
- *SMT.* Siblings are taken only when k exceeds the cores placed, since a sibling adds at most 3 to
  12 % on a streaming read (D.1).

**D.4 The tune-in prelude** (the owner's suggestion; the primary mechanism by the owner's 22:47).

- *What it measures.* The real copy (the build's job, its real copy threads and placements) on a
  **scratch heap** of its own: two semispaces apart from the program's heap, filled with a synthetic
  graph built in Rust, a mix of small bushy objects (the image's shape), wide arrays (rung 10's)
  and a long chain (the worst case), of S = max(128 MiB, 2 MiB per logical processor), at most 1/32
  of physical memory. Both semispaces are touched by an untimed copy each way first (so no trial
  pays first-touch faults); then timed copies alternate directions. Per trial: the copy's time per
  live MiB. The trials: k on a ladder (1, 2, 4, 8, 12, 16, 24, 32, 48, 64, 96, 127, up to the
  processors the process may use), each placement of D.3 that differs on the machine, three
  repetitions interleaved (A B C A B C), the one-thread trial once on a quarter of S. The ladder
  stops climbing when two steps in a row gain less than 5 %.
- *Its choice.* The smallest k whose median rate is within 10 % of the best median, with that
  trial's placement; fewer threads disturb less and leave fewer stragglers (both numbers
  judgements). It records the choice, its predicted time per live MiB, and the one-thread rate.
- *Its budget.* At most 0.5 s on the release machine and 1 s on the 128-thread machines (0.5 s plus
  4 ms per logical processor, capped at 1.5 s; a judgement). The estimate behind it (derived,
  unmeasured): the one-thread trial on 32 MiB about 11 ms at 0.33 ms per MB; a copy of 128 MiB at
  eight threads about 6 ms, so three dozen trials about 0.2 s; building the scratch heap and the
  untimed copies the rest. Trials run in order of expected value (the default first, then the
  ladder's middle); a budget spent before a stable choice caches nothing.
- *On a busy machine.* The prelude samples the machine's processor time used by other processes
  for 50 ms before and after its trials (`host_statistics` on macOS, `/proc/stat` on Linux,
  `GetSystemTimes` summed over the processor groups on Windows, as `tools/machine.py cpu` reads it).
  Above 10 % (a judgement; D55's 1 % is a measuring limit, too strict for a start-up), or with the
  chosen trial's repetitions spread by more than 15 %, or the choice less than 1.5 times the
  one-thread rate, it caches nothing, runs with the default (D.6), and tries again at the next
  start. At most one process tunes at a time (an exclusive lock file in the cache's directory); the
  others use the default and do not wait.
- *Its cache, per machine.* A file per key in the user's cache directory (`~/Library/Caches` on
  macOS, `$XDG_CACHE_HOME` on Linux, `%LOCALAPPDATA%` on Windows, under `manytalk/gc-tune/`),
  written atomically (a temporary file renamed). The key: the processor's name, the logical and
  physical cores, the core types (macOS's `hw.perflevelN`), the L3 slices and NUMA nodes, the
  processor groups, the physical memory, the system's name and version, the processors the process
  may use at start (`taskset`, `start /affinity`, a cgroup's quota through `available_parallelism`),
  the ManyTalk version and a collector version the build bumps whenever the copy changes. A changed
  key tunes again; nothing expires by age.
- *Overrides*, in this order: the option, the environment, the cache, the default. `--gc-threads N`
  (`MANYTALK_GC_THREADS`; N = 1 is the serial setting), `--gc-placement NAME` (`spread`, `compact`,
  `none`; `MANYTALK_GC_PLACEMENT`), `--gc-tune off|auto|now` (`MANYTALK_GC_TUNE`; `off` uses the
  default, `auto` the cache or a tune-in, `now` tunes again and rewrites the cache), and `manytalk
  tune`, which runs the prelude alone and prints its table. Runtime options for `run`, `test`,
  `serve` and `verify --fixpoint`, before or after the command, as `--heap-limit` is. The library's
  `HeapConfig::default()` and `cargo test` never tune; the test harnesses that start `manytalk` set
  `MANYTALK_GC_TUNE=off` so that a developer's cache does not reach a test.
- *How its result is validated without risking a real pause.* (1) Inside the prelude: repetitions,
  their spread, and the choice against the one-thread rate, all on the scratch heap. (2) The method,
  once per kind of machine and never on a user's run: WS-P9.1 and WS-P9.2 compare the prelude's
  choice with an exhaustive grid of thread counts and placements on the counted samples, in
  measuring holds; the method is accepted where the choice's longest pause per sample lies within
  10 % of the grid's best (a proposal; the owner sets it, question 5). (3) At run time, observation
  alone (D.5).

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
that caused the mismatch (question 6 offers the owner's allowed fallback as an alternative).

**D.6 The default without a cache** (the prelude off, busy or not yet run): under the parallel
executor the stopped workers, k = the workers, as the prototype measured; where that is fewer than
min(8, the performance cores − 1), and under the reference executor, copy threads up to that
number, placed `spread` where placement exists. On the release machine 8 threads read 6.6 to 7.3
times one thread on rung 10 and 15 workers 8.8 to 10.3 (WS-P8.5); elsewhere it is a judgement.

**D.7 Recommendation.** The prelude, cached per machine, primary; observation alone online; placed
copy threads on Linux and Windows, QoS on macOS. What the recommendation still needs: the x86-64
readings of WS-P9.2, where the copy is expected to meet the bandwidth (D.2), told to the owner a day
ahead.

### E. The heap rule (item 5; D92)

**E.1 Inputs, per collection, none counted on the allocation path.** L: the live words the copy
copied, exactly. t: the copy's top (L and its tails). A: the words mutators carved since the last
collection (the from-space's top at this one's start less the last copy's t). P: the pause. M: the
mutators' wall time from the last collection's end to this one's start (what `busy` reads today
through `last_collection_end`). The cause: `full` (a full space) or `requested`
(`RuntimeDiagnostics collectGarbage`, the test runner's collection, the actor table's, GC stress).

**E.2 The rule.** From full collections the allocation rate r̂ = A ÷ M over the interval since the
last full collection, a requested collection inside it not cutting it; the mean of the last three
intervals. From every collection the pause per live word ĉ = P ÷ L, the median of the last three,
the prelude's prediction standing in until three exist. The target share s* = 2.5 % (half of D92's
5 %, a margin for lag and estimate; a judgement, question 7). The budget that meets it: from
ĉL ÷ (ĉL + B ÷ r̂) = s*, B* = r̂ × ĉL × (1 − s*) ÷ s*. Then B = clamp(B*, floor, ceiling), with the
floor max(L, initial − L) (a threshold of at least twice the live words and at least the initial
threshold: today's space rule) and the ceiling's bound less L (E.8).

**E.3 Shrinking and hysteresis.** A larger budget is taken at once. A smaller one only after four
full intervals in a row read below 1 % in pauses with no growth among them, and then by at most
half per collection, never below the floor. When a shrink lowers the threshold's high-water mark by
at least 25 % and 64 MiB, the pages of both semispaces above the new bound and its tails are given
back after the round's release, by one copy thread and never inside a pause (`madvise` on macOS and
Linux; `VirtualFree` with `MEM_DECOMMIT` on Windows' reservation arm). All four numbers are
judgements (question 7).

**E.4 Requested collections are kept out of the rate.** Their pauses count in D92's time in pauses
and in ĉ; their intervals do not cut r̂; they change B only through L (the floor and the ceiling).
`collectGarbage` in a loop (S's 128 such collections) cannot grow the heap, as today ("A requested
collection never grows it by time").

**E.5 The first collections.** After the load the threshold is today's, max(capacity, 2 × the
image): 25 MiB for the kernel image (ADR-031 G.5). The first full collection gives r̂; ĉ is the
prelude's prediction until three collections exist, which keeps the first collection after a growth
(whose to-space pages are new, F item 3) from inflating it.

**E.6 What it replaces.** (1) The space branch of `threshold_after` (twice the threshold when the
top passes half of it) becomes the floor, reading L instead of the top: the chunk tails can no
longer tip it (WS-P8.5's finding, A.4). (2) `busy` (the threshold doubled when mutators ran less
than eight pauses, up to the initial threshold times the workers) goes: the rule reads the pause
explicitly, so a shorter pause gives a smaller heap at the same share, instead of fewer doublings
by accident (WS-P8.5's second finding: F at 15 workers kept 50 MiB and collected 58 times where
main grew to 100 MiB and 41). (3) The cap `initial × workers` goes; the ceiling bounds. (4) The
trigger is placed as a budget above the copy's top, `threshold := t + B` (C.3).

**What it predicts on the counted samples (derived, labelled so).** B* exceeds the floor (L) only
when r̂ × ĉ × 39 > 1, so for programs allocating more than 1 ÷ (39ĉ) words a second. With ĉ about
2.4 to 2.8 ns per live word at one thread (0.309 to 0.345 ms per MB, ADR-025 S3; S's 3.85 ms for
1.64 million words) and 0.27 to 0.58 ns at 15 threads (rung 10's 38.40 ms for 143.3 million words;
the image's 0.95 ms for 1.64 million), that is above about 9 to 11 million words a second at one
thread and 44 to 95 million at 15. Rung 11's programs allocate 2.7 to 8.5 million words a second
(WS-P8.0d's census), so **the floor governs on rung 11 at every setting**: there the rule changes
only `busy`'s growth. Where B* passes the floor is allocation-heavy code on a small live heap,
which today's rule serves worst: rung 1's loop at the reference executor collects with 12.5 MiB
free after the load (ADR-031 G.5) and spends 26.8 % of elapsed in pauses at 1 024 B × 2 000 000,
70.5 % at 65 536 B × 200 000 and 75.3 % at 1 MiB × 20 000 (`RESULTS.md`, rung 1's grid A; not
counted, D92). Rung 10's own readings come from WS-P9.1.

**E.7 Under the reference executor: counts for time** (C.5). M becomes the interpreter steps run
since the last collection, which the executor adds to a counter at each quantum's end (one addition
per quantum, not per step); P becomes L × κ, κ = 0.11 steps per copied word, a constant of the
build derived from two release-machine readings (about 2.5 ns per word copied at one thread, 0.33 ms
per MB; about 23 ns a plain step, WS-P7.4's samples as the engine plan quotes them). The rule is
then E.2 in those units: collections fall where the program and the seed put them, on any machine
and at any copy-thread count. The constant is one thread's, so a reference heap is somewhat larger
than the parallel executor's for the same program, on the safe side of the share. The alternative is
the floor and the ceiling alone, today's space rule, with no time at all (question 8).

**E.8 The ceiling and `--heap-limit`.**

- *The default ceiling* is a quarter of physical memory (D92), counted as **the heap's memory, both
  semispaces**: a semispace's pages stay touched after a copy on macOS and Linux and stay committed
  on Windows (`Space::reset` keeps them), so a heap holds about twice its highest threshold. The
  threshold's bound is then half the ceiling: 16 GiB on the release machine (128 GB). Physical
  memory is read from `hw.memsize`, `/proc/meminfo` (a cgroup's `memory.max` if lower) and
  `GlobalMemoryStatusEx` (a Job Object's limit if lower). The alternative counts the threshold
  alone, today's unit: a 32 GiB threshold and up to about 64 GiB held on the release machine
  (question 9).
- *`--heap-limit SIZE` becomes the ceiling*, in the same unit, any size the address space allows
  (E.9), above or below the quarter. The rule adapts below it; at it, a request that does not fit
  after a collection is `OutOfMemory` with J.2's two cases unchanged (`ResourceExhausted` under a
  lease, the fatal error in plain code); a limit below the image stays a usage error.
- *The study's fixed hold survives as `--heap-fixed SIZE`*: exactly today's `--heap-limit` (the
  threshold at SIZE from the start and for good, the rule inert, allocation bounded at SIZE, the
  reservation twice SIZE), for the benches' held cells and any run that must be reproducible across
  machines. Both options together are a usage error. The study's records read `--heap-limit X` as
  `--heap-fixed X` (a note in `RESULTS.md`'s commands; `gc_costs` renamed by WS-R1P.3).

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
- *On Linux* a semispace is a zeroed allocation, backed as it is touched; a mapping larger than
  memory and swap may be refused under the default overcommit heuristic (general knowledge,
  labelled), so a `--heap-limit` beyond physical memory is reported as a usage error naming the
  system's refusal (to be verified by WS-R1P.3).
- *On Windows* (ADR-024 B.6, ADR-027 B.1 (ii)) the reservation reserves address space for the larger
  `max_words` and commits nothing; the 16 MiB commit steps ahead of the carves stay, and
  `commit_for_copy`'s bound counts each copying thread's tails per label. The commit charge is what
  the ceiling counts, so the default quarter is a quarter of the commit limit (255.3 GiB on the
  owner's machine). Giving pages back (E.3) adds a decommit to `mt-platform`'s `Reservation`
  (ADR-007's rule for its `unsafe`).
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
   it commits and touches. It costs that background time once per growth and no memory the next
   copy would not take.
4. **The Windows path.** The prototype kept the serial copy on the reservation arm, whose views are
   one thread's, taken again after every carve. *Recommendation: carry it.* On the arm each copying
   thread views the to-space again after each of its carves and after taking each work item: an item
   is published (through a deque, release and acquire) after its objects were carved and written,
   so a view taken after it covers them; the from-space is viewed once per collection, as today.
   Without it Windows' collections stay serial, about 370 to 470 ms for 1 GiB live at ADR-027's
   0.34 to 0.44 ms per MB (derived), and fail D92 on rung 10.

### G. The evidence that will accept the build (item 7)

**G.1 D92's numbers, per counted sample** (rung 10's three heaps and rung 11's eight programs; the
controls not counted; each sample's status recorded before its reading, ADR-031 L.2):

- *The release machine (D39 binds there)*: each sample under the build's default (the prelude's
  choice and the rule); the parallel executor at its default 15 workers and at 1, 4, 8 and 15 copy
  threads; the reference executor with its copy threads; `--gc-threads 1`; and at WS-P8.5's held
  heaps under `--heap-fixed`, so the readings compare. Main's binary in the same rounds as control.
- *The owner's Linux and Windows machines*, told a day ahead: the same samples at the machines'
  default workers (127 and 63) and the prelude's choice, and a grid of copy threads (8, 16, 32, 63,
  127) by placement (`spread`, `compact`, `none`), which is also D.4's check of the prelude.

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
workers; F item 1 apart. Their tolerance is the owner's to set after reading (ADR-031 L.2); layout
alone moves these rows (WS-P7.2; D75).

**G.4 The gate's correctness checks.** `cargo test -p mt-heap` at 1, 4, 8 and 15 copy threads, and
at 63 and 127 on the owner's machines; the image suite under both executors at those counts; GC
stress at 15 threads; the aligned comparison (`MANYTALK_GC_STRESS=10000`): every collection's words
equal to the one-thread setting's; C.3's determinism test over the reference seeds; the restore
test; a bounded model check of the job slot, the seats and the phases' end with seeded defects
(`stateright`, as `family_model`); an oversubscription soak with more copy threads than cores; the
stage gates 6 to 8 at 1 000 seeds on both machines at the release; and an independent review of the
copy and its termination before WS-R1P.1 merges (ADR-031 B row 13's form).

### H. Slices, order and the release (item 8)

| Slice | What | Size | After |
|---|---|---|---|
| WS-R1P.1 | One collector (A, B, C): the job the only copy, the one-thread setting for the save and the load; per-thread deques; the merged join and the chunk size; exact accounting; the thread's handle at `attach`; the parked copy threads; `--gc-threads` and `MANYTALK_GC_THREADS`; the reference executor's copy threads; the model check and the determinism test | M | the owner's answers |
| WS-R1P.2 | Windows' reservation arm copies in parallel (F item 4); checked on the owner's Windows machine, told a day ahead | S to M | WS-R1P.1 |
| WS-R1P.3 | The heap rule and the ceiling (E): the rule, hysteresis and giving pages back, requested collections kept out, the reference executor's counts, `--heap-limit` as the ceiling, `--heap-fixed`, `SPACE_STRIDE` and the reservation; the to-space touched ahead (F item 3) | M | WS-R1P.1 |
| WS-R1P.4 | The prelude, its cache and overrides, placement, the observer (D) | M | WS-R1P.1; WS-R1P.2 for Windows' placement |
| WS-R1P.5 | Stale stack slots (F item 1), in `mt-interp` | S | any time |
| WS-P9.1 | The release machine's readings (G.1 to G.3) | M | WS-R1P.1 to WS-R1P.4 |
| WS-P9.2 | The owner's Linux and Windows machines (G.1, D.4's check, B.3's seat order, B.4's wait) | M | WS-P9.1; told a day ahead |
| WS-H | The release: documents, the gates on both machines (G.4) | S, and the gates | WS-P9.2 |

About L in all, ADR-030's estimate for WS-R1P (M) grown by the rule, the prelude and Windows.
**The release**: 0.4.0, one minor version over 0.3 (a collector's new behaviour, its memory use and
new options), as ADR-030 X.1 proposed for a collector release (question 11).

## Consequences

- One collector and one copy: the serial copy is the one-thread setting, the save and the load use
  it, and no mode or flag reaches the interpreter. The idle entry's store moves to `attach`.
- Collections stay stop-the-world and shorter. On the release machine's counted samples the
  prototype met D92 at 15 workers; at 8 the 1 GiB heap missed 50 ms by 4.5 to 5.7 ms; nothing on
  x86-64 is read yet.
- The reference executor copies with threads and keeps its collection points per seed by exact
  accounting, if the owner agrees; its collection points change once, from today's rule to E.7's.
- Memory adapts: today's space rule is the floor, the rule grows the heap for allocation-heavy code,
  and memory is given back after a sustained quiet period; the default ceiling is a quarter of
  physical memory, `--heap-limit` its override, `--heap-fixed` the study's hold.
- A start-up cost once per machine (at most 0.5 to 1 s), a small cache file per user, and parked
  copy threads in every process that tunes them.
- The concurrent collector stays parked (D93) with ADR-030, ADR-030A and ADR-031's readings; the
  JIT's design round (J0) comes after this build's release.

## Amendments to earlier records (applied by the slices named, each with its date)

- **ADR-001**, its implementation notes of M2 slice 2 ("into one of two spaces `SPACE_STRIDE`
  apart"; the default `max_words`): the stride 2⁴², the session's reservation from the ceiling
  (WS-R1P.3).
- **ADR-011** A.2 step 1 (the reservation and `max_words`; "the `--heap-max` flag is not wired
  yet"): as ADR-001's (WS-R1P.3). The handshake's rustdoc (`mt_heap::handshake`, a round's step
  3: "the collector traces every lent root set") gains the copy's seats (WS-R1P.1).
- **ADR-024** B.6: the commit bound per copying thread, the larger reservation, the decommit
  (WS-R1P.2, WS-R1P.3).
- **ADR-027** B.1 (ii): the views of a parallel copy on the reservation arm (WS-R1P.2).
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
- **`docs/architecture.md`**: the shared heap's *Rounds* paragraph and the parked collector's note
  (WS-R1P.1, WS-R1P.3); `docs/development.md`'s rows for the new options and `manytalk tune`
  (WS-R1P.3, WS-R1P.4); `docs/getting-started.md` beside the runtime options; `README.md`'s status
  and `CHANGELOG.md` with each slice.

## Open questions (the owner's; defaults apply until decided)

1. **One code** (A.2): the parallel copy's job as the only copy, its one-thread setting for the
   image's save and load, `Copier` removed. *Recommended: yes.* Otherwise `Copier` stays as the
   one-thread path: Cheney's order, two texts of the copy.
2. **The reference executor copies with threads** (B.2, C.3 (a)), its collection points kept per
   seed by exact accounting and checked over the gates' reference seeds. *Recommended: yes.*
   Otherwise (b): one thread there, and `manytalk run`'s default keeps today's pauses.
3. **Copy threads beside the stopped workers** (B): parked, created at start-up, at most k − 1,
   placed by D.3. *Recommended: yes.* Otherwise only the stopped workers copy, as the prototype did.
4. **The tune-in prelude** (D.4): at start-up when the machine has no cache entry, within 0.5 to
   1.5 s, skipped on a busy machine, cached per machine key, overridden by option, environment and
   `manytalk tune`. *Recommended: yes, as written.* It changes whether a first start pays the
   prelude.
5. **The prelude's acceptance** (D.4 (2)): its choice within 10 % of the best grid setting's longest
   pause per counted sample. *Recommended: that number*, the owner's to set.
6. **Online: observation only** (D.5): a mismatch marks the cache to tune again and is reported,
   nothing changes during the run. *Recommended: yes.* The alternative allowed by the owner's 22:47
   framing: a fall back to the stopped workers alone (no copy threads) after a mismatch.
7. **The rule's numbers** (E.2, E.3): a target of 2.5 % under D92's 5 %; a floor of twice the live
   words; shrinking after four intervals under 1 %, at most halving; giving pages back at 25 % and
   64 MiB. *Recommended: these*, each a judgement the owner may change.
8. **The reference executor's rule** (E.7): counts for time (steps and copied words at κ = 0.11).
   *Recommended: yes.* Otherwise today's space rule and the ceiling alone there.
9. **The ceiling's unit and `--heap-limit`** (E.8): the heap's memory, both semispaces, so the
   default quarter means a threshold of at most an eighth of physical memory; `--heap-limit` the
   ceiling; today's hold renamed `--heap-fixed`. *Recommended: yes.* Otherwise the threshold's unit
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
