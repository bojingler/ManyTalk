# Spike `authority-barrier` — cost of the ADR-002 access barrier in an interpreter loop

Status: measured 2026-10-17 · evidence for ADR-002 (ownership representation and the access
barrier; budget §34.4 "ownership checks" ≤ 10 % interpreter overhead) and ADR-001 (H1 tag layout).
Code: `src/main.rs` (400 lines, std only). Run: `cargo run --release [rounds]` from this directory.

## Summary

* In a **dispatch-bound** interpreter loop (random bytecode stream, ~65 % indirect-branch
  mispredictions, 5.4 ns per bytecode) the ADR-002 fast path as written — load H1, classify
  tag 1 / tag 0 / shared, probe `cache[tag & 15]` for a `(tag, verdict)` pair — costs
  **+0.36–0.44 ns per slot access = +3.5–4.2 %**. ~1 % cache misses add ~1 pp (10–13 ns per miss
  with the HashMap stand-in), the shared-region state-word load (`ldapr`) adds ≤ 0.1 ns per access.
  **Within the 10 % budget.**
* In a **tight, perfectly predicted loop** (256-bytecode block tiled, 0.62 ns = ~2.5 cycles per
  bytecode) the same fast path costs **+0.88 ns per access = +78 %**. Attribution variants show the
  cost is not the second load nor the three pre-checks but the **3-way verdict decode after the
  probe** (`RO | RW | None | miss`): replacing the `(tag, verdict)` entry by two per-operation tag
  sets (`rd[16]`, `wr[16]`, hit ⇒ allowed) cuts it to **+0.32 ns = +28 %**; packing the pair into
  one `u64` does not help (+88 %). Hoisting the check to the receiver switch with the same 3-way
  verdict does not help either (+76 %). **No per-access shape measured meets 10 % in this regime.**
* Recommendation: amend ADR-002's cache to per-operation tag sets (binary outcome), keep the
  16-entry direct-mapped organisation, keep the ADR dispatch order (its three pre-checks are nearly
  free), structure the slow path as "refill, then re-execute the bytecode" with a single cold call,
  and treat the tight-loop regime as the open problem: it needs fewer dynamic checks (binary
  per-method hoisting / receiver-access elision), to be measured in M1. Details in §6.

## 1. Machine and toolchain

| | |
|---|---|
| Machine | Apple M4 Max (MacBook Pro), 12 P-cores + 4 E-cores, 128 GB |
| Caches (P-core) | L1I 192 KB, L1D 128 KB, 128-byte lines, L2 16 MB per 6-core cluster, 16 KB pages |
| OS | macOS 27.0.1 (Darwin 27.0.0), arm64 |
| Toolchain | rustc 1.99.1 (58cf8f9c3 2026-10-13), cargo 1.99.1, edition 2024, `--release` (`opt-level = 3`, `codegen-units = 1`) |
| Load during runs | interactive desktop, load average ≈ 2.3–3.0; results were reproducible to ±0.1 ns/access across runs |

The process is single-threaded; macOS schedules a busy foreground thread on a P-core. Clock
frequency is not pinned (no public API); the warm-up rounds absorb the ramp.

## 2. What was measured

### 2.1 Model

* **Heap**: a fixed-size boxed array of objects, each `[u64; 16]` = H0 (class index + flags), H1
  (`identity_hash | LEAF_SUBDIVISION_tag << 32`, ADR-001), 8 slots, 6 words of padding so an object
  is one 128-byte line and the address arithmetic is a shift. All indices are masked, so **no
  variant carries bounds checks** in the hot loop; the unchecked baseline is as tight as a
  raw-pointer interpreter (conservative for the barrier).
* **Process**: `AuthorityContext { cache: [(u32 tag, u8 verdict); 16], rd: [u32; 16], wr: [u32; 16],
  packed: [u64; 16], regions: [AtomicU32; 8], home_tag, misses, faults, table: HashMap<u32, u8> }`,
  128-byte aligned; `cache` is the ADR-002 layout, `rd`/`wr`/`packed` are the alternative layouts
  under test, `table` stands in for the subdivision → region → grants/leases walk.
* **Barrier (variant "ADR")**, exactly the ADR-002 order: load H1, `tag = H1 >> 32`; tag 1 →
  value (read ok, write denied); tag 0 → runtime-protected (denied unless trusted; out of line);
  tag bit 31 set → shared region: `regions[tag & 7].load(Acquire)` (== 0 → RW); otherwise probe
  `cache[tag & 15]`: hit → RW / RO / None, miss → cold `#[inline(never)] barrier_miss` (HashMap
  lookup, refill of all cache layouts), after which the **bytecode is re-executed** (`continue`), so
  nothing but loop state is live across the call.
* **Interpreter**: 1 Mi-word bytecode stream, 16 opcodes in one `match` → 16-entry jump table
  (`adr/ldrsw/add/br`); opcodes: push slot, store slot, push literal, 6 binary ALU ops, pop, dup,
  swap, neg, jump (skips 0–3 filler words), receiver switch, trap. Mix per executed bytecode:
  36 % push-slot, 16 % store-slot (**52 % slot accesses, 69 % reads / 31 % writes**), 7 % receiver
  switch (a receiver serves ~7 accesses, like a short method), rest ALU/stack/jump. Operand stack
  depth is kept in 0..=48 by the generator. Every variant computes the same checksum and the run
  asserts zero denials.
* **Three regimes** (two working sets × two dispatch patterns):
  * random stream, 512 objects (64 KB, L1-resident);
  * random stream, 16 384 objects (2 MB, L2-resident);
  * 256-bytecode block tiled 4096× (predictable dispatch, ~18 live receivers): the tight-loop regime.

### 2.2 Variants

| id | mode | tags on objects |
|---|---|---|
| a | unchecked access | home tag |
| b | ADR barrier | all objects home tag (one cache slot, 100 % hits) |
| c | ADR barrier | 8 tags 2..=9 → 8 distinct slots, all cached |
| d | ADR barrier | as c plus 5.5 % of objects tagged 18..=25 (collide with 2..=9 in `tag & 15`) → 0.8–1.4 % misses |
| e | ADR barrier | shared regions (bit 31 + region 0..7): state-word `ldapr` per access |
| f | minimal: probe `rd`/`wr` first, classify on miss | 8 tags |
| g | minimal | shared regions |
| h | ADR check hoisted to the receiver switch, 3-way verdict kept in a register, register compare per access | 8 tags |
| i | attribution: ADR order (steps 1–3), then `rd`/`wr` per-operation tag set | 8 tags |
| j | attribution: ADR order, `(tag, verdict)` packed into one `u64` (one load) | 8 tags |

### 2.3 Protocol

Variants run **round-robin** (a, b, …, j, a, b, …) so drift affects all equally; **5 warm-up
rounds** then **61 timed rounds** per variant (the table below; 31-round runs agree to
±0.1 ns/access). Each round executes the whole 1 Mi-word program once (~1–6 ms) and is timed with
`Instant`. Reported value = **median**; `p25–p75` shows the spread. `ns/access` = run time ÷ number
of slot accesses (amortised: it includes the non-access bytecodes); `Δ ns/access` = median minus
the unchecked median ÷ accesses = the marginal cost per slot access; `slow path` = misses ÷ accesses.

## 3. Results (61 timed rounds, medians)

### 3.1 Random stream, 512 objects × 128 B = 64 KB (L1), 1 003 626 bytecodes, 527 274 accesses

| id | variant | ns/access | ns/bytecode | Δ ns/access | overhead vs (a) | p25–p75 ms/run | slow path |
|---|---|---:|---:|---:|---:|---:|---:|
| a | unchecked access | 10.279 | 5.400 | +0.000 | +0.0 % | 5.37–5.47 | 0.000 % |
| b | ADR barrier, all objects home tag | 10.709 | 5.626 | +0.429 | +4.2 % | 5.60–5.70 | 0.000 % |
| c | ADR barrier, 8 tags, all cached | 10.715 | 5.629 | +0.436 | +4.2 % | 5.58–5.68 | 0.000 % |
| d | ADR barrier, 8 tags, ~1 % misses | 10.796 | 5.672 | +0.517 | +5.0 % | 5.63–5.73 | 0.802 % |
| e | ADR barrier, shared regions (state word) | 10.736 | 5.640 | +0.456 | +4.4 % | 5.63–5.72 | 0.000 % |
| f | minimal barrier, 8 tags, all cached | 10.640 | 5.590 | +0.361 | +3.5 % | 5.55–5.69 | 0.000 % |
| g | minimal barrier, shared regions | 10.844 | 5.697 | +0.565 | +5.5 % | 5.65–5.77 | 0.000 % |
| h | check hoisted to receiver switch, 8 tags | 10.534 | 5.534 | +0.255 | +2.5 % | 5.52–5.59 | 0.000 % |
| i | attribution: ADR order, per-op tag cache | 10.525 | 5.529 | +0.246 | +2.4 % | 5.51–5.60 | 0.000 % |
| j | attribution: ADR order, packed u64 entry | 10.770 | 5.658 | +0.491 | +4.8 % | 5.62–5.71 | 0.000 % |

### 3.2 Random stream, 16 384 objects × 128 B = 2 MB (L2), 1 003 357 bytecodes, 527 865 accesses

| id | variant | ns/access | ns/bytecode | Δ ns/access | overhead vs (a) | p25–p75 ms/run | slow path |
|---|---|---:|---:|---:|---:|---:|---:|
| a | unchecked access | 10.346 | 5.443 | +0.000 | +0.0 % | 5.41–5.49 | 0.000 % |
| b | ADR barrier, all objects home tag | 10.729 | 5.645 | +0.384 | +3.7 % | 5.60–5.72 | 0.000 % |
| c | ADR barrier, 8 tags, all cached | 10.709 | 5.634 | +0.363 | +3.5 % | 5.58–5.73 | 0.000 % |
| d | ADR barrier, 8 tags, ~1 % misses | 10.865 | 5.716 | +0.519 | +5.0 % | 5.68–5.79 | 1.208 % |
| e | ADR barrier, shared regions (state word) | 10.765 | 5.663 | +0.419 | +4.1 % | 5.62–5.74 | 0.000 % |
| f | minimal barrier, 8 tags, all cached | 10.625 | 5.590 | +0.280 | +2.7 % | 5.56–5.67 | 0.000 % |
| g | minimal barrier, shared regions | 10.944 | 5.758 | +0.599 | +5.8 % | 5.72–5.82 | 0.000 % |
| h | check hoisted to receiver switch, 8 tags | 10.245 | 5.390 | -0.101 | -1.0 % | 5.37–5.46 | 0.000 % |
| i | attribution: ADR order, per-op tag cache | 10.575 | 5.563 | +0.229 | +2.2 % | 5.55–5.64 | 0.000 % |
| j | attribution: ADR order, packed u64 entry | 10.837 | 5.701 | +0.492 | +4.8 % | 5.67–5.82 | 0.000 % |

### 3.3 Tight loop: 256-bytecode block tiled, 64 KB working set, 1 021 229 bytecodes, 563 035 accesses

| id | variant | ns/access | ns/bytecode | Δ ns/access | overhead vs (a) | p25–p75 ms/run | slow path |
|---|---|---:|---:|---:|---:|---:|---:|
| a | unchecked access | 1.129 | 0.623 | +0.000 | +0.0 % | 0.62–0.65 | 0.000 % |
| b | ADR barrier, all objects home tag | 2.010 | 1.108 | +0.880 | +78.0 % | 1.12–1.17 | 0.000 % |
| c | ADR barrier, 8 tags, all cached | 2.012 | 1.109 | +0.882 | +78.1 % | 1.12–1.19 | 0.000 % |
| d | ADR barrier, 8 tags, ~1 % misses | 2.058 | 1.135 | +0.929 | +82.2 % | 1.15–1.20 | 1.379 % |
| e | ADR barrier, shared regions (state word) | 2.083 | 1.148 | +0.953 | +84.4 % | 1.15–1.24 | 0.000 % |
| f | minimal barrier, 8 tags, all cached | 1.666 | 0.919 | +0.537 | +47.5 % | 0.92–0.99 | 0.000 % |
| g | minimal barrier, shared regions | 1.598 | 0.881 | +0.468 | +41.5 % | 0.87–0.93 | 0.000 % |
| h | check hoisted to receiver switch, 8 tags | 1.994 | 1.099 | +0.864 | +76.5 % | 1.10–1.18 | 0.000 % |
| i | attribution: ADR order, per-op tag cache | 1.449 | 0.799 | +0.320 | +28.3 % | 0.81–0.85 | 0.000 % |
| j | attribution: ADR order, packed u64 entry | 2.120 | 1.169 | +0.991 | +87.7 % | 1.18–1.25 | 0.000 % |

### 3.4 Reproducibility

Two further 31-round runs of the same binary reproduce every Δ within ±0.08 ns/access in the random
regimes and ±0.05 in the tight loop. **Across equivalent builds** (same algorithm, different source
layout → different LLVM block placement) the tight-loop numbers move more: the unchecked baseline
was 0.61–0.77 ns/bytecode and variant f between +0.04 and +0.54 ns/access, while the
`(tag, verdict)` shapes b–e, j stayed at +0.8–1.1 ns/access in every build. The random-regime
numbers moved by ≤ 0.1 ns/access between builds. Conclusions below rely only on the stable patterns.

## 4. Assembly-level analysis (`cargo rustc --release -- --emit asm -C symbol-mangling-version=v0`)

### 4.1 The loop is what it claims to be

All six monomorphisations (`interp<MODE, N>`) dispatch through one indirect branch; code pointer and
length stay in registers; every PUSH/STORE handler contains its own H1 load (LLVM did not hoist it
to the receiver switch); shared-region variants use `ldapr` (load-acquire RCpc) for the state word.

```
LBB1_4:  add  x21, x21, #1             ; pc += 1
         cmp  x21, x1  ;  b.hs exit
LBB1_5:  ldr  w8, [x0, x21, lsl #2]    ; fetch
         ubfx x9, x8, #8, #3           ; field
         and  w10, w8, #0xf            ; opcode
         adr  x11, Ltmp ; ldrsw x12, [x22, x10, lsl #2] ; add x11, x11, x12
         br   x11                      ; 16-entry jump table
```

Unchecked PUSH (a): `and; add; ldr slot; b tail` — 1 load. The barrier adds, per access:

| shape | hot-path instructions added | loads added | conditional branches added | notes |
|---|---:|---:|---:|---|
| c ADR `(tag, u8)` | ~16 | 3 (H1, tag, verdict byte) | 5 (`cbz` tag 0, `cmp/b.eq` tag 1, `tbnz` shared, `b.ne` tag, `b.lo` verdict range) | verdict decode `sub/and/cmp/b.lo`; the allowed path is a taken branch into a read block that ends in another taken `b` |
| j ADR packed `u64` | ~15 | 2 (H1, entry) | 5 | same decode on `lsr x, #32`; same layout; **same cost as c** |
| i ADR order + `rd`/`wr` | ~11 | 2 (H1, tag) | 4 (`cbz`, `b.eq`, `tbnz`, `b.eq` hit) | hit branches straight into the read block, which falls through into the push |
| f probe first + `rd`/`wr` | ~7 | 2 | 1 on the hit path (`b.eq`) | classification only on the miss side |
| h hoisted (3-way register) | ~3 per access + full ADR check at RECV | 0 per access | 1 (`sub/cmn/b.hs` range check) | the receiver switch runs shape c (incl. verdict byte) |

```
; c: ADR order, (tag, verdict) tuple        ; i: ADR order, per-operation tag set
ldr  x9, [x14, #8]        ; H1               ldr  x8, [x20, #8]
lsr  x10, x9, #32         ; tag              lsr  x9, x8, #32
cbz  x10, miss            ; tag 0            cbz  x9, miss
cmp  w10, #1 ; b.eq read  ; tag 1            cmp  w9, #1 ; b.eq read
tbnz x9, #63, shared                         tbnz x8, #63, shared
ubfx x11, x9, #32, #4     ; slot             ubfx x10, x8, #32, #4
add  x11, x3, x11, lsl #3                    add  x11, x19, #128        ; &rd
ldr  w12, [x11]           ; cached tag       ldr  w10, [x11, x10, lsl #2]
cmp  w12, w10 ; b.ne miss                    cmp  w10, w9
ldrb w10, [x11, #4]       ; verdict          b.eq read                  ; hit ⇒ allowed
sub  w11, w10, #1 ; and w11, w11, #0xff
cmp  w11, #2 ; b.lo read  ; RO|RW ?
...                       ; fall-through: miss/deny decode
read: ubfx; and; add; ldr x8, [x8, #16]; b tail      read: ubfx; and; add; ldr x8, [x8, #16]  (falls into push)
```

### 4.2 Why each variant costs what it costs

* **b ≡ c**: identical code; one hot cache slot vs eight slots in the same 128-byte line makes no
  difference. The probe cost does not depend on the number of distinct cached tags (≤ 16, no
  collisions).
* **d (misses)**: +0.05–0.16 ns/access over c at 0.8–1.4 % misses = **3–13 ns per miss** (HashMap
  stand-in, cold call, re-dispatch of the bytecode). A real `authority::check` walk will be longer;
  see §6.
* **e, g (shared)**: `ldapr` costs about as much as a cache probe (+0.02–0.07 ns/access over c in
  the random regimes). In the minimal shape (g) the shared path first pays a failing `rd`/`wr`
  probe, then the classification, so g > f by 0.2–0.3 ns in the random regime (but not in the tight
  loop). The ADR-006 orec check comes on top of this.
* **Tight loop: c, j, b, d, e ≈ +0.9 ns ≈ 3.5 cycles per access, i +0.32, f +0.54.** The
  attribution isolates the cause: j (one load, same decode) costs the same as c, so the second load
  is not it; i (same pre-checks, binary probe) removes two thirds of the cost, so the pre-checks are
  not it either. What remains is the **3-way verdict decode**: a dependent ALU chain
  (`lsr/sub/and/cmp`) plus one more conditional branch after the probe load, and — because
  RO/RW/None/miss creates more join points — LLVM lays the allowed path out as a chain of small
  blocks ending in taken branches. In a loop body of ~2.5 cycles every extra fetch block, taken
  branch and dependent op is visible; in the dispatch-bound regime they hide under the ~15-cycle
  misprediction shadow, which is why the same shapes cost only 4 % there. (No PMU counters were
  available on macOS to split the remaining ~0.3 ns of the binary shapes between load-port and
  fetch effects.)
* **h (hoisted)** is not cheaper in the tight loop (+0.86) because its per-access check is the same
  range decode on a register and the receiver switch runs the full tuple shape every ~7 accesses; in
  the random regimes it is the cheapest (−1 % … +2.5 %), i.e. hoisting only pays where dispatch
  already dominates.
* Why the random-regime baseline is 5.4 ns/bytecode: a random 16-way stream defeats the indirect
  predictor (the most frequent opcode is 36 %), so ~65 % of dispatches mispredict; the tight loop
  (same handlers, predictable) runs at 0.62 ns/bytecode ≈ 2.5 cycles. Real code sits in between
  (typically 2–3 ns/bytecode for a switch interpreter on this core).

### 4.3 Artefacts found and removed along the way (relevant to the real interpreter)

1. **No jump table below 13 cases.** AArch64 LLVM lowers a `match` with < 13 arms to a compare tree
   (`aarch64-min-jump-table-entries`); the first version (5 and 9 opcodes) measured a different
   dispatch than a real VM has. 16 opcodes fixed it.
2. **Register spills on the fetch path.** With the slow path called inline (`verdict → slow_path →
   continue the access`), `field`, the popped value and the object pointer stayed live across the
   call, all ten callee-saved registers were consumed, and LLVM reloaded `code.ptr`/`code.len` from
   the stack on every fetch (`ldr x8,[sp,#32]` → `ldr w, [x8, pc, lsl #2]`). That reload sat on the
   dispatch-critical path after every misprediction and inflated the measured "barrier cost" to
   14–19 % — the hoisted variant (3 instructions per access) cost as much as the full barrier,
   which gave it away. `black_box(code)` made the slice the cheapest spill victim. Fix: refill in a
   single cold call, then **re-execute the bytecode** (`continue`), and make denials self-contained;
   nothing but loop state is live across the call and the loop head is clean in every variant. This
   is the structure the real interpreter must use.
3. Block layout alone moves tight-loop results by ±0.3 ns/access (§3.4); any future measurement of
   a fast path in this regime needs the assembly next to the numbers.

## 5. Verdict against the ≤ 10 % budget

In dispatch-bound code the ADR-002 barrier as specified costs 3.5–4.2 % (+1 pp at ~1 % misses,
+0.5 pp for the shared state word) and is **within budget**; the per-operation tag-set layout brings
this to 2.2–3.5 %. In tight, well-predicted loops **no measured shape meets the budget**: the
specified `(tag, verdict)` cache costs +78 % (+0.88 ns per access), the binary per-operation layout
+28–48 % (+0.3–0.5 ns), and hoisting the 3-way verdict to the receiver switch +76 %. Interpolating
to a realistic 2–3 ns/bytecode with half the bytecodes accessing slots, the specified shape lands
at roughly +15–20 % and the binary layout at +5–8 %. The budget is therefore met **only** with the
binary layout, and only outside tight loops; closing the gap in tight loops requires fewer dynamic
checks, not a faster check.

## 6. Recommendations for ADR-002

1. **Change the cache layout to per-operation tag sets**: `cache_rd: [tag; 16]`, `cache_wr: [tag; 16]`
   (both direct-mapped by `tag & 15`); a hit means "this operation is allowed", RO tags live only in
   `cache_rd`, denials are not cached (a denial is an error path). This is the only layout that
   delivers the ADR's promised "two loads, one compare" — the `(tag, Verdict)` pair forces a
   dependent decode and a third branch that costs 0.5–0.6 ns per access in tight loops. Packing the
   pair into one word does not help. Memory cost: 128 bytes, one line, same as today.
2. **Keep the 16-entry direct-mapped cache** and the ADR dispatch order (tag 1, tag 0, shared,
   probe): the three pre-checks cost ≤ 0.1 ns per access with the binary layout (i vs f are within
   layout noise). Misses cost 3–13 ns each here with a trivial slow path; with the real
   subdivision → region → grant-tree walk expect 30–100 ns, so at 1 % misses the slow path alone is
   +0.3–1 ns per access. Collisions (`tag ≡ tag' mod 16`) ping-pong (variant d); if real workloads
   show > 0.5 % misses, hash the tag into the slot (`(tag * K) >> 28`) or go 2-way before growing
   the cache. Flushing on handshake is unaffected.
3. **Do not hoist a 3-way verdict per method.** Hoisting pays only in dispatch-bound code (≤ 2.5 pp)
   and costs the invalidation machinery at every safepoint. If tight-loop performance requires
   hoisting, it must be a *binary* per-method flag ("receiver RW for this method", one `cbz`), set at
   method entry and cleared by the cache flush; measure it in M1 before specifying it — the spike's
   receiver-switch model suggests the entry check itself (~1 ns every 7 accesses) is already ~10 %
   of a tight loop, so the elision must also cover receiver inst-var accesses.
4. **Specify the slow-path shape**: one cold out-of-line `barrier_miss(ctx, h1, op) -> bool` that
   refills and reports whether to proceed, followed by **re-execution of the bytecode**; denials
   self-contained. Otherwise LLVM spills fetch state across the call and the loop pays 14–19 % for
   a barrier whose intrinsic cost is 4 % (§4.3).
5. **Shared regions**: the `Acquire` state-word load (`ldapr`) is cheap (≤ 0.1 ns per access over a
   private probe). Budget the ADR-006 orec check separately; it will dominate the shared path.
6. **State the budget per regime** in the ADR (or accept ~30 % in tight loops with the binary
   layout as the interpreter-only cost, to be recovered by the JIT/elision later). The measured
   intrinsic cost of a private-region check with the binary layout is **0.25–0.35 ns per access on
   M4 Max** (1–1.5 cycles); any design that executes it once per slot access cannot go below that.

## 7. Limitations

Single-threaded; the slow path is a HashMap stand-in; no bounds checks in the baseline (a safe-Rust
interpreter would have a slower baseline and a lower relative overhead); no sends/returns/allocation
in the loop (real baselines are slower per bytecode, again lowering the relative overhead); the
tight-loop regime switches receivers every ~7 accesses (a real inner loop switches less often, which
helps h and hurts nothing else); no PMU counters (mechanisms in §4.2 are inferred from controlled
variants, not measured directly); frequency not pinned.

## 8. Development notes

A "probe-first `(tag, verdict)`" shape (ADR layout without the pre-checks) was also measured during
development and dropped from the final code to stay within 400 lines: +7–8 % in the random regimes
and +104 % in the tight loop, i.e. the worst shape — consistent with the attribution above (the
tuple decode, not the pre-checks, is the cost). An earlier version with 1024/32768 objects of
80 bytes gave the same ordering of variants.
