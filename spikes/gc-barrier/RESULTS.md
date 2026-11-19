# Spike `gc-barrier`: a first reading of what the collector's barriers cost

Status: measured 2026-11-10 on the release machine; slice WS-P8.3 (ADR-031 K row 4, E step 3, L;
ADR-030A F.5, F.6, I.3, I.5, I.6, I.11, E.3; ADR-030 J.3, P8.3). Code: `src/` (std only);
`analyse.py` builds the tables from the runs' output. Extended 2026-11-18 by slice WS-Z2 (ADR-033
D.3): zoning's rows on both machines (section 12, `analyse_z.py`, `zcosts.tsv`) and parts A and B
on x86-64 (section 13).

**This spike produces numbers and nothing else.** It sets no limit, gives no verdict and does not
weigh a barrier against a pause; those are the administrator's (ADR-031 L.2). No model: real time on
a compiled spike. Run: `cargo run --release -- [--part a|b|all|z|s|zs] [--qos p|e] [--rounds N]
[--quick] [--threads K,K,..] [--share-rounds N]`.

## 1. Summary as read

Costs in **ns per store or per load**, so that a sample's store and load rates (the census, a later
slice) can turn them into time. Arm64 only, release machine, performance cores (QoS
user-interactive), layout L0, median of 5 runs of 61 rounds each. L1 (a second layout) is in
section 5. Every state of a form is the same machine code; only the data differs.

| Fast path (tight loop, ns per operation) | Store | Load |
|---|---:|---:|
| No barrier: the loop's own cost | 0.340 | 0.427 |
| Kind table, holder L1 (ADR-030 J.3 K) | +0.155 | |
| Kind table, holder global, no cycle (slow path always) | +0.863 | |
| Kind table, in a cycle, record old and new | +1.913 | |
| Header bit, clear (ADR-030 J.3 H; against a loop that loads H0) | +0.147 | |
| Header bit, set, no cycle | +0.845 | |
| Flag test, clear (ADR-030A F.6 a) | +0.037 | |
| Flag set, old immediate / `New` line (out-of-line exit) | +0.874 / +0.873 | |
| Flag set, recorded (includes the amortised hand-in) | +3.165 | |
| Flag + old inlined, clear / old immediate (F.6 b) | +0.027 / +0.304 | |
| Compactor's flag, clear (I.5, every physical access) | +0.147 | +0.069 |
| Compactor's flag, set, target not selected | +0.155 | +0.139 |
| Compactor's flag, selected: translated every access | +4.898 | +4.954 |
| Value bit, not stale (I.11) | +0.130 | +0.102 |
| ADR-002 access check on a hit, for scale | +0.294 | +0.374 |
| `fence(SeqCst)`, for scale | +0.323 | |
| CAS AcqRel / Relaxed, uncontended, for scale | +1.283 / +1.252 | |

The flag test, the header bit and the compactor's flag are each one byte or word load and one branch
in these loops; the layout (L1) moves the small ones by up to 0.15 ns (`fi-off` +0.179 in L1).
The interpreter shapes do not resolve these fast paths (5.3, 5.4; section 9).

| Slow path, P cores, L0 | p50 | p90 | p99 | p99.9 | max as read |
|---|---:|---:|---:|---:|---:|
| Store barrier, record into the buffer, per record (batch of 64, no hand-in) | 2.0 | 2.6 | 3.9 | 4.5 | 315 |
| Hand-in of a full buffer, alone (single reading; see section 6 on the empty pool) | 83 | 125 | 125 | 125 | 16 810 |
| Translation, warm table, per lookup (batch of 32) | 1.3 | 1.3 | 2.6 | 2.6 | 623 |
| Translation, warm table, 16 entries per line, per lookup (batch of 32) | 11.7 | 11.7 | 13.0 | 15.6 | 736 |
| Translation, 155 MB of tables, per lookup (single reading) | 83 | 125 | 209 | 292 | 22 059 |
| Wait on a copier, object of 16 bytes, mutator at the claim | 83 | 84 | 84 | 125 | 125 |
| Wait on a copier, 4 KiB | 292 | 334 | 334 | 375 | 11 893 |
| Wait on a copier, 64 KiB | 3 542 | 3 584 | 3 709 | 7 208 | 34 601 |
| Wait on a copier, 64 KiB, arriving partway | 3 101 | 3 875 | 4 125 | 7 042 | 55 285 |

All in ns, as read; in the batch rows the column is the batch's time divided by the events in it,
which is what section 4.3 says it can and cannot show (a batch row's maximum is that batch's time
divided by its k). On the efficiency cores most rows read 3 to 9 times these (section 7; `fence`'s
difference is smaller there, and the load-side `c-off` difference reads below zero). The maximum
columns are not attributed: in one reading the spike cannot tell an operating-system interruption
from the path's own work (section 9).

## 2. Machine and binaries

| | |
|---|---|
| Machine | The release machine: Apple M4 Max, 12 performance + 4 efficiency cores, 16 KB pages |
| Clock | `cntvct_el0`: a new value every 41.67 ns (24 MHz), the **quantum** of every single reading (`META quantum_ns`). On this macOS the value read moves by about 41.67 per quantum, so a difference of readings is close to nanoseconds: the binary calibrates its unit against `Instant` at start (`META ns_per_unit`: 1.0000) |
| OS, toolchain | macOS 27.2, rustc 1.99.1 (LLVM 23.1.1), `opt-level = 3`, `codegen-units = 1` |
| Build | From a `git archive` of commit 300b0c90, each in a target directory of its own |
| L0 | SHA-256 `7b83384164ab13d8596e7502e7079784189f185695c572204a1eac66c1fd027f` |
| L1 (`-C metadata=placement-1`, code moved, checked with `nm`) | SHA-256 `c75b939aa38ed0e8028a9ccce0468e2f3e5af87cab6789e4648700f14fd13d25` |
| U0 (L0's sources, without the unroll setting, part A only) | SHA-256 `14833300ee6c0fe533f4fe8aebdeb31756a1d88721010350a01dc8dfc3f03190` |

L0 and L1 are the two layouts of the round rules (ADR-028 L.3), on the spike: the second adds
`-C metadata=placement-1`. `tools/platform_study.py seed` checks `step::<Plain>`, which this binary
does not have, so the move was checked by the barrier loops' addresses in `nm` instead (they
differ between L0 and L1). A form's rows at the two layouts show how much of a difference is
placement.

The counter's value moves by about 41.67 per quantum, not by one: differences of readings are
close to nanoseconds (`ns_per_unit` read 0.99999 to 1.00000 in every run) in steps of the quantum.
A few readings in ten thousand of `timer.floor` are other values (17, 18, 58, 59); I did not find
out why, and they do not change a median.

## 3. What was measured

### 3.1 The forms (`src/fast.rs`; each `const` generic, one binary, the states are data)

| Form (lane prefix) | Record | The test in the loop | Instructions added (arm64, tight store) |
|---|---|---|---|
| Kind table (`k`) | ADR-030 J.3 K | one byte of a table per 512-byte granule of the holder's address (`L1` or slow path) | `sub`, `lsr`, `ldrb`, `cmp`, `b.ne` |
| Header bit (`h`) | ADR-030 J.3 H | bit 6 of H0; `h0-load` is the loop that loads H0 with no test (the interpreter's already-loaded word) | `ldr`, `tbnz` |
| Flag (`f`) | ADR-030A F.6 (a) | the worker's flag byte, out-of-line slow path | `ldrb`, `tbnz` |
| Flag + old (`fi`) | ADR-030A F.6 (b) | flag, then the old value loaded and filtered inline (`ldr`, `and`, `cmp`, `ccmp`, `b.ne`) | `ldrb`, `tbz` (the rest only when set) |
| Compactor's flag (`c`) | ADR-030A I.5, I.11 flag | RELOC bit of the flag byte on every physical access; set: the `cset` byte | `ldrb`, `tbz` (+ `sub`, `lsr`, `ldrb`, `cbnz` when set) |
| Value bit (`v`) | ADR-030A I.11 value bit | space bit and tag of the word: the loaded word on a load, the store's target on a store (a reading of the ADR: I.11 only names the loaded word) | `and`, `cmp`, `b.eq` (the mask materialised once, outside the loop) |
| `auth` | ADR-002 as built (`mt_authority::barrier::dispatch`), for scale | H1's tag, reserved tags and region 0, the per-operation tag set | `ldr`, `lsr`, `cmp`, `b.ls`, `ubfx`, `ldr`, `cmp`, `b.eq` |
| `fence`, `cas-ar`, `cas-rlx` | for scale | `dmb ish` on every store; `casal`/`cas` on a private word | |

Each form runs in each state:

| State | Meaning |
|---|---|
| `off` | The form's flag clear; `k-l1` and `h-clear` are the **engaged-holder-passes** state (the test runs, no slow path); ADR-030's not-engaged state is a mode twin, identical to `none` (no instruction) |
| no record | `f-imm` (the old word is not a reference), `f-new`/`fi-new` (a `New` line), `k-global`/`h-set` (holder not L1, no cycle: the slow path always, ADR-030 J.3), `c-on` (not selected), `v-no` |
| records | `f-rec`, `fi-rec`, `k-cycle`, `h-cycle`: the old value (F.5) or old and new (J.3) into a per-worker buffer of 1 024 words, the hand-in amortised |
| translated | `c-hit`, `v-hit`: **every** access translates through the side table with no healing, a worst case no program has |

Not modelled: ADR-030A F.2 row 2's insertion half (`WINDOW`); the value's kind and escaped-bit work
of J.3 K's slow path; F.6's card table (candidate (c), which the slice does not ask for); healing
under I.11 item 2.

### 3.2 The shapes

- **Tight store and tight load** (`tight_store`, `tight_load`): the stream of holders and values
  from arrays, the operation, nothing else. Holders are 512 objects of 16 words (a 64 KiB heap of
  128-byte objects), the authority spike's model.
- **Interpreter** (`interp`, the authority spike's: a 16-way jump table, an operand stack, a
  receiver register, 69 % reads of slot accesses): the 256-word block tiled (`interp-tiled`,
  predictable dispatch) and the random stream (`interp-random`, the dispatch-bound shape). Unlike
  the authority spike a stored value keeps the lane's tag bits (`(x & VAL_CLEAR) | tag`), so a
  lane's old and new values are of one kind; every form pays that, the baseline too.

### 3.3 The slow paths (`src/slow.rs`)

- **Record**: `f-rec`'s slow path on a store (old word, filters, append to the buffer) with a marker
  thread draining full buffers; batches of 64 and 256, or a single reading of the hand-in. The
  control (`b1.control`) is the same loop with the flag clear.
- **Translation** (I.3): tables of 1 to 1 024 blocks (one block is 256 KiB of lines), the block's
  `cset` byte, then lookup by line and a scan of its entries (1 or 16 per line; `last`: always the
  last entry). Uniformly random blocks, lines and entries; `big` is 9.7 MB of tables (within one
  cluster's 16 MiB L2), `cold` 155 MB (beyond it).
- **The wait on a copier** (I.6): two threads. A mutator's store loses the CAS and waits for
  `Copied`. Object sizes 16 B to 64 KiB (`0 B` is the protocol alone). `at-claim` forces the
  mutator to arrive at the copy's start (the copier spins on `arrived` after its claim, so the
  reading includes one extra coherence hop, which the 0 B row shows); `partway` arrives a random
  time into the copy and a mutator that finds it already copied is counted, not timed (`late=`).
  Copies are of warm memory (one body per size), word by word `Relaxed`.

## 4. Method

### 4.1 One hold (the quiet-window protocol, ADR-028 L.3, the round rules)

Hold H1, 15:22:53 to 16:00:19 (37.4 min, projected 22 min, see 4.5): the measuring lock, a floor of
ten readings (median 2.93 %), a settle guard before every run and a reading after it. Each run is
the whole binary: part A, then part B, in the order L0-P, L0-E, L1-P, L1-E, U0-P, five rounds of
that order (the U0 runs part A only).

### 4.2 Part A

Round-robin over the lanes (authority spike protocol): 5 warm-up + 61 timed rounds; each lane-run
executes the whole shape (2^20 operations for the tight loops; a 1 Mi-word program for the
interpreters), timed with `Instant`, the median of its rounds. Each run's lane median, then the
median over the runs. **Δ per store** is the run's lane minus its baseline, divided by the stores
in the program (per access for `c`, `v`, `auth`: reads plus writes), median over the runs, the
range of the runs beside it. Same data for every lane. `none` is the baseline; the `h-*` rows are
against `h0-load` (the loop that loads H0 and tests nothing). `Δ %` is against the baseline's
ns/op.

### 4.3 Part B and what a percentile over batches means

A single reading of `cntvct_el0` resolves one quantum, 41.67 ns; anything shorter reads as 0 or 41
or 42 (the differences of readings come in quantum steps). So:

- **Single readings** (k = 1): the hand-in, the wait, the cold translation. Each value is a whole
  number of quanta, so a percentile like 83 means two quanta, and a reading of 0 means below one.
- **Batches** (k = 32 or 64 or 256): a batch's time is read once around `k` events, and the
  distribution is over batches; each column is `batch time / k`. A batch percentile **does not
  give the event's percentile**. The median over batches is close to the median event only if the
  events are alike (a tail event is spread over its batch); a batch's p99 says that about 1 % of
  batches held something slow, not how slow one event was; a batch maximum holds whatever
  interrupted that batch. Comparing `k` = 64 and 256 shows
  how much a column depends on the batch size. Batches of 64 and 256 give different per-record
  medians (2.0 against 3.4 ns). That difference is **not explained here**: one candidate is the
  first touch of a buffer the marker has just read, which lands differently in batches of each
  size, but no row isolates it, so neither figure should be read as the record's own cost.
- `timer.floor` reads two consecutive counters: its distribution is the floor of any single
  reading.

### 4.4 Loop unrolling is off, and what that changes (the integrator's condition)

Every binary is built with `-C llvm-args=-unroll-count=1` (`.cargo/config.toml`) so that LLVM does
not unroll the loops. Without it LLVM unrolls `tight_load<none>`, the load-side baseline, four
times over (its code grows from 80 to 296 bytes); no other tight loop changes size. The baseline
would then be cheaper by the unrolling, not only by the absence of a barrier. **The row without the
setting** (U0, the same sources with the setting's file removed, part A, P cores, five runs):

| | `none` ns/load | `c-off` ns/load | `c-on` ns/load | `v-no` ns/load | `auth` ns/load |
|---|---:|---:|---:|---:|---:|
| With the setting (L0) | 0.427 | 0.493 | 0.563 | 0.527 | 0.799 |
| Without it (U0) | 0.345 | 0.489 | 0.558 | 0.518 | 0.791 |

The forms are within 0.01 ns and the baseline moves by 0.08 ns: `c-off`'s Δ on loads would read
+0.144 instead of +0.069, about twice. The tight-store loops are not unrolled either way
(0.340 against 0.334 ns, `f-off` 0.378 against 0.373 ns). Each interpreter instantiation is 120
bytes larger without the setting: for `interp<none>`, compared with register names ignored, the
differences are in the prologue, the cold `trap` call and the epilogue's stack-summing loop, and
the dispatch and handlers are the same instructions (the other eleven were compared by size only).
The setting is the spike's own: it keeps every loop at one operation per iteration, so that a form
and its baseline are compared like for like.

### 4.5 Marks and the control

A run read at 5 % or more before or after is marked and run again once, the second try kept (the
round rules; the driver). Readings before a run were all below 5 % (4.97 at most), so every mark
comes from the reading after the run: 19 of the 25 kept tries are marked (over all 46 tries the
after-reading has a median of 6.2 % and a maximum of 21.9 %). The hold ran 37.4 min instead of the
projected 22 because of the repeats, within its bound. **The marks are reported, not cleared:**
the tables use the kept tries as they are.

**The control (hold H2, 16:47:45 to 16:50:26, one only).** The same reading right after four kinds
of process, three times each:

| Process | Reading after it (%, three times) |
|---|---|
| `/usr/bin/true` | 4.03, 3.46, 3.04 |
| A CPU-bound spin of 15 s, normal QoS | 3.04, 3.64, 4.35 |
| A CPU-bound spin of 15 s, background QoS | 3.00, 18.55, 2.76 |
| `gc-barrier --quick --qos p` (0.8 s) | 3.70, 3.67, 2.99 |

Eleven of the twelve readings are below 5 %. **The control does not explain the marks**: a no-op, a
CPU-bound process and a short run of this binary do not reproduce the high readings. It did not
run the full-length binary, which is what H1 ran, so it rules out neither the run's own tail nor
an outside disturbance. **The marks are unexplained**, and by the integrator's ruling no further
control was run. What the records do show: the six unmarked tries of H1 read within the range of
the marked tries of their configuration, or at most 0.002 ns outside it, on the rows compared
(`none`, `f-off` and `k-l1` of the tight store loop, `none` of the tight load loop; for the runs
with a part B, `b1.record.k64` and the 64 KiB wait). L0 on efficiency cores has no unmarked try to
compare, and six tries on a few rows do not clear the other nineteen.


### 4.6 QoS: how the efficiency cores are reached here (the integrator's condition)

Part C runs the same binary under `pthread_set_qos_class_self_np`: QoS user-interactive for the "P"
rows and QoS background for the "E" rows, in the main thread and in the threads it spawns.
**This is how efficiency cores are reached on macOS, and it is not a pin**: a macOS process cannot
pin a thread to a core; background QoS keeps a thread on the efficiency cores as far as the system
chooses. Which core a thread really ran on was read with
`pthread_cpu_number_np` (section 7). A P-versus-E difference therefore mixes the core's kind, its
frequency under this QoS, and whatever else the scheduler's background band does; it cannot be
read as the efficiency cores' own cost at full clock.

## 5. Part A: the fast paths, as read

Columns: `L0 P ns/op` and `Δ` (ns per store or access against the row's baseline, median of the
runs) on performance cores at layout L0, `Δ %` of the baseline's ns/op, the range of the runs,
then the same Δ at L1 (P) and for E cores (L0, L1). `unit` is what the Δ is per.



### 5.1 tight-store (a store per iteration, no dispatch)

| form and state | L0 P ns/op | L0 P Δ | Δ % | range L0 P | L1 P Δ | L0 E ns/op | L0 E Δ | L1 E Δ | unit |
|---|---:|---:|---:|---|---:|---:|---:|---:|---|
| none: no barrier | 0.340 | +0.000 |  | +0.000 to +0.000 | +0.000 | 3.20 | +0.000 | +0.000 | op |
| h0-load: H0 loaded, no test (the interpreter's already-loaded word) | 0.360 | +0.020 | +5.8 % | +0.018 to +0.020 | +0.020 | 3.51 | +0.302 | +0.297 | store |
| k-l1: K: kind byte, holder L1, test passes | 0.495 | +0.155 | +45.6 % | +0.154 to +0.156 | +0.102 | 4.56 | +1.356 | +1.354 | store |
| k-global: K: holder global, slow path, no cycle | 1.203 | +0.863 | +254.0 % | +0.851 to +0.869 | +0.853 | 5.38 | +2.175 | +2.183 | store |
| k-cycle: K: holder global, cycle on, record old+new | 2.253 | +1.913 | +562.9 % | +1.905 to +1.927 | +1.902 | 10.45 | +7.247 | +7.265 | store |
| h-clear (vs h0-load): H: H0 bit 6 clear (loads H0) | 0.507 | +0.147 | +41.0 % | +0.145 to +0.149 | +0.146 | 3.74 | +0.256 | +0.254 | store |
| h-set (vs h0-load): H: bit set, slow path, no cycle | 1.205 | +0.845 | +235.0 % | +0.833 to +0.849 | +0.827 | 5.83 | +2.316 | +2.313 | store |
| h-cycle (vs h0-load): H: bit set, cycle on, record | 2.260 | +1.900 | +528.4 % | +1.888 to +1.928 | +1.900 | 11.21 | +7.739 | +7.872 | store |
| f-off: F: flag clear | 0.378 | +0.037 | +11.1 % | +0.035 to +0.039 | +0.038 | 3.34 | +0.138 | +0.134 | store |
| f-imm: F: flag set, slow path, old immediate (early exit) | 1.214 | +0.874 | +257.3 % | +0.862 to +0.879 | +0.861 | 5.76 | +2.559 | +2.568 | store |
| f-new: F: flag set, old ref, line New (filtered) | 1.214 | +0.873 | +257.1 % | +0.864 to +0.877 | +0.865 | 7.35 | +4.131 | +4.191 | store |
| f-rec: F: flag set, old ref, recorded | 3.505 | +3.165 | +931.4 % | +3.103 to +3.188 | +3.106 | 8.55 | +5.346 | +5.348 | store |
| fi-off: FI: flag clear | 0.368 | +0.027 | +8.2 % | +0.026 to +0.029 | +0.179 | 3.44 | +0.230 | +0.229 | store |
| fi-imm: FI: flag set, old immediate | 0.644 | +0.304 | +89.5 % | +0.302 to +0.307 | +0.390 | 5.19 | +1.984 | +1.976 | store |
| fi-new: FI: flag set, old ref, New line | 1.222 | +0.881 | +259.5 % | +0.875 to +0.887 | +1.088 | 7.10 | +3.891 | +3.902 | store |
| fi-rec: FI: flag set, recorded | 3.566 | +3.225 | +949.2 % | +3.186 to +3.252 | +3.129 | 8.30 | +5.094 | +5.097 | store |
| c-off: C: RELOC clear | 0.487 | +0.147 | +43.4 % | +0.145 to +0.148 | +0.148 | 3.37 | +0.158 | +0.151 | access |
| c-on: C: RELOC set, target not selected | 0.496 | +0.155 | +45.8 % | +0.154 to +0.157 | +0.157 | 4.26 | +1.064 | +1.176 | access |
| c-hit: C: selected, translated | 5.238 | +4.898 | +1441.1 % | +4.844 to +4.938 | +4.702 | 26.45 | +23.252 | +23.180 | access |
| v-no: V: value bit, not stale | 0.471 | +0.130 | +38.5 % | +0.129 to +0.133 | +0.130 | 3.91 | +0.701 | +0.692 | access |
| v-hit: V: stale, translated | 5.112 | +4.771 | +1404.0 % | +4.746 to +4.817 | +4.763 | 26.26 | +23.057 | +23.067 | access |
| auth: ADR-002 check (hit) | 0.634 | +0.294 | +86.5 % | +0.290 to +0.317 | +0.304 | 5.66 | +2.449 | +2.448 | access |
| fence: fence(SeqCst) per store | 0.663 | +0.323 | +95.1 % | +0.319 to +0.326 | +0.320 | 3.28 | +0.076 | +0.069 | store |
| cas-ar: CAS AcqRel per store | 1.623 | +1.283 | +377.6 % | +1.258 to +1.301 | +1.253 | 5.30 | +2.102 | +2.094 | store |
| cas-rlx: CAS Relaxed per store | 1.593 | +1.252 | +368.6 % | +1.220 to +1.271 | +1.223 | 5.28 | +2.075 | +2.065 | store |

### 5.2 tight-load (a load per iteration, no dispatch)

| form and state | L0 P ns/op | L0 P Δ | Δ % | range L0 P | L1 P Δ | L0 E ns/op | L0 E Δ | L1 E Δ | unit |
|---|---:|---:|---:|---|---:|---:|---:|---:|---|
| none: no barrier | 0.427 | +0.000 |  | +0.000 to +0.000 | +0.000 | 3.51 | +0.000 | +0.000 | op |
| c-off: C: RELOC clear | 0.493 | +0.069 | +15.6 % | +0.064 to +0.072 | +0.069 | 3.44 | -0.065 | -0.072 | access |
| c-on: C: RELOC set, target not selected | 0.563 | +0.139 | +31.9 % | +0.133 to +0.144 | +0.144 | 4.18 | +0.678 | +0.713 | access |
| c-hit: C: selected, translated | 5.375 | +4.954 | +1159.9 % | +4.760 to +5.054 | +4.660 | 27.22 | +23.714 | +23.782 | access |
| v-no: V: value bit, not stale | 0.527 | +0.102 | +23.5 % | +0.098 to +0.108 | +0.096 | 4.30 | +0.793 | +0.796 | access |
| v-hit: V: stale, translated | 1.514 | +1.085 | +254.8 % | +1.068 to +1.090 | +1.071 | 13.73 | +10.218 | +10.229 | access |
| auth: ADR-002 check (hit) | 0.799 | +0.374 | +87.4 % | +0.370 to +0.378 | +0.365 | 6.67 | +3.166 | +3.188 | access |

### 5.3 interp-tiled (the authority spike's predictable dispatch)

| form and state | L0 P ns/op | L0 P Δ | Δ % | range L0 P | L1 P Δ | L0 E ns/op | L0 E Δ | L1 E Δ | unit |
|---|---:|---:|---:|---|---:|---:|---:|---:|---|
| none: no barrier | 0.675 | +0.000 |  | +0.000 to +0.000 | +0.000 | 4.20 | +0.000 | +0.000 | op |
| h0-load: H0 loaded, no test (the interpreter's already-loaded word) | 0.608 | -0.444 | -9.9 % | -0.473 to -0.418 | +0.204 | 4.10 | -0.621 | -0.618 | store |
| k-l1: K: kind byte, holder L1, test passes | 0.608 | -0.417 | -9.8 % | -0.423 to -0.409 | +0.253 | 4.24 | +0.226 | -0.591 | store |
| k-global: K: holder global, slow path, no cycle | 0.862 | +1.158 | +27.7 % | +1.120 to +1.171 | +1.690 | 4.76 | +3.505 | +3.275 | store |
| k-cycle: K: holder global, cycle on, record old+new | 0.845 | +1.063 | +25.3 % | +1.046 to +1.070 | +1.651 | 5.22 | +6.323 | +4.983 | store |
| h-clear (vs h0-load): H: H0 bit 6 clear (loads H0) | 0.659 | +0.341 | +8.4 % | +0.285 to +0.391 | +0.218 | 4.21 | +0.664 | +0.863 | store |
| h-set (vs h0-load): H: bit set, slow path, no cycle | 0.940 | +2.075 | +54.6 % | +2.059 to +2.117 | +1.694 | 4.74 | +4.004 | +4.293 | store |
| h-cycle (vs h0-load): H: bit set, cycle on, record | 0.862 | +1.589 | +41.7 % | +1.579 to +1.627 | +1.819 | 5.17 | +6.678 | +6.809 | store |
| f-off: F: flag clear | 0.650 | -0.172 | -3.6 % | -0.221 to -0.102 | +0.447 | 4.11 | -0.473 | -0.575 | store |
| f-imm: F: flag set, slow path, old immediate (early exit) | 0.877 | +1.237 | +30.0 % | +1.215 to +1.282 | +1.887 | 4.75 | +3.441 | +3.646 | store |
| f-new: F: flag set, old ref, line New (filtered) | 0.891 | +1.327 | +32.1 % | +1.296 to +1.357 | +1.876 | 4.75 | +3.397 | +3.375 | store |
| f-rec: F: flag set, old ref, recorded | 0.830 | +0.963 | +23.1 % | +0.952 to +0.994 | +1.584 | 4.79 | +3.684 | +3.644 | store |
| fi-off: FI: flag clear | 0.644 | -0.199 | -4.6 % | -0.212 to -0.187 | +0.343 | 4.25 | +0.292 | +0.341 | store |
| fi-imm: FI: flag set, old immediate | 0.644 | -0.220 | -4.6 % | -0.226 to -0.164 | +0.650 | 4.11 | -0.549 | +0.358 | store |
| fi-new: FI: flag set, old ref, New line | 0.977 | +1.893 | +44.8 % | +1.837 to +1.914 | +2.533 | 4.89 | +4.256 | +4.262 | store |
| fi-rec: FI: flag set, recorded | 0.852 | +1.098 | +26.3 % | +1.039 to +1.153 | +1.835 | 4.77 | +3.547 | +3.572 | store |
| c-off: C: RELOC clear | 0.993 | +0.573 | +47.2 % | +0.540 to +0.579 | +0.747 | 5.03 | +1.496 | +1.538 | access |
| c-on: C: RELOC set, target not selected | 0.803 | +0.227 | +19.0 % | +0.214 to +0.238 | +0.480 | 4.49 | +0.525 | +0.510 | access |
| c-hit: C: selected, translated | 1.761 | +1.972 | +161.0 % | +1.955 to +1.985 | +2.144 | 8.84 | +8.397 | +8.426 | access |
| v-no: V: value bit, not stale | 0.837 | +0.293 | +24.1 % | +0.274 to +0.303 | +0.446 | 4.48 | +0.504 | +0.744 | access |
| v-hit: V: stale, translated | 1.760 | +1.965 | +160.9 % | +1.922 to +1.969 | +2.136 | 8.41 | +7.611 | +7.639 | access |
| auth: ADR-002 check (hit) | 0.764 | +0.163 | +13.3 % | +0.147 to +0.169 | +0.239 | 4.85 | +1.168 | +0.928 | access |
| fence: fence(SeqCst) per store | 0.590 | -0.536 | -12.5 % | -0.561 to -0.529 | +0.257 | 4.11 | -0.603 | -0.595 | store |
| cas-ar: CAS AcqRel per store | 0.645 | -0.195 | -4.3 % | -0.226 to -0.031 | +0.269 | 4.22 | +0.125 | +0.132 | store |
| cas-rlx: CAS Relaxed per store | 0.619 | -0.381 | -8.3 % | -0.401 to -0.343 | +0.389 | 4.11 | -0.591 | +0.170 | store |

### 5.4 interp-random (dispatch-bound: the authority spike's random stream)

| form and state | L0 P ns/op | L0 P Δ | Δ % | range L0 P | L1 P Δ | L0 E ns/op | L0 E Δ | L1 E Δ | unit |
|---|---:|---:|---:|---|---:|---:|---:|---:|---|
| none: no barrier | 5.460 | +0.000 |  | +0.000 to +0.000 | +0.000 | 21.28 | +0.000 | +0.000 | op |
| h0-load: H0 loaded, no test (the interpreter's already-loaded word) | 5.510 | +0.159 | +0.9 % | +0.076 to +0.444 | -0.016 | 21.34 | +0.375 | -0.297 | store |
| k-l1: K: kind byte, holder L1, test passes | 5.538 | +0.257 | +1.4 % | +0.128 to +0.478 | +0.141 | 21.67 | +2.217 | +0.616 | store |
| k-global: K: holder global, slow path, no cycle | 5.682 | +1.245 | +4.1 % | +1.092 to +1.433 | +1.274 | 22.26 | +5.935 | +4.006 | store |
| k-cycle: K: holder global, cycle on, record old+new | 5.866 | +2.476 | +7.5 % | +2.295 to +2.651 | +2.570 | 23.64 | +14.277 | +11.882 | store |
| h-clear (vs h0-load): H: H0 bit 6 clear (loads H0) | 5.536 | +0.161 | +0.5 % | +0.007 to +0.182 | +0.156 | 21.53 | +1.075 | +1.454 | store |
| h-set (vs h0-load): H: bit set, slow path, no cycle | 5.659 | +0.945 | +2.7 % | +0.829 to +1.102 | +1.016 | 22.24 | +5.320 | +5.742 | store |
| h-cycle (vs h0-load): H: bit set, cycle on, record | 5.814 | +1.904 | +5.5 % | +1.835 to +2.146 | +1.898 | 23.90 | +15.434 | +15.760 | store |
| f-off: F: flag clear | 5.516 | +0.294 | +1.0 % | +0.194 to +0.445 | -0.798 | 21.24 | -0.302 | -1.122 | store |
| f-imm: F: flag set, slow path, old immediate (early exit) | 5.634 | +1.218 | +3.2 % | +1.064 to +1.223 | -0.092 | 21.82 | +3.023 | +3.026 | store |
| f-new: F: flag set, old ref, line New (filtered) | 5.673 | +1.301 | +3.9 % | +1.177 to +1.455 | -0.107 | 22.04 | +4.579 | +4.278 | store |
| f-rec: F: flag set, old ref, recorded | 5.709 | +1.492 | +4.6 % | +1.382 to +1.807 | +0.231 | 22.50 | +7.408 | +6.991 | store |
| fi-off: FI: flag clear | 5.508 | +0.189 | +0.9 % | +0.033 to +0.334 | +0.082 | 21.06 | -1.343 | -1.976 | store |
| fi-imm: FI: flag set, old immediate | 5.466 | -0.125 | +0.1 % | -0.274 to +0.060 | -0.111 | 21.31 | +0.086 | -1.091 | store |
| fi-new: FI: flag set, old ref, New line | 5.670 | +1.084 | +3.9 % | +1.054 to +1.310 | +0.967 | 21.84 | +3.410 | +2.999 | store |
| fi-rec: FI: flag set, recorded | 5.650 | +1.158 | +3.5 % | +0.852 to +1.365 | +0.813 | 22.24 | +5.582 | +5.270 | store |
| c-off: C: RELOC clear | 5.504 | +0.152 | +0.8 % | -0.006 to +0.177 | +0.151 | 21.48 | +0.323 | +0.307 | access |
| c-on: C: RELOC set, target not selected | 5.480 | +0.072 | +0.4 % | -0.019 to +0.155 | +0.117 | 22.07 | +1.501 | +1.365 | access |
| c-hit: C: selected, translated | 7.003 | +2.937 | +28.3 % | +2.926 to +2.949 | +3.134 | 29.97 | +16.541 | +16.350 | access |
| v-no: V: value bit, not stale | 5.505 | +0.082 | +0.8 % | +0.022 to +0.094 | +0.029 | 21.41 | +0.190 | +0.265 | access |
| v-hit: V: stale, translated | 6.699 | +2.359 | +22.7 % | +2.327 to +2.409 | +2.414 | 28.34 | +13.420 | +13.553 | access |
| auth: ADR-002 check (hit) | 5.640 | +0.358 | +3.3 % | +0.331 to +0.409 | +0.275 | 23.34 | +3.884 | +3.778 | access |
| fence: fence(SeqCst) per store | 5.493 | +0.103 | +0.6 % | -0.038 to +0.262 | +0.099 | 21.41 | +0.792 | -0.126 | store |
| cas-ar: CAS AcqRel per store | 5.567 | +0.502 | +2.0 % | +0.351 to +0.665 | +0.397 | 21.79 | +3.075 | +2.434 | store |
| cas-rlx: CAS Relaxed per store | 5.551 | +0.446 | +1.7 % | +0.440 to +0.799 | +0.349 | 21.51 | +1.365 | +2.781 | store |


## 6. Part B: the slow paths, as read

Every cell is in ns per event: a counter difference (about 1 ns per unit) divided by `k`. The
columns are as headed, for the performance cores (P) and the efficiency cores (E) at layouts L0
and L1; percentiles not shown for a configuration are in the records. `max` is the largest over
the runs; every other cell is the median over the runs of the distribution's percentile.

| distribution | k | L0 P p50 | p90 | p99 | p99.9 | max | L1 P p50 | p99 | max | L0 E p50 | p99 | p99.9 | max | L1 E p50 | p99 | max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| timer.floor | 1 | 0.0 | 42.0 | 42.0 | 42.0 | 5666.0 | 0.0 | 42.0 | 21708.0 | 41.0 | 42.0 | 42.0 | 480234.2 | 41.0 | 42.0 | 571744.3 |
| b1.control.k64 | 64 | 0.7 | 0.7 | 1.3 | 1.3 | 163.0 | 0.7 | 0.7 | 195.3 | 4.5 | 4.6 | 6.5 | 23452.0 | 3.9 | 4.6 | 36170.9 |
| b1.record.k64 | 64 | 2.0 | 2.6 | 3.9 | 4.5 | 315.4 | 2.0 | 3.9 | 222.7 | 9.8 | 13.7 | 14.3 | 476645.3 | 9.8 | 13.7 | 62110.0 |
| b1.record.k64.handin | 64 | 3.3 | 3.9 | 4.6 | 5.2 | 301.7 | 3.3 | 4.6 | 338.5 | 13.7 | 15.0 | 18.2 | 36039.1 | 13.7 | 15.0 | 17448.8 |
| b1.control.k256 | 256 | 0.5 | 0.7 | 0.7 | 0.8 | 47.6 | 0.5 | 0.7 | 40.1 | 3.7 | 4.1 | 12.9 | 403677.1 | 3.7 | 4.1 | 2124.4 |
| b1.record.k256 | 256 | 3.4 | 3.7 | 4.1 | 4.6 | 295.9 | 3.4 | 4.1 | 103.4 | 9.0 | 10.3 | 46.4 | 71838.7 | 9.1 | 10.3 | 13210.0 |
| b1.record.k256.handin | 256 | 3.7 | 3.9 | 4.1 | 4.9 | 269.5 | 3.6 | 4.1 | 93.6 | 10.1 | 10.6 | 47.8 | 16549.7 | 10.1 | 10.6 | 8399.7 |
| b1.handin.single | 1 | 83.0 | 125.0 | 125.0 | 125.0 | 16810.0 | 83.0 | 125.0 | 17792.0 | 292.0 | 334.0 | 458.0 | 2970758.3 | 292.0 | 334.0 | 676547.2 |
| b2.warm.e1.k32 | 32 | 1.3 | 1.3 | 2.6 | 2.6 | 622.9 | 1.3 | 2.6 | 1585.8 | 9.1 | 10.4 | 11.7 | 56214.1 | 9.1 | 10.4 | 10448.6 |
| b2.warm.e1.k1 | 1 | 0.0 | 42.0 | 42.0 | 42.0 | 7458.0 | 0.0 | 42.0 | 10208.0 | 42.0 | 84.0 | 84.0 | 504317.0 | 42.0 | 84.0 | 170669.3 |
| b2.warm.e16.k32 | 32 | 11.7 | 11.7 | 13.0 | 15.6 | 736.2 | 11.7 | 13.0 | 688.1 | 53.4 | 57.3 | 184.9 | 2253954.4 | 53.4 | 57.3 | 52874.0 |
| b2.warm.e16.k1 | 1 | 0.0 | 42.0 | 42.0 | 42.0 | 16708.0 | 0.0 | 42.0 | 10000.0 | 42.0 | 125.0 | 142.0 | 279593421.0 | 83.0 | 125.0 | 370832.3 |
| b2.warm.e16.last.k32 | 32 | 11.7 | 11.7 | 13.0 | 16.9 | 712.2 | 11.7 | 13.0 | 658.8 | 56.0 | 59.9 | 178.4 | 331058.4 | 56.5 | 59.9 | 79784.4 |
| b2.warm.e16.last.k1 | 1 | 0.0 | 42.0 | 42.0 | 42.0 | 11042.0 | 0.0 | 42.0 | 13435.0 | 42.0 | 125.0 | 125.0 | 3027834.7 | 83.0 | 125.0 | 324398.8 |
| b2.big.e16.k32 | 32 | 22.2 | 23.4 | 25.3 | 32.6 | 1280.5 | 22.2 | 26.0 | 693.3 | 132.8 | 170.6 | 727.1 | 2015171.8 | 132.8 | 167.2 | 906811.5 |
| b2.big.e16.k1 | 1 | 41.0 | 42.0 | 83.0 | 125.0 | 24309.0 | 41.0 | 42.0 | 19101.0 | 208.0 | 292.0 | 375.0 | 1889321.1 | 208.0 | 333.0 | 1544422.6 |
| b2.cold.e16.k32 | 32 | 39.1 | 44.3 | 56.0 | 83.3 | 1211.5 | 41.7 | 56.0 | 1401.6 | 284.4 | 524.7 | 1408.1 | 2474769.2 | 285.2 | 454.4 | 10425150.9 |
| b2.cold.e16.k1 | 1 | 83.0 | 125.0 | 209.0 | 292.0 | 22059.0 | 83.0 | 209.0 | 29767.0 | 375.0 | 1083.0 | 1417.0 | 2180019.2 | 375.0 | 1042.0 | 101910858.9 |
| b2.cold.e16.last.k32 | 32 | 37.8 | 40.4 | 46.9 | 59.9 | 969.3 | 37.8 | 46.1 | 970.6 | 281.8 | 510.4 | 1545.4 | 204107.7 | 282.6 | 421.2 | 2591181.4 |
| b2.cold.e16.last.k1 | 1 | 83.0 | 125.0 | 208.0 | 250.0 | 24268.0 | 83.0 | 208.0 | 27934.0 | 375.0 | 1042.0 | 1416.0 | 5399349.0 | 375.0 | 917.0 | 79547238.5 |
| b3.at-claim.0B | 1 | 83.0 | 84.0 | 84.0 | 101.0 | 11851.0 | 83.0 | 84.0 | 12643.0 | 209.0 | 250.0 | 292.0 | 69451.3 | 209.0 | 250.0 | 7531641.7 |
| b3.at-claim.16B | 1 | 83.0 | 84.0 | 84.0 | 125.0 | 125.0 | 83.0 | 84.0 | 23934.0 | 209.0 | 250.0 | 292.0 | 174394.3 | 166.0 | 250.0 | 451175.5 |
| b3.partway.16B | 1 |  |  |  |  |  |  |  |  | few |  |  |  | few |  |  |
| b3.at-claim.64B | 1 | 83.0 | 84.0 | 84.0 | 125.0 | 12226.0 | 83.0 | 84.0 | 5708.0 | 250.0 | 250.0 | 292.0 | 222512.8 | 250.0 | 250.0 | 1322967.8 |
| b3.partway.64B | 1 |  |  |  |  |  | few |  |  | few |  |  |  | few |  |  |
| b3.at-claim.256B | 1 | 83.0 | 84.0 | 84.0 | 125.0 | 6017.0 | 83.0 | 125.0 | 26059.0 | 333.0 | 350.0 | 500.0 | 835275.6 | 292.0 | 334.0 | 286340.1 |
| b3.partway.256B | 1 |  |  |  |  |  | few |  |  | few |  |  |  | few |  |  |
| b3.at-claim.1024B | 1 | 125.0 | 125.0 | 166.0 | 167.0 | 6625.0 | 125.0 | 167.0 | 13666.0 | 625.0 | 667.0 | 792.0 | 660404.4 | 334.0 | 667.0 | 301281.0 |
| b3.partway.1024B | 1 | 42.0 | 42.0 | 42.0 | 42.0 | 125.0 | 42.0 | 42.0 | 125.0 | 250.0 | 375.0 | 417.0 | 318671.8 | 292.0 | 375.0 | 138086.6 |
| b3.at-claim.4096B | 1 | 292.0 | 334.0 | 334.0 | 375.0 | 11893.0 | 291.0 | 292.0 | 7292.0 | 1750.0 | 1833.0 | 6915.9 | 629071.7 | 1750.0 | 1810.0 | 9837770.6 |
| b3.partway.4096B | 1 | 167.0 | 209.0 | 250.0 | 268.0 | 22934.0 | 167.0 | 209.0 | 20084.0 | 1083.0 | 1500.0 | 5291.9 | 6337450.6 | 1208.0 | 1500.0 | 2624443.8 |
| b3.at-claim.16384B | 1 | 958.0 | 1000.0 | 1000.0 | 1125.0 | 20208.0 | 958.0 | 1042.0 | 16017.0 | 6308.9 | 8290.9 | 26308.7 | 4057047.4 | 6332.9 | 6624.9 | 6537696.6 |
| b3.partway.16384B | 1 | 750.0 | 958.0 | 1018.0 | 1125.0 | 26333.0 | 709.0 | 1000.0 | 22977.0 | 4667.0 | 6124.9 | 29100.7 | 2162434.4 | 4833.0 | 6099.9 | 4096774.0 |
| b3.at-claim.65536B | 1 | 3542.0 | 3584.0 | 3709.0 | 7208.0 | 34601.0 | 3542.0 | 3642.0 | 84344.0 | 28767.7 | 37267.6 | 121361.8 | 13837282.6 | 28767.7 | 39201.6 | 98930123.7 |
| b3.partway.65536B | 1 | 3101.0 | 3875.0 | 4125.0 | 7042.0 | 55285.0 | 3083.0 | 4084.0 | 54183.0 | 23874.8 | 31892.7 | 147361.5 | 23774996.2 | 23975.8 | 32059.7 | 231102100.0 |

Readings per run: `b1.record.k64` 1.6 million batches in all (about 1.5 million without a hand-in
and 100 000 with one), its control 400 000; `b1.record.k256` 400 000 (its control 100 000);
`b1.handin.single` 200 000; each `b2` row 400 000; each `b3` row 40 000, less any arrival counted
late.

`few` marks a cell with fewer than 1 000 timed waits, which is no distribution. A `partway`
arrival that finds the object already copied is counted, not timed: at 256 bytes and below on either
core kind nearly all of the 40 000 did (at most 81 were timed in any run); at 1 KiB, about three
quarters did on P cores (27 000 to 33 000 of 40 000) and almost none on E cores, except in three
runs (2 396, 4 454 and 10 917).

**The empty pool.** ADR-030A F.5's fallback (the pool has no empty buffer) is counted, not measured:
the spike only resets its buffer there. It happened on both kinds of core, more on E, and differs
widely from run to run, per run: `b1.record.k64` 0 to 14 (P), 42 to 17 494 (E); `b1.record.k256` 0
to 27 (P), 57 to 8 219 (E); `b1.handin.single` 0 to 2 459 of 200 000 (P) and 251 to 40 150 (E).
**The `b1.handin.single` row therefore mixes those events** (a failed `pop` with nothing handed in)
into its distribution: at most 1.2 % of a P run, up to 20 % of one E run. The `.handin` batch rows
do not: a batch is filed there only when a hand-in really happened.

## 7. Part C: on which cores the runs landed

| Runs | Rounds (part A) on E-cores (ids 0 to 3) | On P-cores (ids 4 to 15) | Cores seen (part A) |
|---|---:|---:|---|
| L0, L1, U0 on QoS user-interactive | 0 of 3 960 | 3 960 | 4 to 15 |
| L0, L1 on QoS background | 2 640 of 2 640 | 0 | 0 to 3 |

Part B's samples agree (mutator and helper threads together): 0 of about 73 000 samples on E-cores
in the P-QoS runs, all of about 75 000 on them in the background-QoS runs. Core numbers are
`pthread_cpu_number_np`, sampled once per round of part A and every 256 to 4 096 readings of part
B, so a sample says where the thread was then, not where every reading ran.

The machine's device tree gives the clusters: `logical-cluster-id` 0 is cores 0 to 3 (efficiency),
1 is cores 4 to 9 and 2 is cores 10 to 15 (performance). In every `b3` distribution with timed waits
(60 per configuration) the mutator's and the copier's most-sampled cores were in one cluster, and
no distribution sampled either thread in a second cluster. **So the wait was not read across a
cluster boundary**; on this machine it could be longer there, and this spike cannot say by how much.

Efficiency against performance cores on the fast paths and the slow paths, from sections 5 and 6:
the tight store loop's own cost is 3.20 against 0.340 ns (about 9 times); the flag's clear state
+0.138 against +0.037 ns per store (about 4 times), the kind test +1.356 against +0.155 (about 9
times), the ADR-002 check +2.449 against +0.294 (about 8 times); a recorded store's batch per record
9.8 against 2.0 ns (about 5 times); the wait for 64 KiB at the claim 28.8 µs against 3.5 µs (about 8
times). Two rows go the other way: `fence`'s difference is +0.076 on E against +0.323 ns on P, and
`c-off` on loads reads -0.065 on E (+0.069 on P). The maxima on E (up to 280 ms in `b2`, 231 ms in
`b3`) are far beyond these paths' other readings; scheduling under the background band is the
likely cause, which the spike did not observe (section 9).

**Efficiency-core readings are not one value.** In 6 of the 19 efficiency-core tries, one of three
rows checked (`none` of the tight store loop, `none` of the tight load loop, the 64 KiB wait) ran
1.6 to 2.5 times faster than in the other tries (for example 1.39 against 3.51 ns per load, 11.3
against 28.8 µs), on cores 0 to 3 like the rest, while the other two rows of that try read their
usual values. The median over the runs hides this. The cause is not established; a higher clock for
part of a run is a candidate that was not read.

## 8. The compiled code (the authority spike's lesson: the assembly next to the numbers)

From `otool -tv` of the L0 binary, the tight-store loop's fast paths add exactly the instructions
of the table in 3.1 to the 11 of the baseline. What I checked: no stack access on the fast path of
any tight loop; the interpreter's fetch (`adr/ldrsw/add/br`) has none in any instantiation; in the
interpreters of F and C every stack access is on a cold edge, prologue or epilogue. The other
interpreter instantiations have similar counts of stack accesses and were not read line by line.
The store baseline's loop:

```
and x11,x3,x10 ; ldr w12,[x8,x11,lsl #2] ; and x13,x12,#0x1ff ; add x13,x0,x13,lsl #7
ubfx x12,x12,#16,#3 ; ldr x11,[x9,x11,lsl #3] ; orr x11,x11,x1 ; add x12,x13,x12,lsl #3
str x11,[x12,#0x10] ; subs x3,x3,#1 ; b.ne loop
```

The fast paths add to that loop (hot path only, in program order at their place):

| Form | Added on the hot path |
|---|---|
| K | `sub x9,x10,x25 ; lsr x9,x9,#9 ; ldrb w9,[x26,x9] ; cmp w9,#1 ; b.ne slow` |
| H | `ldr x10,[x10] ; tbnz w10,#6,slow` |
| F | `ldrb w9,[x1] ; tbnz w9,#0,slow` |
| FI (off) | `ldrb w8,[x1] ; tbz w8,#0,skip` |
| C (off) | `ldrb w10,[x1] ; tbz w10,#1,skip` |
| V | `and x9,x1,x24 ; cmp x9,#0x100,lsl #12 ; b.eq slow` |
| AUTH (store, hit) | `ldr x9,[x27,#8] ; lsr x8,x9,#32 ; cmp x8,#2 ; b.ls miss ; ubfx x9,x9,#32,#4 ; ldr w9,[x24,x9,lsl #2] ; cmp w9,w8 ; b.eq hit` |

## 9. What this does and does not say

**It says**, for this machine and these builds: the cost of each form's fast path and slow path in
ns per operation, in the states named; the time a mutator waits in the one place ADR-030A has it
wait, for an object of a given size; what the same runs read on efficiency cores under background
QoS.

**It does not say**, and nothing here should be read as saying:

- **No verdict and no limit.** Which form is cheap enough is the administrator's (ADR-031 L.2), on
  samples the census will weight; a number here is neither an upper bound nor a target. Per-store
  and per-load figures turn into time only with a sample's store and load rates; that is a later
  slice's arithmetic and is not done here.
- **The interpreter shapes do not resolve the fast paths.** In `interp-tiled` the barrier-free
  baseline at L0 reads slower than eight of the cheap forms (Δ negative, down to -0.54 ns per
  store), and at L1 every form reads above it: the sign follows the build's layout. In
  `interp-random` the cheap forms' Δ reach from -0.80 to +0.36 ns per store or access across the two
  layouts, and L0 and L1 disagree in sign on some rows (`f-off` +0.294 and -0.798). The whole `f-*`
  group moves with the layout there: `f-rec` reads +1.492 at L0 and +0.231 at L1. The slow states of
  K, H and FI and the translated states stand clear at both layouts (+0.8 to +3.1 ns per store or
  access). **Read the tight loops for a test's cost, and do not read a cheap form's cost, or the
  flag form's slow states, from the interpreter shapes.**
- **A batch percentile is not an event's percentile** (4.3). Single readings are quantised at 41.67
  ns: a p50 of 83 is two quanta. A 16-byte wait reads the same as the 0-byte protocol row (83 ns):
  the copy is below what the hand-off between the two threads costs.
- **`max` is not shown to be the path's cost.** The maximum also holds whatever interrupted the
  reading (the OS; on efficiency cores probably the background band's scheduling, up to hundreds of
  ms). The spike does not observe interruptions, so it cannot separate them from the path's own
  work, and the maximum bounds nothing about the barrier. It does show what a mutator *could*
  observe on this machine and OS, once, in these readings.
- **The wait's reading is one case.** Both threads were on the same cluster (section 7) and the
  bodies warm in cache: a copier on a cold object, across a cluster or preempted (for a mutator
  waiting on a runnable copier that the OS does not run) reads longer. `at-claim` adds one coherence
  hop (the 0 B row) over what a real mutator pays; `partway` removes it but cannot time small
  objects.
- **No hit rate.** `c-hit` and `v-hit` translate every access; a real program's share of translated
  accesses, during a relocation, is what the census of a later rung and the compactor's own
  evidence (E.6) would read. `v-hit` on loads (+1.085 ns) and `c-hit` on loads (+4.954 ns) are
  different work: the first translates the loaded word and does not then load through the result,
  the second translates the holder and loads from the copy. The gap between them was not looked
  into.
- **Efficiency cores** are the same binary under background QoS (4.6), not a pin, and the ratios
  mix the core's kind, its frequency, and the band's scheduling.
- **ADR-030 J.3's rule between K and H** ("K unless H is more than 0.3 ns per store cheaper on the
  tight loop on both machines") needs both machines and is not applied here. The arm64 figures it
  will need, at L0 against `none`: K +0.155 ns, H +0.167 ns per store.
- **Arm64 only.** The x86-64 rows are a later step on the administrator's Windows machine (ADR-031
  O), told a day ahead. Fence and CAS cost differently on x86-64 (general knowledge, not read here).
  *Since 2026-11-18*: section 13 has them, read by slice WS-Z2.
- **The marks.** 19 of the 25 kept runs are marked by the after-run reading (4.5). No run was
  dropped for it. The marked and unmarked runs were compared only on the few rows 4.5 names.

General knowledge about what other collectors pay is deliberately not used; none of the numbers
above comes from anywhere but these runs.

## 10. How these numbers differ from what the interpreter would pay

The interpreter is not this loop:

- The real store path (`write_slot`, `rt_set_slot`) runs the access check, the mode dispatch and
  `slot_ok` first; ADR-030 J.3 counts on H0 being already loaded there, so a test on H0 would pay
  only its branch (the `h-clear` row against `h0-load`). This spike's interpreter has neither
  `slot_ok` nor a mode dispatch.
- In these loops the worker's pointer stays in a register (the listing). Where the interpreter
  would keep it is not settled, and no row measures a reload of it.
- The twelve forms here are twelve monomorphised instantiations of a small loop. The real
  interpreter is a large `step::<M>` whose code placement moves with every added instruction, and
  ADR-029 and ADR-026 A.1 record such moves as large as the costs being read; a not-engaged cost
  there needs the five-placement method. What a barrier adds there cannot be read from these rows.
- Bytecode mix and dispatch: this interpreter's 52 % slot accesses (36 % reads, 16 % stores) and
  0.68 ns/bytecode (predictable) or 5.5 ns/bytecode (random) are the authority spike's model; the
  real interpreter's bytecodes do more (sends, allocation, returns) and its dispatch is what it is.
  A percentage over the spike's baseline says nothing about the interpreter's.
- A barrier's slow path here works on a toy heap: no real object graph, no real kind table walks, no
  real TLB footprint; the side table's memory behaviour is only what the sizes in section 3.3 give
  it.

## 11. For later: turning these into time

For a sample, the census (K row 2) will give the stores and loads per step by holder kind. Then
time per step ≈ stores × (the row's Δ per store) + loads × (the row's Δ per load), for each form,
state by state, with the state's own shares (off, engaged-no-record, recording, translating). This
spike supplies the ns per operation; it does not do that multiplication.

## 12. Zoning's rows (slice WS-Z2, ADR-033 D.3)

Measured 2026-11-18 on the release machine (arm64) and on the administrator's Windows machine
(x86-64); slice WS-Z2 (ADR-033 D.3, B.3 to B.7, B.10, D.1, question 14; ADR-031 K row 4). Code:
`src/zone.rs` (parts z and s), `analyse_z.py`; the costs ADR-033 D.1 reads are in `zcosts.tsv`, one
row a cost, machine and layout. Run: `gc-barrier --part zs --threads K,K,..`. **Numbers, nothing
else**: no form is chosen here, no limit set (ADR-033 D.1: the break-evens are the administrator's
to read).

### 12.1 What was measured

**The site** (ADR-033 B): the physical store, then B.3's **generational filter**, then B.4's
out-of-line path. The filter records when the new value is a reference into the young zone and the
holder is not young: `(value − base) >> 43` and `(holder − base) >> 43`, `base` 2⁴⁴, the young
zone below `base + 2⁴³` (A.2). The out-of-line path tests `is_reference`, reaches the worker's slot
**through a thread-local** naming the heap and the slot (Rust's `thread_local!`, constant
initialiser, no destructor), compares the heap and the slot's registered thread with its own (a
mismatch sets the heap's overflow flag), loads the holder's first word for its slot count, and
appends one word (the holder) or two (holder and slot, for a holder of more than 256 slots) unless
the record equals the last one (the one-entry filter); a buffer of 1 024 words without room for two
more is handed in: pushed onto the heap's lock-free stack (ADR-030A F.5's form), an empty one taken
from the slot's pool of four.

| Form (lane prefix) | What it adds to the store |
|---|---|
| `g` | the filter, the value's test first, then the record through the thread-local (B.4 as chosen) |
| `gh` | the same, the holder's test first |
| `g1` | the same predicate as one comparison, `value zone < holder zone`, one branch |
| `gn` | `g` without the one-entry filter |
| `gr` | `g` with the context passed as an argument (B.7's register), no thread-local |
| `cc` | the filter, then a card byte stored (cards of 512 bytes; D.3's conditional card mark) |
| `ck` | the filter, then the card byte loaded and stored only when clean (not in D.3; see 12.7) |
| `cu` | a card byte stored at every store, for scale |
| `gf` | the combined site: the marking flag's byte tested before the store (clear), `g` after it (B.6) |
| `f-off` | the marking flag's test alone (ADR-030A F.6 (a); this loop, not part A's) |

| State | The data |
|---|---|
| `old` | the value an old reference: the value's test returns (the holder's in `gh`) |
| `yh` | a young value into a young holder: the holder's test returns |
| `rec` | a young value into an old holder of 14 slots: one-word records, 1 023 a buffer |
| `rec2` | the same into a holder whose header says 300 slots: two-word records, 512 a buffer |
| `rep` | young values into one old slot, repeatedly: the one-entry filter hits after the first |
| `mark` | a young value into an old holder: the card byte stored |

Every state of a form is the same machine code; only the data differ (the holders' zone is the
lane's offset constant, the values' zone the bits or'ed into the stream's payloads). The tight loop
is part A's: holder and value from streams of 64 Ki entries over 512 holders of 16 words, 2²⁰ stores
a lane-run, 5 warm-up and 61 timed rounds, the lanes round-robin, the median round a run.

**The hand-in alone** (`z.handin.k64`): 64 hand-ins a reading (the record's fullness test led
there), the slot's pool holding 64 for these readings; between readings, untimed, the stop's drain
puts the buffers back. A reading is the batch's time divided by 64 (section 4.3's caveat applies).

**The sharing shape** (part s, D.3): k threads, each storing into four holders of its own (512
bytes, one card) next to the next thread's four, so that all k card bytes lie in one or two lines
of the card table and no two threads share a line of holders; each thread's stores visit its four
holders in turn (the one-entry filter never hits) with random fields, old holders and young values
(every store records or marks). Each lane-run starts the k threads together on a spinning gate and
each thread times its own 2¹⁸ stores; 3 warm-up and 21 timed rounds; the columns are the median
over rounds of the threads' median (and of the slowest thread). The main thread yields while they
run. The card table is cleaned before each lane-run. Its lanes: `none`, `g-rec` (B.4's record, every
thread handing in to the heap's one stack of full buffers), `g-rec-own` (the same code, each thread
handing in to a stack of its own, added after the first x86-64 job to read what sharing the stack
costs), `cc-mark`, `ck-mark` and `cu`.

**The spike's stand-ins**, each said here:

- *The holder's offset*: the real accessor holds `off = oop − base` already (B.2); the spike
  computes it from the holder's address (one `sub` on the hot path that the accessor would not
  pay).
- *The stop's drain*: in the design the pool is refilled only by a collection; the spike's
  record lanes run millions of records, so when the pool is empty the slot takes back the four
  buffers it handed in (`drains` in the `ZC` lines), without touching the stack. The stack then
  sees only the mutators' pushes, as between two stops (its list is stale and never popped in
  these lanes).
- *The slot count* sits in bits 32 to 47 of the spike's H0 (the real header's size field is
  elsewhere); the `rec2` holders are 16 words whose header says 300 slots.
- *The stack's links* are an array beside the buffers (P8.3's `Stack`), so the k threads' links
  share lines at a hand-in; linking through the buffer's first word would not.

Not modelled: the pre-write half's body (the flag is clear in every lane), the overflow flag's
mismatch path (never taken), a collection's reading of the records, a card table's scan.

### 12.2 Machines, binaries and holds

| | The release machine (arm64) | The administrator's Windows machine (x86-64) |
|---|---|---|
| Processor | Apple M4 Max, 12 performance and 4 efficiency cores | 64 logical processors, one kind of core |
| OS, toolchain | macOS 27.2, rustc 1.99.1 | Windows, rustc 1.99.1, the repository's Windows `rustflags` (`+crt-static`, 8 MiB main stack) |
| Commit, build | bf8e1062, from a `git archive`, each layout in a target directory of its own | the same |
| L0 SHA-256 | `272135f10a9769ae4eecd6d8d40ab2fa2eae084c7ae939a37c3cabf4eb31ec2f` | `1d9107c12e63455cd4ad5e04000f8b42e1b162a2ab4b4a6ea4ebe3518971ec55` |
| L1 (`-C metadata=placement-1`) SHA-256 | `138a199460126896de50b378ee5bdc9e6a144f072bc122231a1d6cb7a664722a` | `da990275d826de5241936222810d4c18cf7aec5737e3aac039352d1cea5d85ce` |
| L1's move | 11 of 11 store loops at another offset within their 16 KiB page (`nm`) | 11 of 11 within their 4 KiB page (the linker's map files of twin builds with `/MAP`) |
| Hold | WS-P8.3's driver: below 5 % for 60 s (found at 06:52:12 after 6.5 h of waiting in three starts of the driver, the administrator's system processes and other slices' work keeping the Mac above it), floor median 3.65 %; 10 runs, each marked by its reading after (5.9 to 9.9 %, before it below 5 %), repeated once, the second try kept and marked too; 06:52:12 to 06:56:25 | WS-P9.2's driver (`xhold.py`): ProBalance off, below 1 % for 60 s, floor median 0.08 %; 10 runs, none marked; 00:33:35 to 00:35:13 |
| Runs | `--part zs --threads 1,4,8,15`, L0 and L1 alternating, five each | `--part zs --threads 1,4,8,15,32,63`, the same |
| Clock (`META`) | `cntvct_el0`, 1.00000 ns a unit, 41.67 ns a step | `rdtsc`, 0.31297 ns a tick, its value moving in steps of 32 (10.0 ns, section 13) |

Every try on the release machine was marked by its reading after it, none by the one before, as in
WS-P8.3's hold (section 4.5): reported, not cleared. The rows of k = 4 and 15 on x86-64 and of k = 8
on the release machine are beside D.3's k, so that both machines have k in common. **A repeat on
x86-64**: the same rows were read first on commit 157ba876 (00:22:24 to 00:24:01, floor 0.065 %,
none marked), the same code without the `g-rec-own` lane: every tight-loop Δ of the two jobs agrees
within 0.07 ns but `gr-rec` at L1 (+1.677 against +1.309), and the sharing rows at 32 and 63 threads
vary between the runs of one job as much as between the jobs (`g-rec` at 63 threads 13 to 38 ns a
store over the runs), at 15 threads and fewer they agree within 0.42 ns a store (the card rows at 8
and 15 threads). Section 12 uses the second job throughout.

### 12.3 The costs ADR-033 D.1 reads

Medians of five runs; every Δ per run first, then the median (`zcosts.tsv` has the range of the
runs beside each, and the sharing shape's rows). A store's figures are against the same loop
without a barrier; a record's are the increment over the store the filter lets pass in the young
holder's state (`g-rec` less `g-yh`), its hand-in amortised in it (1 of 1 023 one-word records, 1 of
512 two-word ones); the hand-in's is the batch's p50 over 64. WS-Z1's script reads the TSV's rows
by name and prices a recorded store whole: `site.recorded` less its amortised hand-in, and a
hand-in apart.

| Cost (ADR-033 D.1's terms) | arm64 L0 | arm64 L1 | x86-64 L0 | x86-64 L1 | unit |
|---|---:|---:|---:|---:|---|
| the loop's own store, no barrier (for scale) | 0.341 | 0.342 | 0.457 | 0.457 | ns/store |
| a store through the site, the value not young | +0.317 | +0.326 | +0.130 | +0.131 | ns/store |
| a store through the site, a young value into a young holder | +0.316 | +0.318 | +0.289 | +0.201 | ns/store |
| a store through the site, recorded (one word, hand-in amortised) | +1.627 | +1.844 | +1.293 | +1.322 | ns/store |
| a record: recorded less holder young | +1.316 | +1.522 | +1.004 | +1.121 | ns/record |
| a record of two words (holder of more than 256 slots) | +1.548 | +1.759 | +2.448 | +2.373 | ns/record |
| a record less its amortised hand-in (1/1 023) | +1.312 | +1.518 | +0.999 | +1.116 | ns/record |
| a hand-in (batch p50 / 64) | 3.906 | 3.906 | 5.477 | 5.477 | ns/hand-in |
| the thread-local's lookup: through it less context in a register | +0.107 | +0.283 | -0.015 | +0.010 | ns/record |
| repeated stores into one old slot, one-entry filter (a store) | +1.568 | +1.783 | +0.951 | +1.041 | ns/store |
| the same without the filter, each appends (a record) | +1.502 | +1.291 | +0.908 | +0.978 | ns/record |
| the marking flag's test alone, clear | +0.144 | +0.019 | +0.045 | +0.044 | ns/store |
| the combined site, flag clear, holder young | +0.350 | +0.349 | +0.255 | +0.471 | ns/store |
| the combined site, recorded | +1.856 | +1.853 | +1.446 | +1.514 | ns/store |
| conditional card mark, a card stored | +0.328 | +0.332 | +0.268 | +0.266 | ns/store |
| checked card mark | +0.400 | +0.396 | +0.274 | +0.273 | ns/store |
| unconditional card mark | +0.087 | +0.083 | +0.106 | +0.101 | ns/store |

### 12.4 The tight loop

#### The release machine

| lane: what it is | L0 ns/store | L0 Δ | range L0 | L1 Δ | range L1 |
|---|---:|---:|---|---:|---|
| none: no barrier: the loop's own cost | 0.341 | +0.000 | +0.000 to +0.000 | +0.000 | +0.000 to +0.000 |
| f-off: the marking flag's test alone, clear (B.6's pre-write half) | 0.485 | +0.144 | +0.143 to +0.146 | +0.019 | +0.015 to +0.021 |
| g-old: filter, value first: the value not young (an old reference) | 0.657 | +0.317 | +0.305 to +0.329 | +0.326 | +0.319 to +0.332 |
| g-yh: filter, value first: a young value into a young holder | 0.659 | +0.316 | +0.312 to +0.319 | +0.318 | +0.308 to +0.322 |
| g-rec: filter, value first: recorded, one word, through the thread-local, one-entry filter | 1.967 | +1.627 | +1.601 to +1.636 | +1.844 | +1.817 to +1.859 |
| g-rec2: the same, a holder of more than 256 slots: two words | 2.199 | +1.860 | +1.832 to +1.872 | +2.076 | +2.048 to +2.091 |
| g-rep: the same, repeated stores into one old slot: the one-entry filter hits | 1.908 | +1.568 | +1.529 to +1.588 | +1.783 | +1.753 to +1.804 |
| gh-old: filter, holder first: the value not young | 0.660 | +0.320 | +0.317 to +0.324 | +0.319 | +0.305 to +0.322 |
| gh-yh: filter, holder first: a young holder | 0.666 | +0.327 | +0.317 to +0.337 | +0.320 | +0.318 to +0.332 |
| gh-rec: filter, holder first: recorded | 1.969 | +1.629 | +1.606 to +1.639 | +1.847 | +1.817 to +1.857 |
| g1-old: filter as one comparison: the value not young | 0.627 | +0.287 | +0.277 to +0.288 | +0.285 | +0.273 to +0.288 |
| g1-yh: filter as one comparison: a young holder | 0.633 | +0.291 | +0.288 to +0.296 | +0.289 | +0.286 to +0.292 |
| g1-rec: filter as one comparison: recorded | 1.969 | +1.629 | +1.604 to +1.638 | +1.627 | +1.611 to +1.635 |
| gn-rec: no one-entry filter: recorded, one word | 2.159 | +1.819 | +1.781 to +1.837 | +1.615 | +1.608 to +1.828 |
| gn-rec2: no one-entry filter: two words | 2.398 | +2.059 | +2.016 to +2.077 | +2.093 | +2.083 to +2.278 |
| gn-rep: no one-entry filter: repeated stores into one old slot (each appends) | 2.154 | +1.814 | +1.776 to +1.830 | +1.612 | +1.599 to +1.818 |
| gr-rec: context in a register (B.7): recorded, one word | 1.859 | +1.519 | +1.497 to +1.529 | +1.553 | +1.537 to +1.569 |
| gr-rec2: context in a register: two words | 1.908 | +1.568 | +1.551 to +1.574 | +1.572 | +1.561 to +1.587 |
| gr-rep: context in a register: repeated stores, the filter hits | 1.637 | +1.297 | +1.276 to +1.320 | +1.347 | +1.310 to +1.438 |
| cc-old: conditional card mark: the value not young | 0.643 | +0.303 | +0.295 to +0.319 | +0.303 | +0.293 to +0.310 |
| cc-yh: conditional card mark: a young holder | 0.657 | +0.317 | +0.302 to +0.320 | +0.313 | +0.309 to +0.321 |
| cc-mark: conditional card mark: a card byte stored | 0.668 | +0.328 | +0.325 to +0.335 | +0.332 | +0.328 to +0.334 |
| ck-mark: checked card mark: the card tested, stored only when clean | 0.740 | +0.400 | +0.394 to +0.401 | +0.396 | +0.395 to +0.399 |
| cu: unconditional card mark, for scale | 0.428 | +0.087 | +0.085 to +0.088 | +0.083 | +0.082 to +0.086 |
| gf-old: combined site (flag clear, filter): the value not young | 0.691 | +0.350 | +0.347 to +0.353 | +0.345 | +0.341 to +0.353 |
| gf-yh: combined site: a young holder | 0.690 | +0.350 | +0.342 to +0.353 | +0.349 | +0.342 to +0.350 |
| gf-rec: combined site: recorded | 2.196 | +1.856 | +1.818 to +1.870 | +1.853 | +1.831 to +1.869 |

#### x86-64

| lane: what it is | L0 ns/store | L0 Δ | range L0 | L1 Δ | range L1 |
|---|---:|---:|---|---:|---|
| none: no barrier: the loop's own cost | 0.457 | +0.000 | +0.000 to +0.000 | +0.000 | +0.000 to +0.000 |
| f-off: the marking flag's test alone, clear (B.6's pre-write half) | 0.500 | +0.045 | +0.033 to +0.049 | +0.044 | +0.043 to +0.051 |
| g-old: filter, value first: the value not young (an old reference) | 0.588 | +0.130 | +0.121 to +0.133 | +0.131 | +0.123 to +0.142 |
| g-yh: filter, value first: a young value into a young holder | 0.746 | +0.289 | +0.280 to +0.290 | +0.201 | +0.188 to +0.375 |
| g-rec: filter, value first: recorded, one word, through the thread-local, one-entry filter | 1.750 | +1.293 | +1.288 to +1.295 | +1.322 | +1.313 to +1.354 |
| g-rec2: the same, a holder of more than 256 slots: two words | 3.194 | +2.737 | +2.444 to +2.742 | +2.727 | +1.814 to +2.760 |
| g-rep: the same, repeated stores into one old slot: the one-entry filter hits | 1.408 | +0.951 | +0.942 to +0.968 | +1.041 | +1.032 to +1.048 |
| gh-old: filter, holder first: the value not young | 0.583 | +0.126 | +0.115 to +0.127 | +0.128 | +0.121 to +0.130 |
| gh-yh: filter, holder first: a young holder | 0.660 | +0.200 | +0.196 to +0.205 | +0.289 | +0.281 to +0.290 |
| gh-rec: filter, holder first: recorded | 1.841 | +1.385 | +1.299 to +1.465 | +1.326 | +1.306 to +1.383 |
| g1-old: filter as one comparison: the value not young | 0.711 | +0.255 | +0.238 to +0.258 | +0.255 | +0.250 to +0.256 |
| g1-yh: filter as one comparison: a young holder | 0.712 | +0.255 | +0.242 to +0.258 | +0.255 | +0.247 to +0.262 |
| g1-rec: filter as one comparison: recorded | 2.814 | +2.352 | +2.350 to +2.358 | +2.345 | +2.341 to +2.359 |
| gn-rec: no one-entry filter: recorded, one word | 1.696 | +1.235 | +1.230 to +1.284 | +1.245 | +1.229 to +1.248 |
| gn-rec2: no one-entry filter: two words | 1.945 | +1.485 | +1.477 to +1.491 | +1.483 | +1.474 to +1.492 |
| gn-rep: no one-entry filter: repeated stores into one old slot (each appends) | 1.654 | +1.188 | +1.174 to +1.257 | +1.181 | +1.175 to +1.185 |
| gr-rec: context in a register (B.7): recorded, one word | 1.766 | +1.309 | +1.296 to +1.331 | +1.309 | +1.294 to +1.401 |
| gr-rec2: context in a register: two words | 2.018 | +1.554 | +1.549 to +1.568 | +1.556 | +1.541 to +1.562 |
| gr-rep: context in a register: repeated stores, the filter hits | 1.458 | +0.995 | +0.969 to +1.031 | +0.971 | +0.951 to +0.980 |
| cc-old: conditional card mark: the value not young | 0.598 | +0.142 | +0.139 to +0.278 | +0.138 | +0.129 to +0.139 |
| cc-yh: conditional card mark: a young holder | 0.644 | +0.187 | +0.186 to +0.466 | +0.179 | +0.165 to +0.179 |
| cc-mark: conditional card mark: a card byte stored | 0.723 | +0.268 | +0.262 to +0.445 | +0.266 | +0.259 to +0.275 |
| ck-mark: checked card mark: the card tested, stored only when clean | 0.730 | +0.274 | +0.263 to +0.274 | +0.273 | +0.270 to +0.278 |
| cu: unconditional card mark, for scale | 0.565 | +0.106 | +0.099 to +0.113 | +0.101 | +0.089 to +0.102 |
| gf-old: combined site (flag clear, filter): the value not young | 0.642 | +0.184 | +0.172 to +0.191 | +0.289 | +0.277 to +0.296 |
| gf-yh: combined site: a young holder | 0.714 | +0.255 | +0.248 to +0.262 | +0.471 | +0.462 to +0.473 |
| gf-rec: combined site: recorded | 1.912 | +1.446 | +1.402 to +1.481 | +1.514 | +1.426 to +1.793 |

### 12.5 The hand-in alone (ns per hand-in; batches of 64)

| machine | layout | p50 | p90 | p99 | mean |
|---|---|---:|---:|---:|---:|
| arm64 | L0 | 3.91 | 3.91 | 5.20 | 3.88 |
| arm64 | L1 | 3.91 | 3.91 | 4.55 | 3.80 |
| x86-64 | L0 | 5.48 | 5.48 | 6.10 | 5.45 |
| x86-64 | L1 | 5.48 | 5.48 | 5.48 | 5.47 |

### 12.6 The sharing shape (ns per store, per thread)

#### The release machine

| k | form | L0 median thread | L0 Δ against `none` at k | L0 slowest thread | L1 median thread | L1 Δ |
|---:|---|---:|---:|---:|---:|---:|
| 1 | none | 0.353 |  | 0.353 | 0.351 |  |
| 1 | g-rec | 1.979 | +1.627 | 1.979 | 2.216 | +1.865 |
| 1 | g-rec-own | 1.970 | +1.618 | 1.970 | 2.191 | +1.842 |
| 1 | cc-mark | 0.699 | +0.347 | 0.699 | 0.699 | +0.348 |
| 1 | ck-mark | 0.737 | +0.385 | 0.737 | 0.733 | +0.382 |
| 1 | cu | 0.435 | +0.083 | 0.435 | 0.434 | +0.084 |
| 4 | none | 0.362 |  | 0.363 | 0.362 |  |
| 4 | g-rec | 2.125 | +1.763 | 2.131 | 2.389 | +2.027 |
| 4 | g-rec-own | 2.070 | +1.708 | 2.088 | 2.326 | +1.964 |
| 4 | cc-mark | 1.051 | +0.689 | 1.105 | 1.046 | +0.684 |
| 4 | ck-mark | 0.769 | +0.407 | 0.793 | 0.769 | +0.407 |
| 4 | cu | 1.137 | +0.776 | 1.176 | 1.119 | +0.757 |
| 8 | none | 0.361 |  | 0.363 | 0.362 |  |
| 8 | g-rec | 2.255 | +1.893 | 2.359 | 2.509 | +2.147 |
| 8 | g-rec-own | 2.092 | +1.731 | 2.229 | 2.438 | +2.077 |
| 8 | cc-mark | 0.768 | +0.407 | 0.798 | 0.770 | +0.409 |
| 8 | ck-mark | 0.767 | +0.406 | 0.800 | 0.767 | +0.405 |
| 8 | cu | 0.730 | +0.369 | 0.855 | 0.717 | +0.355 |
| 15 | none | 0.362 |  | 1.216 | 0.362 |  |
| 15 | g-rec | 2.716 | +2.354 | 5.704 | 2.775 | +2.413 |
| 15 | g-rec-own | 2.222 | +1.860 | 5.455 | 2.449 | +2.087 |
| 15 | cc-mark | 0.761 | +0.399 | 2.422 | 0.761 | +0.399 |
| 15 | ck-mark | 0.778 | +0.416 | 2.588 | 0.780 | +0.418 |
| 15 | cu | 0.634 | +0.272 | 1.874 | 0.638 | +0.276 |

#### x86-64

| k | form | L0 median thread | L0 Δ against `none` at k | L0 slowest thread | L1 median thread | L1 Δ |
|---:|---|---:|---:|---:|---:|---:|
| 1 | none | 0.436 |  | 0.436 | 0.436 |  |
| 1 | g-rec | 1.656 | +1.220 | 1.656 | 1.657 | +1.222 |
| 1 | g-rec-own | 1.660 | +1.223 | 1.660 | 1.657 | +1.222 |
| 1 | cc-mark | 0.692 | +0.255 | 0.692 | 0.691 | +0.255 |
| 1 | ck-mark | 0.700 | +0.264 | 0.700 | 0.700 | +0.264 |
| 1 | cu | 0.556 | +0.120 | 0.556 | 0.534 | +0.098 |
| 4 | none | 0.438 |  | 0.444 | 0.439 |  |
| 4 | g-rec | 1.703 | +1.265 | 1.713 | 1.703 | +1.264 |
| 4 | g-rec-own | 1.677 | +1.238 | 1.691 | 1.677 | +1.239 |
| 4 | cc-mark | 1.454 | +1.015 | 1.516 | 1.459 | +1.020 |
| 4 | ck-mark | 0.711 | +0.272 | 0.746 | 0.705 | +0.266 |
| 4 | cu | 1.459 | +1.021 | 1.492 | 1.466 | +1.028 |
| 8 | none | 0.442 |  | 0.468 | 0.443 |  |
| 8 | g-rec | 1.871 | +1.429 | 2.113 | 1.802 | +1.359 |
| 8 | g-rec-own | 1.699 | +1.257 | 1.802 | 1.713 | +1.272 |
| 8 | cc-mark | 3.788 | +3.346 | 3.873 | 3.778 | +3.335 |
| 8 | ck-mark | 0.996 | +0.554 | 1.085 | 1.077 | +0.635 |
| 8 | cu | 3.651 | +3.210 | 3.724 | 3.623 | +3.181 |
| 15 | none | 0.467 |  | 0.477 | 0.472 |  |
| 15 | g-rec | 2.246 | +1.782 | 2.594 | 2.335 | +1.829 |
| 15 | g-rec-own | 1.810 | +1.346 | 2.104 | 1.806 | +1.333 |
| 15 | cc-mark | 7.200 | +6.733 | 7.731 | 7.223 | +6.757 |
| 15 | ck-mark | 1.565 | +1.100 | 1.759 | 1.272 | +0.806 |
| 15 | cu | 7.077 | +6.601 | 7.500 | 7.052 | +6.586 |
| 32 | none | 0.510 |  | 0.525 | 0.511 |  |
| 32 | g-rec | 10.167 | +9.656 | 11.945 | 10.652 | +10.141 |
| 32 | g-rec-own | 2.141 | +1.630 | 2.537 | 2.128 | +1.617 |
| 32 | cc-mark | 16.846 | +16.336 | 17.593 | 8.726 | +8.215 |
| 32 | ck-mark | 2.030 | +1.520 | 2.219 | 1.550 | +1.039 |
| 32 | cu | 16.645 | +16.135 | 17.400 | 8.554 | +8.042 |
| 63 | none | 0.521 |  | 0.984 | 0.522 |  |
| 63 | g-rec | 29.324 | +28.802 | 35.031 | 28.581 | +28.059 |
| 63 | g-rec-own | 2.678 | +2.156 | 4.958 | 2.548 | +2.026 |
| 63 | cc-mark | 22.387 | +21.865 | 25.368 | 23.501 | +22.978 |
| 63 | ck-mark | 2.809 | +2.287 | 3.451 | 3.075 | +2.553 |
| 63 | cu | 22.174 | +21.653 | 25.241 | 23.550 | +23.027 |

**What one stack of full buffers for the heap costs** (`g-rec` less `g-rec-own`, the
same code, per run, then the median; ns per store, every store a record):

| k | arm64 L0 | arm64 L1 | x86-64 L0 (runs) | x86-64 L1 (runs) |
|---:|---:|---:|---|---|
| 1 | +0.012 | +0.025 | +0.000 (-0.009..+0.008) | -0.002 (-0.222..+0.004) |
| 4 | +0.054 | +0.063 | +0.027 (+0.009..+0.029) | +0.028 (+0.000..+0.034) |
| 8 | +0.162 | +0.170 | +0.172 (+0.074..+0.215) | +0.105 (+0.046..+0.221) |
| 15 | +0.489 | +0.356 | +0.436 (+0.150..+0.932) | +0.355 (+0.205..+0.553) |
| 32 |  |  | +8.026 (+4.028..+9.517) | +8.496 (+3.909..+9.161) |
| 63 |  |  | +26.579 (+11.093..+33.377) | +25.979 (+24.237..+34.365) |

### 12.7 The compiled code

On arm64 (`otool -tv`, L0) the store loop's 11 instructions (section 8) gain, on the hot path:

| Form | Added on the hot path (arm64) |
|---|---|
| `g`, and `gf` after the flag's two | `sub x2,x8,x24 ; sub x9,x4,x26 ; lsr x9,x9,#43 ; cmp x9,#0 ; lsr x9,x2,#43 ; ccmp x9,#0,#4,eq ; b.ne slow` |
| `gh` | the same seven, the holder's shift tested first: `ccmp x9,#0,#0,ne ; b.eq slow` |
| `g1` | `sub ; sub ; lsr x9,x9,#43 ; cmp x9,x2,lsr #43 ; b.lo slow` |
| `cc` | `g`'s seven, then on the marked path `lsr x17,x17,#9 ; strb w14,[x16,x17]` |
| `ck` | `cc`'s, with `ldrb ; cmp ; b.eq` before the `strb` |
| `cu` | `sub ; lsr x16,x16,#9 ; strb w14,[x15,x16]` |
| `f-off` | `ldrb ; tbnz` |

On x86-64 (`--emit asm` of the same commit for `x86_64-pc-windows-msvc`):

| Form | Added on the hot path (x86-64) |
|---|---|
| `g` | `mov ; sub ; cmp $2^43-1 ; ja done ; mov ; sub ; cmp $2^43 ; jb done` and the call |
| `g1` | `mov ; sub ; mov ; sub ; shr $43 ; mov ; shr $43 ; cmp ; jb slow` |
| `cu` | `sub ; shr $9 ; movb $1,(card,off)` |

**B.3's two tests compile to one branch on arm64** (LLVM joins them with `ccmp`, in the order
written), **and to two on x86-64** (each a `cmp` against a constant and a jump, the value's first in
`gh` too: the compiler chose the order); `g1` is one branch on both. The out-of-line path's
thread-local is a call through the thread-local descriptor on macOS (`adrp ; add ; ldr ; blr`) and
three loads on Windows (`_tls_index`, `%gs:88`, the module's slot), the context's fields then loaded
from the result. In each loop the first `sub` computes the holder's offset from its address, which
the real accessor holds already (12.1). On x86-64 the call passes its fifth argument on the stack
and keeps two registers there across the call (the Windows ABI's four argument registers); on arm64
all stay in registers.

### 12.8 As read (no verdict)

- **The filter, on a store it lets pass**: on the release machine +0.32 ns a store in both states,
  either order, and +0.29 as one comparison (`g1`). On x86-64 +0.13 ns a store when the value is not
  young and +0.20 to +0.29 when the holder is young; `g` and `gh` swap those two values between the
  layouts (+0.289 and +0.200 at L0, +0.201 and +0.289 at L1), a layout effect of 0.09 ns on
  identical code. The one comparison (`g1`) reads +0.255 in both states and layouts: on x86-64 not
  below the two-branch form's cheaper state.
- **A record** over the store the filter lets pass: on the release machine +1.32 (L0) and +1.52 (L1)
  ns, of which its amortised hand-in is 0.004; without the one-entry filter +1.51 and +1.30, the
  layouts disagreeing on which is cheaper; on x86-64 +1.00 (L0) and +1.12 (L1) ns, of which its
  amortised hand-in is 0.005. Without the one-entry filter +0.95 and +1.04: the filter's compare
  costs about 0.05 ns a record when it misses. On repeated stores into one old slot it saves 0.25 ns
  a store at L0 on the release machine and costs 0.17 at L1 (`g-rep` against `gn-rep`), and on
  x86-64 0.24 ns a store (`g-rep` +0.95 against `gn-rep` +1.19) and every buffer word but the first.
- **Two words** (a holder of more than 256 slots): on the release machine +0.23 ns over one word at
  either layout (`g-rec2` +1.86 and +2.08 a store), its twins +2.06 and +2.09 without the filter and
  +1.57 with the context in a register, none scattering over its runs; on x86-64 the B.4 lane
  `g-rec2` reads +2.74 a store (L0), its twins without the filter (`gn-rec2`) and with the context
  in a register (`gr-rec2`) +1.49 and +1.55, the same out-of-line code but for the filter or the
  lookup. Its runs scatter from 2.0 to 3.2 ns a store in all over both x86-64 jobs, its twins' from
  1.94 to 2.05. Likewise `g1-rec`, the very out-of-line function of `g-rec`, reads 2.80 to 2.82 ns a
  store in every run but the first job's first run of each layout, where it read 1.75, as `g-rec`
  does. A placement effect of that machine is the likely reading; the cause is not established.
- **The thread-local's lookup** (`g-rec` less `gr-rec`): on the release machine +0.11 (L0) and +0.28
  (L1) ns a record, the call through macOS's thread-local descriptor (12.7); on x86-64 −0.015 and
  +0.010 ns a record, nothing measurable: Windows' thread-local is three loads (12.7).
- **A hand-in** alone, into an uncontended stack: 3.91 ns on the release machine, 5.48 ns on x86-64.
- **The combined site** (B.6), the flag clear: on the release machine the flag alone adds +0.14 (L0)
  and +0.02 (L1), and the combined site reads +0.35 a store passed and +1.85 to +1.86 recorded,
  about the filter's and the flag's sum; on x86-64 the flag adds +0.04 alone and the combined site
  reads +0.18 to +0.47 a store passed, +1.45 to +1.51 recorded; the layouts differ by up to 0.2 ns
  on the passed states.
- **Card marks, one thread**: on the release machine the conditional mark +0.33 ns a store marked
  (+0.30 to +0.32 passed), the checked one +0.40, the unconditional one +0.09; on x86-64 the
  conditional mark +0.27 ns a store marked (the filter and a byte store), the checked one +0.27, the
  unconditional one +0.10.
- **Card bytes on shared lines** (the sharing shape, every store marks): on the release machine the
  conditional and unconditional marks rise from +0.35 and +0.08 at k = 1 to +0.69 and +0.78 at k = 4
  (one cluster's cores), and read +0.41 and +0.37 at 8 and +0.40 and +0.27 at 15 (both clusters),
  the checked mark +0.39 to +0.42 at every k; on x86-64 the conditional and unconditional marks rise
  from +0.26 and +0.12 at k = 1 to about +1.0 at 4, +3.3 at 8, +6.7 at 15, +16 at 32 (+8 at L1) and
  +22 at 63 ns a store; the checked mark, which stores a card once and then only loads it, from
  +0.26 to +0.27, +0.55, +1.1, +1.5 and +2.3.
- **Per-worker records under k threads**: on the release machine `g-rec-own` reads +1.62, +1.71,
  +1.73 and +1.86 ns a store at k = 1, 4, 8 and 15 and `g-rec` +1.63, +1.76, +1.89 and +2.35, the
  stack's difference +0.01, +0.05, +0.16 and +0.49 (L0); on x86-64, with a stack of each thread's
  own (`g-rec-own`), +1.22 at k = 1 to +1.24, +1.26, +1.35, +1.63 and +2.16 ns a store at 4, 8, 15,
  32 and 63: the records share no line. With B.4's one stack for the heap (`g-rec`) the same code
  reads +1.27, +1.43, +1.78, +9.7 and +28.8: **the stack's difference is +0.03, +0.17, +0.44, +8.0
  and +26.6 ns a store (L0; L1 the same within the spread)**, about 27 µs a hand-in at 63 threads.
  Here every store records and the k threads fill their buffers in lockstep, so their hand-ins meet
  at the stack's head; a program's records are a share of its stores (WS-Z1 counts them). This is a
  reading of the spike's shape; whether B.4's design changes is the record's and the
  administrator's.

### 12.9 What this does and does not say

**It says**, for these machines and builds: what each state of the site costs a store in a tight
loop, against the same loop without a barrier; what a record costs over a store the filter lets
pass, through the thread-local and with the context in a register; what a hand-in costs alone; what
card marks cost alone and when k threads mark cards that share lines, against records that do not.

**It does not say:**

- **No verdict and no limit.** ADR-033 D.1 turns these costs and WS-Z1's counts into two
  break-evens per sample; the administrator decides on them (D102). Nothing here weighs a form.
- **The interpreter is not this loop** (section 10 holds as written): its store path runs the
  access check, the mode dispatch and `slot_ok` first, holds `off` already (this spike pays one
  `sub` for it), and its own layout moves with every instruction; ADR-033 G.3's guard rows (Z3) read
  what the site costs there. A Δ of a few hundredths of a nanosecond is within the layouts' reach
  (section 5's `fi-off`; L0 against L1 here).
- **A record's cost is the tight loop's**: the buffer and the slot stay in the first-level cache,
  the out-of-line call's branch is always taken in `rec` and never in `yh`; a program whose records
  are rare pays a mispredicted branch and a colder buffer on top.
- **The hand-in is a batch's mean** (section 4.3): 64 hand-ins into an uncontended stack; under k
  threads the stack's head and links are shared, which the `g-rec` rows of the sharing shape carry,
  amortised over 1 023 records.
- **The sharing shape is a worst case for cards by construction**: every store marks, and every
  thread's card shares a line with its neighbours'. A program's stores into old holders are a share
  of its stores (WS-Z1 counts it), and its threads' holders are rarely within a card line of each
  other's.
- **The release machine's k = 15 runs on both kinds of core** (12 performance, 4 efficiency): the
  slowest thread there is an efficiency core's, so the median thread is the column to compare.

## 13. Parts A and B on x86-64 (slice WS-Z2's hold H2, 2026-11-18)

WS-P8.3 left its x86-64 rows as a later step (section 9; ADR-031 O). Slice WS-Z2's job on the
administrator's Windows machine read them in a second hold, H2, beside its own rows (section 12), at
the integrator's choice. The code of parts A and B is WS-P8.3's; what changed for x86-64 is the
clock (the time-stamp counter, section 12.2) and the unroll setting, which now reaches the Windows
build.

| | |
|---|---|
| Machine | The administrator's Windows machine: x86-64, 64 logical processors, Windows; one kind of core, so no QoS rows (the `E` columns of sections 5 to 7 have no counterpart) |
| Toolchain | rustc 1.99.1, `opt-level = 3`, `codegen-units = 1`, the repository's Windows `rustflags` (`+crt-static`, an 8 MiB main stack) and the spike's unroll setting |
| Build | From a `git archive` of commit 157ba876 on the machine, each layout in a target directory of its own |
| L0 | SHA-256 `3d705c0c5a2d7b57c13d599003495783bf66a5c22bf0a4f5626d53bb7bb8f8de` |
| L1 (`-C metadata=placement-1`; the linker's map files show the 11 store loops of section 12 moved within their 4 KiB page) | SHA-256 `ffff938e88fde350ebb1cd179ca3c994bf0dc2b1a3ad1fe6c30ecdcb76b9a631` |
| Hold | WS-P9.2's driver (`xhold.py`): ProBalance off, every reading below 1 % for 60 s, floor median 0.05 %, a settle guard a run; 10 runs (`--part all`), L0 and L1 alternating, five each, about 18.4 s a run, none marked; 00:25:05 to 00:29:09 |
| Clock | `rdtsc`, 0.31297 ns a tick, but its value moves in steps of 32 ticks here: `timer.floor` reads 32 or 64 ticks (10.0 or 20.0 ns) in all but a few of 2 million readings a run, so a single reading resolves 10.0 ns, not 0.31 |

The tables put the release machine's L0 Δ (P cores, section 5) beside x86-64's. The same caveats
hold (section 9): the interpreter shapes do not resolve the cheap forms (on x86-64 too, `f-off`
reads +0.663 at L0 and +0.227 at L1 in `interp-tiled`), a batch percentile is not an event's, the
maxima are not attributed.

### 13.1 tight-store

| form and state | x86-64 L0 ns/op | L0 Δ | range L0 | L1 Δ | arm64 L0 Δ (5.x) | unit |
|---|---:|---:|---|---:|---:|---|
| none: no barrier | 0.454 | +0.000 | +0.000 to +0.000 | +0.000 | +0.000 | op |
| h0-load: H0 loaded, no test (the interpreter's already-loaded word) | 0.462 | +0.009 | +0.008 to +0.016 | +0.010 | +0.020 | store |
| k-l1: K: kind byte, holder L1, test passes | 0.554 | +0.101 | +0.100 to +0.111 | +0.101 | +0.155 | store |
| k-global: K: holder global, slow path, no cycle | 1.115 | +0.661 | +0.659 to +0.678 | +0.705 | +0.863 | store |
| k-cycle: K: holder global, cycle on, record old+new | 1.438 | +0.984 | +0.982 to +0.990 | +0.984 | +1.913 | store |
| h-clear (vs h0-load): H: H0 bit 6 clear (loads H0) | 0.557 | +0.093 | +0.088 to +0.099 | +0.136 | +0.147 | store |
| h-set (vs h0-load): H: bit set, slow path, no cycle | 1.226 | +0.764 | +0.748 to +0.772 | +0.762 | +0.845 | store |
| h-cycle (vs h0-load): H: bit set, cycle on, record | 1.450 | +0.988 | +0.978 to +0.991 | +0.983 | +1.900 | store |
| f-off: F: flag clear | 0.578 | +0.125 | +0.123 to +0.126 | +0.056 | +0.037 | store |
| f-imm: F: flag set, slow path, old immediate (early exit) | 1.251 | +0.798 | +0.793 to +0.799 | +0.791 | +0.874 | store |
| f-new: F: flag set, old ref, line New (filtered) | 1.381 | +0.928 | +0.877 to +0.999 | +1.012 | +0.873 | store |
| f-rec: F: flag set, old ref, recorded | 1.525 | +1.072 | +1.069 to +1.082 | +1.118 | +3.165 | store |
| fi-off: FI: flag clear | 0.510 | +0.055 | +0.054 to +0.057 | +0.055 | +0.027 | store |
| fi-imm: FI: flag set, old immediate | 0.812 | +0.358 | +0.356 to +0.359 | +0.356 | +0.304 | store |
| fi-new: FI: flag set, old ref, New line | 1.228 | +0.775 | +0.769 to +0.862 | +0.762 | +0.881 | store |
| fi-rec: FI: flag set, recorded | 1.419 | +0.965 | +0.960 to +0.982 | +0.989 | +3.225 | store |
| c-off: C: RELOC clear | 0.509 | +0.055 | +0.050 to +0.064 | +0.045 | +0.147 | access |
| c-on: C: RELOC set, target not selected | 0.770 | +0.317 | +0.311 to +0.320 | +0.174 | +0.155 | access |
| c-hit: C: selected, translated | 5.170 | +4.716 | +4.695 to +4.738 | +4.992 | +4.898 | access |
| v-no: V: value bit, not stale | 0.539 | +0.086 | +0.085 to +0.086 | +0.086 | +0.130 | access |
| v-hit: V: stale, translated | 4.959 | +4.505 | +4.500 to +4.705 | +4.512 | +4.771 | access |
| auth: ADR-002 check (hit) | 0.759 | +0.306 | +0.305 to +0.306 | +0.306 | +0.294 | access |
| fence: fence(SeqCst) per store | 3.699 | +3.245 | +3.244 to +3.246 | +3.246 | +0.323 | store |
| cas-ar: CAS AcqRel per store | 3.884 | +3.430 | +3.429 to +3.431 | +3.431 | +1.283 | store |
| cas-rlx: CAS Relaxed per store | 3.884 | +3.430 | +3.428 to +3.431 | +3.431 | +1.252 | store |

### 13.2 tight-load

| form and state | x86-64 L0 ns/op | L0 Δ | range L0 | L1 Δ | arm64 L0 Δ (5.x) | unit |
|---|---:|---:|---|---:|---:|---|
| none: no barrier | 0.409 | +0.000 | +0.000 to +0.000 | +0.000 | +0.000 | op |
| c-off: C: RELOC clear | 0.440 | +0.031 | +0.018 to +0.034 | +0.032 | +0.069 | access |
| c-on: C: RELOC set, target not selected | 0.571 | +0.162 | +0.148 to +0.172 | +0.163 | +0.139 | access |
| c-hit: C: selected, translated | 5.517 | +5.107 | +5.094 to +6.519 | +5.206 | +4.954 | access |
| v-no: V: value bit, not stale | 0.527 | +0.118 | +0.104 to +0.129 | +0.129 | +0.102 | access |
| v-hit: V: stale, translated | 1.600 | +1.191 | +1.171 to +1.205 | +1.185 | +1.085 | access |
| auth: ADR-002 check (hit) | 0.794 | +0.385 | +0.381 to +0.405 | +0.386 | +0.374 | access |

### 13.3 interp-tiled

| form and state | x86-64 L0 ns/op | L0 Δ | range L0 | L1 Δ | arm64 L0 Δ (5.x) | unit |
|---|---:|---:|---|---:|---:|---|
| none: no barrier | 0.755 | +0.000 | +0.000 to +0.000 | +0.000 | +0.000 | op |
| h0-load: H0 loaded, no test (the interpreter's already-loaded word) | 0.737 | -0.115 | -0.195 to -0.056 | +0.028 | -0.444 | store |
| k-l1: K: kind byte, holder L1, test passes | 0.785 | +0.188 | +0.163 to +0.196 | +0.247 | -0.417 | store |
| k-global: K: holder global, slow path, no cycle | 0.910 | +0.954 | +0.924 to +0.987 | +0.985 | +1.158 | store |
| k-cycle: K: holder global, cycle on, record old+new | 0.946 | +1.190 | +1.171 to +1.204 | +1.214 | +1.063 | store |
| h-clear (vs h0-load): H: H0 bit 6 clear (loads H0) | 0.867 | +0.822 | +0.600 to +0.976 | +0.030 | +0.341 | store |
| h-set (vs h0-load): H: bit set, slow path, no cycle | 1.045 | +1.958 | +1.730 to +2.065 | +0.900 | +2.075 | store |
| h-cycle (vs h0-load): H: bit set, cycle on, record | 1.080 | +2.169 | +1.931 to +2.229 | +1.103 | +1.589 | store |
| f-off: F: flag clear | 0.863 | +0.663 | +0.525 to +0.883 | +0.227 | -0.172 | store |
| f-imm: F: flag set, slow path, old immediate (early exit) | 1.003 | +1.533 | +1.497 to +1.822 | +1.052 | +1.237 | store |
| f-new: F: flag set, old ref, line New (filtered) | 1.035 | +1.746 | +1.697 to +2.030 | +1.252 | +1.327 | store |
| f-rec: F: flag set, old ref, recorded | 1.082 | +2.028 | +1.969 to +2.315 | +1.325 | +0.963 | store |
| fi-off: FI: flag clear | 0.805 | +0.304 | +0.256 to +0.368 | +0.066 | -0.199 | store |
| fi-imm: FI: flag set, old immediate | 0.827 | +0.427 | +0.187 to +0.510 | +0.212 | -0.220 | store |
| fi-new: FI: flag set, old ref, New line | 0.961 | +1.274 | +1.150 to +1.362 | +1.153 | +1.893 | store |
| fi-rec: FI: flag set, recorded | 0.996 | +1.492 | +1.334 to +1.544 | +1.356 | +1.098 | store |
| c-off: C: RELOC clear | 0.870 | +0.209 | +0.172 to +0.235 | -0.003 | +0.573 | access |
| c-on: C: RELOC set, target not selected | 0.871 | +0.211 | +0.176 to +0.225 | +0.178 | +0.227 | access |
| c-hit: C: selected, translated | 1.564 | +1.469 | +1.427 to +1.572 | +1.404 | +1.972 | access |
| v-no: V: value bit, not stale | 0.768 | +0.009 | -0.066 to +0.084 | +0.139 | +0.293 | access |
| v-hit: V: stale, translated | 1.474 | +1.300 | +1.238 to +1.337 | +1.430 | +1.965 | access |
| auth: ADR-002 check (hit) | 0.782 | +0.049 | +0.024 to +0.068 | +0.061 | +0.163 | access |
| fence: fence(SeqCst) per store | 0.880 | +0.780 | +0.728 to +0.788 | +0.811 | -0.536 | store |
| cas-ar: CAS AcqRel per store | 0.902 | +0.926 | +0.868 to +0.946 | +0.957 | -0.195 | store |
| cas-rlx: CAS Relaxed per store | 0.901 | +0.914 | +0.860 to +0.953 | +0.952 | -0.381 | store |

### 13.4 interp-random

| form and state | x86-64 L0 ns/op | L0 Δ | range L0 | L1 Δ | arm64 L0 Δ (5.x) | unit |
|---|---:|---:|---|---:|---:|---|
| none: no barrier | 5.960 | +0.000 | +0.000 to +0.000 | +0.000 | +0.000 | op |
| h0-load: H0 loaded, no test (the interpreter's already-loaded word) | 5.981 | +0.161 | +0.072 to +0.169 | -0.317 | +0.159 | store |
| k-l1: K: kind byte, holder L1, test passes | 6.003 | +0.273 | +0.166 to +0.327 | +0.013 | +0.257 | store |
| k-global: K: holder global, slow path, no cycle | 6.249 | +1.747 | +1.679 to +1.924 | +1.471 | +1.245 | store |
| k-cycle: K: holder global, cycle on, record old+new | 6.272 | +1.897 | +1.831 to +1.956 | +1.672 | +2.476 | store |
| h-clear (vs h0-load): H: H0 bit 6 clear (loads H0) | 6.025 | +0.258 | +0.184 to +0.289 | +0.236 | +0.161 | store |
| h-set (vs h0-load): H: bit set, slow path, no cycle | 6.223 | +1.485 | +1.437 to +1.514 | +1.847 | +0.945 | store |
| h-cycle (vs h0-load): H: bit set, cycle on, record | 6.300 | +1.912 | +1.897 to +1.991 | +2.180 | +1.904 | store |
| f-off: F: flag clear | 6.032 | +0.439 | +0.407 to +0.472 | -0.038 | +0.294 | store |
| f-imm: F: flag set, slow path, old immediate (early exit) | 6.226 | +1.621 | +1.590 to +1.661 | +1.515 | +1.218 | store |
| f-new: F: flag set, old ref, line New (filtered) | 6.238 | +1.684 | +1.644 to +1.709 | +1.561 | +1.301 | store |
| f-rec: F: flag set, old ref, recorded | 6.316 | +2.149 | +2.145 to +2.182 | +2.041 | +1.492 | store |
| fi-off: FI: flag clear | 6.004 | +0.256 | +0.219 to +0.344 | +0.064 | +0.189 | store |
| fi-imm: FI: flag set, old immediate | 6.026 | +0.395 | +0.370 to +0.510 | +0.104 | -0.125 | store |
| fi-new: FI: flag set, old ref, New line | 6.282 | +1.961 | +1.912 to +1.990 | +1.462 | +1.084 | store |
| fi-rec: FI: flag set, recorded | 6.333 | +2.272 | +2.226 to +2.285 | +2.011 | +1.158 | store |
| c-off: C: RELOC clear | 6.019 | +0.114 | +0.094 to +0.133 | +0.095 | +0.152 | access |
| c-on: C: RELOC set, target not selected | 6.112 | +0.291 | +0.252 to +0.313 | +0.183 | +0.072 | access |
| c-hit: C: selected, translated | 7.362 | +2.672 | +2.647 to +2.688 | +2.947 | +2.937 | access |
| v-no: V: value bit, not stale | 6.023 | +0.114 | +0.098 to +0.131 | +0.092 | +0.082 | access |
| v-hit: V: stale, translated | 7.280 | +2.523 | +2.454 to +2.667 | +2.345 | +2.359 | access |
| auth: ADR-002 check (hit) | 6.068 | +0.204 | +0.195 to +0.216 | +0.311 | +0.358 | access |
| fence: fence(SeqCst) per store | 6.030 | +0.426 | +0.360 to +0.811 | -0.095 | +0.103 | store |
| cas-ar: CAS AcqRel per store | 6.232 | +1.656 | +1.609 to +1.685 | +1.297 | +0.502 | store |
| cas-rlx: CAS Relaxed per store | 6.215 | +1.545 | +1.509 to +1.584 | +1.774 | +0.446 | store |

### 13.5 Part B (ns per event; a batch row is the batch's time divided by k)

| distribution | k | L0 p50 | p90 | p99 | p99.9 | max | L1 p50 | p99 | max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| timer.floor | 1 | 10.0 | 20.0 | 20.0 | 20.0 | 40931.5 | 10.0 | 20.0 | 115223.0 |
| b1.control.k64 | 64 | 0.8 | 0.9 | 0.9 | 1.3 | 38.3 | 0.8 | 0.9 | 44.9 |
| b1.record.k64 | 64 | 2.0 | 2.2 | 2.3 | 3.0 | 1829.9 | 2.0 | 2.3 | 1076.3 |
| b1.record.k64.handin | 64 | 3.0 | 3.1 | 3.4 | 4.1 | 29.9 | 3.0 | 3.3 | 651.3 |
| b1.control.k256 | 256 | 0.7 | 0.7 | 0.7 | 0.9 | 278.3 | 0.7 | 0.7 | 238.2 |
| b1.record.k256 | 256 | 1.8 | 1.8 | 2.0 | 2.4 | 468.0 | 1.8 | 2.0 | 284.6 |
| b1.record.k256.handin | 256 | 2.0 | 2.1 | 2.3 | 2.7 | 159.7 | 2.0 | 2.3 | 169.8 |
| b1.handin.single | 1 | 80.1 | 80.1 | 80.1 | 90.1 | 38157.3 | 80.1 | 90.1 | 5794.0 |
| b2.warm.e1.k32 | 32 | 1.6 | 1.6 | 1.6 | 1.9 | 264.3 | 1.6 | 1.6 | 126.1 |
| b2.warm.e1.k1 | 1 | 20.0 | 20.0 | 20.0 | 30.0 | 1642.5 | 20.0 | 20.0 | 2593.9 |
| b2.warm.e16.k32 | 32 | 11.0 | 11.6 | 12.2 | 13.1 | 3267.7 | 11.0 | 11.9 | 3356.0 |
| b2.warm.e16.k1 | 1 | 30.0 | 30.0 | 30.0 | 40.1 | 44687.1 | 30.0 | 30.0 | 82564.0 |
| b2.warm.e16.last.k32 | 32 | 4.7 | 5.0 | 5.6 | 5.9 | 2067.2 | 4.7 | 5.0 | 2058.1 |
| b2.warm.e16.last.k1 | 1 | 20.0 | 30.0 | 30.0 | 30.0 | 17181.1 | 20.0 | 30.0 | 40050.1 |
| b2.big.e16.k32 | 32 | 15.6 | 16.3 | 18.2 | 25.7 | 3461.1 | 15.6 | 17.8 | 3866.1 |
| b2.big.e16.k1 | 1 | 40.1 | 50.1 | 130.2 | 200.3 | 166209.6 | 40.1 | 130.2 | 5798.7 |
| b2.cold.e16.k32 | 32 | 26.6 | 30.4 | 41.9 | 63.5 | 5073.6 | 26.6 | 43.2 | 4563.7 |
| b2.cold.e16.k1 | 1 | 140.2 | 240.4 | 330.5 | 420.6 | 160901.6 | 140.2 | 330.5 | 152038.3 |
| b2.cold.e16.last.k32 | 32 | 24.1 | 28.2 | 36.9 | 64.8 | 4197.6 | 22.2 | 33.8 | 6101.7 |
| b2.cold.e16.last.k1 | 1 | 130.2 | 210.3 | 270.4 | 370.6 | 189594.7 | 120.2 | 260.4 | 159699.8 |
| b3.at-claim.0B | 1 | 80.1 | 90.1 | 110.2 | 110.2 | 5408.1 | 80.1 | 110.2 | 10075.1 |
| b3.at-claim.16B | 1 | 90.1 | 90.1 | 90.1 | 100.2 | 39148.8 | 90.1 | 100.2 | 161051.9 |
| b3.partway.16B | 1 | few |  |  |  |  | few |  |  |
| b3.at-claim.64B | 1 | 90.1 | 90.1 | 90.1 | 100.2 | 10766.2 | 90.1 | 100.2 | 11607.4 |
| b3.partway.64B | 1 | few |  |  |  |  | few |  |  |
| b3.at-claim.256B | 1 | 90.1 | 100.2 | 100.2 | 120.2 | 8753.1 | 100.2 | 130.2 | 10776.2 |
| b3.partway.256B | 1 | few |  |  |  |  | few |  |  |
| b3.at-claim.1024B | 1 | 120.2 | 130.2 | 130.2 | 130.2 | 10706.1 | 120.2 | 190.3 | 10676.0 |
| b3.partway.1024B | 1 | 60.1 | 70.1 | 100.2 | 140.2 | 11066.6 | few |  |  |
| b3.at-claim.4096B | 1 | 250.4 | 250.4 | 430.6 | 440.7 | 15112.7 | 250.4 | 430.6 | 45197.9 |
| b3.partway.4096B | 1 | 120.2 | 170.3 | 190.3 | 260.4 | 10545.8 | 130.2 | 330.5 | 232539.2 |
| b3.at-claim.16384B | 1 | 701.1 | 711.1 | 1101.7 | 1352.0 | 206480.1 | 731.1 | 1211.8 | 203235.2 |
| b3.partway.16384B | 1 | 550.8 | 711.1 | 791.2 | 881.3 | 56274.5 | 560.8 | 861.3 | 35934.0 |
| b3.at-claim.65536B | 1 | 2784.2 | 2834.3 | 2864.3 | 3895.9 | 118227.5 | 2774.2 | 3174.8 | 150876.6 |
| b3.partway.65536B | 1 | 2283.4 | 2894.3 | 3134.7 | 4827.2 | 126960.7 | 2293.4 | 3084.6 | 133580.6 |

Readings per run as in section 6. F.5's empty pool on x86-64, per run: `b1.record.k64` 0 to 48,
`b1.record.k256` 0 to 35, `b1.handin.single` 1 to 99 of 200 000 (so that row mixes at most 0.05 %
of such events). A `partway` arrival at 1 KiB found the object copied in 34 854 to 39 981 of 40 000
waits.

**As read on x86-64, against the release machine's L0** (no verdict):

- The cheap tests cost about what they cost on arm64: the kind test +0.101 (arm64 +0.155), the
  header bit +0.102 against `none` (`h0-load` +0.009 and `h-clear` +0.093; arm64 +0.167), the
  value bit +0.086 on stores and +0.118 on loads, the compactor's flag +0.055 and +0.031, the
  ADR-002 check +0.306 and +0.385. The flag test reads +0.125 at L0 and +0.056 at L1, the
  layouts' reach.
- The recorded states cost about a third of arm64's: `f-rec` +1.072 (+3.165), `fi-rec` +0.965
  (+3.225), `k-cycle` +0.984 (+1.913); the record's batch row reads 2.0 ns on both.
- `fence(SeqCst)` and a compare-and-swap cost +3.2 to +3.4 ns a store, against +0.3 and +1.3 on
  arm64 (locked instructions on x86-64).
- The wait on a copier: 80 ns for the protocol alone (83 on arm64), 2.8 µs for 64 KiB at the claim
  (3.5 µs on arm64).
- ADR-030 J.3's rule between K and H (section 9) now has its figures on both machines, at L0
  against `none`: arm64 K +0.155 and H +0.167, x86-64 K +0.101 and H +0.102 ns a store. The rule is
  ADR-030's, parked with it (D93); it is not applied here.
