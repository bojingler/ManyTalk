# Spike `flat-loop` — results

Evidence for ADR-003 "Continuation": a flat interpreter loop over heap-allocated frames can run
`perform:`, a natively implemented `collect:` that calls back into blocks, `ensure:` and `on:do:`,
and a non-local return across all of them, while **no native frame lives across a logical
suspension point**. `Process::step` executes one bytecode or one transition of a native
continuation frame; a driver can park the process between any two steps and resume it on another
thread. Throwaway code: `src/lib.rs` (520 lines incl. tests), `src/main.rs` (benchmark driver).
`cargo test` and `cargo build --release` pass; the crate has an empty `[workspace]` table so it is
not part of the parent workspace.

## Verdict

**The rule holds and is cheap.** All three hard cases reduce to one mechanism: *a primitive that
needs interpreted code pushes a native frame holding its remaining work, pushes the callee, and
returns to the loop; the callee's result lands in the native frame's operand area; the loop resumes
the native frame.* Unwinding is the same mechanism in reverse: the frame whose cleanup must run
stores the pending unwind, runs the cleanup as an ordinary callee, and re-issues the unwind when it
returns. No part of the interpreter recurses on the Rust stack; migration is `move` of a plain
`Send` struct.

| Test | Proves |
|---|---|
| `a_collect_primitive_calls_back_into_sending_block` | native `collect:` invoking a block that itself sends; `perform:with:` as a flat re-dispatch |
| `b_ensure_runs_on_normal_return_nlr_signal_and_cancel` | cleanup on normal return, on `^` through it, nested ordering, on `signal`→`on:do:` exit, on external cancellation; cancel arriving *during* a cleanup is masked until the cleanup finishes; cancellation skips `Handler` frames |
| `c_non_local_return_through_collect_and_ensure_frames` | `^` from the block invoked by `collect:` unwinds the primitive's continuation frame (partial result discarded, never materialised), runs the ensure: inside the callback and the one outside the primitive, in inner→outer order; external cancellation at the same point takes the same route |
| `d_cannot_return_when_home_is_dead_or_foreign` | `CannotReturn` for a dead home (slot reused, generation differs) and for a home owned by another process while the owner can still return through it |
| `e_round_robin_and_migration_mid_callback` | suspend after every step, round-robin two processes (identical result, trace and step count to the solo run); move a process to a second OS thread while inside the `collect:` callback and finish it there |
| `f_deep_recursion_uses_no_native_stack` | 100 000 nested sends complete on a 128 KB native stack |

## Frame layout chosen

`Process { frames: Vec<Frame>, stack: Vec<Value>, heap: Vec<Vec<Value>>, trace, cancel: Arc<AtomicBool>, mask, generation }`.

- **Frames are records in one `Vec<Frame>`; temps and operands live in one shared `Vec<Value>`.**
  `Frame { kind, pc, base, generation, receiver, home: FrameRef, marker }` — 120 bytes (see
  "gotchas" for why that is fat). Caller is implicitly `index - 1` (the vector *is* the LIFO
  stack); `home` (for `^`) and a block frame's `outer` (for outer-temp access) are explicit links.
- `FrameRef { pid, index, generation }` is the ADR's `ContextRef`. Every push bumps a per-process
  generation counter; `live(r)` = same pid, index in range, generation equal. A `BlockRef` is
  `{ method, outer: FrameRef, home: FrameRef }`, so `Value` is `Copy` (32 bytes) and a block can
  be handed to another process without any sharing.
- **Classic receiver-slot convention.** The caller pushes receiver and arguments; the callee's
  `base` is the first argument (args become temps in place, no copy); the receiver sits at
  `base - 1`; a return truncates to `base - 1` and pushes the result there. Native frames follow
  the same convention, which is what makes everything below fall out.
- Why `Vec<Frame>` rather than 8 KB segments: with index-based `FrameRef`s the interpreter never
  needs address stability, so the segmented-vs-contiguous choice is invisible to the loop logic and
  only changes allocation behaviour. Measured below. The real VM should still use segments (see
  gotchas); nothing in the loop has to change for that.

## How primitive continuations are represented

`Kind::Native(Native)` frames, stepped by `step_native` when they are on top:

```
Native::Collect { array, block }   marker RuntimeCleanup   -- partial results = its own operand slots
Native::Ensure(Phase)              marker Unwind           -- Start | Body | After | Unwinding(Pending)
Native::Handler(Phase)             marker Handler          -- Start | Body | After(handler running)
```

- **`collect:`** keeps *no* index and *no* result vector: the number of results collected so far is
  `stack.len() - base - 1`, the results *are* the operand area, and the callee's return value lands
  on top of them by the receiver-slot convention. Each step either invokes the block for the next
  element (push receiver + arg + block frame, return `Continue`) or, when the array is exhausted,
  moves the operand area into a fresh heap array and returns it to its caller. So the "continuation
  of the primitive" is literally one native frame plus its operand slots. Abandoning it (unwind)
  is just popping it, and the partial result vanishes with the slots.
- **`ensure:`** is a native frame in the `Unwind` role: `Start` pushes the receiver block; when
  the body returns (`Body`), it switches to `After`, raises `mask`, pushes the cleanup block (its
  one argument, read from `stack[base]`); when the cleanup returns, it returns the saved body
  result that is still sitting at `stack[base + 1]`.
- **`perform:`** needs no continuation at all: it removes the selector argument from the operand
  stack and re-dispatches the send (tail position). This is the trivially flat case.
- **`on:do:`** is a native frame in the `Handler` role; `signal` searches down for a `Handler`
  frame in phase `Body` whose exception argument matches and starts an unwind to it. Handler blocks
  run after unwinding (termination semantics only; resumable exceptions were out of scope).

## Unwinding (the part worth copying into the real VM)

`unwind(p: Pending)` where `Pending = Return { home, value } | Signal { handler, value } | Terminate`:

1. Validate the target (`live(home)` else `CannotReturn`; `live(handler)` else `Unhandled`);
   compute the lowest frame index to be popped.
2. Scan frames top-down to that index. The first `ensure:` frame still in `Start`/`Body` wins: pop
   everything above it (running `RuntimeCleanup` hooks on the way, innermost first, with each
   frame's operand area still intact), store `Phase::Unwinding(p)` *in that frame*, raise `mask`,
   push its cleanup block and **return to the loop**.
3. When the cleanup returns, the ensure frame's own `step_native` sees `Unwinding(p)`, pops
   itself (lowering `mask`) and calls `unwind(p)` again — which re-validates the target, finds the
   next pending cleanup further down, and so on. When none is left: deliver the value into the
   home's caller (`Return`), start the handler block (`Signal`), or clear the stack (`Terminate`).

Properties that fell out for free:
- The unwind has no state of its own; it is parked inside the frame that is running the cleanup,
  so a process suspended in the middle of an `ensure:` block during a `^` migrates like any other.
- Cleanups run at most once (only `Start`/`Body` phases are "pending"; frames already in
  `After`/`Unwinding` are simply popped).
- A `^` or a cancellation *inside* a cleanup block supersedes the pending unwind correctly: the
  ensure frame carrying it is popped as part of the new unwind, and its `Pending` dies with it.
- `CannotReturn` is re-checked at every re-issue, so a cleanup that kills the home frame is caught.
- Cancellation (`Terminate`) runs `Unwind` frames, runs `RuntimeCleanup` hooks, and walks straight
  through `Handler` frames (ADR §8.3), with zero extra code.
- Masking is the ADR's `mask_depth`: raised while a cleanup runs (`After`/`Unwinding`), lowered in
  `pop_frame` whichever way the frame leaves. The test shows a cancel requested inside a cleanup
  block being delivered only after the cleanup finished, and the outer `ensure:` still running.

## What was awkward

- **Precise stack truncation.** Because operands and temps share one vector, every frame pop must
  truncate to `base - 1`, and the `RuntimeCleanup` hook (which wants the primitive's partial
  count) must run *before* that truncation but *after* the frames above were popped. It is a few
  lines, but the invariants are easy to get subtly wrong and nothing checks them at compile time.
  The real VM needs a debug-mode invariant check (`stack.len()` versus the top frame's expected
  floor) after every step.
- **Test timing surprised me once.** "Park when the trace has two entries and a callback is
  running" first fired inside element 1's *cleanup* block (also a callback under the live
  `collect:` frame), not in element 2's body; the trace correctly showed `ABORTED 0` and no `102`.
  Real schedulers will hit such points too: any `Checkpoint reach:` test hook must be able to name
  the frame kind and method it expects on top, not just "inside primitive X".
- **Edition 2024 / rustc 1.99:** `gen` is a reserved identifier, and this compiler bound `Copy`
  payloads by value through `&mut` scrutinees in two places where I expected `ref mut` bindings;
  trivially rewritten, but worth knowing before writing the real interpreter's many `match` arms.
- **Where does `self` of a block come from?** Looked up in the home frame at block entry (if the
  home is dead the spike substitutes `nil`). The real VM should capture the receiver in the closure
  instead; this only worked here because no test invokes an escaped block that uses `self`.
- Hand-assembled bytecode is fine for 6 tests and a chore beyond that; the real M1 needs the
  compiler before the loop grows further.

## Gotchas for the real implementation

1. **`ensure:` × primitive continuation frames.** A primitive that calls back must store *all* of
   its state in its frame (slots or record), never in Rust locals, because an `ensure:` *inside*
   its callback can park the process for arbitrarily long and an unwind can discard the frame
   without the primitive ever running again. Conversely, a primitive that must restore an invariant
   when discarded (parallel `collect:` cancelling its workers, a sort primitive holding an array
   mutably, a lock) needs the `RuntimeCleanup` marker and a *native, bounded, non-allocating* hook
   that runs during the pop — here the collect: hook logs its partial count. Cleanups of `Unwind`
   frames interleave with those hooks in strict stack order (inner first); the spike's trace
   `1, 101, 102, ABORTED 1, 1000` is exactly that order.
2. **Where native state lives decides frame size.** `Frame` is 120 bytes mostly because
   `Native` carries `Pending`, which carries two `Value`s. For the real VM, store the continuation
   state *as values in the frame's own slots* (phase as a small integer, pending value as an
   operand): frames become uniform and small, the GC sees the state through the normal slot scan
   (a Rust enum holding object references is otherwise one more root set to maintain), and the
   frame size no longer depends on the fattest primitive.
3. **Segment boundaries and arguments-in-place.** The receiver-slot/args-in-place convention
   assumes the callee's temps are *contiguous with* the caller's operand area. With 8 KB segments
   a send whose callee does not fit in the current segment must copy receiver + args into the new
   segment (and the return must copy the result back) — a slow path, not a correctness problem,
   but it needs the method's `ntemps`/max-operand-depth known at send time. With 120-byte frames
   plus ~4 slots, an 8 KB segment holds ~50 frames, so ~2 % of sends in a deep recursion take the
   slow path; at ~5 ns per step today a 100 ns slow path would cost ~2 ns per send amortised.
   Measured here: growing `Vec<Frame>` + `Vec<Value>` to 1 M frames (120 MB) costs 6–8 ms of the
   ~65 ms run, i.e. ~7 ns per frame, about 10 % — the same order as the segment slow path will be.
4. **Cancellation polling.** The spike polls the cancel word at *every* step (one relaxed load of
   an `Arc<AtomicBool>`; included in the benchmark). The ADR's "sends and backward branches" is
   enough and cheaper; the delivery point is irrelevant to correctness because delivery is an
   ordinary unwind.
5. **Phase `Start` counts as pending.** An `ensure:` frame whose body has not started yet (cancel
   delivered on the exact step after the send) still runs its cleanup. Decide and document this for
   the real VM; Smalltalk images differ.
6. **Every frame needs a receiver slot below it, including frame 0.** `Process::spawn` pushes the
   entry receiver first so `base - 1` is always valid and the process result ends in `stack[0]`.
7. **`CannotReturn` by construction.** Home validation is `pid == active && generation matches`;
   the test that hands a live process's block to another process confirms `pid ≠ active` fires
   while the owner still returns through the same block afterwards. `thisContext` as a lazy
   `ContextRef` needs nothing more than this.
8. **Dispatch is static here** (`Sel::User(id)` is a direct method index; built-ins switch on
   receiver kind). The steps/second below therefore exclude method lookup and inline caching.

## Performance (release, Apple M4 Max, single thread)

`cargo run --release` (`src/main.rs`), three runs each:

| Workload | Steps | Time | Rate |
|---|---|---|---|
| `loop: 10 000 000` — per iteration one real send+return (`inc:`), two primitive sends (`<`, `+`), one backward jump; 13 bytecodes | 130 M | 0.54–0.56 s | **235–240 M steps/s**, 18 M iterations/s |
| `rec: 1 000 000` (nested sends, frames grown on demand) | 12 M | 69–73 ms | 165–173 M steps/s |
| `rec: 1 000 000` (frames and stack pre-reserved) | 12 M | 62–65 ms | 185–192 M steps/s |

`size_of::<Value>() = 32`, `size_of::<Frame>() = 120`, `size_of::<Op>() = 32`; `Op` is a plain enum
decoded with a `match`, no threading or superinstructions. Cancel polling is on every step. A
realistic figure for the M1 interpreter with dynamic dispatch and GC write barriers will be lower;
the point of the number is that the flat loop and per-step suspendability cost nothing visible
— there is no "resume" overhead, because there is nothing to resume: the loop just reads the top
frame.
