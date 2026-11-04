# ADR-026: The platform levers — five changes into the builds, each kept over two code layouts

Status: Proposed (2026-11-04). Written in a design round between M8 and M9 by the owner's decisions
D60 and D61, documents only; its five questions (G) decided by the owner the same day (D62): as
recommended, with a run-time switch for the zeroed semispaces on Windows in place of D61's fallback
("Owner decisions (D62, 2026-11-04)" at the end). It decides the round's levers and what each must
show to ship, each lever's design, the measuring rule (d) and the protocol, the release, the
documents and the slices. Date: 2026-11-04. Spec: §34.4 (each cost measured separately), §27 (the
scheduler, its timers, blocking services), §29 (one heap, its collector), §2.2 (identity hashes);
ADR-025 (the platform study, its amendment "placement" and the decisions at its close), ADR-024 A.4,
B.6, B.8, E.1, F and D52, ADR-021 E (the §34.4 baseline and E.4's rules), ADR-022 B.1, ADR-007,
ADR-001; roadmap decisions D39, D45, D52, D55, D57, D60 and D61.

## Context

**The owner's words.** On 2026-11-04, after the placement follow-up's report (D60): "Thank you. We
can close ADR-025 then. What should we carry forward for the next round? I suggest: zeroing out the
pages on Windows and compiling the interpreter in one unit. We should leave the stack alignment out
for the moment and revert on these optimizations when the JIT compiler arrives. What else do you
suggest? You may also clean up all machines." The integrator put further candidates to the owner:
the segment heap on Windows through the application manifest; a high-resolution timer for the
runtime's own timed waits on Windows, against `timeBeginPeriod`; a larger or two-way method cache;
the measuring kit's three findings fixed; `x86-64-v3`; question 3 by its rule, (d). The same day
(D61): "We should leave x86-64-v3 to specific builds and not release this as baseline. I agree to
all other suggestions you made." "Revert on" is recorded as "revisit": these optimizations are
looked at again when a JIT compiler arrives.

**What the record measured** (ADR-025; each figure a time ratio, the variant's over the default's,
on the rows named):

| lever | the record | its measured effect | its price or caveat |
|---|---|---|---|
| the heap's zeroed semispaces on Windows (V4) | ADR-025's Found 1; P3.3's finding 6; P3.9's finding 11; P3.11's Q2 | `interp` 0.51–0.91, over two layouts 0.50–0.92; the reference suite 0.822, over two layouts 0.83–0.84; the collector's pauses 0.43–0.50; the heap's warm writes 0.23 (29 against 126 µs a MiB); D59's rows 0.77–0.90 | 4 GiB of commit per process at once (`run --eval '3 + 4'` 4 209 MB against 118 MB), ADR-024 Context item 7 |
| one codegen unit (`cgu-1`) | P3.7's finding 8; P3.8's finding 4; P3.10's finding 3; D60 | `interp` but `garbage` 0.72–0.82 on the owner's Linux machine, 0.92–0.98 on the release machine (its suite 0.96, `family_costs` 0.87–0.94, `__text` 11.4 % smaller), 0.96–1.02 on the owner's Windows machine (`Plain` 0.93–0.95) | `garbage` 1.00–1.02 on the release machine; a longer build |
| the system allocator on Windows | P3.5's S4; P3.11's Q3 | a small allocation 4.32 times Linux's cost on one thread, 3.47 on 15: P3.5's largest unpriced candidate for the suites' remainder, which P3.11 re-read at boost as 0.93 (the reference executor), 1.17 (15 workers) and 1.10 (the default) | — |
| our own `timeBeginPeriod(1)` (V3) | P3.3's finding 5; P3.5's F.4 item 1; P3.9's finding 11 | a 1 ms `park_timeout` 1.034 ms against 15.960; N2.1's probe 2.465 ms a 1 ms sleep against 15.750 | the suite at 63 workers 1.063 (1.068 at `fn-64`): every idle worker's 2 ms park ends on time |
| the method cache | P3.7's finding 6; P3.9's finding 7; P3.10's finding 7 | the reference suite misses 3.35 to 3.69 million times, 95 % of them evictions; the `interp` loops miss under 110 times | unpriced; its index is the selector's address, so its collisions move with the image's object placement (M7.0's 5–6 % and P1.1's 9 % on `Plain`) |
| `x86-64-v3` (V5) | P3.5's F.4 item 3; P3.8's finding 5 | on the owner's Linux machine the reference suite 0.885 (0.884–0.886 over two layouts), `interp` 0.866–0.984 | runs only where the processor has its instructions; D61: not the release's baseline |

**Question 3, decided (d).** A reshuffle of identical code (`-C metadata`) moves the `interp` rows
by 0.996–1.052 on the release machine, 0.921–1.026 on the owner's Linux machine and 0.942–1.016 on
the owner's Windows machine, about as far as or farther than the sessions; no pin held under it
(P3.11's Q4 data). D61: every baseline row with a reshuffle's range beside it, each change of the
round measured over two code layouts.

**Found while reading** (main 1ae1b3ee; each checked in the code):

1. *Why the heap's Windows arm costs more than a branch.* Every word access indexes `space.words`,
   which on Windows dereferences `Words` (`mt-heap`'s `space.rs`, the Windows `words` module): a
   match on the enum (`Reserved`, or `Plain` for the loader's from-space), then
   `Reservation::committed_words()` (`mt-platform`'s `windows.rs`) — an acquire load of the
   committed prefix, a load of the base and a slice whose length changes —, then the slice's
   bounds check. `committed_words` lives in another crate and is neither `#[inline]` nor generic,
   and the release profile builds with `lto = false` (ADR-021 E.4 c): unless rustc's own
   cross-crate inlining of small functions takes it, each word access is a call (to be verified by
   the slice from the Windows target's assembly, which the Mac emits without linking). A slot access
   dereferences two to four times (`SharedHeap::locate`; `Space::shape_at`'s `words.get(i)` and,
   for a long object, `get(i + 2)`; the accessor's `load` or `store`), and the loops dereference
   per word — the allocator's fill (`alloc.rs`, `alloc_with`), the copier's copy (`gc.rs`,
   `Copier::fwd`: `self.to.store(dst + k, self.from.load(i + k))`), the scan, the weak and
   ephemeron passes —, an acquire load keeping the compiler from hoisting the next one or the
   bounds check out of the loop. The warm writes are the fill at its purest: 0.96 ns a word
   against 0.22, about four cycles of dereference per store. The commit ahead of the carves
   (`Space::acquire`, `COMMIT_STEP_WORDS`) costs one atomic load per carve and a system call per
   16 MiB: it is not where the time goes.
2. *The invariant is enforced today by the slice itself.* `locate` asserts a header's index below
   the space's bump pointer; the body's indices are checked against the header's length; the
   committed slice's bounds check then refuses any index past the committed mark, so a stale or
   forged oop panics on Windows where the zeroed arm reads zeroes within its allocation.
3. *A Cargo feature is unified over every package of a build.* A feature that `manytalk`'s
   dependency on `mt-heap` asks for reaches every crate a workspace build links: D61's fallback,
   zeroed semispaces "for the `manytalk` binary alone", can be the release build's alone (B.1).
4. *Symbols hash by content.* A Symbol is a value, its `IDENT_HASH` its semantic hash from
   completion (ADR-001), the same in every image, layout and machine; restricted Level 0's
   predictor already keys a send by it (`heap.ident_hash(selector)`, `mt-interp`'s `level0.rs`).
5. *The cache entry's size is recorded two ways*: 32 bytes in `send.rs`'s rustdoc and ADR-022's
   note of M8.0, "about 48 B" in ADR-025's amendment's table; `Vec<Option<CacheEntry>>` may add a
   word (to be verified by the slice: `size_of::<Option<CacheEntry>>()`).
6. *The holds' model is not in the kit*: P3.7's and P3.9's projections were the slices' own
   arithmetic, so fixing finding 3 adds a model to `tools/platform_study.py` (B.6).
7. *The gate names its release*: `scripts/release-gate.sh` sets `release_version=0.2.0`.
8. *The machines.* The owner restored the Linux machine's EPP on 2026-11-04 (10:29): it runs at its
   default again, governor `powersave` with EPP `balance_performance`, under ADR-025 H.2's ramp;
   `perf_event_paranoid` was last reported at 2. The access both x86 machines gave ADR-025's round
   was for that round; the Windows machine's background is as D57 left it (ProBalance off).

## Decision

### A. The levers and their keep rules

**A.1 The rule** (D61's (d) applied to the round, in the manner of ADR-021 E.4's rules). On each
machine, a lever is measured as four builds alternating run by run (C.1): the round's base at its
two layouts, L0 and L1, and the lever at the same two. On each row, ρ₀ and ρ₁ are the lever's time
over the base's at L0 and at L1; the row's spread σ is the largest of the base's layout move
|t(base, L1) / t(base, L0) − 1|, the lever's own and the row's run-to-run range in the hold
(relative to its median), and a geometric mean over rows has the spread of the same mean. A lever
is **kept** when:

- (i) on at least one machine it ships to, its threshold (A.2) holds at both layouts, every gain the
  threshold names lying below 1 − σ of its row or mean;
- (ii) on every machine it ships to, no ρ₀ or ρ₁ lies above 1 + σ on any of its target rows (A.2)
  or the guard rows;
- (iii) its price (A.2) holds.

A lever ships to a machine when its change compiles there: one confined to `cfg(windows)` items and
arms ships to Windows alone, and the release machine sees it only in the candidate's baseline (D).
**The guard rows**, the same for every lever: `platform_costs --only interp` (the eight loops under
the reference executor and on one worker), the reference suite and the suite at the machine's
default worker count, `tx_costs --only plain,rollback` (C.1's loop, an empty transaction) and
`family_costs --only scaling --workers 1,15` (the inline loop and D39's three checks' operations).

**A.2 Per lever.**

| lever (slice) | ships to | target rows | threshold | price |
|---|---|---|---|---|
| the heap's access path (WS-N3.1) | both machines, its accessors being shared code: the owner's Windows machine for its threshold, the release machine for A.1 (ii) | V4's rows that survived placement (P3.11's Q2): `interp` under both executors, the reference suite, `gc_costs --only heap` on 1 and 15 workers, `platform_costs --only commit`, D59's rows but the rollback of 10 001 undo entries (bimodal by process, P3.9's finding 8) | **V4's numbers**: on every target row the new path's time over `zeroed-semispaces`' at the same layout at most 1 + σ, at both layouts | the commit charge of `run --eval '3 + 4'` and of the suites (their peak committed memory) within 10 % of the base's |
| one codegen unit (P4) | both machines | `interp` under both executors, the reference suite | the `interp` rows' geometric mean at most 0.98 at both layouts (ADR-021 E.4 a's 2 % on dispatch-bound code); the crate-alone form chosen when it recovers at least 80 % of the whole build's gain (E.4 c) | a clean `cargo build --release -p manytalk` under twice the base's time on each machine (E.4 c) |
| the segment heap (WS-N3.3) | the owner's Windows machine | `platform_costs --only commit`'s small allocations on 1 and 15 threads, `--only process,spawn`, the suites at the reference executor, 15 and 63 workers | at least 10 % on the small allocations, or 2 % on a suite, at both layouts | the suites' peak committed memory within 10 % of the base's |
| the timer (WS-N3.2) | the owner's Windows machine | N2.1's probe (200 sleeps of 1 ms) under both executors, `platform_costs --only timer` | the probe at most 2.5 ms a sleep under each executor (V3's 2.465) | the suites at 15 and 63 workers within 1 + σ: V3's 1.063 is the loss this lever must not have |
| the method cache (WS-A13.1) | both machines | the suites at the reference executor, 15 workers and the default; `interp`'s `send`; the counts | at least 2 % on the reference suite at both layouts | `level0_costs --only idle` within 1 + σ (a send under the flag tests the entry's byte, ADR-022 G.1); the cache at most 64 KiB a worker |

D61's fallback (B.1) is taken only when WS-N3.1 misses its threshold on the reference suite with
B.1's refinement (d) built as well.

**A.3 Options.** (a) Each lever's effect at one layout against the sessions' spread (ADR-025 D.6) —
the layout alone moves rows by 2 to 8 %, so a lever could ship on its layout's luck; (b) the rule
above: the effect at two layouts against the larger of the layout's and the run's spread, a gain
on one shipped machine and no loss on any; (c) three layouts or more (H.3's `fn-N` builds beside
the reshuffles) — a range widens with its configurations, and the holds grow by half for each.
*Recommended: (b)*: it is (d) as D61 decided it, A.2's numbers follow the record's precedents
where it has them (E.4's 2 %, 80 % and twice the build time; V3's 2.465 ms), and a lever that
helps one platform and costs the other nothing still ships.

### B. Each lever's design

**B.1 The heap's access path on Windows** (WS-N3.1; ADR-024 B.6 as amended). The commit ahead of
the carves stays as WS-N1.3 built it; what changes is how an operation reaches the committed words.

*Options for the access path and its soundness:*

- (a) **A slice over the whole reservation**, `&[AtomicU64]` of `max_words` words, the zeroed arm's
  code exactly. Rust's rules do not allow it: a reference must point to memory allocated for its
  whole extent (the Reference's "dangling" rule; `dereferenceable` to LLVM, which may load from such
  memory speculatively), and pages reserved but not committed are not accessible — a read or a write
  raises an access violation (`STATUS_ACCESS_VIOLATION`), which ends the process. The reference is
  invalid from its creation whether or not a word past the mark is touched, and `Deref` would hand
  safe code an index past the mark that compiles. Rejected.
- (b) **A base pointer and the reservation's length** in the space, each access `base.add(i)`
  behind `i < max_words` — the zeroed arm's instructions —, sound only through the crate's
  invariant that no index reaches past the bump pointer: a misread header (Found 2) would reach an
  uncommitted page, so every accessor would also check an object's end against the bump pointer,
  and `mt-heap` would hold Windows `unsafe` of its own, against D52's record (ADR-007's note of
  2026-11-01).
- (c) **The committed slice, borrowed once per operation.** `Reservation::committed` and
  `committed_words` become `#[inline]`, so the borrow compiles into `mt-heap` without a call;
  `Space::words()` answers the slice (on Windows the committed prefix, elsewhere the zeroed box),
  and every operation borrows it once and indexes the borrow: `locate` hands its borrow with the
  index to `shape_at` and to the accessor; the allocator's fill borrows after its carve; the copier
  borrows the from-space once per collection and the to-space after each carve (`Copier::open`);
  the scan, the weak and ephemeron passes, the census, `raw_words` and the image's save and load
  borrow once per pass. Per word nothing is left but the bounds check both arms make; per object one
  acquire load of the committed mark beside `locate`'s load of the bump pointer, which every system
  pays — a plain load on x86-64. No `unsafe` and no record change.
- (d) **(c), the reservation lending its carved prefix**: the bump pointer and the carve
  (`Space::acquire`'s commit and compare-and-swap) move into `mt_platform::Reservation` on Windows,
  which lends the words below its bump pointer, so the one atomic load per operation is the load of
  the bump pointer `locate` makes anyway — the zeroed arm's count. The carve then exists twice:
  `mt-heap`'s for the zeroed arm, the platform crate's for Windows.
- (e) **Commit on first touch**: a vectored exception handler that commits the page of an access
  violation inside a reservation and resumes — (a)'s slice made good in effect, as macOS maps on
  touch —, at the price of a process-wide handler beside the standard library's own, an exception
  per new page, an abort inside the handler at the commit limit and three more foreign functions.
  Rejected for its reach.

*Recommended: (c)*, and (d) in the same slice should (c) miss A.2's threshold: (c) needs no
`unsafe` and no record change, and its one load per operation reads a line written once per 16 MiB
of carves; (d) removes that load for a second carve. (b) is (d)'s speed held by the crate's
correctness alone.

*The soundness argument for (c).* The slice is committed memory throughout, as ADR-007's note on
`committed_words` states: aligned, committed, reached only as atomics while the reservation lives.
An index past the committed mark — a stale or forged oop, a misread header — fails the slice's
bounds check and panics before anything is read, as today; never an access violation. That no
legitimate index ever reaches the mark lives where it lives today:

- the carves: `Space::acquire` commits up to a carve's end before its compare-and-swap moves the
  bump pointer past it (`AcqRel`), so a chunk's words are committed before any thread learns of
  them, and every oop to them reaches another worker through a publication after the commit;
- the collector's copy: `Space::commit_for_copy` commits the to-space up to `copy_bound` before
  anything moves, a carve past that bound committing on demand; a borrow made before a carve covers
  what was committed then, so the copier and the scan borrow the to-space again after each carve;
- the loader: `Space::over` keeps its plain allocation, whole;
- the image's save and the heap walks (the census, the weak and ephemeron passes, `raw_words`): they
  read below the bump pointer of a stopped world, and the to-space a flip leaves keeps its pages.

(c) adds no `unsafe` item. (d) changes one in `mt-platform`: the slice it lends ends at its bump
pointer, its `// SAFETY:` comment that every word below the bump pointer lies in the committed
prefix, since the reservation's own carve commits before it moves the bump pointer.

*Files* (WS-A's `mt-heap` files in commits of their own): `crates/mt-platform/src/windows.rs` (the
two `#[inline]`s; (d): the carve and the lent prefix), `crates/mt-heap/src/space.rs`
(`Space::words`), `lib.rs` (the accessors take `locate`'s borrow), `alloc.rs`, `gc.rs`,
`ephemeron.rs`, `weak.rs`, `census.rs`, `image.rs`. *Tests*: Windows-only — a fresh chunk's words
within a borrow made after its carve; a borrow made before a carve that does not cover the chunk,
which pins the copier's re-borrow; with (d), the carved prefix against concurrent carves from eight
threads, as the crate's own test commits today —; on the owner's machine `mt-heap`'s tests, the
suites and `MANYTALK_GC_STRESS` per package (data). *macOS*: `Space::words()` is the box, and the
call sites borrow once where they indexed the field — the same operations; the release machine runs
the guard rows (A.2).

*D61's fallback, weighed.* Should the threshold be missed with (d) as well, D61 gives the `manytalk`
binary the zeroed semispaces. Asked for by `manytalk`'s dependency on `mt-heap`, the feature cannot
stay with the binary (Found 3): `cargo test --workspace` — `scripts/check.sh`, the stage gates' Rust
rows — would build every test binary's heaps zeroed, 4 GiB of commit for each heap on each test
thread, the failure of ADR-024 Context item 7 that B.6 exists to prevent. So the fallback is the
release build's alone: `scripts/package.sh` and the release gate's step 0 build `manytalk` with
`--features zeroed-semispaces` on Windows, as V4's builds were made, and every workspace build keeps
the reservation. Its costs: every `manytalk.exe` charges 4 GiB of commit at its first heap — on a
16 GB laptop a few processes reach the commit limit until Windows grows its page file, on Windows
11's minimum of 4 GB one or two —; the CLI's integration tests run the workspace build's binary,
not the archive's heap; and step 9 packages the binary step 0 built, which step 7's
`scripts/check.sh` must not replace (to be verified by the slice). getting-started would state the
charge. Question 4 asks whether the owner keeps the fallback at that price.

**B.2 The interpreter in one codegen unit** (P4; ADR-021 E.4 c's release profile as amended).

*Options*: (a) `[profile.release] codegen-units = 1`, the whole build: every crate one unit — the
interpreter, the allocator and collector of `mt-heap`, the scheduler, the ledger; (b)
`[profile.release.package.mt-interp] codegen-units = 1`, the interpreter's crate alone. Generic and
`#[inline]` functions are compiled where they are used, so (b) puts into the interpreter's one unit
everything its hot paths instantiate — `step::<Plain>`, `send_at::<Plain>`, the barrier's
`read_slot`, `write_slot` and `read_binding::<Plain>` (`mt-authority`), the heap's `#[inline]`
accessors (E.4 c) —, and leaves at sixteen units the non-generic code of the crates below it:
`alloc_with`, the collector, the scheduler, the ledger. P3.7 measured (a) alone, as `cgu-1`.
*Recommended*: both built and measured (P4.2, P4.3); (b) when it recovers at least 80 % of (a)'s
gain on the `interp` rows' geometric mean on each shipped machine (E.4 c's rule for `#[inline]`
against thin LTO), else (a); either within A.2's price. The `profiling` profile inherits `release`
and with it the units, so its profiles stay the shipped code's; `bench` inherits it too (P3.7
verified it for the variable, the slice verifies it for a package's override). Thin LTO stays
off (E.4 c).

*The layouts of a one-unit build.* A crate of one unit has no partition for `-C metadata` to
reseed. Whether the seed still moves its code — the order of symbols inside the unit, the other
crates' units around it — is P4.1's first check, read from each build's hot offsets; where it moves
nothing, the second layout of a build whose interpreter is one unit is its `fn-32` (ADR-025 H.3:
every function on 32 bytes, the same code, each function moved by its padding).

*Files*: `Cargo.toml`'s profile, one line, in P4.1's lever branch for the measurement and merged
with P4.4's verdict; ADR-021 E.4 c's note; `docs/development.md`'s profile row.

**B.3 The segment heap on Windows** (WS-N3.3; ADR-024 A.4 and E.1 as amended). Rust's `System`
allocator on Windows takes its memory from the process heap (`HeapAlloc` on `GetProcessHeap()`),
which an application manifest can make a segment heap instead of the NT heap.

*The element*, in a tracked manifest of the binary's crate, `crates/manytalk/manytalk.manifest`:

```xml
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <heapType xmlns="http://schemas.microsoft.com/SMI/2020/WindowsSettings">SegmentHeap</heapType>
    </windowsSettings>
  </application>
</assembly>
```

Microsoft documents `heapType` for Windows 10 version 2004 (build 19041) and later, which every
Windows 11 build is; the schema, the minimum build, and whether the element applies without a
`compatibility` section naming Windows 10 are to be verified by the slice.

*How it is embedded* — options: (i) the linker's `/MANIFEST:EMBED` and `/MANIFESTINPUT:<file>` in
`.cargo/config.toml`'s two Windows tables beside A.4's flags: every Windows binary the workspace
links carries it — `manytalk.exe`, the test binaries and the benches, so the suites, the Rust rows
and the in-process benches run on the allocator that ships —, macOS reads nothing of it, but the
path is relative to the linker's working directory (the workspace root, to be verified, for the
host's own artifacts too: a native Windows build links the dependencies' build scripts and
procedural macros with the same table, so the slice builds and tests the whole workspace there) and
`RUSTFLAGS` drops it with A.4's flags, which `scripts/package.sh` refuses and the kit prepends;
(ii) a build script of `manytalk` printing `cargo:rustc-link-arg-bins=` the same two arguments, the
path made absolute from `CARGO_MANIFEST_DIR`, kept under `RUSTFLAGS` — `manytalk.exe` alone, a build
step on every platform (A.4 rejected one for that), and the tests and benches on the NT heap.
*Recommended: (i)*, (ii) should the relative path not resolve. How rustc's own linker arguments meet
`/MANIFEST:EMBED` is the slice's to verify, by the resource read back.

*How a gate checks it*: `tools/pe_imports.py` reads the resource directory (the data directory's
entry 2), the `RT_MANIFEST` resource (type 24, identifier 1) and its `heapType`; `--check` fails
without `SegmentHeap`, and `scripts/package.sh`'s smoke test and the kit's Windows builds already
run `--check`. That the process heap is a segment heap at run time is to be verified by the slice
through the measured allocation rows and, where Windows reports it, the heap's own information.

*What it is measured on*: A.2's rows, and the commit charge (`tools/proctree.py`'s peak) and
process start, where the loader now reads a manifest.

*The alternative*, another allocator — a third-party crate as `manytalk`'s `#[global_allocator]`
(a first third-party normal dependency with C sources and a C compiler in the build, an amendment
of ADR-007 with its `cargo deny` configuration) or one of our own over `VirtualAlloc` (size
classes, thread caches, `unsafe` in `mt-platform`: a project of its own). Not this round's: the
manifest needs no code and no dependency; should the allocator's share remain in the suites'
remainder (P3.5's 1.22 to 1.26, read again at boost by P3.11), a later record weighs them.

**B.4 A high-resolution timer for the runtime's own timed waits on Windows** (WS-N3.2; ADR-024 B.8
as amended). *The waits, and which need accuracy*:

| wait | where | on Windows today | needs it |
|---|---|---|---|
| a sleep's deadline, `SystemClock sleepMillis:` (`WaitReason::Sleep`), fired by `fire_timers` before every pick | `mt-sched`'s `scheduler.rs`; `mt-interp`'s `primitives/system.rs` | noticed when a worker next wakes: up to a tick late | yes: the one wait whose end the corpus observes, under `run`, `serve` and the parallel executor |
| the reference executor's idle wait, `Condvar::wait_timeout` up to the next deadline, at most 20 ms (`IDLE_SLICE`) | `Scheduler::wait_for_runnable`, `Executor::idle_wait` | whole milliseconds, ended on the tick | only while a deadline is pending |
| an idle parallel worker's park, `park_timeout` of 2 ms (`PARALLEL_IDLE_SLICE`) | `Scheduler::idle_parallel` | ended on the tick | no: a look again, woken by an unpark on a push; it must not wake more often (V3's 1.063) |
| the pool's completion waits (`pop_timeout`, `wait_for`) | `mt-net`'s `pool.rs` | ended on the tick | no: notified on a completion |
| the accept poll (5 ms), the pool's own sleep (25 ms slices), a rename's retry (100 ms) | `pool.rs` | `thread::sleep`, already a high-resolution timer | no |
| a socket read's wait, `WSAPoll` in 25 ms slices; a write's one timeout | `pool.rs`, `mt-platform` | — | no: a slice bounds a look at the flags |
| `manytalk test`'s per-test limit (10 s under the parallel executor) | `crates/manytalk` | — | no |

So only the sleeps' deadlines need accuracy; under `manytalk test` the reference executor's virtual
clock never waits, and stays as it is.

*Options*: (a) our own `timeBeginPeriod(1)` for the process (V3) — every timed wait of the process
ends on time, the idle workers' parks among them, which cost the suite at 63 workers 6 %; ADR-024
B.8's "no `timeBeginPeriod`" stands; (b) **one timer thread** per scheduler on the monotonic clock
that waits on a high-resolution waitable timer for the earliest deadline and on an event for a new
earlier one; (c) the same thread over the standard library's `thread::sleep` — itself such a timer —
in short slices, no foreign function, but a deadline registered while it sleeps is late by up to its
slice, and it wakes once a slice while any timer is pending; (d) every waiting worker on the timer
and an event of its own instead of the standard library's parker — rejected: it rewrites ADR-011
A.2's lost-wake protocol and the parker's 0.70 µs round trip. *Recommended: (b).*

*The design.* `mt-platform` gains `HighResolutionTimer`: `new()` makes a waitable timer
(`CreateWaitableTimerExW` with `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`) and an auto-reset event
(`CreateEventW`); `wait(due: Option<Duration>)` arms the timer for a relative due time
(`SetWaitableTimer`) and waits for the first of the two (`WaitForMultipleObjects`), answering
which; `signal()` sets the event (`SetEvent`); the drop closes both (`CloseHandle`). Microsoft
documents the flag from Windows 10 version 1803 (build 17134), before every Windows 11 build (to be
verified by the slice); where the call refuses it, no thread starts and the waits stay as today.

`mt-sched` gains, under `cfg(windows)`, a thread started at the first `Sleep` deadline a `park`
registers on the monotonic clock (`run`, `serve`, the parallel executor). It waits for the earliest
deadline; at the timer it fires the due timers through the wake a service completion takes (one
that leaves `wake_pending`, ADR-011's notes "WS-K5"), so the process is pushed and an idle worker
unparked, or the reference executor's condition variable notified; at the event it re-arms. A
`park` that registers a deadline earlier than the earliest pending one signals the thread; the
scheduler's shutdown signals it to end, and the executor joins it. `mt-sched` depends on
`mt-platform` for Windows alone, as `mt-heap` and `mt-net` do.

*What it costs against today.* Per deadline: a re-arm, a `SetEvent` when the deadline is the new
earliest, one thread woken by the timer, and the push and unpark every wake pays (Windows' round
trip 0.70 µs, ADR-025). No worker wakes more often than today: the idle workers' 2 ms park and the
reference executor's slice end on the tick as before. Expected: a 1 ms sleep near `thread::sleep`'s
own 1.52 ms (P3.3's finding 5) with the deadline's rounding up to a whole millisecond
(`Scheduler::deadline_in`), against 15.75 ms today and V3's 2.47 — A.2 measures it.

*Foreign calls*: six, in `mt-platform` (`kernel32`, `kind = "raw-dylib"` as the crate's others),
each in one block of the safe wrapper with its `// SAFETY:` comment — the handles are the
wrapper's own, valid from `new` to the drop, which closes each once; `SetWaitableTimer` reads one
due time on the caller's stack and takes no completion routine; `WaitForMultipleObjects` reads the
array of the two handles on the caller's stack —, and the wrapper's `Send` and `Sync` (kernel
handles belong to no thread); they join D52's list by this record (ADR-007's note, E).

*Tests*: Windows-only — a 1 ms sleep under each executor ending within 3 ms; an earlier deadline
registered during a later wait ending first; the thread ended and joined at shutdown; the
wrapper's own (a due time, the signal) —, and on the owner's machine N2.1's probe and the suites
(data). *macOS*: nothing changes.

**B.5 A larger or two-way method cache** (WS-A13.1; ADR-022 B.1 as amended). Today `MethodCache`
(`mt-interp`'s `send.rs`) is 1 024 direct-mapped entries of `{ class, selector, method, resolved,
epoch }`, indexed by a mix of the class index and `selector.raw() >> 3`, emptied at every
collection.

*Options*:

- the geometry: 1 024 × 1 (today), 512 × 2, 1 024 × 2 and 2 048 × 1 (sets × ways), within A.2's
  64 KiB, and 2 048 × 2 and 1 024 × 4 counted as what more entries would leave; with two ways or
  more, the replacement fills an empty way, else the least recently used (a bit per set written on
  a hit that changes it) or the least recently filled (written on a fill alone, nothing on the hit
  path);
- the index: the selector's address as now, or the selector's identity hash — its semantic hash
  (Found 4) —, which takes the image's object placement out of the cache's collisions (the moves
  M7.0's and P1.1's sections traced to it) at the price of a dependent load of the selector's
  `H1` in every send's lookup, the load the predictor already makes under the flag;
- the entry and the L1: 32 bytes an entry (Found 5), two ways in one 64-byte line when a set is
  aligned; Zen 5's L1d is 48 KiB and the M4's 128 KiB, so 2 048 entries or more pass Zen 5's L1d —
  a loop touches few entries, while the suite's working set misses the L1 at any of these sizes.

*The counts first.* P4.1's measuring build counts every candidate geometry and both indexes in one
run (B.6, item 5): the reference suite's and the `interp` rows' misses and evictions, the same on
every machine (ADR-025's amendment, Found 1; P3.7's verification), so no hold is needed for them;
every candidate meets the same run, so the suite's two modes (P3.11's open finding 6) meet them
alike, and three runs give the range.

*The choice*: A13.1 builds the smallest candidate within the 64 KiB whose suite misses lie within
10 % of the fewest any of them reaches, with the identity-hash index where its misses lie within
10 % of the address index's at that geometry, and the replacement with fewer misses where they
differ by more than 2 %; A.2's timing decides whether it ships. The epoch's stamp and the clear at
every collection stay: the entries hold oops, which a collection moves.

*Restricted Level 0's arrays follow the entries.* `level0` (a byte an entry) and `level0_record`
(two bytes) are allocated per slot, sets times ways, filled and cleared with their entries;
`lookup_cached_at` answers the slot of the hit or the fill. An issue record's `cache_index` (`u16`,
`level0.rs`) names the issuing worker's slot, while the lesson is learnt on the worker that observes
(ADR-022's notes of L1.2), whose cache may hold the method in another way of the set: so the record
carries the set, and `level0_follow` finds the method's way by its entry (`entry.method == method`,
as it checks today), leaving the byte alone when no way holds it. The send's one test of its byte
is unchanged (ADR-022 C.1; A.2's guard).

*Files*: `crates/mt-interp/src/send.rs` (the geometry, the index, the replacement), `level0.rs` (the
set in the issue record, `level0_follow`), `send/placement.rs` (the measuring build's counts follow
the shipped geometry); ADR-022 B.1's note. *Tests*: two keys of one set kept under two ways and
evicting each other under one; the epoch and the clear; a lesson finding the method in the
observer's other way; the suites and `Conformance-LevelZero` under both executors; the shipped
build's counts equal to the simulation's for its geometry. *macOS*: the same change, measured there
(A.2).

**B.6 The measuring kit** (WS-P4.1): ADR-025's kit, its three findings fixed (P3.11's open findings
1 to 3) and the round's additions.

1. *`--clock-peak` on a multi-worker doit* (`benches/support/`). Each 100 ms sample reads every
   thread of the doit's process that used processor time since the last one (`/proc/<pid>/task/*`'s
   processor and times) and the clock of each one's CPU; the run's clock is the median over those
   threads, so a run of one thread is judged as before and worker 0 parked beside fourteen busy
   workers no longer marks it. Tested on recorded `/proc` fixtures; the owner's Linux machine is
   not needed for it.
2. *The floor after the images* (`tools/platform_study.py`). A part writes an image only when its
   binary changed since the image was made (the binary's SHA-256 recorded beside the image), and
   after any build or image write it waits for three quiet readings in a row, up to `--quiet-wait`,
   before the floor's ten; a part refused as not quiet retries once inside its hold with
   `--no-build` (P3.9's departure 3, made the driver's).
3. *The holds' model* (Found 6). `platform_study.py plan SET --from DIR` projects every hold from an
   earlier run's records: each bracketed run its execution and a reading (2.05 s; 2.27 s on the
   release machine), the warm-ups, the repeats as that machine's records show them per bench (on
   the Windows machine 6.7 % of P3.3's runs repeated and 19.5 % of P3.9's kept marked), each
   part's floor, builds' check, image writes and settle as measured (1.2 to 2.6 minutes a part
   there); it splits a hold by `--only` where its projection passes 48 minutes, four fifths of the
   limit, in place of P3.4's 57.
4. *The lever sets.* A build from a named commit (`--build NAME=COMMIT`, a `git archive` of it as
   now), at L0 or L1 (C.1); each lever's set (A.2's target rows and the guard rows) over the base
   pair and its own, the base pair shared by every lever a hold runs; the one-unit builds' layout
   check (B.2); and `platform_study.py keep --records DIR`, which computes A.1's ρ₀, ρ₁ and σ for
   every row and prints each lever's verdict per rule, for the analysis slice to state.
5. *The cache's candidates.* In the measuring build `placement` (`mt-interp`'s `send/placement.rs`,
   a commit of its own) every lookup is also fed to tag-only simulations of B.5's geometries,
   replacements and indexes — their fills, the clears at each collection, the epoch —, whose hits,
   misses and evictions join the run's report line. The default build compiles none of it.
6. *The reshuffle beside the checks* (`tools/baseline_check.py`, WS-D's file, a commit of its own):
   a checks table's column whose header begins with `reshuffle` is reported beside each check,
   never checked (question 3), as `warm` is (D40, question 4).

The kit's own lever branch (B.2's two forms, a profile line each) and its smoke runs — on the
release machine, and on the owner's Windows machine as data — are P4.1's.

**B.7 `x86-64-v3` left to specific builds** (D61). A *specific build* is a user's own source build
for the machine at hand, made with a documented flag: never an archive, never a gate's binary.
getting-started's Windows build section gains a few lines: set `RUSTFLAGS` to `-C
target-cpu=x86-64-v3` together with A.4's two flags (and, with B.3 (i), the manifest's two
arguments), since `RUSTFLAGS` replaces `.cargo/config.toml`'s tables, build with `cargo build
--release -p manytalk`, and check the result with `tools/pe_imports.py --check`; the effect quoted
as measured — on the same processor under Linux the reference suite at 0.885 of the default
build's time (0.884–0.886 over two layouts) and the interpreter's loops at 0.87–0.98 (ADR-025 V5,
P3.8's finding 5), not measured on Windows —; the binary runs only on processors with
`x86-64-v3`'s instructions (AVX2, BMI1, BMI2, FMA, MOVBE: to be verified by the slice which
generations those are), and no gate runs it (`scripts/package.sh` refuses `RUSTFLAGS` on Windows).

### C. The measuring rule (d) and the protocol

**C.1 Two layouts.** L0 is a build as Cargo makes it, the bytes that ship. L1 is the same commit
with `-C metadata=placement-N`: on each machine the first N (1, 2, …) whose `step::<Plain>` — the
dispatch loop — lies at another offset in its page than in the base's L0, read from the kit's build
records (P3.7, P3.9 and P3.10 found that a seed moves the hot functions on one machine and leaves
them on another); the same N for every build of the round on that machine, recorded. On Windows
every build's `RUSTFLAGS` begins with `.cargo/config.toml`'s table (ADR-025 H.3), and every
`manytalk.exe` passes `tools/pe_imports.py --check`.

**C.2 The baseline rows and their ranges.** The baseline rows are the rows of the last `§34.4
baseline` section that `tools/baseline_check.py` reads: the categories at a glance, every category's
tables and D39's three checks. The next such section — P4.5's with D (a), else the next release's —
measures the candidate's shipped build (L0) with its reshuffle (L1) alternating run by run, and
prints beside each row's value the reshuffle's value of the same row; the at-a-glance table and the
checks table write each number as `L0 (L1)`, and the checks table gains a column `reshuffle` that
`baseline_check.py` reports beside each check and never checks (question 3). It binds the release
machine alone (D39); the Windows machine's step 5 stays data. Between releases the lever sets print
every row they run at both layouts, and the baseline section changes only at a release (D).

**C.3 Sessions, holds and records.**

- *A lever's session*: its builds and the base pair alternating run by run inside each bench
  invocation where the bench alternates, between invocations otherwise, the order reversed every
  other round (ADR-025 H.7); five rounds, three for the scaling rows and the longest benches; one
  session a lever, its configurations alternating inside the hold (P3.2's and P3.3's departures 3
  and 4); the combined candidate against the base in a second session (P4.3's last holds, and on
  the release machine P4.5's baseline).
- *Quiet*: D55's limits — 1 % on the Windows machine, 5 % on the release machine —, B.6's settle
  and the hold's floor before each part, a run read at the limit repeated once and kept marked.
- *Holds*: the measuring lock of each machine, at most 60 minutes, projected at most 48 by `plan`
  (B.6), in a window the integrator grants, one hold at a time per machine; on the Windows machine
  ProBalance's state read before each hold (D57's `OocOn`), and the hold detached as P3.9's were.
- *Records*: ADR-025 D.7's line per run, with each build's commit, flags, layout, binaries' SHA-256,
  code digest and hot offsets; the run records stay outside the repository (ADR-025 E).
- *The stack band* (ADR-025 H.5, left out by D60): a build can land in a machine's band — on the
  release machine a build is in it on every run or on none, `object` on one worker up to 1.90 —, so
  a guard row that moves by the band's size at one layout alone, on the band's rows, is named in
  the verdicts, and the builds at that layout are measured again at the next seed in place of it;
  nothing of the band's mechanism is measured.
- *Results*: `crates/mt-conformance/benches/RESULTS.md` gains "The platform levers (ADR-026): the
  release machine", "…: the owner's Windows machine" and "…: the verdicts" — headings that do not
  name the baseline, so `baseline_check.py` reads on —; the slices' notes are this record's.

**C.4 The budget per machine** (projected from ADR-025's records with B.6's model; `plan` fixes it
from P4.1's smoke runs):

| machine | holds | what |
|---|---:|---|
| the owner's Windows machine | about 13, some 11 hours of the lock | the heap (six builds: the base, the new path and `zeroed-semispaces`, each at two layouts) 4; the timer and the segment heap 3 together; the cache 2; one codegen unit (six builds) 2; the combined candidate 2 — the base pair shared where holds meet. Beside them, as data: the N slices' tests and P4.1's smoke runs, about 4 hours; with a release, the gate (about 6 hours) and the archive at the tag |
| the release machine | about 5, and with a release about 4 more | one codegen unit 2; the cache 2; the heap's guard rows 1; with a release P4.5's baseline over two layouts (P2.3's two holds doubled), the gate (about 3.5 hours) and ADR-024 D.4's run without the ARMv8.1 atomics |
| the owner's Linux machine | none | no lever ships to Linux (M10's), and the stack band and its `perf` counts are out |

The cache's counts (B.5) take no hold: they run under the lock without quiet waits, as E.4 (a)'s
counts did.

### D. The release

*Options*: (a) **ManyTalk 0.2.1** at the round's end, with every kept lever: the version 0.2.1
(`Cargo.toml`'s workspace version, the release gate's `release_version`, Found 7, the CHANGELOG's
cut); the §34.4 baseline on the candidate with its reshuffle beside every row (P4.5, C.2) — D39's
checks re-taken on the release machine, since one codegen unit and the cache move its rows, as
P1.4 and P2.3 re-took them —; ADR-024 D.4's run without the ARMv8.1 atomics on the candidate; the
release gate over 1000 seeds on the release machine and, from a `git clone`, on the owner's Windows
machine (D52's "verified"); the owner's acceptance of this record as built; the tag `v0.2.1` and
both archives, which replace 0.2.0's as the supported series' (D45; `SECURITY.md`'s 0.2.x
unchanged). (b) **The levers wait on main** for the next release: each kept lever merges, main's
baseline reads "re-measure" until that release measures it, and 0.2.0 stays the archive users
have. *Recommended: (a)*: the round's purpose is the levers in the builds, the Windows levers
reach the people who run 0.2.0 on Windows only through a release, and the gates are the ones 0.2.0
passed.

### E. The documents and amendments

Each is written by the slice that builds its facts; this record lists them.

- **ADR-024**: B.6 (the access path borrowed once; with (d), the carved prefix lent by the
  reservation; the fallback's form if taken), B.8 (the timer thread; "no `timeBeginPeriod`" stands),
  A.4 and E.1 (the manifest's link arguments and its check), the D52 list (the timer's six
  functions); notes by WS-N3.1 to N3.3.
- **ADR-007**: the note on `mt-platform` — `HighResolutionTimer`'s foreign functions, the two
  `#[inline]`s, with (d) the carve —; no normal dependency (WS-N3.1, WS-N3.2).
- **ADR-022** B.1: the cache's geometry and index, the arrays per slot, `cache_index` the set
  (WS-A13.1).
- **ADR-021**: E.4 (c)'s profile line (P4.4); E.2's method gains C.1's two layouts, and E.3's
  section the reshuffle column of C.2 (P4.1, P4.5).
- **ADR-001**: a note that the method cache indexes by the selector's identity hash, if B.5 takes
  it.
- **ADR-011**: the notes "WS-K3" on sleeps: on Windows a sleep ends through the timer thread
  (WS-N3.2).
- **ADR-025**: none; its accepted text stands.
- `docs/getting-started.md`: the Windows sleep's sentence (about 2 ms in place of 15.6, if B.4 is
  kept), B.7's recipe, the fallback's commit charge if taken; `docs/development.md`: the kit's new
  commands and options, the profile's row, `pe_imports.py`'s manifest check;
  `docs/architecture.md`: the platform layer's paragraph (the timer thread, the manifest);
  `CONTRIBUTING.md`: C.1's two layouts in "Measuring"; `README.md`'s status, `docs/roadmap.md` and
  `CHANGELOG.md` — each lever's line at its merge, the integrator's.

### F. The slices

**F.1 Streams.** The measurements and the kit are WS-P's, P4.x; code levers go to their crates'
streams: the method cache to WS-A (VM core; `send.rs` and `level0.rs` were WS-L's in M8, ADR-022
L.7, and no WS-L slice runs this round), the three Windows levers to WS-N — the stream that builds
what ships for a platform (ADR-025 F.1), WS-N1.3's successor for the heap —, each change to another
stream's file a commit of its own.

**F.2 The slices.**

| slice | size | files | machines | after |
|---|---|---|---|---|
| WS-P4.1, the kit | M | B.6 1 to 5 (`tools/platform_study.py` and its tests, `benches/support/`, `mt-interp`'s `send/placement.rs`); B.6 6 (`tools/baseline_check.py` and its tests); B.2's lever branch; its notes; rows for `docs/development.md` and `CONTRIBUTING.md` to the integrator | the release machine (smoke runs, B.5's counts, C.1's seed); the owner's Windows machine (smoke runs, C.1's seed; data) | this record merged, its defaults applying |
| WS-N3.1, the heap's access path | M | B.1's files; ADR-024 B.6's note; ADR-007's note | the Mac; the owner's Windows machine for its tests (data) | this record merged |
| WS-N3.2, the timer | M | `mt-platform` (`HighResolutionTimer`), `mt-sched` (the thread, `park`'s signal, the Windows dependency); ADR-024 B.8's and ADR-011's notes; ADR-007's note | the Mac; the owner's Windows machine for its tests (data) | this record merged; rebased on N3.1 where both touch `mt-platform` |
| WS-N3.3, the segment heap | S | the manifest; `.cargo/config.toml`; `tools/pe_imports.py` and its tests (a fixture with the resource); ADR-024 A.4's and E.1's notes | the Mac; the owner's Windows machine for the link and the resource read back (data) | this record merged |
| WS-A13.1, the method cache | M | B.5's files; ADR-022 B.1's note; ADR-001's note if the identity hash is taken | the Mac | P4.1's counts |
| WS-P4.2, the release machine | M | its `RESULTS.md` section; its notes | the release machine, about 5 holds | P4.1 merged; A13.1's and N3.1's branches ready |
| WS-P4.3, the owner's Windows machine | L | its `RESULTS.md` section; its notes | the owner's Windows machine, about 13 holds | P4.1 merged; the lever branches ready |
| WS-P4.4, the verdicts | S | `RESULTS.md`'s verdicts; its notes; the kept profile line (`Cargo.toml`) with ADR-021 E.4 c's note; B.7's recipe and the kept levers' sentences (WS-H's files, commits of their own) | the Mac, documents only | P4.2, P4.3 |
| WS-P4.5, the baseline on the candidate (with D (a)) | M | `RESULTS.md`'s "ManyTalk 0.2.1: the §34.4 baseline (release candidate …)" with C.2's columns; its notes | the release machine, about 4 holds | the kept levers merged, the candidate cut |

**F.3 The order.** P4.1, N3.1, N3.2 and N3.3 start together once the owner has decided G's
questions; A13.1 follows P4.1's counts. The levers are measured from their branches, each
rebased on the round's base, so that a lever not kept never lands on main; P4.2 and P4.3 run side
by side, each machine's holds one at a time in the integrator's windows. P4.4 states the verdicts;
the integrator merges the kept levers, each with its documents; with D (a), the candidate, P4.5,
D.4's run and the two release gates follow, then the owner's acceptance and the tag. A finding that
needs code goes to the integrator, as in ADR-025.

### G. The owner's questions (defaults apply until decided)

1. **The release** (D). (a) ManyTalk 0.2.1 at the round's end with every kept lever, the baseline on
   the candidate with its reshuffle beside every row and the two release gates; (b) the levers wait
   on main for the next release. *Default and recommendation: (a).*
2. **The machines** (C.4). (i) The owner's Windows machine for this round: the N slices' tests and
   P4.1's smoke runs (data), about thirteen holds of at most 60 minutes in the integrator's windows,
   one at a time, timings inside them measurements as in ADR-025's round, the background as D57
   left it (ProBalance off), and with D (a) the release gate (about 6 hours) and the archive at the
   tag. (ii) The owner's Linux machine: not needed — no lever ships to Linux and nothing of the
   round needs `perf`; should the owner want the Linux target's numbers of one codegen unit for the
   record (its 0.72–0.82 there), one session under ADR-025 H.2's warm rule at the default EPP, or at
   EPP `performance` if the owner sets it for the hold and restores it. *Default and
   recommendation*: (i) as asked; (ii) none.
3. **The keep rules that are judgements** (A). (i) A.2's thresholds and prices — 2 % on a suite or
   the `interp` rows' mean, 10 % on the allocation probes, the 80 % share for the crate-alone build,
   V4's numbers read as "within the spread of `zeroed-semispaces`", 2.5 ms a 1 ms sleep, twice the
   build time, 10 % more commit, 64 KiB of cache; (ii) D39's checks with their reshuffle beside them
   (C.2): reported, never checked, or binding at the lower of the two layouts. *Default and
   recommendation*: (i) as A.2 states them; (ii) reported, never checked, as the warm numbers are
   (D40, question 4).
4. **D61's fallback at its price** (B.1). Should the heap's new path miss V4's numbers with (d)
   built as well: (a) as D61 decided, the zeroed semispaces in the Windows release build alone,
   4 GiB of commit per `manytalk.exe` and the CLI's tests on another heap than the archive's; (b)
   no fallback — the new path ships for what it gains and the remainder is recorded. *Default*:
   (a), D61's decision. *Recommendation*: (b): the fallback trades what the new path leaves over
   for a commit charge that a smaller machine than the owner's feels with every process, and for
   tests that no longer run the heap that ships.
5. **The timer's foreign functions** (B.4; the integrator's addition at the review). D52 decided
   the platform crate's foreign calls as a list, which WS-N2.1 kept to when it declined
   `CancelIoEx` and `SetThreadGroupAffinity` (ADR-024's notes of N2.1). (a) B.4 (b)'s six `kernel32`
   functions join that list; (b) B.4 (c) instead: the timer thread over the standard library's
   `thread::sleep` in short slices, no foreign function, a deadline registered during a slice late
   by up to the slice and the thread awake once a slice while any sleep is pending. *Default and
   recommendation: (a)*: the thread wakes once a deadline, and an earlier deadline wakes it at once.

The choices left to the owner's taste stand as proposed: the slices' numbers, the manifest's file
name, the kit's command names and the sections' headings.

### H. What the round does not do

No stack band (ADR-025 H.5) and no study of its mechanism; no JIT, and these optimizations are
revisited when one arrives (D60); no Linux version (M10); no configuration change on any machine
(D55; the owner: "please ask before changing any configurations"); `x86-64-v3` in no archive and no
gate; D39's criteria unchanged; no thin LTO (ADR-021 E.4 c); the workers spread over the processor
groups and the default worker count from both groups (ADR-024's notes of N2.1) and macOS's timer
coalescing (P3.4's finding 1) stay outside the round. No host name, alias, account, share or
absolute path in anything committed.

## Consequences

- On Windows the heap reaches V4's speed with the commit it charges today — or, should only the
  fallback reach it, at 4 GiB a process in the release build alone; a 1 ms sleep should last about
  2 ms in place of 16, without waking idle workers; the process heap is a segment heap if it pays.
- On both shipped machines the interpreter may be compiled as one unit, at a longer release build,
  and sends may find their methods in a two-way cache whose collisions no longer follow the image's
  object placement.
- Every change of the round is measured over two code layouts, and from the next release on every
  baseline row carries its reshuffle beside it, the checks unchanged.
- `mt-platform` gains six foreign functions, and no other crate new `unsafe`; `mt-sched` depends on
  it for Windows alone.
- `tools/platform_study.py` projects its holds and judges levers; the kit's three findings close.
- With D (a), the owner's Windows machine is needed for its holds and for one more release gate.

## Alternatives

- *The zeroed semispaces for every Windows binary*: ADR-024 Context item 7's commit exhaustion in
  every `cargo test` with heaps on many threads.
- *Our own `timeBeginPeriod(1)`* (B.4 (a)): V3's 6 % at 63 workers.
- *A third-party or our own allocator* (B.3): a dependency or a project, before the manifest's
  effect is known.
- *Pinned placement as the measuring rule* (ADR-025's question 3, (b) and (c)): no pin held (P3.11).
- *Each lever measured at one layout* (A.3 (a)): a lever kept on its layout's luck.
- *`x86-64-v3` as the Windows archive's baseline*: excluded by D61.

## Amendments to earlier ADRs

Pointers, each written by the slice that builds it (E): ADR-024 (A.4, B.6, B.8, E.1, D52's list),
ADR-007 (the note on `mt-platform`), ADR-022 (B.1), ADR-021 (E.2, E.3, E.4 c), ADR-011 (the notes
"WS-K3") and, if B.5 takes the identity hash, ADR-001.

## Open questions (defaults apply until decided)

The five questions are G's, decided by D62 below; nothing else is left open.

## Owner decisions (D62, 2026-11-04)

The owner, on G's five questions: "as recommended, but then install a CLI switch for the Windows VM
for enabling D61's zeroed semispaces."

1. **The release**: (a), ManyTalk 0.2.1 at the round's end with every kept lever, the baseline on
   the candidate with its reshuffle beside every row (P4.5, C.2), D39's checks re-taken there and
   the two release gates (D).
2. **The machines**: (i) the owner's Windows machine for this round as asked — the N slices' tests
   and P4.1's smoke runs as data, about thirteen holds in the integrator's windows whose timings
   are measurements, the release gate and the archive at the tag; (ii) the owner's Linux machine
   not needed.
3. **The keep rules**: (i) A.2's thresholds and prices as stated; (ii) D39's checks with their
   reshuffle beside them reported, never checked.
4. **D61's fallback**: (b), no zeroed semispaces in the release build. The heap's new access path
   (B.1 (c), with (d) should (c) miss V4's numbers) ships for what it gains by A.1 against the
   base, and its remainder against `zeroed-semispaces` is recorded. In the fallback's place, the
   owner's addition below.
5. **The timer's foreign functions**: (a), B.4 (b)'s six `kernel32` functions join D52's list.

**The owner's addition: a run-time switch for the zeroed semispaces** (WS-N3.1; ADR-024 B.6 as
amended). A run-time option of `manytalk`, `--zeroed-semispaces` (the slice may name it otherwise,
with its reason), accepted where the runtime options are (`cli.rs`, beside `--workers`): on Windows
the heap's two semispaces are then zeroed allocations (`Words::Plain`, the arm the loader's
from-space takes) instead of reservations, committing both at once — V4's 4 GiB of commit per
process, which `--help` and getting-started state —; without it the reservation committed as the
allocator advances stays the default. On macOS a semispace is a zeroed allocation mapped lazily
already: the option is accepted and changes nothing, so a script runs on both. A run-time choice is
untouched by Cargo's feature unification (Found 3): the test binaries keep the reservation unless a
test asks for the switch. The measuring feature `zeroed-semispaces` stays the kit's V4 build (its
words without the enum); P4.3 measures the switch beside it on the heap's target rows, as data
(the switch pays B.1 (c)'s one match per operation). *Tests*: Windows-only — a heap made with the
switch carves from plain words and commits nothing ahead; the commit charge of `run --eval '3 + 4'`
with the switch near V4's 4 209 MB, without it near today's 118 MB (data).

## Implementation notes of slice N3.2 (ADR-026, 2026-11-04)

Slice WS-N3.2 (F.2) built B.4 (b), the owner's decision D62 (question 5, (a)), on its branch from
main f78360e5, in commits of their own: `mt-platform` (the wrapper, in a module of its own apart
from WS-N3.1's edits to `windows.rs`), `mt-sched` (the thread, the park's signal, the Windows
dependency), `manytalk` (the session's scheduler shared; a Windows test), the documents (ADR-024
B.8's note and D52's list, ADR-011's note on sleeps, ADR-007's note, these notes, the CHANGELOG).
Every change is an item or an arm under `cfg(windows)` but for a few that compile to the same code
off Windows: `Scheduler::shared` (there `Arc::new`, which the session now calls through it),
`fire_timers` (now `fire_timers_by` of the executor's wake, inlined), `pending_timers` (nothing
added to the heap's length) and the deadlock report's first test (its reads in their old order).
macOS compiles and runs what it did.

**What was built.**

- `mt_platform::HighResolutionTimer` (`crates/mt-platform/src/windows/timer.rs`). `new()` makes
  the timer — `CreateWaitableTimerExW`, unnamed, with `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` and
  the two rights its calls need, `TIMER_MODIFY_STATE | SYNCHRONIZE` — and an auto-reset event, not
  signalled (`CreateEventW`). `wait(due: Option<Duration>) -> io::Result<Woken>` arms the timer
  for `due` from now (`SetWaitableTimer`: relative, in its 100 ns unit rounded up and at least one,
  period 0, no completion routine) and waits for the first of the event and the timer
  (`WaitForMultipleObjects`, `INFINITE`), answering `Woken::Due` or `Woken::Signalled`; `None`
  waits for the event alone, one handle. `signal()` sets the event (`SetEvent`); the drop closes
  both handles (`CloseHandle`). Each call in one `unsafe` block with its `// SAFETY:` comment; the
  type `Send` and `Sync`.
- `mt-sched` (`scheduler.rs` and its module `scheduler/timer_thread.rs`). `Scheduler::shared(self)
  -> Arc<Scheduler>` is, on Windows, `Arc::new_cyclic`: the scheduler keeps a `Weak` of itself.
  `park` registers a `Sleep` deadline as before, reading under the heap's lock whether it comes
  before every pending one, and on the monotonic clock, once it is counted, tells the thread: the
  first deadline starts it, an earlier one signals it. The thread's loop: upgrade the `Weak` (gone:
  end), fire what is due (`fire_timers_by(WokenBy::TimerThread)`), read the time to the earliest
  deadline left (`until_next_timer`, `None` without one), let the reference go, `wait` for that
  time or for a signal alone — and again, until the stop flag. `WokenBy::TimerThread`'s moot wake
  leaves `wake_pending`, as a completion's does (WS-K5). `pending_timers` counts the timers the
  thread holds (`in_hand`, raised under the heap's lock with the pop, lowered after the wake), and
  on Windows the deadlock report reads the timers before the run queues. The scheduler's drop ends
  the thread: its last field's drop sets the stop flag, signals and joins.
- `manytalk`'s session shares its scheduler through `Scheduler::shared` (`session.rs`), so `run`,
  `serve`, `verify --fixpoint` and every session of the parallel executor get the thread at their
  first sleep; the virtual clock's sessions (`test` under the reference executor, `build`) start
  none.

**Answered** (B.4, "to be verified by the slice"): the flag's minimum build. Microsoft's page of
`CreateWaitableTimerExW` says of `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` (0x00000002): "This value
is supported in Windows 10, version 1803, and later" — build 17134, before every Windows 11 build
(22000 and later). On an older system the call fails, `new` answers the error and no thread
starts: the waits are as before. The owner's machine (build 26300) grants it.

**Decisions within B.4, and departures.**

1. *The thread reaches its scheduler through a weak reference, given at `Scheduler::shared`.* B.4
   starts the thread in `park`, which borrows the scheduler (`&self`), and a thread needs a
   reference it owns. A strong one would keep the scheduler alive as long as the thread runs, and
   the thread would end only at an explicit shutdown, which the reference executor's sessions do
   not have — they are dropped. So the thread holds a `Weak` and upgrades it for one round at a
   time, and the scheduler learns it when it is shared. Every session's scheduler goes through
   `shared`; one wrapped by `Arc::new` — the test harnesses of `mt-interp`, `mt-facilities`,
   `mt-tx` and `mt-conformance` — starts no thread and ends its sleeps as before.
2. *"The scheduler's shutdown signals it to end, and the executor joins it" is the scheduler's
   drop.* No shutdown is common to both executors; the scheduler's last reference going away is.
   When the last one was the thread's own — its round held it while the session let the others go
   —, the drop runs on the thread itself, which then does not join itself and ends at its next look.
3. *Found: the thread's handover was a blind spot of the deadlock report.* B.4 did not name it;
   ADR-011's rule for the pool's completions (WS-K4) applies. A timer the thread pops leaves the
   heap before its wake has queued the process; between the wake's transition and its push the
   reference executor, asking whether anything can run, sees the sleeper neither waiting nor queued
   nor behind a pending timer, skips its `Runnable` slot and reports a process parked beside it as a
   deadlock — `manytalk run` could exit 1 on a program whose main process waits for a sleeping
   future. So the timer counts as pending until the wake has queued its process, and the report
   reads the timers before the run queues (a handover seen by neither read is then impossible, as
   for the services). The test `a_timer_the_thread_hands_over_is_still_pending` holds the wake there
   and failed with the count removed (below).
4. *Six functions, no seventh.* When no deadline is pending the thread waits for the event alone,
   so no `CancelWaitableTimer` is needed; a due time armed earlier and passed meanwhile may end the
   next wait at once, which the thread meets by reading its heap again after every wake (Microsoft
   does not say whether re-arming a synchronization timer resets its signalled state; nothing
   depends on it).
5. *The deadline stays a whole millisecond* (`Deadline`, `deadline_in` rounding the current
   millisecond up): a loop of 1 ms sleeps sleeps 2 ms a turn on every platform, macOS's 200 sleeps
   taking 400 ms (ADR-024's notes of N2.1). The thread ends each sleep at its deadline; it makes
   no sleep shorter than the clock's unit allows.

**Tests.** Windows-only, compiled on the Mac by `scripts/check.sh`'s Windows clippy steps and run
on the owner's machine:

- the wrapper's (`mt-platform`): `a_due_time_ends_the_wait_on_time` — ten waits of 2 ms within
  100 ms, none shorter than 1.5 ms, a zero due time at once — and
  `a_signal_ends_a_wait_and_is_remembered_once` — a signal before the wait, two of them counting as
  one, a wait for a signal alone ended from another thread;
- the thread's (`mt-sched`'s `scheduler::tests::timer_thread`), where nothing fires timers but the
  thread: `the_timer_thread_ends_a_sleep_without_the_executor`;
  `an_earlier_deadline_registered_during_a_later_wait_ends_first` (a 10 ms sleep registered while
  the thread waits for a 2 s one ends first);
  `the_timer_thread_ends_and_is_joined_with_its_scheduler` (while it waits for a deadline 60 s off
  and while it waits for a signal alone; a scheduler wrapped by `Arc::new` and the virtual clock
  start none); `a_timer_the_thread_hands_over_is_still_pending` (its wake held between the
  transition and the push: no deadlock reported) and its stress form
  `timers_the_thread_fires_never_look_like_a_deadlock` (300 rounds and more for up to 2 s); and
  `the_timer_thread_wakes_an_idle_parallel_worker` (a worker's 20 s park ended at a 200 ms
  deadline);
- end to end (`crates/manytalk/tests/run.rs`):
  `a_one_millisecond_sleep_ends_within_three_milliseconds_on_windows`, 50 sleeps of 1 ms within
  150 ms under the reference executor and `--parallel`, the doit timing itself, a run over the
  bound tried twice more.

On the Mac the crates' tests pass as before (`mt-sched` 51, `mt-platform` none there).

**What ran on the owner's machine** (data, outside the holds; a clone of a bundle of the branch in
the slice's work directory, its base f78360e5 in a worktree beside it, Rust 1.99.1, every command
under a time limit; nothing of the slice left running):

- *The tests*: `mt-platform` 7 and `mt-sched` 57 passed, the 8 new among them and then five times
  more; at the branch's head every test of `manytalk` (115 passed, 1 ignored — its unit tests 46,
  `run` 16 with the end-to-end test, `serve` 19, `cli`, `compile`, `convert`, `export`,
  `fixpoint`, `level0`, `lookup`, `object_id`, `statement`, `test_cmd`) and, beyond the brief,
  `mt-interp`'s executor tests (37).
- *The tests fail without what they guard* — each guard removed in turn in the clone, restored
  after: without the thread's in-hand count the handover test read
  `deadlock: process 1 waiting on a future`; without the park's signal the earlier deadline waited
  2.0 s for the later one; without the join the thread outlived the drop (in the test's 1 ms case;
  in its 60 s case that run's thread had ended before the check, which races only towards
  passing). A first attempt also removed the drop's signal: the join then waited for ever, until
  the run's limit, for the thread waiting for a signal alone — what that signal is for.
- *The builds*: the base's `manytalk.exe` `f029c825…`, the lever's `ab887c50…`; both build the
  image `469685d6…bfe8`, byte for byte ADR-025's record of it.
- *N2.1's probe* (200 sleeps of 1 ms, `SystemClock sleepMillis: 1`, the doit timing itself), five
  rounds, base and lever alternating, the order reversed every other round, under the reference
  executor, one worker and the default 63: the base 3151, 3150 and 3148 ms (medians; 3124 to
  3162), the tick's 15.75 ms a sleep; the lever 399 ms under each (399 to 400), 1.995 ms a sleep —
  below A.2's 2.5 ms and V3's 2.465, macOS's 400 ms (ADR-024's notes of N2.1). The lever's time
  over the base's: 0.127. The machine read 0.4 to 4.8 % busy around the runs (median 1.4 %).
- *The suites at 15 and 63 workers* (A.2's price), three rounds alternating as above, every run
  1 817 tests, 1 726 passed and 91 skipped: at 15 workers the base 43.60 s (median; 43.05 to
  45.86), the lever 43.63 s (42.59 to 44.89), its time over the base's 1.001 (by round 1.001, 0.979
  and 0.989); at 63 workers the base 44.44 s (43.25 to 44.89), the lever 43.28 s (42.36 to 46.30),
  0.974 (0.964, 1.042 and 0.980). The machine read 0.5 to 13.3 % busy around the runs (median 1.9
  %), other work of the round's on it, and the base's runs spread 6.4 and 3.7 % (the range over the
  median): V3's 1.063 at 63 workers does not show, and nothing finer can be read here — the lever's
  price is WS-P4.3's to measure in its holds.
- *`platform_costs --only timer`* (five runs after a warm-up, the brackets off, once with each
  build's `manytalk`): its in-process waits are the standard library's and alike under both — a
  1 ms `thread::sleep` over by 0.52 and 0.53 ms (the medians), a 1 ms `park_timeout` or
  `Condvar::wait_timeout` by 14.97 to 14.99 ms, the tick: the idle workers' parks end as they did
  —; N2.1's probe through `manytalk run`, the base 3146 ms under the reference executor and 3155 on
  one worker (15.73 and 15.78 ms a sleep), the lever 399 and 399 (1.995 ms a sleep, 0.995 ms over
  its millisecond: the deadline's rounding, decision 5).

**Findings.**

1. *The handover's blind spot* (decision 3 above): a lever whose thread fires timers needs the
   rule WS-K4 gave the pool's completions; the test pins it.
2. *The corpus's one sleep outside the tests* — a detached tool session's poll (`ToolSession >>
   serveDetached`, `SystemClock sleepMillis:` the server's 20 ms poll slice) — lasts about 21 ms on
   Windows now, as on macOS, in place of up to a tick more; nothing else of the image sleeps unless
   a program asks.
3. *The other crates' harnesses keep the tick.* Their schedulers are wrapped by `Arc::new`, so
   their Windows runs of sleeps — `mt-interp`'s `a_sleep_on_the_monotonic_clock_lasts_its_duration`
   among them — end on the tick as before: only a session's scheduler, `Scheduler::shared`'s, has
   the thread.

**For WS-P4.3** (B.6, C.1): the lever is the branch `ws-n3.2` at its head, every commit after
f78360e5; its change is `cfg(windows)` alone but for `Scheduler::shared`, so it ships to the
owner's Windows machine alone (A.1). A.2's target rows are N2.1's probe under both executors and
`platform_costs --only timer` (its probe rows; its in-process waits are the standard library's,
which the lever leaves alone); its price, the suites at 15 and 63 workers.

**Drafts for WS-P4.4** (written only if the lever is kept):

- `docs/getting-started.md`, section 8's Windows sentence, in place of "On Windows a sleep ends on
  the system's timer tick, about 15.6 ms: …": "On Windows a sleep ends on a high-resolution timer
  of the scheduler's own: 200 sleeps of 1 ms take about 0.4 s there under either executor, as on
  macOS — each about 2 ms, its deadline rounded up to a whole millisecond. A sleep never ends early
  (ADR-024 B.8, ADR-026 B.4)."
- `docs/architecture.md`, the platform layer's paragraph: "behind five safe wrappers — …, a
  reservation of address space (`VirtualAlloc`, `VirtualFree`) and a high-resolution timer with
  its event (`CreateWaitableTimerExW` and five more functions of `kernel32`) —, so `mt-net`,
  `mt-heap`, `mt-sched` and the CLI hold no Windows `unsafe`", and among the arms: "the scheduler
  fires its sleeps' deadlines on the monotonic clock from a timer thread of its own, since Windows
  ends the standard library's timed waits on its 15.6 ms tick (ADR-026 B.4)".

**Rows for the integrator** (`docs/development.md`'s crate table): `mt-sched` — "on Windows the
timer thread of the monotonic clock's sleeps (`Scheduler::shared`, `scheduler/timer_thread.rs`;
ADR-026 B.4, slice WS-N3.2)"; `mt-platform` — "`HighResolutionTimer` (`CreateWaitableTimerExW`
with `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`, `CreateEventW`, `SetWaitableTimer`, `SetEvent`,
`WaitForMultipleObjects` and `CloseHandle`: the scheduler's timer thread; ADR-026 B.4, D62)", and
`mt-sched` among the crates that depend on it for Windows alone.
