# ADR-026: The platform levers — five changes into the builds, each kept over two code layouts

Status: Accepted (2026-11-06) as built, with the departures in its slices' notes (D67): of the five
levers two kept — the release build in one codegen unit, and on Windows a timer thread for the
runtime's sleeps —, the heap's access path (D65), the segment heap and the method cache not, and
D62's switch gone with the heap's path (D66); ManyTalk 0.2.1 released on 2026-11-06, verified by the
release gate over 1000 seeds on the release machine and, from a `git clone`, on the administrator's
Windows machine, and by ADR-024 D.4's run without the ARMv8.1 atomics ("Verification at the release"
at the end). Proposed on 2026-11-04, written in a design round between M8 and M9 by the
administrator's decisions D60 and D61, documents only; its five questions (G) decided by the
administrator the same day (D62): as recommended, with a run-time switch for the zeroed semispaces
on Windows in place of D61's fallback ("The administrator's decisions (D62, 2026-11-04)" at the
end); its budget after the kit's smoke runs by D63 and execution time over build time for the
release build by D64 (2026-11-05). It decides the round's levers and what each must show to ship,
each lever's design, the measuring rule (d) and the protocol, the release, the documents and the
slices. Date: 2026-11-04. Spec: §34.4 (each cost measured separately), §27 (the scheduler, its
timers, blocking services), §29 (one heap, its collector), §2.2 (identity hashes); ADR-025 (the
platform study, its amendment "placement" and the decisions at its close), ADR-024 A.4, B.6, B.8,
E.1, F and D52, ADR-021 E (the §34.4 baseline and E.4's rules), ADR-022 B.1, ADR-007, ADR-001;
roadmap decisions D39, D45, D52, D55, D57, D60 and D61.

## Context

**The administrator's words.** On 2026-11-04, after the placement follow-up's report (D60): "Thank
you. We can close ADR-025 then. What should we carry forward for the next round? I suggest: zeroing
out the pages on Windows and compiling the interpreter in one unit. We should leave the stack
alignment out for the moment and revert on these optimizations when the JIT compiler arrives. What
else do you suggest? You may also clean up all machines." The integrator put further candidates to
the administrator: the segment heap on Windows through the application manifest; a high-resolution
timer for the runtime's own timed waits on Windows, against `timeBeginPeriod`; a larger or two-way
method cache; the measuring kit's three findings fixed; `x86-64-v3`; question 3 by its rule, (d).
The same day (D61): "We should leave x86-64-v3 to specific builds and not release this as baseline.
I agree to all other suggestions you made." "Revert on" is recorded as "revisit": these
optimizations are looked at again when a JIT compiler arrives.

**What the record measured** (ADR-025; each figure a time ratio, the variant's over the default's,
on the rows named):

| lever | the record | its measured effect | its price or caveat |
|---|---|---|---|
| the heap's zeroed semispaces on Windows (V4) | ADR-025's Found 1; P3.3's finding 6; P3.9's finding 11; P3.11's Q2 | `interp` 0.51–0.91, over two layouts 0.50–0.92; the reference suite 0.822, over two layouts 0.83–0.84; the collector's pauses 0.43–0.50; the heap's warm writes 0.23 (29 against 126 µs a MiB); D59's rows 0.77–0.90 | 4 GiB of commit per process at once (`run --eval '3 + 4'` 4 209 MB against 118 MB), ADR-024 Context item 7 |
| one codegen unit (`cgu-1`) | P3.7's finding 8; P3.8's finding 4; P3.10's finding 3; D60 | `interp` but `garbage` 0.72–0.82 on the administrator's Linux machine, 0.92–0.98 on the release machine (its suite 0.96, `family_costs` 0.87–0.94, `__text` 11.4 % smaller), 0.96–1.02 on the administrator's Windows machine (`Plain` 0.93–0.95) | `garbage` 1.00–1.02 on the release machine; a longer build |
| the system allocator on Windows | P3.5's S4; P3.11's Q3 | a small allocation 4.32 times Linux's cost on one thread, 3.47 on 15: P3.5's largest unpriced candidate for the suites' remainder, which P3.11 re-read at boost as 0.93 (the reference executor), 1.17 (15 workers) and 1.10 (the default) | — |
| our own `timeBeginPeriod(1)` (V3) | P3.3's finding 5; P3.5's F.4 item 1; P3.9's finding 11 | a 1 ms `park_timeout` 1.034 ms against 15.960; N2.1's probe 2.465 ms a 1 ms sleep against 15.750 | the suite at 63 workers 1.063 (1.068 at `fn-64`): every idle worker's 2 ms park ends on time |
| the method cache | P3.7's finding 6; P3.9's finding 7; P3.10's finding 7 | the reference suite misses 3.35 to 3.69 million times, 95 % of them evictions; the `interp` loops miss under 110 times | unpriced; its index is the selector's address, so its collisions move with the image's object placement (M7.0's 5–6 % and P1.1's 9 % on `Plain`) |
| `x86-64-v3` (V5) | P3.5's F.4 item 3; P3.8's finding 5 | on the administrator's Linux machine the reference suite 0.885 (0.884–0.886 over two layouts), `interp` 0.866–0.984 | runs only where the processor has its instructions; D61: not the release's baseline |

**Question 3, decided (d).** A reshuffle of identical code (`-C metadata`) moves the `interp` rows
by 0.996–1.052 on the release machine, 0.921–1.026 on the administrator's Linux machine and
0.942–1.016 on the administrator's Windows machine, about as far as or farther than the sessions; no
pin held under it (P3.11's Q4 data). D61: every baseline row with a reshuffle's range beside it,
each change of the round measured over two code layouts.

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
8. *The machines.* The administrator restored the Linux machine's EPP on 2026-11-04 (10:29): it runs
   at its default again, governor `powersave` with EPP `balance_performance`, under ADR-025 H.2's
   ramp; `perf_event_paranoid` was last reported at 2. The access both x86 machines gave ADR-025's
   round was for that round; the Windows machine's background is as D57 left it (ProBalance off).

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
| the heap's access path (WS-N3.1) | both machines, its accessors being shared code: the administrator's Windows machine for its threshold, the release machine for A.1 (ii) | V4's rows that survived placement (P3.11's Q2): `interp` under both executors, the reference suite, `gc_costs --only heap` on 1 and 15 workers, `platform_costs --only commit`, D59's rows but the rollback of 10 001 undo entries (bimodal by process, P3.9's finding 8) | **V4's numbers**: on every target row the new path's time over `zeroed-semispaces`' at the same layout at most 1 + σ, at both layouts | the commit charge of `run --eval '3 + 4'` and of the suites (their peak committed memory) within 10 % of the base's |
| one codegen unit (P4) | both machines | `interp` under both executors, the reference suite | the `interp` rows' geometric mean at most 0.98 at both layouts (ADR-021 E.4 a's 2 % on dispatch-bound code); the crate-alone form chosen when it recovers at least 80 % of the whole build's gain (E.4 c; since D64 the whole build's form unless the crate alone gains as much at both layouts) | a clean `cargo build --release -p manytalk` under twice the base's time on each machine (E.4 c; since D64 recorded, not checked: execution time decides for the release build) |
| the segment heap (WS-N3.3) | the administrator's Windows machine | `platform_costs --only commit`'s small allocations on 1 and 15 threads, `--only process,spawn`, the suites at the reference executor, 15 and 63 workers | at least 10 % on the small allocations, or 2 % on a suite, at both layouts | the suites' peak committed memory within 10 % of the base's |
| the timer (WS-N3.2) | the administrator's Windows machine | N2.1's probe (200 sleeps of 1 ms) under both executors, `platform_costs --only timer` | the probe at most 2.5 ms a sleep under each executor (V3's 2.465) | the suites at 15 and 63 workers within 1 + σ: V3's 1.063 is the loss this lever must not have |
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
  pays — a plain load on x86-64. No `unsafe` and no record change. (As WS-N3.1 built it, that
  acquire load is the Windows arm's alone: off Windows the borrow is the zeroed box, and the
  release machine's loss under (c) lies elsewhere in the shared accessors; slice P4.4's notes,
  finding 1.)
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
threads, as the crate's own test commits today —; on the administrator's machine `mt-heap`'s tests,
the suites and `MANYTALK_GC_STRESS` per package (data). *macOS*: `Space::words()` is the box, and
the call sites borrow once where they indexed the field — the same operations; the release machine
runs the guard rows (A.2).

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
charge. Question 4 asks whether the administrator keeps the fallback at that price.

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
with P4.4's verdict; ADR-021 E.4 c's note; `docs/maintain/development.md`'s profile row.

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
wrapper's own (a due time, the signal) —, and on the administrator's machine N2.1's probe and the
suites (data). *macOS*: nothing changes.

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
   workers no longer marks it. Tested on recorded `/proc` fixtures; the administrator's Linux
   machine is not needed for it.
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
release machine, and on the administrator's Windows machine as data — are P4.1's.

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
  release machine", "…: the administrator's Windows machine" and "…: the verdicts" — headings that
  do not name the baseline, so `baseline_check.py` reads on —; the slices' notes are this record's.

**C.4 The budget per machine** (projected from ADR-025's records with B.6's model; `plan` fixes it
from P4.1's smoke runs):

| machine | holds | what |
|---|---:|---|
| the administrator's Windows machine | about 13, some 11 hours of the lock | the heap (six builds: the base, the new path and `zeroed-semispaces`, each at two layouts) 4; the timer and the segment heap 3 together; the cache 2; one codegen unit (six builds) 2; the combined candidate 2 — the base pair shared where holds meet. Beside them, as data: the N slices' tests and P4.1's smoke runs, about 4 hours; with a release, the gate (about 6 hours) and the archive at the tag |
| the release machine | about 5, and with a release about 4 more | one codegen unit 2; the cache 2; the heap's guard rows 1; with a release P4.5's baseline over two layouts (P2.3's two holds doubled), the gate (about 3.5 hours) and ADR-024 D.4's run without the ARMv8.1 atomics |
| the administrator's Linux machine | none | no lever ships to Linux (M10's), and the stack band and its `perf` counts are out |

The cache's counts (B.5) take no hold: they run under the lock without quiet waits, as E.4 (a)'s
counts did.

*Amended by the administrator's decision D63 (2026-11-05)*, after WS-P4.1's smoke runs put the sets
as built at 37 holds in 22.2 hours on the administrator's Windows machine and 12 in 7.8 hours on the
release machine: on the administrator's Windows machine each lever on its target rows alone and the
guard rows once, at three rounds, in the candidate's session (about 20 holds in 13 hours); on the
release machine the guard rows at three rounds and the interpreter's crate alone on its target rows
(about 8 holds in 5.5 hours) — "The administrator's decisions (D63, 2026-11-05)".

### D. The release

*Options*: (a) **ManyTalk 0.2.1** at the round's end, with every kept lever: the version 0.2.1
(`Cargo.toml`'s workspace version, the release gate's `release_version`, Found 7, the CHANGELOG's
cut); the §34.4 baseline on the candidate with its reshuffle beside every row (P4.5, C.2) — D39's
checks re-taken on the release machine, since one codegen unit and the cache move its rows, as
P1.4 and P2.3 re-took them —; ADR-024 D.4's run without the ARMv8.1 atomics on the candidate; the
release gate over 1000 seeds on the release machine and, from a `git clone`, on the administrator's
Windows machine (D52's "verified"); the administrator's acceptance of this record as built; the tag
`v0.2.1` and both archives, which replace 0.2.0's as the supported series' (D45; `SECURITY.md`'s
0.2.x unchanged). (b) **The levers wait on main** for the next release: each kept lever merges,
main's baseline reads "re-measure" until that release measures it, and 0.2.0 stays the archive users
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
- `docs/learn/getting-started.md`: the Windows sleep's sentence (about 2 ms in place of 15.6, if B.4 is
  kept), B.7's recipe, the fallback's commit charge if taken; `docs/maintain/development.md`: the kit's new
  commands and options, the profile's row, `pe_imports.py`'s manifest check;
  `docs/understand/architecture.md`: the platform layer's paragraph (the timer thread, the manifest);
  `CONTRIBUTING.md`: C.1's two layouts in "Measuring"; `README.md`'s status, `docs/maintain/roadmap.md` and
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
| WS-P4.1, the kit | M | B.6 1 to 5 (`tools/platform_study.py` and its tests, `benches/support/`, `mt-interp`'s `send/placement.rs`); B.6 6 (`tools/baseline_check.py` and its tests); B.2's lever branch; its notes; rows for `docs/maintain/development.md` and `CONTRIBUTING.md` to the integrator | the release machine (smoke runs, B.5's counts, C.1's seed); the administrator's Windows machine (smoke runs, C.1's seed; data) | this record merged, its defaults applying |
| WS-N3.1, the heap's access path | M | B.1's files; ADR-024 B.6's note; ADR-007's note | the Mac; the administrator's Windows machine for its tests (data) | this record merged |
| WS-N3.2, the timer | M | `mt-platform` (`HighResolutionTimer`), `mt-sched` (the thread, `park`'s signal, the Windows dependency); ADR-024 B.8's and ADR-011's notes; ADR-007's note | the Mac; the administrator's Windows machine for its tests (data) | this record merged; rebased on N3.1 where both touch `mt-platform` |
| WS-N3.3, the segment heap | S | the manifest; `.cargo/config.toml`; `tools/pe_imports.py` and its tests (a fixture with the resource); ADR-024 A.4's and E.1's notes | the Mac; the administrator's Windows machine for the link and the resource read back (data) | this record merged |
| WS-A13.1, the method cache | M | B.5's files; ADR-022 B.1's note; ADR-001's note if the identity hash is taken | the Mac | P4.1's counts |
| WS-P4.2, the release machine | M | its `RESULTS.md` section; its notes | the release machine, about 5 holds | P4.1 merged; A13.1's and N3.1's branches ready |
| WS-P4.3, the administrator's Windows machine | L | its `RESULTS.md` section; its notes | the administrator's Windows machine, about 13 holds | P4.1 merged; the lever branches ready |
| WS-P4.4, the verdicts | S | `RESULTS.md`'s verdicts; its notes; the kept profile line (`Cargo.toml`) with ADR-021 E.4 c's note; B.7's recipe and the kept levers' sentences (WS-H's files, commits of their own) | the Mac, documents only | P4.2, P4.3 |
| WS-P4.5, the baseline on the candidate (with D (a)) | M | `RESULTS.md`'s "ManyTalk 0.2.1: the §34.4 baseline (release candidate …)" with C.2's columns; its notes | the release machine, about 4 holds | the kept levers merged, the candidate cut |

**F.3 The order.** P4.1, N3.1, N3.2 and N3.3 start together once the administrator has decided G's
questions; A13.1 follows P4.1's counts. The levers are measured from their branches, each
rebased on the round's base, so that a lever not kept never lands on main; P4.2 and P4.3 run side
by side, each machine's holds one at a time in the integrator's windows. P4.4 states the verdicts;
the integrator merges the kept levers, each with its documents; with D (a), the candidate, P4.5,
D.4's run and the two release gates follow, then the administrator's acceptance and the tag. A
finding that needs code goes to the integrator, as in ADR-025.

### G. The administrator's questions (defaults apply until decided)

1. **The release** (D). (a) ManyTalk 0.2.1 at the round's end with every kept lever, the baseline on
   the candidate with its reshuffle beside every row and the two release gates; (b) the levers wait
   on main for the next release. *Default and recommendation: (a).*
2. **The machines** (C.4). (i) The administrator's Windows machine for this round: the N slices'
   tests and P4.1's smoke runs (data), about thirteen holds of at most 60 minutes in the
   integrator's windows, one at a time, timings inside them measurements as in ADR-025's round, the
   background as D57 left it (ProBalance off), and with D (a) the release gate (about 6 hours) and
   the archive at the tag. (ii) The administrator's Linux machine: not needed — no lever ships to
   Linux and nothing of the round needs `perf`; should the administrator want the Linux target's
   numbers of one codegen unit for the record (its 0.72–0.82 there), one session under ADR-025 H.2's
   warm rule at the default EPP, or at EPP `performance` if the administrator sets it for the hold
   and restores it. *Default and recommendation*: (i) as asked; (ii) none.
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
   for a commit charge that a smaller machine than the administrator's feels with every process, and
   for tests that no longer run the heap that ships.
5. **The timer's foreign functions** (B.4; the integrator's addition at the review). D52 decided
   the platform crate's foreign calls as a list, which WS-N2.1 kept to when it declined
   `CancelIoEx` and `SetThreadGroupAffinity` (ADR-024's notes of N2.1). (a) B.4 (b)'s six `kernel32`
   functions join that list; (b) B.4 (c) instead: the timer thread over the standard library's
   `thread::sleep` in short slices, no foreign function, a deadline registered during a slice late
   by up to the slice and the thread awake once a slice while any sleep is pending. *Default and
   recommendation: (a)*: the thread wakes once a deadline, and an earlier deadline wakes it at once.

The choices left to the administrator's taste stand as proposed: the slices' numbers, the manifest's
file name, the kit's command names and the sections' headings.

### H. What the round does not do

No stack band (ADR-025 H.5) and no study of its mechanism; no JIT, and these optimizations are
revisited when one arrives (D60); no Linux version (M10); no configuration change on any machine
(D55; the administrator: "please ask before changing any configurations"); `x86-64-v3` in no archive
and no gate; D39's criteria unchanged; no thin LTO (ADR-021 E.4 c); the workers spread over the
processor groups and the default worker count from both groups (ADR-024's notes of N2.1) and macOS's
timer coalescing (P3.4's finding 1) stay outside the round. No host name, alias, account, share or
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
- With D (a), the administrator's Windows machine is needed for its holds and for one more release
  gate.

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

## The administrator's decisions (D62, 2026-11-04)

The administrator, on G's five questions: "as recommended, but then install a CLI switch for the
Windows VM for enabling D61's zeroed semispaces."

1. **The release**: (a), ManyTalk 0.2.1 at the round's end with every kept lever, the baseline on
   the candidate with its reshuffle beside every row (P4.5, C.2), D39's checks re-taken there and
   the two release gates (D).
2. **The machines**: (i) the administrator's Windows machine for this round as asked — the N slices'
   tests and P4.1's smoke runs as data, about thirteen holds in the integrator's windows whose
   timings are measurements, the release gate and the archive at the tag; (ii) the administrator's
   Linux machine not needed.
3. **The keep rules**: (i) A.2's thresholds and prices as stated; (ii) D39's checks with their
   reshuffle beside them reported, never checked.
4. **D61's fallback**: (b), no zeroed semispaces in the release build. The heap's new access path
   (B.1 (c), with (d) should (c) miss V4's numbers) ships for what it gains by A.1 against the
   base, and its remainder against `zeroed-semispaces` is recorded. In the fallback's place, the
   administrator's addition below.
5. **The timer's foreign functions**: (a), B.4 (b)'s six `kernel32` functions join D52's list.

**The administrator's addition: a run-time switch for the zeroed semispaces** (WS-N3.1; ADR-024 B.6
as amended). A run-time option of `manytalk`, `--zeroed-semispaces` (the slice may name it
otherwise, with its reason), accepted where the runtime options are (`cli.rs`, beside `--workers`):
on Windows the heap's two semispaces are then zeroed allocations (`Words::Plain`, the arm the
loader's from-space takes) instead of reservations, committing both at once — V4's 4 GiB of commit
per process, which `--help` and getting-started state —; without it the reservation committed as the
allocator advances stays the default. On macOS a semispace is a zeroed allocation mapped lazily
already: the option is accepted and changes nothing, so a script runs on both. A run-time choice is
untouched by Cargo's feature unification (Found 3): the test binaries keep the reservation unless a
test asks for the switch. The measuring feature `zeroed-semispaces` stays the kit's V4 build (its
words without the enum); P4.3 measures the switch beside it on the heap's target rows, as data
(the switch pays B.1 (c)'s one match per operation). *Tests*: Windows-only — a heap made with the
switch carves from plain words and commits nothing ahead; the commit charge of `run --eval '3 + 4'`
with the switch near V4's 4 209 MB, without it near today's 118 MB (data).

## The administrator's decisions (D63, 2026-11-05)

The budget (C.4) after slice WS-P4.1's smoke runs, which put the lever sets as built at 37 holds in
22.2 hours on the administrator's Windows machine — C.4's about 13 in some 11 hours, approved by
D62's question 2 — and at 12 holds in 7.8 hours on the release machine (C.4's about 5), the guard
rows about two thirds of every set (the notes of slice P4.1, "The budget against C.4's"). The
administrator chose the integrator's recommendation, "Lean guards":

1. *The administrator's Windows machine*: each lever's set runs its target rows (A.2) and its price
   alone, at five rounds (C.3's three-round rows at three), and the guard rows (A.1) run once, at
   three rounds, in the combined candidate's session (C.3) beside every target row and price — about
   20 holds in 13 hours. A.1 (ii) there reads a lever's target rows in its own session and the guard
   rows in the candidate's; a guard row above 1 + σ in the candidate's session names no lever, so
   the kept levers are measured apart on that row before the candidate is kept.
2. *The release machine*: every lever's set keeps the guard rows, at three rounds, its target rows
   at five; the interpreter's crate alone runs its target rows, A.1 (ii) reading the whole build's
   guard rows for the rest, whose change contains the crate's — about 8 holds in 5.5 hours. The
   candidate's session there stays P4.5's baseline (C.3).
3. Three rounds in place of five narrow σ by about a third — the run-to-run range sees less of the
   spread, not less spread —, so the guard rows are read the stricter for it; the target rows, which
   decide A.2's thresholds, keep five rounds.

## The administrator's decisions (D64, 2026-11-05)

The integrator's preliminary readings put the codegen unit's whole build at 2.1 times the base's
clean build on both machines, against A.2's price of twice. The administrator, on them: "Please note
(on the intermediate sideline) that execution time alsways outrules build time. However, we may
apply this only on finaly checks and release builds. Intermediate tests should actually have the
inverse approach, at least if they are unlikely affected by the build mode." As the integrator
applies it:

1. *The release build and the final checks*: the release gates, D39's checks, the baseline and the
   measuring kit's builds, all of the release profile. Execution time decides. The codegen unit's
   price (A.2: a clean build under twice the base's time on each machine) is recorded, not
   checked. ADR-021 E.4 (c) chose the crate alone when it recovered at least 80 % of the whole
   build's gain, a trade of gain for build time; that rule no longer chooses. The whole build's
   form is kept on (i) and (ii), and the crate alone takes its place only where it gains as much
   at both layouts.
2. *Intermediate tests* build for build time where the build mode is unlikely to change what they
   show. `scripts/check.sh` builds debug already. Should a codegen form be kept, the optimised
   commands of development take a profile that inherits the release profile with Cargo's default
   codegen units, written beside it at the lever's merge. Those commands are the Pharo sources'
   tests, the model checks and the stress tests of `docs/maintain/development.md`. The benches and the
   measuring binaries keep the release profile, since what they show is execution time.
3. Thin LTO was kept out of 0.1's profile by E.4 (c)'s rule: `#[inline]` adopted at 80 % of thin
   LTO's gain, thin LTO only under twice the build time. The same reading now applies to it for
   the release build. It is a question for a later round; this round does not measure it.

## The administrator's decisions (D65, 2026-11-05)

After the release machine's holds, B.1 (d)'s rule (ii) read false there in H12's five rounds, the
pre-registered reading (the integrator's ruling of 13:58): the reference suite at 1.015 / 1.000
(σ 0.013) and `tx_costs`' empty transaction inside at 1.060 / 1.028 (σ 0.037) lay above 1 + σ.
B.1 (c)'s rule (ii) was false there on 63 rows. The integrator asked the administrator whether to
(1) apply A.1, so that neither path is kept, (2) build the path for Windows alone, leaving the
release machine's heap code unchanged, or (3) waive (ii) for the release machine's rows. The
administrator: "I still confirm option 1 of P4.4". So:

1. Neither path ships in 0.2.1. The heap's access on Windows stays as WS-N1.3 built it. D62's
   run-time switch, built on the same branch, went with the path (D66; this item said at first
   that the switch remained the way to the zeroed semispaces there, at their commit charge).
2. B.1 (d)'s gains against the base on Windows (the `interp` loops at 0.80 to 0.95 of its time,
   the reference suite at 0.91 and 0.90) and its remainder against `zeroed-semispaces` are data
   in WS-P4.4's verdicts. A Windows-only form is a later round's question.

## The administrator's decisions (D66, 2026-11-06)

D62's run-time switch, `--zeroed-semispaces`, was built by slice WS-N3.1 on its branch together
with B.1 (c)'s path, and measured only on the path's builds (`heap+switch`, data). Asking D65's
question, the integrator wrote that under option 1 the switch would remain Windows' way to the
zeroed semispaces. It went with the path's branch instead: neither the release candidate
(997a25b1) nor the release commit (eccfd2cb) holds it, and D65's record, the roadmap and the
CHANGELOG repeated the error. The integrator put the correction to the administrator on 2026-11-06,
after the release machine's gate had passed and while the Windows gate ran, with two options:
release 0.2.1 as its two gates test it; or port the switch alone onto WS-N1.3's path, test it on the
administrator's Windows machine, re-take the baseline (any change to the code voids it,
`tools/baseline_check.py`) and run both gates again, about a day, the switch unmeasured on that
path. The administrator chose the first, "Release without it":

1. 0.2.1 ships without the switch. On Windows the heap's semispaces stay WS-N1.3's reservations,
   committed as the allocator advances; the zeroed semispaces stay the measuring build
   `zeroed-semispaces` (ADR-025 V4), never shipped.
2. The switch goes to the later round with the Windows-only form of the heap's path (D65, item 2).
   WS-N3.1's branches hold both.
3. D65's item 1, the roadmap's row of D65 and the CHANGELOG's line are corrected.

## Implementation notes of slice N3.2 (ADR-026, 2026-11-04)

Slice WS-N3.2 (F.2) built B.4 (b), the administrator's decision D62 (question 5, (a)), on its branch
from main f78360e5, in commits of their own: `mt-platform` (the wrapper, in a module of its own
apart from WS-N3.1's edits to `windows.rs`), `mt-sched` (the thread, the park's signal, the Windows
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
starts: the waits are as before. The administrator's machine (build 26300) grants it.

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
on the administrator's machine:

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

**What ran on the administrator's machine** (data, outside the holds; a clone of a bundle of the
branch in the slice's work directory, its base f78360e5 in a worktree beside it, Rust 1.99.1, every
command under a time limit; nothing of the slice left running):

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
administrator's Windows machine alone (A.1). A.2's target rows are N2.1's probe under both executors
and `platform_costs --only timer` (its probe rows; its in-process waits are the standard library's,
which the lever leaves alone); its price, the suites at 15 and 63 workers.

**Drafts for WS-P4.4** (written only if the lever is kept):

- `docs/learn/getting-started.md`, section 8's Windows sentence, in place of "On Windows a sleep ends on
  the system's timer tick, about 15.6 ms: …": "On Windows a sleep ends on a high-resolution timer
  of the scheduler's own: 200 sleeps of 1 ms take about 0.4 s there under either executor, as on
  macOS — each about 2 ms, its deadline rounded up to a whole millisecond. A sleep never ends early
  (ADR-024 B.8, ADR-026 B.4)."
- `docs/understand/architecture.md`, the platform layer's paragraph: "behind five safe wrappers — …, a
  reservation of address space (`VirtualAlloc`, `VirtualFree`) and a high-resolution timer with
  its event (`CreateWaitableTimerExW` and five more functions of `kernel32`) —, so `mt-net`,
  `mt-heap`, `mt-sched` and the CLI hold no Windows `unsafe`", and among the arms: "the scheduler
  fires its sleeps' deadlines on the monotonic clock from a timer thread of its own, since Windows
  ends the standard library's timed waits on its 15.6 ms tick (ADR-026 B.4)".

**Rows for the integrator** (`docs/maintain/development.md`'s crate table): `mt-sched` — "on Windows the
timer thread of the monotonic clock's sleeps (`Scheduler::shared`, `scheduler/timer_thread.rs`;
ADR-026 B.4, slice WS-N3.2)"; `mt-platform` — "`HighResolutionTimer` (`CreateWaitableTimerExW`
with `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`, `CreateEventW`, `SetWaitableTimer`, `SetEvent`,
`WaitForMultipleObjects` and `CloseHandle`: the scheduler's timer thread; ADR-026 B.4, D62)", and
`mt-sched` among the crates that depend on it for Windows alone.

### WS-K49's note (2026-11-27)

WS-W2's Windows release gate of 2026-11-27 failed once, in
`the_timer_thread_ends_and_is_joined_with_its_scheduler`'s 60 000 ms case ("the drop ended the
thread, joined it and closed its timer"). A race of the test's, not of the product's: the park's
registration signals the event once the thread has started, so the thread's first wait always
ends at once; the test, seeing that wait counted, dropped its `Arc` while the thread's second
round could hold the scheduler upgraded, and the last reference was then the thread's — decision
2's drop on the thread, unjoined, the timer closed a moment after the test's check. The tests'
line above, "races only towards passing", had it the wrong way round.

- *The product is unchanged.* A drop on the thread sets the stop flag and signals, the thread
  ends at its next look and its timer closes with it; the new
  `a_scheduler_dropped_on_its_timer_thread_ends_it_and_closes_the_timer` pins it, the thread's
  round held inside its wake (the scheduler's strong count 2) while the test's reference goes.
- *The join test* takes the scheduler from its `Arc` once it holds the last reference
  (`Arc::try_unwrap`, at most 10 s), so that its drop runs on the test's thread and must have
  joined; its 1 ms case takes either answer of the park — a park held up past the deadline meets
  the thread's wake and answers `WokenMeanwhile`, the process queued at once.
- *Two more tests waited too little*: `the_timer_thread_ends_a_sleep_without_the_executor` read
  the pending count at once after the push, while the timer counts until the thread has gone on
  from the wake (decision 3); it waits for 0.
  `an_earlier_deadline_registered_during_a_later_wait_ends_first` took the first counted wait for
  the late deadline's; it waits for the second, then for the third, the signal's re-arming.

On the administrator's Windows machine (data; debug test binaries, one process a run): unpinned,
the base (main e6e625be) passed the join test 3 000 times of 3 000. Pinned to two logical
processors, eight processes at a time — so that their threads preempt each other, as under the
gate's load — it failed 8 of 2 800 runs (six the gate's message, two the park's
`WokenMeanwhile`), and the module's six tests 22 of 48 runs (21 the pending count, one the
re-arming). With the change the join test passed 2 800 of 2 800 pinned and the new test 2 000 of
2 000, both 3 000 of 3 000 unpinned, and the module's seven tests 96 runs of 96 pinned; the
crate's 60 tests passed unpinned. Nothing of the slice was left on the machine.

## Implementation notes of slice P4.1 (ADR-026, 2026-11-04)

Slice WS-P4.1 built the round's measuring kit, F.2's row, on main f78360e5 (D62), measuring only:
ADR-025's kit with its three open findings fixed (B.6 items 1 to 3), the lever sets and their
verdicts (item 4), the cache's candidates counted (item 5, B.5's counts), the reshuffle beside the
checks (item 6), B.2's lever branches and C.1's seed on both machines. Each part is a commit of its
own: `mt-interp`'s simulations (b83c3e3f), `manytalk`'s report of them (258907e5), the driver's
cache-counts set and per-tree check (b6bb9fc0), `tools/baseline_check.py` (df72df6f, WS-D's file),
the benches' support (7152d963, 15d403ed, 1d59978a), the driver (21902b7c onwards, with `plan`,
`keep` and `seed`, and its corrections from the smoke runs' records), the tools' tests on Windows
(d0e2e7a1, 09e76fd9), ADR-021's notes (8faa835f) and these documents; the lever branches
`lever-cgu-all` (9deb40ce) and `lever-cgu-interp` (7fc0a6a6), one commit each from f78360e5. Nothing
ships: the default `manytalk` built from the slice's tree is main's byte for byte on the release
machine (`0f84688a48795cbf…`) and its code sections main's on the administrator's Windows machine
(`6cdc7921…8a98`), the image built from it is main's (`469685d6…bfe8`) and the reference suite
counts main's 1 817 tests, 1 726 passed and 91 skipped. Every timing below is data, never a
measurement: the slice's runs were smoke runs and counts, without holds.

**What landed, by part.**
- *B.6 item 1, the runs' clock over a doit's busy threads* (`benches/support/clock.rs`, the sampler
  in `support/image.rs`): every 100 ms the sampler reads every thread of the doit's process
  (`/proc/PID/task/*/stat`, its processor and its times; under `perf stat` the doit is perf's child)
  and each busy one's CPU clock; a thread counts in a sample when its processor time grew since the
  sample before — one first seen counts from its start —, and the run's clock is the median over
  those readings. A run of one thread is judged as before; worker 0 parked beside fourteen busy
  workers no longer marks a run. The `- doit:` line gains `threads=K`, the most busy threads in a
  sample. Tested on fixtures of the sampler's files (`tests/bench_clock.rs`, which includes the file
  by its path: the benches are `harness = false`): a 15-worker doit whose main thread parks at 1 221
  MHz (P3.8's h8) read at 5 410 MHz where the main thread alone read 1 221, a single-threaded doit
  read as before, threads ending and starting between samples, a name with parentheses.
- *B.6 item 2, the floor after the images* (`tools/platform_study.py`): an image is written only
  when its binary or its corpus changed (`IMAGE.stamp` beside it: both SHA-256s); a build is a cargo
  invocation that compiled anything (an artifact its JSON messages report not `fresh`); after any
  build or image write a hold waits for three quiet readings in a row, up to `--quiet-wait`, before
  the floor's ten; a part whose floor is refused retries once inside its hold — its binaries found
  again with `--no-build`, nothing rebuilt, no image rewritten, settled again — and stops only when
  the second floor is refused too. The hold's record names the settle's readings, both floors, the
  retry and the part's timings (preparation, settle, floor).
- *B.6 item 3, the holds' model*: `platform_study.py plan SET --from DIR [--repeats-from DIR]
  [--runs N] [--split-at 48] [--extra NAME=COMMIT]` projects every hold of a set from an earlier
  run's records (a smoke run, `--runs 1`): each command under each configuration its run's
  execution, the driver's readings before and after it as recorded (`reading_s`), the settling and
  the repeats that machine's earlier holds took per bench (`--repeats-from`: the share of bracketed
  runs repeated, from the benches' bracket summaries, and of suite runs the driver repeated), a
  repeated run costing its execution — half of what its invocation spent beside its readings, one
  warm-up a timed run — and a reading; times its rounds (the set's, each row's cap); each part's
  floor, builds' check, settle and probe as the records measured them; and it packs a set's commands
  into holds of at most 48 projected minutes, four fifths of the limit — first fit, the longest
  first, each hold's commands in the set's order, its `--only` group printed. A command without
  records of its own set takes those of the run it was split from (its id less a suffix), else the
  same command's runs in other sets (how the Windows machine's `lever-candidate` is projected,
  below).
- *B.6 item 4, the lever sets*: builds from named commits (`--build ROLE=COMMIT`, a branch, tag or
  hash; a `git archive` of each in a tree named by what it builds — `k` and eleven hexadecimal
  digits of the commit's, the features', the flags' and Cargo's variables' SHA-256, one length for
  all —, so that a base pair is one tree a layout whatever set builds it), at L0 or L1 (C.1: `-C
  metadata=placement-N`, `--seed N`), the one-unit builds' check (B.2: a one-unit build's L1 is its
  `fn-32` where the seed leaves `step::<Plain>` at its L0's page offset), and five sets:
  `lever-cgu`, `lever-heap`, `lever-timer-segment`, `lever-cache` and `lever-candidate` (below);
  `--extra NAME=COMMIT` adds an optional candidate's pair to a lever set (the integrator's request
  for WS-A13.1's contingency `ws-a13.1-addr`); `platform_study.py keep --records DIR` computes A.1's
  ρ₀, ρ₁ and σ for every row and prints each lever's verdict per rule; `platform_study.py seed
  --build base=COMMIT --builds DIR` finds C.1's N. On Windows every build's `RUSTFLAGS` begin with
  its own commit's `.cargo/config.toml` table, the linker's map gives the hot offsets (the lever
  sets set `--map`), and every `manytalk.exe` is checked by its own commit's `tools/pe_imports.py
  --check` (the integrator's request for WS-N3.3's manifest check, below).
- *B.6 item 5, the cache's candidates* (`mt-interp`'s `send/placement.rs`, a commit of its own;
  `manytalk`'s `placement.rs`): under the run option `MT_CACHE_SIMS=on` every lookup of the
  measuring build's counting cache is also fed to twenty tag-only simulations — B.5's six
  geometries, each with two ways or more under the least recently used and the least recently filled
  way, each under the address index and the identity index —, which fill when the real cache fills,
  clear with it at every collection, stamp the epoch and count their hits, misses (fills) and
  evictions; the image's heap is attached as the measuring build opens it, for the selectors'
  identity hashes; the report gains per worker `w0.sims=NAME:HITS/MISSES/EVICTIONS,…` and
  `w0.unhashed`. `addr-1024x1` counts what the cache counts, hit for hit (a test, and every run of
  the counts). The default build compiles none of it.
- *B.6 item 6* (`tools/baseline_check.py`, WS-D's file, a commit of its own): a checks table's
  column whose header begins with `reshuffle` is reported beside each check, its first `N.NN×`, and
  never checked (D62, question 3), as `warm` is; the `measured` cell may hold `L0 (L1)`, its first
  number binding.
- *The benches' support* gains `--doit-flags "A B"` — runtime options appended to every doit's
  `manytalk run` (`run` reads them in any position), how a lever set's configuration runs a build
  under D62's switch — and `--settle-limit S`, a cap on every settling wait (0, one reading, in the
  driver's smoke runs). Without them every doit and wait is as before.
- *B.2's lever branches*: `lever-cgu-all` (`[profile.release] codegen-units = 1`) and
  `lever-cgu-interp` (`[profile.release.package.mt-interp] codegen-units = 1`), one commit each.

**The lever sets** (A.1, A.2, C.3), each a configuration a build, the builds alternating run by run
between invocations, the order reversed every other round, five rounds — three for the scaling rows
(`family_costs --only scaling`), the collector's heap rows, the clean build and the longest benches
(the heap's D59 `sched_costs` rows, the timer's section, the idle rows; departure 13) —, A.1's guard
rows in every set, a command an executor or a worker count so that `plan` can part them
(`G.interp-reference` and `G.interp-1`: `platform_costs --only interp --executors reference` and
`1`; `G.suite-reference` and `G.suite-N-default`, the suite at the reference executor and at the
machine's default worker count; `G.tx_costs`: `tx_costs --only plain,rollback`; `G.family_costs-1`
and `-15`: `family_costs --only scaling --workers 1` and `15`):

| set | builds (each at L0 and L1) | target rows and prices beside the guard rows | machines |
|---|---|---|---|
| `lever-cgu` | the base, `cgu-all`, `cgu-interp` (B.2's check on both) | `interp` and the reference suite (the guard's); the price, a clean `cargo build --release -p manytalk` in a fresh target directory, at L0, three rounds (`cgu.build`) | both |
| `lever-heap` | the base, `heap`; on Windows also `zeroed` (the base with the feature `zeroed-semispaces`, V4's numbers) and `heap+switch` (the heap's builds run with `--zeroed-semispaces`, D62's addition, data) | on Windows `gc_costs --only heap --workers 1,15`, `platform_costs --only commit` (in-process: not under the switch), D59's rows but the rollback of 10 001 entries (`sched_costs --only futures-demo,futures-loops,publication --workers 1`, `tx_costs`' guard rows, `family_costs --only layers`) and the commit charge, `manytalk run --eval '3 + 4'`'s peak commit (`heap.charge`); on the Mac the guard rows alone (A.1 (ii)) | both |
| `lever-timer-segment` | the base, `timer`, `segment` (the base pair shared, C.4) | `platform_costs --only timer` (N2.1's probe under both executors), `--only commit,process,spawn` (the small allocations on 1 and 15 threads), the suites at the reference executor, 15 and 63 workers; the suites' peak commit (the segment heap's price) | Windows |
| `lever-cache` | the base, `cache` (and `--extra` pairs) | the suites at the reference executor, 15 workers and the default; `interp`'s `send` (the guard's); the price `level0_costs --only idle`, one command an environment size (`--pads 0`, `1280`, `2560`); the counts are `cache-counts`' (`--build counted=COMMIT`) | both |
| `lever-candidate` | the base, `candidate` | every target row of this machine once and each price, the guard rows | both |

Every run's record names its build (role, layout, commit, flags), its readings' times and, on
Windows, its peak commit (`tools/proctree.py`'s job), which `keep` reads as A.2's prices.

**`keep`'s rows and rules.** A row is a suite's, a probe's or a clean build's wall time (and its
peak commit where read), or a bench's table row's own times — named by its section, its cells before
the first time column (a binary's path left out) and the column; derived columns (speed-ups,
`added`, `over`, differences) and the per-run and bracket listings left out. Per row and lever: ρ₀
and ρ₁ the lever's median over the base's at L0 and L1; σ the largest of the base's layout move, the
lever's and the four configurations' run-to-run ranges over their medians; a geometric mean
(`interp`'s 16 rows for `cgu`) a row of its own, its values the rounds' means. The rules by lever
family (`cgu-all` and `cgu-interp` are `cgu`'s, an extra `cache-addr` `cache`'s): (i) A.2's
threshold at both layouts, its gains below 1 − σ (the heap: every row over `zeroed`'s at most 1 +
σ); (ii) no ρ above 1 + σ on any row of the set; (iii) the price — a clean build under twice the
base's, a peak commit within 10 %; the cache's 64 KiB is its geometry's, stated by A13.1 —, and
beside `cgu`'s the crate-alone form's share of the whole build's gain at each layout, chosen at 80 %
(E.4 c). The verdict across machines — (i) on one machine a lever ships to, (ii) on every one — is
the analysis slice's to state from both machines' runs.

**B.5's counts** (the release machine, 2026-11-04 12:54 to 13:02; `run cache-counts --no-hold` under
the Mac's measuring lock, taken by the slice's own wrapper, no quiet waits — C.4; the measuring
build of ws-p4.1 at 258907e5, image `469685d6…bfe8`; three runs each of the reference suite and of
the eight `interp` rows under both executors; every run's `addr-1024x1` equal to the cache's own
counts, no lookup unhashed). The reference suite's misses (fills) and evictions, three runs:

| candidate | entries' bytes a worker | misses | evictions |
|---|---:|---|---|
| address, 1 024 × 1 (today) | 32 KiB | 3 475 965 / 3 421 149 / 3 434 469 | 3 303 127 / 3 248 354 / 3 261 942 |
| address, 512 × 2, LRU / LRF | 32 KiB | 1.13 M / 1.21 M | 0.95 M / 1.02 M |
| address, 1 024 × 2, LRU | 64 KiB | 687 437 / 687 437 / 686 570 | 447 336 / 447 232 / 446 657 |
| address, 1 024 × 2, LRF | 64 KiB | 713 578 / 713 497 / 711 867 | 473 477 / 473 292 / 471 954 |
| address, 2 048 × 1 | 64 KiB | 1 750 690 / 1 758 154 / 1 741 296 | 1 531 987 / 1 537 411 / 1 520 719 |
| identity, 1 024 × 1 | 32 KiB | 2 885 514 / 2 888 187 / 2 876 323 | 2 713 220 / 2 715 910 / 2 704 476 |
| identity, 512 × 2, LRU / LRF | 32 KiB | 1.23 M / 1.30 M | 1.04 M / 1.11 M |
| **identity, 1 024 × 2, LRU** | 64 KiB | **701 815 / 701 781 / 701 479** | 461 336 / 461 324 / 461 528 |
| identity, 1 024 × 2, LRF | 64 KiB | 725 504 / 725 467 / 725 117 | 485 025 / 485 010 / 485 166 |
| identity, 2 048 × 1 | 64 KiB | 1 628 044 / 1 629 681 / 1 622 825 | 1 406 746 / 1 408 405 / 1 402 010 |
| beyond 64 KiB: address 2 048 × 2 / 1 024 × 4, LRU | 128 KiB | 0.48 M / 0.41 M | 0.19 M / 0.10 M |
| beyond 64 KiB: identity 2 048 × 2 / 1 024 × 4, LRU | 128 KiB | 0.51 M / 0.40 M | 0.22 M / 0.10 M |

The `interp` rows miss 63 (`loop`), 64 (`send`), 63 (`SmallInteger`), 75 (`Float`), 70 (`object`),
106 (`Array`), 203 (`garbage`) and 60 times (`Plain`) under every candidate, in every run and under
both executors — but under the identity index at one way (1 024 × 1 and 2 048 × 1), where two of the
`Plain` loop's keys share a set: 2 000 039 misses, two an iteration. **B.5's rule**, run by run, the
same answer in each: the fewest misses within 64 KiB are address 1 024 × 2's under LRU (686 570 to
687 437); within 10 % of them lie the four 1 024 × 2 candidates alone, so the geometry is **1 024
sets × 2 ways**, 64 KiB; there the identity index misses 1.021 to 1.022 times the address index's,
within 10 %, so **the identity index**; and the least recently filled way misses 1.034 times the
least recently used's under it (1.037 to 1.038 under the address index), more than 2 %, so **LRU**.
The suite's misses fall 4.9-fold (3.42 to 3.48 million against 0.70) and its evictions from 3.25 to
3.30 million to 0.46. Sent to the integrator at about 13:10; WS-A13.1 builds it as the simulations
do (`send/placement.rs`'s module documentation: the hash, a way's emptiness, the replacement). *The
integrator's ruling on A.2's price* (2026-11-04): "the cache at most 64 KiB a worker" counts the
entries — 2 048 of 32 bytes, 64 KiB —; restricted Level 0's arrays per slot (a byte and two, 6 KiB a
worker, allocated only when the flag considers a send) are reported beside it, and the flag-on
`idle` row remains A.2's guard.

**Verification** (the brief's and B.6's, B.2's and C.1's "to be verified").
- *The default build is main's byte for byte*: the release `manytalk` built with no feature from a
  `git archive` of f78360e5 and from the slice's tree is `0f84688a48795cbf…` on the release machine,
  and on the administrator's Windows machine both builds' code sections are `6cdc7921…8a98` (the
  driver's `--expect-default` in each smoke run); the measuring build's image and the default's are
  main's, `469685d6…bfe8`; the reference suite counts main's 1 817 tests, 1 726 passed and 91
  skipped (the counts' three runs, the smoke runs).
- *`size_of::<Option<CacheEntry>>()`* (Found 5): 32 bytes, as `CacheEntry` itself — the `Option`
  takes a niche of `Resolved`'s tag (`send/placement.rs`'s test `an_entry_is_32_bytes`); ADR-025's
  amendment's "about 48 B" was an estimate.
- *A package's override in the `bench` and `profiling` profiles* (B.2): inherited — under
  `[profile.release.package.mt-interp] codegen-units = 1` rustc gets `-C codegen-units=1` for
  `mt_interp` and `16` for `mt_heap` in `cargo bench --no-run` and in `cargo build --profile
  profiling` (read from `-v`).
- *C.1's seed*: N = 1 on both machines. On the release machine `-C metadata=placement-1` moves
  `step::<Plain>` from page offset 9 324 to 4 120 in its 16 KiB page (`send_at::<Plain>` 7 872 to
  7 744); on the administrator's Windows machine from 1 728 to 2 800 in its 4 KiB page, `send_at`
  kept at 1 664 — as ADR-025's notes of P3.7 and P3.10 read for S′'s `meta-1`.
- *The tools' tests on the administrator's Windows machine* (the integrator's request, from
  WS-N3.3's hand-back: two of `tools/tests/test_platform_study.py`'s tests failed there on main's
  base as on the levers, the release gate of 0.2.1 runs them in `scripts/check.sh`): one compared
  argument lists with POSIX paths, the other expected the default build's check of the file where
  Windows checks the code sections, which a script stub has none of — fixed in a commit of their own
  (d0e2e7a1) —, and three of the slice's new tests had the same faults (a script started directly,
  POSIX paths), fixed in place (09e76fd9). The whole suite at 09e76fd9, from a clone of its own
  there (data): 414 tests passed in 71 s, one skipped (`test_package.py`'s macOS branch).
- *B.2's first check, whether the seed still moves a one-unit build's code*: it does, on both
  machines — `-C metadata=placement-1` moves `step::<Plain>` within its page in both one-unit
  builds: on the release machine `cgu-all`'s from 1 924 to 68 and `cgu-interp`'s from 7 748 to 616,
  on the administrator's Windows machine from 3 872 to 3 696 and from 3 184 to 3 616 (the driver's
  check in each smoke run's preparation). So every L1 of the round is the reseeded build; `fn-32` is
  not needed. (A likely cause, not traced: the seed enters the crates' disambiguators, so the
  mangled names change, and the order the units and the linker give the functions with them.)

**Departures**, each decided for the kit or asked of the integrator:
1. *The simulations under a run option*: `MT_CACHE_SIMS=on`, off by default, so that the measuring
   build's other sets (ADR-025's stack and data sets) run as they did; B.6 item 5 names none.
2. *The busy-thread clock's fixtures are written in `/proc`'s stat format* (proc(5)), modelled on
   P3.8's h8 — a 15-worker doit whose main thread parks at 1 221 MHz —, not recorded on a live
   machine: the administrator's Linux machine is not used this round (B.6 item 1).
3. *Each Windows build is checked by its own commit's `tools/pe_imports.py`* (the integrator's
   ruling for WS-N3.3, 2026-11-04): N3.3's check requires the segment heap's manifest, which the
   base has not, so one checkout's check would refuse the base or never check a lever. In the
   Windows smoke run the segment heap's builds (WS-N3.3's branch head merged) passed N3.3's own
   check, which read their manifest's `heapType SegmentHeap` and requires it, and the base's passed
   its own commit's, which asks for no manifest.
4. *`--extra NAME=COMMIT`* (the integrator's request): an optional candidate's pair in a lever set,
   running every row its siblings run — WS-A13.1's contingency `ws-a13.1-addr`, the address index at
   the same geometry, measured only should the identity build fail a guard row its dependent load
   explains.
5. *Two options of the benches' support*: `--doit-flags`, how a lever set's configuration runs a
   build under D62's switch (`heap+switch`), and `--settle-limit`, which the driver's smoke runs set
   to 0 — the release machine's first smoke run met a busy machine (another slice's test binary), on
   which every bench spent two settling waits of 60 s, stretching the runs whose times plan the
   holds (it was stopped and run again). Neither changes a bench without the option.
6. *The checkout's image of a set of one build* moved from the records' directory to
   `target/study-kernel.mtimage` with its stamp, so that a later part finds it (B.6 item 2).
7. *`--no-build` finds the benches with the build's own features*: before, it ran `cargo bench
   --no-run` without them, which would have rebuilt a featured build's benches without the feature.
   P3.9's in-hold retries ran `pinned-V4 --only interp,suite`, whose rows run the tree's own
   `manytalk` and no in-process code, so their numbers stand.
8. *The smoke runs measured throw-away merges* (refs `refs/p4.1-smoke/*`, removed at the end): a
   build's benches are its own commit's, so a lever branch from f78360e5 would run main's benches,
   which ignore the kit's options unseen (finding 2); each lever merged onto the slice's branch, the
   base the branch itself (its default build main's), WS-N3.1's to WS-N3.3's branch heads of the
   moment standing in for the heap, the timer and the segment heap and the base for the cache and
   the candidate, none of it a lever's measurement.
9. *plan's repeat* — a repeated bracketed run costs its execution and a reading, its execution
   estimated as half of what its invocation spent beside its readings (one warm-up a timed run), the
   shares from the machine's earlier holds (ADR-025's P3.9 and P3.10): `platform_costs`' runs
   repeated 21.4 % on the administrator's Windows machine and 10.6 % on the release machine, the
   suites 9.0 % and 10.9 %, a run's settling 0.58 and 0.46 extra readings; the other benches repeat
   nothing a run (they mark sections).
10. *keep's σ and rows*: the row's run-to-run range read as the largest of its four configurations'
    ranges over their medians; the rows every table's own times (the guard's and the targets'), so
    that (ii) reads every row a set runs.
11. *The lever sets' choices* (left to the kit by ADR-026): five rounds, three for `family_costs
    --only scaling`, `gc_costs --only heap`, the clean build (at L0 alone) and the longest benches
    (departure 13); the cache's counts kept in `cache-counts` (the measuring build of a commit,
    `--build counted=COMMIT`) rather than among `lever-cache`'s timed configurations; D62's switch
    left out of `platform_costs --only commit`, an in-process row it cannot reach; on the release
    machine `lever-heap` runs the guard rows alone, and no `zeroed` pair (the feature changes
    nothing off Windows).
12. *The guard rows one command an executor and a worker count* (`G.interp-reference`, `G.interp-1`,
    `G.family_costs-1`, `G.family_costs-15`), read from the Windows smoke run's `lever-cgu`: with
    six builds at five rounds `interp` under both executors projected at 57 minutes and the scaling
    on 1 and 15 workers at 49, each over the 48-minute split alone, which `--only` cannot cut.
    `plan` takes such a command's share of the run it was split from where the records predate the
    split (the smoke runs' `lever-cgu`, and every Windows set), and packs a set's commands into
    holds first fit, the longest first.
13. *The longest benches at three rounds* (C.3's "three for the scaling rows and the longest
    benches"), read from the smoke runs: `level0_costs --only idle` (the cache's price) takes about
    313 s a configuration on the release machine, `heap.d59-sched` 90 s and `ts.timer` 88 s on the
    administrator's Windows machine — at five rounds 107, 68 and 55 minutes, each past a hold alone;
    at three, and the idle rows one command an environment size (`cache.level0-idle-0`, `-1280`,
    `-2560`: `--pads`), every command of every set fits under the split.

**Findings**, for the integrator:
1. *B.5's rule answers 1 024 × 2, the identity index, LRU* (the counts above, sent at about 13:10).
   Under the identity index at one way two of the `Plain` loop's keys share a set at both 1 024 and
   2 048 sets (2 000 039 misses against 60), a direct-mapped identity index's own hazard; two ways
   cure it.
2. *A measured build must contain the kit*: each build's benches are its own commit's, and a bench
   ignores an option it does not know, so a lever branch without the kit runs D62's switch's
   configuration without the switch and the smoke's runs with 60 s settles. The integrator's plan:
   `measure/<lever>` branches, each a merge of a lever into the kit's merge, the kit's merge the
   base pair (2026-11-04); `--build` takes any name `git rev-parse` resolves.
3. *ws-p4.1 and ws-n3.1 conflict in `crates/manytalk/src/placement.rs`* (the measuring build's
   `open_image`): N3.1's `open_image_with` with `open_image_bytes_with`, then P4.1's
   `attach_heap(…)` after it (told the integrator, 2026-11-04).
4. *The `--no-build` path rebuilt a featured build's benches without the feature* (departure 7).
5. *The round's budget is C.4's two and a half to three times* (the holds above): the guard rows,
   seven commands over every build pair at five rounds, take about two thirds of each set. The
   options' table gives the integrator and the administrator what each change saves; none of them is
   the kit's default.
6. *One codegen unit's clean build at its price's edge* (the smoke data above): 1.99 and 2.15 times
   the base's, against A.2's twice, in one build a machine.

**The smoke runs** (data, never measurements: `run SET --runs 1 --no-hold --seed 1`, every set end
to end, each machine's builds as departure 8 says — the base the slice's branch, the levers merged
onto it; the release machine with H.2's warm rule of 0.3 s and every set under its measuring lock in
turn, taken by the slice's own wrapper, while other slices built and tested beside it (floors of 13
to 28 %); the administrator's Windows machine from a clone of the slice's bundle, its floors 1.5 to
1.8 % beside the N slices' tests, every hold's short clock probe kept). Every command of every set
exited 0 on both machines; the driver's checks held at every set — the default build main's, each
`manytalk.exe` through its own commit's `tools/pe_imports.py --check`, B.2's check at each one-unit
build's L1:

| set | the release machine | the administrator's Windows machine |
|---|---:|---:|
| `lever-cgu` | 38 min, 33 runs | 45 min, 34 runs |
| `lever-heap` | 29 min, 28 runs | 79 min, 79 runs |
| `lever-timer-segment` | – | 63 min, 49 runs |
| `lever-cache` | 48 min, 32 runs | 54 min, 29 runs |
| `lever-candidate` | 48 min, 34 runs | not run: projected (the integrator's ruling) |

What the smoke runs read beside their timings (data: one round a configuration, `keep` over their
records; levers stood in as departure 8 says, so nothing here is a lever's verdict):
- *One codegen unit's price at its edge*: a clean `cargo build --release -p manytalk` of the whole
  build in one unit took 1.99 times the base's on the release machine (one build each; 7.8 s for the
  base) and 2.15 times on the administrator's Windows machine — against A.2's "under twice the
  base's time" —, the crate alone 1.64 and 1.73 times. For the integrator; and why `cgu.build` runs
  three rounds (7f2ca1aa).
- *The interpreter in one unit*: `interp`'s geometric mean at L0 and L1 0.961 and 0.928 for the
  whole build, 0.967 and 0.947 for the crate alone on the release machine (its share of the whole
  build's gain 0.85 and 0.73); 0.969 and 1.001, 0.997 and 1.019 on the administrator's Windows
  machine.
- *WS-N3.2's timer* (its branch head): N2.1's probe at 1.995 to 2.000 ms a sleep under both
  executors at both layouts against the base's 15.6 to 15.8, A.2's 2.5 ms met; the suites at 15 and
  63 workers within 1 + σ of the base's.
- *WS-N3.3's segment heap* (its branch head): the small allocations 0.79 and 0.76 of the base's time
  on one thread, 0.79 and 0.61 on fifteen; the suites' peak commit within 4 % of the base's.
- *WS-N3.1's access path and D62's switch* (its branch head): the commit charge of `run --eval '3 +
  4'`, 118 MB, and the suites' peaks the base's under the new path; under `--zeroed-semispaces`
  4 209 MB, as under `zeroed-semispaces` — V4's own numbers —, the suites' 21 to 24 times the
  base's.

**The holds, recalibrated** by `plan` from each machine's smoke run and a no-op part of each set
(`--only no-such-command`, its builds present: a later part's fixed costs), the repeats and settling
of the machine's earlier holds beside them (departure 9), five rounds as C.3 has them (three for the
scaling rows, the collector's heap rows, the clean build and the longest benches), each hold at most
48 projected minutes:

| machine | set | holds: `--only` groups (projected minutes) | minutes |
|---|---|---|---:|
| the release machine | `lever-cgu` (4, fixed 25 s) | `G.interp-reference,G.family_costs-15` (46); `G.interp-1,G.suite-15-default,cgu.build` (48); `G.suite-reference` (19); `G.tx_costs,G.family_costs-1` (48) | 161 |
| the release machine | `lever-heap` (3, fixed 25 s) | `G.interp-reference,G.interp-1` (43); `G.suite-reference,G.suite-15-default,G.family_costs-15` (45); `G.tx_costs,G.family_costs-1` (40) | 127 |
| the release machine | `lever-cache` (5, fixed 25 s) | `G.interp-reference,cache.level0-idle-2560` (42); `G.interp-1,G.tx_costs` (40); `G.suite-reference` (13); `G.suite-15-default,G.family_costs-1,G.family_costs-15` (44); `cache.level0-idle-0,cache.level0-idle-1280` (43) | 183 |
| the release machine | `lever-candidate` (5, fixed 24 s) | `G.interp-reference,cache.level0-idle-2560` (42); `G.interp-1,G.tx_costs` (39); `G.suite-reference` (13); `G.suite-15-default,G.family_costs-1,G.family_costs-15` (44); `cgu.build,cache.level0-idle-0,cache.level0-idle-1280` (45) | 183 |
| the administrator's Windows machine | `lever-cgu` (6, fixed 72 s) | `G.interp-reference` (27); `G.interp-1` (27); `G.suite-reference` (27); `G.suite-63-default` (27); `G.tx_costs,cgu.build` (35); `G.family_costs-1,G.family_costs-15` (46) | 189 |
| the administrator's Windows machine | `lever-heap` (9, fixed 71 s) | `G.interp-reference` (34); `G.interp-1` (34); `G.suite-reference` (32); `G.suite-63-default` (33); `G.tx_costs` (39); `G.family_costs-1,heap.d59-layers` (46); `G.family_costs-15,heap.commit` (46); `heap.gc_costs` (26); `heap.d59-sched,heap.charge` (44) | 336 |
| the administrator's Windows machine | `lever-timer-segment` (9, fixed 72 s) | `G.interp-reference` (28); `G.interp-1` (28); `G.suite-reference` (27); `G.suite-63-default` (27); `G.tx_costs` (31); `G.family_costs-1,G.family_costs-15` (46); `ts.timer` (32); `ts.commit-process-spawn` (40); `ts.suite-15` (27) | 286 |
| the administrator's Windows machine | `lever-cache` (6, fixed 71 s) | `G.interp-reference,cache.level0-idle-2560` (43); `G.interp-1,cache.suite-15` (36); `G.suite-reference,G.family_costs-1` (33); `G.suite-63-default,cache.level0-idle-1280` (43); `G.tx_costs,cache.level0-idle-0` (45); `G.family_costs-15` (16) | 216 |
| the administrator's Windows machine | `lever-candidate` (7, fixed 71 s; projected from the other sets' runs) | `G.interp-reference,G.interp-1,heap.d59-layers` (45); `G.suite-reference,G.suite-63-default,heap.gc_costs` (47); `G.tx_costs,cgu.build,cache.level0-idle-0` (48); `G.family_costs-1,G.family_costs-15` (30); `cache.level0-idle-1280,heap.d59-sched,heap.charge` (47); `cache.level0-idle-2560,ts.suite-15` (43); `ts.timer,ts.commit-process-spawn` (48) | 307 |

**The budget against C.4's, and the integrator's options** (asked 2026-11-04 for the administrator,
D62's question 2 approving about thirteen holds on the administrator's Windows machine; no default
of the kit changed for them). As built the round needs on the release machine 12 holds in 7.8 hours
of the lock for P4.2 (`lever-cgu` 4, `lever-heap` 3, `lever-cache` 5; `lever-candidate` 5 more, 3.1
hours, the candidate's session P4.5's baseline takes there) against C.4's about 5, and on the
administrator's Windows machine 37 holds in 22.2 hours for P4.3 (`lever-cgu` 6, `lever-heap` 9,
`lever-timer-segment` 9, `lever-cache` 6, `lever-candidate` 7) against C.4's about 13 in some 11
hours: with six to eight builds at five rounds, every guard command takes 27 to 34 minutes on the
Windows machine, and the guard rows are about two thirds of every set. Each option below, projected
by the same `plan` over hypothetical sets made from the kit's definitions (the slice's scratch
script):

| option | the release machine: holds (hours) | the administrator's Windows machine: holds (hours) |
|---|---:|---:|
| as built | 12 (7.8) | 37 (22.2) |
| the guard rows at three rounds | 9 (5.9) | 27 (17.9) |
| every row at three rounds | 9 (5.9) | 24 (16.7) |
| without the suite at the default worker count | 10 (7.0) | 33 (20.2) |
| without tx_costs' guard row | 10 (6.7) | 33 (19.9) |
| without the scaling on one worker | 10 (6.9) | 35 (20.5) |
| cgu-interp on its targets alone | 11 (7.4) | 35 (21.6) |
| the heap's references on its target rows alone | – | 36 (21.5) |
| the cache's pair in the timer and segment heap's set (one base pair less) | – | 35 (21.1) |
| together: the guard rows at three, cgu-interp on its targets, the heap's references on theirs, the cache merged | – | 24 (16.1) |
| together, every row at three rounds | – | 22 (14.9) |
| each lever on its targets, the guard rows on the candidate's session alone | 10 (6.5) | 26 (15.9) |
| each lever on its targets, the guard rows on the candidate's session at three rounds | 8 (5.0) | 20 (13.0) |
| each lever on its targets, the guard rows on the candidate's session, every row at three rounds (on Windows the heap's references on their targets) | 8 (5.0) | 18 (11.8) |
| together (the release machine): the guard rows at three, cgu-interp on its targets | 8 (5.5) | – |

What each costs, beside the holds it saves:
- *Three rounds in place of five* (the guard rows, or every row): from the five-round sessions of
  ADR-025's predecessors (P3.9's and P3.10's `code2`: `interp` under both executors and the
  reference suite, 75 row-builds a machine), a row's run-to-run range over its median reads 1.61 %
  at three rounds against 2.38 % at five on the administrator's Windows machine (the 90th
  percentiles 3.82 and 4.06 %), 1.02 against 1.49 % on the release machine (2.15 and 3.47 %): A.1's
  σ narrows by about a third — it sees less of the spread, not less spread —, and a three-round
  median lies within 0.15 % of the five-round one (the 90th percentile 0.69 %) on the Windows
  machine, within 0.38 % at the 90th percentile on the release machine: beside A.2's 2 % thresholds
  the margin is 0.7 points.
- *The base pair shared by more levers* (C.3): no cost in σ's terms; each round grows by the pair a
  merged set adds, so a lever's runs and the base's lie further apart in time (the sessions' drift,
  ADR-025's 0.994 to 1.022 on the Windows machine, enters within a round).
- *Fewer guard commands*: rule (ii) loses the dropped rows' check on every lever; each guard command
  costs the time listed.
- *`cgu-interp` on its targets alone* (`interp` and the reference suite; the clean build): rule (ii)
  then reads the crate-alone form on those rows only, the other guard rows read for the whole build,
  whose change contains the crate alone's.
- *The heap's references on its target rows alone* (`zeroed` and `heap+switch` off the default suite
  and the scaling rows, A.2 naming V4's rows for them): nothing the heap's rules read is lost.

**What P4.2 to P4.4 need.**
- *The commits*: the kit's merge on main, K, is the base pair; each lever's `measure/<lever>`
  branch, a merge of the lever's branch into K (the integrator's), its role's commit — so that every
  tree carries the kit (finding 2). The seed is 1 on both machines (`--seed 1`).
- *A hold*: `python3 tools/platform_study.py run SET --out DIR --lock FILE --builds DIR --seed 1
  --build base=K --build ROLE=measure/LEVER … --only IDS --expect-default HEX`, the sets and their
  `--only` groups as `plan` packs them (the holds above); on the release machine `--warm-ms 300`
  (H.2's warm rule, the release machine's 0.3 s; the smoke ran with it), on the administrator's
  Windows machine none and the short clock probe at every hold's start; `--expect-default` the
  release machine's `0f84688a48795cbf` and the Windows machine's `6cdc79213214ccf4`, so long as K
  changes no shipped code. A first part builds every tree it needs (about 15 s a build on the
  Windows machine, 8 s on the release machine); a `--only no-such-command --no-hold` part builds
  them before the first hold, as P3.9 did.
- *WS-A13.1's contingency*: `run lever-cache … --extra cache-addr=ws-a13.1-addr` (after its merge
  into K) adds its pair to every row; `keep` reads it under the cache's rules.
- *The verdicts*: `python3 tools/platform_study.py keep --records DIR …` over a set's parts on one
  machine prints every row's ρ₀, ρ₁ and σ and each lever's rules (i) to (iii) there (`--json` for
  the analysis); A.1's "on at least one machine" and "on every machine" are the analysis slice's,
  from both machines' outputs. `plan SET --from DIR --repeats-from DIR` re-projects a set's holds
  from any earlier part's records.
- *The counts of a lever's cache*: `run cache-counts --build counted=measure/cache --no-hold` under
  the release machine's lock (C.4), no quiet wait.

**D63's form of the kit** (the administrator's decision D63, 2026-11-05: "Lean guards"; branch
ws-p4.1b, after the kit's merge K = 1ce847dd). Only the driver changed, each part a commit of its
own with its tests; no measured build needs it, so K stays the base pair:
- *`--only` names a command's id exactly* (040592c9): an item that is a command's id selects that
  command alone, any other every id containing it, as before. `G.family_costs-1` had also
  selected `G.family_costs-15`, so the release machine's holds above would have run the 15-worker
  scaling twice.
- *The lever sets as D63 runs them* (645e0978): `lever_targets` names A.2's target rows and prices
  of each lever by command, `lean_guards` gives each set but the candidate's its D63 form. On the
  administrator's Windows machine each lever runs on its own target rows and prices alone, a command
  under the base pair and the levers whose row it is (the heap's references with the heap, the
  timer and the segment heap apart in their shared set), and the guard rows are read once, in the
  candidate's session, whose set is unchanged. On the release machine every lever keeps the guard
  rows, at three rounds where a row is no target of the set's, and its target rows at their own;
  `cgu-interp` runs on its target rows alone; the heap's rows there are all A.1 (ii)'s (its
  threshold is the Windows machine's), all at three rounds.
- *`--extra-only IDS`* (348c28c5): an extra pair on some rows alone, for the integrator's ruling
  that B.1 (c) runs beside (d) on `interp` under both executors and the reference suite only, on
  the administrator's Windows machine (D62's question 4).
- *keep* (2857a4cd): every heap-family lever but a configuration under the switch is read against
  zeroed-semispaces on the target rows it ran, so (c) gets rule (i) as the new path does;
  `cgu-interp`'s rule (ii) on the rows it did not run is read through `cgu-all`'s, whose change
  contains its own (D63); each verdict names the commands its (ii) read.
- *The module's documentation* (53695e51) names the lever sets, D63, `plan`, `keep` and `seed`,
  and that a hold takes no `--runs`, which would override every command's rounds.

The holds this gives, projected by `plan` from the smoke runs' records, every run line checked by
the driver's dry run: the release machine 11 holds in 7.2 hours (P4.2); the administrator's Windows
machine 17 holds in 10.6 hours for the levers (P4.3) and 7 in 5.1 hours for the candidate's session.
The cache's contingency, the address index beside the identity index, is left to a later session of
its own, about 8 holds a machine, as first planned (the integrator's ruling). That is more than
the options table's 8 (5.5) and 20 (13.0), for two reasons:
- that table's "guard rows at three rounds" options also set the levers' target rows that are
  guard commands to three rounds, where D63 keeps them at five (2 holds on the release machine,
  4 on Windows);
- B.1 (c), the extra pair the integrator ruled, was in no option (1 hold on the release machine,
  none on Windows).

**keep's reading of the benches' tables** (branch ws-p4.1c, 2026-11-05: WS-P4.3's findings,
WS-P4.2's findings 3 and 4). The holds' first records showed rows keep read under names that never
paired, or did not read at all:
- `gc_costs`' rows were named by the cells before their one time column, measured ones among them
  (the pause per collection, the live heap): its names paired under no two configurations, so the
  heap's ρ, σ, rule (ii) and its comparison with zeroed-semispaces left the collector out unseen;
- the timer's overshoot table read `asked, ms`, a parameter, as its one time column and missed
  `overshoot µs: minimum` (the colon after the unit); its nine waits, code spans, which named no
  row, read as one;
- `level0_costs --only idle`'s summary named its rows by the flag-off time measured (`flag off,
  ms: median …`, the colon again), so they never paired;
- `interp`'s `loop` row, whose code `[ :i | x := i ]` holds a `|`, split into one cell too many
  and was never read: cgu's rule (i), `interp`'s geometric mean, stood on seven loops of eight
  per executor; and D59's round trips whose code is a code span alone were named by executor and
  iterations, so that some overwrote others;
- `platform_costs --only commit`'s second semispace and warm writes (V4's "heap's warm writes")
  carry no unit of their own and were not read, and the process starts and the spawns were named
  by their counts alone;
- a suite run repeated because it read at the quiet limit entered keep with both its tries.

keep now splits a row's cells outside code spans; names a row by its parameter cells, the cells the
same in every run of its command (a time column among them where every run reads it alike,
`asked, ms`), a cell that opens with a code span by that code, which says what ran; reads the
time columns by their unit, also in its colon form, a statistic after a time column sharing its
unit, and, after a header that opens with its unit, a column whose cells read as measured times
(`first touch (second semispace)`, `written again (warm)`; `less`, a difference, is not read);
counts one try a run, the repeat; and names every row a command prints that does not pair
across every configuration of its part (`unpaired`), beside rows whose cells did not split, names
a table gave twice and time columns read as parameters — none is dropped unseen. Over the holds'
records so far the cgu set's `interp` means moved with the `loop` row (on the release machine
`cgu-all` 0.961 and 0.933 to 0.956 and 0.927, the crate alone's share of its gain 0.90 and 0.68 to
0.84 and 0.63; on the administrator's Windows machine 0.991 and 0.988 to 0.989 and 0.989), and the
heap's rule (ii) and its comparison with zeroed-semispaces read the collector's rows.

## Implementation notes of slice P4.3 (ADR-026, 2026-11-05)

Slice WS-P4.3 measured the round's levers on the administrator's Windows machine, F.2's row, under
the administrator's decision D63 (C.3, and C.4 as D63 amends it): each lever's set on its own target
rows and prices alone, A.1's guard rows to come once, in the combined candidate's session (a later
window). Measuring only: no code changed. The numbers are in
`crates/mt-conformance/benches/RESULTS.md`'s section "The platform levers (ADR-026): the
administrator's Windows machine", main's `keep` beside them; the run records — a directory for each
hold, every command's output and the suites' results files beside them — stay in the slice's scratch
directory on the release machine (ADR-025 E), every `token=` redacted on the machine. The verdicts
are P4.4's.

**The preparation** (2026-11-05, 00:59 to 01:15, data, no hold). One `git bundle` — main, ws-p4.1b
and every measuring branch the holds name (K an ancestor of each; the cache's contingency
`measure/a13.1-addr-w` with them, unused) — went to the machine over the ssh link (departure 1) and
was cloned in the slice's work directory, the clone's `HEAD` ws-p4.1b's 774f9929, the kit's D63
driver (main's merge of it, 0b883ad2, changes no tool), its toolchain rustc 1.99.1. The plan's four
no-op parts (`run SET --only no-such-command --no-hold`) built the round's 20 trees in ten minutes
and checked them: the default build's code sections `6cdc7921…8a98`, main's, in the three K-based
sets (`--expect-default`); every image main's, `469685d6…bfe8`; every `manytalk.exe` through its own
commit's `tools/pe_imports.py --check`, the segment heap's two reading their manifest's `heapType
SegmentHeap`; B.2's check moving `step::<Plain>` in both one-unit builds, so every L1 is the
reseeded build. The 17 hold lines' dry runs on the machine selected exactly the plan's commands and
configurations.

**What ran.** Seventeen holds back to back on 2026-11-05 from 01:17 to 12:34, 10 h 50 min of them
in 11 h 17 min, one at a time under the work directory's lock, each one job started detached
through WMI and one driver invocation — the plan's line verbatim with `--limit 3300`, the tree
limited to what was left of 3 600 s —: `lever-cgu` (H01 to H03), `lever-heap` (H04 to H10),
`lever-timer-segment` (H11 to H13) and `lever-cache` (H14 to H17), 649.8 minutes against the plan's
638.8. Every command exited 0 and every hold ended within its 60 minutes (H04, the longest, 49.7);
no part was refused at its start (floors 0.40 to 0.70 %), so the driver's retry never ran; every
build was the prepared one in every hold (each hold's code digests checked against the
preparation's, k-inline's `fa11271a…` in the cache's four), and no hold rebuilt a build or rewrote
an image. Of the bracketed benches' 2 446 timed runs 348 were repeated and 270 kept marked
(11.0 %). ProBalance was off before every hold (`OocOn=false`) and its log names nothing in any
hold's window; the link held and the machine did not reboot. After H01 and after each later hold
the remaining holds were re-projected from the slice's own records (WS-P4.1's point for the
window): the total moved by −0.13 to +0.20 hours and no hold reached 57 minutes (H04 at most 54.3),
so nothing was split. Nothing of the slice runs on the machine and no lock of it is left; the work
directory and the share's folder stay until the round's end.

**Departures**, each recorded in the slice's plan and progress files:

1. *The transfer over the ssh link* (the integrator's ruling, 2026-11-05): the machine's share was
   not mounted on the release machine, so the bundle, the jobs and the records went by `scp` to and
   from the share's folder on the machine itself, every `token=` redacted there before anything came
   back; no other folder was touched.
2. *The prebuild parts without the short clock probe* (`--no-clock-probe`, as P3.9's preparation):
   a part that runs no command needs no probe; its builds and checks are the plan's.
3. *A hold followed without contact until its projected end* (the integrator's ruling): then a poll
   at most every 2 minutes — an `ssh` that starts PowerShell on the machine and reads the job's
   marker and the machine's uptime — until the marker showed the hold's end. A projected end was the
   plan's, or where the slice's own earlier holds had run the same commands, theirs (H02 by H01's
   `interp` runs, H05 by H04's, H06 by H03's suites, H11 by its re-projection, H14 to H16 by the
   earlier cache and suite holds). Nine runs, each in its hold's last round, ran while a poll
   reached the machine (the section names them); three of them read 1 % or more at their end.
4. *The clone's checkout kept at 774f9929 for the whole window* (the integrator's ruling), not
   fast-forwarded to main's merge of it: the driver is the same.
5. *C.3's band read per set* (the integrator's ruling, 2026-11-05): a guard or target row moving by
   the band's size (1.04 or more) at one layout alone is listed per set in the progress file and
   sent at the set's end, and a message goes before the next hold only when such a move's ρ lies
   above 1 + σ on a target row. None did: no layout was measured again.
6. *Python on the release machine during its hold window*: after each hold the slice's routine read
   the hold's records there (a summary, the builds' check, `keep` and the band's check, a few
   seconds of one core), and analysis scripts ran beside them, while WS-P4.2 held that machine — a
   window the slice did not know of (the integrator's word, 12:47); the minutes went to the
   integrator for WS-P4.2's check of its runs.

**Findings**, none acted on (the slice measures only):

1. *`keep` at 774f9929 did not read some of A.2's target rows* (sent to the integrator at about
   01:30; WS-P4.1 fixed the row naming in ws-p4.1c, merged as main's 24b572fb, and every `keep`
   reading in the section is that kit's): the collector's heap table (`heap.gc_costs`) never paired
   across configurations — a row was named by the cells before its first time column, and the
   table's only column `keep` took as a time was "ms of pause per MB live", so its measured cells
   entered every row's name —; the timer's overshoot table (`ts.timer`) collapsed into one row
   named by the asked wait ("asked, ms", a parameter; "overshoot µs: minimum" did not match the
   unit's pattern); the commit table's "first touch (second semispace)" and "written again (warm)"
   — V4's warm writes — carried no unit and were not read; the process table's rows were named by
   their start counts. N2.1's probe rows, rule (i)'s for the timer, read correctly throughout. Read
   by main's kit, every row of every set pairs under every configuration (no row unpaired, unsplit
   or named twice; the timer's "asked, ms" read as a parameter).
2. *The smoke runs under-count `interp` in a hold*: the window ran 1.7 % over the plan (649.8
   minutes against 638.8), but its `interp` holds 8 to 13 % over (H01, H02, H04, H05, H14, H15) and
   its suite holds within or under (H03, H06, H11, H16); the candidate's session re-projected from
   this window's own records keeps its 306.5 minutes (306.9; C01 47.4, the largest).
3. *The bases' L0 the slower on `Plain`*, as P3.9's finding 10: in every set the base's L1 runs the
   `Plain` loop 4.0 to 4.7 % faster than its L0 under both executors (K: 4 285 against 4 083 ns
   under the reference executor), and the cache's base `measure/k-inline` its `Float` loop 6.5 to
   7.5 % faster; a base's layout move enters σ for every lever on its row.
4. *The segment heap's rule (ii) reads False on four of its own rows at both layouts* (main's
   `keep`): the start of `manytalk run --image … --eval '0'`, its median 1.033 / 1.042 (σ 0.033) and
   its minimum 1.038 / 1.046 (σ 0.015), the heap's semispaces' creation 2.88 / 2.65 (σ 0.81) and a
   zeroed 256 MiB `Vec`'s creation 14.8 / 16.9 (σ 0.33) — 21 and 13.5 µs at the base —, the first
   touch per MiB unchanged; its small allocations 0.775 / 0.764 on one thread and 0.642 / 0.627 on
   fifteen, rule (i)'s.
5. *The heap's new path against the base and against `zeroed-semispaces`* (main's `keep`): under the
   reference executor 0.80 to 0.95 of the base's time on `interp`'s loops (`garbage` 0.46), the
   reference suite 0.910 / 0.898, the collector's pause per MB live 0.34 to 0.44, the semispaces'
   warm writes 0.16; against `zeroed` 83 of its 143 rows lie above 1 + σ at both layouts —
   `interp`'s loops 1.01 to 1.16 under both executors but `garbage` and the collections' pauses
   (0.89 to 0.92), the reference suite 1.121 / 1.070, `tx_costs`' rows up to 1.16, D59's
   `sched_costs` rows (41 of them) 1.03 to 1.17 and `family_costs --only layers` 1.09 to 1.13 —,
   while the collector's rows read 0.78 to 0.87 of `zeroed`'s and the warm writes 0.67 to 0.71; B.1
   (c) 21 of its 35 rows above (1.04 to 1.10); the commit charge of `run --eval '3 + 4'` the base's
   (118 MB), under D62's switch 4 209 MB.
6. *The cache's rule (ii) reads False on 20 rows* (main's `keep`), every one a flag-on row of
   `level0_costs --only idle`, 1.6 to 4.9 % slower at both layouts — A.2's price rows —; the suites
   0.962 / 0.990 (the reference executor), 0.961 / 0.987 (15 workers) and 0.965 / 0.993 (63),
   σ 0.025 to 0.028.
7. *`best`'s mask lands in either group* (P3.9's finding 3): the short probe's `best` (`start
   /affinity 40`) ran on group 1's processor 6 at about 5.04 GHz in 10 of the 17 holds and on group
   0's at 5.33 GHz in 7; the unpinned load ran on group 0's processors 6 or 7 at 5.33 to 5.48 GHz in
   every hold.
8. *The uptime counter drifts*: the boot time a poll computed from the machine's uptime counter
   moved by 3 s during the window (01:09:16 to 01:09:19) while the system's own boot time stayed
   01:08:46 — a reboot check reads days, not seconds.

**The candidate's session** (the slice's second window, 2026-11-05 to 2026-11-06; the integrator's
brief of 22:52, which carried the slice on from these notes and the slice's files after the
session's restart). C.3's second session on this machine: the combined candidate against the base,
A.1's guard rows read once (D63, item 1). Measuring only: no code changed. The numbers are in
RESULTS.md's subsection "The candidate's session", at the end of this machine's section, main's
`keep` beside them. The run records stay in the slice's scratch directory on the release machine, as
the levers' holds' do.

*What ran.* The candidate is `measure/candidate` `8d0eb3b7`, the kept levers on K:
- `612e39b4` merges measure/cgu-all onto K (B.2 (a), the release profile's `codegen-units` 16 to 1);
- `8d0eb3b7` merges measure/n3.2 onto that (B.4, the timer thread).

The heap's access path (D65), the segment heap and the method cache are not in it, as not kept.

The candidate went to the machine as an incremental `git bundle` over the ssh link (the first
window's departure 1) and was fetched into the slice's clone as a branch of its own; the clone's
`HEAD`, the driver, stayed at 774f9929. The set's no-op part (2026-11-05 23:02 to 23:04) reused the
base's two trees of the first window and built the candidate's two:
- the default build's code sections are main's (`6cdc7921…8a98`, `--expect-default`);
- every image is main's (`469685d6…bfe8`);
- every `manytalk.exe` passed its own commit's `tools/pe_imports.py --check`;
- the seed moves the candidate's `step::<Plain>` from page offset 1 344 to 128.

Four holds ran back to back from 2026-11-05 23:05 to 2026-11-06 01:57, one at a time under the
work directory's lock, each one job started detached through WMI and one driver invocation, as the
first window's were:
- C01, `G.interp-reference,ts.timer`;
- C02, `G.interp-1,G.tx_costs`;
- C03, `G.suite-reference,G.family_costs-1,G.family_costs-15`;
- C04, `G.suite-63-default,ts.suite-15`.

They took 165.2 minutes against the plan's 163.3, the longest C03 at 50.0. Every command exited 0,
and no part was refused at its start (floors 0.50 to 0.56 %). Every build was the prepared one in
every hold, and the default build's check held in each. ProBalance was off before every hold, and
its log names nothing in any hold's window; the link held, and the machine did not reboot.

`keep` from main (aa6e7aaf, whose `keep` is 8765d89b's) reads 140 rows over the four holds, every
one paired and none above 1 + σ: rule (ii) holds on all nine commands at the rounds as run. The
readings are in the subsection: `interp`'s geometric mean 0.990 / 0.991 (σ 0.012), N2.1's probe
1.995 to 2.000 ms a sleep, the suites at 15 and 63 workers 0.969 / 0.984 and 0.979 / 0.990.
Nothing of the slice runs on the machine and no lock of it is left (read at 01:58); the work
directory and the share's folder stay until the round's end.

*Departures*, each recorded in the slice's plan and progress files:

1. *The rows* (the integrator's ruling of 22:52): `--only` narrowed `lever-candidate` to the kept
   levers' needs, A.1's seven guard commands and the timer's two (`ts.timer`, `ts.suite-15`). The
   dropped levers' rows (`heap.*`, `level0_costs --only idle`, `ts.commit-process-spawn`) and the
   clean build (`cgu.build`: D64 records it, and the first window's H01 has it) were left out.
2. *The rounds as the set gives them*, a departure from D63 item 1's "at three rounds", which the
   integrator pre-registered at 23:07, before any reading: rule (ii) on this machine reads the
   session at the rounds as run. The kit's candidate set keeps each command's own rounds (the notes
   of P4.1: "whose set is unchanged"), so it ran five rounds on `interp`, the suites, `tx_costs` and
   `ts.suite-15` and three on the scaling rows and `ts.timer`. `interp`, the reference suite and
   the suites at 15 and 63 workers are the kept levers' target rows or price, which D63 keeps at
   five; `tx_costs` is the one guard-only row read at five.
3. *The holds planned by the kit's `plan` code over the narrowed set* (`plan_holds`; the command
   takes no `--only`). They were projected from the first window's 17 holds; the scaling rows,
   which that window did not run, came from WS-P4.1's Windows smoke runs, their `G.family_costs`
   split evenly by the kit's `SPLIT_FROM`. On the release machine the scaling's halves took 76.4 s
   (1 worker) and 61.2 s (15 workers) an invocation, so C03 was noted at about 48 to 51 minutes:
   under 57, no split (the integrator).
4. *Each hold followed without contact until its projected end* (the first window's departure 3).
   Three runs in their holds' last rounds ran while a poll reached the machine: C02's last
   `tx_costs` run and two reference-suite runs in C03. Each read below 1 % at its end.
5. *No `check.sh` on the release machine* (the integrator, 02:01). WS-P4.5's baseline held that
   machine overnight, so the slice ran no build or test there: `docs_check` ran, and the
   integrator runs `check.sh` at the merge.

*Findings*, none acted on (the slice measures only):

1. *The kit's even split of the scaling under-costs its one-worker half on this machine*
   (`plan`'s `SPLIT_FROM`). An invocation took 85.9 s on one worker and 64.9 s on 15, where the
   smoke's `G.family_costs` split evenly gave 72 s each; on the release machine the halves took
   76.4 and 61.2 s. C03 ran 50.0 minutes against 45.9 projected.
2. *The scaling bench repeats nothing*: a run of it read at the limit is kept marked, not repeated.
   The driver repeats only suite runs, and the bracketed benches their own timed runs. Four of the
   candidate's scaling runs in C03 were so kept, one reading 3.63 % after it. None of the scaling's
   rows lies near 1 + σ (0.93 to 1.05, σ 0.010 to 0.112).
3. *B.2's check does not cover the candidate's pair* (for the kit). The kit marks `cgu-all` and
   `cgu-interp` as one-unit pairs, not `candidate`, which is one unit too: its release profile is
   `cgu-all`'s. Here the seed moved `step::<Plain>` (1 344 to 128), so nothing changed. On a machine
   where the seed left it in place, the candidate's L1 would not be the `fn-32` build B.2 asks for.
4. *`keep` reads the candidate as a session of rows*. It has no family, so `keep` prints rule (ii)
   alone, "(i) not computed", and no probe or price. The slice computed `interp`'s mean, the probe
   and the suites' price with `keep`'s own functions, as WS-P4.4 did.
5. *The session's band-sized moves are the base's* (the first window's finding 3): `interp`'s
   `Plain` loop under both executors and `tx_costs`' Plain path from the base's L0, the slower one,
   and `tx_costs`' empty transaction outside from its L1. All lie within σ.
6. *`best`'s mask in group 1 once* (finding 7): the short probe's best-ranked processor ran in
   group 0 in C01 to C03 and in group 1 in C04 (5.04 GHz).

## Implementation notes of slice P4.2 (ADR-026, 2026-11-05)

Slice WS-P4.2 measured the round's levers on the release machine (F.2's row; C.3 under D63),
measuring only: no code changed. The numbers are in `crates/mt-conformance/benches/RESULTS.md`'s
section "The platform levers (ADR-026): the release machine". The run records stay in the slice's
scratch directory on the release machine (E): one `runs.jsonl` a hold, every bench's output and the
suites' results files beside them.

**What ran.** The base was K `1ce847dd`; the levers were `measure/cgu-all` 5e31e6b3,
`measure/cgu-interp` 879b8dd9, `measure/n3.1-d` 5b79cb93 (B.1 (d)) with `measure/n3.1-c` 7fde533f
(B.1 (c)) as the extra pair, and `measure/a13.1` 011e0b78. All twelve trees were built before the
first hold, 01:00 to 01:05 on 2026-11-05, by the plan's three no-op parts without the lock:
- the base's L0 is main's `manytalk` byte for byte (`0f84688a48795cbf…`, the driver's
  `--expect-default` at every part and hold);
- every image is main's (`469685d6…bfe8`);
- B.2's check moved `step::<Plain>` at both one-unit builds' L1 (`cgu-all` 1 924 to 68,
  `cgu-interp` 7 748 to 616), so every L1 is the reseeded build.

At the integrator's request a read-only check confirmed that the `heap-c` trees hold 7fde533f,
built as the base and `heap` were: the same release profile and flags, and every run's binary is
the prebuild's. Ten holds then measured under the Mac's lock, 373.2 minutes of it between 01:55
and 17:43, the longest 51.9 minutes, every command exiting 0, the floors 2.75 to 4.75 %:
- `lever-cgu`: H01a, H01b, H02a, H02b, H03;
- `lever-heap`: H04, H05, H06, H12;
- `lever-cache`: H09.

The worktree stayed at the kit's D63 commit 774f9929 throughout, and its driver is main's. `keep`
was run afterwards from main with slice WS-P4.1c's `keep` (one try a run, rows named by their
parameter cells).

**What `keep` reads on this machine** (data for WS-P4.4; RESULTS.md has every row):
- `cgu-all`: `interp`'s mean ρ₀ 0.956, ρ₁ 0.927, σ 0.033. (i) and (ii) hold; (iii) does not, its
  clean build at 2.11 times the base's, a price D64 records and does not check.
- `cgu-interp`: 0.963 and 0.954. (i) and (ii) hold, (ii) through `cgu-all` where D63 ran it alone;
  its clean build is at 1.70 times. The crate alone's share of the whole build's gain is 0.84 at
  L0 and 0.63 at L1.
- (d), read as pre-registered on 13:58: (ii) false, two rows above 1 + σ in H12, the reference suite
  1.015 / 1.000 (σ 0.013) and `tx_costs`' empty transaction inside 1.060 / 1.028 (σ 0.037). H06's
  three-round reading put four rows above it, every finished hold together three.
- (c): (ii) false, 63 rows above 1 + σ, its `interp` rows at 1.20 to 1.38 at both layouts.
- The cache: (i) false, its reference suite at 0.985 / 0.984 against min(0.98, 1 − σ) = 0.973;
  (ii) true on the rows H09 ran; its price is not measured.

**Departures**, each the integrator's ruling or the kit's rule, recorded in the slice's plan and
progress files:
1. *Four holds split by `--only`* (P3.4's rule, the plan's split as before). The slice's scratch
   wrapper re-projected each hold once, after its first round, from that round's own times, and
   stopped the driver at 57 minutes or more. H01 re-projected at 65.4 minutes (the plan's 47.6) and
   H07 at 58.7 (42.3). From their times, H02 (61) and H11 (about 65) were re-projected and split
   before they started. H01 and H02 became H01a, H01b, H02a and H02b; H07 and H11 became H07a,
   H07b, H11a and H11b, which were then skipped (departure 6).
2. *Attempts set aside, not read*:
   - H01's (stopped for its split);
   - three stopped as soon as a disturbance lasted: H03's first (DEVONthink's fetch service at a
     full core; a 15-worker run at twice its time), H03's fifth and H09's first (`mediaanalysisd`
     at about 3.2 cores);
   - one refused by its floor twice (H03's second, 9.76 and 9.59 %, nothing measured);
   - three waits that ran out without a quiet start: H03's third (four hours) and fourth (45
     minutes), and H12's first (45 minutes, Spotlight indexing at about three cores).

   H09's was restarted once on the slice's own, by the integrator's standing rule of 10:50.
3. *The start condition* tightened from P3.10's three quiet readings, by the integrator:
   - every reading below 5 % for 180 s from 05:22, against DEVONthink's fetch service, which paused
     for about a minute at a time and came back;
   - 60 s from 10:30, once the administrator had quit DEVONthink (09:40);
   - a floor refusal set aside and retried by the wrapper;
   - a start waiting more than 45 minutes taken to the integrator (from 09:42).
4. *H06 without the `heap-c` pair* (12:41). H04 had settled (c)'s rule (ii) here (30 rows above
   1 + σ at both layouts then), so (c) ran H04's and H05's rows only.
5. *H12 added* (13:58): (d)'s rows of the suites and `tx_costs`, measured again at five rounds by
   `--runs 5`, the base and (d) alone. The wrapper allowed `--runs` for this hold alone. The rule
   was fixed before the hold: (d)'s (ii) on those rows reads from H12 alone, with H06's three-round
   reading beside it, not combined, and no further measurement.
6. *The cache's holds skipped* (14:24). H09, which carries the cache's rule (i) row, ran ahead of
   the cache's other holds. Its reading (keep as it was then: 0.983 / 0.979 against 0.973) missed
   (i) at both layouts by more than 0.005, so H07a, H07b, H08, H10, H11a and H11b were skipped. The
   cache's (ii) on `interp`, `tx_costs` and the scaling on one worker, and its price (`level0_costs
   --only idle`), are not measured on this machine.
7. *The cache's contingency* (`measure/a13.1-addr`) did not run this round (15:59), and the
   window had no other holds.

**Findings**, for the integrator and WS-P4.4:
1. *The plan under-costs two kinds of command on this machine.* A one-executor `interp` command
   was costed at P4.1's share of 0.5 of the smoke's two-executor run, 45 to 64 s an invocation,
   where 65 to 78 s was measured. `level0_costs --only idle` was costed at 107 s an invocation,
   where 138 to 165 s was measured, its brackets repeating 4 to 8 of 10. The smoke ran without
   repeats, and a hold repeats what reads at the limit. So most holds ran 10 to 45 % over their
   projection, and four were split.
2. *This Mac's background decides the holds.*
   - DEVONthink's fetch service, the administrator's application, held 40 to 110 % of a core through
     the night: in four hours of readings the Mac stayed below 5 % for at most 12 s in a row.
   - Spotlight and `mediaanalysisd` (twice at about 3.2 cores) followed in the day.
   - In H01a and H02a 57 to 63 % of the bracketed runs were repeated (50 to 56 % kept marked), in
     H05, a quieter hour, 10 %.
   - Two attempts ran their 15-worker rows at twice their time beside one or three busy cores, and
     a third met `mediaanalysisd` again; all three were stopped.

   The integrator's start rule of 60 s, the driver's floor and its settle kept the measured holds'
   floors at 2.75 to 4.75 %.
3. *keep counted both tries of a repeated suite run*, the marked first try in the medians and the
   ranges (in H01b ρ moved by at most 0.004). Fixed by slice WS-P4.1c, whose `keep` this record
   reads. With one try a run σ narrows: the reference suite's in H12 from 0.021 to 0.013, which
   puts that row above 1 + σ for (d) in H12 (the reading above).
4. *keep read `level0_costs` idle's summary table under names holding a run's values* (the header
   `flag off, ms: median…`, an `ms` followed by a colon), so its rows never paired. The verdicts
   were unaffected, since the per-size table's rows pair. Fixed by WS-P4.1c with the others its
   notes list.
5. *B.1 (c) costs this machine 20 to 38 % on the guard rows at both layouts*: `Plain` 1.377 /
   1.380, `send` 1.331 / 1.280, the scaling rows about 1.2 to 1.3. (d) stays within 1 + σ on
   `interp` and the scaling, and on the suites and `tx_costs` reads as given above. Since the
   accessors are shared code (B.1's "macOS"), the tip chosen for Windows ships here too.
6. *The base's own layout move reaches 7.0 to 7.8 % on two rows* (`send` on one worker, `tx_costs`'
   empty transaction outside), close to the stack band's size. No build moved by the band's size
   at one layout alone (C.3's band watch over every hold), so no layout was named for a new seed.

*The integrator's check of WS-P4.3's minutes inside the holds* (that slice ran Python on the Mac
through the night, not told of the window). Eleven runs of the listed minutes lie more than 2 %
outside their configuration's other rounds on some row, the farthest by 12.7 % (`SmallInteger`, a
base run of H05). With and without those runs no rule's outcome moves: `cgu-all`'s mean is 0.956 /
0.927 against 0.957 / 0.928, and (d)'s and (c)'s rows above 1 + σ are the same. The table is in
RESULTS.md.

**What the slice changed.** RESULTS.md's section and these notes; no code, no default, no check.
This record stays Proposed.

## Implementation notes of slice P4.4 (ADR-026, 2026-11-05)

Slice WS-P4.4 stated the round's verdicts (F.2's row; A.1, A.2; the administrator's decisions D62 to
D65), documents only: no hold ran on either machine and no code changed. These notes cover its first
part, the levers' verdicts from both machines' records and the candidate. The second part comes
after the candidate's session on the administrator's Windows machine: it reads the candidate's guard
rows there (D63 item 1) and gives the final verdicts. The verdicts are in
`crates/mt-conformance/benches/RESULTS.md`, section "The platform levers (ADR-026): the verdicts".

**What was read.**
- This record whole: its decisions D62 to D64 and the notes of P4.1, P4.2 and P4.3.
- Both machines' sections of RESULTS.md, and the two measuring slices' progress files for C.3's
  band watch.
- `tools/platform_study.py`'s module documentation and `keep`'s code.
- `keep` itself, run from main 8765d89b over each reading's hold records, the attempts set aside
  left out:
  - the release machine: `lever-cgu` H01a, H01b, H02a, H02b and H03; `lever-heap` H04, H05 and
    H12 as pre-registered, then H06 alone, H12 alone and every finished hold; `lever-cache` H09;
  - the administrator's Windows machine: `lever-cgu` H01 to H03, `lever-heap` H04 to H10,
    `lever-timer-segment` H11 to H13 and `lever-cache` H14 to H17. These outputs equal, byte for
    byte, the ones WS-P4.3's section was made from.
- Where a ruling asks for a figure `keep` does not print, the slice computed it with `keep`'s own
  functions over the same records, in its scratch directory: `interp`'s geometric mean of the
  heap's builds against the base and against `zeroed-semispaces`, D62's switch against
  `zeroed-semispaces`, and the ranges per command.

**The rulings applied**, each recorded in the slice's progress file:
1. *D64 for the codegen unit* (the brief). (i) and (ii) were read for both forms and the clean
   build recorded, not checked. The whole build's form is kept; the crate alone does not take its
   place, since on neither machine does it gain as much at both layouts. The gain is read as 1 −
   `interp`'s mean, and both shares are stated: 0.84 / 0.63 on the release machine, 1.09 / 0.02 on
   the administrator's Windows machine. `cgu-interp`'s (ii) on the release machine's other guard
   rows is read through `cgu-all`'s (D63 item 2, `keep`'s proxy).
2. *D62's question 4 as the integrator reads it.* (c) missed V4's numbers on the rows it ran, 21 of
   its 35 above 1 + σ against `zeroed-semispaces`, so the path is (d). (d) missed them too, 83 of
   143. (d) also gained less than (c) against the base on the reference suite (0.910 / 0.898
   against 0.893 / 0.892), the brief's case for a message; the slice asked. The integrator's
   ruling of 22:25: the reading stands. Neither path is kept, so the case changes nothing, and the
   two paths' comparison is given as data: every difference lies within σ, so it ranks neither.
3. *The heap's verdict by option 1*, the integrator's announced default after the administrator's
   question of 17:49: not kept, (d)'s (ii) false on the release machine. The administrator confirmed
   it at 22:30, the decision D65: "I still confirm option 1 of P4.4". D65's section in this record
   is the integrator's.
4. *The pre-registered reading of 13:58.* (d)'s (ii) on the suites' and `tx_costs`' rows is read
   from H12 alone. H06 alone, with four rows above 1 + σ, and every finished hold, with three, are
   reported beside it.
5. *The cache* (14:24, 15:59). On the release machine its (ii) beyond H09's rows and its price
   were not measured, and the section says so; its contingency did not run.
6. *The stack band* (C.3). The moves the slices named are listed with WS-P4.2's finding 6 and the
   integrator's ruling of about 02:00 on the administrator's Windows machine (layout spread, not the
   band). None was measured again.
7. *The segment heap* (22:25): not kept, (ii) false on its target rows (departure 1).
8. *(c)'s cause* (22:33). The sentence the integrator first gave for it was replaced by the slice's
   (finding 1), at the integrator's word.

**Verified** (B.7's "to be verified by the slice": which processors carry `x86-64-v3`'s
instructions):
- *The instructions.* `rustc --print cfg --target x86_64-pc-windows-msvc -C
  target-cpu=x86-64-v3` (rustc 1.99.1), against the target's default, adds the target features
  `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `lzcnt` and `movbe`, and x86-64-v2's `popcnt`,
  `sse4.1`, `sse4.2`, `ssse3` and `xsave`. That is B.7's list (AVX2, BMI1, BMI2, FMA, MOVBE), with
  AVX, F16C and LZCNT beside it.
- *The processors.* The level came first with Intel's Haswell generation (2013) and AMD's
  Excavator microarchitecture (2015), and to Intel's Atom line with Gracemont (2021). Intel has
  gone on releasing Atom processors without AVX since: Parker Ridge (2022) and an Elkhart Lake
  variant (2023). Source: F. Weimer, "Exploring x86-64-v3 for Red Hat Enterprise Linux 10", Red Hat
  Developer, 2 January 2024,
  https://developers.redhat.com/articles/2024/01/02/exploring-x86-64-v3-red-hat-enterprise-linux-10.
- *Every Zen generation* carries the level: Wikipedia's "X86-64", its table of the
  microarchitecture levels, puts Zen to Zen 3 at v3 and Zen 4 on at v4, which contains v3
  (https://en.wikipedia.org/wiki/X86-64). getting-started's "every Ryzen" rests on it.

**Departures**:
1. *The segment heap's (ii)*, read on its own target rows in this part by the integrator's ruling
   of 22:25. The brief had it "pending the candidate's guard rows", written before these rows were
   read. Its `--only process` rows lie above 1 + σ, so it is not kept whatever the guard rows
   show. `keep`'s (ii) also counts the commit table's two creation rows, but they are not (ii)'s
   rows, since A.2 names only the small allocations there; the section gives them as data.
2. *The heap's remainder against `zeroed-semispaces`.* The `interp` rows and the reference suite
   are given row by row, the other target commands as ranges, each quantity once (a table's
   `ns per …` twins left out); the administrator's Windows machine's section has every row. D62's
   switch against `zeroed-semispaces`, which `keep` does not print, comes from `keep`'s own
   `ratio_row`.
3. *Documents written for levers kept pending.* WS-H's sentences (getting-started's Windows sleep,
   architecture's platform paragraph) and ADR-021 E.4 (c)'s amendment are written in this part,
   for levers kept pending the candidate's guard rows. Each is a commit of its own, to be merged
   with its lever. The second part reverts one should its lever not be kept in the end.
4. *B.7's recipe without B.3's manifest arguments*: the segment heap is not kept.
5. *No CHANGELOG line*: round-rules asks for one, but this slice's brief makes `README.md`,
   `docs/maintain/roadmap.md` and `CHANGELOG.md` the integrator's.

**Findings**:
1. *(c)'s loss on the release machine is not an acquire load.*
   - B.1 (c)'s text has every system pay one acquire load of the committed mark per object, "which
     every system pays — a plain load on x86-64". The brief's sentence ("B.1 has every system pay
     one acquire load per object for (c)") rested on that text.
   - N3.1's code does not bear it out. At `measure/n3.1-c`, 7fde533f, the diff from K (1ce847dd)
     adds no acquire, release or sequentially consistent access to `mt-heap`: its `SeqCst` lines
     are K's own accesses, pointed at the borrow. Off Windows `Words` is the zeroed box
     (`crates/mt-heap/src/space.rs`, `#[cfg(any(not(windows), feature = "zeroed-semispaces"))] mod
     words`, `type Words = Box<[AtomicU64]>`). `Space::words()` answers `&self.words`, and
     `position` reads the bump pointer `Relaxed`. The committed mark's acquire load is the Windows
     arm's alone (`mt-platform`'s `committed_words`).
   - So (c)'s 20 to 38 % on the release machine's guard rows (H04 and H05: 63 rows above 1 + σ)
     lies elsewhere in the accessors' shared code, which (c) reshaped to borrow once per operation.
     Nothing was measured for the cause.
   - A form of either path confined to `cfg(windows)` would leave the release machine's code as it
     is. B.1's text is the integrator's to amend.
2. *D62's switch leaves V4's remainder in place.* Under `--zeroed-semispaces`, (d)'s words are
   zeroed allocations, as V4's are. Yet `interp`'s mean reads 1.047 / 1.034 of V4's (σ 0.012) and
   the reference suite 1.134 / 1.081 (σ 0.026), about (d)'s own remainder (1.035 / 1.024; 1.121 /
   1.070). So the remainder does not come from the commit ahead of the carves. It lies on the
   access path, which the switch keeps, the arm's match per operation included (D62). Not traced.
3. *(d) beats V4 on the collector.* Its pause per MB live reads 0.78 to 0.87 of
   `zeroed-semispaces`' (every row below 1 − σ), `garbage` and its pauses 0.89 to 0.92. The
   remainder is in the mutator's loops and the suites.
4. *The segment heap prices its large allocations.* A zeroed 256 MiB `Vec`'s creation takes 14.8 /
   16.9 times the base's (12.3 against 182.0 µs at L0), the semispaces' creation 2.88 / 2.65
   times. The start of `manytalk run --image … --eval '0'` takes 3.3 to 4.6 % more (0.7 to 0.9 ms),
   while `manytalk --version`'s is unchanged. The image's load allocates large blocks: a likely
   cause, not traced.
5. *The cache's misses fall 4.9-fold, the suite's time 1.5 to 3.8 %.*
   - The reference suite's misses go from 3.42 to 3.48 million to 0.70 million, its evictions from
     3.25 to 3.30 million to 0.46 million (P4.1's counts; WS-A13.1's measuring build).
   - Its time falls only to 0.985 / 0.984 on the release machine and 0.962 / 0.990 on the
     administrator's Windows machine.
   - Under the flag, the idle rows lose 1.6 to 4.9 % at both layouts, while the flag-off rows lie
     within 1 + σ. Not traced.
6. *`keep` prints two rules D64 retired* (for the kit). Its (iii) for the codegen unit still prints
   A.2's twice the clean build ("not under twice"), and its "chosen" line E.4 (c)'s 80 % share.
   D64 retired both for the release build, and the section reports them as data.
7. *The candidate's session as defined.* `lever-candidate` runs every target row of the machine
   once and each price, beside the guard rows. It would also run the heap's, the segment heap's and
   the cache's target rows, which read nothing for this candidate. This is for the integrator's
   plan of that session.

**What the slice changed** (part one):
- RESULTS.md's verdicts section and these notes;
- ADR-021 E.4 (c)'s amendment;
- B.7's recipe in getting-started (a commit of its own);
- WS-H's sentences for the timer, a commit each: getting-started's Windows sleep and architecture's
  platform paragraph.

No code changed, and `Cargo.toml` is untouched: the profile line arrives with the lever's merge.
This record stays Proposed.

**Part two (2026-11-06): the candidate's guard rows and the final verdicts.** The integrator
resumed the slice at 02:02, after the candidate's session on the administrator's Windows machine:
slice WS-P4.3b's holds C01 to C04, 23:05 to 01:57, in the administrator's Windows machine's section
of RESULTS.md as "The candidate's session". Part one's seven commits were on main 997a25b1 (`git
cherry` marked all seven), so the slice's branch was rebased onto main and began there. The Mac was
in WS-P4.5's overnight baseline window, so no build, test or check.sh ran. Python read the records
twice, at 02:04 with the measuring lock free: `keep` once over C01 to C04, and once the slice's
scratch reading with `keep`'s own functions.

- *What was read.* `keep` from main 997a25b1, whose `tools/platform_study.py` is 8765d89b's, over
  C01 to C04. All 140 rows pair across the four configurations, and none lies above 1 + σ on the
  nine commands. The slice's numbers are WS-P4.3b's: `interp`'s mean 0.990 / 0.991 (σ 0.012), the
  reference suite 0.965 / 0.995 (σ 0.019), the timer's price 0.969 / 0.984 and 0.979 / 0.990, and
  the probe at 1.995 / 1.995 and 2.000 / 2.000 ms a sleep. WS-P4.3's `band.py` over the slice's own
  `keep` output lists the band-sized moves WS-P4.3b named, the same rows.
- *The rulings applied.* D63 item 1: the guard rows are read in the candidate's session. None lies
  above 1 + σ, so no lever was named and none measured apart. The integrator's pre-registered
  reading of 23:07: (ii) reads the session at the rounds as run, five for `interp`, the suites and
  `tx_costs`, three for the scaling rows and the timer's section.
- *The final verdicts.*
  - One codegen unit in the whole build's form is kept: (i) on the release machine; (ii) on both
    machines, the administrator's Windows machine's guard rows in the candidate's session; its price
    recorded (D64).
  - The timer is kept: (i), (ii) and (iii) on the administrator's Windows machine, the one machine
    it ships to.
  - The heap's access path (D65), the segment heap and the method cache stay not kept, as in part
    one.
- *The kept levers' sentences on main* (getting-started's Windows sleep, architecture's platform
  paragraph, ADR-021 E.4 (c)'s amendment) were checked against the final numbers. None is
  contradicted: a 1 ms sleep lasted 1.995 to 2.000 ms in the candidate's session, and `interp`'s
  mean read 0.990 / 0.991 there beside the lever's own 0.989 / 0.989. So none changed. In the
  verdicts section the profile lines' sentence now reads in the past tense: they came with the
  lever's merge.
- *Departures*: none from the brief's second part.

**Findings, part two**:

8. *`keep` reads the candidate as a session of rows* (for the kit). The name `candidate` belongs to
   no lever family, so `keep` gives it (ii) alone: no `interp` mean, no price and no probe. The
   slice computed those three with `keep`'s own functions (`mean_row`, `ratio_row`), as P4.3b did.
9. *The candidate's rows agree with the levers' own sessions*:
   - `interp`'s mean reads 0.990 / 0.991 against the whole build's 0.989 / 0.989.
   - The reference suite reads 0.965 / 0.995 against 0.978 / 0.980. The timer does not run under
     `manytalk test`'s virtual clock, so this is the codegen unit alone. Over the two layouts the
     mean is the same, 0.980 against 0.979, and the split between them lies within σ.
   - The probe reads the timer's own 1.995 to 2.000 ms.
   - The pair shows nothing that its parts did not show apart (data).

**What the slice changed** (part two): the verdicts section of RESULTS.md (the candidate's guard
rows, the final verdicts, the candidate's part) and this addendum; no code and no other document.
This record stays Proposed.

## Implementation notes of slice P4.5 (ADR-026, 2026-11-06)

Slice WS-P4.5 measured ManyTalk 0.2.1's §34.4 baseline on the release machine (F.2's row; C.2, C.3
and D (a); the administrator's decisions D62 to D65), measuring only: no code changed. The numbers
are in `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.2.1: the §34.4 baseline
(release candidate 997a25b1)", the section `tools/baseline_check.py` reads from now on. The run
records stay in the slice's scratch directory on the release machine (E): a JSON line a try, every
output beside it.

**What ran.** The candidate was main 997a25b1, pushed at 02:01 on 2026-11-06: the version 0.2.1 and
the kept levers, one codegen unit for the whole build (48f80873; the optimised profile 153b8a9b) and
the Windows timer (7a1f8e59), which changes nothing on macOS.
- *The builds* (02:13 to 02:15, under the lock): `tools/platform_study.py seed --build base=997a25b1
  --max 1`, then in its two trees the benches, the image and the fault-injection build at each
  layout's flags, L0's measuring build `barrier-stats` beside them, and e4b4bfb as C.1's base.
  B.2's check: the seed moves `step::<Plain>` from page offset 8 636 to 5 772 (`send_at::<Plain>`
  stays at 2 880), so L1 is the reseeded build `-C metadata=placement-1`, not `fn-32`. L0's
  `manytalk` is `096a6a30…` (5 063 408 bytes), L1's `49349ff0…` (5 062 992); both build the image
  `d9f88bba…fe724`.
- *A smoke run* (02:19 to 02:43, `--quick`, data only) of every command under the lock, the last
  hold's reduced to its L0 commands and the counts: every command exited 0.
- *The plan* went to the integrator at 02:40 (four holds, 132.6 projected minutes) and was approved
  at 02:42, with the departure below as its condition.
- *The holds*, each run by the slice's scratch `hold.py` under the Mac's lock: 60 s of readings
  below 5 % before the lock, the floor of ten readings, a 60 s settle guard before each command, a
  marked command run again once. Every command of every hold exited 0.
  - H1, 02:48:18 to 03:11:26 (23.1 minutes, projected 32.7; floor 2.65 %): the checks' doits, C.1's
    `Plain` loop at three sizes, `tx_costs`, `tm_costs`, `commit_clock`.
  - H2, 03:16:34 to 03:41:50 (25.3, projected 35.0; 2.64 %): `family_costs` with `scaling --warm`,
    the futures demo.
  - H3, 03:43:28 to 04:22:36 (39.1, projected 29.2; 2.69 %): `sched_costs`. The horizon took
    607.6 s at L1 and 992.5 s at L0 against 330 projected, where the smoke's one pass had taken
    238 s.
  - H4, 04:39:35 to 05:07:23 (27.8, projected 35.7; 2.93 %): `gc_costs`, the soak's wall time, E.4
    (a)'s counts. Its first attempt was void (departure 7).
  - Kept marked after their two tries: `commit_clock@L1` in H1 (its cells' sections, closing
    readings of 8.4 and 7.7 %, then an opening reading of 8.0 % and a closing one of 8.1 %) and
    `gc-serial@L1` in H4 (closing readings of 12.8 and 6.1 %). Both read their L0 siblings' numbers
    within a few per cent.

**The checks** (D39, D46; C.2: `L0 (L1)`, the `reshuffle` column reported, never checked), as
`baseline_check.py` reads them: G.5's 10 µs bodies outside a transaction **9.76×** (9.42×) against
8×, Q.2's 100 µs bodies inside one transaction **8.72×** (8.94×) against 7×, D38's row **5.52×**
(5.50×) against 5×; warm 10.85× (10.58×), 8.85× (9.04×) and 5.77× (5.59×). At 1 280 and 2 560
bytes of environment every check holds at both layouts. `tools/baseline_check.py` is green against
the section, with and without `--with-benches` (its rerun of `family_costs --only scaling` from a
quiet machine at 05:18: 9.55×, 8.72× and 5.28×).

**Departures**, each the integrator's ruling or this slice's, recorded in its plan and progress
files:
1. *L0 and L1 alternate run by run only where a bench alternates builds itself*, and in the checks'
   doits: `tx_costs`' `plain`, `rollback,detection,failures` and `g5`, `sched_costs`' `strings`
   and `subdivisions`. Every other command ran one invocation per layout at P2.3's own `--runs`,
   back to back, the pair's order reversed from one command to the next (the integrator's ruling
   of 02:42), where C.2 and ADR-021 E.3's amendment ask for L0 and L1 alternating run by run. The
   reason: P2.3's commands and the gate's re-measure run one invocation each, so L0 stays
   comparable with 0.2.0's section. On those rows the reshuffle is a back-to-back pair's, not a
   run-by-run alternation's: the session's drift between the two invocations enters it.
2. *No warm rule* (ADR-025 H.2's `--warm-ms`), as P2.3 and the gate's step 5 measure; the checks'
   `warm` column is `family_costs --only scaling --warm`'s, as before (the integrator, 02:42).
3. *No 0.2.0 binary beside the candidate*: 0.2.0's numbers are the recorded ones, P2.3's section and
   its re-checks; WS-P4.2's section has the levers' controlled comparison (the integrator, 02:42).
4. *Beside P2.3's list*, `tx_costs --only failures` once more over L1's own fault-injection build,
   for the reserved failure's row at L1. *Left out of it*, P2.1's separate `members` alternation.
5. *E.4 (a)'s counts at L0 alone*: a code layout changes no count.
6. *The flag-on sibling section* (`level0_costs`, P2.3's pass 3) not run, by the integrator's ruling
   of 02:42. At one layout it took three holds, about 121 minutes of the lock; at two layouts, the
   bench alternating both builds, it would take about five holds, some four hours.
7. *A void hold, the quiet rule's one restart on the slice's own* (the brief's rule): H4's first
   attempt, 04:23:43 to 04:35:17 (11.6 minutes). A burst at about 25 % (`corespotlightd`, `deleted`,
   `duetexpertd`, the file provider) ran `gc-serial@L1`'s settle guard out at 04:32. Then
   `knowledgeconstructiond` at a full core (8.1 %) ran `gc-serial@L0`'s out at 04:35. Two in a row
   are the wrapper's rule for a lasting disturbance. The attempt's records were set aside and appear
   in no table; the hold ran again whole from 04:39:35, after 4.3 minutes of readings.
8. *A diagnostic run after the holds* (data, under the lock, 05:10): the soak selection's
   WeakReferencesTest alone, composed as `gc_costs --only soak` composes it, on three builds
   (finding 5).

**Findings**, for the integrator and the release's documents:
1. *One codegen unit's gain on the interpreter, in the baseline*. C.1's `Plain` loop runs 15.4 to
   16.6 % below e4b4bfb at L0 (15.8 to 15.9 % at L1), where 0.2.0's candidate read 10.9 to 11.8 %.
   Through e4b4bfb (each session's candidate over its own e4b4bfb), L0 takes 0.936 to 0.955 of
   0.2.0's candidate's time. The checks' inline loops and the owned loops run 4 to 7 % faster and
   most image-level rows a few per cent; the non-ASCII strings' scans read 0.2.0's but one row
   (`size` over 1 024 characters, 11 % dearer at L0, 2 % at L1). The binary is a megabyte smaller
   (5 063 408 against 6 070 560 bytes).
2. *The checks, like with like*. The G.5 row reads 9.76× against 0.2.0's 10.28× in the scaling
   bench, whose figure the check reads; the same doit reads 9.89× against 9.67× in the checks'
   runner. The runner's inline loop reads 890 ms against P2.3's 938 (−5.1 %), the bench's 888
   against 987 (−10.0 %). In P2.3's session the bench's inline loop ran 5 % slower than the
   runner's; in this one they read alike. That much of the bench's drop is the bench's. Why the gap
   closed, the records do not show. D38's row stays 0.52 above its check.
3. *Some in-process bookkeeping rows moved both ways*, at both layouts alike: an establishment's 256
   verdict entries 434 ns against 258, its 256 reads 1 785 against 1 608, a relabel 45 against 33
   ns; its 256 redo entries 962 against 1 092. Nanoseconds an entry at the TM's level; no
   image-level row moved with them. Not traced.
4. *An attempt's begin and read-only commit* (`tm_costs`) reads 6.96 / 6.06 / 5.15 ns on a cell, a
   binding and a stripe at L0 (5.77 / 6.13 / 5.17 at L1) against 0.2.0's 5.26 / 5.09 / 5.06, while
   an empty transaction at the image level costs 0.81 µs against 0.85. Not located. The cell's
   read-version extension at a read set of 64 reads 269.3 ns at L0 (193.1 at L1) against 0.2.0's
   candidate's 125.4, within the 125 to 309 ns the row has read across RESULTS.md's sections.
5. *A kit finding for a later round, data only: the soak selection composed one run a class.*
   `manytalk run` gives a run 200 000 000 interpreter steps (`session::STEP_BUDGET`). The horizon's
   composition runs a class's tests three passes in one run, `gc_costs`' soak one pass. Against
   P2.3's, where its records have them:
   - ActorDiagnosticsTest (the 2nd class) answered at L0 and ended at an unhandled `TestFailure` at
     L1, as 0.2.0's candidate's run ended;
   - TaskSchedulingTest (the 107th) spent the budget at both layouts, as in every pass since pass 1;
   - WeakReferencesTest (the 119th) answered at L0 and spent the budget at L1, where 0.2.0's
     candidate's run counted it. The horizon's passes took 116.9 s of tests at L0 against 9.5 at
     L1, where it went uncounted. `gc_costs`' soak pass took 23.75 / 24.07 s of tests against
     0.2.0's 6.13, its pauses' share 4.3 % against 10.8 %, not comparable.
   - The diagnostic run (departure 8) spent the budget on the candidate's L0 in 11.1 s, on the
     round's base K's L0 (16 units, WS-P4.2's tree) in 9.1 s and on K's `cgu-all` in 4.9 s: 0.2.0's
     runtime does it too, and the corpus is 0.2.0's but for the version's two files.
   - `scripts/stage6-gate.sh`'s soak selection selects the class: its filters open with `--filter
     Conformance-`, and the class lives in `Conformance-Execution`. So the release gate's soak meets
     it; the soak runs each test seed by seed and passes it (here 993 tests, 902 passing and 91
     skipped over 100 seeds at each layout).
6. *The plan's estimates*. H1, H2 and H4 ran under their projections, H3 over it by the horizon
   (above). No hold came near the 60-minute bound.
7. *This Mac's background at night*: Spotlight (`corespotlightd`, `spotlightknowledged`), the
   address book's sync, `searchpartyd`, the file provider, `deleted` and, from 04:34,
   `knowledgeconstructiond` at a full core came and went; DEVONthink stayed off. The 60 s start rule
   took 5.2, 5.1, 1.6 and 4.3 minutes of readings for H1 to H4 (1.1 for H4's void first attempt).

**What the slice changed.** RESULTS.md's section and these notes; no code, no default, no check.
This record stays Proposed.

## Verification at the release (integrator, 2026-11-06)

Main eccfd2cb, pushed, on the release machine (Mac16,6: 12 performance and 4 efficiency cores, the
machine of ADR-021 E.6, whose checks bind by D39) and on the administrator's x86_64 Windows machine
(ADR-024, D52). Its code is the release candidate's, 997a25b1: every commit after it changes
documents alone, and `tools/baseline_check.py` finds no measured file changed since. It holds,
since 0.2.0's tag (7f80d796), the merges of:
- the platform study (ADR-025, measuring only): ADR-025 merged Proposed (fd0bcabd), D55, WS-P3.1,
  WS-P3.4, WS-P3.3, WS-P3.2, WS-P3.5 and a serve test's wait (20150583); the amendment
  "placement" (b5791519) with D58 and D59, WS-P3.7, WS-P3.10, WS-P3.8, WS-P3.9 and WS-P3.11
  (e3e116b8); D60 and D61 (1ae1b3ee);
- this round: this record (8851c996), D62 (f78360e5), WS-P4.1 (1ce847dd) with D63 and its two
  follow-ups (0b883ad2, 24b572fb), D64, WS-P4.3 (ba39ea07), WS-P4.2 (8765d89b), D65 (284fc246),
  WS-P4.4's verdicts (de2e2fa9), WS-H3.1's version 0.2.1 (aa6e7aaf), the two kept levers — one
  codegen unit in the whole build (48f80873) and the timer thread, WS-N3.2 (7a1f8e59) —, the
  timer's documents (997a25b1, the release candidate), WS-P4.3's session on the candidate
  (c73fba70), WS-P4.4's final verdicts (8b9612a8), WS-P4.5's baseline on the candidate (96f91df9)
  and the CHANGELOG's cut (eccfd2cb).

D (a)'s release is met:
- **ADR-024 D.4's run without the ARMv8.1 atomics** (point 5) on eccfd2cb, 2026-11-06 from 06:32
  to 06:40 under the measuring lock, with Rust 1.99.1: `RUSTFLAGS="-C target-feature=-lse,-rcpc"`
  in a target directory of its own over a `git archive` of the commit, as WS-N1.1 ran it (ADR-024's
  notes of N1.1 and N1.3). Every step passed:
  - the instructions, counted in the release binary by `otool`: `ldaxr` 481, `stlxr` 1 713,
    `casal` 20 and `ldaddal` 1 — the last two the precompiled standard library's (point 8) —,
    where the default build of the same archive has 0, 0, 316 and 101 (WS-N1.1's run at 1ca220c:
    509, 2 263, 20 and 1 against 0, 0, 336 and 99);
  - `cargo test --workspace --release`: 1 197 passed, 5 ignored, none failed;
  - the image byte for byte the default build's (SHA-256 `d9f88bba…6fe724`);
  - both suites, 1 817 tests each, 1 726 passed and 91 skipped;
  - `Conformance-LevelZero` under `--level0`, 47 of 47 under each executor;
  - the stage-6 soak's selection over parallel seeds 1 to 100 (15 workers, `--test-budget 100`):
    993 tests, 902 passed, 91 skipped, none failed, in 220 s.

  0.2.0's close recorded no such run on its candidate; WS-N1.1's was the only one before this.
- **The release gate on the release machine.** `scripts/release-gate.sh --seeds 1000
  --with-benches` (`MT_MEASURING_LOCK` the session's lock) passed every step on eccfd2cb in 3 h
  11 min: step 0 the binaries and a fresh image; step 1 the stage-6 gate in 5 219 s — the soak's
  993 tests, 902 passing and 91 skipped, over parallel seeds 1..1000 on 15 workers in 3 450 s, the
  fault-injection soak's 234 tests in 247 s, the Rust rows, the exit tests, the model check, the
  interleavings and the plans: stage gate 5 with all 240 rows, stage gate 6 with all 290, every
  test over 1000 seeds —; step 1b the stage-7 gate in 4 605 s — the differential check of 3 259
  test outcomes, 65 pass traces and 400 workload runs, none disagreeing with the reference executor
  without the flag, the soak under `--level0` (993 tests, 949 passing and 44 skipped, in 4 089 s),
  its fault-injection soak (234 tests in 255 s), the collector's stress and one worker under the
  flag, and stage gate 7 with all 292 rows of stages 1 to 7 —; step 2 the fixpoint (6 964 methods,
  7 861 blocks, 0 differences, 18 s); step 3 the statement under both executors, with and without
  `--level0`; step 4 the thirteen browser legs (98 s, thirteen throw-away servers, each stopped by
  its `stop` line with status 0); step 5 the baseline, WS-P4.5's section on the candidate with its
  three checks at L0 (9.76×, 8.72× and 5.52× cold, 10.85×, 8.85× and 5.77× warm, the reshuffle's
  9.42×, 8.94× and 5.50× beside them, reported), the bench's rerun reading 9.56×, 8.73× and 5.59×;
  step 6 the clean-machine quickstart (73 s); step 7 `scripts/check.sh` (1 168 s); step 8 the
  version, 0.2.1; step 9 the archive (9 316 666 bytes, its smoke test passing). No log held a
  session token.
- **The release gate on the administrator's machine** (ADR-024's "verified", D52): a `git clone` of
  a bundle of eccfd2cb into a fresh work directory, then `scripts/release-gate.sh --seeds 1000` at
  63 workers and 47 test threads, with Rust 1.99.1, in 5 h 06 min (0.2.0's run: 5 h 47 min). Every
  step passed on the first run: step 1 the stage-6 gate in 8 393 s (0.2.0's: 9 556 s), the soak's
  993 tests over parallel seeds 1..1000 in 6 303 s, all 240 rows of stages 1 to 5 and all 290 of
  stages 1 to 6; step 1b the stage-7 gate in 8 259 s (9 127 s), its differential check of 3 259 test
  outcomes, 65 traces and 400 workload runs disagreeing nowhere, the soak under `--level0` in 7 287
  s and all 292 rows; step 2 the fixpoint at 0 differences; step 3 the statement; step 4 the
  thirteen browser legs (130 s), none logging a console error; step 5 the baseline's three checks
  read as information, not the release machine's (D39), without the bench's rerun of
  `--with-benches`, which 0.2.0's run had; step 6 the quickstart; step 7 `scripts/check.sh` (1 385
  s); step 8 the version, 0.2.1; step 9 the archive `manytalk-0.2.1-windows-x86_64.zip` (9 736 946
  bytes, its smoke test passing). No log held a session token, and no process of the run was left.
- **The suite.** 1817 SUnit tests, 1726 passing and 91 skipped, under each executor; 1773 passing
  and 44 skipped with `--level0`; a fresh image of 580 classes and 6 964 methods (runtime layout
  version 10), 12 810 912 bytes, its SHA-256 on both machines, as in D.4's run,
  d9f88bbadba889b36f2a14166f3cee6470f14dda3449731a45bb2ee2d96fe724.
- **The archives** (D (a); ADR-024 E): `manytalk-0.2.1-macos-arm64.tar.gz` and
  `manytalk-0.2.1-windows-x86_64.zip`, each with its `.sha256`, which replace 0.2.0's as the
  supported series' (D45); the tag's archives are built again on the tagged commit, since they
  carry the documents this acceptance changes.

The administrator's decisions at the release (D67; the administrator, 2026-11-06: "Accept and
release"):

1. **This record** accepted as built, with the departures in its slices' notes and the amendments
   made at the merges — ADR-024's (B.8's timer thread, D52's list), ADR-007's (`mt-platform`'s
   timer), ADR-011's (the note on sleeps) and ADR-021's (E.2, E.3 and E.4 (c)) —; 0.2.1 released:
   the integrator tags the release commit `v0.2.1` and attaches both archives and their `.sha256`
   to it in the repository (`CONTRIBUTING.md`, "The release").
2. **The round's worktrees**: the slice worktrees of the platform levers removed, with the slice
   branches merged into main, once the tag and the archives are out; the branches not merged —
   the heap's path and D62's switch (D66), the levers not kept, the measured commits the records
   cite — kept in the integrator's clone.
3. **The administrator's machine**: the work directories of the round's slices and of the gate's run
   there, their toolchain overrides and the share's transfer folders removed by the integrator once
   the Windows archive of the tag is built.

Follow-ups recorded in the notes, none needed for 0.2.1:
- D62's switch and a Windows-only form of the heap's access path (D65, D66), from WS-N3.1's
  branches; thin LTO for the release build (D64, item 3).
- The kit (WS-P4.3's and WS-P4.5's findings): `plan`'s even split under-costs the scaling bench's
  one-worker half; the scaling bench repeats nothing; B.2's check of the first 32 functions does not
  cover the candidate's one-unit pair; `keep` has no family for the candidate; `manytalk run`'s
  step budget of 200 M ends `WeakReferencesTest` in the composition of one run per class, on
  0.2.0's runtime too, where the gate's soak, seed by seed, passes it; why the gap between the
  scaling bench's inline loop and its doit, 5 % in 0.2.0's session, closed in this one is not known
  (WS-P4.5's notes).

*Pointer (ADR-027 F; slice WS-P5.4, 2026-11-07):* these follow-ups are ADR-027's — the heap's path
for Windows alone and D62's switch (its B.1, B.2), thin LTO with fat LTO beside it (B.3; D70), the
kit's findings (C) —, their verdicts in `RESULTS.md`'s section "The levers' follow-ups (ADR-027):
the verdicts": the heap's form for Windows alone and the switch kept, neither LTO form.

## Amendment (ADR-028: the follow-ups placed, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) places "Verification at the release"'s
follow-ups (its M rows 4a to 4f): none is left of this record's own — ADR-027 B.1–B.3 and C.1–C.6
answered every one (the heap's path and D62's switch, thin and fat LTO, the kit's six findings) —,
their remainders being ADR-028 M rows 4a to 4e (ADR-027's amendment); the two-layout rule of C.1
binds M9's measurements (ADR-028 L.3).

*Slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* nothing changed here; the slice
measured the `Plain` loop at L0 only, WS-P6.1 measuring both layouts.

## B.5 as amended for 0.7.0 (D153, 2026-11-27)

The administrator's decision D153 (2026-11-27 11:42) takes B.5's cache into 0.7.0. 0.6.0's slice
WS-PL1 had found that the `Plain` loop of `tx_costs` lost about 13 % at `--gc-frozen-code on` to
two of its keys sharing one slot of the direct-mapped cache, `OrderedCollection>>removeFirst` and
the `isEmpty` it sends, once the region had moved every Symbol (D152; ADR-033's notes of WS-PL1).
D153: two keys that share an index no longer evict each other, and hits do not depend on where the
collector or the region places selectors.

- **What changes in B.5.** A.2's 2 % threshold on the reference suite no longer decides: the cache
  ships. Its prices still hold, read against the base at L0 and L1 (C.1; ADR-028 L.3):
  `level0_costs --only idle` within 1 + σ, and 0.2.1's idle-row loss under the flag (the outcome's
  finding 5) traced and removed or shown absent; the `interp` rows under both executors and
  `tx_costs`' `Plain` path within 1 + σ of the base at `on` and at `off`, or better; the `Plain`
  loop at `on` within 1 + σ of `off`; the reference suite at the reference executor and at
  15 workers not above 1 + σ; at most 64 KiB of entries a worker, restricted Level 0's arrays
  reported beside them. A price not met goes back to the administrator (D153).
- **The choice is made by counts on today's image first.** B.5's rule is applied again, over the
  same candidates, to 0.6.0's image at `on` and at `off` and under several virtual layouts, to show
  that the choice does not follow addresses (slice WS-SC1's notes below).
- **What stays.** The epoch's stamp, `clear` and the emptying at every collection are unchanged.
  Not emptying the cache for entries whose selector and method lie in the frozen code region is
  J0's to weigh (ADR-033 H.7), not this amendment's.
- **The files** are B.5's, with `crates/manytalk/src/placement.rs` (the simulations need no heap
  attached once the real cache reads the hash) and `mt-process`'s `Level0Issue` documentation.

## Implementation notes of slice WS-SC1 (ADR-026 B.5 as amended for 0.7.0, D153; 2026-11-27)

Slice WS-SC1 built B.5's cache for 0.7.0 on main 95ff2b6a, ported from 0.2.1's `ws-a13.1` (read,
not merged: three weeks and four releases behind): **1 024 sets × 2 ways, the selector's
identity-hash index, LRU**, B.5's rule's answer again on today's image. Branch `ws-sc1`.

**The counts first** (the release machine, 2026-11-27 11:57 to 12:20, under the measuring lock, no
quiet wait; the measuring build `placement` of main 95ff2b6a, `MT_CACHE_SIMS=on`, B.5's twenty
simulations beside the real cache; image `ef53c881…`, 0.6.0's kernel). Five placements: `--gc-
frozen-code off` under the virtual shifts `shift=00`, `01`, `03` and `05` (`MT_PLACEMENT`; the
image opened 0, 8, 24 and 40 bytes above the default base), and `on` (the region needs the default
base, ADR-033 G.2). Each placement ran the reference suite twice and the eight `interp` doits
(platform_costs' verbatim; `Plain` is `tx_costs`' `Plain` loop verbatim) under the reference
executor and on one worker; no lookup was unhashed. The reference suite's misses, millions, over
the eight runs at `off` and the two at `on`, with each candidate's range over all ten:

| candidate | entries a worker | misses, `off` | misses, `on` | evictions, `off` | evictions, `on` | range |
|---|---:|---:|---:|---:|---:|---:|
| address, 1 024 × 1 (0.6.0's) | 32 KiB | 8.49–12.74 | 6.46–6.47 | 7.38–11.64 | 5.35–5.36 | 97.1 % |
| address, 512 × 2, LRU | 32 KiB | 2.68–3.00 | 2.60 | 1.45–1.77 | 1.37 | 15.2 % |
| address, 1 024 × 2, LRU | 64 KiB | 1.93–2.12 | 2.00 | 0.50–0.70 | 0.56 | 9.9 % |
| address, 1 024 × 2, LRF | 64 KiB | 1.98–2.21 | 2.06 | 0.56–0.78 | 0.62 | 11.4 % |
| address, 2 048 × 1 | 64 KiB | 4.54–5.77 | 4.40–4.41 | 3.25–4.47 | 3.11 | 31.0 % |
| identity, 1 024 × 1 | 32 KiB | 5.33–5.36 | 5.36 | 4.23–4.26 | 4.26 | 0.7 % |
| identity, 512 × 2, LRU | 32 KiB | 2.84–2.85 | 2.85 | 1.63 | 1.62 | 0.2 % |
| **identity, 1 024 × 2, LRU** | 64 KiB | **1.90–1.91** | **1.91** | 0.48–0.49 | 0.48 | **0.3 %** |
| identity, 1 024 × 2, LRF | 64 KiB | 1.95–1.96 | 1.96 | 0.54 | 0.54 | 0.3 % |
| identity, 2 048 × 1 | 64 KiB | 3.29–3.30 | 3.30 | 1.99–2.00 | 1.99 | 0.3 % |

Every run made 616.6 to 618.9 million lookups (0.4 %); the real cache counted what `addr-1024x1`
simulates, run by run. Beyond 64 KiB, 2 048 × 2 and 1 024 × 4 under LRU miss 1.68 to 1.75 and 1.61
million under either index.

- **B.5's rule, run by run, gives the same answer in all ten runs**: the fewest misses within
  64 KiB are identity 1 024 × 2's under LRU (1.902 to 1.908 million); within 10 % of them lie the
  1 024 × 2 candidates alone, so the geometry is 1 024 × 2; there the identity index misses 0.897
  to 0.986 times the address index's — fewer, where 0.2.1's counts read 1.021 —, so the identity
  index; and the least recently filled way misses 1.027 to 1.028 times the least recently used's,
  above 2 %, so LRU. The suite's misses fall 3.4- to 6.7-fold against 0.6.0's cache.
- **The choice does not follow addresses.** Every identity-indexed candidate's misses lie within
  0.2 to 0.7 % over the ten runs, the suite's lookups' own variation, while the address index's
  move by 10 to 97 % between runs and placements — between two runs at one placement too
  (`shift=01`: 8.49 and 12.74 million), since the selectors the suite interns lie where the
  collector last copied them. In the doits the identity index's misses and evictions are equal at
  all five placements wherever the runs collected equally often (every doit under the reference
  executor at `off`, and `loop`, `send`, `SmallInteger`, `Float` and `Plain` at both settings);
  the address index's differ between the shifts in every doit.
- **The `Plain` loop**: 68 misses under every two-way candidate at all five placements. One way
  fails it under both indexes: the address index at `on` only (2 000 046 misses, WS-PL1's count),
  the identity index at every placement (2 000 047 at 1 024 × 1, as WS-P4.1 found in 0.2.1, and at
  2 048 × 1) — a direct-mapped cache's hazard that the identity index makes the same everywhere,
  and two ways cure.

**What was built** (commits b604b6dd, 30c0cd6e, b61b203e; the measured candidate is b61b203e).

- `MethodCache` (`send.rs`) as 0.2.1's: `CACHE_SETS` 1 024, `CACHE_WAYS` 2, `CACHE_SLOTS` 2 048
  (set `s` holds slots `2s` and `2s + 1`); `CacheSet`, `#[repr(C, align(64))]`, two
  `Option<CacheEntry>` of 32 bytes in one 64-byte line (the M4's lines are 128 bytes: two sets a
  line); `sets: Box<[CacheSet; 1024]>`; `lru: [u64; 16]`, one bit a set naming its least recently
  used way. The key is `selector_key(heap, selector)`, `#[inline(always)]`: the selector's identity
  hash, `heap.ident_hash`, zero-extended, or for a selector that is no reference its bits over 8;
  `set_of(class, key)` is `(h >> 40) & 1023` of 0.6.0's mix with the key in place of the address,
  the simulation's bit for bit. `get` compares the first way's tags (class, selector, epoch), then
  the second's, and answers the method, the resolved primitive and the slot; on a hit `touch`
  writes the set's bit only when it named the way hit, so a loop whose keys keep to one way of each
  set writes nothing (two keys of one set used in turn write it at every hit). `put` takes
  the first empty way — never filled since the last clear, or another epoch's entry — else the way
  the bit names, and answers the slot. The epoch, `clear` and the emptying at every collection are
  0.6.0's; a clear leaves the bits, which matter only once both ways hold the epoch's entries again.
- **The miss path out of line**: `lookup_cached` and `lookup_cached_at` keep the hit inline and
  call `Interpreter::lookup_fill` (`#[cold]`, `#[inline(never)]`) for the method dictionaries'
  walk, the primitive's resolution and the fill, `gc-census`'s guard with them. On the release
  build (aarch64) `lookup_cached` is 812 bytes where 0.6.0's is 620, `lookup_cached_at` 848 where
  640, `lookup_fill` 580 in the cold section; `send_at::<Plain>` (1 344 bytes) and
  `send_at::<Level0>` (2 232) are 0.6.0's sizes, and both still call their lookup out of line.
- **Restricted Level 0's arrays per slot**, as B.5 and ADR-022 B.1 as amended say: `level0`,
  `level0_record` and `level0-bound`'s `level0_no_record`, `CACHE_SLOTS` each, a slot's reset at
  its fill, all at every clear and at the predictor's reset (`level0_forget`);
  `SendKey.cache_set` and `Level0Issue::cache_index` carry the set; `level0_follow(set, class,
  method, epoch, record, suppressed)` finds the method's way by its class, method and epoch;
  `level0_consider`'s suppression, `level0_refused` (which gains the class) and `level0_learn`
  call it with the set.
- **The measuring build `placement`**: `CountingCache::get` and `put` take the key and answer the
  slot; an eviction is a fill of a set whose two ways both hold the epoch's entries; the
  simulations read the identity hash from the real cache's key (`Sims::ident`), so
  `attach_heap` and `manytalk`'s call of it are gone; `ident-1024x2-lru` counts what the cache
  counts (the test `the_shipped_geometry_counts_what_the_cache_counts`). `MT_PLACEMENT`'s `shift`
  no longer moves anything the cache sees (its documentation in `crates/manytalk/src/placement.rs`
  says so; WS-A13.1's finding 1).
- **A.2's price**: the entries 64 KiB a worker (`a_set_is_one_line_and_the_cache_64_kib_a_worker`);
  restricted Level 0's arrays 6 KiB beside them (2 048 bytes and 2 048 `u16`s), allocated only when
  the flag considers a send; the LRU bits 128 bytes inside the `MethodCache`.

**Tests** (`send.rs`, `send/placement.rs`): two keys forced into one set both hit and never evict
each other; a third key takes the least recently used way, the bit written only on a change, and
three keys taking turns; the `Plain` loop's regression — `removeFirst` and `isEmpty` forced into one
set among the loop's five other sends' keys, a million iterations missing once a key (by
construction, not by today's addresses or hashes); another epoch's entry an empty way, the clear
emptying every way and every slot's byte; each slot's own Level 0 byte, a fill resetting its own
slot alone, the predictor's reset forgetting all; the summary byte following the predictor's
suppression, another class's entry left alone; a lesson finding the method in the observer's other
way; the index wherever the selector lies (one hash at two addresses of two heaps keys into one
set; the mix bit for bit); a set one line and the cache 64 KiB; the measuring build's eviction
count, the shipped geometry's simulation equal to the cache, the identity simulation's unhashed
count for a selector that is no reference.

**0.2.1's idle-row loss under the flag, traced** (the outcome's finding 5: on the administrator's
Windows machine the flag-on rows of `level0_costs --only idle` lost 1.6 to 4.9 % at both layouts,
the flag-off rows within 1 + σ; not measured on the release machine, P4.2's departure 6). The
release builds of 0.2.1's base K (1ce847dd) and of `measure/a13.1` (011e0b78), rebuilt here, show
where the flag-on path differed from the flag-off one: in 0.2.1 `send_at::<Level0>` inlined
`lookup_cached_at` and `level0_byte`, so the cache's longer lookup — the key's load, two ways, the
bit — grew the Level 0 send itself, from 3 712 to 3 904 bytes, while the flag-off send called
`lookup_cached` out of line (620 bytes, 896 with A13.1) and stayed 1 344 bytes. On main today both
lookups are out of line in both builds, `send_at::<Level0>` 2 232 bytes in the base and the
candidate alike, so the flag-on send pays what the flag-off send pays; the x86-64 asm
(`x86_64-pc-windows-msvc`, the review's and the fix's) shows the same, `send_at::<Level0>` calling
`lookup_cached_at` out of line. Not proven a cause (no 0.2.1 binary was timed here, and the loss was
read on Windows alone), but the structure that set the flag-on rows apart is absent on both
targets; the release machine's readings below show the idle rows within 1 + σ at both settings.

**The readings** (the release machine; `crates/mt-conformance/benches/RESULTS.md`'s section "The
method cache for 0.7.0" has every row, each binary's SHA-256 and the marked runs). The base is main
95ff2b6a, the candidate b61b203e, each built from a `git archive` at L0 and at L1 (`-C
metadata=placement-1`) by `tools/platform_study.py`; three holds under the measuring lock, each
after 60 s of readings below 5 %, the configurations alternating run by run.

- *H1* (12:27 to 13:16, 48 minutes after a quiet wait of 7.4; planned 45): the eight `interp` doits
  under both executors at `on` and at `off`, eight configurations, five rounds (the slice's
  `timing.py`: the doits verbatim through `manytalk run`, one reading between two rows, a row read
  at 5 % or more run again once, 49 of 80 kept rows marked); then `lever-cache`'s
  `cache.level0-idle-0` at the default `on`, three rounds.
- *H3* (13:22 to 14:05, after 6.3 minutes' wait): the `Plain` and `send` rows again, ten
  rounds (4 of 40 marked), then `cache.level0-idle-0` at `off` (`MANYTALK_GC_FROZEN_CODE=off`
  for every configuration), three rounds.
- *H2* (lock 14:38 to 15:38; quiet only from 15:17, after 39.6 minutes): `lever-cache`'s
  `G.suite-reference` and `G.suite-15-default` at `on`, planned at three rounds, at least 20
  minutes after H3 with the lock free (the coordinator's request, for the TESSERA session's merge
  checks); stopped at the hold's 60 minutes by the coordinator's ruling after one round. *H2n*
  (2026-11-27 23:30 to 00:05, an unattended chain at the coordinator's ruling, quiet after 63 s):
  the same command's two remaining rounds.

The prices, read against the base:

- *The `interp` rows under both executors, at `on` and at `off`* (H1): each of the 32 rows
  within 1 + σ but the `Plain` loop at `off` under the reference executor at L1 (1.029 against
  1.025, ρ₀ 1.008); H3 read that row again at 1.015 / 1.012 (σ 0.064), within, in a quieter hold.
  The geometric means of the eight rows 0.992 / 0.995 (reference) and 0.985 / 0.990 (one worker)
  at `on`, 1.008 / 1.012 and 1.001 / 1.006 at `off`. `send` reads 0.999 to 1.019 in both holds
  (H1's 1.016 and 1.019 at L1 its highest) — the identity hash's load, `locate`'s and the
  selector's `H1`, up to about 3 ns (13 ms over 4 million sends) of a send's 66 ns there.
- *`tx_costs`' `Plain` path* (the `interp` row `Plain`): at `on` 0.881 to 0.905 of the base in both
  holds, the collision gone; at `off` 1.001 to 1.015 in H3, within 1 + σ.
- *The `Plain` loop at `on` against `off`*: the candidate 0.995 to 1.010 (H1 and H3, both
  executors, both layouts), within its σ of 0.021 to 0.088; the base 1.120 to 1.143, D152's known
  limit.
- *`level0_costs --only idle`*: within 1 + σ at both settings (`keep`'s rule (ii)), every row
  0.89 to 0.92 of the base at `on` and the flag-on rows 0.994 to 1.007 at `off`. That is the
  release machine's reading: 0.2.1's loss was read on the administrator's Windows machine alone;
  there the x86-64 asm of the candidate keeps the structure the trace above rests on
  (`send_at::<Level0>` calls `lookup_cached_at` out of line), which supports the argument but is
  no reading — the x86 price is not read. The idle cost (on − off) on the `Plain` row reads +2.23 /
  +4.08 % against the base's +1.31 / +2.79 % at `off` and +3.28 / +4.48 against +1.33 / +3.25 % at
  `on`: 0.92 to 1.95 points above (1.95 at L0, `on`); on the other four rows it lies on either side
  of the base's.
- *64 KiB of entries a worker*, restricted Level 0's arrays 6 KiB beside them (the test above).
- *The reference suite at the reference executor and at 15 workers* (H2 and H2n, three rounds):
  0.979 / 0.983 (σ 0.019) and 0.984 / 0.988 (σ 0.014), not above 1 + σ.

**Departures**, each small:

1. *The `interp` rows by the slice's own driver*, as WS-PL1 timed its loop: the doits verbatim
   through `manytalk run`, all eight configurations — both builds, both layouts, both settings of
   `--gc-frozen-code` — alternating in one hold, where `platform_costs` would have needed a hold a
   setting; `tx_costs`' `Plain` path read as the `interp` row `Plain`, its doit verbatim, not by
   the `tx_costs` bench. The idle rows and the suites are `lever-cache`'s own commands.
2. *The idle rows at `off` as well* (H3): at `on` the base's collision makes every row of the
   candidate about 0.9 of the base's, which would hide a per-send loss; at `off` it cannot.
3. *The counts' placements*: the virtual shifts at `off` only, since the region needs the
   default base (ADR-033 G.2: a shifted heap that forms the region panics at the load).
4. *The miss path out of line* (`lookup_fill`, `#[cold]`), not in B.5's text: the hit path of
   both lookups is the key, the set's line and its tags.
5. *The simulations take the identity hash from the real cache's key*, so `attach_heap` and its
   call in `manytalk`'s measuring build are gone; `unhashed` counts selectors that are no
   reference.
6. 0.2.1's departures 1 to 4 kept: `level0_follow` matches class, method and epoch; a selector
   that is no reference keys by its bits over 8; the key is 64 bits wide; `selector_key` is
   `#[inline(always)]`.
7. *A gap before H2* (the coordinator's request, about 13:40): the lock left free for at least 20
   minutes after H3 for the TESSERA session's merge checks.
8. *The measured candidate is b61b203e*; the slice's later commits change documentation only — in
   `crates/manytalk/src/session.rs` and `crates/mt-heap/src/gc_census.rs` doc comments rewritten
   in as many lines, so that no code moves.

**Findings**, for the integrator:

1. *Two ways, not the identity index, cure the `Plain` loop*: at one way the identity index puts
   its two keys in one set at every placement (2 000 047 misses), the address index only at `on`;
   B.5's two ways keep both.
2. *The address index's misses follow the collector, not only the image*: two suite runs at one
   placement read 8.49 and 12.74 million misses, likely since the Symbols the suite interns lie
   where the last collection copied them (not traced); the identity index's lie within 0.3 %.
3. *ADR-032 question 2's one-thread copy under Level 0's reference executor* (`session.rs`'s
   `copy_threads`): it rests on the cache's layout dependence, which is gone; whether a seed now
   repeats at every copy thread count was not measured here.
4. *J0* (ADR-033 H.7): the cache is still emptied at every collection; entries whose selector and
   method lie in the frozen code region could be kept.
5. *The idle cost on the `Plain` row* reads 0.92 to 1.95 points above the base's (1.95 at L0,
   `on`; G.5 (ii)'s row, reported since D82); the rows' times lie within 1 + σ.

**After the review** (2026-11-27, 16:04 to 16:27; the independent review found no correctness
blocker and asked for three fixes):

- *S1, the Windows hit path.* In the `x86_64-pc-windows-msvc` asm of b61b203e, `lookup_cached` and
  `lookup_cached_at` called `SharedHeap::header1` out of line at every lookup, which aarch64
  inlined and the base never made. `mt-heap` gains `SharedHeap::ident_hash_inline`,
  `#[inline(always)]`, `locate` and the load of H1 alone, and `selector_key` calls it. In the
  x86-64 asm both lookups now call only what the base's call on the hit path (the class index's
  `barrier::slot_ok` and `SharedHeap::slot`), `lookup_fill` on a miss and the panics of failed
  asserts; on aarch64 only the base's `slot_ok` and `SharedHeap::oop_body`, `lookup_fill` and the
  panics. On the Mac the fix changes no instruction: the release build's code sections hash
  alike at b61b203e and after the fix (`b93a00b3ccdd5a5d…`, 4 255 836 bytes), and
  `lookup_cached`, `lookup_cached_at`, `lookup_fill`, `level0_byte` and `send_at` in every mode are
  byte for byte the same, so the release machine's readings stand for the fixed commit. On
  x86-64 `send_at::<Level0>` calls `lookup_cached_at` out of line, as on aarch64. **Open for
  0.7.0's Windows window: the x86 price is not read; the asm shows the hit path's shape.** Read
  since: Part X below.
- *S2, the prices as read*: `send`'s range (0.999 to 1.019, H1's 1.016 and 1.019 its highest),
  the `Plain` row's idle cost (0.92 to 1.95 points above the base's) and the idle rows as the
  release machine's reading, not Windows', stated above and in RESULTS.md and the CHANGELOG.
- *S3, stale documents*: `docs/maintain/development.md`'s `gc-census` row and the comments of
  `crates/manytalk/tests/gc_census.rs` now say that 0.6.0's cache was direct-mapped by address.

**Part X: the price on x86-64** (2026-11-27, 19:38 to 23:30; the administrator's decision D158
made their Windows machine available, and the open item above could be read).
RESULTS.md's section "The method cache on the administrator's Windows machine (D153; WS-SC1 part
X)" has every row, each binary's SHA-256 and the marked runs.

- *What was compared*: the base 95ff2b6a against 8857314c, ws-sc1's head of code (the cache
  and `ident_hash_inline` on the base, nothing else), at L0 and L1, built on the machine from
  `git archive`s by `tools/platform_study.py`; one image, 0.6.0's kernel. Main e6e625be, which
  ships, has the cache's files as 8857314c has them, and batch N's other changes besides (seven
  crate files, nineteen corpus files, another image), which would have set different test sets
  against each other (the coordinator's agreement).
- *The quiet rule as applied*: the machine idled at about 0.93 % (the median of 92 readings, the
  administrator's own services and applications among the busiest), so D55's 60 s all below 1 %
  was not met in half an hour; by the coordinator's ruling (b) each hold began under
  `platform_study.py`'s floor rule, as WS-P4.3 measured there — ten readings, their median below
  1 % —, a run read at 1 % or more marked and repeated once. Most runs were marked: the readings
  sat at the limit. ProBalance was off before each hold.
- *The holds*: X1 (20:24 to 21:19) the `interp` rows at `on` and `off` by the slice's driver and the
  idle rows at `on`; a gap of 25 minutes for two other slices' runs; X2 (21:44 to 22:33) `send` and
  `Plain` again and the idle rows at `off`; X3 (22:35 to 23:25) the suites at the reference executor and
  at 63 workers, two rounds (three would have passed 60 minutes with most runs repeated).

The prices on x86-64, read against the base (ρ₀ / ρ₁, σ A.1's):

- *The `interp` rows under both executors, at `on` and at `off`* (X1, four rounds): every row but
  one within 1 + σ; `send` at `off` under the reference executor at L1 read 1.039 against 1.036,
  and 0.988 in X2's six rounds; X1 and X2 together put `send` at 0.983 to 1.008 and every cell
  within 1 + σ. Geometric means of the eight rows 0.985 / 0.985 and 0.980 / 0.980 at `on`, 1.012 /
  1.006 and 1.020 / 0.984 at `off`.
- *`tx_costs`' `Plain` path* (the `interp` row `Plain`): at `on` 0.863 to 0.887 of the base — the
  base's collision is on this machine too, its loop at `on` 1.144 to 1.157 of its `off` —; at `off`
  1.002 to 1.018 over both holds, within 1 + σ.
- *The `Plain` loop at `on` against `off`*: the candidate 0.987 to 1.010 (both holds, executors and
  layouts), within its σ.
- *`level0_costs --only idle`*: at `on` every row 0.857 to 0.902 of the base (rule (ii) true). At
  `off` rule (ii) is **false**: three of ten cells lie above 1 + σ — the suppressed candidate's
  flag-off row at L1, 1.040 against 1.036; the loop's-frame row flag off at L1, 1.029 against
  1.020; the `MAY_SPECULATE` row flag on at L0, 1.014 against 1.014 —, the rows at 0.997 to 1.040.
  The idle cost (on − off) is not above the base's on any row: what costs is the loop itself, with
  the flag off as with it on. **0.2.1's loss on this machine** (the flag-on rows 1.6 to 4.9 % at
  both layouts, the flag-off rows within 1 + σ) **is not what is read here**: the flag-on rows read
  0.997 to 1.023 and the flag-off rows as much or more, the structure the trace above names
  (`send_at::<Level0>` calling `lookup_cached_at` out of line) holding in the x86-64 asm.
- *The suites* (X3, two rounds): the reference suite 0.990 / 0.932 (σ 0.056), at 63 workers
  0.962 / 0.952 (σ 0.009), not above 1 + σ.

**A price not met, traced (D75).** Where the base has no collision (`off`), the candidate's lookup
simply does more: in the x86-64 asm `lookup_cached` has 215 instructions, 89 of them with a memory
operand, against the base's 178 and 68 — the key's chain of dependent loads (the heap's base, the
space's record and its reservation's words, the selector's `H1`), the second way's tags and the
set's LRU word. The loops the idle rows time are the `Plain` loop's, about twenty lookups an
iteration, every one a hit (the counts): about 0 to 4 % there, 0 to 2 % on `interp`'s `Plain` row
and nothing measurable on `send`. Readings at a floor of 0.93 % with most runs marked carry a
run-to-run range of 2 to 4 %, so the three cells lie at the edge of σ, not past it by a margin.
*Options for the administrator* (D153): (1) ship as built — at `on`, the default, the candidate is
10 to 14 % faster on these loops on both machines, and `off`'s cost is that of a setting chosen by
hand; (2) a cheaper key on x86-64 — the hash read through a path that skips `locate`'s general
checks for the region and the semispaces, or kept beside the entry — a change to `mt-heap`'s access
path to measure in a later window; (3) the least recently filled way, no read on the hit path, at
2.8 % more misses on the suite; (4) the address index at two ways (0.2.1's `ws-a13.1-addr`), no
load, which D153's second clause excludes: its hits follow placement again.

**The administrator's decision D159** (after Part X): option (1), ship as built. The cost at `off`
on x86-64 — `level0_costs`' idle rows at 1.00 to 1.04 of 0.6.0's, three of ten cells above 1 + σ,
the loop itself costing with the flag off as with it on — is a known limit of 0.7.0, stated in the
CHANGELOG's `[Unreleased]` for the release cut to carry. A cheaper key path, the hash read without
`locate`'s general checks (option 2), is the tuning round's, after the JIT, which changes the
send's path in any case (D75).

## Note (slice WS-K82: the record index a `u32`, 2026-12-10)

B.5's arrays per slot are unchanged in number and in when they are filled and cleared; the record
index (`level0_record`) is a `u32` a slot where it was two bytes, since the predictor's records,
sized from the image's methods since the slice (ADR-022's amendment), pass 65 536 from 262 145
methods on: 8 KiB a worker, the arrays 10 KiB beside the entries' 64 KiB. The geometry, the index,
the replacement and an issue record's `cache_index` (the set, a `u16`) stay as B.5 has them.

## Amendment (ADR-039 C.2, slice WS-M2: B.5's geometry from the session, its clear an increment, 2026-12-22)

B.5's index, its two ways in a line of 64 bytes, its replacement and its key stay. What changes:

- **The sets.** 1 024 becomes a set per 8 of the image's methods at the session's start, a power of
  two from 1 024 to 16 384 (2 048 today), taken again when a collection finds the methods doubled,
  or the number `--method-cache-sets` fixes. A.2's bound of 64 KiB a worker no longer holds: 128 KiB
  today, 1 MiB at application size (ADR-039 B weighs it, D201 (5) decides it).
- **The stamp.** An entry's 64 bits are the epoch above the worker's count of clears; a clear, at
  every collection and at the worker's own epoch moves, is an increment.
- **The least-recently-used bits** lie in the entries: the set's bit is the top bit of the first
  way's class word, no longer a bit of a separate array. A hit so loads one word more than before
  (the sets' count and the clears for the array's word), and writes only where the bit changes, as
  before.
- **Restricted Level 0's arrays** have a slot an entry at every size, move with a resize, and are
  reset by a slot's fill alone. An issue's `cache_index` stays the set, a `u16`: 65 536 sets are the
  switch's largest.
- **The measuring build's simulations** add `shipped-<sets>x2`, the cache's own geometry, which
  follows a resize; `ident-1024x2-lru` is a candidate like the others again.

The hit path's instructions, the counts and the tests are in ADR-039's notes of the slice.
