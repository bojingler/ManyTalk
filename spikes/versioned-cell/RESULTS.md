# Spike `versioned-cell`: cost of the TL2-hybrid `VersionedCell` on arm64

Evidence for ADR-006 ("TL2-hybrid transactional memory", "Consequences": *the budget is set by the
`versioned-cell` spike*). Everything is in `src/main.rs` (700 lines, std only); `cargo run --release`
prints the tables below, `cargo test --release` runs the sanity tests (8 tests, all pass). Section
(6) adds the striped orecs of ADR-019 D.1 (WS-T2.0, `src/stripes.rs`, 7 more tests).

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

## (6) Striped orecs (WS-T2.0, ADR-019 D.1)

Evidence for ADR-019 D.1 as the administrator decided it on 2026-10-20 (roadmap D32): every shared
location except a `SharedStorage` cell (slots of region-0 objects and of shared regions' objects,
the `VALUE` of a `var` binding, class-side `var` slots) takes its orec from a striped table outside
the heap: 2^k 64-bit orecs, default 2^18 (2 MiB), the orec of `(object, slot)` at
`mix(identity hash, slot) mod 2^k`. The measurement decides, before slice M5.0 fixes runtime layout
version 7, whether the default stands, whether it grows, or whether `var` bindings take an inline
orec (`global_binding { KEY, VALUE, OREC }`) while shared regions keep stripes. Code:
`src/stripes.rs` (std only).

### The rule and the outcome

The rule (ADR-019 D.1, unchanged): the striped table passes when (1) reads stay within ADR-006's
adopted budget, at most 1 ns single-threaded L1 and at most 2 ns per thread with 16 readers in the
global pattern; (2) memory-resident reads cost at most 3x the same-footprint relaxed load (for
stripes `relaxed-atomic` over 8-byte values, the brief's baseline); (3) false aborts stay below 1 %
over 1 M locations at the default size. If the default fails only rule 3, the default grows to the
smallest size that passes; only if no size passes do `var` bindings take the inline orec.

| rule | measure (run 4 / run 5) | 2^16 | **2^18 (default)** | 2^20 | budget |
|---|---|---:|---:|---:|---:|
| 1, L1 | (6a) random read, ns | 1.25 / 1.24 | **1.26 / 1.24** | 1.26 / 1.25 | <= 1 |
| 1, 16 readers | (6c) ns per thread, 1 000 bindings | 2.48 / 2.44 | **2.52 / 2.47** | 2.69 / 2.66 | <= 2 |
| 2 | (6b) read over `relaxed-atomic`, 1 to 16 threads | 3.8-4.6x / 3.9-4.4x | **4.3-5.1x / 4.1-5.7x** | 7.3-8.2x / 7.2-7.5x | <= 3x |
| 3 | (6d) false aborts, 1 M locations, 16 threads | 0.31 % / 0.30 % | **0.08 % / 0.07 %** | 0.02 % / 0.02 % | < 1 % |

**Outcome: the fallback.** The default fails rules 1 and 2, not only rule 3, and no size passes
all three: rule 1's L1 part and rule 2 fail at every size, and neither `mix` probe below brings the
L1 read under 1 ns. So, by the rule, `var` bindings take the inline orec
`global_binding { KEY, VALUE, OREC }` and shared regions keep stripes. The fallback layout meets the
budget the stripes miss: the inline-orec binding costs 1.56-1.64 ns per thread with 16 readers
((6c), (6c')) and 0.88-0.89 ns with 4, and its L1 read is the inline cell's (0.82-0.91 ns, (6a)).
Rule 3 passes at every size, at 2^18 with a 13x margin; a larger table would only make reads
slower ((6b), (6c')). Writes show false sharing ((6e)); whether hot class-side state is padded is
left to the integrator, as D.1's last bullet asks.

### What was built

- **`StripeTable`**: 2^k `AtomicU64` orecs in M0's encoding (tag bits 63:62, 62-bit payload),
  allocated at run time for k from 14 to 20 with a 128-byte aligned start (orec `i` on line
  `i >> 4`). Every orec is written at allocation, so no page of a table that is only read stays a
  shared zero page. A hot loop holds the table as two words in registers (`Orecs`), as M0's
  harness holds its slice.
- **Shared objects** as the heap lays them out (ADR-001): H0, H1 (the identity hash in bits 0-31,
  from `mt-heap`'s xorshift64* stream, fixed at creation), then 8 consecutive `AtomicU64` slots: 80
  bytes, consecutive in memory. A binding `{KEY, VALUE}` is a 32-byte object whose one location is
  `VALUE`. The fallback layout is modelled as the 40-byte `{H0, H1, KEY, VALUE, OREC}`.
- **`mix(h, s) = ((h * 0x9E3779B97F4A7C15) mod 2^64 >> 32) + s`**, index `mix & (2^k - 1)`:
  Knuth's multiplicative hash of the identity hash (product bits 32-63, each of which depends on
  every bit of the hash), plus the slot. An object's consecutive slots take consecutive orecs, as
  consecutive words do in an address-hashed orec table (an 8-slot object's orecs span 64 bytes),
  and one slot index of many objects (every binding's `VALUE`) spreads over the whole table. Two
  probes: `stripes-scatter` (`+ s * 0x9E3779B9`, an object's slots on unrelated lines) and
  `stripes-direct` (`h + s`, no multiply; the identity hash is already the high half of a
  xorshift64* product). Tests: 2^22 hashes over 2^16, 2^18 and 2^20 stripes stay within 6 sigma of
  the chi-square expectation; no stripe of the 1 000 000 locations of (6d) covers 20 locations
  (mean 3.8); an object's 8 slots never share a stripe.
- **D.2's ordinary accesses and D.3-D.5's transactions** over a `Space` trait, so one TM runs over
  stripes and over M0's inline cells (`inline, D.3-D.5 TM` in (6d)). Read-set entries are
  `(stripe, version)`; a commit locks each distinct stripe of its write set once, settles a held
  stripe by age (B.9: older spins, younger releases and retries; `TxLocked(age)` with age
  `(clock at the first attempt + 1) << 5 | thread`, without the VM's session counter, whose RMW per
  transaction would distort the commit rates), validates a read-set entry on a stripe it locked
  against the version it remembered, and releases `Unlocked(max(wv, v + 1))`.

| operation | protocol | compiled to (arm64, `objdump`) |
|---|---|---|
| stripe of `(object, slot)` | `mix(H1 bits 0-31, slot) & (2^k - 1)` | `ldr` (H1); `mov w`; `mul`; `add ..., lsr #32`; `and` |
| ordinary read (D.2) | orec SeqCst -> wait while `TxLocked` (spin, then yield; out of line) -> value Acquire -> recheck Relaxed, retry on a change | `ldar; lsr; cbnz; ldapr; ldr; cmp; b.ne` |
| ordinary write (D.2) | CAS `Unlocked(v)` -> `TxLocked(0)` -> value SeqCst -> `Unlocked(max(GVC, v) + 1)`, no tick | `ldr; casal; stlur; ldar (GVC); csel; add; stlr` |
| transactional read (D.3) | own redo; the ordinary read; `v <= rv`: record; else sample `s := max(GVC.fetch_max(v), v)`, revalidate the read set, recheck, `rv := s` | as the read, plus `ldumaxal` and an `ldar` per read-set entry |
| commit (D.5) | empty redo: no lock, no tick; else lock distinct stripes, `wv := GVC.fetch_add(1) + 1`, validate (no `wv == rv + 1` shortcut), write back, release | `ldar` + `casal` per stripe; `ldaddal`; `ldar` per read-set entry; `stlr` per value and per stripe |

**Memory ordering.** M0's argument holds unchanged for every (orec, value) pair: the first orec
load is SeqCst (`ldar`, which an earlier `stlr` cannot pass), the value load Acquire, the recheck
Relaxed behind it; the writer's value store is a release (D.2 writes it SeqCst, the same `stlr`),
so a reader that sees the new value has the lock CAS in happens-before and its recheck sees
`TxLocked`. Nothing in it needs the orec and the value on one line or one orec per value. Stripes
change four things. (1) Every accessor of a location must find the same orec: the identity hash is
fixed at creation and address-independent (ADR-001) and the table size is fixed per session, so a
Relaxed load of H1 suffices (the hash was published with the object, ADR-015 H6; the orec load
depends on it by address). (2) One orec covers several locations: a holder for one makes readers and
writers of the others wait, and a version advanced for one fails the validation of the others, both
conservative (§16.7.1). (3) A commit can map two written locations to one stripe: it locks each
distinct stripe once, and validates a read-set entry on a stripe it locked against the remembered
version. (4) Versions are per stripe, and every release is above the stripe's previous version
(`max(GVC, v) + 1`, `max(wv, v + 1)`), so `orec == recorded version` still detects every
intervening write. Strong isolation and the SC litmus pass over stripes, with the two locations on
two stripes and on one ((6f)).

**Ground truth of aborts.** The workload's writes are increments, so a location's value counts its
committed writes: an abort is *true* when a location the attempt read (or was reading) no longer
holds the value the attempt read, after waiting for the hold that caused the abort to end, and
*false* otherwise. A commit that held a stripe for one of the attempt's locations and then failed
wrote nothing and counts as false. This can only overstate false aborts, and the inline-orec TM,
whose aborts are all true by construction, measures the overstatement (0.000 % over 1 M locations,
1.3 % over 1 024 locations at 16 threads). The classification runs in a second pass of each
configuration; Mcommits/s and the abort rate come from the unclassified pass.

**Baselines.** `relaxed-object` is a Relaxed load or store of the same objects' slots: the object
model's footprint and its address arithmetic without a protocol. `relaxed-atomic` and `versioned`
are M0's.

### Harness change: `par` measures the workers' span

M0's `par` stamped the start of the parallel phase on the main thread after its own
`Barrier::wait`. The diagnostic (6c'') shows that the main thread can return from the barrier up to
6 ms after the 16 workers started, and with 4-10 ms of work per thread that cut a 16-thread figure
to as little as 37 % of the workers' span (a stripes run read 0.98 ns per op for a span of
2.41 ns). It explains why M0's table (4) saw its relaxed baseline at 0.55 ns in one run and 1.03 ns
in the other, and why the preliminary runs 1-3 of this section showed six 16-thread cells at about
half their value. `par` now returns the span from the earliest worker start to the latest worker
end, each stamped by the worker; the conventions (barrier release, warm-up, median of 7,
`black_box`) are unchanged. M0's tables (1)-(5), printed by the same binary, keep their values
within run-to-run noise (table (4) relaxed baseline: 1.04 and 0.99 ns in runs 4 and 5).

### Machine and runs

Same machine and toolchain as above, measured on 2026-10-20. It was rebooted at about 09:03 and
was still indexing: Spotlight (`mds`, `mds_stores`, `corespotlightd`) and `fileproviderd` at 1-2
cores, as the integrator reported, and `mediaanalysisd` at up to 3.4 cores at 10:39. The
integrator's `scripts/check.sh` ran in the main checkout from about 10:30, so no run started before
10:48. Each full run started after three consecutive checks 15 s apart (no process above one core,
no `cargo`, `rustc` or `manytalk`, one-minute load below 4) or a manual check of the same. Monitors
(`macmon`, `powermetrics`, iStat Menus), the agent's own process and interactive apps (Safari,
DeepL) ran throughout, each well under a core.

| run | harness | start | `uptime` load (1/5/15 min) before | top processes before (% CPU) | duration |
|---|---|---|---|---|---:|
| 1 | without (6c') and `stripes-direct`; M0's `par` | 10:49:04 | 2.98 7.53 7.67 | PerfPowerServicesSignpostReader 99.7, Little Snitch 8.3, macmon 4.0 | 85 s |
| 2 | final rows; M0's `par` | 10:58:22 | 2.07 3.74 5.70 | appstoreagent 23.1, WindowServer 22.9, tccd 19.4, trustd 15.9 | 86 s |
| 3 | as run 2 | 11:01:53 | 2.84 5.29 6.15 | agent 23.7, WindowServer 7.3, macmon 4.9, Terminal 4.9 | 87 s |
| **4** | final (`par` returns the span) | 11:08:48 | 2.35 4.91 5.94 | WindowServer 20.0, agent 16.0, Little Snitch 7.4, iStat Menus 4.6 | 87 s |
| **5** | as run 4 | 11:13:07 | 3.54 5.95 6.38 | WindowServer 25.4, agent 23.4, Little Snitch 7.3, launchd 7.0 | 86 s |

The tables show run 4; "Reproducibility" lists where run 5 differs. Runs 1-3 are preliminary and
agree with runs 4-5 on every value the verdict uses, except the 16-thread cells the old `par`
understated.

### (6a) Single-threaded ns/op, 1 024 L1-resident locations

| orecs | random read (throughput) | random write (throughput) | dependent read chain (latency) |
|---|---:|---:|---:|
| relaxed-atomic | 0.38 | 0.35 | 0.89 |
| relaxed-object (the stripes' 128 objects, no orec) | 0.49 | 0.45 | 2.32 |
| versioned (inline orec, M0) | 0.91 | 1.88 | 1.35 |
| versioned-notick (inline orec, D.2's write) | 0.82 | 1.48 | 1.34 |
| **stripes 2^16** | **1.25** | 1.49 | 2.74 |
| **stripes 2^18** | **1.26** | 1.48 | 2.71 |
| **stripes 2^20** | **1.26** | 1.48 | 2.71 |
| stripes-scatter 2^18 (probe: an object's slots on unrelated lines) | 1.35 | 1.58 | 2.77 |
| stripes-direct 2^18 (probe: `mix = h + s`, no multiply) | 1.11 | 1.47 | 2.60 |

The striped read costs 1.24-1.26 ns at every size (both runs): 0.35-0.42 ns more than the inline
cell and 0.75-0.77 ns more than the same objects without a protocol. The hash load and the
multiply now lie on the path to the orec's `ldar`, and the orec lies on a second line. Without the
multiply (`direct`) the read costs 1.11 ns, still above the budget; scattering an object's slots
costs 0.1-0.2 ns more. The object model's own address arithmetic (index x 80) costs 0.11 ns per read
and 1.4 ns on the dependent chain (`relaxed-object`), which the stripes' chain inherits: their
protocol adds 0.4 ns of latency to it, as the inline cell adds 0.45 ns to `relaxed-atomic`. The
striped write (no tick) costs the same as the inline no-tick write, 1.48 ns.

### (6b) Memory-resident: 1 000 000 locations, aggregate Mops/s (ns/op per thread in parentheses)

| op | orecs | 1 | 2 | 4 | 8 | 16 |
|---|---|---:|---:|---:|---:|---:|
| read | relaxed-atomic (8 MB) | 2124 (0.5) | 4038 (0.5) | 7193 (0.6) | 13434 (0.6) | 14469 (1.1) |
| read | relaxed-object (10 MB: the stripes' objects, no orec) | 1551 (0.6) | 3070 (0.7) | 5737 (0.7) | 11130 (0.7) | 11804 (1.4) |
| read | versioned (16 MB) | 466 (2.1) | 932 (2.1) | 1613 (2.5) | 2641 (3.0) | 3202 (5.0) |
| read | **stripes 2^16** (10 MB + 512 KiB) | 472 (2.1) | 886 (2.3) | 1593 (2.5) | 3495 (2.3) | 3770 (4.2) |
| read | **stripes 2^18** (10 MB + 2 MiB) | 421 (2.4) | 806 (2.5) | 1529 (2.6) | 3093 (2.6) | 3307 (4.8) |
| read | **stripes 2^20** (10 MB + 8 MiB) | 260 (3.8) | 492 (4.1) | 992 (4.0) | 1827 (4.4) | 1920 (8.3) |
| write | relaxed-atomic | 1464 (0.7) | 2669 (0.7) | 5246 (0.8) | 3934 (2.0) | 4766 (3.4) |
| write | relaxed-object | 1451 (0.7) | 2774 (0.7) | 5375 (0.7) | 3768 (2.1) | 4126 (3.9) |
| write | versioned-notick | 333 (3.0) | 664 (3.0) | 1267 (3.2) | 124 (64.7) | 227 (70.5) |
| write | **stripes 2^16** | 270 (3.7) | 393 (5.1) | 489 (8.2) | 75 (106.2) | 127 (125.7) |
| write | **stripes 2^18** | 247 (4.0) | 453 (4.4) | 739 (5.4) | 77 (103.4) | 132 (120.9) |
| write | **stripes 2^20** | 228 (4.4) | 464 (4.3) | 861 (4.6) | 74 (107.5) | 134 (119.5) |

Read cost per thread over a baseline (run 4; run 5 in "Reproducibility"):

| reads | over | 1 | 2 | 4 | 8 | 16 |
|---|---|---:|---:|---:|---:|---:|
| versioned | relaxed-atomic | 4.55x | 4.33x | 4.46x | 5.09x | 4.52x |
| stripes 2^16 | relaxed-atomic | 4.50x | 4.56x | 4.51x | 3.84x | 3.84x |
| **stripes 2^18** | **relaxed-atomic** | **5.05x** | **5.01x** | **4.71x** | **4.34x** | **4.38x** |
| stripes 2^20 | relaxed-atomic | 8.16x | 8.20x | 7.25x | 7.35x | 7.54x |
| stripes 2^16 | relaxed-object | 3.29x | 3.47x | 3.60x | 3.18x | 3.13x |
| stripes 2^18 | relaxed-object | 3.69x | 3.81x | 3.75x | 3.60x | 3.57x |
| stripes 2^20 | relaxed-object | 5.96x | 6.24x | 5.78x | 6.09x | 6.15x |

Reads: at 2^16 and 2^18 a striped read costs what the 16-byte inline cell costs (2.1-2.8 ns
against 2.1-3.5 ns at 1-8 threads in both runs): the values are 8 bytes and the table stays
cache-resident. At 2^20, where 8 MiB of table and 10 MB of objects exceed the 16 MiB P-cluster L2,
it costs about 1.5x more. Against the same 8-byte values read relaxed, rule 2's baseline, every
placement is above 3x, the inline cell included (4.3-6.1x in both runs); against the stripes' own
objects without a protocol it is 3.1-4.3x at 2^16-2^18. Writes: a striped write moves two lines,
the orec's and the value's, where the inline cell moves one, so it costs 3.7-8.2 ns at 1-4 threads
against 2.9-3.3 ns, and 59-126 ns at 8-16 threads against 58-71 ns (the cross-cluster transfer of
table (2), twice). The smallest table makes concurrent writers meet on an orec line more often: at
4 threads a write costs 7.7-8.2 ns with 2^16 stripes, 5.4 ns with 2^18 and 4.6-5.0 ns with 2^20 in
four of the five runs (run 5: 7.9, 24.5 and 8.7). At 8-16 threads, where every write already pays a
cross-cluster transfer, the size makes no difference. (6e) isolates the line sharing.

### (6c) Global-binding pattern: 16 threads, 1 000 locations, 1 write per 10 000 reads

| orecs | locations | aggregate Mops/s | ns/op per thread |
|---|---|---:|---:|
| relaxed-atomic | 1 000 cells | 15420 | 1.04 |
| versioned | 1 000 cells | 9200 | 1.74 |
| inline orec (the fallback) | 1 000 bindings `{KEY, VALUE, OREC}` | 10253 | 1.56 |
| relaxed-object | 1 000 bindings `{KEY, VALUE}` | 13404 | 1.19 |
| **stripes 2^16** | 1 000 bindings `{KEY, VALUE}` | 6452 | 2.48 |
| **stripes 2^18** | 1 000 bindings `{KEY, VALUE}` | 6353 | **2.52** |
| **stripes 2^20** | 1 000 bindings `{KEY, VALUE}` | 5941 | 2.69 |
| stripes 2^18 | 125 objects x 8 slots (class-side state) | 6484 | 2.47 |

### (6c') Table size in the global-binding pattern: 1 000 bindings, ns/op per thread

| orecs | table pages the 1 000 orecs touch (16 KiB) | 4 threads | 16 threads |
|---|---:|---:|---:|
| inline orec binding (the fallback) | - | 0.89 | 1.61 |
| stripes 2^14 (128 KiB) | 8 | 1.25 | 2.35 |
| stripes 2^15 (256 KiB) | 16 | 1.32 | 2.44 |
| stripes 2^16 (512 KiB) | 32 | 1.33 | 2.51 |
| stripes 2^17 (1 MiB) | 64 | 1.34 | 2.54 |
| stripes 2^18 (2 MiB) | 128 | 1.36 | 2.55 |
| stripes 2^19 (4 MiB) | 252 | 1.43 | 2.76 |
| stripes 2^20 (8 MiB) | 433 | 1.49 | 2.71 |
| stripes-direct 2^18 (probe: `mix = h + s`) | 128 | 1.23 | 2.17 |

### (6c'') Who sets the 16-thread time (`cargo run --release -- diag`, 8 runs per layout)

Per op of one thread, in ns, over 8 runs of the final binary: `wall` as M0's `par` measured it (the
main thread's start to the last join), the workers' span (what `par` now returns), the own time of
the median and of the slowest worker (medians over the runs), the largest start skew between the
workers, and the most the main thread's start came after the first worker's. An earlier diagnostic
run before the `par` fix agreed within 0.1 ns.

| layout | wall (old `par`) | span | median worker | slowest worker | start skew, at most | main thread late, at most |
|---|---|---|---:|---:|---:|---:|
| relaxed-atomic cells | 0.40-1.35 | 1.07-1.35 | 0.80 | 1.14 | 0.62 | 0.68 |
| versioned cells | 0.64-1.82 | 1.74-1.82 | 1.10 | 1.76 | 0.03 | 1.10 |
| inline-orec bindings (the fallback) | 1.63-1.91 | 1.65-1.90 | 1.08 | 1.65 | 0.49 | 0.04 |
| stripes 2^18, 1 000 bindings | 0.98-2.47 | 2.41-2.71 | 1.44 | 2.44 | 1.02 | 1.44 |
| stripes 2^18, 125 objects x 8 slots | 2.37-2.52 | 2.41-2.51 | 1.48 | 2.42 | 0.50 | 0.05 |

With 16 readers a striped global read costs 2.4-2.7 ns per thread at 2^16-2^20 in both runs
(2.3-2.8 ns over the sweep's 2^14-2^20); the inline-orec binding costs 1.56-1.64 ns and the bare
inline cell 1.74-1.99 ns. Neither the table's TLB
reach nor its line count explains the difference. In the sweep (6c'), 8 pages (2^14) cost within
10 % of 128 (2^18), and class-side state whose orecs share lines (125 objects of 8 slots) costs
what scattered bindings cost. The difference is the per-read cost of (6a) again: the median worker
pays 1.44-1.48 ns per striped read against 1.08-1.10 ns per inline one, and the slowest worker,
which sets the 16-thread time in every layout, pays 1.4-1.7x its median (the start skew between
the workers is typically 0.01 ns per op). Without the multiply the stripes cost 2.17-2.24 ns, still
above 2 ns. Which cores the slow workers ran on could not be identified reliably (a background-QoS
thread visited CPUs 11-15 across three diagnostic runs).

### (6d) Transactions of 8 reads / 4 writes (RMW): commits/s, aborts and false aborts

Aborts are from the timed run. True and false aborts are from a second, classified run of the same
configuration, as shares of its commits + aborts.

| locations | threads | orecs and TM | Mcommits/s | ns/commit (per thread) | aborts | true aborts | false aborts | extensions per commit |
|---|---:|---|---:|---:|---:|---:|---:|---:|
| 1 000 000 | 1 | inline, M0 TM (table 3) | 31.78 | 31 | 0.00 % | | | |
| 1 000 000 | 1 | inline, D.3-D.5 TM | 19.06 | 52 | 0.00 % | 0.000 % | 0.000 % | 0.000 |
| 1 000 000 | 1 | **stripes 2^16** | 18.78 | 53 | 0.00 % | 0.000 % | 0.000 % | 0.000 |
| 1 000 000 | 1 | **stripes 2^18** | 17.99 | 56 | 0.00 % | 0.000 % | 0.000 % | 0.000 |
| 1 000 000 | 1 | **stripes 2^20** | 13.62 | 73 | 0.00 % | 0.000 % | 0.000 % | 0.000 |
| 1 000 000 | 4 | inline, M0 TM (table 3) | 28.35 | 141 | 0.01 % | | | |
| 1 000 000 | 4 | inline, D.3-D.5 TM | 29.97 | 133 | 0.01 % | 0.005 % | 0.000 % | 0.000 |
| 1 000 000 | 4 | **stripes 2^16** | 27.10 | 148 | 0.07 % | 0.004 % | 0.069 % | 0.001 |
| 1 000 000 | 4 | **stripes 2^18** | 28.74 | 139 | 0.02 % | 0.004 % | 0.016 % | 0.000 |
| 1 000 000 | 4 | **stripes 2^20** | 27.08 | 148 | 0.01 % | 0.005 % | 0.004 % | 0.000 |
| 1 000 000 | 16 | inline, M0 TM (table 3) | 13.03 | 1228 | 0.03 % | | | |
| 1 000 000 | 16 | inline, D.3-D.5 TM | 12.73 | 1257 | 0.02 % | 0.023 % | 0.000 % | 0.000 |
| 1 000 000 | 16 | **stripes 2^16** | 11.81 | 1355 | 0.33 % | 0.020 % | 0.308 % | 0.004 |
| 1 000 000 | 16 | **stripes 2^18** | 11.96 | 1338 | 0.10 % | 0.021 % | **0.077 %** | 0.001 |
| 1 000 000 | 16 | **stripes 2^20** | 12.06 | 1327 | 0.04 % | 0.020 % | 0.019 % | 0.000 |
| 1 024 | 1 | inline, M0 TM (table 3) | 48.50 | 21 | 0.00 % | | | |
| 1 024 | 1 | inline, D.3-D.5 TM | 26.31 | 38 | 0.00 % | 0.000 % | 0.000 % | 0.000 |
| 1 024 | 1 | **stripes 2^16** | 25.35 | 39 | 0.00 % | 0.000 % | 0.000 % | 0.000 |
| 1 024 | 1 | **stripes 2^18** | 25.35 | 39 | 0.00 % | 0.000 % | 0.000 % | 0.000 |
| 1 024 | 1 | **stripes 2^20** | 25.34 | 39 | 0.00 % | 0.000 % | 0.000 % | 0.000 |
| 1 024 | 4 | inline, M0 TM (table 3) | 19.35 | 207 | 5.07 % | | | |
| 1 024 | 4 | inline, D.3-D.5 TM | 18.16 | 220 | 5.18 % | 5.008 % | 0.130 % | 0.041 |
| 1 024 | 4 | **stripes 2^16** | 14.65 | 273 | 3.73 % | 3.582 % | 0.100 % | 0.035 |
| 1 024 | 4 | **stripes 2^18** | 14.66 | 273 | 3.70 % | 3.606 % | 0.060 % | 0.034 |
| 1 024 | 4 | **stripes 2^20** | 14.70 | 272 | 3.70 % | 3.609 % | 0.063 % | 0.034 |
| 1 024 | 16 | inline, M0 TM (table 3) | 9.60 | 1667 | 20.79 % | | | |
| 1 024 | 16 | inline, D.3-D.5 TM | 8.42 | 1899 | 16.59 % | 14.371 % | 1.284 % | 0.169 |
| 1 024 | 16 | **stripes 2^16** | 8.23 | 1944 | 16.41 % | 14.286 % | 1.350 % | 0.165 |
| 1 024 | 16 | **stripes 2^18** | 8.23 | 1945 | 16.60 % | 14.614 % | 1.245 % | 0.169 |
| 1 024 | 16 | **stripes 2^20** | 8.23 | 1944 | 16.69 % | 14.763 % | 1.277 % | 0.171 |

False aborts over 1 M locations at 16 threads are 0.077 and 0.071 % at 2^18 (true aborts 0.02 %),
0.30-0.31 % at 2^16 and 0.02 % at 2^20, so rule 3 passes at every size, at 2^18 with a 13x margin.
Over 1 024 locations the false share at 16 threads (1.2-1.4 %) is the classification's
overstatement, which the inline-orec TM shows at the same level (1.28-1.31 %). Throughput: the
D.3-D.5 TM is 1.7-2.0x slower than M0's TM single-threaded, because it validates every read
without the `wv == rv + 1` shortcut and loads orecs SeqCst while locking. Over 1 M locations at
16 threads, where the clock bounds both, it is within 2-4 %. Stripes add at most 8 % to the
D.3-D.5 TM at 2^16-2^18 single-threaded (2^20: +36-40 %) and 5-9 % over 1 M locations at 16
threads. Over 1 024 locations at 4 threads the striped TM is 23-24 % slower and aborts less
(3.7 % against 5.2 %): the extra line per written location lengthens the commit after its
validation, which changes the interleaving, not the conflicts.

### (6e) False-sharing probe: T writers, each on a location of its own, ns/write per thread

| layout (2^18 stripes) | 2 | 4 | 8 | 16 |
|---|---:|---:|---:|---:|
| stripes: private value lines, private orec lines | 2.4 | 2.4 | 2.5 | 3.8 |
| stripes: private value lines, all T orecs on one line | 16.5 | 12.9 | 173.4 | 1442.3 |
| stripes: one 16-slot object, thread t writes slot t (value and orec lines shared) | 97.8 | 185.5 | 354.6 | 1110.5 |
| inline cells (versioned-notick): private lines | 2.5 | 2.4 | 2.4 | 4.7 |
| inline cells (versioned-notick): adjacent, 8 per line | 16.7 | 72.4 | 162.0 | 493.5 |

**Writes show false sharing.** No data is shared here, so everything above the private-lines rows
(2.4 ns; 3.8-4.8 ns at 16 threads) is false sharing. Writers whose orecs share one line pay
12-20 ns at 2-4 threads, 170-200 ns at 8 and about 1.4 us at 16. Writers of neighbouring slots of
one object, whose values and orecs both share lines because `mix` gives consecutive slots
consecutive orecs, pay 98-1 110 ns. Adjacent inline cells pay 17-494 ns. Two unrelated locations
share an orec line with probability 16 / 2^18 (1 in 16 384), but every object's slots share one by
design. So hot class-side `var` slots of one class that several processes write share their orec
line as they share their value line, and padding them onto lines of their own takes a gap of 16
slot indices, which separates the orecs too. The measurement reports this and does not decide it
(D.1's last bullet).

### (6f) Sanity tests over stripes (also run by `cargo test --release`)

- **Strong isolation (spec 3.4) over stripes: PASS.** M0's test with the D.3-D.5 TM: 8 writers
  commit `x += d, y -= d`, 8 ordinary readers count a pair when x's stripe is unchanged after y was
  read. x and y on two stripes: 0 torn pairs in 29 822 530 consistent pairs over 581 367 commits
  (500 ms); on one stripe (two written locations sharing a stripe): 0 in 35 647 770 over 894 183.
  Negative control (one writer stores both values without holding the stripes): 1 397 829 torn
  pairs in 162 140 283 (two stripes), 1 939 365 in 157 927 696 (one stripe).
- **SC store-buffering litmus (spec 3.3) over stripes: PASS.** 200 000 gated rounds of D.2's
  write and read: both-stale = 0 with the two locations on two stripes and on one.
- Unit tests: the table's encoding, alignment and wrap; `mix` and the index distribution; a commit
  whose write set shares a stripe (one lock, one release above the old version), a read-set stripe
  the commit itself locked, a false and a true conflict and their classification; the lazy clock
  (an ordinary write leaves the clock behind, the transactional read raises it before extending,
  a read-only commit takes no lock and no tick); B.9's settlement (the younger commit releases and
  retries, the older waits).

### Reproducibility (runs 4 and 5)

Of the 420 values of section (6), 316 agree within 5 %. Every value the verdict uses stays on the
same side of its budget in both runs: the L1 read, the 16-reader reads and the inline binding agree
within 5 %, the false-abort share at 2^18 within 8 % (0.077 and 0.071 %), the stripes' rule-2
ratios within 11 %. The differences above 5 % are:

- the 16-thread cells of (6b) and (6c) (5-14 %);
- the stripes' ratio to `relaxed-atomic` in (6b) (run 5 at 2^18: 5.66, 5.11, 4.78, 4.11, 4.11x; at
  2^16: 3.90-4.41x; at 2^20: 7.16-7.50x);
- the memory-resident writes at 1-8 threads, up to 4.5x (stripes 2^18 at 4 threads: 5.4 and
  24.5 ns), probably the placement of the writers across the two P-clusters;
- single-threaded transactions over 1 M locations (6-8 %);
- the contended rows of (6e) (8-17 %).

Runs 1-3 agree with runs 4-5 on (6a), (6b) reads, (6d) and (6f) within the same spread.

### Threats to validity

- **Machine.** The machine was still indexing after a reboot. Monitors and interactive apps ran.
  macOS offers no CPU pinning, so the 16-thread rows include the E-cores and are set by the slowest
  worker, 1.4-1.7x the median worker in every layout ((6c'')).
- **Object model.** The model has two header words and 8 slots per object, and the read loads the
  hash from H1. In the VM the access barrier loads H1 anyway, for the ownership tag, so a striped
  read there pays the multiply and the second line but not a separate header load. The H1 to orec
  dependency stays. The object rows also carry the harness's own address arithmetic:
  `relaxed-object` costs 0.11 ns more per read and 1.4 ns more per chain step than
  `relaxed-atomic`. The verdict uses the raw numbers, which is conservative for stripes.
- **Memory-resident.** 1 M locations with 8-18 MB footprints straddle the 16 MiB P-cluster L2, so
  these rows mix L2 and SLC/DRAM hits, as M0's did.
- **Classification.** Commits that held a stripe for one of an attempt's locations and then failed
  count as false. The classified pass waits on the abort path for the hold that caused the abort to
  end. Its abort rates agree with the timed pass within 0.01 points over 1 M locations and within
  1 point over 1 024.
- **TM model.** Ages come from the clock, not a session counter. Retries follow table (3)'s
  convention: immediate, with fresh locations, without B.9's backoff. There is no code epoch.
- **One machine, one compiler, one identity-hash stream.** The false-abort rates depend on the
  collisions of that seeded stream.

### Verdict

1. **Rule 1 fails at every size.** The L1 read costs 1.24-1.26 ns (1.11 ns without the multiply)
   against 1 ns; with 16 readers in the global pattern it costs 2.4-2.7 ns per thread (2.2 ns
   without the multiply) against 2 ns. The inline-orec binding costs 1.56-1.64 ns.
2. **Rule 2 fails at every size.** The read costs 3.8-5.7x the relaxed load at 2^16-2^18 and
   7.2-8.2x at 2^20. In absolute terms it matches the inline cell at 2^16-2^18, which is itself
   4.3-6.1x the same baseline.
3. **Rule 3 passes at every size.** False aborts are 0.07-0.08 % at 2^18, 0.30-0.31 % at 2^16 and
   0.02 % at 2^20.
4. **Outcome: the fallback.** The default fails more than rule 3 and no size passes, so `var`
   bindings take the inline orec `global_binding { KEY, VALUE, OREC }`. Shared regions'
   objects, region-0 objects and class-side `var` slots keep stripes. Rule 3 gives no reason to
   leave 2^18, and a larger table makes reads slower. Their costs at 2^18 as measured: 1.24-1.26 ns
   per L1 read, 2.4-2.8 ns per memory-resident read at 1-8 threads, and 2.4-2.5 ns per thread with
   16 readers, the last for class-side state too.
5. **Writes show false sharing.** Writers whose orecs or values share a line pay 12 ns to 1.4 us
   per write. The padding is left to the integrator.

## Reproduce

```
cd spikes/versioned-cell
cargo test --release              # 15 sanity/unit tests (8 + 7 for stripes), about 1 s
cargo run --release               # all tables, (1)-(6f), about 90 s
cargo run --release -- stripes    # section (6) only, about 45 s
cargo run --release -- diag       # table (6c''), macOS only, about 5 s
```
