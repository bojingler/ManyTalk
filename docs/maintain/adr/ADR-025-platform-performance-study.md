# ADR-025: The platform performance study — one measurement set on three machines, measuring only

Status: Accepted (2026-11-04) as built, with its amendment "placement" and the departures in its
slices' implementation notes (D60, "The administrator's decisions at the close" at the end);
Proposed 2026-11-02. Written in a design round between M8 and M9 by the administrator's decision
D54, a round that measures and ships nothing. The owner settled the Linux machine's toolchain, the
status of a timing on either machine and the reading of both before it was written ("Decided before
this record"); its two open questions decided by the administrator the same day (D55, "The
administrator's decisions" at the end). It decides the questions the study answers and what counts
as explained, the measurement set, its variants, the protocol on each machine, where the results
live and the slices. Date: 2026-11-02. Spec: §34.4 (each cost measured separately), §27 (the
scheduler; blocking services on their own facility), §29.1 (collection against live heap, roots and
workers); ADR-021 E (the §34.4 baseline and its method), ADR-022 G.2 and J rows 2 and 10 (the
measurement rules, the warm checks, the machine line), ADR-024 B.6, B.8, F and its notes of slices
N1.1 to N2.1 and K11, CONTRIBUTING.md "The release" item 1; roadmap decisions D39 (the checks bind
the release machine), D52 (the platform crate), D53 and D54.

Amended on 2026-11-03 at the administrator's request: "Amendment: placement" at the end designs a
follow-up that measures code, data and stack placement and the cores' clock on the three machines
(Proposed; its open questions 3 to 7 with their defaults).

## Context

**The administrator's question** (2026-11-02 13:17): "Next, I would like to look into the
performance differences between the Windows and the Mac build. For this purpose, I suggest to do a
Linux build on similar hardware first to evaluate processor specific aspects and then turn back to
Windows to evaluate OS specific aspects. What do you think?" The integrator's answer: the same
processor under Linux is the pivot — it shares the Windows build's hardware and x86-64 code
generation and the Mac build's code paths, the runtime's platform code being split
`cfg(unix)`/`cfg(windows)` with no macOS-only arm —, so Mac against Linux shows mostly the
processor's share and Linux against Windows the operating system's; one fixed measurement set run
identically on all three; two cheap Windows-only experiments (the timer resolution raised for the
process; `--workers` 15, 63 and 127 for the processor groups); a measuring round only. 13:27: "There
is a separate Linux machine available for you [...] (sorry, no mount this time). The hardware on
this machine differs only in the amount and type of RAM installed. The Windows machine stays
available at the same time (still accessible via mount and ssh, but the link is currently slower). I
agree to a measuring only round and we'll decide on builds and what learnings to carry over to the
next relase later on." That is D54.

**Decided before this record** (the administrator, 2026-11-02):

1. *The Linux machine's toolchain* (13:33: "Rust has been intalled on [the Linux machine] now. Both
   machines are otherwise idel and at your disposition."). rustup 1.29.2 in the administrator's
   default places; its `stable` is rustc 1.99.1 (58cf8f9c3 2026-10-13), the Mac's, with clippy and
   rustfmt, which `rust-toolchain.toml` selects; crates.io is reachable. Agents never change the
   administrator's rustup (no update, toolchain, component, override or default); every command puts
   `~/.cargo/bin` first on `PATH` and sets `RUSTUP_AUTO_INSTALL=0`, `CARGO_HOME` inside the work
   directory.
2. *A timing's status* (13:33). Both machines are idle but for this round's work, and inside the
   integrator's announced holds a timing on either is a measurement. On the Windows machine this
   replaces, for the round, "a timing taken there is data, never a measurement". The release
   machine's checks alone bind (D39).
3. *Reading and changing* (13:36): "Both machines are bare metal and you may read anything your
   need, but please ask before changing any configurations." The integrator read both at 13:37
   (the table below); every configuration change is the administrator's to approve (C.2, question
   1).
4. *The Linux machine's memory* (13:40): "Memory configuration on Linux is actually 7 x 128GB at
   6400 MT/s".

**The three machines** (the repository's records and the integrator's readings of 13:37):

| | the release machine | the administrator's Linux machine | the administrator's Windows machine |
|---|---|---|---|
| processor | Apple M4 Max (`Mac16,6`): 12 performance and 4 efficiency cores | AMD Ryzen Threadripper PRO 9985WX: 64 cores, 128 logical CPUs (cpu N and N+64 one core's two threads), 8 L3 slices of 32 MB (cpus 8k–8k+7 with 64+8k–64+8k+7), one NUMA node | the same processor; 128 logical processors in two processor groups of 64 |
| memory | 128 GB | 7 × 128 GB registered DDR5 at 6400 MT/s, one module on 7 of the 8 channels: about 0.78 of the Windows machine's peak bandwidth | 8 × 32 GB DDR5 at 7200 MT/s (rated 4800), one module on each of the 8 channels |
| system | macOS 27.2 (26B123); 16 KiB pages | Ubuntu 26.04.1 LTS, kernel 7.0 (`HZ` 1000, `NO_HZ_FULL`, `PREEMPT_DYNAMIC` lazy), bare metal, clocksource tsc; amd-pstate-epp, governor powersave, EPP balance_performance, boost on; transparent huge pages `madvise`; the default mitigations (Enhanced/Automatic IBRS, STIBP always on, SRSO reduced speculation); `perf_event_paranoid` 4; 4 KiB pages | Windows 11 Pro 10.0.26300, German display language; a hypervisor present — virtualization-based security with HVCI running, so the kernel runs as Hyper-V's root partition; Defender's real-time protection on; power plan High performance, core parking off; 4 KiB pages |
| default workers (`available_parallelism` − 1) | 15 | 127 | 63 (one group's 64) |
| toolchain | rustc 1.99.1 | rustc 1.99.1, the administrator's `stable` | rustc 1.99.1, the work directory's override |

**What is known** (ADR-024's notes; every figure there data, not a measurement):
- *The suites* took 42.4 s and 44.5 s on the Windows machine (the reference executor; the parallel
  one at its default 63 workers) against 29.6 s and 30.3 s on the release machine (N2.1): 1.43×
  and 1.47×. The reference runs use the virtual clock and never wait, so the timer cannot be all
  of it.
- *The timer*: `park_timeout` and `Condvar::wait_timeout` take whole milliseconds on Windows and
  wake on its 15.6 ms tick, `thread::sleep` a high-resolution timer; 200 sleeps of 1 ms took
  3154 ms there against 400 and 479 ms on the Mac; decided then: no `timeBeginPeriod` (ADR-024 B.8).
- *The groups*: at 63 workers nearly all work runs in group 0 after about 3 s, the workers sharing
  its 32 cores with their siblings; at 127 both groups run; a fixed workload took 6.48 s on 31
  workers, 3.36 and 3.42 s on 63, 3.16 s on 127 (N2.1).
- *The gate's step 5* on 15 workers read 10.43×, 11.09× and 4.81× there against the release
  machine's recorded 10.07×, 9.20× and 5.73× — each a speed-up over its own machine's inline loop:
  absolute costs were never compared. The gates' wall times compare nothing (63 workers and 47
  test threads against 15 workers); where compilation dominates the Windows machine is the faster,
  `scripts/check.sh` 1 500 s against 1 626 s.
- *Many short processes* cost more there: the tools' tests, which start one process after another,
  took 59 s against 27 s (N1.2). The stage-6 soak cost 4.25 s a seed at 63 workers against 0.86 s
  at 15 (N2.1), at worker counts that do not compare.
- *A second Mac*, an M3 Ultra (ADR-021's notes of slices P1.5 and A11.6): single-threaded loops 10
  to 21 % slower than the release machine's; D38's row bound by the family's serial establishment,
  whose hand-offs a cache line bounced between two threads priced at 65 to 77 ns a round trip
  within a cluster and 240 to 366 ns across clusters.

**Found while reading** (each checked on main 7f80d796):
1. *Windows has a heap path of its own.* On Windows every word access of a semispace goes through
   the reservation's committed prefix (`mt-heap`'s `space.rs`, `Words`: the variant and the prefix's
   length read at each access) — "the cost is data for N2.1's baseline" (ADR-024's notes of N1.1,
   departure 1), never measured. Linux runs the Mac's zeroed allocation, so Linux against Windows
   holds a code difference in the hottest path beside the system's.
2. *One instruction set, not one instruction stream.* Linux and Windows differ in the calling
   convention (System V, Windows x64), the C runtime (glibc, the statically linked MSVC one), the
   allocator under Rust's own allocations, and the standard library's waits (futexes,
   `WaitOnAddress`).
3. *The tick may reach the parallel executor.* An idle parallel worker parks for 2 ms
   (`PARALLEL_IDLE_SLICE`, `Scheduler::idle_parallel`'s `park_timeout`), and a requeue wakes nobody
   unless there is surplus work, so idle workers find work by looking again; on Windows the tick
   stretches each look to about 16 ms. A hypothesis for the parallel suites and the soaks.
4. *The benches read nothing on Linux.* `support/mod.rs` runs `top -l 2` and `sysctl` on every
   system but Windows: on Linux each CPU reading is NaN, so no run is ever marked, `settle`
   returns at once and the header names the machine `x86_64`. `tools/machine.py` already reads
   `/proc/stat` and `/proc/cpuinfo`.
5. *Pages*: 16 KiB on the Mac and 4 KiB on both x86 systems, so first touch and the TLB's reach
   differ fourfold per page.
6. *The Mac's 15 workers* include its 4 efficiency cores; 12 is its count of performance cores.
7. *No record names a run of ManyTalk on Linux*; the Linux version is M10's (ADR-024 G.1). The
   study's Linux build is a measuring build and claims nothing for Linux.
8. *Restricted Level 0's floors were set on the Mac*: 15 µs from an attempt's issue to its
   completion, 5 µs of its own run (`mt-interp`'s `level0.rs`); ADR-024 F.2 named the platform's
   wake costs they assume.

## Decision

### A. The questions, and what counts as explained

**A.1 Six questions**, each asked of a row — a §34.4 category's program, a suite, a primitive — at
a worker count:
- **S1** *Absolute costs*: how long the same work takes on each machine, in µs (the suites in
  seconds), on one worker and on 15.
- **S2** *The split*: how much of each ratio of the Windows machine to the release machine is the
  processor's and how much the system's, with the memory's apart.
- **S3** *The memory*: how the two Threadrippers' memories differ in latency and bandwidth, and
  which rows are memory-bound enough to show it.
- **S4** *The system's parts*: the tick (timed waits, the idle workers' park), the wake (park and
  unpark), thread spawn, process start and image load, commit and first touch, the groups'
  placement, the allocator, the hypervisor's root partition, ManyTalk's Windows arms (Found 1).
- **S5** *The processor's parts*: one core's interpreter throughput, code generation, page size,
  the hand-off within a core, within an L3 slice and across slices, SMT — since the administrator's
  addition D56 a named part: its yield per workload class, and how much of a parallel row's cost
  at a worker count comes from sharing cores.
- **S6** *Scaling*: where each row stops scaling on each machine, and what bounds it there.

**A.2 The decomposition.** For a row and a machine, t is the median of the row's medians over its
sessions and environment sizes, and its spread the range of those medians. With M, L and W the
release, Linux and Windows machines:

```
t_W / t_M  =  t_L / t_M  ×  t_W / t_L
  total        P              O
```

exactly, so the logarithms of the two factors add to the total's. **P** holds the core with its
caches, its code generation and its page size, the Linux machine's memory against the Mac's, and
Linux against macOS;
**O** holds Windows against Linux — the kernel under the hypervisor, the scheduler and the groups,
the timer, the allocator and the C runtime, the calling convention, the power plan against the
governor, ManyTalk's Windows arms — and the third factor, the two Threadrippers' memories. A
factor's spread is the range its two machines' ranges allow; a factor whose range holds 1 is no
difference.

**A.3 Explained.** A factor is split into named parts, each measured as a ratio of its own: a
variant on one machine that removes the part (C.1), or a primitive's measured cost times the row's
count of it where the count is known (collections from `RuntimeDiagnostics collections`, attempts
from its `levelZero`, the round trips a bench issues). **Memory first**, its probes required on
both x86 machines: a row is memory-bound when its cost per unit grows with its working set past an
L3 slice's 32 MB on the machine itself (the collector's live heaps of 10 MB to 1 GB, the chase's
knee); for such a row O's memory part is the probes' ratio at that working set, and only what O
holds beyond it is called the system's. The remainder — the factor over the product of its parts —
is reported with its spread: a factor is explained when its remainder's range holds 1, and a
remainder beyond its spread is an open finding, never forced into a part.

*Options*: (a) the ratios alone (S1) — cheap, and they explain nothing; (b) the decomposition with
named parts and a remainder; (c) a cost model of every row from counted primitives, which needs
counts the runtime does not keep, and profiles there are none (no `perf` for the account, no
Windows profiler without elevation). *Recommended: (b)*, with (c)'s arithmetic where counts exist:
it answers the administrator's two aspects with a stated remainder rather than a story.

### B. The measurement set

**B.1 Reuse first.** The seven §34.4 benches (`crates/mt-conformance/benches`, `docs/maintain/development.md`
has each command) take `--runs N` and `--only` sections and bracket themselves with CPU readings;
the five that drive the kernel image run most sections as doits through `manytalk run`, each doit
timing itself in milliseconds, so process start and image load stay outside; all of them already
print absolute costs beside their ratios:

| bench | measures (ADR-021 E.1's category) | knobs |
|---|---|---|
| `commit_clock` | the TM's commits with and without the tick (conflict recovery), in-process | `--kinds`, `--ids`; 1, 4, 8, 15 workers fixed |
| `tm_costs` | ordinary and transactional accesses, commits, extensions, false sharing (transaction tracking), in-process | 1, 4 and 16 threads fixed |
| `tx_costs` | rollback, conflict detection, failure publication, an internal retry, C.1's dispatch-bound `Plain` loop, G.5's program (ownership checks, transaction tracking, publication) | `--build`, `--base-manytalk`, `--fi-manytalk` |
| `family_costs` | closed children's bookkeeping, G.5's program inside a transaction, the gate's checks cold and warm (speculative bookkeeping, conflict recovery, scheduling) | `--workers`, `--warm`, `--parks-members` |
| `sched_costs` | the futures demo, round trips, context establishment, publication, the tag horizon, strings, subdivisions (scheduling, establishment, publication) | `--workers`, `--build` |
| `gc_costs` | pauses against live heaps of 10 MB to 1 GB, roots and workers; collections against the allocation rate (garbage collection) | `--sizes`, `--workers` |
| `level0_costs` | restricted Level 0 against the flag off: an attempt, a hand-off, the kernels, thrash (speculative bookkeeping, fallback progress) | `--workers`, `--executors`, `--pads`, `--build` |

`tools/baseline_check.py --with-benches` reruns `family_costs --only scaling`, which set A holds.
The sets, the same commands on every machine:

| set | commands | gives |
|---|---|---|
| A, the categories | `sched_costs --only futures,contexts,publication --workers 1,15`; `family_costs --only scaling,members,layers,reads,recovery,parks --workers 1,15 --warm`; `tx_costs --only rollback,detection,failures,retry,plain,g5`; `tm_costs` and `commit_clock` as they are; `gc_costs --only heap,roots,rate,serial --workers 1,15`; `level0_costs --only attempt,handoff,kernels --workers 1,15` | the nine categories and the flag's wake-bound rows in µs, ns and ms; the three checks' operations in ms beside their ratios |
| B, scaling | `family_costs --only scaling`, `sched_costs --only futures,subdivisions`, `gc_costs --only rate` and `level0_costs --only kernels` at `--workers 1,2,4,8,12,15,31,63,127`, each machine up to its own size | S6's curves |
| C, the suites | `manytalk test --coverage` under the reference executor, at `--workers 15` and at the machine's default | wall times, and each test's `duration_ms` summed over the tests that pass on all three |

**B.2 What is missing, as measuring-only additions** (the kit, F.2). One bench, `platform_costs`:
`harness = false`, std only, never run by `scripts/check.sh`, every run bracketed by the support's
`Bracketer`.

| section | measures | reports |
|---|---|---|
| `interp` | through `manytalk run`, under the reference executor and on one worker: a monomorphic send, SmallInteger and Float arithmetic, a small object's and an Array's allocation, a loop allocating garbage until it collects; `tx_costs`' `Plain` loop and `sched_costs --only strings` beside them | ns per operation: one core's interpreter throughput (S1, S5) |
| `wake` | a token handed between two threads by `thread::park`/`unpark`, the parker the workers wait in, and by spinning on one cache line, the hardware's floor (A11.6's probe); the pair on one core's two threads, on two cores of one L3 slice, on two slices, or where the system puts it | µs per round trip, median and 90th percentile; the system's wake as the difference (S4, S5) |
| `timer` | `thread::sleep`, `park_timeout` and `Condvar::wait_timeout` of 1, 2 and 10 ms; N2.1's 200 sleeps of `SystemClock sleepMillis: 1` under each executor | the overshoot's distribution (S4) |
| `spawn` | one thread spawned and joined; a pool of 15, 63 and 127 | µs (S4) |
| `process` | `manytalk --version`, and `manytalk run --eval '0'` with its image's load, from start to exit | ms per start (S4) |
| `commit` | first touch per MB through the heap's own semispace (the zeroed allocation; on Windows the reservation committed 16 MiB at a time) and through the system allocator; a small allocation and its free through the system allocator on one thread and on 15 | µs per MB; ns per allocation (S4) |
| `memory` | required on both x86 machines (the third factor): a dependent-load chase over 16 KiB to 4 GiB (one random cycle); a streaming read and a copy on one thread, on 8 and on one per core | ns per load; GB/s (S3) |
| `smt` | the administrator's addition D56, on both x86 machines (on macOS not applicable: no SMT, no core affinity): (i) `interp`'s monomorphic send loop through `manytalk run` under the reference executor, (ii) a pure integer loop in Rust, (iii) the chase over a working set past an L3 slice, (iv) a streaming read, each (A) alone on a core, its sibling idle, (B) twice on one core's two hardware threads, (C) twice on two cores of one L3 slice, placements from `topology`; the interpreter's loop beside a sibling running (iii), and one running (iv) | per-copy time and total throughput; the SMT yield, throughput (B) / (A), and the per-thread slowdown, time (B) / (A), per workload class; (C) the core-against-core reference (S5) |

Beside it: the benches' readings through `tools/machine.py` on every system but macOS, which
mends Found 4 for every bench; `tools/machine.py topology` — the cores, each core's logical
processors, the L3 slices and the groups, read from `/sys` on Linux and from
`GetLogicalProcessorInformationEx` on Windows, with the CPU list or mask of each named placement,
never assumed from the other system's numbering (on Linux the `wake` pair's CPUs are read back from
`/proc/thread-self/stat`, so a placement is checked); and a driver, `tools/platform_study.py`,
which runs a named set identically on each machine — the lock, a quiet reading before each
command, a fixed order and alternation, every run recorded (D.7).

*Options*: (a) the reused benches alone — no absolute single-core numbers, no primitives, no
memory, so P and O cannot be split; (b) reuse, `platform_costs`, the tools' changes and the
driver; (c) (b) and scratch profiles. *Recommended: (b)*: what is missing is what the decomposition
needs, and a committed driver is what makes three runs one set; (c) has no profiler on either x86
machine.

### C. Variants

**C.1 Each a measuring build or a run option, never shipped**, alternating with the default build
run by run on the machine named, on the rows it can move:

| variant | machine | form | isolates |
|---|---|---|---|
| V1 placements | Linux | `taskset -c` with `topology`'s lists — at 15 workers one thread per core on two L3 slices, both threads of 8 cores on one slice, and spread over all eight slices; at 63 one thread per core, and both threads of 32 cores, as Windows packs its group 0; and (D56) at 8, 16, 32 and 64 workers k workers on k cores, one thread each, against k workers on k/2 cores, both threads, each spread evenly over the L3 slices, for `family_costs --only scaling` and `sched_costs --only futures` | SMT and the slices' crossings; what group 0's packing costs; what sharing cores costs a parallel row at equal worker counts (S5, S6) |
| V2 groups | Windows | `--workers 15`, 63 and 127 where Windows places them; at 15 one thread per core and both threads of 8 cores within one group (`cmd /c start /affinity`), the readings taken outside the pinned process; and (D56) at 8, 16 and 32 workers k workers on k cores against k workers on k/2 cores within group 0, at 64 group 0's 32 cores with both threads, the siblings read from `topology` | the groups against V1's placements; the cores' sharing, which the default 63 workers packed onto group 0 pay (S4, S5) |
| V3 the tick | Windows | the measuring feature `timer-period`: `timeBeginPeriod(1)` for our own process's life (`mt-platform`; Amendments) | the tick in the timed waits, the idle workers' park, the parallel suite (Found 3) |
| V4 the heap's arm | Windows | the measuring feature `zeroed-semispaces`: the Mac's and Linux's semispaces on Windows, for `manytalk` runs only (one process bears their 4 GiB of commit, ADR-024 Context item 7) | the committed prefix at each word access (Found 1) |
| V5 code generation | Linux; the Mac optional | `-C target-cpu=znver5` and `x86-64-v3` against the default `x86-64`; on the Mac `native` against the default `apple-m1` | P's code-generation part (S5) |
| V6 huge pages | Linux | `GLIBC_TUNABLES=glibc.malloc.hugetlb=1`: our process asks for transparent huge pages on its own allocations, which `madvise` grants; no setting changes | the page size's part (Found 5) |

On Windows `RUSTFLAGS` replaces `.cargo/config.toml`'s flags (ADR-024 A.4), so a `target-cpu`
build there would repeat them; V5 stays on Linux, where the processor's share is measured.

**C.2 Optional configuration experiments**, each only with the administrator's approval (question
1), the administrator changing the setting and restoring it, each a session of its own between
default sessions, last in P3.3:
- **O1** *VBS with HVCI off* (a restart). Expected to move the wake, the timers, process start and
  the rows whose loads miss the TLB (the chase past its reach, the collector's large heaps): the
  hypervisor's share is the one part of O that neither a variant nor a primitive separates from
  Windows' own. The in-cache interpreter loops should not move.
- **O2** *A Defender exclusion of the work directory*. Expected to move process start and file
  reads — the `process` rows, the image's load, the tools' tests —, not the in-process loops.
- **O3** *A session-wide 1 ms timer*, beyond our own process, only if V3 shows Windows ignoring our
  own request (Windows 11 honours it for a process the user can see, ADR-024 B.8). Expected to
  move what V3 targets.

A setting that needs a restart cannot alternate run by run: it compares sessions, so only a
difference beyond the session spread counts. The Linux governor, EPP, boost and mitigations stay
as they are.

*Options*: (a) V1 to V6; (b) the integrator's two only (V2, V3); (c) (a) with the optional
experiments by default. *Recommended: (a)*, the optional ones as the administrator decides: each
variant is a run option or a feature of a few lines, runs only the rows it can move and prices a
part A.3 needs — without V1 and V4, O could not tell the groups and ManyTalk's own arm from the
system.

### D. The protocol per machine

- **D.1 The same commit and toolchain.** The study's commit S is the kit's merge on main, carried
  to each machine as a `git bundle` (to the Linux machine by `scp`, to the Windows machine through
  its share), the clone's `HEAD` checked against S. rustc 1.99.1 (58cf8f9c3 2026-10-13) is checked
  before each build and recorded; on Linux it is the administrator's `stable`, and should it move,
  the arm stops and asks. The release profile as shipped; the benches in the bench profile. Each
  machine builds its image from S's corpus, and the three images are compared by SHA-256 (the
  Windows machine's was the Mac's byte for byte).
- **D.2 Builds compared on one machine** (the variants): each from a `git archive` of S in a
  directory of its own, sources and targets at paths of the same length (CONTRIBUTING.md), the
  builds alternating run by run.
- **D.3 Workers named**: every run names `--workers` or the reference executor; each machine's
  default (15, 127, 63) is a row of its own.
- **D.4 Quiet**: the administrator's rule, total CPU below 5 % over two seconds, each system's
  reading through `tools/machine.py cpu` (`top`'s second sample on the Mac, two `/proc/stat` samples
  on Linux, `GetSystemTimes` summed over the groups on Windows). Every run is bracketed; a run read
  at 5 % or more is repeated once and kept marked when both tries read so. On 128 hardware threads
  5 % lets about six busy threads pass, so every reading is also recorded in busy threads, each
  hold opens with ten readings of the machine's idle floor, and question 2 asks whether a run read
  above that floor repeats.
- **D.5 Holds**: the measuring lock of each machine — the Mac's `MT_MEASURING_LOCK`, the Linux
  work directory's `MEASURING` (its rules), the Windows work directory's `MEASURING` (new for the
  round) —, at most 60 minutes, in a window the integrator grants, one hold at a time per machine.
  The two x86 machines may hold at once; the Mac holds only when no agent builds there. A long
  command starts detached as each machine's rules say (Linux `setsid nohup timeout` with a pid
  file; Windows through WMI, as N2.1 found), is followed by its pid, and leaves nothing running.
- **D.6 Repeats and spread**: medians of 5, the scaling rows medians of 3 as ADR-018 G.5 has them;
  every row in two sessions, in different holds; the rows A.3 attributes also at three environment
  sizes (`MT_PAD` 0, 1 280 and 2 560 bytes), which have moved image loops by points before
  (ADR-021 E.2), and a row that moves on identical code is believed only over the sizes.
- **D.7 What a run records**: one line of JSON — the commit, the binary's SHA-256 and size,
  `rustc --version`, the command with its workers, placement, environment size and features, the
  start, the readings and tries, the numbers. Each hold records `machine.py describe --json`, the
  topology and the system's state as read: on Linux the governor, EPP, boost, THP, clocksource,
  kernel and the CPUs' frequencies; on Windows the power plan, VBS and HVCI, Defender's real-time
  state; on the Mac the system's build. Logs leave a machine with every `token=` redacted.
- **D.8 The first Linux run**: the build, `cargo test --workspace --release`, both suites at 15
  workers and the image's hash come first, as data. A failure there is recorded and reported, not
  fixed — the round measures only —; the Linux arm goes on where the failure touches nothing it
  measures, and otherwise stops for the integrator.

*Options* for D.6: (a) one session — no session spread, the one a cross-machine factor needs; (b)
two sessions, the sizes where a part is attributed; (c) two sessions and three sizes for every row,
about three times the holds. *Recommended: (b)*: it gives each factor its spread and spends the
sizes where a part is named.

### E. Where the results live

- **`crates/mt-conformance/benches/RESULTS.md`**, four sections in this order: "The platform study
  (ADR-025): the release machine", "…: the administrator's Linux machine", "…: the administrator's
  Windows machine" and "…: the three machines compared". No heading names the §34.4 baseline, so
  `tools/baseline_check.py` keeps reading the release tree's section. Each section names its
  commit, binaries, toolchain, machine (as `machine.py` describes it, never by a host's name),
  holds and commands, as RESULTS.md's sections do, the run medians and their ranges in tables.
  Data, not checks: D39 binds the release machine alone, and no check changes.
- **ADR-025's implementation notes**, one section per slice; the analysis's section answers S1 to
  S6.
- **The run records** stay outside the repository, in the round's scratch directory on the release
  machine: their paths name the account.

*Options*: (a) RESULTS.md's sections and the notes, as slices P1.5 and A11.6 kept a second
machine's and an experiment's numbers; (b) a results file of the study's own; (c) (a) with the run
records committed. *Recommended: (a)*: the readers of the §34.4 numbers find the platforms' beside
them, the gate's heading rule keeps them apart, and (c) would publish paths that name the account.

### F. The slices

**F.1 The stream is WS-P3**, the performance stream's third series after WS-P1 (M7) and WS-P2
(M8). WS-N builds what ships for a platform; nothing here ships.

**F.2 The slices.**

| slice | where | size | files | after |
|---|---|---|---|---|
| WS-P3.1, the kit | the release machine; a smoke run of each set on both x86 machines, data | M | `benches/platform_costs.rs` (new) and its `[[bench]]` entry; `benches/support/mod.rs` (Found 4); `tools/platform_study.py` (new) and its tests; `tools/machine.py`'s `topology` and its tests (WS-N's file); the feature `timer-period` (`mt-platform`, `manytalk`, the bench) and the feature `zeroed-semispaces` (`mt-heap`'s `space.rs`, WS-A's file), each a separate commit; ADR-007's note (Amendments); the CHANGELOG; rows for `docs/maintain/development.md` to the integrator | this record merged, defaults applying |
| WS-P3.2, Linux | the administrator's Linux machine | M | RESULTS.md's Linux section; its notes | P3.1 merged |
| WS-P3.3, Windows | the administrator's Windows machine | M | RESULTS.md's Windows section; its notes; O1 to O3 last, if approved | P3.1 merged |
| WS-P3.4, the Mac | the release machine | S | RESULTS.md's Mac section; its notes | P3.1 merged |
| WS-P3.5, the analysis | the release machine, documents only | S | RESULTS.md's comparison; the answers in ADR-025; `docs/understand/architecture.md`'s sentence on the sections; the roadmap and the CHANGELOG | P3.2 to P3.4 merged |

`scripts/check.sh` already lints both features: its clippy steps for the Windows targets run
`--all-features`, and macOS compiles neither arm. The default build compiles neither feature, so
the kit changes no runtime code that ships (P3.1 checks the image's hash and the suites' counts).

**F.3 The order.** P3.1 first; then P3.2 and P3.3 side by side, each machine's holds one at a time
in the integrator's windows; P3.4 beside them whenever the Mac is quiet; P3.5 last. About eight
holds on each x86 machine (sets A to C in two sessions, the additions, the variants) and four on
the Mac. P3.2 to P3.4 change no code and only their own sections, which the integrator merges in
any order; a finding that needs code goes to the integrator, not into the slice.

**F.4 What P3.5 hands the administrator**: the decomposition table (A.2, A.3), the answers to S1–S6,
and the levers the numbers name with their measured effect — the timer request, the workers over
both groups and the default worker count, the x86 builds' code-generation level, the heap's Windows
arm, huge pages — for the administrator's decision on builds after the round (D54). It decides none.

### G. What the round does not do

Nothing ships: no default, archive or check changes, and no feature is on by default. No finding
is fixed in the round: it is recorded, reported and left to the integrator. No Linux version is
built (M10's). No configuration changes but those the administrator approves and restores (C.2). No
host name, alias or account appears in anything committed.

## Consequences

- The administrator gets each category's cost on three machines in absolute terms, its ratio split
  into the processor's and the system's share with the memory's apart, each part with its remainder
  and spread, and the levers' measured effects for the decision on builds.
- From the kit's merge on, `tools/baseline_check.py` answers "re-measure" on main, as every change
  to `*.rs` does (ADR-022 G.6); the next release re-measures its baseline anyway, and nothing the
  study measures is a check (D39).
- The benches' brackets hold on Linux from the kit on, and `machine.py` describes any machine's
  topology.
- Two measuring features stay in the tree, compiled into no archive.
- The Windows machine's measuring status is the round's; afterwards its rules stand as they were.

## Alternatives

- *Windows against the Mac alone*: the processor and the system stay unseparated; the
  administrator's proposal is the pivot.
- *WSL 2, or a Linux guest on the Windows machine*: Linux under the hypervisor, not on the bare
  machine; it would measure a guest.
- *Profiles instead of variants*: no `perf` for the account (`perf_event_paranoid` 4), no Windows
  profiler without elevation; a lower setting is a configuration change for a later round.
- *Spreading the workers over the groups* (`SetThreadGroupAffinity`): a foreign function outside
  D52's list; V1's packed placement on the same processor tells what group 0's packing costs.
- *A11.6's idle-wait stats* (`MT_SCHED_STATS`, branch `a11.6-idle-switches`): their CPU numbers are
  macOS calls and the branch is M7's; `wake` measures the primitive instead.
- *The M3 Ultra of slice P1.5 as a fourth machine*: not asked; its section stands.

## Amendments to earlier ADRs (with slice WS-P3.1)

- **ADR-007**, the note on `mt-platform`: `timeBeginPeriod` and `timeEndPeriod` (`winmm`) join the
  crate behind the measuring feature `timer-period` alone, compiled into no shipped build. D52's
  condition for a shipped call — WS-N2.1's probe, which asked for none — stands.

## Open questions (defaults apply until decided)

*Both decided by the administrator on 2026-11-02 (D55, "The administrator's decisions" below).*

1. **The optional configuration experiments** (C.2): O1, VBS with HVCI off for one session; O2, a
   Defender exclusion of the work directory for one session; O3, a session-wide 1 ms timer, only on
   V3's outcome — each changed and restored by the administrator, last in P3.3. *Default and
   recommendation*: none for the round's answers. If the administrator wants one, O1 after P3.3's
   default sessions: the hypervisor's share is the one part of the Windows share nothing else
   separates. O2 only if the `process` rows leave a gap the rest does not explain; O3 only on V3's
   outcome.
2. **The quiet rule on 128 hardware threads** (D.4): (a) 5 % as it stands, which about six busy
   threads pass; (b) 5 % for a hold to begin, and a run read more than 0.8 % — one busy thread of
   128 — above the hold's idle floor repeated as a marked run is; (c) a flat 0.625 %, the Mac's 5 %
   of 16 hardware threads scaled to 128. *Default and recommendation: (b)*: it keeps the
   administrator's definition and holds the two big machines to about the background the Mac's rule
   allows (0.8 of a thread), without failing on Windows' own idle floor.

The choices left to the administrator's taste stand as proposed: the stream letter `WS-P3` and the
sections' headings.

## The administrator's decisions (D55, 2026-11-02)

The administrator answered both questions (15:30): "Please consider either machine (Windows / Linux)
as quite below 1% CPU. I am not sure about the system wide 1 ms timer on windows. We should consider
standard installations. However, we may later still do A/B tests for Hyper-Visor influence and add
specific notes on what can still be optimized on specific platforms. Maybe we'll have first hints
out of this test."

1. **The configuration experiments** (question 1; C.2): none in this round. Both machines are
   measured as standard installations — the Windows machine with its hypervisor,
   virtualization-based security and HVCI, Defender's real-time protection and the system's timer as
   they are. O3, a session-wide timer, is dropped; O1 (VBS and HVCI off) and O2 (a Defender
   exclusion) are left to a later A/B test of the hypervisor's influence, which the administrator
   may still ask for. V3, our own process's timer request, stays: it changes no configuration, and a
   shipped build could make the same request on a standard installation. P3.5 reports what the round
   hints about the hypervisor's share — the wake, the timers, process start — and notes per platform
   what could still be optimized.
2. **The quiet rule on the two x86 machines** (question 2; D.4): quiet means total CPU below 1 %
   (the integrator reads the administrator's "quite" as "quiet"), about 1.3 of 128 hardware threads,
   in place of 5 %, for a hold to begin and for every run; a run read at 1 % or more is repeated
   once and kept marked when both tries read so. The hold's idle floor (ten readings) and every
   reading in busy threads are still recorded. The release machine keeps its 5 %.

## The administrator's addition (D56, 2026-11-02)

The administrator added a test to the round (15:48): "We should also consider some test to
distinguish timings on hyper-threading vs. real cores." The integrator recorded it as D56; slice
WS-P3.1 builds it into the kit:

1. **A section `smt` of `platform_costs`** (B.2's table), on both x86 machines — on macOS it says
   "not applicable": the Mac has no SMT, and macOS pins no thread to a core. Four workloads: (i)
   `interp`'s monomorphic send loop through `manytalk run` under the reference executor, (ii) a
   pure integer loop in Rust, the hardware's reference, (iii) the memory chase over a working set
   past an L3 slice, latency-bound, and (iv) a streaming read, bandwidth-bound; each on three
   placements read from `tools/machine.py topology`, never assumed: (A) one copy alone on a core,
   its sibling idle, (B) two copies on one core's two hardware threads, (C) two copies on two cores
   of one L3 slice, the core-against-core reference. It reports each copy's time and the total
   throughput, the **SMT yield** — throughput (B) / throughput (A) — and the **per-thread
   slowdown** — time (B) / time (A) —, and two mixed pairs on one core: the interpreter's loop
   beside a sibling running (iii), and beside one running (iv). Medians of 5, every run bracketed.
2. **Equal worker counts on real cores against hyper-threads** (C.1's V1 and V2): at k = 8, 16,
   32 and 64 workers, k workers on k cores — one thread each, spread evenly over the L3 slices —
   against k workers on k/2 cores, both threads, for set A's parallel rows and set B's scaling
   rows, `family_costs --only scaling` and `sched_costs --only futures`: on Linux V1's `taskset`
   placements extended, on Windows V2's affinity masks within one group, the siblings read from
   the topology. The 15- and 63-worker placements stay.
3. **S5 gets SMT as a named part**: the yield per workload class, and how much of a parallel row's
   cost at a given worker count comes from sharing cores. On Windows the default 63 workers end up
   packed onto group 0's 32 cores with their siblings (ADR-024's notes of slice N2.1), so the test
   also prices that packing.

## Implementation notes of slice P3.1 (WS-P3, 2026-11-02)

Slice WS-P3.1 built the kit of F.2's row on main fd0bcabd, this record's defaults applying until
the administrator's decisions D55 (15:30) and D56 (15:48), each part in commits of its own: the
benches' readings on Linux (Found 4); `tools/machine.py topology`; the bench `platform_costs`; the
measuring feature `timer-period` with ADR-007's note (Amendments); the measuring feature
`zeroed-semispaces`; the driver `tools/platform_study.py`; D55's quiet limit; D56's placements and
the section `smt`; these notes and the CHANGELOG, main's D55 record merged between them. Nothing
ships: the default build compiles neither feature, the image built from the slice's tree is main's
byte for byte, and the suites' counts are main's (Verification). Every timing below is data, never
a measurement: the slice's runs on the three machines were smoke runs, without holds.

**What landed, by file.**
- `benches/support/mod.rs` (Found 4). Every system but macOS reads the CPU usage and describes the
  machine through `tools/machine.py` (`cpu`, `describe`), Linux's load average from
  `/proc/loadavg`; before the slice every reading on Linux was NaN. Two additions for the driver,
  each inert unless used: `--mark-at P`, read by `Args::parse` for the whole process, lowers the
  level at which a reading marks a run, a section or the start's settling (`mark_at`, never above
  the administrator's 5 %; the header names it when given); and `image::Cli::run` grows a doit's
  environment by the bench's own `MT_PAD` (`inherited_pad`), so the driver's environment size
  reaches the doits of `sched_costs`, `gc_costs` and `platform_costs` (D.6), as it reached
  `tx_costs`' already.
- `tools/machine.py topology [--json] [--placement NAME [--mask]]`. The cores with their logical
  processors, the L3 slices and the processor groups, from `/sys` on Linux
  (`topology/core_cpus_list`, the `cache/index*` of level 3) and from
  `GetLogicalProcessorInformationEx` on Windows (its core, cache and group records parsed from the
  buffer), and the named placements: the `wake` pairs `pair-smt`, `pair-slice` and `pair-cross`,
  and V1's and V2's lists `w15-cores`, `w15-smt`, `w15-spread`, `w63-cores` and `w63-smt`, each
  worker count's processors one more than its workers (the process's other threads), built from
  the cores and slices as read — one thread per core with the slices filled in turn, both threads
  of half as many cores, one thread per core round-robin over the slices —, and D56's `k8-cores`,
  `k8-smt` to `k64-cores`, `k64-smt`, k processors for k workers, k cores or k/2 cores' both
  threads, round-robin over the slices, within group 0 where there are several groups, as
  `taskset -c`'s list and on Windows as the group and mask `start /affinity` takes. macOS pins no
  thread of a user process: no placement there. Read on the two x86 machines (read only), each
  system's own
  numbering: on the administrator's Linux machine 64 cores of two threads (cpu N and N + 64), eight
  L3 slices of 32 MiB (`0-7,64-71` to `56-63,120-127`), one group — `pair-smt` `0,64`,
  `pair-slice` `0-1`, `pair-cross` `0,8`, `w15-smt` `0-7,64-71`, `w63-smt` `0-31,64-95` —; on the
  administrator's Windows machine a core's two threads next to each other, eight L3 slices of 16
  logical processors, two groups of 64 — `pair-smt` `0-1`, `w15-cores` group 0 mask `55555555`,
  `w15-smt` mask `ffff`, `w63-smt` mask `ffffffffffffffff`, `w15-spread` and `w63-cores` spanning
  the groups —, the shapes of the tests' stand-ins of the two machines.
- `benches/platform_costs.rs`, B.2's seven sections, every timed run bracketed by the support's
  `Bracketer` (a warm-up first, then `--runs` runs):
  - `interp`: eight loops through `manytalk run` under the reference executor and on one worker
    (`--executors`), each timing itself and checking its result — the `to:do:` loop storing its
    index (`loop`), `x := i yourself` (a monomorphic send of `Object >> yourself`), `x := x + i`,
    `f := f + 1.5` (a Float is boxed: the sum allocates), `Message basicNew` (two slots), `Array
    new: 16`, `Array new: 1000` over 100 000 iterations (61 collections on every machine, their
    count and pauses from `RuntimeDiagnostics collections`) and `tx_costs`' `PLAIN` verbatim —;
    ns per iteration, and per operation over `loop` on the same executor; `--pads` for D.6's
    sizes;
  - `wake`: the token handed between two threads by `park`/`unpark` and by spinning on one
    `AtomicU32`, 20 000 and 200 000 round trips a run, each timed by the first thread; on Linux
    also on `pair-smt`, `pair-slice` and `pair-cross`, each thread pinned with `taskset -p -c CPU
    TID` on the id it reads from `/proc/thread-self/stat`, whose 39th field it reads before and
    after its loop (the table's last column: every placed pair held its CPUs); median, 90th
    percentile, the span's mean, and the system's wake as park/unpark less spin;
  - `timer`: 200, 100 and 40 waits of 1, 2 and 10 ms of each of `thread::sleep`, `park_timeout`
    and `Condvar::wait_timeout`, the overshoot's quantiles over the runs' waits with the early
    returns, and N2.1's probe under each executor;
  - `spawn`: 2 000 spawn-and-joins a run, and 20 pools a run of 15, 63 and 127 threads
    (`--pools`), each until every thread waits at a barrier and until every one is joined;
  - `process`: 40 starts of `manytalk --version` and 20 of `manytalk run --image … --eval '0'` a
    run, from `Command::output` to the exit;
  - `commit`: a fresh `Heap` with `HeapConfig::default()`'s reservation filled to 256 MiB by
    allocating word objects of 1 024 words (the allocation writes every word), a collection with
    no roots, the other semispace filled, another collection, the first filled again (warm): µs
    per MiB of each, first touch's own cost as their difference, and the heap's creation; a zeroed
    `Vec` of 256 MiB, a byte of every 4 KiB written, then again, every run's buffer kept until the
    row ends (macOS's allocator handed a freed block back resident: first touch read as warm); and
    64-byte boxes allocated and freed on 1 thread and on 15 at once;
  - `memory`: one random cycle through every cache line of buffers of 16 KiB to 4 GiB (Sattolo's
    algorithm; `--max-mib`), 2²⁴ dependent loads a run; a sum of every word of 2 GiB and a
    `copy_from_slice` of 1 GiB into 1 GiB (`--stream-mib`) on 1, 8 and one thread per core
    (`machine.py describe --json`'s cores: 64 on both x86 machines, 16 on the Mac; `--threads`),
    GB/s, the copy counting what it reads and writes;
  - `smt` (D56): a copy's work — 4 million sends (the interpreter's), 2³⁰ steps of four
    multiply–xorshift chains, 2²³ loads of the chase over its own 256 MiB, 64 sums of its own
    512 MiB — run alone on `pair-smt`'s first CPU (A), twice on `pair-smt` (B) and twice on
    `pair-slice` (C), and the interpreter's copy beside a background copy of (iii) or (iv) on
    `pair-smt`. Each run is a child of the bench (`--smt-child`) started inside the placement —
    `taskset -c` on Linux, where every copy is pinned to its own CPU as `wake`'s threads are (the
    interpreter's process by `taskset -c`) and reads it back; `cmd /c start /b /wait /affinity`
    on Windows, (A)'s mask the lowest bit of `pair-smt`'s, the copies where the system puts them
    inside the mask —, so the parent's readings stay outside the pinned process (V2's rule); the
    copies start together, threads at a barrier and the interpreter's two processes at one
    instant of the wall clock after their image loads.
- The measuring feature `timer-period` (V3): `mt_platform::TimerPeriod` (`timeBeginPeriod` at
  `begin`, `timeEndPeriod` at its drop; ADR-007's note), held by `manytalk`'s `main` and by
  `platform_costs`' `main` for their lives on Windows when built with the feature, with a test on
  Windows (`a_timer_period_is_asked_and_ended`). The measuring feature `zeroed-semispaces` (V4):
  `mt-heap`'s zeroed arm compiled on Windows too, the reservation's arm, `commit_for_copy`,
  `copy_bound` and their tests only without it; forwarded by `manytalk` and by `mt-conformance`
  for the bench's `commit` rows.
- `tools/platform_study.py` (its module documentation has the whole protocol): `sets` lists the
  sets on this machine (set B's worker counts up to its size, set C's default worker count),
  `state` reads the system's state, `run SET --out DIR` runs a set as one hold — the lock, the
  toolchain checked, the binaries built and an image from the checkout's corpus (a variant's
  builds from `git archive` of `HEAD` in `--builds DIR/b0`, `b1`, …, one length), the idle floor
  of ten readings, then every command in the set's order, a variant's configurations alternating
  run by run — each command under the configurations it names (`Command.configs`), V1's and
  V2's rows under the placements of their worker counts, D56's at 8, 16, 32 and 64 workers —,
  each command a process tree under `--limit`, its environment grown by `--pad` bytes, one JSON
  line a run in `DIR/runs.jsonl`, every `token=` redacted. **The quiet limit**
  is the named setting `QUIET_LIMITS` — 1 % on Linux and Windows, 5 % on macOS, the administrator's
  decision D55 — (`--quiet-limit P` for one run): a hold begins only when its floor lies under
  it, a command waits up to `--settle` seconds for a reading under it, every bench gets it as
  `--mark-at`, and a suite run read at it or above is repeated once and kept marked when both
  tries read so; every reading is recorded in per cent and in busy threads.

**Departures**, each decided for the kit:
1. *`sched_costs --only strings` stands beside `interp` in the driver's set of the additions*,
   not as a section of `platform_costs`: its rows stay `sched_costs`' own (B.2: "beside them").
2. *`--no-hold`*, a smoke run's mode the record does not name: no lock, the floor recorded but
   not required quiet, no settling and no repeat (the benches get `--tries 1`), the hold's line
   `"measurement": false`.
3. *A variant's benches run with `--runs 1`*, `--runs N` the rounds, so that the configurations
   alternate run by run (D.2) for every bench, not only those with `--build`; each invocation has
   its own warm-up.
4. *V6's default carries a variable as long as the tunable* (`MT_TUNABLES_OFF`), so that only the
   tunable differs between the two configurations (the environment's size, E.2's trap).
5. *No in-process pinning on Windows*: a thread's affinity there needs a foreign function outside
   ADR-007's list (`SetThreadGroupAffinity`); `wake` runs its pair where the system puts it,
   inside the process's affinity, which the driver's `start /affinity` may set (V2).
6. *No configuration experiment in the kit*: D55 measures standard installations, dropped O3 and
   left O1 and O2 to a later A/B test; the kit has a step for none of them.

**Verification.**
- `scripts/check.sh` passed on 81118178 in 19 min 38 s — every gate, `cargo test` 1 202 passed
  and 5 ignored, `Conformance-LevelZero` 47 of 47 under both executors, the tools' tests 390 (3
  skipped), its Windows clippy steps building both measuring features (`--all-features`) — and
  again on the slice's final tree.
- The default build ships nothing new: the image the slice's binary builds is main's byte for
  byte on all three machines (SHA-256 `469685d6…bfe8`, 12 810 920 bytes, the release tree's), and
  the suites' counts are main's on all three: 1 817 tests, 1 726 passed and 91 skipped under the
  reference executor and at 15 workers, and at the x86 machines' defaults, 127 and 63.
  `cargo test --workspace --release`: 1 193 passed, 5 ignored, none failed, on the administrator's
  Linux machine (117 s) and on the release machine (143 s).

**The smoke runs** (data, never measurements; `--no-hold`, `--runs 1`; each x86 machine from a
clone of a bundle of the branch, its toolchain rustc 1.99.1, the administrator's `stable` on Linux
and the work directory's override on Windows). On the administrator's Linux machine D.8's first run
came first — the build (9 s), `cargo test --workspace --release`, the image's hash, both suites at
15 workers — and passed whole, so the Linux arm went on; then each set once:

| set, at 568f67cc | the administrator's Linux machine | the administrator's Windows machine | the release machine |
|---|---:|---:|---:|
| the additions (`platform_costs`, the String rows) | 424 s | 450 s | 610 s |
| C, the suites (reference / 15 / the default) | 162 s (38.2 / 44.7 / 46.7 s) | 165 s (42.6 / 43.4 / 44.8 s) | 89 s |
| A, the categories | 1 531 s | 1 546 s | 1 259 s |
| B, scaling to the machine's size | 3 028 s | 2 986 s | 1 950 s |
| the hold's floor (ten readings) | 0.00 % (0.00–0.01) | 1.58 to 2.06 % (1.24–3.22) | 3.8 to 34.9 % |

Every command of every set exited 0 on every machine. The Mac was busy with other work through
the slice (its readings up to 91 %), so its run is data with most readings marked; its sets ran
on the commits of the moment (6ee3cff3 to 81118178, each hold line names its own), the benches
it ran unchanged between them. On the x86 machines the records of these runs used the quiet rule
the slice had before D55, the floor plus one busy thread (0.78 % on Linux, 2.36 to 2.84 % on
Windows): data either way. Then 81118178, with D55 and D56, ran on both x86 machines: the
additions with `smt` (535 s on Linux; 742 s on Windows, where every bench waited its 60 s settling
twice, finding 1), set C under D55's 1 % (161 s and 164 s, the hold lines naming
`QUIET_LIMITS['Linux']` and `['Windows']`) and V1's and V2's equal-count row of `sched_costs
--only futures` at 8 workers on `k8-cores` and `k8-smt` (180 s under `taskset -c`; 437 s under
`cmd /c start /b /wait /affinity 5000500050005` and `3000300030003`), every command exiting 0; the
display fix of efc92872 ran on Linux in a quick `smt` run. The `smt` section's first numbers
(data, one run, Linux and Windows): the SMT yield, throughput (B) / (A), of the interpreter 1.43×
and 1.12×, of the integer loop 1.45× and 1.44×, of the chase 1.91× and 1.75×, of the streaming read
1.05× and 1.06×; two cores of one slice (C) 1.92× to 2.10× but the streaming read's 1.23× and
1.11×; the interpreter's loop beside a sibling's chase 1.19× and 1.60× slower, beside a streaming
read 1.50× and 2.43×. On the Mac the section says not applicable.

Probes on the administrator's Windows machine (data): the `timer-period` test passed there; 200
sleeps of 1 ms (N2.1's probe) took 3 102 ms under the reference executor and 3 141 ms on one worker
with the default build, 502 and 498 ms with `timer-period`, so Windows grants our own process's
request though `manytalk` runs without a window, over SSH and through WMI; `run --eval '3 + 4'`
peaked at 118 MB of committed memory with the default build and 4 209 MB with
`zeroed-semispaces`, its two semispaces committed at once; `cmd /c start /b /wait /affinity
55555555` and `ffff` started processes whose affinity read back as those masks, in group 1.

**Findings**, none fixed here unless named, each for the integrator:
1. *The Windows machine's idle floor lies above D55's 1 %.* With nothing of the study running
   but the driver, its ten-reading floors read 1.58 to 2.06 % (single readings 1.24 to 3.22 %,
   about 2 to 4 busy threads of 128, `GetSystemTimes` over both groups) in each of the four
   holds' starts, and with nothing else of the slice running, before and after its last run, 0.8
   to 3.0 % (median 2.15 %) and 1.3 to 2.9 % (median 1.85 %); in that run every bench waited its
   60 s settling for a reading under 1 % that never came, and every run was marked. The Linux
   machine reads 0.00 to 0.01 %. Under D55 every hold on Windows would be refused as it stands
   (`not quiet`): the administrator's or the integrator's call — what the background is, which the
   conduct rules leave unread, or a limit for Windows (`--quiet-limit` takes one per run;
   `QUIET_LIMITS` is the setting).
2. *`start /affinity` does not choose the processor group* (V2, D56 on Windows): the probe's
   processes ran in group 1, not group 0. The two groups have the same shape (32 cores, four L3
   slices), so a placement keeps its shape; the driver's records give the mask and say the group
   is the one Windows gave the process, and `topology` names group 0's numbers.
3. *Windows grants `timeBeginPeriod(1)` to a process without a window* (above): V3 can price the
   tick, and O3 was not needed for it (D55 dropped it).
4. *`zeroed-semispaces` commits 4 GiB per process* (above), as designed: a `manytalk` run bears
   it, a `cargo test` with the feature would not; P3.3 builds it for `manytalk` and the bench only.
5. *The driver's environment size does not reach every doit.* `support::image`'s runner and
   `tx_costs`' hand on the bench's `MT_PAD` (D.6), but `family_costs`' own runner sets each doit's
   (0 bytes, `layers` its own sizes) and `level0_costs` names its sizes per section (`--pads` for
   `idle` and `kernels`); a run's record states the size given to the bench. Making those two
   inherit it is a change to WS-P's runners outside this slice.
6. *`level0_costs`' table of brackets names `top -l 2 -n 0 -s 2` on every system*: since Found 4
   the readings on Linux and Windows come from `tools/machine.py`; text only.
7. *Windows' parker answers a round trip in 0.70 µs where Linux's takes 2.9 to 4.8 µs* (`wake`,
   spinning 0.10 and 0.07 to 0.40 µs): P3.3 should read "the system's wake" there knowing that
   the standard library's Windows parker (`WaitOnAddress`) may spin before it sleeps.
8. *The interpreter's SMT pair on Windows yields 1.12× where Linux's yields 1.43×*, while the
   in-process integer pair agrees (1.44× and 1.45×): on Windows the two `manytalk` processes are
   placed only by the mask they inherit from `start /affinity`, never read back, so P3.3 checks
   their placement — the processes' masks, the two logical processors' load while a pair runs —
   before reading the yield.
9. *Two of the slice's own errors, both fixed before any study run used them*: the first V1 ran
   every command under every placement (a35a40a3 gives each command its own), and the driver
   wrote CRLF records on Windows (6ee3cff3).

**What P3.2 to P3.4 need.**
- The study's commit S is the kit's merge on main (D.1); each machine clones a bundle of it and
  runs `python3 tools/platform_study.py run SET --runs 5 --out DIR --lock FILE` per hold, `--only`
  splitting a set: at `--runs 1` set A took about 25 minutes and set B about 50 on both x86
  machines, so at five runs each needs several holds of at most 60 minutes (D.5). `--pad 1280`
  and `--pad 2560` give D.6's sizes (finding 5). `sets` lists every set with its commands and
  placements on the machine at hand; `--dry-run` lists a run's commands.
- V3, V4 and V5 build from `git archive` under `--builds DIR` (`b0` the default's); V5's
  `RUSTFLAGS` stay on Linux (A.4); V1, V2 and V6 use the checkout's build.
- On the administrator's Linux machine a detached run is `setsid nohup timeout … &` on its own
  (after `cd …;`, not `&&`, or the job is the whole list) with its pid in a file, followed by `tail
  --pid`.
- On the administrator's Windows machine a run is Git Bash by its full path, started through WMI
  (`Invoke-CimMethod Win32_Process Create`), followed by `Wait-Process` (its `-Timeout` takes at
  most 32 767 s), scripts calling the interpreter by its own path (`python3 -c 'import sys;
  print(sys.executable)'`); the records leave the machine through the share with every `token=`
  redacted (the driver redacts its own); finding 1 decides whether a hold can begin there.
- On the release machine the lock is `MT_MEASURING_LOCK`, the limit 5 %, and `smt` says not
  applicable.
- P3.5 sums each test's `duration_ms` from set C's results files, kept beside the records
  (`C.*.json`), over the tests that pass on all three machines.

## Implementation notes of slice P3.4 (WS-P3, 2026-11-02 and 2026-11-03)

Slice WS-P3.4 measured this record's set on the release machine at S (main 1d72e355), measuring
only (D54): no code changed. The numbers are in `crates/mt-conformance/benches/RESULTS.md`'s
section "The platform study (ADR-025): the release machine"; the run records — one `runs.jsonl` a
hold, every bench's output and set C's results files beside it — stay in the round's scratch
directory on the release machine (E).

**What ran.** D.1 first, on the slice's worktree at S with a fresh target directory: rustc 1.99.1
(58cf8f9c3 2026-10-13), `manytalk` `0f84688a…` (P3.1's Mac build byte for byte) and the image it
builds from S's corpus, `469685d6…bfe8`, main's, the same at every hold. Then fifteen holds of the
driver under the measuring lock, 6 h 14 min of the lock in all, the longest 56.2 minutes, every
command exiting 0: session 1 (h01 to h06: C; the additions; A in two holds by `--only`; B in two),
the additions at 1 280 bytes (h07), session 2 in the reverse order (h08 to h13), the additions at
2 560 bytes (h14), and V5 (h15: `-C target-cpu=native`, which rustc resolves to `apple-m4`,
against the default `apple-m1`, five rounds, all completed). The holds' floors read 1.71 to
3.02 %, under the release machine's 5 % (D55 left it there).

**Departures**, each recorded in the slice's plan and progress files:
1. *Fifteen holds, not the brief's about ten* (the integrator accepted the plan): A, about an hour
   at medians of 5, and B, about 65 minutes at medians of 3, need two holds a session at
   `--only`'s command granularity — B's `level0_costs` alone took 48.3 and 49.5 minutes, as
   projected from h03's `kernels` before it ran (the integrator's rule: skipped at a projection of
   57 minutes or more) —; C and the additions are holds of their own, and D.6's two further sizes
   two more.
2. *V5 at five rounds, D.2's default*: the plan had three, five projecting to 52 to 61 minutes
   with 30 % of the bracketed runs repeated; the sets' holds repeated 5 to 8 %, five rounds
   projected to 47 minutes, and the integrator approved them. The hold took 56.2 minutes (an
   `interp,memory` invocation 223 to 274 s, not the 180 projected), all five rounds completed.
3. *The sizes as the integrator ruled*: the additions at 1 280 and 2 560 bytes, a hold each; A, B,
   C and V5 at 0 bytes.
4. *The worktree's HEAD detached at S from h08 on*: the slice's draft commit moved its branch, and
   every record names `HEAD`; detached, every hold's record names S, and V5's `git archive HEAD`
   is S's.
5. *A scratch wrapper around each hold*: it waited outside the lock until the lock was free and
   three readings in a row read quiet, so that no hold held the lock while the machine was busy
   (the first waited 53 minutes, `mediaanalysisd` at about 3.4 cores), and would have stopped the
   driver by its pid at 3 590 s of the lock (never needed). V5's two trees were built before the
   first hold by the driver's own `prepare_builds`, so that its hold built nothing.

**Findings**, none acted on (the round measures only):
1. *A timed wait on the quiet Mac overshoots by half the time asked*: 1, 2 and 10 ms of
   `thread::sleep`, `park_timeout` and `Condvar::wait_timeout` end 0.52, 1.02 and 5.02 ms late,
   where P3.1's smoke on the busy machine read a quarter — consistent with macOS's timer
   coalescing. The parallel executor's idle park of 2 ms (`PARALLEL_IDLE_SLICE`) so lasts about
   3 ms here, and N2.1's probe reads 1.995 ms a sleep under the reference executor and 2.998 on one
   worker: for P3.5's S4, beside Windows' 15.6 ms tick.
2. *At 2 560 bytes of environment three rows move on identical code*: C.1's `Plain` loop by 7 and
   10 %, the reference `Float` row by 4 % and the 16 MiB chase by 7 %; every other `interp` row
   stays within 1 %. P's interpreter part should take t over the four holds with its range (A.2),
   as RESULTS.md gives it.
3. *The wake is bimodal on the Mac*: park/unpark 2.2 to 2.3 or 2.9 to 3.6 µs from run to run,
   spinning 0.083 µs; macOS places the pair, and nothing pins it.
4. *`-C target-cpu=native` changes nothing beyond the rounds' spread on the Mac* (V5): the
   interpreter within 1.5 %, the streams 1.5 %, the String rows 2 % (the long non-ASCII ones 0.89
   to 0.98, the ranges overlapping), the TM's single-threaded costs 3 %, the reference suite 0.2 %:
   P's code-generation part on the Mac's side is 1 within the spread.
5. *The per-section benches repeat no marked section*: D.4's single repeat reaches the bracketed
   benches' runs (`level0_costs`, `platform_costs`) and the driver's suite runs, so a marked
   section of `sched_costs`, `family_costs`, `tx_costs`, `tm_costs`, `commit_clock` or `gc_costs`
   stays in its session's numbers. None was marked in both sessions here (RESULTS.md lists them);
   a change of the kit for the integrator to weigh, not needed for this section.
6. *The release machine's background*: `mediaanalysisd` at about 3.4 cores for the first hour and
   `IntelligencePlatform` at about one core near 21:20, which marked every section of B's
   `sched_costs` in h06 (its session 2 read quiet); the floors 1.71 to 3.02 %.
7. *Set C*: the reference suite 28.27 s (28.21 to 28.34) and at 15 workers, the default, 28.47 s
   (28.46 to 28.48), 1 726 of 1 817 tests passing and 91 skipped in all 21 runs.

## Implementation notes of slice P3.3 (WS-P3, 2026-11-02 and 2026-11-03)

Slice WS-P3.3 measured this record's set on the administrator's Windows machine at S (main
1d72e355), measuring only (D54): no code changed. The numbers are in
`crates/mt-conformance/benches/RESULTS.md`'s section "The platform study (ADR-025): the
administrator's Windows machine"; the run records — one `runs.jsonl` a hold, every bench's output
and set C's results files beside it — stay in the round's scratch directory on the release machine
(E), every `token=` redacted on the machine.

**The preparation** (2026-11-02, 17:58 to 18:35, data, no hold). D.1: a `git bundle` of S through
the machine's share, cloned into the work directory, `HEAD` S; rustc 1.99.1 (58cf8f9c3 2026-10-13);
`manytalk.exe` `6a5fdf6a…` and the image it builds from S's corpus, `469685d6…bfe8`, main's, the
same at every hold. V3's and V4's builds made by the driver itself under `--builds` (b0 the default,
b1 the feature, `git archive`s of S at paths of one length, D.2), checked to do what they are for:
200 sleeps of 1 ms in 3 111 ms under V3's default and 507 ms under `timer-period`, `run --eval '3 +
4'` committing 118 MB at its peak under V4's default and 4 209 MB under `zeroed-semispaces`. `sets`
and `--dry-run` of every hold, P3.1's finding 8 probed (finding 2 below), and the plan handed back
at 18:35: no hold could begin while the idle floor read 1.69 to 1.82 % (P3.1's finding 1) and
Process Lasso's ProBalance was on.

**The administrator's decision** (2026-11-02, 18:55): "ProBalance has been switched off and
noteburner has terminated." D55's 1 % stood (no `--quiet-limit`); the integrator ruled V2 at three
rounds, as V1's on the administrator's Linux machine. ProBalance was on during slice P3.1's smoke
runs and this slice's preparation, and off from 18:39:55 for every hold: `prolasso.ini` read
`OocOn=false` before each, and its log names none of the holds' processes (no entry at all in any
hold's window).

**What ran.** Twenty holds back to back from 18:57 to 06:02 on 2026-11-03, 10 h 57 min in all, one
at a time under the work directory's `MEASURING`, each started detached through WMI as one process
tree under its limit and followed by its process id, every command exiting 0: session 1 (H01 to H06:
C; the additions; A in two holds by `--only`; B in two), the variants (H07 V3 and H08 V4, five
rounds; H09 to H12 V2, three rounds), the additions at 1 280 and 2 560 bytes (H13, H14), session 2
in the same order (H15 to H20). The holds' floors read 0.29 to 0.60 % (single readings 0.15 to 1.69
%), all under 1 %; the longest hold under the 60 minutes' rule took 44 minutes, and B's
`level0_costs` 79 minutes in each session under the 90-minute grant. During H20 the link to the
machine was down from about 05:00 to 09:08, the administrator's Linux machine's at the same time
(the cause on the machines' side): the hold, started detached, ran on to its end, and the machine
did not reboot (its boot time, 2026-11-01, lies before the hold's start).

**Departures**, each recorded in the slice's plan and progress files:

1. *D.5's 60 minutes*: H06 and H20, `level0_costs --only kernels` at nine worker counts and `--runs
   3`, one command whose `--workers` list the driver fixes, held under the integrator's grant of
   2026-11-02 18:15 (a single command the driver cannot split, at most 90 minutes): the hold's limit
   5 600 s and `--limit 5400`.
2. *V2 without its `level0_costs` rows* (`V2.level0_costs-15`, `-63`, `-127`), as V1's are left out
   on the administrator's Linux machine: the placements are priced by `family_costs`, `sched_costs`,
   `gc_costs` and `platform_costs`' `wake`, and Level 0 is off by default (the integrator).
3. *V2 at three rounds* (the integrator, 18:57, to match P3.2's V1); V3 and V4 at five.
4. *The variants in one session each* (D.6 asks two of every row): their rows alternate with the
   default run by run inside the hold, which is the comparison they make, as P3.2 and P3.4 ran
   theirs.
5. *The environment sizes* on the additions only (the integrator's ruling): sets A, B, C and the
   variants at 0 bytes.
6. *V2's 63- and 127-worker rows* have the one configuration `free` as the driver builds V2: they
   repeat set B's rows at those counts, one count a process.
7. *A scratch wrapper around each hold*: before it, no lock, no process of the slice and
   `OocOn=false` checked; after it, the records fetched from the share and ProBalance's entries for
   the hold's processes counted in Process Lasso's logs (read only, which the brief allowed).
8. *`tx_costs`' `Plain` row names the build by its absolute path in the account's profile*: the
   section writes it `target\release\manytalk.exe` (the integrator), and every path in the section
   is relative or none.
9. *H20's records came back by `scp` over the machine's SSH access*: after the link's outage the
   share was not mounted on the release machine again; they are the files the hold wrote to the
   share's folder on the machine, every `token=` redacted there.

**Findings**, none acted on (the round measures only):

1. *The toolchain is the account's `stable`*: inside the checkout the repository's
   `rust-toolchain.toml` (`channel = "stable"`) is nearer than the work directory's `rustup override
   set 1.99.1` and wins, so this record's table ("rustc 1.99.1, the work directory's override")
   names the wrong mechanism; the compiler is the same (commit-hash 58cf8f9c35b3…, both toolchains),
   and the driver's check of `rustc 1.99.1` held at every hold.
2. *P3.1's finding 8 is settled: the interpreter's SMT yield here is not a placement's artefact.*
   Under `cmd /c start /b /wait /affinity 3` both `manytalk` processes inherit the child's mask in
   the child's one group (group 0 in 4 of 12 runs, group 1 in 8), every thread's affinity the same,
   and both logical processors of the core read 98.4 to 100 % busy to the first exit; the yield
   stays 1.12× with each process pinned to its own thread of the core (its mask set to one bit as it
   appeared, as `taskset -c` pins each copy on Linux) and is 1.19× with V4's zeroed semispaces. In
   the holds the `smt` section read the interpreter's yield at 1.13 to 1.15× in all four additions
   holds, the integer loop's at 1.38 to 1.51×, the chase's at 1.88 to 1.91×, the streaming read's at
   1.03×: for P3.5's S5.
3. *ProBalance restrained one-worker processes too* while it was on: a probe's single-threaded
   `manytalk.exe`, alone on one logical processor, lowered to below normal for its last second
   (18:12:18), besides the multi-worker runs P3.1's log shows. Off from 18:39:55, it touched no
   hold.
4. *The machine's background still crosses 1 % now and then*: with the floors at 0.29 to 0.60 %, the
   benches repeated 345 of their 5 170 bracketed runs and kept 303 marked (5.9 %), and 47 of 327
   sections of the per-section benches read 1 % or more at their start or end — none in both
   sessions —; as P3.4's finding 5 says, those benches repeat no marked section, and the tables
   carry the marked values.
5. *V3: Windows grants the 1 ms timer, and it moves the timed waits, not the suites the tick was
   suspected of* (Found 3). `park_timeout` and `Condvar::wait_timeout` of 1 ms overshoot by 14.96
   and 14.98 ms under the default and by 35 and 27 µs under `timer-period`; `thread::sleep`, a
   high-resolution timer already, by 0.52 ms under both; N2.1's probe takes 3 150 ms and 493 ms. The
   futures demo at 15 workers does not move (1 ms bodies 99 ms in both), the suite at 15 workers
   neither (42.4 and 42.5 s), and at 63 workers the suite takes 45.5 s under the 1 ms timer against
   42.8 s, about 6 % more where the idle workers' 2 ms parks end on time instead of at the tick (a
   hypothesis for P3.5); the reference suite, which never waits, already takes what the parallel
   ones take (finding 9).
6. *V4: the committed prefix at each word access (Found 1) is a large part of Windows' costs.* With
   the zeroed semispaces of macOS and Linux the reference suite takes 34.6 s against 42.1 s (−18 %),
   the interpreter's loops 9 to 23 % less (the send 245 against 278 ns an iteration, `Array new: 16`
   419 against 542), the garbage loop 2.81 against 5.54 µs an iteration, C.1's `Plain` loop 3.51
   against 4.25 µs, a collection of a 1 GB live heap 337 against 776 ms, and the heap's first touch
   115 against 211 µs per MiB with its warm writes 29 against 126: for P3.5's O, the heap's arm as a
   part of its own.
7. *V2: Windows' own placement of 15 workers costs what one thread per core costs, and packing
   costs.* `free` and `w15-cores` agree within 4 % on every row but one (`family_costs`' 100 µs
   bodies inside a transaction with window 16, 8 % faster on one thread per core); `w15-smt` — both
   threads of eight cores, one slice — takes 1.4 to 1.5× on the futures demo's 100 µs and 1 ms
   bodies, the subdivisions and `gc_costs`' allocating callbacks, while the contended 1 µs body
   inside a transaction with window 16 runs in 245 ms against 510, its hand-offs within one slice.
   D56's equal counts: k workers on k/2 cores' both threads take 1.6 to 1.7× the k cores' time on
   the futures demo's 1 ms bodies (8 workers 303 against 179 ms, 16 155 against 96, 32 83 against
   50) and on `family_costs`' uncontended rows (8 workers 355 against 208 ms at 10 µs), and 64
   workers on group 0's 32 cores' both threads take 1.36× Windows' own placement (45 against 33 ms):
   the price of the packing ADR-024's notes of N2.1 saw at 63 workers, for P3.5's S5 and S6.
8. *The environment's size moves no image loop beyond the sessions' spread here*: against the mean
   of the two 0-byte sessions every `interp` row at 1 280 and 2 560 bytes lies within 2 %, the moves
   going both ways (the reference send −1.8 % and the one-worker loop +1.4 % at 1 280 bytes, the
   reference `Array` +1.3 % and the one-worker `SmallInteger` +1.2 % at 2 560), while the two 0-byte
   sessions themselves differ by up to 1.7 % (RESULTS.md's table of the sizes, hold by hold); C.1's
   `Plain` loop and the `Float` row, which moved at 2 560 bytes on the release machine (P3.4's
   finding 2), stay here, and the String rows within 3 %. Of the memory rows the 16 MiB chase reads
   6 % above its 0-byte mean at 2 560 bytes (12.37 ns a load against 11.32 to 11.77 in the other
   holds), as it did there, and the 1 MiB chase 4.7 % below at 1 280 bytes; the 32 MiB chase, at an
   L3 slice's edge, spreads 39.3 to 45.2 ns over the four holds, its two 0-byte sessions already 5.5
   % apart.
9. *Set C: the executor hardly matters to the suites here*: the reference executor 42.1 s (42.1 to
   42.2 over the sessions), 15 workers 42.4 s, the default 63 workers 42.9 s, 1 726 of 1 817 tests
   passing and 91 skipped in all 30 runs (and in V3's and V4's suite runs).

## Implementation notes of slice P3.2 (WS-P3, 2026-11-02 and 2026-11-03)

Slice WS-P3.2 measured this record's sets on the administrator's Linux machine and wrote its section
of `crates/mt-conformance/benches/RESULTS.md`, "The platform study (ADR-025): the administrator's
Linux machine"; it changed no code (D54). The numbers are in that section; these notes say what ran,
how it departed from the plan, and what was found. Every figure is data, never a check (D39).

**What ran.** D.1 first, without a hold: the clone of S (1d72e355) from a `git bundle`, its `HEAD`
S; rustc 1.99.1 (58cf8f9c3 2026-10-13), the administrator's `stable`, which `rust-toolchain.toml`
selects; `cargo build --release -p manytalk` in 9 s from a fresh `CARGO_HOME` and the benches in 4
s; the image built from S's corpus, 12 810 920 bytes, SHA-256 `469685d6…bfe8`, main's (P3.1's binary
on that machine, `d74747c7…`, byte for byte). Then the slice's plan (calibrated on P3.1's smoke
records) and the integrator's decisions on it (below), and 21 holds back to back from 2026-11-02
18:10 to 2026-11-03 09:59, each one `tools/platform_study.py run` under the work directory's lock
`MEASURING`, started detached (`setsid nohup timeout`) and followed by its pid: session 1 of the
sets (H1 C, H2 the additions, H3 and H4 set A, H5 and H6 set B), the variants (H7 to H9 V1, H10 and
H11 V5, H12 and H13 V6), session 2 of the sets (H14 to H19) and D.6's sizes (H20, H21: the additions
at `MT_PAD` 1 280 and 2 560 bytes). The holds' floors read 0.00 % every time (single readings at
most 0.13 %, about 0.17 of a hardware thread), no command had to wait for a quiet reading and every
one read quiet before and after, every command exited 0, and of the benches' bracketed timed runs
none was repeated or kept marked: D55's 1 % never bound on this machine.

**Departures**, each the integrator's decision of 2026-11-02 on the slice's plan:
1. *Holds of up to 90 minutes for a command the driver cannot split* (D.5 says at most 60; a grant
   for both x86 machines). Set B's `level0_costs` — `kernels` on the reference executor and at 1 to
   127 workers, 180 rows, its worker list part of the one command, so that `--only` cannot split it
   — takes about 74 minutes at medians of 3, half of it (2 214 s) the two-second readings of its
   1 080 bracketed runs; V5's `interp-memory`, one command under three builds alternating run by
   run, about 59 minutes at five rounds. Both ran under `timeout 5600` and `--limit 5400` (H6
   73 minutes, H10 59, H19 73); every other hold under `timeout 3600` stayed within 60.
2. *V1 without its `level0_costs` rows*: the driver's V1 runs `kernels` under each 15- and 63-worker
   placement (36 rows an invocation, about 7 minutes), about 86 and 65 minutes at three rounds, a
   command's placements unsplittable; the placements' effect is priced by the `family_costs`,
   `sched_costs` and `gc_costs` rows and by `platform_costs`' `wake` pairs, and Level 0 is off by
   default.
3. *The variants in one session each*: their configurations alternate run by run inside the hold
   (D.2), and the default configuration's rows are a further reading of the sets' rows.
4. *D.6's environment sizes on the additions alone*: `platform_costs` and the String rows at 1 280
   and 2 560 bytes beside the two sessions at 0 — the interpreter's loops, whose cost is P's core
   part, and against whose spread over the sizes V5's and V6's single-size ratios are read; V5, V6
   and set A at the default size only.

**The link's two drops** (2026-11-03): the machine was unreachable from the release machine from
about 05:10 to 09:08 — the Windows machine's link dropped at the same time, the cause probably on
the machines' side — and again from about 09:21 to 09:26. It did not reboot (up since 2026-11-02
07:53): H19, whose last seven minutes ran in the first drop, and H20, which ran through the second,
went on and ended by themselves, their readings those of their sister holds (H20's but five single
readings of 0.2 to 0.5 %, under the 1 % limit); before H20 the system's state read as at every hold
and its idle floor 0.0 % ten times. Meanwhile the slice retried in the background (a 10 s connection
timeout, 2 s between tries) and changed nothing, as the integrator asked.

**Findings**, none fixed here (the round measures only), each for the integrator:
1. *`--only` cannot take an id that begins with `-`*: `--only -k8,-k16` stops the driver with
   argparse's usage error; `--only costs-k8,costs-k16` selects the same commands.
2. *Two bench outputs need rewriting before a section takes them*: `platform_costs`' `interp` table
   prints a pipe inside a code span unescaped (`[ :i | x := i ]`, which GitHub's Markdown splits
   into an extra cell; the section writes `\|`), and `tx_costs`' `Plain` table prints the build's
   absolute path, which names the account (the section writes the build as "this build
   (`target/release/manytalk`)", the integrator's form, as P3.4's merge did).
3. *The brackets' readings set the long holds' length*: every bracketed run costs its execution and
   a two-second reading (`tools/machine.py cpu`, about 2.05 s), a warm-up of each row first; the
   model reproduced P3.1's smoke runs to a few seconds and this round's holds to about 2 % (B's
   `level0_costs` 4 394 s against 4 417 modelled). Several sections take medians of 3 whatever
   `--runs` says (`family_costs`' `scaling`, `sched_costs`' `futures-demo` and `subdivisions`,
   `gc_costs`' `rate` and `serial`), so set B's `--runs 3` changes only the `kernels` rows.
4. *V5's default build reproduces the checkout's binary*: `manytalk` built in `builds/b0` from a
   `git archive` of S is the checkout's byte for byte (`d74747c7…`), and all three builds' images
   are main's (`469685d6…bfe8`); the bench binaries differ between trees, as they embed their paths.
5. *Data P3.5 will read* (no ratio to another machine here): sharing cores at equal worker counts
   (D56: k workers on k/2 cores' both threads against k cores) costs G.5's program outside a
   transaction 1.12× to 1.81× and 1 ms futures 1.37× to 1.47× at k = 8 to 64, while the members'
   window-0 rows stay within 0.94× to 1.11×; at 15 workers both threads of 8 cores of one slice
   (`w15-smt`) make the round trips faster than any other placement (a future 4.38 µs against 8.18
   free) and the parallel rows slower (G.5's 10 µs bodies 142 ms against 126; `gc_costs`' allocating
   callbacks 272 against 191); the SMT yields are 1.39× to 1.42× for the interpreter, 1.45× for the
   integer loop, 1.91× and 1.92× for the chase and 1.10× to 1.14× for the streaming read;
   `target-cpu` builds run the interpreter's loops at 0.87× to 1.00× of the default's time and the
   suite at 0.94× (`znver5`) and 0.89× (`x86-64-v3`), the memory probes unmoved; glibc's huge pages
   cut first touch to 0.42× (the heap's semispaces) and 0.27× (the system allocator) and the chase
   from 4 MiB up by 7 to 15 % (at 32 MiB by half), the interpreter's loops, the collector's pauses
   and the suite unmoved; the free `wake` pair migrated between CPUs within its runs (`79→6`,
   `17→81`), every placed pair held its CPUs.
6. *A detached hold survives the link*: `setsid nohup timeout` with a pid file (D.5, the machine's
   rules) kept H19 and H20 running through the drops; the check that makes such a hold trustworthy
   afterwards is the boot time against the hold's start (`uptime -s`, `/proc/stat`'s `btime`), its
   end record and its readings.

## Implementation notes of slice P3.5 (WS-P3, 2026-11-03)

Slice WS-P3.5 analysed the round's measurements, all three machines' sections merged on main
41f62eb0, documents only (F.2): no code, no measurement, no hold, no remote machine. Its tables are
`crates/mt-conformance/benches/RESULTS.md`'s section "The platform study (ADR-025): the three
machines compared"; every number there and here is computed from the three sections' t (lo–hi) or,
for set C's sums, from the run records' results files (E), by the slice's scratch scripts, kept
with the round's records outside the repository and reproducible from them. The round decides
nothing (D54, F.4): these notes answer S1 to S6 (A.1), name each of F.4's levers with its measured
effect for the administrator's decision on builds after the round, give the first hints on the
hypervisor's influence the administrator asked for with D55, note what each platform could still
optimize, and collect the round's open findings for the integrator. A factor below is a ratio of
times; P is the Linux machine over the release machine, O the Windows machine over the Linux
machine (A.2).

**The answers (A.1).**

- **S1, absolute costs** (the section's tables of S1). The release machine is the fastest on one
  core and on nearly every row at 15 workers. One core's interpreter loops take the Windows
  machine 1.34 to 2.03 times its time (the garbage loop the most) and the Linux machine 1.39 to
  1.95 times; the categories' programs take Windows 1.17 to 1.93 times the release machine's time,
  less where Windows' wake or its many workers win (the 15-worker round trips 0.94 to 1.41, the
  TM's disjoint commits at 15 workers 0.87, the TM bench's own loop 0.49) and more where its heap
  arm costs (the collector's pauses 2.07 to 2.41, the heap accessor 2.37, the rollback of 10 001
  undo entries 4.58). The suites take 28.3, 36.7 and 42.1 s under the reference executor, 28.5,
  44.4 and 42.4 s at 15 workers and 28.5, 46.6 and 42.9 s at each machine's default (15, 127 and
  63 workers), the Windows machine 1.49 to 1.50 times the release machine on all three — ADR-024's
  notes of N2.1 read 1.43 and 1.47 (data, before D57). At the defaults the x86 machines' many
  workers outrun the release machine's 15 where a row scales: G.5's 10 µs bodies in 41 and 51 ms
  against 99.5.
- **S2, the split** (the columns P and O of the section's tables of S1; the parts in its "The parts
  (A.3)"). The processor's share is the larger on nearly every row: P is 1.3 to 1.9 on the
  image-level rows and O 0.6 to 1.3, so that the suite's 1.49 is P 1.30 × O 1.15 under the reference
  executor (the processor 66 % of the logarithm) and P 1.56 × O 0.96 at 15 workers. P is the
  processor as the Linux machine runs it, its clock as that machine is configured, so how much of P
  belongs to the processor and how much to the system rests on the clock's cause, which the round
  did not separate (open finding 7). O exceeds P where Windows' system or its heap arm costs: the
  collector over live heaps (O 1.60 to 2.56 against P 0.89 to 1.31), the rollback of 10 001 undo
  entries (2.95 against 1.55), the timed waits (the tick, O 15) and process start (5.23); O falls
  below 1 where the Windows machine's clock or Windows' wake wins — one core's loops 0.78 to 0.82,
  the 15-worker round trips 0.62 to 0.71, context establishment 0.35 to 0.91. The memory's part is 1
  on every row (S3).
- **S3, the memory** (the section's table "The memory (S3)" and its test of memory-bound rows). Past
  an L3 slice the Windows machine's memory (eight channels at 7 200 MT/s, each memory as its
  machine's firmware sets it: open finding 7) answers a dependent load in 0.84 to 0.89 of the Linux
  machine's time (seven registered channels at 6 400) and streams 1.37 times its bandwidth on one
  thread, 1.93 and 3.37 times on one thread a core (a read and a copy) — more than the 0.78 of peak
  the channels predict (an open finding) —, while eight threads on Windows share one L3 slice's link
  (70 GB/s against Linux's 165). No row of set A is memory-bound on both x86 machines: the
  collector's cost per MB live grows past 32 MB on the release machine and on Windows, and falls on
  Linux. So O's memory part is 1, and the two memories show in the probes alone. Against the release
  machine, the DRAM latency's 1.19 to 1.23 is the TLB's reach: glibc's huge pages (V6) leave 1.01 to
  1.08 of it.
- **S4, the system's parts** (the section's tables of the primitives and of the parts). The tick:
  V3 explains the timed waits entirely (a 1 ms `park_timeout` lasts 1.03 ms with our own request
  against 15.96), moves neither the futures demo nor the round trips, and slows the suite at 63
  workers by 6 % (the idle workers' 2 ms parks end on time). The wake: Windows' park/unpark round
  trip takes 0.70 µs, 0.15 of Linux's, which the 15-worker round trips and context establishment
  show. Thread spawn costs Windows 1.50 to 1.65 times Linux's time, process start 5.23 times
  (`--version`; with the image's load 1.09 times). Commit and first touch: the system allocator's
  first touch costs Windows 0.50 of Linux's time, the heap's 1.16 and its warm writes 3.25 — the
  arm. The groups' placement (V2): Windows' own placement of 15 workers costs what one thread per
  core costs (0.92 to 1.04), both threads of eight cores 0.48 to 1.55 (hand-offs faster, parallel
  rows slower), and 64 workers packed onto group 0's 32 cores 1.15 to 1.36 times Windows' own
  placement. The allocator: a small allocation costs 4.32 times Linux's on one thread and 3.47 on
  15, the largest unpriced candidate for the suites' remainder. The hypervisor's root partition:
  not separated (the hints below). ManyTalk's Windows arm (V4, Found 1): 1.09 to 1.29 on the
  interpreter's loops, 1.97 on the garbage loop, 2.06 to 2.30 on the collector's pauses, 1.22 on
  the reference suite.
- **S5, the processor's parts** (the section's "One core: the interpreter (S5)" and its parts; the
  x86 sections' `smt` and `wake` tables, and their V1 and V2 tables of D56's equal counts). One
  core's interpreter throughput: the Threadripper as the Linux machine runs it takes 1.39 to 1.95
  times the M4 Max's time, and the same processor model as the Windows machine runs it 0.77 of the
  Linux machine's time (the clock: the chase in L1) — the power plan against the governor, the
  machines' firmware or both, not separated (open finding 7); with the zeroed semispaces the Windows
  build interprets at 1.02 to 1.33 times the release machine's time (`Float` 1.79). Code generation
  (V5): `znver5` names 1.01 to 1.15 of P on the interpreter's loops, the release machine's `native`
  nothing. Page size (V6): nothing on the interpreter, 2.36 to 3.75 of the first touch, 1.14 to 1.18
  of the chase past the TLB's reach. The hand-offs: a spin round trip within a core 0.055 µs, within
  an L3 slice 0.085 and across slices 0.370 on Linux, 0.083 on the release machine; Linux's own
  placement of a pair crosses slices (0.206). SMT, D56's named part: the yield is 1.40 (Linux) and
  1.13 (Windows) for the interpreter, 1.45 and 1.43 for the integer loop, 1.91 and 1.89 for the
  chase, 1.12 and 1.03 for the streaming read; k workers on k/2 cores' both threads take 1.02 to
  1.81 times the time of k cores on Linux (k = 8 to 64) and 1.13 to 1.76 times on Windows (k = 8 to
  32).
- **S6, scaling** (the section's "S6: scaling (set B)"). G.5's program outside a transaction scales
  to each machine's size — 9.86× at the release machine's 15 workers, 33.95× at Linux's 63 and
  36.10× at 127, 24.91× at Windows' 63 and no more at 127 —, Windows and Linux even to 31 workers
  and Windows the slower from 63 on (O 1.16 and 1.27). The 1 ms futures scale to 38 to 40× on both
  x86 machines, bound by the one producer, which bounds the 10 µs futures at 4 workers everywhere
  (2.27 to 2.46×). Inside one transaction with window 16 the rows stop at 8 to 15 workers on every
  machine, the family's serial bookkeeping, where keeping the workers on one L3 slice helps (Linux's
  `w15-smt` 241 against 347 ms). The allocating rows stop at 31 to 63 workers and fall beyond, the
  collector's serial fraction (§29.1) and the tables' write lock. Sharing cores costs both x86
  machines at equal worker counts (D56, S5).

**F.4's levers, with their measured effects** — each the variant's time over the default's on the
rows it ran, the range over those rows and, for a headline row, its spread; for the administrator's
decision on builds after the round (D54), none recommended here:

1. *The timer request* (V3, `timer-period`, `timeBeginPeriod(1)` for our own process, Windows):
   a 1 ms `park_timeout` lasts 1.034 ms (1.012–1.066) against 15.960 (15.801–15.989), 0.065
   (0.063–0.067); `Condvar::wait_timeout` the same; a 10 ms wait 10.26 to 10.49 ms against 15.96
   and 15.99; N2.1's probe 2.465 ms a sleep against 15.750, 0.157 (0.153–0.159); `thread::sleep`
   unmoved (0.999); the futures demo 0.98 to 1.02, the round trips 0.92 to 1.02; the suite at 15
   workers 1.002 (0.991–1.012), at 63 workers 1.063 (1.049–1.080) — slower.
2. *The workers over both groups and the default worker count* (V2, set B, set C, Windows): 127
   workers over both groups against the default 63 change set B's rows by 0.96 to 1.17 (the 1 ms
   futures 0.96 (0.94–0.97), the allocating rows 1.13 and 1.17); 64 workers packed onto group 0's
   32 cores (`k64-smt`) take 1.15 to 1.36 times Windows' own placement on G.5's program outside a
   transaction and the 1 ms futures (1.00 to 1.03 inside a transaction and for the shorter
   futures); at 15 workers one thread per core takes 0.92 to 1.04 of Windows' own placement's
   time; k workers on k/2 cores' both threads 1.13 to 1.76 for k = 8 to 32; the suite at 63
   workers takes 1.01 of its time at 15 (42.9 against 42.4 s). On Linux, 127 against 63: 0.93 to
   1.19, the suite 1.05 of 15 workers'.
3. *The x86 builds' code-generation level* (V5, Linux): `-C target-cpu=znver5` 0.870 to 0.997 on
   the interpreter's loops (C.1's `Plain` 0.929 (0.888–0.950)), the reference suite 0.937 (the
   section's own); `x86-64-v3` 0.886 to 0.984 (`Plain` 0.889 (0.868–0.921)), the suite 0.885;
   the memory probes 0.94 to 1.05, the String rows 0.83 to 1.10, `tm_costs` 0.85 to 1.20 (P3.2's
   section). On the release machine `native` (`apple-m4`) 0.993 to 1.015, the suite 1.002.
4. *The heap's Windows arm* (V4, `zeroed-semispaces`): the interpreter's loops 0.51 to 0.91
   (`loop` 0.914 (0.880–0.923), the garbage loop 0.507 (0.500–0.528)), the reference suite 0.822
   (0.810–0.828), the collector's pauses 0.43 to 0.50 (1 GB on one worker 0.435 (0.430–0.439)),
   its rate 0.81 to 0.83, the heap's first touch 0.55 and its warm writes 0.23; its price, 4 GiB of
   commit per `manytalk` process at once (P3.1's finding 4; ADR-024's Context item 7).
5. *Huge pages* (V6, `GLIBC_TUNABLES=glibc.malloc.hugetlb=1`, Linux): the first touch 0.42 (the
   heap's semispaces) and 0.27 (the system allocator); the chase from 4 MiB on 0.85 to 0.93 (4 GiB
   0.852 (0.848–0.871)), at 32 MiB 0.501 (0.352–0.532); the interpreter's loops 0.94 to 1.05, the
   collector's pauses 0.98 to 1.01, the suite 1.014 (0.961–1.067): no difference.

**First hints on the hypervisor's influence** (D55: no O1 ran — these are hints from O's
remainders and the system's parts, not measurements, and the question remains open).

- *Where it does not show.* In-process computation: the interpreter's loops and the TM bench's own
  loop run on Windows at the clock's 0.77 of Linux's time or faster (open finding 1 below), so the
  root partition costs nothing measurable in user-mode compute; the wake: Windows' park/unpark
  round trip 0.70 µs against Linux's 4.80; the timed waits: the tick, which our own process's
  request (V3) removes to within 35 µs of the time asked; the memory past the TLB's reach: the
  chase over 64 MiB to 4 GiB in 0.84 to 0.89 of Linux's time with 4 KiB pages on both, where a
  costly nested page walk would show first; the system allocator's first touch, 0.50 of Linux's.
- *Where it could hide.* Process start (`manytalk --version` 3.92 ms against 0.75, O 5.23), where
  the hypervisor's code-integrity checks stand beside Defender's real-time scan of a new process;
  thread creation (1.50 to 1.65 times Linux's); and the collector over 1 GB (open finding 5): its
  remainder after the clock and the arm grows with the heap — 1.00 at 10 MB, 1.04 at 100 MB, 1.34
  at 1 GB on one worker —, a pattern a cost per TLB miss under the root partition's nested paging
  would make, though the chase shows none.
- *What would answer it.* An A/B session with VBS and HVCI off (O1, a restart, changed and
  restored by the administrator, as C.2 has it) against the standard installation, on the rows
  above: `process`, `spawn`, `gc_costs --only heap`, the `memory` chase past 64 MiB and set C. C.2's
  expectation stands: the in-cache interpreter loops should not move. O2 (a Defender exclusion of
  the work directory) would take the process start's share apart.

**What can still be optimized, by platform** (from the measured effects above; for the
administrator):

- *Windows.* The heap's arm is the largest measured lever (V4: the reference suite 0.82, the
  collector's pauses 0.43 to 0.50), at 4 GiB of commit per process; the system allocator, 4.32
  times Linux's cost per small allocation, is the largest unpriced candidate for the suites'
  remainder (1.22 after the clock and the arm); the timer request puts the timed waits on time at
  6 % of the suite at 63 workers; one group's 63 workers against both groups' 127 changes the
  scaling rows by 0.96 to 1.17, while packing onto one group's cores costs 1.15 to 1.36; `Float`
  addition costs 1.5 times beyond the parts (open finding 2); a process starts in 5.2 times Linux's
  time, which the tools' tests feel (ADR-024's notes of N1.2: 59 s against 27).
- *Linux* (a measuring build; the Linux version is M10's, Found 7). The code-generation level
  (`x86-64-v3` 0.885 of the suite, `znver5` 0.937); huge pages for first touch and large working
  sets (0.27 to 0.42, the chase 0.85 to 0.93), the interpreter and the suite unmoved; the parallel
  executor's cost in the suite (21 % at 15 workers over the reference executor, where the other
  machines read 1 %: open finding 8); the placement of hand-offs (`w15-smt` makes a 15-worker future
  round trip 4.38 µs against 8.18 where the system puts the workers); and the clock: the same
  processor model runs at 0.77 of the Linux machine's time on the Windows machine — Windows' High
  performance plan against Linux's `powersave` with EPP `balance_performance`, or the two machines'
  firmware (boost and power limits, Precision Boost Overdrive, the memory profile; never read, the
  Windows machine's not at its defaults), or both. What would tell them apart: a read-only reading
  of the cores' frequency under a single-threaded load on both machines, or a session with Linux's
  EPP at `performance` (a configuration change, the administrator's, C.2).
- *The release machine.* A timed wait overshoots by half the time asked (P3.4's finding 1), so the
  parallel executor's 2 ms idle park lasts about 3 ms; `native` changes nothing (V5); the wake is
  bimodal (P3.4's finding 3).

**The round's open findings, collected** (recorded for the integrator, none fixed; the earlier
slices' notes stand as they are, and corrections are made here):

1. *Windows timings taken before D57*: ProBalance was on through slice P3.1's smoke runs on the
   Windows machine — its table "The smoke runs", the `smt` section's first numbers, the probes of
   200 sleeps (3 102 and 3 141 ms; 502 and 498 ms) and of `run --eval '3 + 4'`'s commit —, and
   through slice P3.3's preparation (its probes, P3.1's finding 8's runs); off from 2026-11-02
   18:39:55, before every hold (P3.3's notes). Earlier Windows timings ran before D57 with
   ProBalance's state unrecorded: ADR-024's notes of slice N2.1 (the suites' 42.4 and 44.5 s and
   their `--level0` and fault-injection runs, `scripts/check.sh` 25 min 4 s, the groups' fixed
   workload 6.48 to 3.16 s, B.8's 200 sleeps in 3 154 ms, the release gate's rehearsal and the
   soak's 4.25 s a seed) and ADR-024's "Verification on the administrator's machine" (the 0.2.0
   gate's 5 h 47 min, its steps' seconds, step 5's 10.43×, 11.09× and 4.81×, `scripts/check.sh` 1
   500 s), which this record's Context cites. The holds since read, for the suites, 42.1 and 42.9 s
   (reference, 63 workers) where N2.1 read 42.4 and 44.5 on an earlier commit.
2. *`tx_costs` prints the build's absolute path in its `Plain` table* (P3.4's review; P3.2's
   finding 2, P3.3's departure 8): every section rewrites it, as a bench printing the build's name
   or a relative path would not need — a change of the bench, the integrator's to weigh.
3. *The driver's `--only` cannot take an id beginning with `-`* (P3.2's finding 1, met in P3.1's
   smoke run as `--only -k8`): argparse stops with its usage error; `costs-k8` selects the same.
   Inside a list it is taken (the Linux section's H8 ran `…,V1.gc_costs-63,-k64`).
4. *The per-section benches never repeat a marked section* (P3.4's finding 5, P3.3's finding 4):
   D.4's single repeat reaches the bracketed benches' runs (`level0_costs`, `platform_costs`) and
   the driver's suite runs only; a marked section of `sched_costs`, `family_costs`, `tx_costs`,
   `tm_costs`, `commit_clock` or `gc_costs` stays in its session's numbers (none was marked in both
   sessions on any machine).
5. *This record's toolchain wording* (P3.3's finding 1): the table "The three machines" names the
   Windows machine's toolchain "rustc 1.99.1, the work directory's override"; inside the checkout
   the repository's `rust-toolchain.toml` (`channel = "stable"`) is the nearer and wins over the
   work directory's `rustup override`, so the builds used the account's `stable` — the same
   compiler, 1.99.1 of commit 58cf8f9c3, which the driver checked at every hold. Read: "rustc
   1.99.1, the account's `stable`, which `rust-toolchain.toml` selects".
6. *The analysis's own* (RESULTS.md's "What the parts leave open", eleven remainders beyond their
   spreads): the interpreter on Windows 7 to 15 % faster than its clock once the arm is out; the
   boxed `Float` 1.5 times on Windows; the rows V4 did not run, whose remainders after the clock
   (1.05 to 1.68) are of the arm's size, unpriced; the rollback of 10 001 undo entries (3.81); the
   collector over 1 GB (1.34 and 1.44, growing with the heap); context establishment (Windows' wake,
   uncounted); the suites (1.22 to 1.26: the allocator a candidate); Linux's parallel executor in
   the suite (21 % at 15 workers); hand-offs across L3 slices (the TM's disjoint commits, the 8-way
   kernel with the flag on); Linux's bandwidth on every core below its channels' 0.78; Windows'
   high-resolution sleep (1.52 ms for 1 ms) and its 1 ms timer (2.47 ms a sleep in N2.1's probe).
   Runs of the round's own kinds would price parts these remainders carry: V4 over set A's rows
   and the suites at 15 and 63 workers, V1 over `commit_clock`, and O1.
7. *A.2's premise "one processor" holds for the model, not for the firmware*: the two x86 machines
   are two installations of one processor model whose firmware settings — boost and power limits,
   Precision Boost Overdrive, the memory profile — were never read, and the Windows machine's
   firmware is not at its defaults (its memory at 7 200 MT/s on modules rated 4 800, the Linux
   machine's at 6 400). The clock part (W / L 0.77) and the memory's — the latency's 0.84 to 0.89
   past an L3 slice and the bandwidth beyond the channels' prediction — may belong to the machines'
   firmware as much as to their systems. O holds them by A.2's definition, the Windows machine
   against the Linux machine as each is configured; P carries the Linux machine's clock as
   configured, so the split of P and O between the processor and the system rests on the cause (the
   Linux note above names what would tell the clock's causes apart; RESULTS.md's "What A.2's premise
   leaves open").

**What the three sections leave inconsistent** (recorded; the sections stand, F.2):

1. The Windows section's V2 table of subdivisions at 127 workers (H10) prints the allocating
   callbacks' elapsed time third and unnamed (`elapsed, ms`, 115.0, without its configuration),
   where its 63-worker sibling names it `elapsed, ms: free` after the allocating inline loop: one
   column out of place.
2. The release machine's section heads its wake column "µs per round trip, median (range over
   runs)" and its timer column "median (range of the runs' medians)" — the bench's own words —
   while its cells are t over the four holds with their range, as its "Reading the tables" says;
   the x86 sections head them "µs per round trip" and "median".
3. The release machine's set C takes the suite's own `run.duration_ms` as t (28.27 and 28.47 s),
   the x86 sections the wall time from start to exit; the comparison uses the wall time from the
   records on all three (28.29 and 28.49 s there), the two within 0.3 % on every machine.
4. Conventions differ, none wrong: the release machine's section prints numbers without thousands
   separators and keeps its constant columns, the x86 sections separate thousands and move the
   constant columns to notes; the Linux section names a variant's configuration after "—", the
   Windows section after ":".
5. P3.1's smoke runs read the Windows interpreter's SMT yield 1.12× with ProBalance on; the holds
   read 1.13 to 1.15× (P3.3's finding 2) — consistent, the earlier reading data.

**What the slice changed.** RESULTS.md's comparison section in place of its placeholder; these
notes; `docs/understand/architecture.md`'s sentence on the platform study's sections (F.2); the roadmap's
bullet of the platform study, the analysis done and the round complete; the CHANGELOG's line. No
code, no check and no other section changed; this record stays Proposed, its acceptance the
administrator's.

## Amendment: placement (the administrator's request, 2026-11-03)

Status: Proposed (2026-11-03). Written by the design slice WS-P3.6 after the round's report,
documents only; its open questions are at the end, numbered after this record's two, and their
defaults apply until the administrator decides. A follow-up of the round, measuring only (D54): it
ships nothing and changes no default, archive or check (G), and no system setting but those the
administrator makes and restores (C.2; questions 4 and 7).

**The administrator's request** (2026-11-03): "The report does not say anything about code and data
alignments. Significant variations in past runs/tests were supposedly connected to "differences in
alinment". We still should check that."

**The administrator's answers on the two x86 machines** (2026-11-03, to the integrator's questions
while this amendment was written). At 12:34: "There is an EXPO memory profile active on the Windows'
machine BIOS, but this should not affect CPU clock. As far as I know, there is no Precision Boost
Overdrive active on either machine." At 12:36: "Windows memory is indeed faster as also all memory
banks are occupied which allows the CPU faster prefetchs as well." EXPO explains the Windows
machine's memory at 7 200 MT/s on modules rated 4 800 and may set its memory and fabric clocks, not
the cores'. With all eight channels populated there against seven of eight on the Linux machine
(registered DDR5 at 6 400), it is the administrator's explanation of P3.5's finding that Windows'
streams beat the channels' prediction — 1.37× on one thread, 1.93× and 3.37× on one thread a core,
against the 1.29× of speed times channels —: a balanced eight-channel interleave helps the
prefetchers. That is hardware and firmware, not the systems; it stays in O's memory part (H.9). With
Precision Boost Overdrive ruled out as far as the administrator knows, the core clock's candidates
were the systems' power management, the cores each system picks (preferred cores) and firmware
settings never read.

**The clock, read** (2026-11-03). The integrator's probe, 12:40 to 12:47 — a single-threaded busy
loop of our own after 3 s idle, the loaded core's clock read without elevation. On the
administrator's Linux machine (`amd-pstate` active, prefcore enabled, `scaling_cur_freq` every 100
ms) the default EPP `balance_performance` holds the core at 4.1 to 4.2 GHz for about 2.1 s, then at
5.4 GHz (`amd_pstate_max_freq` 5 476 MHz) — pinned to the best-ranked CPU, pinned elsewhere and
unpinned alike; EPP `performance`, which the administrator set at about 12:43 for the integrator's
holds H22 (the additions) and H23 (set C), to be restored after them, gives 5.4 GHz from the first
sample. On the administrator's Windows machine (High performance) about 5.0 GHz from the first half
second, steady: the raw counters `Win32_PerfRawData_Counters_ProcessorInformation`,
`PercentProcessorPerformance` over its `_Base` times `ProcessorFrequency` (3 200 MHz nominal), over
0.5 s; the instances are named "0,N", N = 0 to 127 (node, processor), not by group, and
`Get-Counter`'s names are localized (German), so the CIM class is the way. On the release machine
the administrator ran `sudo powermetrics --samplers cpu_power -i 100 -n 50` at 12:55 around a
single-threaded busy loop of 3 s after 1 s idle, unpinned (macOS pins no thread): the first 100 ms
sample with the loop read 4 126 MHz, every later one 4 512 MHz, the P-core's top frequency, macOS
moving the thread among the six cores of one P cluster about every 100 ms while the other cluster
stayed powered down; the clock fell within about 0.2 s of the loop's end.

| machine | setting | a loaded thread's clock |
|---|---|---|
| the release machine | — | 4.51 GHz within 0.2 s |
| the administrator's Windows machine | High performance | about 5.0 GHz at once |
| the administrator's Linux machine | EPP `balance_performance` (the default) | 4.15 GHz for about 2.1 s, then 5.42 GHz |
| the administrator's Linux machine | EPP `performance` | 5.42 GHz at once |

**The interpreter's code against the caches.** The administrator asked at 13:01: "What is roughly
the memory footprint of the interpreter core code on every machine and in relation to the respective
processor L1 caches?" The integrator's static sizes, from a release build of main on the release
machine and a cross-build of `mt-interp` for `x86_64-pc-windows-msvc` (objects, `objdump -d`;
nothing ran on the x86 machines, and the Linux build's code differs from the Windows target's in its
calling convention):

| | the release machine (M4 Max, a P-core) | both x86 machines (Zen 5) |
|---|---|---|
| L1i, L1d, L2 (L3); the line | 192 KiB, 128 KiB, 16 MiB a cluster; 128 B | 32 KiB 8-way, 48 KiB 12-way and 1 MiB 16-way a core, each shared by the core's two threads (L3: 32 MiB 16-way, shared by 8 cores); 64 B throughout — read from the Linux machine's `/sys` at 13:23, where a core's threads are CPUs N and N + 64 and a slice's CPUs 0–7 and 64–71 |
| `mt_interp::exec::step::<Plain>`, the per-bytecode dispatch (`exec` inlined) | 5 308 B, 1 327 instructions | 10 707 B, 2 423 instructions |
| `Instruction::decode` | 692 B, out of line | inlined into `step` |
| `send_at::<Plain>`; `activate_method`; `special_fast_path` | 1 344 B; 664 B; 632 B | 1 595 B; 561 B; 669 B |
| the barrier's `read_slot`, `write_slot`, `read_binding::<Plain>`, a copy each | about 0.55 to 0.65 KiB | about 0.7 KiB |
| a simple loop's hot code (dispatch, decode, barrier, the send path) | 10 to 12 KiB, about 6 % of L1i | 15 to 18 KiB, about half of L1i |
| the code within two calls of `step::<Plain>` | about 67 KiB, 35 % of L1i | an estimated 2 to 3 times L1i |
| the method cache's entries (1 024 of about 48 B) | about 48 KiB | about 48 KiB, as large as L1d |

So code placement may act differently in kind: on Zen 5 through capacity and fetch-window crossings
in a first-level cache the core's two threads share, on the M4, where M6.0, WS-T4.2 and A11.1 found
their moves, through branch prediction and fetch alignment in a cache a tenth full. The two targets
inline differently (`decode` on x86 alone), so the machines run different code: a placement range is
read per machine, never shared (H.1). A loop touches few of the cache's entries, but their real
addresses meet the hot heap words and the stack in the same sets (H.4). No counter opens for us on
either x86 machine as configured: `perf` is installed on the Linux machine (7.0.14), but
`kernel.perf_event_paranoid` is 4, Ubuntu's default, so `perf stat … -- true` fails for the account
with the advice to adjust it (read at 13:23) — "no `perf` for the account" holds as configured —,
and Windows has no profiler without elevation. So the dynamic hot set stays unmeasured, static sizes
and the layout controls below being what the follow-up has, unless the administrator lowers the
setting for the Linux machine's holds (question 7).

### The method finding: an idle bracket before a timed run lets the clock fall

Every timed run of the benches that bracket each run, and every section's first runs in the others,
follow a reading of two idle seconds (D.4; the benches' `Bracketer`), during which the core idles
too, and a slow ramp then costs the run. On the Linux machine a run shorter than about two seconds —
seven of the eight `interp` rows (`Plain` takes 4.3 s), the String rows, the memory probes' runs,
many of set A's doits — so ran mostly at about 4.15 GHz, a longer run in part. Three consequences,
none corrected in the sections or the earlier notes (E; H.8 re-reads them):
- P3.5's clock part, W / L 0.77 (the chase in L1), is largely the ramp: 4.15 GHz against Windows'
  5.0 is 0.83, the remaining 7 % or so to be read from H22;
- P, the Linux machine over the release machine, is inflated by up to 1.3× (5.42 / 4.15) on the
  short rows, and O deflated by as much, their product unchanged (A.2);
- P3.5's open finding 8 — the Linux machine's suite at 15 workers 21 % over its reference executor,
  the other machines' 1 % — gains a candidate: a worker's core that parks for 2 ms at a time may
  never leave the ramp, where the reference executor's one thread reaches 5.4 GHz after two
  seconds; H23 reads it.

The Windows machine does not ramp. The release machine reaches its full clock within 0.1 to 0.2 s,
so the brackets cost its timed runs at most about a tenth of a second below it — 1 to 2 % on a run
of 0.5 s, less on longer ones —: its rows are essentially at full clock, and D39's checks, taken
with the same brackets, are not affected beyond that.

### What the record says about placement

- *Code.* ADR-020's notes of M6.0: an empty transaction 978–990 ns on the base against 1 023–1 038
  ns on the slice, and with every function of both builds aligned to 64 bytes (`-C
  llvm-args=-align-all-functions=6`) 1 038–1 048 against 1 028–1 035 ns, "so the difference is code
  placement". ADR-020's notes of WS-T4.2, measured after the merge of WS-E7.1 (main 4257d20): G.5's
  inline loop, which the slice's code never reaches, 1 066 → 1 092 ms, and 1 079 → 1 077.5 ms with
  both builds so aligned. ADR-021's notes of M7.0: the `Plain` loop +0.2 to +2.0 % over three
  passes, the third at 64-byte alignment, "within noise"; of A11.1: `family_costs`' inline loop
  +6.6 %, the binary's by a cross run, and "the baseline's numbers should be taken with function
  alignment or one codegen unit pinned, or each slice will move them by its size alone"; of P1.2
  (E.4 c): `#[inline]` recovered round 1's in-attempt cost, out-of-line calls "whose placement
  WS-A10.2's larger crates moved; inlined, nothing is left to move", and writing out
  `codegen-units = 16`, the default's own value, laid 0.1 % of `__text` out anew. RESULTS.md's
  threats: M8.0's binary runs G.5's inline loop 2 to 7 % faster than the release tree's (P2.1), the
  0.2 candidate's up to 5.5 % slower than M8.0's (P2.3) — "a ratio over an inline loop moves with
  the binary's layout".
- *Data.* ADR-021's notes of M7.0: `tx_costs`' `plain` 5–6 % apart between two images, located by
  three cross runs in the image's object placement — the method cache indexes by the selector's
  address; of P1.1: "the `Plain` loop's 9 % is the image's object placement (the same binary 8.4 %
  faster over C8.0's corpus)"; RESULTS.md's threat of P1.4: the release tree's boot places what
  follows the web assets 21 152 bytes further on, "the kind of placement that moves an image-level
  loop by a point or so".
- *Stack.* RESULTS.md's threat of WS-F4.2 (E.2's trap): `tx_costs`' in-attempt read loop took 498
  to 1 043 ms over 64 environments of 0 to 4 032 bytes. This record's D.6: on the release machine
  three rows moved 4 to 10 % at 2 560 bytes (P3.4's finding 2), on the Linux machine single `interp`
  rows 3 to 7 % against sessions 0.3 to 2.3 % apart (its table of the sizes), on the Windows machine
  none beyond the spread (P3.3's finding 8).

### Found while designing

Each checked on main 20150583; what a system does, where marked "to be verified", is the kit's to
read through its report (H.4).

1. *The method cache sees virtual addresses.* An oop is a virtual address — a space is "`max_words`
   atomic words at a virtual base", a reference `base + 8 * word_index` (`mt-heap`'s `space.rs`) —,
   and every run opens its image at `HeapConfig::default().base`, `0x0000_1000_0000_0000`, the
   second semispace 2³⁶ above it (`mt-boot`'s `open_image`). `MethodCache::index` multiplies the
   class index and `selector.raw() >> 3`, every bit of that virtual address, into 1 024
   direct-mapped slots. So its collisions are the image's object placement, what the doit allocates
   and the collections' copies — one pattern on all three machines for one image and one doit —,
   and neither address-space randomization nor where a system puts the words: a fixed address would
   change nothing the cache sees. The identity hash is a header field (`Header1::ident_hash`), not
   an address. The loader relocates an image to any base that is a non-zero multiple of 8
   (`Heap::load_with`), every object at its word index, so a shifted base changes the virtual
   addresses alone.
2. *The system's placement reaches the hardware alone, and each system's differs.* Off Windows the
   words are a zeroed allocation (`vec![0u64; n]`, mapped lazily), on Windows a `VirtualAlloc`
   reservation at the 64 KiB allocation granularity (ADR-024 B.6); glibc puts a large chunk's data
   16 bytes past a page boundary, and macOS's large allocations begin on a page (both to be
   verified). One virtual layout so lands at different offsets within lines and pages on each
   system — which objects straddle a line, which words share an L1 set or alias the stack modulo
   4 KiB —, a difference the round did not control. A fixed absolute address would need `mmap` off
   Windows, a foreign function outside ADR-007's list (the crates are `std` only, and `mt-platform`
   holds Windows' calls alone).
3. *Both `interp` executors run on the main thread*: worker 0 of the parallel executor is the
   calling thread ("worker 0 is this thread", `manytalk`'s `session.rs`), and `--workers 1` spawns
   no other (`Scheduler::worker_threads`); a spawned worker's stack, which the environment never
   moves, is reached only from two workers on.
4. *The environment reaches the main thread's stack differently on each system.* On Windows not at
   all (P3.3's finding 8). On Linux x86-64 the kernel lowers the initial stack pointer by a random
   amount below 8 KiB, in 16-byte steps, whenever randomization is on (`arch_align_stack`), so the
   stack's offset within a page is drawn anew each run whatever the environment's size; on macOS the
   strings' size sets it (both to be verified). If so, D.6's sizes were a control on the release
   machine, a fresh draw on the Linux machine and nothing on the Windows machine; and each size was
   a hold of its own after the two sessions (on the Linux machine after the link's outage), so a
   size was also a time.
5. *The cache's counters run in every build*: `hits` and `misses` are counted at every lookup
   (`Interpreter::cache_stats()`); no bench and no image reads them.
6. *The variants' builds moved code they do not touch*: V3's `timer-period` `manytalk.exe` is 512
   bytes larger than its default, V4's `zeroed-semispaces` 64 000 bytes smaller, V5's `znver5` and
   `x86-64-v3` builds 215 368 and 54 472 bytes larger (the sections' tables of builds). And
   `x86-64-v3` ran C.1's `Plain` loop and the suite at 0.889 and 0.885 of the default against
   `znver5`'s 0.929 and 0.937, though `znver5` has every feature `x86-64-v3` has: a hint that layout
   carries part of V5's effect.
7. *On Windows `RUSTFLAGS` drops `.cargo/config.toml`'s flags* (A.4): an alignment build there that
   does not repeat `-C target-feature=+crt-static -C link-arg=/STACK:8388608` links the C runtime's
   DLLs and gives the main thread 1 MiB.
8. *What rustc 1.99.1 offers* (LLVM 23.1.1), read on the release machine with `rustc -C
   llvm-args=--help-hidden`: `-align-all-functions=<log2>`, `-align-all-nofallthru-blocks=<log2>`
   (blocks with no fall-through predecessor, "don't add nops that are executed"),
   `-align-all-blocks=<log2>` (its padding executes), `-align-loops=<uint>` ("Default alignment for
   loops", its unit unnamed: to be verified), `-max-bytes-for-alignment=<uint>`, and on x86
   `-x86-align-branch-boundary` with `-x86-align-branch` and
   `-x86-experimental-pref-innermost-loop-alignment=<log2>`. rustc's own `-Z
   min-function-alignment` is refused by a stable compiler (`-Z` is nightly-only); `-C
   codegen-units` and `-C metadata` are stable.

### H. Decisions

**H.1 The questions, and how each is read.** Each is asked of a row, at an executor, on a machine.
- **Q1** *How far placement alone moves the row*: its **placement range** — the ratios, to its own
  set's default in the same hold and binary, of each configuration's median in the code, data and
  stack sets (H.3 to H.5), with its run-to-run range under randomization as it is —, beside its
  session spread (the study's two sessions; here the code set's two).
- **Q2** *Which cross-machine factors and variant effects survive it*: a factor of A.2 (P, O,
  W / M) survives placement when its range, from the two machines' t widened by their placement
  ranges, excludes 1; the **matched** factor — both machines at one real data offset, one stack pad
  and one virtual layout, at a fixed clock — stands beside it as the better estimate. A part priced
  by a variant (V3 to V5) survives when its ratio excludes 1 over the layouts H.3 gives its builds
  (two for V4 and V5, one for V3) and exceeds the default build's code spread on that machine.
- **Q3** *Which of P3.5's open remainders placement explains*: a remainder is **placement** when the
  matched remainder holds 1, **within placement** when its range widened by the placement ranges
  holds 1 and the matched one does not settle it, and **beyond placement** otherwise — for the
  remainders placement can reach, P3.5's items 1 (the interpreter on Windows faster than its
  clock), 2 (`Float` 1.53) and 7 (the suites' 1.22 to 1.26), and the parts V3 to V5 price; the other
  items go to the controls their candidates name (H.9).
- **Q4** *Whether pinned placement becomes the measuring rule* of the §34.4 baseline and of the
  study (A11.1's note): the administrator's, after the data (question 3); the data are the
  reshuffles' spread under the default code generation against under each pin (H.3), beside the
  session spreads.

The machines run different code (the table above), so every range is a machine's own. A range is a
minimum and a maximum over named configurations and grows with their number: the sets are fixed
here, the same on every machine. *Options*: (a) randomization as it is, read run to run through the
report (H.4) — cheap, but no low address bit may vary run to run on the release machine (to be
verified), where it would read nothing; (b) a set per kind — code, data, stack —, each against its
own default in the same hold, randomization beside them; (c) one set crossing the kinds, the code
set's builds by the stack's and the data's configurations — some 9 × 36 × 9 configurations, holds by
the dozen. *Recommended: (b)*: it prices each kind apart, which Q3's candidates need, within the
holds the follow-up can spend (H.7).

**H.2 The clock first: the probe, and the warm rule.** Every other control compares runs a few per
cent apart, so the clock must not differ between them.
- **The probe**, a control of every hold. On the two x86 machines `platform_costs --only clock`: a
  single-threaded load after 3 s idle, for 10 s — the chase in L1, whose time per load is one
  measure on both installations of the core —, unpinned, on the best-ranked CPU and on one CPU of
  each L3 slice (`topology`). On Linux the bench samples every 100 ms the load thread's CPU (its
  `/proc/thread-self/stat`) and that CPU's `scaling_cur_freq`, and reads once each CPU's
  `amd_pstate_prefcore_ranking`, `amd_pstate_highest_perf` and `amd_pstate_max_freq`; on Windows
  the driver samples, outside the process, the raw counters above every 0.5 s through
  `Get-CimInstance` (the pinned processor's instance, unpinned the busiest by
  `PercentProcessorUtility`'s delta; the names to be verified). Reported: the ramp's length (to 95 %
  of the peak), the clock after it, the CPUs used, and the cycles per load (time times clock),
  which must agree between the two installations of one core — a check of the two systems'
  readings. Every hold opens with its short form (unpinned and the best-ranked CPU, about 30 s). On
  the release machine the probe is the administrator's, `sudo powermetrics --samplers cpu_power`, at
  the follow-up's first hold there and whenever the administrator runs it: agents never take `sudo`.
- **Once on the Linux machine**, under the default EPP: the ramp after idle gaps of 0.1, 0.5, 1, 2
  and 3 s — how short an idle resets it, and whether the bracket's two seconds do.
- **The warm test**, in each machine's first hold: the `interp` rows on the reference executor with
  a warm-up of 3 s (below) against without, alternating run by run, five rounds — on Linux the
  ramp's cost row by row, elsewhere a check that no ramp reaches a row.

*Options* for the rule against the ramp: (a) as now, a reading of two idle seconds right before each
timed run (D.4); (b) **a warm-up inside the timed process**: an image-level doit runs its own loop,
busy, for a fixed time before it starts its clock, and an in-process section spins on its timing
thread after its reading, so that the core that runs the timed part has been busy for longer than
the ramp — the readings stay where D.4 has them, outside the timed part and now outside the warm-up,
and each run costs the warm-up more; (c) block brackets, a reading before and after a block of runs
back to back, the block's first run discarded — the ramp paid once a block if a pin keeps the runs
on one core, but a background burst marks the whole block and D.4's repeat of one run is lost; (d)
**EPP `performance`** for the Linux machine's holds, a configuration change the administrator makes
and restores (C.2): the ramp gone at its source and no time added, but not the standard installation
D55 asked for; (e) a keeper, our own spinner on the next run's CPU through the reading, its share
subtracted from it and every run pinned there: no time added, but D.4's reading changes meaning.
*Recommended: (b) as the rule*, on every machine, the warm-up the machine's ramp and half again as
its probe and warm test read it — on the Linux machine under the default EPP 3 s, on the release
machine 0.3 s, on the Windows machine none —, and on Linux each timed run's clock read during the
run (the child's CPU and its `scaling_cur_freq`, every 100 ms), a run below 95 % of the hold's peak
marked and repeated once, as D.4 repeats a busy run; **and (d)** for the Linux machine's holds 2 to
6 if the administrator approves (question 4), its warm-up then none: the same fixed clock without
the warm-up's minutes, which on that machine add about half its lock time (H.7).

**H.3 Code placement: the code set.** Builds of the follow-up's commit S′, each a `git archive` in a
directory of the same length with its own target directory (D.2), alternating between invocations
(`--runs 1` a round, P3.1's departure 3), the order reversed every other round. The machine's line
is 64 bytes on the x86 machines and 128 on the release machine:

| build | flags | what it isolates |
|---|---|---|
| `default` | none: S's `manytalk` byte for byte (H.7) | the study's own layout |
| `meta-1`, `meta-2` | `-C metadata=placement-1`, `-C metadata=placement-2` | identical code laid out anew, the partitioning and the symbols' order reseeded (to be verified: the image and the code's size unchanged, the hot functions moved) — the move A11.1 named, with no code changed |
| `fn-16` | `-C llvm-args=-align-all-functions=4` | only where it differs from `default` (x86-64 prefers 16 bytes already: dropped when identical) |
| `fn-32`, `fn-64`, `fn-128` | `-C llvm-args=-align-all-functions=5`, `=6`, `=7` | every function on 32, 64 and 128 bytes — x86's line at 64 (M6.0's and WS-T4.2's control), the M4's at 128 |
| `line-meta-1` | functions on the machine's line, and `meta-1`'s flag | whether the pin holds when the layout is reshuffled: Q4's test |
| `line-all` | functions, blocks without a fall-through predecessor (`-align-all-nofallthru-blocks`) and loops (`-align-loops`) on the machine's line | the strongest pin whose padding executes only at a loop's entry |
| `cgu-1` | `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`; no `RUSTFLAGS` | A11.1's other pin: one partition, no hash seeding it — a pin of the partitioning, not of alignment, and it changes inlining |

`-align-all-blocks` is left out: its padding executes, so it changes what runs, not only where. On
Windows every build's `RUSTFLAGS` begins with `.cargo/config.toml`'s table for the target (A.4),
which the driver reads, and each `manytalk.exe` is checked for the static runtime (no runtime DLL
among its imports, `tools/pe_imports.py`) and for an 8 MiB main stack; whether the bench profile
inherits `cgu-1`'s variable is to be verified. Each build's record names its flags, its binaries'
hashes and sizes, and its hot functions' offsets within a page — from the symbol table, or the
linker's map on Windows (to be verified).

*The pinned variants*, on the machines that ran them: **V5** on Linux, `default`, `znver5` and
`x86-64-v3` each at `fn-64` and at `line-meta-1`; **V4** on Windows, the default and
`zeroed-semispaces` each at `fn-64` and at `line-meta-1`; and **V3** on Windows, the default and
`timer-period` at `fn-64`, on the suite at 63 workers, the row that moved (6 %, P3.3's finding 5),
and at 15, its control. A variant's effect is so read over two layouts of each of its builds, V3's
over one (Q2).

*Options*: (a) the alignment builds alone — each changes alignment and layout at once, so their
spread mixes the two; (b) (a) with the reshuffles, the strongest pin and one codegen unit; (c) (b)
and a link order fixed by a symbol-ordering file (`lld`'s `--symbol-ordering-file`, `ld64`'s
`-order_file`, MSVC's `/ORDER`), a tool per linker for one more kind of pin. *Recommended: (b)*:
the reshuffles are the slice-to-slice move A11.1 named, and `line-meta-1` against `fn-64` or
`fn-128`, beside `meta-1` against `default`, is the test Q4 needs.

**H.4 Data placement.** The measuring feature **`placement`** (`manytalk`, forwarded to
`mt-interp`, `mt-heap` and `mt-platform`; never shipped) reads its run options once at start from
`MT_PLACEMENT` — fields `shift`, `offset` and `pad` (H.5) of fixed width, zeros for a set's default,
so that every configuration's environment has one size (E.2's trap; V6's filler) — and reports as
the command returns, one line a run, to standard error or appended to the file
`MANYTALK_PLACEMENT_REPORT` names, as `barrier-stats` and `level0-stats` report:
- **the cache's counts**: per worker its hits, misses and evictions — a fill that replaced a valid
  entry of the current epoch, a collision —, and the collections that emptied it. They depend on the
  virtual layout alone (Found 1): one run a row gives them, the same on all three machines and run
  to run, which tests Found 1 (the collector's copy order deterministic: to be verified);
- **the virtual layout**, `shift`: the image opened at `HeapConfig::default().base` plus 8 × k
  bytes, which resamples the cache's slots and nothing else (Found 1) — k = 0, 1, 2, 3, 5 and 8
  words, the same on every machine, so that each k is one pattern everywhere; with the counts, a
  miss's cost on each machine;
- **the real placement**, `offset`: each semispace's words begin b bytes past a 2 MiB boundary — off
  Windows a zeroed allocation larger by 2 MiB and b, its slice made once; on Windows the
  reservation lent from b, committed page by page as now —, which changes the hardware's view and
  nothing the cache sees: b = 0 and 16, each one system's own offset (Found 2), and 2 048, half an
  x86 page on, the system's own offset beside them. At b = 0, and again at 16, the two x86 machines
  run one data placement: Q2's matched comparison;
- **randomization as it is**: the addresses each run found, within their pages — the stack pointer
  at the executor's entry on every thread, the `Interpreter`, the cache's entries, each semispace's
  words and two hot functions (page-sized slides keep a function's offset) —, and on the Linux
  machine randomization off for our own process, `setarch $(uname -m) -R` (the personality
  `ADDR_NO_RANDOMIZE`, unprivileged, no system setting), against on, alternating: how much of the
  run-to-run and session spreads is the stack's draw (Found 4).

Neither option may add work to a word access or a send: the slice is made once, and the default's
code paths stay as they are (to be verified by the kit: the measuring build at zeros against
`default` on `interp`, within the rounds' spread).

*Options* for the counts: (a) the report at exit in a measuring build; (b) a diagnostic,
`RuntimeDiagnostics methodCache` — a primitive and a corpus method in the shipped build, moving the
binary's layout and the image's object placement, the things measured; (c) both. *Recommended: (a)*:
the counters run already, and the report adds a print and the eviction count to a measuring build
alone. *Options* for the data's placement: (a) a reservation at a hint address on all three systems
— `mmap` off Windows, outside ADR-007's list, and nothing the cache sees; (b) the virtual shift, the
real offset and randomization as found, the counts beside them; (c) the counts alone.
*Recommended: (b)*: each changes one thing — the cache's slots, the hardware's offsets, the stack's
draw — and no foreign function is added (`VirtualAlloc` is `mt-platform`'s already).

**H.5 Stack placement.** `MT_PLACEMENT`'s `pad`: on each thread that runs an executor — worker 0 on
the main thread under either executor, each spawned worker — the run loop is entered b bytes
deeper, through frames of one size recursed until the depth is reached (stable Rust has no
`alloca`; the frame's size and the depth reached are read back and reported, within a frame of b).
It moves the interpreter's frames against all else — the session and the `Interpreter` above the
entry (to be verified), the heap and the code — the same way on every system, where the
environment's size moves the whole main stack on the release machine, is drawn anew on the Linux
machine and reaches nothing on the Windows machine (Found 4). The sweep runs on the `interp` rows
`loop` (the control), `send`, `Float`, `object` and `Plain` under both executors (both on the main
thread, Found 3), the pads alternating run by run inside one invocation (`--placements`):
- **stage 1**: pads of 0 to 3 968 bytes in steps of 128 — one period of x86's 4 KiB aliasing and of
  Zen 5's L1d sets (64 sets of 64-byte lines), a quarter of the M4's 16 KiB page — in bit-reversed
  order, the 0-byte pad again after every eight, one run each;
- **stage 2**: the 0-byte pad and the four pads stage 1 read farthest from it, by the largest move
  of any of the ten series over its own 0-byte runs, and on the release and the Linux machines D.6's
  sizes of 1 280 and 2 560 bytes at pad 0 — now alternating with 0 bytes inside one hold —, five
  rounds; beside them the chase at 16 and 32 MiB (`platform_costs --only memory`) at the three
  sizes, the rows that moved on identical code at the study's sizes: the 16 MiB chase by 7 and 6 %
  at 2 560 bytes on the release and the Windows machines, the 32 MiB chase by 8 % at both sizes on
  the Linux machine.

On the Linux machine the sweep runs with randomization off for our own process (H.4), so that a pad
is one offset. Should the report show the Windows machine drawing its stack anew run by run, its
runs are read by the offset each found, not by the pad asked. *Options*: (a) the environment's size
in finer steps — a control on the release machine alone; (b) the pad, the same on every system and
thread; (c) (b), with D.6's sizes at stage 2 for continuity; (d) (c), and stage 1 on the release
machine by the environment's size as well, where it is a control — one more hold there.
*Recommended: (c)*.

**H.6 The rows.**

| set | rows | machines |
|---|---|---|
| the clock (H.2) | the probe; the ramp against the idle gap; the warm test on `interp`, reference executor | the probe on the x86 machines (on the release machine the administrator's); the gaps Linux; the warm test all three |
| the code set (H.3) | `interp` on the reference executor, every build; the reference suite on `default`, `meta-1` and `fn-64`; `tx_costs --only rollback,plain` (M6.0's empty transaction, M7.0's `plain`) and `family_costs --only scaling --workers 1` (WS-T4.2's and A11.1's inline loop) on `default`, `meta-1`, `meta-2`, `fn-64` and `cgu-1`; on the x86 machines `smt`'s interpreter pair, (A) and (B), on the same five | all three |
| its second session | `default`, the line's build (`fn-64`, `fn-128` on the release machine), `cgu-1`, and the first session's slowest and fastest builds: `interp` under both executors, the reference suite | all three |
| the pinned variants (H.3) | `interp` on the reference executor and the reference suite (V5, V4); the suites at 15 and 63 workers (V3) | Linux (V5), Windows (V3, V4) |
| the stack (H.5) | `interp`'s `loop`, `send`, `Float`, `object` and `Plain` under both executors; the chase at 16 and 32 MiB at the sizes | all three |
| the data (H.4) | the counts: `interp` under both executors and the reference suite, one run each; the shifts and the offsets: `interp` under both executors; randomization: the same rows, six rounds | all three |

The remainders placement can reach are among them — `interp` for P3.5's items 1 and 2, the suite for
item 7, `Float`'s 1.53 read at the matched offsets on both x86 machines —, and so is the
interpreter's SMT yield, 1.40 on the Linux machine against 1.13 on the Windows machine (P3.5's S5),
which the two builds' layouts in an L1i the core's two threads share may carry. The rest of sets A
and B is not run again: placement is read on the rows the factors' parts rest on (A.3), and the
follow-up stays small.

**H.7 The protocol and the holds.** As D, with these:
- *D.1*: the follow-up's commit S′ is the kit's merge on main. Its `default` `manytalk` is S's byte
  for byte — the release machine's `0f84688a…`, the Linux machine's `d74747c7…`, on Windows the code
  sections, the paths alone differing (D.2) —, checked by the kit and before each machine's first
  hold, so that the follow-up's default rows are a third session of the study's binary; the image
  is main's, `469685d6…bfe8`.
- *The clock* (H.2): the probe's short form opens every hold on the x86 machines; the warm rule
  applies from each machine's second hold, the first hold's warm test setting the warm-up; on the
  Linux machine every placement set runs at a fixed clock — at EPP `performance` if the
  administrator approves (question 4: set before hold 2, restored after hold 6, the driver's `state`
  reading it at every hold), under the warm rule otherwise.
- *Alternation*: run options alternate run by run inside one bench invocation (`--placements`),
  builds between invocations, the order reversed every other round (D.2).
- *Repeats*: five rounds for the pinned variants, stage 2 and the code set's second session; three
  for the code set's first session and the data's shifts and offsets (V1's and V2's precedent); one
  for stage 1 and the counts; six for randomization. The code set has two sessions, the other sets
  one, their configurations alternating inside the hold, as the variants' did (P3.2's and P3.3's
  departures 3 and 4).
- *Quiet, holds, records*: D.4 with D55's limits; D.5's lock, windows and 60 minutes, a hold
  projected at 57 minutes or more split by `--only` before it starts (P3.4's rule); D.7's records,
  with each run's report line, on Linux its clock and, should question 7 be approved, its counts,
  each build's offsets, and each machine's caches as `tools/machine.py describe` reads them
  (`/sys`, `GetLogicalProcessorInformationEx`, `sysctl`).

The holds, projected from the study's records — a bracketed run its execution and a reading of 2.05
s, 2.27 s on the release machine (P3.2's model held its holds to 2 %) —, the kit's smoke run
calibrating them:

| machine | hold | contents | minutes |
|---|---:|---|---:|
| the administrator's Linux machine | 1 | the clock: the probe on ten placements, the idle gaps, the warm test (the default EPP) | 19 |
| | 2 | the code set | 52 |
| | 3 | the pinned V5 | 44 |
| | 4 | the stack | 54 |
| | 5 | the data; randomization off against on | 45 |
| | 6 | the code set's second session | 53 |
| the administrator's Windows machine | 1 | the clock (the probe, the warm test); the data; randomization as it is | 49 |
| | 2 | the code set | 52 |
| | 3 | the pinned V4 and V3 | 48 |
| | 4 | the stack | 47 |
| | 5 | the code set's second session | 54 |
| the release machine | 1 | the administrator's probe; the warm test; the code set | 50 |
| | 2 | the stack | 53 |
| | 3 | the data; randomization as it is | 33 |
| | 4 | the code set's second session | 46 |

So six holds on the Linux machine, about 4.5 hours of the lock at EPP `performance` from hold 2;
five on the Windows machine, about 4.2 hours; four on the release machine, about 3.0 hours with its
warm-up of 0.3 s. Under the warm rule alone on the Linux machine (question 4 declined) every short
run there costs 3 s more: holds 2 to 6 grow to between 57 and 100 minutes and split in two, some six
and a half hours in about eleven holds — fewer should the idle gaps show a shorter ramp after the
bracket's two seconds.

**H.8 The re-reading of P and O at boost.** The decomposition stands as computed — its t is what
the machines ran —, but the Linux machine's short rows ran in the ramp (the method finding), so the
split between P and O carries the ramp beside the processor and the systems. The re-reading changes
no section (E):
- *now*: the integrator's H22 (the additions) and H23 (set C) at EPP `performance` give the Linux
  machine's one-core rows and suites at 5.42 GHz. On those rows P and O are recomputed with them,
  the product W / M unchanged (A.2); the **ramp** is named as a part of its own, the Linux machine's
  sessions over H22 and H23 on the same rows — Linux's power management under the brackets, P's as
  Linux against macOS and O's as Windows against Linux, by A.2's definitions; the clock part is
  priced by the clocks read (the table above) in place of the chase's 0.77; and P3.5's items 1, 2, 7
  and 8 are read again;
- *later*: the follow-up's runs at a fixed clock (H.2, H.7) give those rows again, with the probe's
  clocks and the placement ranges (H.1), for the analysis slice (H.10).

Set A's and set B's Linux rows are not measured again here (question 5): they stand as measured,
read with the ramp named — P an upper bound and O a lower bound where a row ran in the ramp.

**H.9 What the follow-up can and cannot separate.** It can separate the code's layout (H.3), the
cache's slots and the hardware's view of the heap (H.4), the stack (H.5), and the clock (H.2): the
core clock read on all three machines, the ramp priced row by row, preferred cores by the pinned
probes. It cannot separate:
- *the two memories*: the Windows machine's eight channels at 7 200 MT/s under EXPO against the
  Linux machine's seven at 6 400, the administrator's explanation of the streams beyond the
  channels' prediction — hardware and firmware, kept in O's memory part and not removed;
- *the collector over 1 GB*: its remainder on Windows after the clock and the arm grows with the
  heap — 1.00, 1.04 and 1.34 on one worker at 10 MB, 100 MB and 1 GB — though Windows' memory is
  the faster, which leaves the heap arm and the hypervisor's nested paging as the candidates there;
  the real offset moves the words within a page and 2 MiB, not a page walk under the root
  partition, and O1 (VBS and HVCI off, D55's later A/B test) would separate the hypervisor;
- *Linux's mitigations* (STIBP always on), P3.5's other candidate for item 1: a boot parameter, a
  configuration change for a later A/B test, as D55 left O1 and O2;
- *the dynamic hot set*: no counter opens for the account on either x86 machine as configured
  (above), so the code's share of the caches stays static sizes and a layout's move its effect alone
  — unless question 7 gives the Linux machine's runs their counts, and with them the move's
  mechanism; the release and the Windows machines have no counterpart without elevation;
- *the wake, the timers, the allocator and the hand-offs across slices* (P3.5's items 6, 9 and 11;
  item 10, Linux's bandwidth, is the memories'): not placement; the arm's rows V4 did not run (items
  3 and 4) are V4's (question 6), and item 8's new candidate is the clock (H.8).

**H.10 Where the results live, and the slices.** RESULTS.md gains one section after "…: the three
machines compared", "The platform study (ADR-025): placement": a subsection per machine, its
slice's, and one comparing them, the analysis slice's. The heading names no baseline, so
`tools/baseline_check.py` reads on (E). The comparison section gains at its end the analysis slice's
subsection — the re-reading at boost (H.8) and each remainder's status (Q3) —, its tables standing
as P3.5 wrote them. Each slice's notes are ADR-025's; the run records stay outside the repository
(E). *Options*: (a) as above; (b) subsections appended to each machine's section; (c) a file of the
follow-up's own. *Recommended: (a)*: the merged sections stay their slices' work, and a reader of
the comparison finds its update at its end.

| slice | where | size | files | after |
|---|---|---|---|---|
| WS-P3.7, the placement kit | the release machine; a smoke run of each new set on both x86 machines, data | M | the measuring feature `placement`, each crate a commit of its own: `crates/manytalk` (`MT_PLACEMENT` read once; the virtual base where the session opens the image; the pad at each executor's entry, `session.rs`; the report under `MANYTALK_PLACEMENT_REPORT`), `mt-interp`'s `send.rs` and `lib.rs` (the evictions; the counts per worker — WS-L's files in M8, ADR-022 L.7), `mt-heap`'s `space.rs` (the offset in the zeroed arm; WS-A's file), `mt-platform`'s `Reservation` (lent from the offset; WS-N's file; no foreign function added); `benches/platform_costs.rs` (`interp`'s `--rows`, `--placements` and `--warm-ms`; `smt`'s interpreter pair alone; the section `clock`) and `benches/support/mod.rs` (the doits' warm-up and report lines; the runs' clock on Linux; each doit under `perf stat -x,` when asked, question 7); `tools/platform_study.py` and its tests (the sets; a build's Cargo variables; Windows' `RUSTFLAGS` from `.cargo/config.toml`, its builds' imports and stack checked; `setarch -R` as a Linux placement; stage 2's choice; the Windows clock sampler; the counts into the records when asked); `tools/machine.py describe`'s caches (WS-N's file); one clippy line in `scripts/check.sh` for the feature (its Windows steps' `--all-features` lint it already); ADR-007's note on `mt-platform` (the feature, no new function); its notes; the CHANGELOG; rows for `docs/maintain/development.md` to the integrator | this amendment merged, its defaults applying |
| WS-P3.8, Linux | the administrator's Linux machine | M | its subsection; its notes | P3.7 merged |
| WS-P3.9, Windows | the administrator's Windows machine | M | its subsection; its notes | P3.7 merged |
| WS-P3.10, the Mac | the release machine | S | its subsection; its notes | P3.7 merged |
| WS-P3.11, the analysis | the release machine, documents only | S | the comparing subsection; the comparison section's update (H.8, Q3); Q1 to Q3 answered in its notes, Q4's data for the administrator; the roadmap's and the CHANGELOG's lines | P3.8 to P3.10 merged |

The order: P3.7 first; P3.8 and P3.9 side by side, each machine's holds one at a time in the
integrator's windows; P3.10 whenever the release machine is quiet and no agent builds there; P3.11
last. A finding that needs code goes to the integrator (F.3); the slices' numbers are the
integrator's to give.

**H.11 What the follow-up does not do.** Nothing ships: the feature `placement` is in no default
build and no archive (the kit checks `default` byte for byte), no default and no check changes, and
no finding is fixed in it. No system setting changes but the Linux machine's EPP and its
`perf_event_paranoid`, should the administrator approve and make them (questions 4 and 7); `setarch
-R`, `perf stat`, every run option and every build are our own process's. No host name, alias,
account or absolute path appears in anything committed.

### Open questions of the amendment (defaults apply until decided)

Numbered after this record's two, which D55 decided.

3. **Pinned placement as the measuring rule** (Q4; A11.1's note), after the data: (a) as now, two
   sessions and the environment's sizes where a part is named (D.6, ADR-021 E.2); (b) the
   baseline's slice-to-slice comparisons on a pinned measuring build beside the shipped one — the
   pin the data show holding under a reshuffle —, D39's checks on the shipped build; (c) the pin
   shipped, a decision on builds after the round (D54); (d) every baseline row with a reshuffle's
   range beside it. *Default*: (a). *Recommendation*, by the data: (b) if `line-meta-1` stays
   within the line's build's session spread on every machine where `meta-1` leaves `default`'s; (d)
   if no pin holds.
4. **EPP `performance` for the Linux machine's holds 2 to 6** (C.2), set by the administrator before
   hold 2 and restored after hold 6, as for H22 and H23. *Default*: not changed — the warm rule
   alone (H.2), about eleven holds there. *Recommendation*: changed — the same fixed clock without
   the warm-up's minutes, six holds, the probe reading it at every hold. The integrator's question
   whether a lower Linux clock should be confirmed by such a session (its default "not run") was
   answered by the administrator's switch for H22 and H23 at 12:43.
5. **The study's Linux rows measured again at boost** (the integrator's question): (a) no — H22 and
   H23 re-read the one-core rows and the suites, and sets A and B stand with the ramp named (H.8);
   (b) set A once more at boost, two holds at EPP `performance` or under the warm rule; (c) sets A
   and B in two sessions at boost, about eight holds. *Default*: (a). *Recommendation*: (b): set
   A's doits — the futures demo, the round trips, context establishment, the publications — carry
   P3.5's items 3, 6 and 9 and run mostly under two seconds, so one session at boost tells how far
   the ramp reaches the categories.
6. **The arm over the rows V4 did not run** (P3.5's items 3 and 4: set A's one-worker image-level
   rows, the rollback of 10 001 undo entries), V4's pinned builds over them in the pinned hold —
   the arm, not placement —: about 15 minutes more, so the Windows machine's hold 3 splits in two
   (six holds there). *Default*: not run. *Recommendation*: run: the same builds in the same hold
   price the arm where P3.5's remainders are of its size.
7. **`perf` for the Linux machine's holds** (C.2; the Alternatives' "lower setting", proposed by the
   integrator at 13:23): the administrator sets `kernel.perf_event_paranoid` to 2 — `sudo sysctl
   kernel.perf_event_paranoid=2`, upstream's default, under which an account counts its own
   processes in user space — before hold 1, and back to 4 after the last (a reboot restores it,
   unless it is written to `sysctl.d`). Each run of the code, stack and data sets then records its
   user-space counts beside its time: cycles, instructions, `L1-icache-load-misses`,
   `branch-misses`, and the iTLB's and Zen 5's op-cache events if the PMU lists them (`perf list`;
   to be verified by the kit). They give the dynamic hot set and the mechanism of a layout's move —
   capacity, fetch crossings or prediction —, which H.9 lists as unmeasured. The kit wraps a run in
   `perf stat -x, -e …` when asked, for our own process only — the bench each doit's process, so
   that the counts are a row's —, the configurations alternating as before (the counts' cost
   within the rounds' spread: to be verified by the kit). *Default*: not changed, no counts.
   *Recommendation*: changed. The release machine and the Windows machine have no counterpart
   without elevation.

The choices left to taste stand as proposed: the slices' numbers, the feature's, the builds' and
the sets' names, and the new section's heading.

### The administrator's decisions on the amendment (D58, 2026-11-03)

- **The follow-up itself** (12:24): "We still should check that." — this amendment, Proposed.
- **Questions 4 and 7: changed** (13:25): "kernel.perf_event_paranoid = 2 done. As I am fine with
  continuing with EPP performance, I'll leave it as it is." The administrator's Linux machine stays
  at EPP `performance` on every CPU (set at about 12:43 for the integrator's holds H22 and H23) and
  at `kernel.perf_event_paranoid` 2 through the follow-up, each to be restored by the administrator
  after its last hold there. Consequences: every Linux hold of the follow-up runs at a fixed clock,
  without the warm-up (H.2's warm rule applies on the two other machines); H.2's measurements under
  the default EPP on the Linux machine — the idle gaps and the warm test — run only should the
  administrator set the default back for them, H22 and H23 against the study's sessions pricing the
  ramp meanwhile on the additions and the suites; question 7's counts are recorded on every Linux
  run of the code, stack and data sets; each hold's `state` reads both settings.
- **Questions 3, 5 and 6** stay open, their defaults applying until decided.
- **Questions 5 and 6: as recommended** (D59, 14:56): "Questions 5 and 6 approved (re-measure Linux
  main and exteded memory-handling comparison in Windows)." Question 5 (b): set A once more on the
  administrator's Linux machine at boost, two holds at EPP `performance` (D58), read against the
  study's two sessions; question 6: V4's pinned builds also over the rows V4 did not run — set A's
  one-worker image-level rows and the rollback of 10 001 undo entries —, the Windows machine's hold
  3 split in two, six holds there. Question 3 stays open until the data.

## Implementation notes of slice P3.7 (WS-P3, 2026-11-03)

Slice WS-P3.7 built the placement follow-up's kit, H.10's row, on main b5791519 (rebased onto
bb85cda6, D59's record), measuring only (D54): the administrator's decision D58 applying (the
administrator's Linux machine at EPP `performance` and `kernel.perf_event_paranoid` 2), D59 folded
in as it came (questions 5 and 6, question 6's rows as the integrator ruled them on the smoke run's
price, departure 8), question 3 open. Each part is a commit of its own: the measuring feature
`placement` in `mt-platform`, `mt-heap`, `mt-interp` and `manytalk`; the bench `platform_costs` with
the support; `tx_costs`' and `family_costs`' doit runners; `tools/machine.py`;
`tools/platform_study.py`; `scripts/check.sh`; then D59's rows, the perf default, the rows' ruling,
the Windows sampler's fix, the pad test's fix and these documents. Nothing ships: the default
`manytalk` is S's byte for byte on all three machines (Verification), the image built from the
slice's tree is main's (`469685d6…bfe8`) and the suites' counts are main's. Every timing below is
data, never a measurement: the slice's runs were smoke runs, without holds.

**What landed, by file.**
- *The measuring feature `placement`* (H.4, H.5), in no default build: `manytalk`'s
  `src/placement.rs` reads `MT_PLACEMENT` once — `shift=00,offset=none,pad=0000`, every field at its
  default, written at one width by the tools, so that every configuration's environment has one size
  —, opens the image 8 × `shift` bytes above `HeapConfig::default().base`, has `mt-heap` lend each
  semispace from `offset` bytes past a 2 MiB boundary (`none`, the default, the system's own
  placement) and enters every executor's loop `pad` bytes deeper; `MANYTALK_PLACEMENT_REPORT`
  (`1`/`stderr`, or a file to append to) reports the run as the command returns. `mt-heap`:
  `Heap::set_placement_offset`, `SharedHeap::placement_addresses`, the zeroed arm's offset in
  `space/words.rs` — a zeroed allocation larger by 2 MiB and the offset, the lent slice made once —;
  `mt-platform`: a `Reservation` of its own in that build, lent from the offset with the same two
  calls (ADR-007's note); `mt-interp`: the counting cache (`send/placement.rs`), evictions — fills
  over a valid entry of the current epoch — and clears beside the hits and misses every build
  counts, and two hot functions' addresses (`exec::step::<Plain>`, `send_at::<Plain>`).
- *The pad* (H.5): on each thread that runs an executor — worker 0 on the main thread under either
  executor, each spawned worker — `manytalk`'s `Executor` enters the loop through frames of one size
  recursed until they reach `pad` bytes below the first of them, every pad, 0 among them, through
  the same frames, so that the pads differ in depth alone; the frame is 48 bytes on the release
  machine and on Linux and 112 on Windows (a 16-byte array), and the report gives the depth reached
  (within a frame of the pad), the frames and their size, the stack pointer at the entry and where
  the loop was entered.
- *The report*, one line a run: the options, the image's base, the collections, each semispace's
  first word, the two hot functions, the page size, and per worker the hits, misses, evictions,
  clears and entries, and at the worker's first entry its stack pointer, the loop's entry, the pad's
  depth, frames and frame size, the `Interpreter`'s and the cache's addresses.
- `benches/platform_costs.rs`: `interp`'s `--rows`, `--placements` (configurations of the measuring
  build, `default` or fields joined by `+`: `shift=K`, `offset=B|none`, `pad=P`, `env=E`,
  alternating run by run, the order reversed every other round, a table of every run's report,
  counts and clock) and `--warm-ms a,b` (the warm test); `smt`'s `--smt-loads` and `--smt-places`
  (the code set's interpreter pair alone), the interpreter's copies counted under `--perf`;
  `memory`'s `--chase-mib` and `--streams off`; the section `clock`, run only when `--only` names it
  (H.2's probe, below).
- `benches/support/`: `image::Doit`, every runner's doit — `Command::output` as before unless
  `--perf` (each doit's process under `perf stat -x,`, a line `- doit: LABEL counts`) or the runs'
  clock (`--run-clock on` or `--clock-peak`: on Linux the child's CPU and `scaling_cur_freq` every
  100 ms, a run below 95 % of the peak marked and repeated as a busy run is) asks for more —,
  `Cli::run_with` (the environment, `MT_PLACEMENT`, the report, a warm-up), and the warm rule
  (`--warm-ms N`: a doit busy-waits N ms before its clock, `image::warm_doit`, the statement there
  at every warm-up so that a warm test's configurations run one compiled doit; an in-process timed
  run spins as long).
- `tools/machine.py`: `describe`'s caches (each level's size, ways, line and sharing, from `/sys`,
  `GetLogicalProcessorInformationEx` and `sysctl`'s `hw.perflevelN`), each processor's rank (Linux's
  `amd_pstate_prefcore_ranking`, Windows' CPU sets' `SchedulingClass`), the probe's placements
  `clock-best` and `clock-sliceK`.
- `tools/platform_study.py`: H.6's sets, H.3's builds in trees of one length named by build (`p00`
  …), the Windows `RUSTFLAGS` and checks, `setarch -R`, the reports and counts into the records, the
  Windows sampler, the probe's short form at every x86 hold, stage 2's and the second session's
  choices (the module documentation); `scripts/check.sh`: clippy over the feature.

**Departures**, each decided for the kit:
1. *`tx_costs`' and `family_costs`' doit runners go through the support* — H.10 named
   `platform_costs.rs` and `support/mod.rs` among the benches, and P3.1's finding 5 had kept these
   two runners out of its slice; H.6's code set runs their rows on five builds and D58 records
   counts on every Linux run of it, so the integrator ruled (2026-11-03) that they take the
   support's doit: nothing changes without the new options (the same command and `Command::output`,
   the doit as given; checked against main's benches: the same lines, digits masked, and
   `tools/baseline_check.py --with-benches --bench-output` reads the three checks from the new
   output as from the old), one commit of their own.
2. *The default build's byte identity reached the sources' byte lengths* (finding 1): `mt-heap`'s
   offset interface is associated functions of `Heap` and `SharedHeap` in `space/placement.rs`, not
   a `mt_heap::placement` module, so that the crate's root keeps its bytes; the feature's code hangs
   off `space.rs` and `send.rs` in files of its own; `manytalk`'s files keep their length in total,
   the measuring builds' report comments in `main.rs` made one.
3. *`MT_PLACEMENT`'s offset defaults to `none`*, not zeros: H.4 runs the system's own placement and
   an offset of 0 bytes past a 2 MiB boundary as two configurations; `none` is as wide as `0000`.
4. *The pad is counted from its first frame*, which every pad enters the loop through (0 among
   them), not from the entry; the depth reached lies within a frame (48 bytes; 112 on Windows) above
   the pad.
5. *The runs' clock is asked for* (`--run-clock on`, implied by `--clock-peak`) rather than read at
   every doit on Linux, so that without the follow-up's options the benches' output stays as it was
   (the integrator's condition for departure 1); the driver passes the short probe's peak.
6. *`--perf default` is five events*: the NMI watchdog holds one of Zen 5's six general counters on
   the administrator's Linux machine, so six events or more are multiplexed; the iTLB's misses go to
   an explicit list (Verification).
7. *`clock` runs only when `--only` names it*, so that the study's sets, which run the bench whole,
   stay as they were; *`--clock-places short`* is the hold's short form (a bare flag would take the
   next option as its value in the support's parser).
8. *Question 6's rows are those P3.5's items 3 and 4 name, at three rounds* — commands of
   `pinned-V4` (`pinned-V4.arm-sched`, `-tx`, `-family`, `-retry`), `--only arm` and `--only
   interp,suite` splitting the hold, rather than a set of their own. The first reading, every
   image-level section of set A at one worker, cost 2 290 s a round on the Windows machine in the
   smoke run, about 191 minutes at five rounds; the amendment's "about 15 minutes" was an estimate.
   The integrator's ruling (2026-11-03): `sched_costs`' futures demo, round trips and publications
   at one worker, `tx_costs`' `rollback` (an empty transaction) and `plain`, `family_costs`'
   `layers` (`atomicNested:`) and `tx_costs`' `retry` — where the rollback of 10 001 undo entries
   lives, in-process; `--only rollback` holds the empty transaction —, three rounds of the set's
   five: about 38 minutes (764 s a round in the smoke run; five rounds about 64), so that the
   Windows machine's hold 3 splits in two as D59 approved (the recalibration splits two more there,
   below). `run pinned-V4 --runs 5` gives them five rounds, in two holds, should the administrator
   want it (a command's `rounds`, which `--runs` overrides).
9. *The best-ranked processor on Windows* is the highest `SchedulingClass` of
   `GetSystemCpuSetInformation` within group 0 (read only), where H.2 names Linux's ranking alone.
10. *The second session's slowest and fastest builds* are those of the largest and smallest
    geometric mean over `interp`'s rows of their medians against `default`'s, among the builds the
    session does not run anyway (`default`, the line's, `cgu-1`).

**Verification** (the amendment's "to be verified" and the slice's brief):
- *The default build is S's byte for byte* (H.7's D.1): the release machine's `0f84688a…` and the
  Linux machine's `d74747c7…` (the files), and on the Windows machine the code sections `6cdc7921…`
  (`.text` 4 426 240 bytes, as P3.3's binary of S, the file differing in its paths alone), checked
  by the kit's `--expect-default` in each machine's smoke run of the code set (at 00722966) and
  again on all three machines from the slice's final tree, whose image is main's there too; reaching
  it took the sources' byte lengths (finding 1).
- *The image and the suites*: every build of the slice's tree, the measuring build among them,
  builds main's image, `469685d6…bfe8` (12 810 920 bytes); the reference suite counts main's 1 817
  tests, 1 726 passed and 91 skipped, on all three machines under the default build and under the
  measuring build (the release machine's suite at 15 workers too).
- *The LLVM options on rustc 1.99.1* (LLVM 23.1.1): `-align-all-functions` and
  `-align-all-nofallthru-blocks` exist and take the alignment's log2 (their help texts);
  `-align-loops` exists ("Default alignment for loops") and takes bytes — `=64` emits `.p2align 6`
  on aarch64 and on x86-64, `=6` `.p2align 2` —, so `line-all` passes `-align-loops=64` on the x86
  machines and 128 on the release machine. Every build of the code set built on all three machines
  (one transient failure: finding 3).
- *`-C metadata` reshuffles identical code*: yes — `meta-1`'s and `meta-2`'s code differs from
  `default`'s on every machine (their digests), the image unchanged. Where the two hot functions
  land is another matter: on the release machine `meta-1` moves both (`__text` 192 bytes shorter,
  `exec::step::<Plain>` from …246c to …1018) and `meta-2` leaves both where `default` has them; on
  the Linux machine `meta-1` leaves both and `meta-2` moves both (`step` to a page offset of 96 from
  1 600); on the Windows machine both keep `send_at` where `default` has it and move `step`
  (`meta-2` by 32 bytes). The records give each build's hot offsets, so a reading knows which builds
  moved the dispatch loop. The pinned builds keep it: `line-meta-1`'s hot functions sit at `fn-64`'s
  addresses on the x86 machines, at `fn-128`'s line for `send_at` on the release machine.
  `RUSTFLAGS` do not enter cargo's own `-C metadata`: a codegen-neutral flag (`-C
  target-cpu=apple-m1` there) changes the file's load commands (61 bytes), not its code sections.
- *The bench profile inherits `CARGO_PROFILE_RELEASE_CODEGEN_UNITS`*: yes — under
  `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`, `cargo bench --no-run -v` passes `-C codegen-units=1` to
  `mt_heap`, `mt_interp` and `platform_costs`, so `cgu-1`'s benches are built as its `manytalk`.
- *The collector's copy order is deterministic*: for a doit, yes — the garbage loop's counts (hits,
  misses, evictions, clears, collections) are equal in three runs on each executor and equal under
  both, and `data-counts`' rows read equal under both executors on all three machines. The reference
  suite's are not quite: its hits differ by about 0.05 % run to run (165 336 099 and 165 334 663 on
  the release machine), its collections (147) and clears (1 076) equal — some tests are bound to
  time or entropy (finding 6).
- *The Windows counters' names*: the CIM class `Win32_PerfRawData_Counters_ProcessorInformation`,
  128 instances `0,0` to `0,127`, with `PercentProcessorPerformance` and
  `PercentProcessorPerformance_Base`, `ProcessorFrequency` (3 200, the nominal MHz),
  `PercentProcessorUtility` and `PercentProcessorUtility_Base`. A processor's clock is the
  performance's delta over its base's (a percentage) times `ProcessorFrequency` over 100, about
  3 830 to 4 410 MHz on processors mostly idle in an eight-second test; the busiest processor is the
  one with the largest utility delta. The smoke run's sampler wrote no line (finding 9).
- *Zen 5's events in `perf list`* (perf 7.0.14 at `perf_event_paranoid` 2, read on the
  administrator's Linux machine, which D58 left at it): `op_cache_hit_miss.all_op_cache_accesses`,
  `.op_cache_hit` and `.op_cache_miss`, `de_src_op_disp.op_cache`, the iTLB's misses
  `bp_l1_tlb_miss_l2_tlb_hit` and `bp_l1_tlb_miss_l2_tlb_miss` (by page size) and the generic
  `iTLB-load-misses`; `:u` counts our own process in user space. The NMI watchdog
  (`kernel.nmi_watchdog` 1) holds one of Zen 5's six general counters, so six events or more are
  multiplexed (80 to 85 % of the time each) and five count whole (departure 6).
- *`perf stat`'s cost stays within the rounds' spread* (`perf-check`, five rounds, the
  administrator's Linux machine, data): within — 16 of 16 rows inside both configurations' ranges,
  the counted runs' medians 0.904 to 1.017 of the plain runs' (median 0.991).
- *The measuring build at all-zero `MT_PLACEMENT` against `default` on `interp`* (`zero`, five
  rounds): not within the rounds' spread on the release machine — the measuring build 2.1 % over
  `default` (the median of 16 rows, 1.000 to 1.043), 6 rows outside both builds' ranges, its run
  under the lock but not quiet (readings up to 17 %) —; on the Linux machine within (16 of 16 rows;
  0.971 to 1.080, median 1.012; its ranges wide, finding 4); on the Windows machine 13 of 16 within
  (0.989 to 1.040, median 1.009), the allocating rows `Float` and `Array` 3.6 to 4.0 % over and
  outside. The measuring build is a layout of its own (finding 2).
- *`scripts/check.sh`*: passed on 0e232f99 with these documents' draft in 19 min 31 s — every gate,
  `cargo test` 1 202 passed and 5 ignored, `Conformance-LevelZero` 47 of 47 under both executors,
  the tools' tests 402 (3 skipped), the feature's clippy step and the Windows steps with
  `--all-features` among them — and again on the slice's final tree. The feature's own tests, which
  no default build compiles, pass with the feature in a debug and a release build (366 and 362
  passed, none failed); the pad's test, which had assumed a release build's 48-byte frame, reads a
  debug build's 272 since 9385f012.

**The smoke runs** (data, never measurements; `--no-hold`, `--runs 1`, each set end to end; each x86
machine from a clone of a bundle of the branch at 00722966 (c30fd574 after the slice's rebase onto
main), the Windows machine's arm rows as ruled at 58c3dacb and its clock again at 0e232f99, rustc
1.99.1; the administrator's Linux machine read at EPP `performance` and `kernel.perf_event_paranoid`
2 before and after, neither changed, its code, stack and data sets under `--perf default`; the
release machine's sets at the same commit, the machine busy with other work, its readings up to 17
%):

| set, wall seconds with its builds | the administrator's Linux machine | the administrator's Windows machine | the release machine |
|---|---:|---:|---:|
| `clock` (the probe; the warm test) | 337 | 286 | 259 |
| `clock-gaps` (Linux) | 133 | – | – |
| `code` (ten builds built) | 1 635 | 1 896 | 1 387 |
| `code2` | 680 | 761 | 637 |
| `pinned-V5` / `pinned-V4` / `pinned-V3` | 634 | – / 2 783 / 279 | – |
| `zero` / `perf-check` | 249 / 234 | 301 / – | 231 / – |
| `stack1` (36 pads, five rows, both executors) | 1 364 | 1 444 | 1 264 |
| `stack2` / `stack2-chase` | 344 / 123 | 285 / 129 | 286 / 120 |
| `data-counts` / `data-layout` / `data-random` | 188 / 565 / 317 | 205 / 601 / 205 | 138 / 513 / 140 |
| after them: `zero` and `perf-check` at five rounds | 919 / 918 | 988 / – | 1 636 (under the lock) / – |
| after them: `pinned-V4 --only arm` as ruled; `clock` with the sampler fixed | – | 923; 299 | – |

Every command of every set exited 0 on every machine, but the release machine's first `code`: rustc
stopped on a SIGTRAP compiling `mt-boot` for `line-meta-1` (finding 3); the same tree built by hand
and again in the rerun, which passed with `code2` after it. On the Windows machine the driver's
clock sampler recorded nothing: its PowerShell stopped on a FormatError before its first line
(finding 9). The fix ran there as a test and the clock set again (at 0e232f99, every interval with
its clock). The checks the driver makes held at every run: the default build S's (above), the image
main's, on Windows every `manytalk.exe` through `tools/pe_imports.py --check` (the static runtime,
the 8 MiB stack), on Linux every placement build under `setarch -R` where the set asks for it. What
the records show (data; each machine's slice measures):
- *The clock* (H.2): on the Linux machine at EPP `performance` the probe's load ran at its clock
  from the first sample on every placement (ramp 0.0 s): the best-ranked CPU (4, `prefcore` ranking
  241) and CPU 0 at about 5 435 MHz, one CPU of each other L3 slice at 5 050 to 5 145 MHz, 6.01
  cycles a load everywhere; the code set's runs read 5 424 to 5 435 MHz, none marked below 95 % of
  the short probe's peak. On the Windows machine, the clock set again with the sampler fixed:
  unpinned the load ran at 5 268 to 5 275 MHz after a ramp of 0.0 to 0.6 s (peaks 5 332 to 5 337),
  on the slices and on `best`'s processor of group 1 at 5 002 to 5 033 MHz, on processor 6 of group
  0 (the short probe's `best`) at 5 293 MHz, 1.13 to 1.21 ns a load (finding 10). On the release
  machine the probe's loads took 1.38 to 1.40 ns after its first 0.1 s; its clock is the
  administrator's `powermetrics` to read.
- *The code set* (H.3): on the Linux machine `cgu-1` ran `interp`'s rows 23 to 27 % under
  `default`'s in both sessions and under both executors (`loop` 490 and 507 ms against 669 and 682),
  with 9 % fewer instructions and an IPC of 5.9 against 4.7 — code generation, not placement, which
  the instructions' count tells apart —; the reshuffles and alignments within a few per cent in one
  round, `line-all`'s `.text` 46 % longer (6.24 MB) at about `default`'s speed. On the release
  machine `cgu-1` 4 to 7 % under `default`, `line-all` 5 to 6 % over it in both sessions. On the
  Windows machine every build ran within 1 to 7 % of `default` in one round, `default` the slowest
  on `Plain` (4 352 ms against 4 073 to 4 318), `cgu-1` among them (finding 8). Under `default`
  `send` took 0.50 L1i misses a thousand instructions on the Linux machine, under `meta-1` 0.025, at
  the same time.
- *The stack* (H.5): on the Linux machine under `setarch -R` one pad stands out — 2 304 bytes, in
  stage 1 and again in stage 2: every row 25 to 60 % slower under both executors (`loop` 1 062 and
  1 039 ms against 660 to 716 at the other pads), at the same instructions, L1i, branch and op-cache
  misses, its IPC 3.15 against 4.6 to 4.9 — a stall in the back end the five events do not name
  (finding 4). On the release machine `send` on one worker at pad 1 920 ran 830 and 832 ms in the
  two stages against 750 to 760 at every other pad, the reference executor not. On the Windows
  machine, whose stack randomization stays on (it has no `setarch`), two of stage 1's 360 runs ran
  1.18 and 1.57 times their rows' medians (`loop` on one worker 1 046 ms against 657); they entered
  the loop at page offsets 2 352 and 2 368, where no other run entered, while runs entering at 2 112
  to 2 144 ran as the rest. Stage 2's pads ran within 8 %. The pads reached lie within a frame of
  the asked one (48 bytes on the release machine and on Linux, 112 on Windows, whose calling
  convention adds its shadow space), the sizes `env-1280` and `env-2560` at pad 0 move the stack as
  the environment does (D.6).
- *The data* (H.4): the shifts move the image's base by 8 × K bytes and the offsets lend each
  semispace from a 2 MiB boundary plus B, as the reports read back; the systems' own placement
  (`offset=none`) puts a semispace at a page offset of 0 on macOS (on a 2 MiB boundary) and of 16 on
  Linux (glibc's allocation header) and on a 64 KiB boundary (`VirtualAlloc`'s granularity) on
  Windows. Under `setarch -R` every Linux address repeats run to run but the stack pointer, which
  moves with the doit's length (its `argv`); with randomization on the stack's start moves in
  16-byte steps within a page and the rest by pages; on the release machine only whole pages move
  (finding 7).
- *The counts* (H.4): `data-counts`' rows read the same hits, misses, evictions, clears and
  collections under both executors on all three machines, and on the three machines alike but for
  nine hits here and there (`send` 4 000 059 on the x86 machines and 4 000 050 on the release
  machine, `Float` and `Array` nine more on the Windows machine); the reference suite's evictions
  are 3.18 million of its 3.35 million misses (finding 6).

**Findings**, each for the integrator, none fixed here but the kit's own (9):
1. *On Linux the default build's identity reaches the sources' byte lengths.* An inline `asm` that
   the standard library inlines into `manytalk`'s modules (`asm sideeffect "", "~{memory}"`) carries
   `!srcloc`, its span's global byte position in the compiler session's source map. A source file
   loaded before it that grows by one byte moves it, and with it the module's bitcode, ThinLTO's
   module hash, the names ThinLTO gives promoted locals (`anon.<cgu>.N.llvm.<hash>`, in ELF's
   `.strtab`) and the build-id — while code and data stay the same. The slice's first tree built
   `2b1b9d52…` there, not `d74747c7…`. Mach-O and PE keep no such names, so the release machine and
   the Windows machine would not have shown it. Panic `Location`s carry each site's line and column,
   so a moved line changes the binary on every system. The kit keeps both lengths and lines
   (departure 2). For later work: a change to any source of the default build changes S's Linux hash
   even when it changes no code, so "S byte for byte" there checks the sources; the code sections'
   digest, as on Windows, compares the code.
2. *A feature that moves no code path still moves the layout*, which is the effect the follow-up
   measures. At all-zero `MT_PLACEMENT` the measuring build runs 2.1 % over `default` on the release
   machine (Verification): its counting cache and executor wrapper move `step::<Plain>` and
   `send_at::<Plain>` (to …f4d0 and …7640 from …246c and …9ec0). So the data and stack sets' ratios
   are read inside the measuring build, against its own zero configuration, and the code set
   compares the default-feature builds among themselves. Two cautions: the release machine's run was
   not quiet (readings up to 17 %), and on the x86 machines, at five rounds as data without a hold,
   the Linux machine read it within its rounds' wide ranges (median 1.012) and the Windows machine
   0.9 % over (`Float` and `Array` 3.6 to 4.0 % over and outside theirs).
3. *rustc stopped once on a SIGTRAP* compiling `mt-boot` for `line-meta-1` on the release machine
   (`-C llvm-args=-align-all-functions=7 -C metadata=placement-1`). The same tree built twice
   afterwards, and nothing like it happened on the x86 machines. The driver stops a set on a failed
   build, as designed, and a machine's slice reruns the set; the kit keeps built trees, so a rerun
   builds only what is missing.
4. *A stack placement of 2 304 bytes slows the Linux machine's interpreter by 25 to 60 %* (data: one
   run in each stage under `setarch -R`, both executors, every row; the smoke runs above). The
   instruction count and the L1i, branch and op-cache misses stay the same, so the stall is in the
   back end. A candidate is a 4 KiB alias between the loop's stack slots and data it reads, which
   store-to-load forwarding's partial address check would serialize. The default build would meet
   such a placement wherever randomization puts its stack (in 16-byte steps within a page), so a
   share of the study's Linux runs may have run at one, inside its spreads. The five-round runs read
   it so: with randomization on, 12 of their 320 runs on the Linux machine ran 1.21 to 1.51 times
   their rows' medians, the measuring build's two among them entering the loop at page offsets 2 112
   and 2 128, where pad 2 304 had put it under `setarch -R` (2 096 and 2 128), and none of the
   release machine's 160; the Windows machine's two in stage 1 entered at 2 352 and 2 368, another
   binary's band. `--perf default`'s five events do not name it; P3.8 can add a load-store event to
   the stack set's `--perf` list (Zen 5 lists `ls_bad_status2.stli_other`, a load's non-forwardable
   conflict with an older store, `ls_stlf` and `de_no_dispatch_per_slot.backend_stalls`).
5. *`fn-16` is not `default` on the x86 machines.* H.3 expected 16-byte function alignment to be
   x86-64's default, but `fn-16`'s code differs: `.text` 688 bytes longer on the Linux machine, the
   same length and the same hot addresses but other bytes on the Windows machine. LLVM aligns cold
   and size-optimized functions below 16 bytes. So the drop rule never fires there, and `fn-16` runs
   as a build of its own.
6. *The method cache thrashes in the reference suite*: 3.18 million evictions among 3.35 million
   misses (95 %; 1 024 direct-mapped slots indexed by class and selector address), while the
   interpreter's loops miss fewer than 110 times. The suite's counts also vary by about 0.05 % run
   to run (tests bound to time or entropy), so they are read as a range.
7. *The release machine's randomization moves whole pages only.* In ten runs the stack pointer's
   offset within 16 KiB (5 367), the `Interpreter`'s (6 304) and `step`'s (13 520) did not change,
   and the semispaces stayed at one offset from a 2 MiB boundary. So H.1's option (a), randomization
   as the reading of data placement, reads nothing below a page there; the shifts and offsets do. On
   Linux the stack moves within a page (above).
8. *One codegen unit makes the Linux machine's interpreter 23 to 27 % faster* (data from two
   sessions of one round; the code set above), with 9 % fewer instructions. That is inlining across
   the crates' former units, a build setting rather than placement. No default changes here (H.11);
   it is a candidate for P3.11's reading and for a later milestone's levers, as M7's LTO was. On the
   release machine `cgu-1` is 4 to 7 % faster, on the Windows machine — the same processor as the
   Linux machine's — 1 to 7 % (`Plain` 5 to 7 %, `loop` 0 to 3 %): the Linux target's sixteen units
   cost what the Windows target's do not, which bears on P3.5's first remainder (the interpreter
   faster on Windows than its clock explains).
9. *The Windows clock sampler wrote no line in the smoke run.* PowerShell reads
   `[Console]::Out.WriteLine('{0} {1}' -f $t, $x)` as two arguments of `WriteLine`, the format given
   one value, and the loop stopped on a FormatError before its first line, its standard error
   discarded. Fixed in 0e232f99: the format stands in parentheses, the sampler's errors go to a file
   beside its samples, and the driver logs a command whose sampler gave none. Tested there for eight
   seconds (15 samples of 128 instances); the clock set ran again with it (finding 10).
10. *The Windows sampler's instances run across both processor groups*: `0,0` to `0,127`, so a load
    at affinity bit k shows on `0,k` or `0,64+k`. In the rerun the loads of `best`, `slice0`,
    `slice2` and `slice3` ran on `0,70`, `0,64`, `0,96` and `0,112`, in group 1, because `start
    /affinity` gives a process either group (P3.1's finding 2); `slice1` and the short probe's
    `best` ran in group 0. Group 1's processors read 5 002 to 5 033 MHz there, and processor 6 of
    group 0 read 5 293. So a placement's clock is read where the load ran, its group taken from the
    instance, and H.2's `best` is the best-ranked processor of whichever group Windows chose. P3.9
    reads the instance with each clock.

**The holds, recalibrated** from the smoke runs by H.7's model (a bracketed run its execution and a
reading, a command the driver's two readings, a variant's rounds its smoke round repeated, a bench
of one configuration its fixed part and warm-ups once; the benches' settling beyond one reading,
which a busy machine lengthened, left out; a hold's floor, the builds' check and on the x86 machines
the probe's short form, 39 s, beside them), each split by `--only` where it reaches 57 minutes
(P3.4's rule):

| machine | hold | `run SET`, `--only` where a set is split | minutes |
|---|---:|---|---:|
| the administrator's Linux machine | 1 | `clock --only probe` (the probe on ten placements; the warm test and `clock-gaps` run under the default EPP alone, D58: 8 minutes more), `code --only interp,suite` | 36 |
| | 2 | `code --only tx_costs,family_costs,smt` | 43 |
| | 3 | `pinned-V5` | 45 |
| | 4 | `stack1`, `stack2 --stage1 DIR`, `stack2-chase` | 48 |
| | 5 | `data-counts`, `data-layout`, `data-random` | 52 |
| | 6 | `code2 --code-from DIR` | 53 |
| | 7, 8 | set A at boost (D59, question 5): `A --only A.sched_costs,A.family_costs,A.tx_costs,A.tm_costs,A.commit_clock,A.gc_costs` and `A --only A.level0_costs` (P3.2's H3 and H4) | 24, 39 |
| the administrator's Windows machine | 1 | `clock` (the probe, the warm test), `data-counts`, `data-layout`, `data-random` | 48 |
| | 2 | `code --only interp,suite` | 35 |
| | 3 | `code --only tx_costs,family_costs,smt` | 46 |
| | 4 | `pinned-V4 --only interp,suite`, `pinned-V3` | 50 |
| | 5 | `pinned-V4 --only arm` (D59, question 6; three rounds) | 39 |
| | 6 | `stack1`, `stack2 --stage1 DIR`, `stack2-chase` | 46 |
| | 7, 8 | `code2 --code-from DIR --only interp`, then `--only suite` | 40, 20 |
| the release machine | 1 | `clock` (the warm test; the probe's loads), `code --only interp,suite` | 36 |
| | 2 | `code --only tx_costs,family_costs` | 30 |
| | 3 | `stack1`, `stack2 --stage1 DIR`, `stack2-chase` (the warm rule at 0.3 s) | 52 |
| | 4 | `data-counts`, `data-layout`, `data-random` | 38 |
| | 5 | `code2 --code-from DIR` | 52 |

So eight holds on the Linux machine (H.7's six and D59's two), about 5.7 hours at EPP `performance`;
eight on the Windows machine, about 5.4 hours and its warm-up's share; five on the release machine,
about 3.5 hours with a warm-up of 0.3 s. H.7 projected six, five and four. Its model held, but the
code set's first session reaches 57 minutes on every machine with its rows on five builds, and the
Windows machine's second session does too, by a minute with its floor; D59's rows add the Windows
machine's hold 5 and the Linux machine's holds 7 and 8. The Linux machine's figures carry `perf
stat` around every doit of the code, stack and data sets, the cost within the rounds' spread
(Verification).

**What P3.8 to P3.10 need.**
- The follow-up's commit S′ is the kit's merge on main (H.7's D.1). Each machine clones a bundle of
  it and runs `python3 tools/platform_study.py run SET --out DIR --lock FILE --builds DIR` per hold.
  The x86 machines' first run is `code --expect-default d74747c7` (Linux) or `code --map
  --expect-default 6cdc79213214ccf4` (Windows); the release machine's is `--expect-default
  0f84688a`. A set without `--runs` runs its own rounds, and `--only` splits a set (the table
  above). `--stage1 DIR` (stack2) and `--code-from DIR` (code2) read the earlier hold's records.
- On the Linux machine every run of the code, stack and data sets takes `--perf default`; for
  finding 4 the stack set can take an explicit list instead. The state read at every hold names EPP
  and `perf_event_paranoid`, as D58 asks.
- On the Windows machine the code and pinned sets take `--map` (the hot functions' offsets from the
  linker's map). Only a build of 0e232f99 or later has the clock sampler that writes its lines
  (finding 9).
- On the release machine and the Windows machine the warm rule applies from the second hold on
  (H.7). The first hold's warm test sets `--warm-ms N`. At 0.3 s the doits of the release machine's
  holds 3 to 5 take about 6, 4 and 4 minutes more (included above); the Windows machine's warm-up is
  its own warm test's to set (not included).
- A script given to a remote shell on its standard input must be written before the background job
  starts: a job started with `&` reads `/dev/null` (the slice's first Linux start ran an empty
  script). This is the counterpart of P3.1's note on `&&`.

**What the slice changed.** The measuring feature `placement` in `mt-platform`, `mt-heap`,
`mt-interp` and `manytalk` (in no default build), `platform_costs` and the benches' support, the
doit runners of `tx_costs` and `family_costs`, `tools/machine.py`, `tools/platform_study.py` with
its tests, `scripts/check.sh`'s clippy step, ADR-007's note, these notes and the CHANGELOG's line.
The `docs/maintain/development.md` rows went to the integrator. No shipped behaviour, no default and no
baseline check changed: the default `manytalk` is S's on all three machines. This record stays
Proposed.

## Implementation notes of slice P3.10 (WS-P3, 2026-11-03 and 2026-11-04)

Slice WS-P3.10 measured the amendment's follow-up on the release machine, H.10's row, measuring
only (D54): no code changed. The numbers are in `crates/mt-conformance/benches/RESULTS.md`'s
subsection "The release machine" under "The platform study (ADR-025): placement"; the run records —
one `runs.jsonl` a driver run, every bench's output, the suites' results files and reports beside
them — stay in the slice's scratch directory on the release machine (E).

**What ran.** S′ 5fbd77b1 (H.7's D.1), the slice's worktree detached at it. Every build before the
first hold, by the driver's own functions (20:28 to 20:30 on 2026-11-03, 112 s; P3.7's finding 3
did not recur): the worktree's and `p00`'s `manytalk` S's byte for byte (`0f84688a…`, checked again
by the driver's `--expect-default` at every hold with a default build), the nine other builds of
H.3 and the measuring build, every tree's image main's (`469685d6…bfe8`). Then seven holds under
the measuring lock, 3 h 55 min of it (20:32 to 00:45 CET), the longest 49.7 minutes, every command
exiting 0: h1 the clock set (the probe, the warm test); h2 and h3 the code set's first session
(`interp` and the suite; `tx_costs` and `family_costs`); h4 the stack's two stages; h5 the chase at
D.6's sizes and the data sets; h6 and h7 the code set's second session (`interp`; the suite). The
floors read 2.10 to 4.25 %, under the release machine's 5 %; the 46 suite runs each passed 1 726 of
1 817 tests and skipped 91.

**Departures**, each recorded in the slice's plan and progress files:
1. *The code set out of hold 1, one warm rule for both its sessions* (the integrator's ruling before
   hold 1, a departure from H.7's "from the second hold"): H.7 put the code set in each machine's
   first hold and the warm rule from the second, and P3.7's table split the release machine's code
   set over holds 1 and 2, so its sessions would have run under different rules. Hold 1 ran the
   clock set alone; its warm test fixed the warm-up at 0.3 s (no ramp reached a row beyond 0.2 s),
   and every later hold ran every doit under it. The default rows are compared with P3.4's two
   unwarmed sessions through the warm test's measured difference on the same rows (RESULTS.md).
2. *Seven holds, not P3.7's five*: one by departure 1, one by splitting the second session by
   `--only` (departure 3); `stack2-chase` ran first in the data's hold, not in the stack's, which
   re-projected from hold 2's actual times at about 58 minutes with it, over P3.4's 57.
3. *Two attempts void.* Hold 3's first attempt began quiet at 21:17:31; from about 21:19 macOS's
   XProtect Remediator scans (two processes at about 90 % each, `trustd` at about 46 %) held the Mac
   at 5 to 16 %, and the slice stopped the driver by its pid at 21:22:08 (4.6 minutes of the lock;
   the driver stopped its command's tree and released the lock); the hold ran again from scratch at
   21:26:48, quiet. Hold 6's first attempt (`code2` whole) found its first `interp` runs at 91 and
   97 s, not the 84 of P3.7's model — the warm-up's 0.3 s over 32 doits a run among the
   difference —, which re-projected it at about 58 minutes; stopped at 23:46:53 (4.0 minutes), the
   session ran as two holds split by `--only` (P3.4's rule). Neither void attempt's records are
   read.
4. *The clock*: the administrator took no `powermetrics` reading during the slice's holds (the
   integrator, on the slice's message at hold 1's start), so the amendment's reading of 12:55 stands
   as the release machine's clock (H.2); the probe's loads are read against it.
5. *The worktree detached at S′, and a scratch wrapper around each hold* (P3.4's departures 4 and
   5): the wrapper waited outside the lock until the lock was free, no `rustc` or `cargo` process
   ran on the Mac and three readings in a row read below 5 %, ran the hold's driver runs back to
   back, bounded the hold to 60 minutes from its first taking of the lock (never reached) and held
   idle sleep off with `caffeinate -w` on its own pid.

**Findings**, none acted on (the follow-up measures only; the integrator: no extra measuring here,
P3.11 reads them):
1. *A reshuffle of identical code moves the M4's image-level rows by 3 to 6 %, through the hot
   functions' addresses.* `meta-1`, which moves `step::<Plain>` and `send_at::<Plain>`, runs the six
   short `interp` rows 2.9 to 5.2 % slower than `default`, `Plain` 1.3 %, the suite 2.2 %,
   `family_costs`' rows 3.3 to 6.3 %; `meta-2`, whose code differs but whose hot functions sit where
   `default`'s do, runs within −0.8 to +0.8 % (h2) and −0.7 to +2.5 % (h6, both executors).
   `default`'s own two sessions differ by 0 to 1.3 %. Under the line's pin the same reshuffle
   (`line-meta-1` over `fn-128`) moves the rows by −2.7 to +1.5 %, all but `Plain` within
   `fn-128`'s sessions' −1.6 to +1.5 %: data for question 3 (Q4).
2. *The strongest pin costs on the M4*: `line-all` (`__text` 2.29 times `default`'s) runs the
   `interp` rows 5.2 to 11.9 % slower over both sessions and executors, `garbage` 1.8 to 2.9 %, the
   suite 6.6 %. Functions on 32 bytes run the short rows 1.9 to 2.8 % slower; on the line's 128
   bytes within −1.1 to +1.4 %.
3. *One codegen unit makes the M4's interpreter 2.4 to 8.0 % faster* (`cgu-1` over both sessions
   and executors, `garbage` 0 to 1.8 % slower), the suite 4.0 %, `family_costs`' rows 5.8 to
   12.6 %, `tx_costs`' empty transaction and `Plain` 4.4 and 5.5 %, its `__text` 11.4 % smaller:
   code generation, as P3.7's finding 8 read it on the Linux machine at 23 to 27 %.
4. *Two stack placements slow a series in every run.* At a pad of 2 304 bytes `object` on one worker
   takes 1.90 times its time (722 to 725 ms against 381, stage 1 1.907), the reference executor's
   not; at 1 792 bytes `Plain` under the reference executor 1.083 times (3 244 to 3 297 ms), on one
   worker not. 2 304 bytes is P3.7's Zen 5 band (its finding 4); the `Interpreter` lies on the same
   stack 3 384 bytes above the loop's entry at that pad. Single runs move too at pads of 1 664 to
   2 304 bytes — in stage 2 two of five `Plain` reference runs at 2 304 bytes 1.75 and 1.78 times,
   two `object` reference runs at 1 664 bytes 1.22 and 1.24 —, though randomization moves whole
   pages only here, so a pad is one offset in its page every run: those depend on more than it.
5. *Data placement moves the M4's rows little*: the virtual shifts and the real offsets move every
   row by at most 1.5 % but `Plain` (the reference executor 0.8 to 3.2 % slower, one worker 0.2 to
   1.9 % faster); the shifts change which of the cache's slots collide (`send` 0 or 2 evictions),
   the offsets none; macOS's own placement puts each semispace on a 2 MiB boundary.
6. *The third session agrees with P3.4's*: corrected by the warm test, the default `interp` rows
   lie within −1.6 to +0.9 % of P3.4's t under the reference executor and −2.1 to +0.6 % on one
   worker, the suite at 0.997 and 1.000, `tx_costs`' two rows at 0.989 and 0.991; `family_costs`'
   rows, uncorrected, 0.964 to 1.025.
7. *The clock and the method cache*: the probe's loads 1.334 ns after 0.1 s, 6.02 cycles at the
   administrator's 4 512 MHz, and the warm test's unwarmed `loop` and `send` 1.3 and 0.9 % slower,
   as a ramp of about 0.1 s would make them. Under the warm rule the cache's hits carry the
   warm-up's own sends (some 58 000 a doit), while its misses and evictions repeat run to run as
   Found 1 has them; the suite's misses ranged 3.35 to 3.64 million over nine runs, 95 % of them
   evictions.
8. *A hold that begins quiet can still be disturbed* by the Mac's own scans (departure 3; P3.4's
   finding 6 saw `mediaanalysisd` and `IntelligencePlatform`): the wrapper's pre-wait guards only
   the start, the driver's settling and the benches' repeats the rest, which a scan of minutes
   outlasts.

**What the slice changed.** RESULTS.md's subsection and these notes; no code, no default, no check.
This record stays Proposed.

## Implementation notes of slice P3.8 (WS-P3, 2026-11-03 and 2026-11-04)

Slice WS-P3.8 measured the placement follow-up on the administrator's Linux machine (H.1 to H.7; the
administrator's decisions D58 and D59, question 3 open) and wrote its subsection of
`crates/mt-conformance/benches/RESULTS.md`, "The platform study (ADR-025): placement" → "The
administrator's Linux machine"; it changed no code (D54). The numbers are in that subsection; these
notes say what ran, how it departed from slice P3.7's plan, and what was found. Every figure is
data, never a check (D39).

**What ran.** S' (5fbd77b1, the kit's merge, H.7's D.1) from a `git bundle`, the clone's `HEAD`
checked; rustc 1.99.1 (58cf8f9c3 2026-10-13), the administrator's `stable`. Before the first hold
the driver itself built every build of the holds (`run SET --no-hold --no-clock-probe
--floor-readings 0`, its `--only` naming no command, for `clock`, `code`, `pinned-V5` and `stack1`):
the default `manytalk` — the checkout's and `p00`'s — is S's `d74747c7…` byte for byte
(`--expect-default`), every image main's `469685d6…bfe8`, and every build P3.7's smoke build of the
same name on this machine byte for byte. Then nine holds back to back, 2026-11-03 20:35 to
2026-11-04 02:35, each one or more driver runs under the work directory's lock, started detached
(`setsid nohup timeout 3600`) and followed by its pid: h1 the probe on ten placements and the code
set's first session on `interp` and the suite, h2 its other benches, h3 V5 pinned, h4 the stack's
two stages, h5 the chase at D.6's sizes, the cache's counts and the data's shifts and offsets, h6
the code set's second session on `interp`, h7 randomization and the second session's suite, h8 and
h9 set A at boost (D59). Before and after every hold the slice read D58's settings — EPP
`performance` on all 128 CPUs, `kernel.perf_event_paranoid` 2 — and the boot time: the same each
time, no reboot (up since 2026-11-02 07:53). Every floor read 0.00 to 0.03 % (single readings at
most 0.96 %), no command or bench run was repeated or kept marked for a reading, every command
exited 0.

**Departures**, the first three the slice's within the brief's rules, the fourth the integrator's:
1. *Nine holds, not P3.7's eight.* In a hold a doit whose clock reads below 95 % of the short
   probe's peak is repeated once (`--clock-peak`, H.2; the `Bracketer` of `platform_costs` and
   `level0_costs`), but P3.7's smoke ran `--tries 1`, so neither its records nor the recalibrated
   table carry those repeats; 12 to 29 % of the smoke's `platform_costs` doits read so. Projected
   with them (one more run of the section's mean for each), the data hold came to 60 minutes and
   `code2` to 62, so both were split by `--only` before they started (P3.4's rule): `data-random`
   joined `code2 --only code2.suite` in h7, `code2 --only code2.interp` took h6, the chase moved to
   h5. The holds then ran at or up to five minutes under their projections (the table in the
   subsection).
2. *The stack sets' events.* `stack1`, `stack2` and `stack2-chase` counted `cycles:u`,
   `instructions:u`, `ls_bad_status2.stli_other:u`, `ls_stlf:u` and
   `de_no_dispatch_per_slot.backend_stalls:u` (`--perf` with that list) — cycles, instructions and
   P3.7's finding 4's three events —, five events within the five counters the NMI watchdog leaves
   (both this list and `--perf default`'s counted 100.00 % of the time before the first hold); the
   code, pinned and data sets ran `--perf default`, the clock set and set A none, as the study's
   sessions ran them.
3. *A login during h1* rewrote the work directory's hold list (the split of departure 1) at about
   20:40 — beyond following the pid. h1 had read its own parts at its start; no reading of h1 was
   marked.
4. *h9 under `--clock-peak 1`* (the integrator's ruling, 2026-11-04 01:58, on the slice's question):
   with the short probe's peak, `level0_costs`' `Bracketer` would have repeated most of its
   15-worker runs (finding 2), and h9 — one command, which `--only` cannot split — projected at 55
   to 60 minutes. So h9 kept H.7's short probe and read every doit's clock, but marked none for it:
   the boost session repeats nothing for the clock, as the study's H4 and h8 did not.

**Findings**, none fixed here (the round measures only), each for the integrator:
1. *At EPP `performance` the clock is the core's, not the machine's.* The probe reads slice 0's
   cores at 5 435 to 5 438 MHz, slice 7's at 5 157 and slices 1 to 6 at 5 048 to 5 110 — where
   `amd_pstate_prefcore_ranking` puts slice 0's cores first, slice 7's next and the rest last (166)
   —, 6.00 to 6.02 cycles a load everywhere. A doit's main thread runs on slice 0 unless the
   scheduler moves it, which it does in a share of the runs, up to 7 % slower: of `interp`'s 2 230
   timed runs in h1 and h3 to h7, 325 (14.6 %) read below 95 % of the peak and were repeated, and
   123 (5.5 %) stayed so and are in their rows' medians, marked — the allocating rows most
   (`garbage`'s 69 % and 44 %, `object`'s 26 % and 9 %), `Plain`'s never. The user-space cycles
   `perf stat` counts separate the clock from placement: the subsection gives every ratio in both.
2. *`--clock-peak` judges a doit by its main thread's core*, which fits a one-thread doit alone. At
   15 workers worker 0 parks while the others run, and its core reads an idle clock: h8's 15-worker
   doits read down to 1 221 MHz, 141 of `sched_costs`' 223 doits below 95 % of the peak (that bench
   repeats nothing). A bench that brackets its doits (`level0_costs`) would repeat such runs for a
   clock that is not theirs (departure 4). A kit matter, for the integrator. And P3.7's recalibrated
   holds leave the repeats out (departure 1): on this machine they lengthened the holds of
   `platform_costs`' doits by up to a quarter; the other two machines read no doit's clock.
3. *The stack's slow band is a fixed offset of the loop's entry within its page.* P3.7's finding 4
   reproduced in both stages and every round: under `setarch -R` pad 2 304 (2 176 for `Plain` on one
   worker) slows every row by 1.22 to 1.52, its loop entered at page offsets 2 048 to 2 112 under
   both executors, where neither the method cache's nor the `Interpreter`'s page offsets agree
   between them (1 984 and 2 496, 2 832 and 2 816 for `loop`). The instructions are the same and the
   back end stalls 4.1 dispatch slots a cycle against 2.9, but `ls_bad_status2.stli_other` (a load's
   non-forwardable conflict with an older store) and `ls_stlf` count the same as at pad 0: the stall
   is not the store-to-load conflict those events count. With randomization on a run lands there by
   chance and makes the run-to-run range's top: 7 of `data-layout`'s 432 runs entered at 2 016 to
   2 128, six of them 1.21 to 1.48 times their configuration's median, and 3 of `data-random`'s 96,
   1.20 to 1.23 times — under `setarch -R` the same rows' rounds lay within 0.97 to 1.05 of each
   other (but one, 1.107). Other events the PMU lists (`ls_misal_loads.ma4k`, the L1d's and the
   TLB's) may name it.
4. *Each kind of placement moves the interpreter's rows by a few per cent on this machine*: code by
   0.905 to 1.057 of `default` over both sessions (0.934 to 1.068 in cycles), the extremes of the
   first session both reshuffles of identical code (`meta-1`, `meta-2`), at the same instructions;
   data by 0.942 to 1.064 (shifts and offsets alike, the method cache's counts unmoved); the stack
   by 0.903 to 1.087 beside its one band — each about as far as the code set's two sessions apart on
   `default` (1.000 to 1.062). The line's pin under a reshuffle (`line-meta-1` over `fn-64`) stayed
   within 0.993 to 1.045 (Q4's data). One codegen unit (`cgu-1`) is not placement: 0.715 to 0.822
   (`garbage` 0.92 to 0.96) with 5 to 9 % fewer instructions (P3.7's finding 8), in both sessions.
5. *V5 holds over two layouts*: `znver5` 0.885 to 0.982 of the default code generation and
   `x86-64-v3` 0.866 to 0.978 at `fn-64` and `line-meta-1` (`garbage` 0.996 to 1.007; `x86-64-v3`'s
   `Float` at `line-meta-1` 1.120), the suite 0.909 and 0.938, 0.884 and 0.886; set beside each
   row's code range (finding 4) by P3.11 (Q2).
6. *The default rows at boost are the integrator's H22 again*: 0.97 to 1.05 of H22's, 0.75 to 0.88
   of the study's two sessions at the default EPP.
7. *The 16 MiB chase is two-valued run by run* (about 11.3 or 13 ns a load): all five runs at 0
   bytes read the lower, four of five at 1 280 and three of five at 2 560 the higher.
8. *Set A at boost* (D59): each bench's time columns ran at a median of 0.767 to 0.924 of the
   study's t over its two sessions at the default EPP — `level0_costs` 0.780 (none of its doits
   repeated for the clock, departure 4), `tm_costs` 0.767 (its first table), `tx_costs` 0.796,
   `family_costs` 0.813, `gc_costs` 0.825, `sched_costs` 0.832, `commit_clock` 0.924 (its rates
   inverted) —, slower at boost only `family_costs`' parks (1.15 and 1.32 times the study's µs per
   member at 1 and 15 workers), its conflict recovery at windows 0 and 16 (1.06 and 1.08) and one of
   `commit_clock`'s no-tick rates; so the ramp (the amendment's method finding) reached nearly every
   category at the default EPP.

## Implementation notes of slice P3.9 (WS-P3, 2026-11-03 and 2026-11-04)

Slice WS-P3.9 measured the amendment "placement" on the administrator's Windows machine at S′ (main
5fbd77b1, the kit's merge), measuring only (D54): no code changed. The numbers are in
`crates/mt-conformance/benches/RESULTS.md`'s subsection "The administrator's Windows machine" under
"The platform study (ADR-025): placement"; the run records — a directory for each part of each hold,
every bench's output, the sampler's samples and the suites' results files beside them — stay in the
slice's scratch directory on the release machine (E), every `token=` redacted on the machine.

**The preparation** (2026-11-03, 20:26 to 20:36, data, no hold). D.1: a `git bundle` of the slice's
branch through the machine's share, cloned into the work directory, its `HEAD` set to S′; the
toolchain the account's `stable` through the checkout's `rust-toolchain.toml`, rustc 1.99.1 as the
driver checked at every part (P3.3's finding 1 holds); every build the plan runs made before the
first hold by the driver itself (`run SET --only no-such-command --no-hold --no-clock-probe`): the
code set's ten trees with the linker's map, V4's and V3's pinned trees, the measuring build and the
checkout. The default build's code sections `6cdc7921…8a98`, S's, on the tree `p00` and on the
checkout (`--expect-default 6cdc79213214ccf4`: the same); the fifteen images `469685d6…bfe8`,
main's; every build's code digest as P3.7's smoke run read it on this machine.

**What ran.** Ten holds back to back from 2026-11-03 20:37 to 2026-11-04 03:22, 6 h 33 min of
them in 6 h 45 min, one at a time under the work directory's `MEASURING`, each one job of its parts
started detached through WMI: H1 the clock (the probe, the warm test) and the data (the counts, the
shifts and offsets, randomization); H2 and H3 the code set's first session (`interp` and the suite;
`tx_costs` and `family_costs`); H4 V4's pinned `interp` and suite (refused at its start) and the
code set's `smt` pair; H4b V4's pinned rows again, as a retry; H5 D59's rows of the arm; H6 the
stack's stage 1 and the chase at the three sizes; H7 stage 2 and V3; H8 and H9 the code set's
second session (`interp` under both executors; the suite). Every command exited 0, every hold
ended within its 60 minutes (H1 8 s inside), the parts' floors read 0.38 to 0.78 %, and 415 of the
benches' 2 130 timed runs were kept marked (19.5 %, finding 9). ProBalance was off before every
hold and its log names nothing in any hold's window; the link held and the machine did not
reboot. The default build checked S's in every part that ran it.

**Departures**, each recorded in the slice's plan and progress files:

1. *Ten holds, not P3.7's eight.* H1 ran 25 % over P3.7's model (60 minutes against 48: the
   benches' repeats of runs read at 1 % or more, and 1.2 to 2.6 minutes of floor, builds' check and
   short probe a part); re-projected with H1's factors, P3.7's holds 3, 4 and 6 reached 57 minutes,
   so by the brief's rule they were split by `--only` before they started: `smt`'s pair moved beside
   V4's rows (H4), V3 beside the stack's stage 2 (H7), stage 2 a hold after stage 1 (H6, H7). H4's
   V4 part, refused at its start (finding 2), ran again as H4b.
2. *A hold of several parts.* A hold is one job started through WMI, its parts back to back, each a
   driver invocation under the work directory's lock as one process tree limited to what was left
   of the hold's 3 600 s.
3. *A refused part retries once inside its hold* (from H4b on; the integrator's approval,
   2026-11-03 23:31): should the driver end a part "not quiet" — its floor's median at 1 % or more —
   the job waits for three readings under 1 % in a row (`tools/machine.py cpu`, at most 300 s) and
   runs the part once more with the driver's `--no-build` into `PART.retry`, the binaries and images
   those the first try checked minutes before, the floor still read before the timed runs and the
   hold's 3 600 s still binding it. Why: the driver rewrites every build's image right before the
   floor (finding 2), and a retry that rewrote them again would meet the same burst. H4b's V4 part
   ran so (its first try refused at a floor of 1.00 %; three quiet readings after 73 s).
4. *A hold followed on the share.* From H1's 25th minute on, the holds were followed by their
   records' marker on the share — a file test every 2 s on the release machine — instead of by a
   `Wait-Process` in a PowerShell started on the machine every few minutes, whose start could reach
   a bracket's reading.
5. *The smt part kept as run* (the integrator, 2026-11-03 23:27): H4's `code --only smt` ran while
   the machine's background read 1 to 3 %, 25 of its 32 timed runs kept marked; no rerun.

**Findings**, none acted on (the round measures only):

1. *The holds run about 25 % over P3.7's model here*: the benches repeat the runs the machine's
   background marks, and each part spends 1.2 to 2.6 minutes on its floor, builds' check and the
   probe's short form, about a minute in P3.7's model. P3.4's rule of 57 projected minutes leaves
   too little room here: H1, projected at 48 minutes, ended 8 s inside its 60.
2. *The driver reads a part's floor right after rewriting its builds' images* (the integrator's
   ruling, 2026-11-03 23:27: a finding about the driver's order, rebuild then floor). Each part
   rebuilds every build's image (`manytalk build`, 12.8 MB written; two of V4's builds commit 4 GiB
   on the way) and takes its ten floor readings at once: H1's data-random waited from 21:23:16 to
   21:25:05 for its first reading under 1 % (1.1 to 2.3 % until then), H4's V4 part was refused at a
   median of 1.08 % (its first reading under 1 % 22 s after the builds) and H4b's first try at a
   median of 1.00 %. The machine's background stood near 1 % that evening (an application of the
   administrator's its largest share, read at 23:22; the integrator told the administrator), so the
   rebuild's burst decided it. Not this slice's to fix; the in-hold retry with `--no-build`
   (departure 3) went around it.
3. *The clock is the processor's, and `best` is a mask.* A single-threaded load runs at 5.27 to 5.30
   GHz on group 0's rank-15 processors (6 to 8; 1.131 ns a chase load) and at 4.97 to 5.03 GHz on
   every other processor read, rank 0 or 7 in either group (1.198 to 1.207 ns): 6 % apart, 6.0
   cycles a load wherever the load stayed on one processor. An unpinned load ran on the rank-15
   processors in every probe. `start /affinity 40` names processor 6 of whichever group Windows
   gives the process, so H.2's `best` ran on processor 70, rank 0, in seven of the fifteen short
   probes. For P3.11: a mask under `start /affinity` (`smt`'s pairs, V2's placements) lands in group
   0 (processors 0 and 1 for `smt`, rank 11, a clock the probe did not read) or in group 1 (64 and
   65, rank 0, about 5.0 GHz), while the probe's unpinned load ran on the 5.3 GHz processors (where
   an unpinned `manytalk run` lands was not read).
4. *No ramp here* (H.2's expectation holds): the warm test reads a warm-up of 3 s over none at 0.995
   to 1.019 on every row, and the probe's first 0.1 s samples take each load's own time; the
   sampler's "ramp to 95 % of the peak" (0.04 to 2.2 s) is the scatter of its 0.5 s readings.
5. *On this machine `line-meta-1` keeps `send_at::<Plain>` where `fn-64` has it but not
   `step::<Plain>`*, which it moves by 5 312 bytes (page offset 1 856 to 3 072, both on 64-byte
   lines; `zeroed-line-meta-1` against `zeroed-fn-64` by 6 080), as P3.7's smoke records show too;
   P3.7's verification says the pinned builds keep both hot functions at `fn-64`'s addresses on the
   x86 machines. The line pins where each function starts within a line, not where the layout puts
   it: Q4's test (`line-meta-1` against `fn-64`) compares two layouts of the dispatch loop here.
6. *A stack band at 2 352 to 2 464 bytes into a page slows the interpreter 11 to 57 %.* Every run of
   stages 1 and 2 that entered the loop at 2 352 or 2 368 took 1.11 to 1.57 times its row's median
   (eight of eight, six of the ten series), at 2 400 the `loop` and `object` rows 1.13 to 1.28 and
   `Float` 1.04 to 1.08, at 2 464 one `Plain` run 1.20; the offsets beside them read 0.97 to 1.00,
   every other offset up to 1.13 (one run). P3.7's smoke run met the same offsets. Windows' draw at
   pad 0 never reaches the band: the loop's entry took 126 of the 128 16-byte positions of a 2 KiB
   window (3 344 to 4 095 and 0 to 1 280) in H1's 544 runs of the measuring build. No counter opens
   without elevation (H.9), so the mechanism is not measured here; a load's 4 KiB alias with an
   older store, P3.7's candidate for Linux's band, fits one this narrow.
7. *The reference suite's cache counts are bimodal*: misses 3.40 million in six of seven runs and
   3.69 million in one, the evictions with them, clears and collections always the same (P3.7's
   finding 6 saw 0.05 % in the hits; here the modes are 8.5 % apart in the misses).
8. *The rollback of 10 001 undo entries is bimodal by process*: 78 to 107 µs in ten of its twelve
   runs in H5 and 25.3 µs in two (`zeroed-fn-64`'s second and third rounds; its first 81.4), each
   value a median of 15 rollbacks in one process — for P3.5's item 4, whose remainder (3.81) rests
   on the slow mode.
9. *The machine's background rose to about 1 % from 23:00* on 2026-11-03 (an application of the
   administrator's its largest share): H4b kept 88 of its 162 timed runs marked, H6 112 of 394,
   against 76 of 638 in H1; the marked values stand in the tables, as the protocol says (the
   integrator).
10. *The code's layout moves three `interp` rows beyond the sessions' spread here* (0.979 to 1.026):
    `Plain` runs 1 to 6 % under `default` on every other build in both sessions — `default` the
    slowest of the ten, `tx_costs`' own `Plain` path likewise —, the garbage loop 5 to 9 % over on
    `fn-32`, `fn-64`, `fn-128` and `line-meta-1`, `Float` 2 to 4 % over on five builds; the data's
    shifts and offsets (0.971 to 1.033) and randomization (0.969 to 1.065) stay of the rounds' size.
    For question 3 (Q4): `meta-1` moves `Plain` 5.8 % from `default`, whose sessions agree, and
    under the pin `line-meta-1` still moves it 3.6 % from `fn-64`, whose sessions are 0.7 % apart —
    with finding 5's caveat that the pin moves `step::<Plain>` itself here.
11. *V4 and V3 hold at both layouts here*: `zeroed-semispaces` over the default 0.50 to 0.92 on
    `interp` and 0.83 to 0.84 on the reference suite at `fn-64` and at `line-meta-1`, D59's rows
    0.77 to 0.90, the layout's own move 0.98 to 1.04; the 1 ms timer 1.068 at 63 workers and 1.011
    at 15 at `fn-64` (P3.3's 1.063 and 1.002). Q2's reading against the default build's code spread
    is P3.11's.

**What the slice changed.** RESULTS.md's subsection "The administrator's Windows machine" and these
notes; no code, no default, no check. The work directory stays on the machine (its trees, builds and
run records); nothing of the slice runs there and no lock is left. This record stays Proposed.

## Implementation notes of slice P3.11 (WS-P3, 2026-11-04)

Slice WS-P3.11 analysed the placement follow-up, H.10's row, on main 1c1d669d (the three machines'
subsections merged), documents only: no code, no measurement, no hold, no remote machine. Its tables
are `crates/mt-conformance/benches/RESULTS.md`'s subsection "The three machines compared" under "The
platform study (ADR-025): placement" and the comparison section's update at its end, "At boost, and
against placement" (H.8, H.10), P3.5's tables standing. Every number there and here is computed from
the three subsections' t (lo–hi) and ratios or, where they print none, from the run records (E) —
the stack runs' reports, the data sets' configurations, the integrator's H22 and H23 —, by the
slice's scratch scripts, kept with the records outside the repository. The follow-up decides nothing
(D54, H.11): these notes answer Q1 to Q3, give question 3's data for the administrator and collect
the follow-up's open findings. M, L and W are the release machine, the administrator's Linux machine
and the administrator's Windows machine.

**The answers (H.1).**

- **Q1, how far placement alone moves a row** (the subsection's two Q1 tables and its table of the
  other rows). Each kind moves an `interp` row by a few per cent on every machine, about as far as
  the machine's own sessions and runs differ: code M 0.987 to 1.119 (`line-all` the top; 0.987 to
  1.052 without it), L 0.905 to 1.057, W 0.939 to 1.091; data M 0.981 to 1.032, L 0.942 to 1.064, W
  0.971 to 1.033; the stack beside its band, stage 2's medians, M 0.993 to 1.018, L 0.905 to 1.068,
  W 0.984 to 1.018 — against `default`'s sessions M 0.987 to 1.000, L 0.984 to 1.062, W 0.994 to
  1.022 and randomization's runs M 0.988 to 1.058, L 0.939 to 1.229, W 0.969 to 1.065. One codegen
  unit is code generation, not placement: L 0.715 to 0.964, M 0.920 to 1.018, W 0.955 to 1.024. The
  reference suite moves 1.000 to 1.066 (M, `line-all`), 0.983 to 1.021 (L) and 0.980 to 1.000 (W);
  the SMT yields' difference (1.28 on L at boost, 1.16 on W) is not the layouts' (each moved 2 % at
  most), as H.6 had asked. Beside these, **the stack band**, the larger kind (the subsection's band
  table): the loop entered at certain offsets in its stack page runs 1.07 to 1.90 times slower in
  every run there on M (entries 2 392, 2 840 to 2 872 and 3 048 in a 16 KiB page, row by row), 1.11
  to 1.52 on every row on L (2 016 to 2 112, under `setarch -R`) and 1.04 to 1.57 on W (2 352 to
  2 464, row by row); M's randomization moves whole pages, so a build is in the band in every run or
  in none, L's lands one run in about 37 there by chance, W's window at pad 0 misses it.
- **Q2, which factors and variant parts survive placement** (Q2's table, the V5 and V4 tables). With
  the Linux machine at boost, P survives on every row but `garbage` and `Plain` (1.13 and 1.24,
  within the two machines' ranges); O survives on `Float`, `Array`, `garbage`, `Plain` on one
  worker, the reference suite, `tx_costs`' `Plain` and empty transaction and G.5's program at one
  worker, not on `loop`, `send`, `SmallInteger` and `object` (matched 0.95 to 1.03: the same time on
  both systems) nor on `Plain` under the reference executor; W / M survives on every row. The
  matched factors lie within 8 % of t, inside the widened ranges. By H.1's rule V4 survives on every
  row it ran but the rollback of 10 001 undo entries (bimodal by process); V3 at 63 workers (1.068),
  not at 15 (1.011); V5's `znver5` on four of its nine rows (`loop`, `send`, `SmallInteger`, the
  suite) and `x86-64-v3` on six (and `object`, `Plain`), neither on `Float`, `Array` or `garbage`,
  where the code set's own builds move the row as far. Inside the band no factor below the band's
  size survives; the factors are read beside it, where the default builds' medians lie.
- **Q3, which of P3.5's remainders placement explains** (the update's last table). None is
  placement. Item 1, the interpreter on Windows: **beyond placement** — at boost O's remainder after
  the clock (1.02) and the arm reads 0.81 to 0.92, matched 0.82 to 0.92, and `garbage` and `Plain`
  join it at 0.86 to 0.93; with both machines at one codegen unit O reads 1.26 to 1.42 on the same
  rows, so the remainder's sign follows the Linux target's sixteen codegen units (P3.7's finding 8),
  a build setting. Item 2, `Float`: **beyond placement**, 1.47 and 1.50 at boost, matched 1.49 to
  1.58. Item 7, the suites: P3.5's 1.22 was the ramp's clock; at boost the reference suite's
  remainder reads 0.93 (0.91–0.95), **beyond placement** below 1 with item 1; at 15 workers 1.17,
  beyond, the arm unpriced there (0.96 with the reference suite's arm); at the machine's default
  1.10, **within placement**. Item 8, Linux's parallel executor: **the ramp** — at EPP `performance`
  the 15-worker suite takes 0.985 of the reference executor's time, the other machines' 1.007, the
  remainder 0.98 **within placement**.
- **The clock and the re-reading at boost** (H.2, H.8; the subsection's clock table, the update's
  first tables). The best cores load from L1 in 6.0 cycles on all three machines; the Linux
  machine's slice 0 runs at 1.21 times the release machine's clock and 1.02 (1.02–1.03) times the
  Windows machine's rank-15 processors, O's clock part at boost in place of P3.5's 0.77, which was
  the Linux ramp. The ramp reaches 1.16 to 1.32 on the one-core rows and 1.02 to 1.31 on 54 of set
  A's 60 rows (D59, question 5): P was an upper and O a lower bound there, as H.8 has it; at boost P
  reads 1.13 to 1.55 on the interpreter's rows and O 0.97 to 1.04 on its simple loops. Neither x86
  machine has one clock: their cores differ by 6 to 8 % (L's L3 slices, W's ranks), which a doit
  pays when the scheduler moves it. P3.5's item 3 is the arm at boost: V4's pinned builds over its
  rows (D59, question 6) leave 0.87 to 1.03 on twelve of them, the failed future's typed
  reconstruction 1.32.

**Q4's data for the administrator (question 3)** — the reshuffles' spread under the default code
generation against under the line's pin, beside the session spreads, `interp` on the reference
executor (each value the range over the eight rows; the subsections' Q4 tables, the x86 machines'
pinned variants' tables for the second hold of the pin):

| | the release machine | the administrator's Linux machine | the administrator's Windows machine |
|---|---|---|---|
| the line's build | `fn-128` | `fn-64` | `fn-64` |
| the reshuffles under the default code generation: `meta-1`; `meta-2` over `default` | 0.996 to 1.052; 0.992 to 1.017 | 0.921 to 1.026; 0.948 to 1.056 | 0.942 to 1.016; 0.980 to 1.024 |
| `default`'s sessions, second over first | 0.987 to 1.000 | 0.984 to 1.062 | 0.994 to 1.022 |
| the reshuffle under the pin: `line-meta-1` over the line's build | 0.973 to 1.015 | 0.993 to 1.045 (h1); 0.954 to 1.018 (h3) | 0.988 to 1.036 (H2); 0.988 to 1.025 (H4b) |
| the line's build's sessions, second over first (its spread over the three holds that ran it) | 0.984 to 1.015 | 0.968 to 1.035 (1.022 to 1.059) | 0.979 to 1.007 (1.007 to 1.021) |
| the rows where `meta-1` leaves `default`'s session spread, by row | all eight (six by 2.9 to 5.2 %) | `loop`, `garbage` by 4.9 and 7.9 %; `send`, `object`, `Array` by 0.1 to 1.8 points | `Plain` by 5.8 % against 0.0; `garbage` by 0.2 points |
| the rows where `line-meta-1` leaves the line's build's session spread, by row | `Plain` (2.7 % against 1.6), and by 0.3 to 0.6 points `loop`, `object`, `Array`, `garbage` | against the three holds `Float` alone (4.3 % in h3 against 2.6); against two sessions also `object` and `Array` | six rows, `send`, `SmallInteger`, `Float` and `Array` in both holds, `garbage` and `Plain` in H2: 1.1 to 3.6 % against the line's build's 0.7 to 1.8 % over three holds |
| the hot functions under the pin (`line-meta-1` against the line's build) | `send_at::<Plain>` kept, `step::<Plain>` moved by 5 888 bytes | both kept | `send_at::<Plain>` kept, `step::<Plain>` moved by 5 312 bytes |

**The rule's outcome**, question 3's own: (b) if `line-meta-1` stays within the line's build's
session spread on every machine where `meta-1` leaves `default`'s, (d) if no pin holds. `meta-1`
leaves `default`'s session spread on all three machines, and on none does `line-meta-1` stay within
the line's build's on every row — the release machine fails on `Plain`, the Linux machine on `Float`
(and, against its two code-set sessions alone, on `object` and `Array`), the Windows machine on six
rows, four of them in both holds. So (b)'s condition is not met, and by the rule as written no pin
holds: **(d)**. For the administrator beside it: the pin narrows the reshuffle on every machine (its
largest move 2.7 % against `meta-1`'s 5.2 % on the release machine, 4.6 % against 7.9 % on the Linux
machine, 3.6 % against 5.8 % on the Windows machine); on the Linux machine its moves change sign
between its two holds (`Array` 1.045 and 0.954) and stay within the line's build's three holds on
seven of eight rows, while on the Windows machine five rows keep one direction in both holds,
`line-meta-1` the slower.

**What the pin tests.** `line-meta-1` keeps `send_at::<Plain>` where the line's build has it but
moves `step::<Plain>`, the dispatch loop, on the release machine (by 5 888 bytes, page offset 9 216
to 3 328 in 16 KiB; P3.10's table of builds) and on the Windows machine (by 5 312 bytes, 1 856 to
3 072; P3.9's finding 5); on the Linux machine it keeps both. So on the release and the Windows
machines the pinned reshuffle compares two line-aligned places of the dispatch loop itself: it tests
whether aligning every function to the line makes the dispatch loop's place immaterial — which the
Windows machine's rows deny there —, not whether the pin keeps the hot code where it was. Only on
the Linux machine does it test a reshuffle of the rest with both hot functions in place. A pin that
holds the hot functions' addresses (H.3's option (c), a symbol order) was not run. Question 3 is the
administrator's; nothing here decides it.

**The follow-up's open findings, collected** (recorded for the integrator, none fixed; the earlier
slices' notes stand as they are, and corrections are made here):

1. *`--clock-peak` judges a multi-worker doit by its main thread's core* (P3.8's finding 2): at 15
   workers worker 0 parks while the others run, so its core reads an idle clock (down to 1 221 MHz
   in h8, 141 of `sched_costs`' 223 doits below 95 % of the peak); a bracketing bench would repeat
   such runs for a clock that is not theirs. The integrator ruled `--clock-peak 1` for h9 (P3.8's
   departure 4), so the Linux set A at boost repeated nothing for the clock. A kit matter (P3.8):
   the check fits a one-thread doit alone.
2. *The driver rewrites a part's images, then reads its floor at once* (P3.9's finding 2): each part
   rebuilds every build's image (12.8 MB written, two of V4's builds committing 4 GiB) and takes its
   ten floor readings right after; on the Windows machine the burst refused two parts at 1.08 and
   1.00 % and kept data-random's first reading above 1 % for nearly two minutes. P3.9's in-hold
   retry with `--no-build` went around it; the order — rebuild, then floor — is the driver's.
3. *The holds ran about 25 % over P3.7's model* (P3.9's finding 1, P3.8's departure 1): the model
   left out the benches' repeats — the runs the Windows machine's background marked, the doits the
   Linux clock check repeated (12 to 29 % of the smoke's `platform_costs` doits would have read so)
   — and put a part's floor, builds' check and short probe at about a minute where they took 1.2 to
   2.6. The 57-minute rule (P3.4's) left too little room: the Windows machine's H1, projected at 48
   minutes, ended 8 s inside its 60, and both x86 slices split holds by `--only`.
4. *P3.7's verification sentence "the pinned builds keep it: `line-meta-1`'s hot functions sit at
   `fn-64`'s addresses on the x86 machines"* holds for the Linux machine alone: on the Windows
   machine `line-meta-1` moves `step::<Plain>` by 5 312 bytes (`zeroed-line-meta-1` against
   `zeroed-fn-64` by 6 080), as P3.7's own smoke records show (P3.9's finding 5); on the release
   machine it moves it too (P3.10's table). Read: "the pinned builds keep `send_at::<Plain>` at the
   line build's address on every machine, and `step::<Plain>` on the Linux machine alone".
5. *The stack band's mechanism.* What is known: on the Linux machine the slow runs execute the same
   instructions with the same L1i, branch and op-cache misses (P3.7's finding 4) and as many
   non-forwardable store-to-load conflicts (`ls_bad_status2.stli_other`) and forwards (`ls_stlf`) as
   at pad 0, while the back end stalls 4.1 dispatch slots a cycle against 2.9 (P3.8's finding 3);
   the slow offset follows neither the method cache's nor the `Interpreter`'s page offsets there.
   What stays open: the stall's cause, and whether the release and the Windows machines'
   row-dependent bands, with edges 16 bytes wide, are the same effect. What could name it on the
   Linux machine: the stack sets once more with other events of its PMU in `--perf`'s list — P3.8's
   finding 3 names `ls_misal_loads.ma4k`, the L1d's and the TLB's —, five at a time beside the NMI
   watchdog's counter (P3.7's departure 6); it would take `kernel.perf_event_paranoid` 2 again, the
   administrator's setting under D58, to be restored after the follow-up, and a hold there. The
   release and the Windows machines count nothing without elevation (H.9). Nothing is proposed here.
6. *The reference suite's cache counts take two modes* (P3.9's finding 7): misses 3.40 million in
   six of seven runs on the Windows machine and 3.69 million in one, the evictions with them, the
   clears and collections always the same; the release machine's ranged 3.35 to 3.64 million over
   nine runs (P3.10's finding 7), P3.7's finding 6 saw 0.05 % in the hits. Tests bound to time or
   entropy take other paths; the suite's counts are a range, its two modes 8.5 % apart.
7. *The rollback of 10 001 undo entries takes two modes by process* (P3.9's finding 8, P3.5's item
   4): 78 to 107 µs in ten of the Windows machine's twelve runs and 25.3 µs in two (each a median of
   15 rollbacks in one process). At boost the slow mode reads O 3.80 against the Linux machine's
   24.45 µs, the fast mode about 1.03: P3.5's remainder 3.81 rests on what decides the mode, which
   no part priced; V4's ratio on it (0.279 and 0.976) is that, not the arm.
8. *The 16 MiB chase is two-valued run to run* on the Linux machine (P3.8's finding 7): about 11.3
   or 13 ns a load, all five runs at 0 bytes of environment the lower, four of five at 1 280 and
   three of five at 2 560 the higher, its medians 1.167 and 1.128 of 0 bytes' so; the 32 MiB chase,
   which the study read 8 % apart at the sizes there (H.5), stayed within 2 %. Whether the
   environment's size or chance picks the mode is not separated; the chase's buffer is the bench's
   own allocation, randomization on.
9. *The release machine's own scans inside a hold* (P3.10's finding 8, departure 3): XProtect
   Remediator's scans held the Mac at 5 to 16 % from two minutes into h3's first attempt, which the
   slice voided; the wrapper's pre-wait guards a hold's start only, and the driver's settling and
   the benches' repeats are outlasted by a scan of minutes (P3.4's finding 6 saw two other system
   processes).
10. *The analysis's own*: item 1's remainder follows the codegen-unit setting rather than placement
    (Q3 above; P3.7's finding 8 named it a candidate), a lever for a later milestone's decision on
    builds, not this round's (D54); and the clock part of a multi-worker row is not one number on
    either x86 machine (their cores differ by 6 to 8 %), so the remainders of the 15-worker and
    default suites carry a clock range of 0.95 to 1.09.

**What the three subsections leave inconsistent** (recorded; the subsections stand):

1. The Linux subsection's code ranges ("the placement builds' range") and stage 2's "range of the
   ratios" leave out `default`'s own 1, where H.1 and the other two subsections include it (its
   `Plain` first session reads 1.006 to 1.052, its `send` on one worker in stage 2 1.013 to 1.241);
   the comparison reads them again with 1.
2. Stage 2's ranges: the Linux subsection's include D.6's sizes, the release machine's row table
   lists the four pads alone (its stage-2 table's own range includes the sizes), the Windows machine
   ran no sizes; the comparison uses the pads alone.
3. The session spread reads second over first on the release and the Windows machines and higher
   over lower on the Linux machine; randomization reads a percentage on the release machine and a
   run-to-run range on the x86 machines; the comparison prints second over first and the range
   everywhere.
4. The stack's ratios: over the series' pad-0 median on the release and the Linux machines, over the
   row's median in its stage on the Windows machine (its pad 0 a random draw, P3.9's reading); the
   band table keeps each.
5. P3.8's finding 3 (and the Linux subsection's data paragraph) reads the band's runs in
   `data-layout` as "1.21 to 1.48 times their configuration's median": over each configuration's own
   median of three the records give 1.22 to 1.44 (one run at 2 016 1.06), 1.21 to 1.48 over the
   row's `default` median.

**What the slice changed.** RESULTS.md's subsection "The three machines compared" under the
placement section, in place of its placeholder, and the comparison section's update at its end;
these notes; the roadmap's bullet of the platform study (the follow-up's analysis done); the
CHANGELOG's line. No code, no check and no other section changed; this record stays Proposed, its
acceptance and question 3 the administrator's.

## The administrator's decisions at the close (D60, 2026-11-04)

The administrator, after the follow-up's report: "Thank you. We can close ADR-025 then. What should
we carry forward for the next round? I suggest: zeroing out the pages on Windows and compiling the
interpreter in one unit. We should leave the stack alignment out for the moment and revert on these
optimizations when the JIT compiler arrives. What else do you suggest? You may also clean up all
machines."

- **This record is accepted as built**, with its amendment "placement" and the departures recorded
  in its slices' notes (P3.1 to P3.11). The study and its follow-up measured; nothing shipped.
- **Carried forward to the next round**, each a design of that round's, measured there:
  - *The heap's zeroed semispaces on Windows* (V4; F.4's lever 4): the interpreter's loops at 0.51
    to 0.91 of the default's time and the reference suite at 0.82 in the study, 0.50 to 0.92 and
    0.83 to 0.84 over both layouts in the follow-up. Its price is ADR-024 B.6's reason for the arm:
    4 GiB of commit per process at once, which a test binary building images on every hardware
    thread can exhaust. The round's design settles it: zeroed semispaces for the `manytalk` binary
    alone, or memory committed as the allocator advances, so that no access pays the arm's check.
  - *The interpreter compiled in one codegen unit* (P3.7's finding 8; the follow-up's `cgu-1`):
    the `interp` rows but `garbage` at 0.72 to 0.82 of the default's time on the administrator's
    Linux machine (`garbage` 0.92 to 0.96), 0.92 to 0.98 on the release machine (`garbage` 1.00 to
    1.02) and 0.96 to 1.02 on the administrator's Windows machine; measured there as the whole build
    in one unit and as the interpreter's crate alone.
- **The stack band** (H.5; the follow-up's subsections and P3.11's notes) **is left out for now**:
  no further measurement of its mechanism.
- **These optimizations are revisited when a JIT compiler arrives.**
- **The amendment's question 3** (pinned placement as the measuring rule; its data in P3.11's notes,
  its rule giving (d)) goes to the next round's design, its default (a) applying until then.
- **Question 3 decided (D61, the same day)**: the administrator, "We should leave x86-64-v3 to
  specific builds and not release this as baseline. I agree to all other suggestions you made." —
  (d): every baseline row with a reshuffle's range beside it, each change the next round carries
  measured over two code layouts. The same decision leaves `x86-64-v3` (V5) to specific builds, not
  the released baseline, and gives the next round the integrator's further candidates: the segment
  heap on Windows, a high-resolution timer for the runtime's own timed waits there, a larger or
  two-way method cache, and the measuring kit's three findings fixed.
- **Clean-up**: the study's work directories on both x86 machines, the share's transfer folders and
  the slices' worktrees and branches are removed; the run records stay in the slices' scratch
  directories on the release machine (E).
