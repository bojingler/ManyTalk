# ADR-027: The levers' follow-ups — a Windows-only heap path and its switch, thin LTO, the kit

Status: Proposed (2026-11-06), written in a design round after ManyTalk 0.2.1's release by the
owner's decision D68, documents only; its five questions (H) decided as recommended (D69,
2026-11-06). Date: 2026-11-06. Spec: §34.4 (each cost measured separately), §29 (one
heap, its collector), §28.4 (weak references); ADR-026 (A.1, B.1, B.2, C, D, the decisions D62 to
D67, its slices' notes and "Verification at the release"), WS-N3.1's notes on its branch, ADR-024
(Context item 7, B.6, D.4), ADR-021 E.4 (c), ADR-007, ADR-025 H.3; roadmap decisions D39, D45, D55,
D61 to D68.

## Context

**The owner's words** (2026-11-06, after 0.2.1's release; D68): "Please also clean up the Mac. I
assume Windows is no longer needed. Please state otherwise. Then continue with the follow-ups."
The follow-ups are the list that closes ADR-026's "Verification at the release":

| group | what the record left | where |
|---|---|---|
| the heap and the switch | a form of the heap's access path for Windows alone, the release machine's heap code unchanged; D62's run-time switch `--zeroed-semispaces` with it | D65 item 2, D66 item 2; branches `ws-n3.1` (0b144b5f, B.1 (c) and the switch) and `ws-n3.1-d` (e981731d, (d) on (c)) from f78360e5, merged onto the kit as `measure/n3.1-c` (7fde533f) and `measure/n3.1-d` (5b79cb93) |
| thin LTO | the release build read by execution time alone, the build's price recorded | D64 item 3; ADR-021 E.4 (c) |
| the kit | the scaling's even split in `plan`; the scaling bench repeating nothing; B.2's check missing the candidate's one-unit pair; `keep` without a family for a candidate; the step budget ending `WeakReferencesTest` in `gc_costs --only soak`; the inline loop's gap, 5 % in 0.2.0's session, closed in 0.2.1's | ADR-026's notes of P4.3 (findings 1 to 4), P4.4 (finding 6), P4.5 (findings 2 and 5) |

**What the record measured.** On the owner's Windows machine B.1 (d) ran `interp`'s loops at 0.80
to 0.95 of the base's time under the reference executor (`garbage` 0.46) and the reference suite at
0.910 / 0.898, the collector's pause per MB live at 0.34 to 0.44, and missed `zeroed-semispaces` on
83 of 143 rows; under the switch its `interp` mean read 1.047 / 1.034 of V4's (P4.3's finding 5,
P4.4's finding 2). On the release machine (d)'s rule (ii) read false on two rows (the reference
suite 1.015 / 1.000, σ 0.013; the empty transaction inside 1.060 / 1.028, σ 0.037), (c)'s on 63
(D65), because both reshaped the accessors every platform compiles (P4.4's finding 1). All of it
was measured on K (1ce847dd), at sixteen codegen units.

**Found while reading** (main d1927981; each checked in the code or the record):

1. *The heap has not moved since the branches.* `git diff f78360e5 main -- crates/mt-heap` is empty;
   a trial merge of `ws-n3.1-d` into main (`git merge-tree`) conflicts in one code file,
   `crates/manytalk/src/placement.rs` (P4.1's finding 3, already resolved on `measure/n3.1-d`), and
   in the branch's stale documents (CHANGELOG, ADR-007, ADR-026); `session.rs` (the timer's
   `Scheduler::shared`), `cli.rs` and `mt-platform`'s `windows.rs` (the timer's module) merge.
2. *Main is one codegen unit now* (`[profile.release] codegen-units = 1`, D67), so every number of
   (c) and (d) predates the build that ships; and every release-profile build of main is a one-unit
   build, the base included, which the kit's B.2 check does not know (it marks builds by role).
3. *`Reservation::committed_words` is still not `#[inline]` on main* (`mt-platform`'s `windows.rs`):
   every Windows word access of the shipped heap calls it (N3.1's assembly at sixteen units: 1 530
   call sites in three crates; one unit a crate changes no call into another). Thin LTO could
   inline it, which is half of B.1 (c) — the half N3.1 found removes the calls and not the work —,
   so on Windows the two levers of this round overlap.
4. *Cargo's `lto`.* `lto = false`, written in the release profile, is "thin local LTO" across a
   crate's own codegen units, which does nothing at one unit (the Cargo book, "Profiles"): no LTO
   of any kind runs today. `lto` cannot be overridden per package, and applies to every artifact a
   profile links: `manytalk`, the benches (`bench` inherits `release`), the test binaries of
   `cargo test --release`; `profiling` inherits it, and so would `optimised`, which inherits
   `release` with sixteen units (to be verified by the slice from `cargo build -v`).
5. *The step budget counts worker 0.* `Executor::run_until` adds the steps of every quantum
   `run_one` runs on the calling worker, of any process, until the target settles, against
   `session::STEP_BUDGET` (200 000 000); `manytalk test` gives each test that budget (`test.rs`),
   `gc_costs`' soak gives a whole class's tests one run's (`soak_class_doit`).
   `WeakReferencesTest`'s retried attempts (R-28.4-01, -04) spin,
   `[ (aFlag at: 1) = 0 ] whileTrue: [ Processor yield ]`, until another process writes the flag:
   a step count that follows the wait's wall time and the build's speed.
6. *The kit reads code already*: `code_digest` (the Mach-O's, ELF's or PE's instruction sections)
   and `hot_functions` (`step::<Plain>`, `send_at::<Plain>` within their page) are
   `tools/platform_study.py`'s, and `--expect-default` checks the default build against them.
7. *A cross-platform option is not Windows-only code.* With one codegen unit a crate is one object,
   and the binary's own crate links first: a few bytes more in `cli.rs` move every function of the
   run-time crates behind it, so the Mac's code digest and `step::<Plain>`'s offset change with any
   Mac-visible line of the switch (to be verified by the slice; the reason B.2 makes the switch
   Windows-only by default).

## Decision

### A. The levers and their keep rules

**A.1 The rule**: ADR-026 A.1 as built — four builds alternating run by run, the base and the
lever each at L0 and L1, σ the largest of the base's layout move, the lever's and the run-to-run
range; kept when (i) the threshold holds at both layouts on one machine it ships to, (ii) no ρ₀ or
ρ₁ lies above 1 + σ on its target or guard rows on every machine it ships to, (iii) its price holds
—, with three changes:

- *A lever confined to Windows* ships to the owner's Windows machine alone, and on the release
  machine (ii) is replaced by a proof that its code did not change there (B.1, C.7): the release
  `manytalk` built from the lever's branch has main's code digest and hot offsets. Should the proof
  fail, the lever is not Windows-only: the leak is removed, or (ii) is measured there as WS-P4.2
  measured the heap (question 4 (iv)).
- *The two levers of the owner's Windows machine are read over one factorial session* (D.3): the
  base, the heap's form, thin LTO and both together. Each lever's rules read its own pair over the
  base; where the other lever is kept, they read the pair of both over the other's as well, since
  that is what ships. The guard rows run on all four pairs, so the candidate's guard rows are read
  in the same session whatever the verdicts, and a guard row above 1 + σ names its lever there (D63
  item 1's "measured apart" is in the session).
- *Prices that D64 retired* (twice the build time, the 80 % share) are recorded, not checked.

The guard rows are ADR-026 A.1's: `platform_costs --only interp` under the reference executor and
on one worker, the reference suite and the suite at the machine's default worker count, `tx_costs
--only plain,rollback`, `family_costs --only scaling --workers 1,15`.

**A.2 Per lever.**

| lever (slice) | ships to | target rows | threshold | price |
|---|---|---|---|---|
| the heap's path for Windows alone (WS-N4.1) | the owner's Windows machine; the release machine by the proof | ADR-026 A.2's heap rows: `interp` under both executors, the reference suite, `gc_costs --only heap` on 1 and 15 workers, `platform_costs --only commit`, D59's rows but the rollback of 10 001 entries | the reference suite or `interp`'s geometric mean at most 0.98 of the base's at both layouts (D62 item 4: against the base; question 4 (i)) | the commit charge of `run --eval '3 + 4'` and the suites' peaks within 10 % of the base's; the remainder against `zeroed-semispaces` recorded, not checked (D62 item 4) |
| D62's switch (WS-N4.1) | the owner's Windows machine | none of its own: the heap's `interp` (reference executor), the reference suite and the charge under the switch, as data | none: the owner's addition (D62), off by default | the default path's rows unchanged (read through the candidate); its 4 GiB stated |
| thin LTO (WS-P5.1's lever branch) | both machines | `interp` under both executors, the reference suite, the suite at the default worker count, `family_costs --only scaling` on 1 and 15 workers (D39's checks' operations) | `interp`'s geometric mean or a suite at most 0.98 at both layouts on one machine (ADR-021 E.4 a's 2 %; question 4 (ii)) | none checked (D64): the clean build, the binary's size and the gates' build steps recorded on both machines |

**A.3 Options.** (a) ADR-026 A.1 unchanged: the Windows form measured on the release machine's
guard rows (about three holds, as WS-P4.2's `lever-heap`) to show a change the code can show does
not exist; (b) the proof in its place and the factorial reading. *Recommended: (b)*: a rule over
rows the lever's code never reaches measures the layout's spread and nothing else, and the session
of four pairs saves the candidate's second session and its second visit.

### B. Each lever's design

**B.1 The heap's access path for Windows alone** (WS-N4.1; ADR-024 B.6 as amended). The commit
ahead of the carves stays as WS-N1.3 built it; only how an operation reaches the words changes,
and only under the condition today's Windows `mod words` compiles under,
`cfg(all(windows, not(feature = "zeroed-semispaces")))` — *the reservation arm* below.

*Options:*

- (i) **B.1 (c) under the arm**: every operation borrows the committed prefix once; no `unsafe`
  added; one acquire load of the committed mark per operation. N3.1's data put (d) ahead of it on
  Windows (`interp` at 0.989 of (c)'s time, the collector at 0.981), P4.3's reference suite read
  both alike within σ (0.910 / 0.898 against (c)'s 0.893 / 0.892).
- (ii) **B.1 (d) under the arm, behind a view**: the reservation carves and lends the words below
  its own bump pointer, so an operation's one load is the bump pointer's, the zeroed arm's count of
  instructions; the accessors keep their text through a type that is today's `&Space` off the arm.
- (iii) **(d) duplicated**: Windows copies of the accessors, the fill and the copier beside
  today's, each under its condition: no shared text at all, but two texts of every accessor to keep
  in step, the Windows copy run only on the owner's machine.
- (iv) **(d) as built**, shared code reshaped on every platform: refused by D65 (its (ii) false on
  the release machine) and D68 ("the release machine's heap code unchanged").

*Recommended: (ii)*: the better of the two forms on Windows, one text of the accessors, and on
macOS the code of today.

*The design of (ii).*

- `crates/mt-heap/src/space.rs`: off the arm, `pub(crate) type View<'a> = &'a Space;` and every
  body as on main. On the arm, `View<'a>` is a small `Copy` struct holding the carved slice (the
  reservation's `carved_words`, or the plain words below the space's bump pointer for the loader's
  from-space and the switch) and what else the accessors read of a space (its base), with the
  methods they call on `&Space` today — `load`, `store`, `shape_at` (WS-N3.1's `live_shape_at`),
  `address` — and a `words` field, so `space.words[b + index].load(Ordering::SeqCst)` reads alike
  under both; `Space::view()` answers it. `Space::top`, `acquire` and `reset` split their bodies:
  off the arm main's verbatim, on the arm the reservation's (`Reservation::carved`, `carve`,
  `reset`, ADR-026 B.1 (d)); the plain words keep the space's own carve (`carve_bump`).
- `crates/mt-heap/src/lib.rs`: `SharedHeap::locate` splits its body (off the arm main's, on the arm
  the view after one check of the index against its length); `object`, `body`, `oop_body` and
  `byte_view` spell their borrow `View<'_>`; every accessor's body stays as it is.
- `alloc.rs` (the fill borrows after its carve and writes through the object's subslice, N3.1's
  departure 3), `gc.rs` (the copier's `from` and `to` as views, the to-space borrowed again after
  each carve, `Copier::index_in_from`), `ephemeron.rs`, `image.rs`, `SymbolTable::find` and
  `raw_words`: each change a statement or a body under the arm, the other arm main's text.
- `crates/mt-platform/src/windows.rs`: (d)'s `Reservation` — `carved`, `carve`, `reset`,
  `carved_words`, `with_commit_limit` — and the two `#[inline]`s of (c); the measuring build
  `placement`'s reservation the same from its lent start.

*How a reviewer and a test show that the release machine compiles today's heap.* The reviewer
reads `git diff main --` over the crates `mt-heap`, `mt-platform`, `mt-boot`, `manytalk` and
`mt-values`: every hunk is an item, field, statement or body under the reservation arm or
`cfg(windows)`, the other twin of a split body equal to main's text, a `#[cfg(test)]` test, or a
borrow spelled `View<'_>`, which is `&Space` off the arm. The test is C.7's `platform_study.py
same-code` on the release machine: main's tree and the branch's, the release `manytalk` of each,
equal code digests (the instruction sections), equal symbols (names and sizes), `step::<Plain>`
and `send_at::<Plain>` at the same offsets, the same image byte for byte. The files' SHA-256s are
printed beside them: should a shared file's moved lines change the panic locations' data alone,
the files may differ while the code may not (to be verified). `scripts/check.sh` keeps compiling
the arm for both Windows targets (its clippy steps, A.5) and runs the other arm's tests on the
Mac.

*Its soundness*, carried over from ADR-026 B.1 and WS-N3.1's notes:

- the borrow is committed memory throughout, and an index past it — a stale or forged oop, a
  misread header — fails the slice's bounds check and panics before anything is read;
- the carves: the reservation commits up to a carve's end before its compare-and-swap moves its
  bump pointer (`AcqRel`), so every word below the pointer is committed, and an oop to it reaches
  another worker after the commit; a borrow covers what was carved when it was made, so whoever
  carves borrows again — the fill after its carve, the copier after each copy chunk;
- the collector's copy: `Space::commit_for_copy` commits the to-space up to `copy_bound` before
  anything moves; a copy past it commits on demand (N3.1's finding 2: the bound is the usual
  case's); the copier checks a from-space reference against its borrow, which the collection does
  not move;
- the loader's from-space and the switch's semispaces stay plain words (`Words::Plain`), carved by
  the space's own bump pointer; the walks read below the bump pointer of a stopped world;
- `Reservation::carve`'s `compare_exchange_weak` stands in a loop that retries (ADR-024 D.4 point
  5's rule); off the arm nothing changes, and the zeroed allocation's argument stands.

*`unsafe`*: one block added, in `mt-platform`: `carved_words`' slice, its `// SAFETY:` comment
that every word below the reservation's bump pointer lies in its committed prefix — every value the
pointer holds was stored by a carve's compare-and-swap after the carve's words were committed, or
by a reset (zero), and committed pages stay until the drop. No foreign function, no normal
dependency; `mt-heap` and the CLI hold no Windows `unsafe`.

*Tests*, Windows-only where the code is, from N3.1's branch:
`a_semispace_commits_ahead_of_its_carves`, `a_refused_commit_carves_nothing`,
`a_borrow_covers_what_was_committed_when_it_was_made`, `the_two_carves_answer_alike`, and
`mt-platform`'s `a_reservation_carves_after_committing_and_lends_its_carved_words` and
`a_reservation_is_carved_by_eight_threads_at_once`; on every platform the copy past
`copy_bound` (a test: it builds into no binary); the negative control — the copier's borrow after
each carve removed, the copy's test panics —; on the owner's machine `mt-heap`'s and
`mt-platform`'s tests, both suites under both executors with and without the switch,
`MANYTALK_GC_STRESS=7` per package and `Conformance-LevelZero` at 97 under `--level0` (data).

*What porting costs* (Found 1, 2): the heap's commits of `ws-n3.1-d` apply to main's unchanged
`mt-heap`; reshaping them under the arm is the slice's work, about as many lines as the branch's
1 250 added lines of code; `placement.rs`, the one file P4.1's kit shares with the branch, takes
`measure/n3.1-d`'s resolution; the branch's documents are rewritten into this record's notes. The
one codegen unit and the timer touch no heap file but change what the numbers will be, so P4.3's
readings are history and P5.3 measures anew.

**B.2 D62's switch** (WS-N4.1; ADR-024 B.6 as amended). As WS-N3.1 built it —
`HeapConfig::zeroed_semispaces`, `Space::zeroed` in the plain arm, `Heap::load_configured`,
`mt_boot::open_image_with` and `open_image_bytes_with`, `RuntimeOptions::zeroed_semispaces`, the
option `--zeroed-semispaces` beside `--workers` for `run`, `test`, `serve` and `verify --fixpoint`,
not for `build` and `inspect` (N3.1's reasons) —, off by default: 0.2.1's behaviour.

*Its form* (question 3): (a) **every item under `cfg(windows)`**, the option in the Windows build's
grammar and help alone, so that on macOS it is an unknown option (exit 2) and the Mac's binary stays
main's (Found 7); (b) D62's record, the option accepted on macOS without effect, so that a script
runs on both — at the price of a Mac binary whose run-time crates move, which the proof can no
longer pass and A.1 (ii) must then measure. *Recommended: (a)*: the owner asked for "a CLI switch
for the Windows VM", and D68 for the release machine unchanged.

*Its path.* The switch's commits come first, on WS-N1.3's path, and the form's on top: either can
merge without the other. Alone on N1.3's path (D66's second option) the switch adds no arm — the
loader's from-space is plain words already — and its semispaces pay N1.3's dereference of `Words`
per word (the arm's test, no call), unmeasured: P5.3 measures it as data. Question 3 (ii) asks
whether it ships alone should the form not be kept.

*Its price*: about 4 GiB of commit per process from the heap's creation (`run --eval '3 + 4'`
4 209 MB against 118 MB; ADR-024 Context item 7), which `--help` on Windows and getting-started's
section 3 state, with N3.1's paragraph made Windows-only. *Tests*: Windows-only — a heap made with
the switch carves from plain words and commits nothing ahead, allocates, collects, saves and loads
as without it; the option parses before and after the four commands and `build` refuses it; on the
owner's machine the commit charge with and without it (data).

**B.3 Thin LTO for the release build** (WS-P5.1's lever branch; ADR-021 E.4 (c) as amended). The
profile today: `opt-level = 3`, `lto = false`, `codegen-units = 1`, `debug = false`; `profiling`
inherits all of it (`lto = false`) with line tables, `bench` inherits it, `optimised` inherits it
with sixteen units and `lto = false`. At one unit nothing of LTO runs (Found 4).

*What cross-crate work is left for it.* Generic and `#[inline]` functions are compiled where they
are used, and ADR-021 E.4 (c)'s `#[inline]` on the heap's accessors took 109 % of thin LTO's gain on
the shared reads in 0.1. Left are the non-generic, non-`#[inline]` functions behind every crate
boundary: `mt-heap`'s allocator's slow path and collector, `mt-sched`'s park, wake and steal paths,
`mt-ledger`'s and `mt-authority`'s tables, the facilities' primitives, and on Windows
`committed_words` (Found 3); rustc's own cross-crate inlining of small leaf functions takes some of
them (which, to be verified by the slice from the emitted assembly); and the standard library's
precompiled code — its mutexes, condition variables, thread parker, `Arc`'s and `Vec`'s
non-generic paths —, whose bitcode its rlibs carry, so that LTO can import and inline it. C.1's
`Plain` loop read 3.8 % between `#[inline]` and thin LTO at sixteen units (ADR-021's notes of
P1.2); at one unit the record has no reading.

*Options*: (a) **`[profile.release] lto = "thin"`**: the archive, the benches and the gates'
release tests all build so — what ships is what is measured and tested —, every test binary of
`cargo test --release` then linked with thin LTO (the gates' build steps longer, recorded); (b)
`lto = "fat"` in its place: one module for the whole program, one thread of code generation; (c) a
profile of the archive's own (`[profile.dist]`): the gates and the benches as today, the archive
alone LTO'd, so the shipped build is neither measured nor tested — rejected, as ADR-026 B.2 kept
the benches on the shipped profile. *Recommended: (a)*, with `optimised` given `lto = false` in so
many words (D64 item 2: development's optimised commands build for build time). Fat LTO is named,
not measured: a smoke reading of it as data (P5.1), its pair in the holds only on the owner's word
(question 5).

*The layouts*: L1 is the reseeded build (`-C metadata=placement-N`, C.1 of ADR-026), with B.2's
check at every one-unit build (C.3): where the seed leaves `step::<Plain>` in place, L1 is `fn-32`.
*The price, recorded*: a clean `cargo build --release -p manytalk` at L0, three rounds a machine,
the binary's size, and at the release the gates' step 0 and the stage gates' wall times. *D.4's
run*: should thin LTO be kept, ADR-024 D.4's run without the ARMv8.1 atomics on the candidate (point
5), its instruction counts beside 0.2.1's (`ldaxr` 481, `stlxr` 1 713, `casal` 20, `ldaddal` 1);
whether the precompiled library's atomics, now imported by LTO, keep their LSE forms (point 8) is
to be verified there. *Files*: `Cargo.toml`'s two profile lines, ADR-021 E.4 (c)'s note,
`docs/development.md`'s profile row.

### C. The kit's fixes and answers (WS-P5.1)

**C.1 `plan`'s split** (P4.3's finding 1, P4.2's finding 1). A split command's records come before
its parent's share: from its own set, then from any set of the records, and only then from
`SPLIT_FROM`, whose shares become each machine's measured ones — the scaling's one-worker half
0.57 on the owner's Windows machine (85.9 s against 64.9) and 0.555 on the release machine (76.4
against 61.2), `interp`'s executors from P4.2's one-executor invocations (65 to 78 s). *Test*:
fixtures modelled on those records — a split command run in a sibling set is projected from it; a
parent alone gets the measured share, C03's commands within 5 % of its 50.0 minutes.

**C.2 The scaling bench repeats its runs** (P4.3's finding 2). `family_costs`' scaling section
times its runs through the benches' `Bracketer` (`--tries N`; a run read at the marking level
repeated, the last try kept marked when every try was), as the bracketed benches do; the driver is
unchanged. *Test*: a test in `crates/mt-conformance/tests/` that includes `support/` by its path,
as `bench_clock.rs` does, drives the section's runner over a stub doit and scripted readings — a
busy first try repeated, the second kept unmarked.

**C.3 B.2's check over every one-unit build** (P4.3's finding 3). `Build.one_unit` is read from the
build's tree — its `Cargo.toml`'s release `codegen-units`, or the build's
`CARGO_PROFILE_RELEASE_CODEGEN_UNITS` — not from its role, so the base, the candidate and the LTO
builds of main's profile get the check at L1. *Test*: two stub trees, one and sixteen units; a base
and a candidate of the first are one-unit, of the second not; a stub whose seed leaves `step` in
place takes `fn-32`.

**C.4 `keep`'s families** (P4.3's finding 4, P4.4's findings 6 and 8). A candidate names its levers
(`--build candidate:heap+lto=COMMIT`; a bare `heap+lto` would read as one of the heap's
configurations, `lever_family`'s `+`), and `keep` prints beside (ii) what each named family's (i)
and (iii) compute on its rows — `interp`'s mean, the probe, the price —; the families `lto` (A.2)
and `heap` read against the base (D62 item 4), `zeroed` beside it as data; the factorial's
readings over the other lever's pair (A.1); `cgu`'s twice the build and 80 % share printed as
"recorded (D64)". *Test*: fixtures of a candidate's and a factorial session's records.

**C.5 The step budget, answered first** (P4.5's finding 5). From the code (Found 5): a property of
the composition, the test's spins deciding when it runs out — not of the test alone, which passes
under `manytalk test` with the same budget, and not of the runtime — `gc_costs --only soak` gives a
class's tests one run's 200 M steps of worker 0, where `manytalk test` gives each test its own, and
`WeakReferencesTest`'s spins count steps by the wall time of their wait, so the budget runs out at a
time that varies with the build and the run (P4.5's departure 8: 11.1 s on the candidate's L0, 9.1 s
on K's, 4.9 s on K's `cgu-all`). Not a regression: 0.2.0's runtime does it too, and the gate's soak
passes the class seed by seed. To be verified by the slice: each of the class's tests' steps in a
run of its own, and `ActorDiagnosticsTest`'s failure at L1 read the same way. *The fix*, in the
bench: a class's run that ends at the budget is followed by its unfinished tests, one `manytalk run`
each, as `manytalk test` would give them, the pass counting every selected test and reporting how
many ran apart; the soak's rows of earlier sections stay comparable where no class ran apart.
*Test*: the composition over a stub runner whose class run ends at the budget; every test counted.

**C.6 The inline loop's gap** (P4.5's finding 2). The records show 0.2.0's candidate's cold doits
moving with the environment's size (G.5's row 9.67× at the default, 9.87× and 10.17× padded by 1 280
and 2 560 bytes) and 0.2.1's not (9.89×, 9.77×, 9.75×), which suits ADR-025 H.5's band — a process's
stack placed by its command line and environment — but proves nothing, and the band is out (D60).
*The answer is measured, not studied*: one command in a hold of the release machine (D.3),
`diag.inline-gap`, the scaling bench on 15 workers and P2.3's cold doit of G.5's 10 µs bodies,
alternating, on the tag `v0.2.0`'s tree and on K′, three rounds: the gap back on 0.2.0's binary
makes it 0.2.0's code; absent, P2.3's session. *The fix*: every doit's `- doit:` line names its
command line's length and its environment's size, so later sections compare their invocations.
*Test*: the line's format, in the support's test.

**C.7 `same-code`** (B.1, A.1). `platform_study.py same-code --build base=COMMIT --build
lever=COMMIT --builds DIR` builds both trees' release `manytalk` and image as the lever sets do and
compares the code digests, the symbol tables (names and sizes from `nm`), the hot functions'
offsets and the images, printing the files' SHA-256s beside them; exit 1 on a difference in any of
the four. *Test*: small Mach-O fixtures differing in a data section (passes) and in `__text`
(fails).

**C.8 The round's sets** in the driver: `lever-p5` (D.3, the owner's Windows machine) and
`lever-lto` (the release machine), from A.2's rows; `plan` and `keep` over both.

### D. The protocol

**D.1 The commits.** K′ is main with WS-P5.1 merged: its `manytalk` main's byte for byte
(`--expect-default` the release machine's `096a6a30…`, WS-P4.5's L0; on the owner's Windows machine
the code sections' digest P5.1's smoke reads). Every measured build is a merge onto K′, so it
carries the kit (P4.1's finding 2): `measure/heap` (WS-N4.1), `measure/lto` (the lever branch),
`measure/heap+lto`, `measure/switch` (N4.1's switch commits alone); `zeroed` is K′ with the feature
`zeroed-semispaces`.

**D.2 The layouts**: C.1's seed found again on K′ (`platform_study.py seed`; N = 1 on both machines
for 0.2.1's candidate), B.2's check at every build (C.3).

**D.3 The sessions.**

- *The owner's Windows machine, `lever-p5`*: base, heap, lto and heap+lto at L0 and L1 on every
  target and guard row — five rounds; three for the scaling rows, the collector's heap rows, the
  clean build and the longest benches (ADR-026's notes of P4.1, departure 13) —; `zeroed`, heap
  under the switch and the switch alone on `interp` under the reference executor, the reference
  suite and the charge, as data. One session: the candidate is in it whatever the verdicts.
- *The release machine, `lever-lto`*: base and lto at L0 and L1, the targets at five rounds, the
  guard rows at three (D63 item 2), the clean build at L0; `diag.inline-gap` (C.6) in one hold;
  C.7's proof of the heap's branch as a build-only part outside the holds.
- *Quiet, holds, records*: as ADR-026 C.3 — D55's limits (1 % on the owner's Windows machine, 5 %
  on the release machine) with WS-P4.2's start rule of 60 s, the settle and the floor before each
  part, a run at the limit repeated once and kept marked; each hold at most 60 minutes, projected
  at most 48 by `plan`, one at a time per machine in the integrator's windows, started detached on
  the owner's Windows machine with ProBalance's state read before it; D.7's line a run, the records
  outside the repository; C.3's band watch.
- *Results*: `RESULTS.md` sections "The levers' follow-ups (ADR-027): the release machine", "…:
  the owner's Windows machine" and "…: the verdicts", whose headings do not name the baseline;
  the slices' notes are this record's.

**D.4 The budget** (projected from P4.1's per-command costs; `plan` fixes it from P5.1's smoke):

| machine | holds | what |
|---|---:|---|
| the owner's Windows machine | about 10, some 8 hours of the lock, one window | four pairs on the guard rows and both levers' targets, the heap's rows on three pairs, the data configurations on three rows. Beside them, as data: N4.1's tests (about 2 hours) and P5.1's smoke (about 3); with a release the gate from a `git clone` (about 5 hours) and the archive at the tag |
| the release machine | about 3, some 2.5 hours | `lever-lto` and the gap's command; the proof by builds alone; with a release 4 more (the baseline over two layouts, as WS-P4.5's), D.4's run if the profile changed and the gate (about 3.2 hours) |
| the owner's Linux machine | none | nothing of the round ships there |

*Why so few*: the heap's form is shown on the release machine by its code, not by holds; the
factorial shares one base pair across both levers and holds the candidate, which in ADR-026's
round took a second window of four holds; the data configurations run on three rows, not on the
heap's whole set; no cache, timer or segment heap remains to measure. ADR-026's levers took 21
holds on the owner's Windows machine and 10 on the release machine.

### E. The release

*Options*: (a) **ManyTalk 0.2.2** at the round's end, should a lever be kept: the version
(`Cargo.toml`'s workspace version, the release gate's `release_version`, the CHANGELOG's cut); the
§34.4 baseline re-taken on the candidate with its reshuffle beside every row (ADR-026 C.2) —
`tools/baseline_check.py` refuses a baseline older than any code change, a Windows-only one
included —; D.4's run if the profile changed; the release gate over 1000 seeds on the release
machine and, from a `git clone`, on the owner's Windows machine; the owner's acceptance; the tag
and both archives, replacing 0.2.1's (D45). (b) **The kept levers wait on main** for the next
release, main's baseline reading "re-measure" until then. With no lever kept, the kit's fixes ship
nothing and no release follows. *Recommended: (a)*: the Windows heap reaches the people who run
0.2.1 there only through a release, thin LTO's gain both platforms, and the gates are 0.2.1's.

### F. The documents and amendments

Each written by the slice that builds its facts; this record lists them.

- **ADR-024** B.6: the Windows-only access path, the reservation's carve, the switch and its charge
  (WS-N4.1); Context item 7 unchanged.
- **ADR-026**: its "Verification at the release" follow-ups pointed to this record (WS-P5.4).
- **ADR-021** E.4 (c): the LTO line and its reading by D64, if kept (WS-P5.4).
- **ADR-007**: the note on `mt-platform` — `carved_words`' one `unsafe` block, the carve, the two
  `#[inline]`s; no foreign function, no normal dependency (WS-N4.1).
- **ADR-011** A.2's note of 2026-11-01 ("so no access path changes"): a pointer to B.6's note
  (WS-N4.1; N3.1's finding 4).
- `docs/getting-started.md`: section 3's switch paragraph, Windows-only (WS-N4.1, merged with its
  lever); `docs/development.md`: the profile row, the kit's `same-code` and sets, the crate rows of
  `mt-heap` and `mt-platform`; `docs/architecture.md`: the platform layer's paragraph (the heap's
  access on Windows); `CONTRIBUTING.md`: a change confined to Windows proves the Mac's code
  unchanged with `same-code`; `README.md`'s status, `docs/roadmap.md` and `CHANGELOG.md` the
  integrator's, a line per kept lever at its merge.

### G. The slices

**G.1 Streams** (`docs/development.md`'s ownership; ADR-026 F.1's precedent): the Windows heap and
the switch WS-N's, WS-N3.1's successor, `mt-heap`'s files (WS-A's) in commits of their own and
`cli.rs`'s arm a small separate change (the integrator's file); the kit, the lever branch and the
measurements WS-P's; the version WS-H's.

**G.2 The slices.**

| slice | size | files | machines | after |
|---|---|---|---|---|
| WS-P5.1, the kit and the LTO lever | M | C.1 to C.8 (`tools/platform_study.py` and its tests, `benches/family_costs.rs`, `benches/gc_costs.rs`, `benches/support/`, a test in `crates/mt-conformance/tests/`); the branches `lever-lto-thin` and `lever-lto-fat` (one profile line each, `optimised`'s `lto = false`); its notes; rows for `docs/development.md` and `CONTRIBUTING.md` to the integrator | the release machine (smoke, C.1's seed, fat's data); the owner's Windows machine (smoke, data) | this record merged, its defaults applying |
| WS-N4.1, the heap for Windows alone and the switch | L | B.1's and B.2's files; ADR-024 B.6's, ADR-007's and ADR-011's notes; getting-started's paragraph | the Mac (C.7's proof); the owner's Windows machine for its tests (data) | this record merged; C.7 from P5.1's branch |
| WS-P5.2, the release machine | M | its `RESULTS.md` section; its notes | the release machine, about 3 holds | P5.1 merged; N4.1's branch ready (the proof) |
| WS-P5.3, the owner's Windows machine | L | its `RESULTS.md` section; its notes | the owner's Windows machine, about 10 holds in one window | P5.1 merged; N4.1's branch and the lever branch ready |
| WS-P5.4, the verdicts | S | `RESULTS.md`'s verdicts; its notes; the kept profile lines with ADR-021 E.4 (c)'s note; ADR-026's pointer; the kept levers' sentences (WS-H's files, commits of their own) | the Mac, documents only | P5.2, P5.3 |
| WS-P5.5, the baseline on the candidate (E (a)) | M | `RESULTS.md`'s "ManyTalk 0.2.2: the §34.4 baseline (release candidate …)"; its notes | the release machine, about 4 holds | the kept levers merged, the candidate cut |
| WS-H4.1, the version (E (a)) | S | `Cargo.toml`'s version, `scripts/release-gate.sh`'s `release_version` (WS-D's file, a commit of its own), the CHANGELOG's cut, the archives' names | the Mac | P5.4 |

**G.3 The order.** P5.1 and N4.1 start together once the owner has decided H; P5.2 and P5.3 run
side by side, each machine's holds one at a time; P5.4 states the verdicts; the integrator merges
the kept levers with their documents; with E (a) the candidate, P5.5, D.4's run, H4.1, both
release gates, the owner's acceptance and the tag. A finding that needs code goes to the
integrator.

### H. The owner's questions (defaults apply until decided)

1. **The release** (E). (a) ManyTalk 0.2.2 at the round's end should a lever be kept, with the
   baseline re-taken on the candidate, D.4's run if the profile changed and both release gates; no
   release when none is kept; (b) the kept levers wait on main. *Default and recommendation: (a).*
2. **The machines** (D.4). (i) The owner's Windows machine **is needed again**: for N4.1's tests and
   P5.1's smoke as data (about 5 hours), then about 10 holds of at most 60 minutes in one window
   (some 8 hours of the lock) once both branches are ready, the background as D57 left it; with E
   (a) the release gate (about 5 hours) and the archive at the tag, a second visit. Not before the
   owner has decided these questions; nothing of it is needed for this design. (ii) The owner's
   Linux machine: not needed. *Default and recommendation*: (i) as stated; (ii) none.
3. **The switch** (B.2). (i) Its form: (a) every item under `cfg(windows)`, off by default, macOS
   refusing the option as unknown; (b) accepted on macOS without effect, as D62's record had it,
   the release machine then measured (A.1 (ii)). (ii) Should the form not be kept: the switch ships
   alone on WS-N1.3's path, or not at all. *Default and recommendation*: (i) (a); (ii) it ships
   alone — the owner asked for it whatever the path (D62), and it costs the default nothing.
4. **The keep rules that are judgements** (A). (i) The heap's form against the base: 2 % on the
   reference suite or `interp`'s mean at both layouts, or any gain below 1 − σ; (ii) thin LTO: 2 %
   on `interp`'s mean or a suite at both layouts on one machine, or any gain below 1 − σ (D64:
   execution time decides); (iii) the commit charge within 10 %; (iv) should C.7's proof fail and
   the leak stay: the form measured on the release machine by A.1 (ii) (about 3 holds), or not
   kept. *Default and recommendation*: (i) and (ii) 2 %, a gain under it not worth a release's
   gates; (iii) 10 %; (iv) measured.
5. **Fat LTO** (B.3). (a) Named, its smoke reading as data; (b) measured beside thin, a pair more
   in every LTO command (about two holds more on the owner's Windows machine, one on the release
   machine). *Default and recommendation: (a)*: thin LTO imports what fat would inline across the
   crates, and the record has no reading of either at one unit.

The choices left to the owner's taste stand as proposed: the slices' numbers, the sets' and the
commands' names, the sections' headings.

### I. What the round does not do

No segment heap and no method cache (not kept, ADR-026 P4.4), no stack band and no study of it
(D60), `x86-64-v3` beyond B.7's recipe, no JIT, no Linux as a shipped platform, no change to any
machine's configuration (D55; the owner: "please ask before changing any configurations"), D39's
criteria unchanged. No host name, alias, account, share or absolute path in anything committed.

## Consequences

- On Windows the heap's accesses may lose the reservation's cost at 0.2.1's commit charge, the
  zeroed semispaces a switch away at 4 GiB a process; on macOS the heap's code stays 0.2.1's, shown
  by its digest.
- Both platforms may ship a thin-LTO build, its build time longer and recorded, the gates' release
  tests built the same way.
- `mt-platform` gains one `unsafe` block and no foreign function; no other crate gains `unsafe`.
- The kit projects split commands by their own records, repeats the scaling's runs, checks every
  one-unit build's layout, judges a candidate, proves a Windows-only change, and its soak counts
  every test.
- The owner's Windows machine is needed for one window of holds and, with a release, one gate.

## Alternatives

- *(d) as built on every platform* (B.1 (iv)): D65's rule (ii) on the release machine.
- *Windows copies of the accessors* (B.1 (iii)): two texts to keep in step.
- *The release machine measured for a Windows-only lever* (A.3 (a)): holds that read the layout.
- *A profile for the archive alone* (B.3 (c)): what ships would be neither measured nor tested.
- *Two sessions on the owner's Windows machine*, the levers first and the candidate after: a second
  window for rows the factorial reads in the first.

## Amendments to earlier ADRs

Pointers, each written by the slice that builds it (F): ADR-024 (B.6), ADR-026 (its follow-ups),
ADR-021 (E.4 (c)), ADR-007 (the note on `mt-platform`), ADR-011 (A.2's note of 2026-11-01).

## Open questions (defaults apply until decided)

The five questions are H's, decided by D69 below; nothing else is left open.

## Owner decisions (D69, 2026-11-06)

The owner, on H's five questions: "All as recommended". So:

1. **The release**: (a), ManyTalk 0.2.2 at the round's end should a lever be kept — the baseline
   re-taken on the candidate with its reshuffle beside every row, ADR-024 D.4's run if the release
   profile changed, the release gate over 1000 seeds on the release machine and, from a `git
   clone`, on the owner's Windows machine —; no release when none is kept (E).
2. **The machines**: (i) the owner's Windows machine as asked — WS-N4.1's tests and WS-P5.1's smoke
   as data, then about ten holds of at most 60 minutes in one window, their timings measurements,
   and with a release the gate and the archive at the tag, a second visit; (ii) the owner's Linux
   machine not needed (D.4).
3. **The switch**: (i) (a), every item under `cfg(windows)`, off by default, macOS refusing the
   option as unknown, so that the Mac's binary stays main's; (ii) should the heap's form not be
   kept, the switch ships alone on WS-N1.3's path (B.2).
4. **The keep rules**: (i) the heap's form at 2 % on the reference suite or `interp`'s geometric
   mean at both layouts on the owner's Windows machine; (ii) thin LTO at 2 % on `interp`'s mean or a
   suite at both layouts on one machine it ships to; (iii) the commit charge within 10 % of the
   base's; (iv) should C.7's proof fail and the leak stay, the form measured on the release machine
   by A.1 (ii), about three holds (A).
5. **Fat LTO**: (a), named, its smoke reading as data (B.3).

## Owner decisions (D70, 2026-11-06)

WS-P5.1's smoke runs (data, one round a configuration) read fat LTO ahead of thin on both machines:
on the owner's Windows machine `interp`'s geometric mean at 0.752 / 0.747 of the base's time against
thin's 0.834 / 0.815, its clean build 1.67 times the base's against thin's 1.09; on the release
machine 0.946 / 0.945 against thin's 0.987 / 0.952. The integrator asked whether to measure fat LTO
beside thin, D69's question 5 having left it named. The owner: "Measure fat beside thin". So:

1. `lto = "fat"` is a lever pair of its own beside thin in both sets (`lever-lto` on the release
   machine, `lever-p5` on the owner's Windows machine, where the heap's form with fat LTO runs
   beside its form with thin, so that whichever LTO is kept is read with the heap in the same
   session, A.1).
2. Of thin and fat, the one kept is the better by A.2's LTO row (2 % on `interp`'s mean or a suite
   at both layouts on one machine it ships to); should both pass, the faster at both layouts. The
   build's time, the binary's size and the gates' build steps are recorded, not checked (D64).
3. D69 item 5 is replaced; the budget (D.4) grows by the fat pairs, `plan`'s count WS-P5.1 reports.
