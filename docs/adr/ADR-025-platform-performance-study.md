# ADR-025: The platform performance study — one measurement set on three machines, measuring only

Status: Proposed (2026-11-02). Written in a design round between M8 and M9 by the owner's decision
D54, a round that measures and ships nothing. The owner settled the Linux machine's toolchain, the
status of a timing on either machine and the reading of both before it was written ("Decided before
this record"); its two open questions decided by the owner the same day (D55, "Owner decisions" at
the end). It decides the questions the study answers and what counts as explained, the measurement
set, its variants, the protocol on each machine, where the results live and the slices. Date:
2026-11-02. Spec: §34.4 (each cost measured separately), §27 (the scheduler; blocking services on
their own facility), §29.1 (collection against live heap, roots and workers); ADR-021 E (the §34.4
baseline and its method), ADR-022 G.2 and J rows 2 and 10 (the measurement rules, the warm checks,
the machine line), ADR-024 B.6, B.8, F and its notes of slices N1.1 to N2.1 and K11, CONTRIBUTING.md
"The release" item 1; roadmap decisions D39 (the checks bind the release machine), D52 (the platform
crate), D53 and D54.

## Context

**The owner's question** (2026-11-02 13:17): "Next, I would like to look into the performance
differences between the Windows and the Mac build. For this purpose, I suggest to do a Linux build
on similar hardware first to evaluate processor specific aspects and then turn back to Windows to
evaluate OS specific aspects. What do you think?" The integrator's answer: the same processor
under Linux is the pivot — it shares the Windows build's hardware and x86-64 code generation and
the Mac build's code paths, the runtime's platform code being split `cfg(unix)`/`cfg(windows)` with
no macOS-only arm —, so Mac against Linux shows mostly the processor's share and Linux against
Windows the operating system's; one fixed measurement set run identically on all three; two cheap
Windows-only experiments (the timer resolution raised for the process; `--workers` 15, 63 and 127
for the processor groups); a measuring round only. 13:27: "There is a separate Linux machine
available for you [...] (sorry, no mount this time). The hardware on this machine differs only in
the amount and type of RAM installed. The Windows machine stays available at the same time (still
accessible via mount and ssh, but the link is currently slower). I agree to a measuring only round
and we'll decide on builds and what learnings to carry over to the next relase later on." That is
D54.

**Decided before this record** (the owner, 2026-11-02):

1. *The Linux machine's toolchain* (13:33: "Rust has been intalled on [the Linux machine] now. Both
   machines are otherwise idel and at your disposition."). rustup 1.29.2 in the owner's default
   places; its `stable` is rustc 1.99.1 (58cf8f9c3 2026-10-13), the Mac's, with clippy and
   rustfmt, which `rust-toolchain.toml` selects; crates.io is reachable. Agents never change the
   owner's rustup (no update, toolchain, component, override or default); every command puts
   `~/.cargo/bin` first on `PATH` and sets `RUSTUP_AUTO_INSTALL=0`, `CARGO_HOME` inside the work
   directory.
2. *A timing's status* (13:33). Both machines are idle but for this round's work, and inside the
   integrator's announced holds a timing on either is a measurement. On the Windows machine this
   replaces, for the round, "a timing taken there is data, never a measurement". The release
   machine's checks alone bind (D39).
3. *Reading and changing* (13:36): "Both machines are bare metal and you may read anything your
   need, but please ask before changing any configurations." The integrator read both at 13:37
   (the table below); every configuration change is the owner's to approve (C.2, question 1).
4. *The Linux machine's memory* (13:40): "Memory configuration on Linux is actually 7 x 128GB at
   6400 MT/s".

**The three machines** (the repository's records and the integrator's readings of 13:37):

| | the release machine | the owner's Linux machine | the owner's Windows machine |
|---|---|---|---|
| processor | Apple M4 Max (`Mac16,6`): 12 performance and 4 efficiency cores | AMD Ryzen Threadripper PRO 9985WX: 64 cores, 128 logical CPUs (cpu N and N+64 one core's two threads), 8 L3 slices of 32 MB (cpus 8k–8k+7 with 64+8k–64+8k+7), one NUMA node | the same processor; 128 logical processors in two processor groups of 64 |
| memory | 128 GB | 7 × 128 GB registered DDR5 at 6400 MT/s, one module on 7 of the 8 channels: about 0.78 of the Windows machine's peak bandwidth | 8 × 32 GB DDR5 at 7200 MT/s (rated 4800), one module on each of the 8 channels |
| system | macOS 27.2 (26B123); 16 KiB pages | Ubuntu 26.04.1 LTS, kernel 7.0 (`HZ` 1000, `NO_HZ_FULL`, `PREEMPT_DYNAMIC` lazy), bare metal, clocksource tsc; amd-pstate-epp, governor powersave, EPP balance_performance, boost on; transparent huge pages `madvise`; the default mitigations (Enhanced/Automatic IBRS, STIBP always on, SRSO reduced speculation); `perf_event_paranoid` 4; 4 KiB pages | Windows 11 Pro 10.0.26300, German display language; a hypervisor present — virtualization-based security with HVCI running, so the kernel runs as Hyper-V's root partition; Defender's real-time protection on; power plan High performance, core parking off; 4 KiB pages |
| default workers (`available_parallelism` − 1) | 15 | 127 | 63 (one group's 64) |
| toolchain | rustc 1.99.1 | rustc 1.99.1, the owner's `stable` | rustc 1.99.1, the work directory's override |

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
  the hand-off within a core, within an L3 slice and across slices, SMT — since the owner's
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
it answers the owner's two aspects with a stated remainder rather than a story.

### B. The measurement set

**B.1 Reuse first.** The seven §34.4 benches (`crates/mt-conformance/benches`, `docs/development.md`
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
| `smt` | the owner's addition D56, on both x86 machines (on macOS not applicable: no SMT, no core affinity): (i) `interp`'s monomorphic send loop through `manytalk run` under the reference executor, (ii) a pure integer loop in Rust, (iii) the chase over a working set past an L3 slice, (iv) a streaming read, each (A) alone on a core, its sibling idle, (B) twice on one core's two hardware threads, (C) twice on two cores of one L3 slice, placements from `topology`; the interpreter's loop beside a sibling running (iii), and one running (iv) | per-copy time and total throughput; the SMT yield, throughput (B) / (A), and the per-thread slowdown, time (B) / (A), per workload class; (C) the core-against-core reference (S5) |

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

**C.2 Optional configuration experiments**, each only with the owner's approval (question 1), the
owner changing the setting and restoring it, each a session of its own between default sessions,
last in P3.3:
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
experiments by default. *Recommended: (a)*, the optional ones as the owner decides: each variant is
a run option or a feature of a few lines, runs only the rows it can move and prices a part A.3
needs — without V1 and V4, O could not tell the groups and ManyTalk's own arm from the system.

### D. The protocol per machine

- **D.1 The same commit and toolchain.** The study's commit S is the kit's merge on main, carried
  to each machine as a `git bundle` (to the Linux machine by `scp`, to the Windows machine through
  its share), the clone's `HEAD` checked against S. rustc 1.99.1 (58cf8f9c3 2026-10-13) is checked
  before each build and recorded; on Linux it is the owner's `stable`, and should it move, the arm
  stops and asks. The release profile as shipped; the benches in the bench profile. Each machine
  builds its image from S's corpus, and the three images are compared by SHA-256 (the Windows
  machine's was the Mac's byte for byte).
- **D.2 Builds compared on one machine** (the variants): each from a `git archive` of S in a
  directory of its own, sources and targets at paths of the same length (CONTRIBUTING.md), the
  builds alternating run by run.
- **D.3 Workers named**: every run names `--workers` or the reference executor; each machine's
  default (15, 127, 63) is a row of its own.
- **D.4 Quiet**: the owner's rule, total CPU below 5 % over two seconds, each system's reading
  through `tools/machine.py cpu` (`top`'s second sample on the Mac, two `/proc/stat` samples on
  Linux, `GetSystemTimes` summed over the groups on Windows). Every run is bracketed; a run read at
  5 % or more is repeated once and kept marked when both tries read so. On 128 hardware threads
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
  (ADR-025): the release machine", "…: the owner's Linux machine", "…: the owner's Windows machine"
  and "…: the three machines compared". No heading names the §34.4 baseline, so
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
| WS-P3.1, the kit | the release machine; a smoke run of each set on both x86 machines, data | M | `benches/platform_costs.rs` (new) and its `[[bench]]` entry; `benches/support/mod.rs` (Found 4); `tools/platform_study.py` (new) and its tests; `tools/machine.py`'s `topology` and its tests (WS-N's file); the feature `timer-period` (`mt-platform`, `manytalk`, the bench) and the feature `zeroed-semispaces` (`mt-heap`'s `space.rs`, WS-A's file), each a separate commit; ADR-007's note (Amendments); the CHANGELOG; rows for `docs/development.md` to the integrator | this record merged, defaults applying |
| WS-P3.2, Linux | the owner's Linux machine | M | RESULTS.md's Linux section; its notes | P3.1 merged |
| WS-P3.3, Windows | the owner's Windows machine | M | RESULTS.md's Windows section; its notes; O1 to O3 last, if approved | P3.1 merged |
| WS-P3.4, the Mac | the release machine | S | RESULTS.md's Mac section; its notes | P3.1 merged |
| WS-P3.5, the analysis | the release machine, documents only | S | RESULTS.md's comparison; the answers in ADR-025; `docs/architecture.md`'s sentence on the sections; the roadmap and the CHANGELOG | P3.2 to P3.4 merged |

`scripts/check.sh` already lints both features: its clippy steps for the Windows targets run
`--all-features`, and macOS compiles neither arm. The default build compiles neither feature, so
the kit changes no runtime code that ships (P3.1 checks the image's hash and the suites' counts).

**F.3 The order.** P3.1 first; then P3.2 and P3.3 side by side, each machine's holds one at a time
in the integrator's windows; P3.4 beside them whenever the Mac is quiet; P3.5 last. About eight
holds on each x86 machine (sets A to C in two sessions, the additions, the variants) and four on
the Mac. P3.2 to P3.4 change no code and only their own sections, which the integrator merges in
any order; a finding that needs code goes to the integrator, not into the slice.

**F.4 What P3.5 hands the owner**: the decomposition table (A.2, A.3), the answers to S1–S6, and
the levers the numbers name with their measured effect — the timer request, the workers over both
groups and the default worker count, the x86 builds' code-generation level, the heap's Windows
arm, huge pages — for the owner's decision on builds after the round (D54). It decides none.

### G. What the round does not do

Nothing ships: no default, archive or check changes, and no feature is on by default. No finding
is fixed in the round: it is recorded, reported and left to the integrator. No Linux version is
built (M10's). No configuration changes but those the owner approves and restores (C.2). No host
name, alias or account appears in anything committed.

## Consequences

- The owner gets each category's cost on three machines in absolute terms, its ratio split into
  the processor's and the system's share with the memory's apart, each part with its remainder and
  spread, and the levers' measured effects for the decision on builds.
- From the kit's merge on, `tools/baseline_check.py` answers "re-measure" on main, as every change
  to `*.rs` does (ADR-022 G.6); the next release re-measures its baseline anyway, and nothing the
  study measures is a check (D39).
- The benches' brackets hold on Linux from the kit on, and `machine.py` describes any machine's
  topology.
- Two measuring features stay in the tree, compiled into no archive.
- The Windows machine's measuring status is the round's; afterwards its rules stand as they were.

## Alternatives

- *Windows against the Mac alone*: the processor and the system stay unseparated; the owner's
  proposal is the pivot.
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

*Both decided by the owner on 2026-11-02 (D55, "Owner decisions" below).*

1. **The optional configuration experiments** (C.2): O1, VBS with HVCI off for one session; O2, a
   Defender exclusion of the work directory for one session; O3, a session-wide 1 ms timer, only on
   V3's outcome — each changed and restored by the owner, last in P3.3. *Default and
   recommendation*: none for the round's answers. If the owner wants one, O1 after P3.3's default
   sessions: the hypervisor's share is the one part of the Windows share nothing else separates.
   O2 only if the `process` rows leave a gap the rest does not explain; O3 only on V3's outcome.
2. **The quiet rule on 128 hardware threads** (D.4): (a) 5 % as it stands, which about six busy
   threads pass; (b) 5 % for a hold to begin, and a run read more than 0.8 % — one busy thread of
   128 — above the hold's idle floor repeated as a marked run is; (c) a flat 0.625 %, the Mac's 5 %
   of 16 hardware threads scaled to 128. *Default and recommendation: (b)*: it keeps the owner's
   definition and holds the two big machines to about the background the Mac's rule allows (0.8 of
   a thread), without failing on Windows' own idle floor.

The choices left to the owner's taste stand as proposed: the stream letter `WS-P3` and the
sections' headings.

## Owner decisions (D55, 2026-11-02)

The owner answered both questions (15:30): "Please consider either machine (Windows / Linux) as
quite below 1% CPU. I am not sure about the system wide 1 ms timer on windows. We should consider
standard installations. However, we may later still do A/B tests for Hyper-Visor influence and add
specific notes on what can still be optimized on specific platforms. Maybe we'll have first hints
out of this test."

1. **The configuration experiments** (question 1; C.2): none in this round. Both machines are
   measured as standard installations — the Windows machine with its hypervisor,
   virtualization-based security and HVCI, Defender's real-time protection and the system's timer as
   they are. O3, a session-wide timer, is dropped; O1 (VBS and HVCI off) and O2 (a Defender
   exclusion) are left to a later A/B test of the hypervisor's influence, which the owner may still
   ask for. V3, our own process's timer request, stays: it changes no configuration, and a shipped
   build could make the same request on a standard installation. P3.5 reports what the round hints
   about the hypervisor's share — the wake, the timers, process start — and notes per platform what
   could still be optimized.
2. **The quiet rule on the two x86 machines** (question 2; D.4): quiet means total CPU below 1 %
   (the integrator reads the owner's "quite" as "quiet"), about 1.3 of 128 hardware threads, in
   place of 5 %, for a hold to begin and for every run; a run read at 1 % or more is repeated once
   and kept marked when both tries read so. The hold's idle floor (ten readings) and every reading
   in busy threads are still recorded. The release machine keeps its 5 %.

## The owner's addition (D56, 2026-11-02)

The owner added a test to the round (15:48): "We should also consider some test to distinguish
timings on hyper-threading vs. real cores." The integrator recorded it as D56; slice WS-P3.1
builds it into the kit:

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
the owner's decisions D55 (15:30) and D56 (15:48), each part in commits of its own: the benches'
readings on Linux (Found 4); `tools/machine.py topology`; the bench `platform_costs`; the measuring
feature `timer-period` with ADR-007's note (Amendments); the measuring feature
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
  the owner's 5 %; the header names it when given); and `image::Cli::run` grows a doit's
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
  numbering: on the owner's Linux machine 64 cores of two threads (cpu N and N + 64), eight L3
  slices of 32 MiB (`0-7,64-71` to `56-63,120-127`), one group — `pair-smt` `0,64`,
  `pair-slice` `0-1`, `pair-cross` `0,8`, `w15-smt` `0-7,64-71`, `w63-smt` `0-31,64-95` —; on the
  owner's Windows machine a core's two threads next to each other, eight L3 slices of 16 logical
  processors, two groups of 64 — `pair-smt` `0-1`, `w15-cores` group 0 mask `55555555`, `w15-smt`
  mask `ffff`, `w63-smt` mask `ffffffffffffffff`, `w15-spread` and `w63-cores` spanning the
  groups —, the shapes of the tests' stand-ins of the two machines.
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
  is the named setting `QUIET_LIMITS` — 1 % on Linux and Windows, 5 % on macOS, the owner's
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
  `cargo test --workspace --release`: 1 193 passed, 5 ignored, none failed, on the owner's Linux
  machine (117 s) and on the release machine (143 s).

**The smoke runs** (data, never measurements; `--no-hold`, `--runs 1`; each x86 machine from a
clone of a bundle of the branch, its toolchain rustc 1.99.1, the owner's `stable` on Linux and the
work directory's override on Windows). On the owner's Linux machine D.8's first run came first —
the build (9 s), `cargo test --workspace --release`, the image's hash, both suites at 15 workers —
and passed whole, so the Linux arm went on; then each set once:

| set, at 568f67cc | the owner's Linux machine | the owner's Windows machine | the release machine |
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

Probes on the owner's Windows machine (data): the `timer-period` test passed there; 200 sleeps of
1 ms (N2.1's probe) took 3 102 ms under the reference executor and 3 141 ms on one worker with
the default build, 502 and 498 ms with `timer-period`, so Windows grants our own process's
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
   (`not quiet`): the owner's or the integrator's call — what the background is, which the conduct
   rules leave unread, or a limit for Windows (`--quiet-limit` takes one per run; `QUIET_LIMITS`
   is the setting).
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
- On the owner's Linux machine a detached run is `setsid nohup timeout … &` on its own (after `cd
  …;`, not `&&`, or the job is the whole list) with its pid in a file, followed by `tail --pid`.
- On the owner's Windows machine a run is Git Bash by its full path, started through WMI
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

Slice WS-P3.3 measured this record's set on the owner's Windows machine at S (main 1d72e355),
measuring only (D54): no code changed. The numbers are in
`crates/mt-conformance/benches/RESULTS.md`'s section "The platform study (ADR-025): the owner's
Windows machine"; the run records — one `runs.jsonl` a hold, every bench's output and set C's
results files beside it — stay in the round's scratch directory on the release machine (E), every
`token=` redacted on the machine.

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

**The owner's decision** (2026-11-02, 18:55): "ProBalance has been switched off and noteburner has
terminated." D55's 1 % stood (no `--quiet-limit`); the integrator ruled V2 at three rounds, as V1's
on the owner's Linux machine. ProBalance was on during slice P3.1's smoke runs and this slice's
preparation, and off from 18:39:55 for every hold: `prolasso.ini` read `OocOn=false` before each,
and its log names none of the holds' processes (no entry at all in any hold's window).

**What ran.** Twenty holds back to back from 18:57 to 06:02 on 2026-11-03, 10 h 57 min in all, one
at a time under the work directory's `MEASURING`, each started detached through WMI as one process
tree under its limit and followed by its process id, every command exiting 0: session 1 (H01 to H06:
C; the additions; A in two holds by `--only`; B in two), the variants (H07 V3 and H08 V4, five
rounds; H09 to H12 V2, three rounds), the additions at 1 280 and 2 560 bytes (H13, H14), session 2
in the same order (H15 to H20). The holds' floors read 0.29 to 0.60 % (single readings 0.15 to 1.69
%), all under 1 %; the longest hold under the 60 minutes' rule took 44 minutes, and B's
`level0_costs` 79 minutes in each session under the 90-minute grant. During H20 the link to the
machine was down from about 05:00 to 09:08, the owner's Linux machine's at the same time (the cause
on the machines' side): the hold, started detached, ran on to its end, and the machine did not
reboot (its boot time, 2026-11-01, lies before the hold's start).

**Departures**, each recorded in the slice's plan and progress files:

1. *D.5's 60 minutes*: H06 and H20, `level0_costs --only kernels` at nine worker counts and `--runs
   3`, one command whose `--workers` list the driver fixes, held under the integrator's grant of
   2026-11-02 18:15 (a single command the driver cannot split, at most 90 minutes): the hold's limit
   5 600 s and `--limit 5400`.
2. *V2 without its `level0_costs` rows* (`V2.level0_costs-15`, `-63`, `-127`), as V1's are left out
   on the owner's Linux machine: the placements are priced by `family_costs`, `sched_costs`,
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

Slice WS-P3.2 measured this record's sets on the owner's Linux machine and wrote its section of
`crates/mt-conformance/benches/RESULTS.md`, "The platform study (ADR-025): the owner's Linux
machine"; it changed no code (D54). The numbers are in that section; these notes say what ran, how
it departed from the plan, and what was found. Every figure is data, never a check (D39).

**What ran.** D.1 first, without a hold: the clone of S (1d72e355) from a `git bundle`, its `HEAD`
S; rustc 1.99.1 (58cf8f9c3 2026-10-13), the owner's `stable`, which `rust-toolchain.toml` selects;
`cargo build --release -p manytalk` in 9 s from a fresh `CARGO_HOME` and the benches in 4 s; the
image built from S's corpus, 12 810 920 bytes, SHA-256 `469685d6…bfe8`, main's (P3.1's binary on
that machine, `d74747c7…`, byte for byte). Then the slice's plan (calibrated on P3.1's smoke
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
effect for the owner's decision on builds after the round, give the first hints on the
hypervisor's influence the owner asked for with D55, note what each platform could still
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
rows it ran, the range over those rows and, for a headline row, its spread; for the owner's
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
  restored by the owner, as C.2 has it) against the standard installation, on the rows above:
  `process`, `spawn`, `gc_costs --only heap`, the `memory` chase past 64 MiB and set C. C.2's
  expectation stands: the in-cache interpreter loops should not move. O2 (a Defender exclusion of
  the work directory) would take the process start's share apart.

**What can still be optimized, by platform** (from the measured effects above; for the owner):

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
  EPP at `performance` (a configuration change, the owner's, C.2).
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
   soak's 4.25 s a seed) and ADR-024's "Verification on the owner's machine" (the 0.2.0 gate's
   5 h 47 min, its steps' seconds, step 5's 10.43×, 11.09× and 4.81×, `scripts/check.sh` 1 500 s),
   which this record's Context cites. The holds since read, for the suites, 42.1 and 42.9 s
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
notes; `docs/architecture.md`'s sentence on the platform study's sections (F.2); the roadmap's
bullet of the platform study, the analysis done and the round complete; the CHANGELOG's line. No
code, no check and no other section changed; this record stays Proposed, its acceptance the
owner's.
