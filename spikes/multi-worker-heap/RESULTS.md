# Spike `multi-worker-heap` — shared heap across 16 workers, quiescence handshake, work stealing, checkpoint scheduler, allocation-class ledger

Evidence for the two pre-M2 rows of the risk register (`docs/maintain/roadmap.md`): **"Quiescence handshake
latency and correctness"** (target: round trip across 16 busy workers under 50 µs) and **"Race and
exhaustion bullets untestable"** (checkpoint scheduler plus `AllocationClass` ledger on a two-process
toy). Feeds ADR-011, the M2 parallel executor (WS-A2), the `--reference` executor (WS-A) and the
fault-injection rows X-27.6.10-01/02 (WS-D). Date: 2026-10-17. Standard library only (ADR-007);
`#![forbid(unsafe_code)]` — the heap is `AtomicU64` words, see §2.1.

- Machine: Apple M4 Max, 12 P-cores + 4 E-cores (16 hardware threads), 128 GB, macOS 27.0.1;
  rustc/cargo 1.99.1, edition 2024, `--release` (`opt-level = 3`, `codegen-units = 1`). Interactive
  desktop, nothing pinned; the medians were stable across five runs, the p99/max of the 15- and
  16-thread rows moved by up to 3× between runs (OS preemption, §3.2).
- Run from this directory: `cargo test --release` (17 tests, 0.2 s wall; 0.5 s in debug) and
  `cargo run --release` (all benchmarks and the spike-2 demonstration, 16.5 s wall, ≈ 140 s CPU).
- Code (1 388 lines): `src/heap.rs` 444 (shared heap, TLABs, handshake, collector, dispatch loop,
  tests), `src/sched.rs` 327 (spike 2), `src/main.rs` 218 (driver), `src/deque.rs` 197 (Chase–Lev
  deque, injector, pool), `src/graph.rs` 115 (fuzzed graphs with a shadow model), `src/lib.rs` 87
  (header helpers, PRNG, percentiles). Standalone crate (empty `[workspace]` table).

## Summary

| Question | Answer |
|---|---|
| Handshake round trip across 16 busy workers (request → all parked → all resumed) | **1.4 µs / 4.0 µs median** with spinning workers (0.2 / 0.5 µs at 4 workers, 1.0 / 2.8 µs at 8–12). Under the 50 µs target by an order of magnitude at the median. The p99 is **1.0 / 2.9 µs up to 12 workers** and **45 / 66 µs at 16** (max 8.8 / 9.3 ms): with 16 busy threads on 16 hardware threads the tail is the OS preempting one worker, not the protocol. Park/unpark instead of spinning costs **98–136 µs median and 3.5–6.3 ms p99** at 15–16 workers: never park for the handshake itself. |
| Cost of the `attention` poll at every send and backward branch | **Not measurable**: −0.03…+0.08 ns per poll across runs, in a loop running 1.19 G steps/s (0.84 ns/step, two polls per six steps). Against `spikes/flat-loop`'s 4.3 ns/step the bound is < 1 %. |
| TLAB vs global allocator | TLAB bump: **6.7 ns per allocation on 1, 4 and 16 workers** (149 M objects/s per worker, 1.70 G/s aggregate). A single shared `fetch_add` bump pointer: 7.9 ns alone, **95 ns at 4 workers, 1 137 ns at 16** (170× slower than TLABs). A mutex-protected bump: 186 ns at 4, 322 ns at 16. Per-worker TLABs are not an optimisation but a requirement. |
| Stop-the-world collection under load, 16 allocating workers | 18 collections of a **80 MB / 2.0 M-object live set: 65 ms copy (1.23 GB/s, 32 ns per object), request → all parked 4.9 µs median** (16 of 18 rounds within 2–9 µs, two outliers of 244 µs and 2.1 ms). 304 full graph verifications over 36 M objects after every collection in every worker, cross-linked through 64 shared objects, **no mismatch**; the same under `cargo test` with 3–8 workers, spin/yield/park waits and all three allocators, including workers taking managed waits mid-run. |
| Work stealing, 100 k independent tasks spawned from one worker | 10 µs tasks: **12.2–13.5× on 16 threads** (10.2–11.3× on 12), 93.7 % of tasks stolen, 16 failed probes per successful steal. 1 µs tasks: peak **5.8–6.4× at 8 workers**, 4.1× at 16 — a single hot deque with one-task steals saturates; see §3.5. |
| Checkpoint scheduler and ledger | The shape works: a race bullet becomes two four-line scripts with deterministic outcomes for every seed; the same seed replays identically, unconstrained seeds cover both outcomes; a cyclic script is rejected at validation and a program-order deadlock is reported, not hung. Rows X-27.6.10-01 and -02 are two assertions over a ledger footprint and a child record. Pitfalls and what the hook needs are in §5. |

## 1. Risk-register rows and what was built

| Piece | Implementation (all in safe Rust) |
|---|---|
| Heap memory | Two semispaces `Box<[AtomicU64]>` of 25 M words (200 MB) at bases `0x1000_0000_0000` and `+2^36`; a reference is `base + 8·index`; the space of a reference is `offset >> 36`, so no shared "active space" word is read on the access path. Relaxed loads and stores compile to plain `ldr`/`str` on arm64; the handshake's acquire/release edges are the only fences. |
| Object header | ADR-001 two words: H0 = FORMAT (pointers / raw words) ‹‹ 8, CLASS ‹‹ 16, SIZE ‹‹ 40, FORWARDED bit 1 with the forwarding address overlaying H0; H1 = IDENT_HASH from a per-worker xorshift64* stream, tag 0. |
| TLABs | `WorkerHeap { tlab_top, tlab_end }` bump-allocates; refill = one `fetch_add(8 192 words)` on the space's bump pointer (`AllocMode::Tlab`). `GlobalCas` does the `fetch_add` per object, `GlobalMutex` the same under a `Mutex<()>`. |
| Handshake | Per-worker `WorkerSlot` on its own 128-byte line: `attention: AtomicU32` (bit 0 = safepoint requested; other bits would carry cancellation and quiescence), `state: AtomicU32 ∈ {RUNNING, PARKED, IDLE, HELD}`, `mailbox: Mutex<Vec<u64>>` for the roots, the `Thread` for `Park`. Heap-level `leader: AtomicU32` (CAS; the worker whose allocation failed leads, other requesters join as parked workers), `epoch`, `released`. **The slot state is the acknowledgement**: no counters. A worker at a safepoint publishes its roots into the mailbox and stores `PARKED`; a worker in a managed wait (`idle(until)`) publishes once and stores `IDLE`; the leader takes `IDLE` slots to `HELD` by CAS so they cannot wake mid-round, and `wake` is a CAS `IDLE → RUNNING` that spins while `HELD`. Release: clear attention bits, restore `HELD → IDLE`, store `released = epoch`, unpark (Park mode), wait until no slot is `PARKED`, drop leadership. |
| Dispatch loop | `run_loop::<POLL>`: `i := 0. [i < n] whileTrue: [i := self inc: i]` as six operations per iteration over a fixed 8-slot stack, `match`-dispatched; the poll (`attention.load(Relaxed) != 0` → cold call) sits in the send and in the backward jump, as ADR-003 prescribes. |
| Collector | Cheney copy by the leader alone: the leader's roots, the shared roots and every other slot's mailbox are rewritten in place; to-space is scanned; the active space flips. Word-by-word atomic copy (no `memcpy` over atomics). |
| Fuzz graphs | `graph.rs`: per worker, random objects (10 % raw words, else 0–6 slots: 35 % nil, 30 % SmallInteger, 30 % reference to an own root, 5 % reference to one of 64 shared objects), 60 % unrooted garbage, 30 % of roots dropped when 80 k are live; a shadow model with inline words and model indices; `verify` walks everything reachable with a visited map, checks header, hash and every word, the shape as a bijection and the shared objects' contents. The driver polls once per object and never holds an oop in a Rust local across an allocation (ADR-003's open question "collection inside allocation" — the discipline is practicable). |
| Work stealing | `deque.rs`: C11 Chase–Lev (Lê et al. 2013) over a fixed 2^17-slot `AtomicU64` buffer (`push`/`pop` owner-only, `steal` with `Retry`), a `Mutex<VecDeque>` injection queue for outside spawns and overflow, random victim selection with 2N probes, spin when empty, exit when the remaining-task counter hits zero. |
| Checkpoint scheduler, ledger | `sched.rs`, see §5. |

## 2. Handshake and heap numbers

### 2.1 (b) Attention poll in the dispatch loop

20 M iterations, best of 3 per worker, median across workers.

| workers | poll | M steps/s per worker | ns per step | ns per poll |
|---|---|---|---|---|
| 1 | no | 1 191 | 0.84 | — |
| 1 | yes | 1 205 | 0.83 | −0.03 |
| 16 | no | 1 026 | 0.97 | — |
| 16 | yes | 1 031 | 0.97 | −0.02 |

Across the five runs the per-poll delta was −0.05…+0.08 ns (noise). The load of the worker's own,
never-written cache line is off the loop's dependency chain and the branch is never taken; a relaxed
load costs nothing beyond the instruction slot. Note the absolute rate: a frameless six-operation
loop runs five times faster than `flat-loop`'s 235 M steps/s, so this is the regime in which a poll
would show if it showed anywhere (compare `authority-barrier`'s tight loop). Polling a single global
epoch word instead of a per-worker word is the same instruction sequence; the per-worker word is kept
because it also carries cancellation and because the leader writes 15 lines once instead of 15
readers sharing one (no measurable difference either way).

### 2.2 (a) Handshake round trip

Leader = worker 0 requests a round every ~20 µs (3 000 rounds, nothing to copy); the other workers
run the polled dispatch loop. `Spin`: parked workers spin on `released`; `Yield`: `thread::yield_now`;
`Park`: 64 spins then `thread::park`, the leader `unpark`s each after release.

| workers (threads) | wait | request → all parked, µs (median / p99 / max) | request → all resumed, µs (median / p99 / max) |
|---|---|---|---|
| 4 | Spin | 0.2 / 0.3 / 14.5 | 0.5 / 0.8 / 14.9 |
| 4 | Yield | 0.2 / 0.2 / 5.5 | 0.5 / 0.8 / 11.2 |
| 4 | Park | 0.2 / 0.2 / 5.5 | 0.5 / 0.5 / 12.9 |
| 8 | Spin | 1.0 / 2.0 / 10.0 | 2.8 / 4.8 / 12.8 |
| 8 | Yield | 0.9 / 1.0 / 9.3 | 2.6 / 3.5 / 14.2 |
| 8 | Park | 0.8 / 1.5 / 30.8 | **17.5 / 1 546 / 2 729** |
| 12 | Spin | 1.0 / 1.0 / 8.3 | **2.8 / 2.9 / 10.0** |
| 12 | Yield | 1.0 / 1.1 / 14.8 | 2.8 / 6.4 / 67.0 |
| 12 | Park | 1.1 / 16.2 / 32.0 | 28.5 / 2 118 / 3 799 |
| 15 | Spin | 1.1 / 51.2 / 1 349 | 3.5 / 70.3 / 1 351 |
| 15 | Yield | 1.3 / 13.3 / 47.9 | 5.9 / 99.0 / 1 734 |
| 15 | Park | 1.5 / 22.3 / 42.5 | 97.0 / 3 550 / 7 611 |
| 16 | Spin | **1.4 / 45.3 / 8 775** | **4.0 / 66.2 / 9 337** |
| 16 | Yield | 1.3 / 13.4 / 22.8 | 6.3 / 779 / 4 590 |
| 16 | Park | 1.7 / 22.2 / 39.8 | 135.5 / 6 251 / 10 993 |

Across five runs, 16 workers / Spin: median 1.4–1.7 / 4.0–4.9 µs, p99 25–79 / 50–101 µs, max 0.8–8.8 ms;
12 workers / Spin: p99 1.0–1.1 / 2.9–3.0 µs in four runs, 21 / 23 µs in one. Reading:

- The protocol itself costs **~0.1 µs per worker to notice and park** (15 cache-line transfers, each
  worker polls every ~5 ns) and **~1.8 µs for the resume leg** at 8–16 workers (the leader clears 15
  attention words, stores `released`, then scans 15 state words; each worker reacquires its mailbox
  lock once). Both legs are far inside the 50 µs budget.
- **The tail is oversubscription.** Up to 12 busy threads (the P-core count) p99 equals the median.
  At 15 and 16 threads one worker is occasionally descheduled by the OS for tens of µs to several
  ms, and a stop-the-world round is as slow as its slowest participant. This is the
  argument for "N = cores − 1" (or N = P-cores) as the default pool size, and for keeping
  `mt-net`'s blocking-service pool off the worker cores.
- **Parking is 30–100× slower than spinning and has a ms tail**: `unpark` is one syscall per
  thread issued serially by the leader (98–136 µs median for 15 workers, p99 3.5–6.3 ms). At 4
  workers Park looks free only because the round finishes inside the 64-spin budget. `Yield` gives
  the core away and gets it back late (p99 up to 0.8 ms). Workers at a GC safepoint should spin; if
  the leader knows the pause will be long (it can estimate the live set before copying) it may
  announce that and let workers park, hiding the ~100 µs wake-up under a multi-ms pause.

### 2.3 (c) Allocation throughput

500 k objects of 3 slots (40 bytes) per worker, nothing live (a collection costs ~µs).

| workers | allocator | M objects/s per worker (median) | M objects/s aggregate | ns per allocation |
|---|---|---|---|---|
| 1 | TLAB | 149.2 | 147.3 | 6.7 |
| 1 | global `fetch_add` | 126.2 | 125.1 | 7.9 |
| 1 | global mutex | 145.1 | 143.9 | 6.9 |
| 4 | TLAB | 150.2 | 583.0 | 6.7 |
| 4 | global `fetch_add` | 10.6 | 42.2 | 94.5 |
| 4 | global mutex | 5.4 | 21.4 | 186.3 |
| 16 | TLAB | **149.1** | **1 704.6** | **6.7** |
| 16 | global `fetch_add` | 0.9 | 14.1 | **1 136.6** |
| 16 | global mutex | 3.1 | 48.5 | 321.7 |

The TLAB path is a local compare, two header stores, three `nil` stores and one refill every 1 600
objects; it scales perfectly (one run gave 1 225 M/s aggregate at 16 workers — an E-core median —
still 6.9 ns on the median worker). A single contended line is catastrophic: the lock-free
`fetch_add` is *worse* than the mutex at 16 workers because 16 cores spin on one line across two
clusters while the mutex puts most of them to sleep. The same applies to any per-allocation shared
counter — allocation statistics, fault-injection counting (§5.4), ID blocks — all of which must be
per worker.

### 2.4 (d) Collection under load with verification

16 workers allocate 4 M objects each (60 % garbage) while keeping ≤ 80 k own roots alive, 64 shared
objects cross-link the graphs, 200 MB semispaces; after every collection every worker verifies
everything it can reach against its model (behind a barrier, see below), and once more at the end.

| collections | wall | live per collection | objects per collection | request → all parked, µs (median / p99 / max) | copy, ms (median / max) | request → all resumed, ms (median / max) | MB/s copied | ns per object |
|---|---|---|---|---|---|---|---|---|
| 18 | 1.9 s | 80.0 MB | 2 020 533 | **4.9 / 2 124 / 2 124** | **64.9 / 81.5** | 66.5 / 81.5 | 1 233 | 32.1 |

Per round, request → all parked in µs: 3, 7, 4, 5, 244, 4, 8, 8, 4, **2 124**, 5, 4, 4, 5, 4, 9, 4, 4.
Verification: 304 full graph checks over 36.5 M objects, 1.03 M rooted model objects at the end, 270
worker safepoints, no mismatch (run 4: 304 checks / 36.6 M objects; the tests add 3-, 4- and
8-worker runs with all wait modes and allocators, workers taking managed waits every round, and
concurrent requesters).

- **Correctness held everywhere.** Forwarding across 16 mutators' TLABs, references between
  workers' graphs through the shared objects, roots published through mailboxes, idle workers'
  roots relocated while they were held, two collections inside one `grow` batch — the shadow models
  never disagreed with the heap.
- **The pause is the copy, not the handshake**: 65 ms for 80 MB / 2 M objects, single-threaded,
  32 ns per object. `toy-heap`'s `copy_from_slice` collector did 23 ns per object at 1 M three-slot
  objects (40 MB); the difference is the bigger, more random graph plus the word-by-word atomic
  copy. **Parallel copying is the lever**: 15 workers are parked with nothing to do; the classic
  parallel Cheney (each copier takes its own mailbox roots, per-copier to-space TLABs, a CAS on H0
  to install the forwarding pointer — the FORWARDED bit and overlay are already there) would bring
  the 80 MB pause to the ~5–8 ms range. Not needed for the M2 exit criterion, but it is the
  number to beat before anything latency-sensitive runs on the image.
- **Non-polling stretches stretch everyone's handshake — measured.** Two earlier configurations of
  the same benchmark: with a per-root coin flip in `drop_roots` (0.4 ms without a poll, 10 % of a
  worker's time) the median request → parked was **322 µs**; with the verification (20–40 ms,
  holding oops, no poll) not behind a barrier, fast P-core workers refilled the 120 MB of free space
  in ~20 ms while E-core workers were still verifying, and the median became **3.8 ms** (max
  21–24 ms). Behind the barrier it is 4.9 µs. The two remaining outliers above (244 µs, 2.1 ms) are
  single workers inside such a stretch (first-touch page faults of the model vectors in the early
  rounds, most likely). For `mt-interp` this is the rule to write down: **primitives bound their
  work between polls** (≤ ~10 µs) or are flat continuations that return to the loop (ADR-003);
  bulk copies and hashing of large objects must poll in chunks.

### 2.5 Work stealing

100 000 independent CPU-bound tasks (mix64 iterations calibrated to 10 µs and to 1 µs), all
`push`ed by worker 0 at start; 16 threads = 12 P + 4 E cores; best of 3.

| task | workers | wall ms | speedup | M tasks/s | steals | stolen | failed steal probes |
|---|---|---|---|---|---|---|---|
| 10 µs | 1 | 893.2 | 1.0× | 0.11 | 0 | 0 % | 0 |
| 10 µs | 2 | 456.7 | 2.0× | 0.22 | 50 127 | 50.1 % | 325 |
| 10 µs | 4 | 251.2 | 3.6× | 0.40 | 75 061 | 75.1 % | 151 329 |
| 10 µs | 8 | 126.0 | 7.1× | 0.79 | 87 745 | 87.7 % | 584 010 |
| 10 µs | 12 | 87.6 | 10.2× | 1.14 | 91 618 | 91.6 % | 1 137 157 |
| 10 µs | 16 | **73.4** | **12.2×** | 1.36 | 93 736 | 93.7 % | 1 637 788 |
| 1 µs | 1 | 84.7 | 1.0× | 1.18 | 0 | 0 % | 0 |
| 1 µs | 2 | 44.1 | 1.9× | 2.27 | 50 319 | 50.3 % | 3 |
| 1 µs | 4 | 25.0 | 3.4× | 4.00 | 75 305 | 75.3 % | 151 528 |
| 1 µs | 8 | 14.7 | **5.8×** | 6.79 | 87 426 | 87.4 % | 670 626 |
| 1 µs | 12 | 18.0 | 4.7× | 5.55 | 87 904 | 87.9 % | 2 264 067 |
| 1 µs | 16 | 20.7 | 4.1× | 4.83 | 85 797 | 85.8 % | 3 013 431 |

Other runs: 13.4× and 13.5× at 16 workers, 11.3× at 12, 6.4× at 8 for 1 µs. The ideal on this
SoC is about 14× (four E-cores at roughly half a P-core), so 10 µs tasks reach 85–95 % of it — the
M2 exit demo "independent futures scale on 16 cores" holds for tasks of that size with the naive
scheduler. The 1 µs row shows the cliff: every task is stolen one at a time from one hot deque, and
at 16 workers there are **17 failed probes per success**, each a transfer of worker 0's `top` line.
Recommendations for `mt-sched`: steal half of a victim's queue when the thief's own deque is empty
(bounded by the victim's size), give fan-out primitives (parallel collections, `Task` groups) a bulk
spawn that distributes directly into the stealers' deques or the injector, back off probing with a
short spin before re-probing, and split the deque type into `Worker`/`Stealer` handles with a
growable or overflow-to-injector buffer (the spike overflows to the injector at 2^17 tasks). State
the task granularity in the M2 exit criterion (≥ 10 µs, or ≥ 1 µs with batch stealing).

## 3. Recommendations for `mt-heap` — what in `Heap` must change

The current crate (`crates/mt-heap/src/{lib,alloc,gc,safepoint,space,classes,ids}.rs`) is a
single-owner `&mut Heap` design. The spike's `Heap`/`WorkerHeap` split is the shape that worked;
item by item:

1. **`Space.words: Vec<u64>` → shared words.** Either `Box<[AtomicU64]>` with `Relaxed` physical
   accessors (safe; zero cost on arm64, measured), or a raw-pointer space with `unsafe` accessors.
   Prefer the atomics: they make the data-race freedom of the mutator/collector protocol a type-level
   fact and leave `unsafe` for two places only (below). `Vec::resize` growth is impossible while
   workers run: reserve `max_words` up front (the OS backs pages lazily if the allocation is zeroed
   through the allocator, which for `AtomicU64` needs one `unsafe` transmute of a `vec![0u64; n]` or
   a zeroed allocation — the spike's `(0..n).map(AtomicU64::new).collect()` eagerly touches 400 MB
   in 0.4 s), or grow only inside a world-stopped round.
2. **`Space.top` → `bump: AtomicUsize`**, `acquire` = `fetch_add`, called once per TLAB refill. The
   chunk table (`chunks: Vec<Chunk>`) is appended at every refill → `Mutex<Vec<Chunk>>`; one lock
   per 512 KB chunk is nothing. The copy chunks of the collector are leader-only.
3. **`Heap.workers: Vec<WorkerState>` dissolves into the per-worker view.** Hash stream, ID block,
   attempt frames (`begin_attempt`/`end_attempt`) and the current chunk are worker-thread state:
   `WorkerHeap { heap: Arc<Heap>, slot: Arc<WorkerSlot>, state: WorkerState, tlab }`, `Send` but
   not `Sync`. `Allocator<'h>` (the M1 borrow trick) and `Heap::alloc(&mut self, worker, roots,
   req)` become `WorkerHeap::alloc(&mut self, req) -> Result<Oop, AllocError>`; roots are no longer
   parameters of `alloc` but are published at the safepoint (item 6). `commit_attempt`/
   `discard_attempt` relabel chunks in the chunk table under its lock; `worker_with_open` (which scans
   all workers' frames) becomes a per-attempt "open on worker w" record kept by the ledger.
4. **`&mut Heap` in interpreter and primitive signatures → `&mut WorkerHeap`.** Reads and writes
   go through `Arc<Heap>`'s `&self` physical accessors (`slot`, `set_slot`, `word`, `byte`…); the
   authority barrier stays above them unchanged. `set_tag` and `complete_value` are header rewrites
   that already require quiescence or exclusive construction; they become `&self` relaxed stores.
5. **`Safepoint` (four counters) → per-worker slot + three heap words.** `WorkerSlot { attention:
   AtomicU32, state: AtomicU32, mailbox }` on its own cache line; `Heap { leader: AtomicU32, epoch:
   AtomicU64, released: AtomicU64 }`. The state word replaces `acknowledged`: a parked worker is
   the acknowledgement, an idle worker is taken to `HELD`, the leader scans N words. This removes the
   race between an `acknowledged` counter and a "parked in a managed wait counts as acknowledged"
   flag that the current docs promise. `Safepoint::pending(seen_epoch)` becomes `attention != 0`
   (the word also carries cancellation and the ADR-002 quiescence request). All requesters —
   collector, authority quiescence (registration, lease consolidation), image save — take the
   `leader` CAS; a loser parks like a worker and re-evaluates afterwards. Consequence: **code
   running under quiescence must not allocate** (it would need the GC, which needs the leadership it
   holds) — consistent with "settle without allocation", and the `NoAllocZone` guard should be
   armed while leading.
6. **`Roots` stays; the collector gathers holders instead of taking them as arguments.**
   `Heap::collect(&mut self, roots: &mut [&mut dyn Roots])` → `WorkerHeap::collect(&mut self)`.
   Root sources at the safepoint: (i) the leader's own holder; (ii) each other slot's mailbox — what
   that worker published (`Box<dyn Roots + Send>` or its `RootSet`: in M2 frames and stacks are
   heap objects, so a worker's roots are its current process oop and a few cached oops); (iii)
   global holders registered once (`Heap::register_roots(Arc<Mutex<dyn Roots + Send>>)`): the
   scheduler's run queues and injector, the handle table, the ledger slabs, later transaction logs
   and witnesses (ADR-006 hook 11); (iv) the heap's own `nil`, `image_root` and class table. An
   idle worker's mailbox is traced while `HELD`, so a process parked on a worker is always
   reachable through that worker or through the scheduler's queue, never both required.
7. **`IdTable` and `IdGenerator`.** The high-water mark becomes an `AtomicU64` with
   `fetch_add(ID_BLOCK)` (lock-free block hand-out; the per-worker block stays in `WorkerState`).
   The table is written at first assignment (`object_id`, rare) and rebuilt by the collector (world
   stopped): `RwLock<IdTable>` — read lock for `peek_id`/repeated lookups (the 3.6 ns lookup becomes
   ~20 ns), write lock for inserts; or shard by oop bits if `Process` IDs are looked up in hot paths.
   Double-buffering across collections stays leader-only.
8. **`ClassTable`.** Read on every `instantiate` and `class_index_of`, written at class definition.
   Make it append-only with a published length (`AtomicUsize` bumped after the record is written) so
   readers never lock; record mutation (format, instance size, descriptor, superclass) is a code-
   modification event that already goes through quiescence (ADR-003 epoch) and the collector traces
   `name_symbol`, `class_object`, `descriptor` in place under the world stop. `ImmediateClasses` are
   written once at boot.
9. **Statistics and fault injection are per worker.** `AllocStats` and `GcStats` counters in
   `WorkerState` (summed on request) and leader-written respectively. `Heap::inject_allocation_failure
   (class, after)` must not count through a shared word on the production path (§2.3: 1 µs per
   allocation at 16 workers); install a counting governor only under test and count per worker, and
   move the "which injection point" knowledge to the ledger (§5.4).
10. **`gc_stress`** (collect at every allocation) remains valuable: it is a full handshake per
    allocation, 1–4 µs with few workers.
11. **Where `unsafe` stays**: the `&[u64] → &[u8]` byte views (`bytes`, `bytes_mut`, over atomics
    now, and `bytes_mut(&mut self)` cannot exist on a shared heap — byte-object mutation is done by
    the owner under the authority barrier with per-byte relaxed stores or a view that the barrier
    guarantees is exclusive); optionally the collector's bulk copy if the atomic word loop proves too
    slow after parallelisation (1.23 GB/s here; the real lever is parallel copying, §2.4); the zeroed
    reservation of the spaces (item 1). Nothing else.
12. **Attach/detach**: `add_worker` becomes "pre-allocate N slots at pool creation; a thread attaches
    by waking an `IDLE` slot"; adding slots later is a quiescent operation.

## 4. Recommendations for `mt-sched` and ADR-011

- Default pool size **cores − 1** (12 on this machine, the P-cores) rather than ADR-003's "N =
  cores": at 15–16 busy threads the handshake p99 is OS preemption (45–80 µs, ms tail); at 12 it is
  1 µs. Keep the blocking-service pool and the OS off the worker cores.
- Workers **spin at GC safepoints** (never `park` for the handshake; 30–100× slower with a ms tail).
  A leader that predicts a long pause may announce it so workers park; wake-up then hides under the
  pause. Unpark in a tree if the serial 15 × syscall ever matters.
- **Polls at sends and backward branches are free**; add one at TLAB refill (the natural GC point)
  and inside any primitive that runs longer than ~10 µs without returning to the loop.
- Idle workers use the **`IDLE`/`HELD` protocol**: publish roots, store `IDLE`; the leader takes
  `HELD`; wake by CAS. This is what "the scheduler acknowledges on behalf of a parked worker" must
  look like to be race-free.
- **Allocation failure is the GC trigger and the failing worker leads**; every other requester joins
  through the same `leader` CAS. The ADR-003 open question ("collection inside allocation" vs
  "collect only at scheduler safepoints") resolves to the former: the fuzz driver never held an oop
  across an allocation and a TLAB refill failure is itself a safepoint.
- Work stealing as in §2.5: Chase–Lev + injector is enough for ≥ 10 µs tasks; add batch stealing
  and bulk spawn before promising scaling for ~1 µs futures.

## 5. Spike 2 — checkpoint scheduler and allocation-class ledger

### 5.1 Shape

A process is a list of phases, each guarded by `Checkpoint reach: #name` (the code between two
checkpoints). `Script` is the `mt-conformance` vocabulary — `checkpoint`, `order(first, then)`,
`sequence`, `validate` (duplicate, unknown and self-ordered names, Kahn's cycle check) — and
`Progress` answers `Unconstrained | Ready | Pending(preds) | AlreadyReached` for a name. The
scheduler loop: *runnable* = processes whose next checkpoint is unconstrained or ready; none
runnable and nothing left ⇒ `Completed(trace)`; none runnable but some parked ⇒ `Deadlock { trace,
parked: [(process, checkpoint, pending predecessors)] }`; one runnable ⇒ run it; several ⇒ the seeded
PRNG picks (the PRNG is consumed only on real choices, so a fully constrained script is seed-
independent). The trace lists `label:checkpoint` events; the world log lists effects. Parking is
"not runnable" — in the real `--reference` executor it is a managed wait at the checkpoint hook.

### 5.2 What the demonstration shows (`cargo test`, `cargo run --release`)

- **(a) Race bullet → two scripts.** "Claim racing with abandonment" (§4.20.5, §34.3): recipient P
  (`beforeClaim`, claim, `afterClaim`), producer Q (`beforeAbandon`, abandon, `afterAbandon`).
  `sequence(["afterClaim", "beforeAbandon"])` ⇒ for every seed `P claim → Ok`, `Q abandon →
  Err("delivered: cannot discard")`, endpoint `Claimed(P)`. `sequence(["afterAbandon",
  "beforeClaim"])` ⇒ `Q abandon → Ok`, `P claim → Err("no unit: abandoned")`, endpoint `Abandoned`,
  identical trace for every seed. "No outcome may both deliver the unit and discard it" is asserted
  in every run (exactly one `Ok`).
- **(b) Replay.** Same script and seed ⇒ identical trace and log (32 seeds, each run twice). The
  unconstrained script yields both outcomes and ≥ 3 distinct interleavings across 32 seeds (the
  randomised complement to scripting).
- **(c) Deadlock.** `sequence(["a","b","c"]).order("c","a")` ⇒ `Cycle(["a","b","c"])` at
  validation. `sequence(["afterClaim", "beforeClaim"])` is acyclic but impossible in program order:
  reported as `Deadlock` with `P at #beforeClaim waiting for ["afterClaim"]` after Q completed —
  immediately, no timeout, with the trace so far.
- **Rows X-27.6.10-01/02.** `Ledger::spawn_child` = reserve (admission record, `Admission` at
  `BeforeCompoundAcceptance`; settlement capacity) → accept atomically (child record, lease,
  endpoint, authority) → application storage (`Application` at `AfterChildAcceptance`) → body →
  settle without allocation. Governor `(BeforeCompoundAcceptance, Admission, nth 1)`: spawn returns
  `Err(Exhausted)`, the footprint `{children, leases_out, endpoints, authority_moved,
  settlement_reserved}` equals the snapshot before, the attempt log is exactly
  `[(BeforeCompoundAcceptance, Admission, denied)]`, `governor.fired`. Governor
  `(AfterChildAcceptance, Application, 1)`: spawn returns `Ok(child)`, the body never ran, the child
  is `{outcome: SafeFailure(point, class), settled, lease_returned, authority_returned, app_effects:
  0}`, the footprint is back to zero except `children: 1`. `nth = 2` fails the second spawn only.
  A `Settlement`-class allocation, or any allocation while settling, panics ("settlement must never
  allocate", §27.6.8).

### 5.3 Pitfalls found

1. **Checkpoint names are global and consumed once.** Two processes reaching `#beforeClaim` under a
   script that names it: the second arrival parks forever (test: deadlock report with pending
   `<already reached>`). Real scenarios have many processes running the same code. ADR-011 should
   let a script bind a name to a process role — `checkpoint_of("beforeClaim", "recipient")` — with
   the hook receiving the current process and the scheduler matching `(role, name)`; unbound names
   match the first arrival only.
2. **Program order is invisible to `validate`.** `order("afterClaim", "beforeClaim")` is a valid DAG
   and a certain deadlock. Let a script declare per-process sequences (`thread(["beforeClaim",
   "afterClaim"])`) that `validate` adds as edges; most such mistakes become validation errors.
3. **Unknown names must pass freely.** The corpus will be full of `Checkpoint reach:`; a script
   names three of them. `ScheduleProgress::reach` in `mt-conformance` returns `UnknownCheckpoint`
   today — the scheduler must treat unknown as unconstrained (and may log them into the trace).
4. **Consume randomness only on real choices**, so that a fully constrained script is seed-
   independent and a trace diff between two seeds points at the first unconstrained choice.
5. **A checkpoint cannot sit inside an atomic acceptance.** The toy places them before and after
   the claim; the real runtime must expose `before*`/`after*` pairs around every acceptance point
   (one per effectful operation), and the frame-context check of ADR-003 (`Checkpoint::context`)
   catches a hook reached from a cleanup instead of the body.
6. **Deadlock is structural, not temporal.** No timeouts: "no runnable process" is detected at once
   and the report carries each parked process with its pending predecessors plus the trace. The
   parallel executor's randomised runs need the same report shape when a schedule-injected test hangs.
7. **The trace is the oracle.** Tests compared `(trace, world.log, endpoint)`; a run under the
   reference executor should produce exactly this triple so that failures are reproducible by seed.

### 5.4 What the fault-injection hook needs from the ledger

- The **injection point as an explicit argument at the allocation site**, next to the class:
  `ledger.allocate(point, class)` ⇔ `FaultInjection::check(point, class)`. The runtime knows where it
  is; a scoped "current phase" would make the point implicit and leak across nested operations (a
  child spawn inside a failure encoder). `AllocRequest.alloc_class` already carries the class in
  `mt-heap`; the point belongs to the ledger call that precedes the heap allocation —
  `Heap::inject_allocation_failure(class, after)` cannot express rows because it has no point.
- **Counting per `(point, class)` pair** and nothing else (an unrelated `Reporting` allocation must
  not advance the count), with `seen`/`fired` so a row test asserts it was not vacuous (the
  `CountingGovernor` already does this).
- **No shared counter on the production path** (§2.3): governor installed only under test, counts
  per worker where the parallel executor is involved.
- **An attempt log `(point, class, granted)`** or per-class `AllocStats` to assert what was *not*
  attempted after the failure (row 01: a single denied admission attempt; row 02: nothing after the
  denied application attempt; row 05: no bookkeeping allocation during nested lease return).
- **Settlement capacity reserved at admission** and a **`settling` guard** that turns any allocation
  into a panic: this is `NoAllocZone`, and a `Settlement`-class allocation is a bug to assert on, not
  an event to inject.
- **A footprint snapshot** of what acceptance establishes (child, lease, endpoint, authority,
  reserved capacity) comparable before and after: row 01 is one equality.

## 6. Caveats

- The heap toy omits `IdTable`, class table, weak objects, attempt chunks, image save and
  growth; the collector is single-threaded; spaces are fixed at 200 MB. These do not touch the
  handshake, but the IdTable rebuild (toy-heap: +4–43 % of pause at 10–100 % ID density) adds to
  the 65 ms.
- macOS, unpinned threads, 12 P + 4 E asymmetric cores: the handshake tails and the Park/Yield
  numbers are OS-specific; the medians and the TLAB/CAS ratios are not.
- Memory ordering was reasoned, tested on arm64 (weak ordering) with fuzzing and asserted
  invariants, not model-checked; the protocol has four slot states and three heap words and is
  small enough for a Loom-style exhaustive check in M2 (`mt-conformance` model checks).
- Spike 2 processes are phase lists, not interpreted code; the scheduler is the shape of the
  `--reference` executor's checkpoint handling, not its implementation.
