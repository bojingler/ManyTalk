# Spike `jit-floors`: what a step's operations cost when compiled code does them directly

Status: measured 2026-12-01 on the release machine; slice WS-J0A (the engine plan's step J0, the
administrator's decision D163). Code: `src/main.rs` (std only). Run: `cargo run --release --
[--rounds R] [--n N]`.

**This spike produces numbers and nothing else.** They are the floors of J0's headroom table
(`crates/mt-conformance/benches/RESULTS.md`, "Where the interpreter's time goes (J0; WS-J0A)"):
for each category of an interpreter step whose work a compiler could do directly, what that work
costs as straight-line machine code on this core. The barrier's floor is the authority-barrier
spike's (`spikes/authority-barrier/RESULTS.md` §6 item 6: 0.25 to 0.35 ns per access in the binary
per-operation layout); this spike's `ivar+check` row repeats the shape beside the others.

## The kernels (fixed before the first run)

Each kernel runs `N` iterations of one operation in a counted loop whose own cost (`loop`) is
measured apart and subtracted; `std::hint::black_box` keeps every operand live, so the operation
is neither hoisted nor removed. One thread, the rounds interleaved (every kernel once a round, in
order), after one warm-up of each.

| Kernel | What one iteration does | The interpreter's counterpart |
|---|---|---|
| `loop` | the counted loop alone | — |
| `send` | a monomorphic inline cache's compare and a direct call: the receiver's class index loaded from its header word, compared with the site's cached class, a predicted branch to a direct call of a non-inlined callee that pushes a frame of three words (receiver, method, return pc) onto a frame stack in memory, reads its argument, pops the frame and returns the receiver | a send, the method cache's lookup, the activation and the return (`x := i yourself`) |
| `poll` | one relaxed load of an attention word and a branch never taken | the attention poll at a send or a backward jump (ADR-011 A.2) |
| `alloc2`, `alloc16` | a bump allocation of 2 and of 16 slots into a nursery buffer: the limit compare, two header words, the slots filled with nil, the address kept; the buffer wraps (a branch rarely taken) | `Message basicNew`, `Array new: 16` |
| `ivar` | a load of slot 1 of an object through its address | `pushReceiverVariable`'s load |
| `ivar+check` | the same with ADR-002's check: H1 loaded, the value and runtime tags tested, the read set `rd[tag & 15]` probed and compared | `pushReceiverVariable` through the barrier |

## Results

Run on the release machine (the Apple M4 Max of the benches' sections; macOS 27.2.1) in WS-J0A's
Hold H1, 2026-12-01 03:47:03 to 03:47:13 (its first try marked by a reading of 5.4 % before it,
run once more; the second read 4.9 % / 4.3 %), `--rounds 21 --n 50000000`, the release build of
a `git archive` of `bad7c563`, SHA-256
`cb0099f00530e9275ded2e413150bbbc08f5d4f8226ebb09047c8a92000fc507`. The hold ran under D150's
form of the quiet rule (the integrator's decision of 2026-12-01 02:48, for the administrator's
approval: started below 10 %, runs marked at 5 %), after the night's background load of macOS's
own services had kept the Mac's readings at 5 % or more from 02:00, the integrator's check
between 02:47 and 03:25 among them.

| kernel | ns an iteration, median of 21 | range | over `loop` |
|---|---:|---:|---:|
| `loop` | 0.223 | 0.222–0.239 | — |
| `send` | 1.348 | 1.326–1.485 | +1.125 |
| `poll` | 0.325 | 0.318–0.375 | +0.103 |
| `alloc2` | 2.050 | 1.863–2.152 | +1.828 |
| `alloc16` | 2.608 | 2.587–2.808 | +2.385 |
| `ivar` | 0.314 | 0.301–0.337 | +0.091 |
| `ivar+check` | 0.807 | 0.774–0.918 | +0.584 |

**As read.** A send compiled to a monomorphic inline cache's compare and a direct call with a
frame costs about 1.1 ns over the loop; a poll 0.1 ns; a bump allocation 1.8 ns for 2 slots and
2.4 ns for 16 (the nursery's stores dominate, not the compare); a slot load 0.09 ns, and 0.58 ns
with ADR-002's check in this spike's form — three tag compares and the probe, where the
authority-barrier spike's leaner variant i read 0.32 ns (its §6 item 6: 0.25 to 0.35). J0's
headroom table takes 0.3 ns, the authority-barrier spike's, as the check's floor, as fixed before
the numbers.

## Limitations

One core, one layout, no PMU counters; the kernels are the shapes named above and nothing more —
a real compiler's send also spills and restores registers around the call, its allocation meets
the nursery's limit and a collection, its check meets a miss. The floors are lower bounds of a
kind, not predictions.
