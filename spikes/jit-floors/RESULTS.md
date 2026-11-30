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

(Filled from the hold's run.)
