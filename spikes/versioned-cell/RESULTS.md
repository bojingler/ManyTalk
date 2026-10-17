# Spike `versioned-cell`: cost of the TL2-hybrid `VersionedCell` on arm64

Evidence for ADR-006 ("TL2-hybrid transactional memory", "Consequences": *the budget is set by the
`versioned-cell` spike*). Everything is in `src/main.rs` (700 lines, std only); `cargo run --release`
prints the tables below, `cargo test --release` runs the sanity tests (8 tests, all pass).

## Setup

- Apple M4 Max, 16 cores (12 P + 4 E), macOS 27.0; rustc 1.99.1 stable, edition 2024, `--release`
  (`codegen-units = 1`), default target features `lse`, `rcpc`, `rcpc2`.
- Every number is the **median of 7 timed runs after one warm-up**, cell references go through
  `black_box`, threads are released together by a `Barrier`, aggregate throughput is wall-clock of
  the parallel phase. Access pattern: multiplicative hash of the loop counter (pseudo-random, no
  loop-carried dependency, so the harness floor is 0.3 ns and is printed as `loop-only`).
- macOS offers no CPU pinning. At 16 threads the wall time is set by the slowest thread (E-cores),
  so the 16-thread per-op numbers are inflated for *every* slot type alike.
- Two full runs with the final harness were taken (runs 2 and 3, 26-27 s each); the tables show run 2
  and "Reproducibility" lists where run 3 differed by more than 5 %.

## What was built

`VersionedCell { value: AtomicU64, orec: AtomicU64 }`, 16 bytes, 16-byte aligned. `orec` = 2 tag
bits + 62-bit payload: tag 0 `Unlocked(version)` (so an unlocked orec *is* its version and the TL2
test is `orec <= rv`), tag 1 `TxLocked(attempt)`, tag 2 `Granted(lease)`. Global clock `GVC` on its
own 128-byte line.

| operation | protocol | compiled to (arm64, from `objdump`) |
|---|---|---|
| ordinary read | orec (SeqCst) -> wait while TxLocked/Granted (64 x `spin_loop`, then `yield_now`) -> value (Acquire) -> re-load orec (Relaxed), retry if changed | `ldar; lsr; cbnz; ldapr; ldr; cmp; b.ne` |
| ordinary write | CAS `Unlocked(v) -> TxLocked(me)` -> store value (Release) -> `wv = GVC.fetch_add(1)+1` -> store `Unlocked(wv)` (SeqCst) | `ldr; casal; stlr; ldaddal; stlur` |
| tx read | own redo first; require `Unlocked(v)`, `v <= rv`; read; recheck; push `(cell, v)`; `v > rv` -> revalidate read-set and extend `rv`, else abort; locked by other -> bounded spin, then abort | as above |
| tx commit | try-lock redo cells; `wv = GVC+1`; validate read-set (skipped when `wv == rv+1`); write back; release `Unlocked(wv)`; on failure restore orecs, count abort | `casal ... ldaddal ... stlr/stlur` |
| Granted(lease) | `grant` CASes `Unlocked -> Granted(lease)`; ordinary access waits (spin, then yield); `release_grant` restores the version | |

Memory-ordering notes that matter on this target: with `rcpc` enabled an `Acquire` load compiles
to `ldapr` (RCpc), which *may* be reordered before an earlier `stlr`; the first orec load is
therefore `SeqCst` (`ldar`, RCsc), otherwise the store-buffering litmus can fail. The value load is
`Acquire` so the recheck and later cell reads cannot be hoisted above it; the writer's value store
is `Release` so a reader that sees the new value has the lock CAS in happens-before and its recheck
must observe `TxLocked` (seqlock argument without fences). All ordinary and transactional writes
are RMWs on the one `GVC`, which totally orders them. `SeqCst` vs `Acquire/Release` costs nothing
extra on arm64 (both map to `ldar`/`stlr`).

Variants measured as design probes: `versioned-norecheck` (no third load), `versioned-notick`
(ordinary write releases with `max(GVC, old)+1` instead of ticking the clock), `versioned-ldaxp`
(one 128-bit `ldaxp` acquire load of `(value, orec)` plus `clrex`; `AtomicU128` is unstable in std,
feature `integer_atomics`, so this is inline asm and arm64-only). Baselines: `plain-u64`
(`UnsafeCell<u64>`, single-threaded only), `relaxed-atomic` (`AtomicU64`, Relaxed), `relaxed-16B`
(the same Relaxed atomic in a 16-byte slot: the cell's footprint without its protocol).

## (1) Single-threaded ns/op, 1 024 L1-resident cells

| slot | random read (throughput) | random write (throughput) | dependent read chain (latency) |
|---|---:|---:|---:|
| loop-only (harness floor) | 0.30 | 0.27 | 0.00 |
| plain-u64 | 0.35 | 0.33 | 0.89 |
| relaxed-atomic | 0.34 | 0.33 | 0.99 |
| relaxed-16B | 0.35 | 0.33 | 1.33 |
| **versioned** | **0.76** | **1.74** | **1.34** |
| versioned-norecheck | 0.74 | 1.74 | 1.36 |
| versioned-notick | 0.76 | 1.38 | 1.38 |
| versioned-ldaxp | 2.00 | 1.72 | 2.01 |

Overhead of the versioned ordinary access (single thread, L1-resident):

| | vs relaxed atomic | vs plain `u64` | absolute extra |
|---|---:|---:|---:|
| read, throughput loop | 2.2x (0.76 / 0.34) | 2.2x (0.76 / 0.35) | +0.42 ns (about 2 cycles) |
| read, dependent latency | 1.35x (1.34 / 0.99) | 1.5x (1.34 / 0.89) | +0.35 ns; equal to the 16-byte relaxed slot (1.33) |
| write, throughput loop | 5.3x (1.74 / 0.33) | 5.3x (1.74 / 0.33) | +1.41 ns, of which the uncontended GVC tick is 0.36 ns (1.74 vs 1.38 no-tick) |

The recheck is free (0.74 vs 0.76 ns; the third load is an L1 hit off the critical path). The
128-bit `ldaxp` read is 2.6x *slower* than the three-load protocol: exclusive pair loads are slow on
Apple cores.

## (2) Ordinary access throughput, aggregate Mops/s (ns/op per thread in parentheses)

(a) low contention: 1 000 000 distinct cells (16 MB versioned / 8 MB `AtomicU64`), 2^20 ops per thread

| op | slot | 1 | 2 | 4 | 8 | 16 |
|---|---|---:|---:|---:|---:|---:|
| read | relaxed-atomic | 2114 (0.5) | 4074 (0.5) | 7215 (0.6) | 14000 (0.6) | 14527 (1.1) |
| read | relaxed-16B | 1221 (0.8) | 2076 (1.0) | 3704 (1.1) | 6444 (1.2) | 7495 (2.1) |
| read | **versioned** | **468 (2.1)** | **896 (2.2)** | **1518 (2.6)** | **2494 (3.2)** | **3033 (5.3)** |
| write | relaxed-atomic | 1600 (0.6) | 3017 (0.7) | 5276 (0.8) | 3835 (2.1) | 4932 (3.2) |
| write | **versioned** | **362 (2.8)** | **100 (20.0)** | **64 (62.2)** | **25 (324.7)** | **17 (960.8)** |
| write | versioned-notick | 322 (3.1) | 616 (3.2) | 1250 (3.2) | 128 (62.3) | 239 (67.0) |

(b) high contention: 64 cells (8 adjacent 128-byte lines for versioned, 4 for `AtomicU64`; the
false sharing between neighbouring slots is part of the measurement), 2^17 ops per thread

| op | slot | 1 | 2 | 4 | 8 | 16 |
|---|---|---:|---:|---:|---:|---:|
| read | relaxed-atomic | 2779 (0.4) | 4716 (0.4) | 8542 (0.5) | 15458 (0.5) | 36028 (0.4) |
| read | relaxed-16B | 2804 (0.4) | 4738 (0.4) | 8508 (0.5) | 16502 (0.5) | 35295 (0.5) |
| read | **versioned** | **1313 (0.8)** | **2363 (0.8)** | **4351 (0.9)** | **8636 (0.9)** | **17931 (0.9)** |
| write | relaxed-atomic | 2907 (0.3) | 1262 (1.6) | 865 (4.6) | 537 (14.9) | 6610 (2.4) |
| write | **versioned** | **540 (1.9)** | **27 (74.6)** | **30 (133.1)** | **18 (450.6)** | **15 (1076.8)** |
| write | versioned-notick | 722 (1.4) | 63 (31.9) | 82 (48.8) | 35 (228.9) | 32 (506.7) |

Reading: reads scale linearly in both patterns (read-shared lines); the versioned read costs 2x
the relaxed load on L1-resident data and 2.5x the same-footprint baseline (4x the 8-byte baseline)
on memory-resident data, because `ldar`/`ldapr` limit memory-level parallelism where a relaxed
`ldr` stream overlaps its misses. **Writes do not scale at all**: with 1 000 000 cells and no data
conflicts, the versioned write goes from 2.8 ns to 20 ns at 2 threads, 62 ns at 4, 325 ns at 8 and
961 ns at 16 threads. The only shared line is the `GVC`, and `versioned-notick` (same locking, no
clock RMW) scales perfectly to 4 threads (3.2 ns), so the collapse is the clock. The no-tick
variant itself jumps to about 62 ns/op at 8+ threads (relaxed stores stay at 2-3 ns): the likely
cause is the second P-cluster, where `casal`/`stlr` on a line last written in the other cluster's
L2 waits for a cross-cluster transfer while a relaxed store just sits in the store buffer. The
64-cell relaxed-atomic 16-thread figure (6610) is an artefact of store coalescing under
oversubscription (17 threads on 16 cores) and should not be read as scaling.

## (3) Transactions: 8 reads then read-modify-write of 4 of them, commits/s and abort rate

| cells | threads | Mcommits/s (aggregate) | ns/commit per thread | abort rate |
|---|---:|---:|---:|---:|
| 1 000 000 | 1 | 37.9 | 26 | 0.00 % |
| 1 000 000 | 4 | 27.7 | 145 | 0.00 % |
| 1 000 000 | 16 | 14.1 | 1132 | 0.03 % |
| 1 024 | 1 | 54.4 | 18 | 0.00 % |
| 1 024 | 4 | 19.3 | 207 | 5.1 % |
| 1 024 | 16 | 9.7 | 1654 | 20.6 % |
| 64 | 1 | 47.4 | 21 | 0.00 % |
| 64 | 4 | 7.1 | 566 | 41.7 % |
| 64 | 16 | 1.7 | 9664 | 83.1 % |

A whole 8-read/4-write transaction costs 26 ns single-threaded (about 2 ns per transactional read
incl. read-set push, roughly 10 ns for lock/validate/write-back/release). With essentially zero
conflicts (0.03 % aborts at 1 000 000 cells) the *aggregate* commit rate still falls from 38 M/s
at 1 thread to 28 M/s at 4 and 14 M/s at 16 threads: one `ldaddal` on the `GVC` per commit caps the
whole machine at about 14-28 M commits/s (about 70 ns per clock tick when 16 cores compete).
Abort rates behave as expected for TL2: negligible at low contention, 5-21 % with 12 of 1 024
cells touched per transaction, 42-83 % with 12 of 64.

## (4) Global-binding pattern: 16 threads, 1 000 cells, 1 write per 10 000 reads

| slot | run 2: aggregate Mops/s (ns/op per thread) | run 3: aggregate Mops/s (ns/op per thread) |
|---|---:|---:|
| relaxed-atomic | 15574 (1.03) | 29331 (0.55) |
| **versioned** | **9172 (1.74)** | **9328 (1.72)** |
| versioned-norecheck | 9742 (1.64) | 9967 (1.61) |
| versioned-ldaxp | 4229 (3.78) | 4353 (3.68) |

Class/global variable reads cost a stable 1.7 ns per read per thread with 16 readers and the
occasional write, 9.2-9.3 G reads/s machine-wide. The relaxed baseline itself moved 2x between
runs at 16 threads (which threads land on E-cores), so the ratio is 1.7-3.1x and the extra cost
per read is +0.7 to +1.2 ns. The recheck is worth 0.1 ns; the 128-bit load is again 2x slower than
the protocol it was meant to shorten.

## Granted(lease) wake-up latency (ordinary read blocked on a lease, 1 000 hand-offs, idle machine)

| lease held after the waiter arrives | waiter state at release | median (runs 2 / 3) | p99 (runs 2 / 3) | max (runs 2 / 3) |
|---|---|---:|---:|---:|
| 500 ns | spinning (`spin_loop`/ISB phase) | 84 / 125 ns | 250 / 292 ns | 8.0 / 0.9 us |
| 50 us | yielding (`yield_now` loop) | 84 / 84 ns | 2.9 / 0.2 us | 13.4 / 3.7 us |

Measured as (waiter observes `Unlocked`) minus (holder's timestamp just before the release
store), including two `Instant::now()` calls (about 40 ns). About 0.1 us typical, up to a few
microseconds at p99/max once the waiter has fallen back to `sched_yield` (the tail varies between
runs); on a loaded machine the yield path would be a scheduler quantum, which is why ADR-006 makes
this a managed wait.

## (5) Sanity tests (also run by `cargo test --release`)

- **Strong isolation (spec 3.4): PASS.** 8 writer threads commit transactional `x += d, y -= d`
  (invariant `x + y == 0`), 8 reader threads do ordinary reads of x then y. 0 torn pairs in
  189 021 145 consistent pairs over 569 742 commits (500 ms). A commit *between* a reader's two
  separate ordinary reads is a legal sequentially consistent interleaving, not a torn state, so a
  pair counts only when x's version is unchanged after y was read (exactly what a two-read
  transaction would validate). Negative control: one writer that bypasses the orec produced 15 867
  torn pairs in 573 406 440 pairs, so the harness does detect partial publication.
- **SC store-buffering litmus (spec 3.3): PASS.** T0 writes a and reads b, T1 writes b and reads
  a, 200 000 gated rounds: versioned both-stale = 0 (run 3, which added the variant, also shows 0
  for `versioned-notick`); the
  relaxed-atomic baseline shows 99 954 both-stale rounds (50 %), so the test can observe the
  reordering it is meant to forbid.

## Verdict

1. **Ordinary reads are affordable as specified.** +0.4 ns per read on L1-resident data (2.2x a
   relaxed load, about 2 cycles), +0.35 ns on a dependent chain, +0.7 to +1.2 ns per read in the
   16-thread global-binding pattern (1.7 ns/thread, stable across runs), and 2.5x the same-footprint baseline on cache-missing random reads
   (acquire loads reduce memory-level parallelism). Reads scale linearly with threads in every
   pattern. Against an interpreter bytecode budget of 5-20 ns this is 2-10 % on global/shared
   reads only; private storage is untouched. Keep the recheck (it is free and keeps the protocol
   uniform with the transactional read).
2. **Ordinary writes as specified do not scale and must change before M2.** 1.7 ns alone, but the
   `GVC.fetch_add` on every ordinary write serialises all shared writes machine-wide: 20 ns at 2
   threads, 60 ns at 4, 0.3-1 us at 8-16 threads, with *zero* data conflicts. Day-one hook 1
   ("ordinary writes tick `GVC` before transactions exist") is the wrong default.
3. **Transactions are cheap per operation (26 ns for 8 reads + 4 writes) but commit throughput is
   capped by the same clock at about 14-28 M commits/s for the whole machine.** Acceptable for the
   first outcome (transactions are coarse), but the clock needs a plan.
4. **Strong isolation and SC hold** for the implemented orderings (and for the no-tick write).
5. **Lease wake-up** is about 0.1 us typical, a few us at p99 when the waiter is yielding.

### Recommended budget (for ADR-006 "Consequences")

| access | budget | measured |
|---|---|---|
| ordinary shared read, L1-resident | <= 1 ns single-threaded, <= 2 ns/thread with 16 readers (2-3x a relaxed load) | 0.76-0.80 ns single, 1.72-1.74 ns/thread with 16 readers |
| ordinary shared read, memory-resident | <= 3x the same-footprint relaxed load | 2.1 vs 0.8 ns (1 thread), 5.3 vs 2.1 ns (16 threads) |
| ordinary shared write, uncontended, no clock tick | <= 2 ns in-cluster; expect about 60 ns when the line last lived in another cluster | 1.4 ns single; 3.2 ns at 4 threads; 62 ns at 8-16 |
| ordinary shared write with a clock tick (current ADR text) | reject at scale | 20 ns at 2 threads up to 1 us at 16 |
| 8-read/4-write transaction | <= 50 ns single-threaded; machine-wide commit rate 10-30 M/s until the clock changes | 26 ns; 14-28 M/s |
| lease wake-up (idle machine) | < 1 us median, < 20 us max | 84 ns median, 13 us max |

### Design suggestions

- **Ordinary writes should not tick the clock** (measured as `versioned-notick`): lock, store,
  release with `Unlocked(max(GVC, old_version) + 1)`. Versions stay strictly increasing per cell,
  so read-set validation (`orec == recorded version`) stays sound. Two companion changes are
  required on the TL2 side: (i) when a transactional read or revalidation meets a version above
  the clock it must raise the clock (`GVC = max(GVC, v)` by CAS) before extending `rv`, the
  GV5-style "lazy clock" of the TL2 paper, otherwise `rv` can never catch up; (ii) the
  `wv == rv + 1` validation shortcut must go, because an ordinary write that did not tick is
  invisible to it (it is in the spike's commit and is only sound while every write ticks). SC and
  strong isolation are unaffected: the orec operations are `SeqCst`, and the litmus and isolation
  tests pass with the no-tick write. Expected effect: ordinary writes become 1.4 ns and scale until
  cross-cluster line migration dominates; transactional commits still tick once per commit.
- **Plan for the commit clock.** One `GVC` caps commits at 14-28 M/s on this machine. Options, in
  order of effort: tick only on commits that have a non-empty redo buffer (already the case);
  GV4 "pass on failure" (a failed increment CAS reuses the winner's value); per-cluster or
  thread-local clocks (TL2 with thread-local clocks); or a counter per `SharedStorage` region
  instead of one per VM. Decide before stage 5, not before M1.
- **Do not pursue the 128-bit cell read.** `ldaxp` is 2-2.6x slower than `ldar + ldapr + ldr`
  on Apple cores, `AtomicU128` is not in stable std, and plain `ldp` (single-copy atomic under
  FEAT_LSE2) lacks the acquire ordering the SC requirement needs. Nothing to gain: the three-load
  protocol is already load-latency-bound, not instruction-bound.
- **A read-mostly fast path for globals is not needed for cost reasons.** The recheck is free
  and the extra cost is the acquire load itself, which caching a version in the method cache
  would not remove. Where it would help is memory-level parallelism on cache-missing reads
  (2.5x), i.e. object graphs rather than globals; revisit if shared-domain heaps turn out to be
  large and cold. Caching the orec version per activation would also only be valid for the
  cells the activation itself re-validates, i.e. a transaction.
- **Layout.** Keep adjacent shared slots in 16-byte cells (the footprint costs 1.7x on
  memory-resident reads versus 8-byte slots, which is inherent in the design); pad hot
  class-side state that is written often onto its own 128-byte line, since the 64-cell runs show
  neighbouring-slot false sharing on top of true contention.

## Reproducibility

Run 1 used an earlier harness whose xorshift index chain added a 1.4 ns floor that hid the
per-access costs; it is not reported (its transaction, lease and sanity results matched the runs
below). Runs 2 and 3 use the final harness; the tables show run 2. Run 3 agreed within 5 % on
tables (1), (2) and (3) except: the 1 000 000-cell single-thread transaction rate (29.3 vs 37.9
Mcommits/s, 34 vs 26 ns per transaction), the 64-cell relaxed-atomic 16-thread write (2820 vs
6610 Mops/s, the oversubscription artefact noted above), the relaxed baseline of table (4) (0.55
vs 1.03 ns/op, while the versioned rows moved under 2 %) and the lease tails (both shown). The
strong-isolation test, its negative control and the SC litmus gave the same verdicts in all three
runs (0 torn pairs, torn pairs detected when the orec is bypassed, 0 both-stale rounds; the
relaxed-atomic litmus baseline showed 39-50 % both-stale rounds).

## Threats to validity

- No CPU pinning on macOS; 16-thread rows include E-cores and one oversubscribed host thread.
  Cross-cluster effects are inferred from the thread-count step at 4 -> 8, not controlled.
- Single machine, single compiler version; `rcpc`-dependent instruction selection means the SC
  argument should be re-checked whenever the target features or the orderings change.
- The transaction workload retries with fresh random cells after an abort (the retry is not the
  same transaction), which slightly flatters high-contention commit rates.
- Litmus and isolation tests are stress tests, not proofs; the formal argument is in the rustdoc of
  `VersionedCell`.

## Reproduce

```
cd spikes/versioned-cell
cargo test --release   # 8 sanity/unit tests, about 1 s
cargo run --release    # all tables, about 30 s
```
