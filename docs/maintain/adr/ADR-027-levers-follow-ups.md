# ADR-027: The levers' follow-ups — a Windows-only heap path and its switch, thin LTO, the kit

Status: Accepted (2026-11-07) as built, with the departures in its slices' notes (D72): of the
round's levers one kept — the heap's access path for Windows alone, with D62's switch
`--zeroed-semispaces` for Windows alone and off by default —, thin and fat LTO not; ManyTalk 0.2.2
released on 2026-11-07, verified by the release gate over 1000 seeds on the release machine and,
from a `git clone`, on the administrator's Windows machine; fat LTO for the Windows build alone
recorded for a later round ("Verification at the release"). Since the administrator's decision
D187 (2026-12-11) the release profile takes thin LTO on every platform, fat LTO still not (the
amendment "Thin LTO measured again (D187)" at the end). Proposed on 2026-11-06,
written in a design round after ManyTalk 0.2.1's release by the administrator's decision D68,
documents only; its five questions (H) decided as recommended (D69, 2026-11-06). Date: 2026-11-06.
Spec: §34.4 (each cost measured separately), §29 (one heap, its collector), §28.4 (weak references);
ADR-026 (A.1, B.1, B.2, C, D, the decisions D62 to D67, its slices' notes and "Verification at the
release"), WS-N3.1's notes on its branch, ADR-024 (Context item 7, B.6, D.4), ADR-021 E.4 (c),
ADR-007, ADR-025 H.3; roadmap decisions D39, D45, D55, D61 to D68.

## Context

**The administrator's words** (2026-11-06, after 0.2.1's release; D68): "Please also clean up the
Mac. I assume Windows is no longer needed. Please state otherwise. Then continue with the
follow-ups." The follow-ups are the list that closes ADR-026's "Verification at the release":

| group | what the record left | where |
|---|---|---|
| the heap and the switch | a form of the heap's access path for Windows alone, the release machine's heap code unchanged; D62's run-time switch `--zeroed-semispaces` with it | D65 item 2, D66 item 2; branches `ws-n3.1` (0b144b5f, B.1 (c) and the switch) and `ws-n3.1-d` (e981731d, (d) on (c)) from f78360e5, merged onto the kit as `measure/n3.1-c` (7fde533f) and `measure/n3.1-d` (5b79cb93) |
| thin LTO | the release build read by execution time alone, the build's price recorded | D64 item 3; ADR-021 E.4 (c) |
| the kit | the scaling's even split in `plan`; the scaling bench repeating nothing; B.2's check missing the candidate's one-unit pair; `keep` without a family for a candidate; the step budget ending `WeakReferencesTest` in `gc_costs --only soak`; the inline loop's gap, 5 % in 0.2.0's session, closed in 0.2.1's | ADR-026's notes of P4.3 (findings 1 to 4), P4.4 (finding 6), P4.5 (findings 2 and 5) |

**What the record measured.** On the administrator's Windows machine B.1 (d) ran `interp`'s loops at
0.80 to 0.95 of the base's time under the reference executor (`garbage` 0.46) and the reference
suite at 0.910 / 0.898, the collector's pause per MB live at 0.34 to 0.44, and missed
`zeroed-semispaces` on 83 of 143 rows; under the switch its `interp` mean read 1.047 / 1.034 of V4's
(P4.3's finding 5, P4.4's finding 2). On the release machine (d)'s rule (ii) read false on two rows
(the reference suite 1.015 / 1.000, σ 0.013; the empty transaction inside 1.060 / 1.028, σ 0.037),
(c)'s on 63 (D65), because both reshaped the accessors every platform compiles (P4.4's finding 1).
All of it was measured on K (1ce847dd), at sixteen codegen units.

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

- *A lever confined to Windows* ships to the administrator's Windows machine alone, and on the
  release machine (ii) is replaced by a proof that its code did not change there (B.1, C.7): the
  release `manytalk` built from the lever's branch has main's code digest and hot offsets. Should
  the proof fail, the lever is not Windows-only: the leak is removed, or (ii) is measured there as
  WS-P4.2 measured the heap (question 4 (iv)).
- *The two levers of the administrator's Windows machine are read over one factorial session* (D.3):
  the base, the heap's form, thin LTO and both together. Each lever's rules read its own pair over
  the base; where the other lever is kept, they read the pair of both over the other's as well,
  since that is what ships. The guard rows run on all four pairs, so the candidate's guard rows are
  read in the same session whatever the verdicts, and a guard row above 1 + σ names its lever there
  (D63 item 1's "measured apart" is in the session).
- *Prices that D64 retired* (twice the build time, the 80 % share) are recorded, not checked.

The guard rows are ADR-026 A.1's: `platform_costs --only interp` under the reference executor and
on one worker, the reference suite and the suite at the machine's default worker count, `tx_costs
--only plain,rollback`, `family_costs --only scaling --workers 1,15`.

**A.2 Per lever.**

| lever (slice) | ships to | target rows | threshold | price |
|---|---|---|---|---|
| the heap's path for Windows alone (WS-N4.1) | the administrator's Windows machine; the release machine by the proof | ADR-026 A.2's heap rows: `interp` under both executors, the reference suite, `gc_costs --only heap` on 1 and 15 workers, `platform_costs --only commit`, D59's rows but the rollback of 10 001 entries | the reference suite or `interp`'s geometric mean at most 0.98 of the base's at both layouts (D62 item 4: against the base; question 4 (i)) | the commit charge of `run --eval '3 + 4'` and the suites' peaks within 10 % of the base's; the remainder against `zeroed-semispaces` recorded, not checked (D62 item 4) |
| D62's switch (WS-N4.1) | the administrator's Windows machine | none of its own: the heap's `interp` (reference executor), the reference suite and the charge under the switch, as data | none: the administrator's addition (D62), off by default | the default path's rows unchanged (read through the candidate); its 4 GiB stated |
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
  in step, the Windows copy run only on the administrator's machine.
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
each carve removed, the copy's test panics —; on the administrator's machine `mt-heap`'s and
`mt-platform`'s tests, both suites under both executors with and without the switch,
`MANYTALK_GC_STRESS=7` per package and `Conformance-LevelZero` at 97 under `--level0` (data).

*What porting costs* (Found 1, 2): the heap's commits of `ws-n3.1-d` apply to main's unchanged
`mt-heap`; reshaping them under the arm is the slice's work, about as many lines as the branch's
1 250 added lines of code; `placement.rs`, the one file P4.1's kit shares with the branch, takes
`measure/n3.1-d`'s resolution; the branch's documents are rewritten into this record's notes. The
one codegen unit and the timer touch no heap file but change what the numbers will be, so P4.3's
readings are history and P5.3 measures anew.

*Amended 2026-11-12 (ADR-032 A.2, A.4, E.9, F item 4; slice WS-R1P.2; the administrator's decision
D94):* the reservation arm's collector is the parallel copy (`mt_heap::gc_par`), the stopped workers
and the heap's copy threads in one stop, as on every other platform; the serial copier is the tests'
oracle alone. "The copier after each copy chunk" above becomes a view per copying thread: each
keeps its own view of the to-space and takes it again whenever an index it is about to use lies
past it — after its own carves, after taking words of an attempt label's chunk another thread
carved and installed (the label's open word, acquire and release), after taking a range from
another thread's donation deque (its mutex), for a deferred ephemeron another thread copied (the
ephemeron index's mutex) —, and the leader after each scan phase (the helpers' hand-in count, and
at the end the job's retraction). Each such index reached the thread through a synchronisation that
follows its carve, so the bump pointer the new view reads (acquire) covers it; an index past it is
still a broken argument, which the borrow's bounds check stops before anything is read. The
from-space is viewed once per collection, as before, and the body of an object is copied as one
subslice of each view. The commit ahead, `copy_bound`, counts the from-space's carved words, a
committed chunk's tail for each copying thread and the serial chunk once for each attempt label,
whose chunk the threads share; a carve past it commits on demand, as before
(`Reservation::carve`, which several threads may call at once). Off the arm a view is the space
and every new call is nothing. *Tests*: `mt-heap`'s copy against the oracle (`copy_tests`,
`tests/properties.rs`'s `at_every_count`) compiles and runs on the arm too, at 1, 4, 8 and 15
threads and at the counts the test knob `MT_COPY_COUNTS` lists (63 and 127 on the administrator's
machine), and the copy past `copy_bound` at the heap's default count on every platform.
*Verified 2026-11-13 on the administrator's Windows machine (slice WS-R1P.2; ADR-032's notes):*
those tests passed there at 1, 4, 8, 15, 63 and 127 threads, and with `Job::cover` made a no-op the
copy past `copy_bound` panicked at the view's bound (the negative control). `SharedHeap` keeps
its declared order on the arm (`repr(C)`): the reservation's `Space`, 56 bytes against 32, had
moved `active` and `threshold` past an AArch64 acquire load's offset (ADR-032 A.1).

**B.2 D62's switch** (WS-N4.1; ADR-024 B.6 as amended). As WS-N3.1 built it —
`HeapConfig::zeroed_semispaces`, `Space::zeroed` in the plain arm, `Heap::load_configured`,
`mt_boot::open_image_with` and `open_image_bytes_with`, `RuntimeOptions::zeroed_semispaces`, the
option `--zeroed-semispaces` beside `--workers` for `run`, `test`, `serve` and `verify --fixpoint`,
not for `build` and `inspect` (N3.1's reasons) —, off by default: 0.2.1's behaviour.

*Its form* (question 3): (a) **every item under `cfg(windows)`**, the option in the Windows build's
grammar and help alone, so that on macOS it is an unknown option (exit 2) and the Mac's binary stays
main's (Found 7); (b) D62's record, the option accepted on macOS without effect, so that a script
runs on both — at the price of a Mac binary whose run-time crates move, which the proof can no
longer pass and A.1 (ii) must then measure. *Recommended: (a)*: the administrator asked for "a CLI
switch for the Windows VM", and D68 for the release machine unchanged.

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
administrator's machine the commit charge with and without it (data).

*Amended 2026-11-12 (ADR-032 E.8, E.9; slice WS-R1P.3; the administrator's decision D94, the
review's M6 and N3):* since the heap's reservation follows its ceiling — each semispace reserving
the ceiling, a quarter of physical memory by default, 64 GiB of semispaces on the administrator's
Windows machine —, the switch keeps **today's 2 GiB a semispace** (`max_words` 2²⁸, the session's
`ZEROED_CEILING_WORDS`): its ceiling is at most 2 GiB, a threshold of at most 1 GiB, the default
quarter clamped to it, and `--heap-limit` above 2G with it is a usage error, as is `--heap-fixed`
above 1G (its reservation twice it; the slice's review, m3). Its price stays this
section's, about 4 GiB of commit at the heap's creation whatever the ceiling. On the reservation's
arm (B.1 (ii)) the reservation follows the ceiling, address space alone, the 16 MiB commit steps
ahead of the carves unchanged; the pages a shrink gives back are decommitted
(`Reservation::decommit_from`, ADR-007's note of this date) and committed again by the next carve
or the copy's commit ahead; `copy_bound`'s count of a parallel copy's tails is WS-R1P.2's.

*Amended 2026-11-19 (ADR-034 C.4; slice WS-RC3):* under the switch the sliding compaction's side
tables are zeroed allocations over the reservation's share, about 45 MiB at 2 GiB a semispace,
committed whole when the first compaction makes them and freed when the heap gives them back; the
4 GiB commit at the heap's creation is unchanged, and under `--gc-compact auto` the threshold may
reach C′ of the 2 GiB ceiling, about 1.96 GiB, where the copy held 1 GiB. On the reservation's arm
the tables are reservations of their own (ADR-024 B.6's amendment).

*Amended 2026-11-20 (ADR-034 C.6; the administrator's decision D125, "Halve its semispaces"; slice
WS-RC4):* under the switch each semispace is half the ceiling (`max_words` C/2), so that the
commit at the heap's creation is the ceiling's — 2 GiB at most, where it was about 4 GiB at any
ceiling —, and the ceiling bounds the semispaces' commit; a compaction's side tables, about 1.1 %
of the ceiling, are committed above it once the heap has compacted (D126, "Keep half, document
it"), where on the reservation's arm the ceiling bounds the whole charge (D124).
C′ is capped by the reservation, so the threshold's bound is C/2 under every setting and the live
set the switch holds lies below half the ceiling: about 1 GiB at 2 GiB, where WS-RC3's reached
about 1.96 GiB. The side tables are made over the halved semispace's share, about 22.5 MiB at 2
GiB. The ceiling's maximum of 2 GiB and `--heap-fixed`'s of 1 GiB are unchanged.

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
not measured: a smoke reading of it as data (P5.1), its pair in the holds only on the
administrator's word (question 5).

*The layouts*: L1 is the reseeded build (`-C metadata=placement-N`, C.1 of ADR-026), with B.2's
check at every one-unit build (C.3): where the seed leaves `step::<Plain>` in place, L1 is `fn-32`.
*The price, recorded*: a clean `cargo build --release -p manytalk` at L0, three rounds a machine,
the binary's size, and at the release the gates' step 0 and the stage gates' wall times. *D.4's
run*: should thin LTO be kept, ADR-024 D.4's run without the ARMv8.1 atomics on the candidate (point
5), its instruction counts beside 0.2.1's (`ldaxr` 481, `stlxr` 1 713, `casal` 20, `ldaddal` 1);
whether the precompiled library's atomics, now imported by LTO, keep their LSE forms (point 8) is
to be verified there. *Files*: `Cargo.toml`'s two profile lines, ADR-021 E.4 (c)'s note,
`docs/maintain/development.md`'s profile row.

*Amended by D187* (2026-12-11): option (a), thin LTO, measured again and taken; fat LTO not (the
amendment "Thin LTO measured again (D187)" at the end).

### C. The kit's fixes and answers (WS-P5.1)

**C.1 `plan`'s split** (P4.3's finding 1, P4.2's finding 1). A split command's records come before
its parent's share: from its own set, then from any set of the records, and only then from
`SPLIT_FROM`, whose shares become each machine's measured ones — the scaling's one-worker half
0.57 on the administrator's Windows machine (85.9 s against 64.9) and 0.555 on the release machine
(76.4 against 61.2), `interp`'s executors from P4.2's one-executor invocations (65 to 78 s). *Test*:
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

**C.8 The round's sets** in the driver: `lever-p5` (D.3, the administrator's Windows machine) and
`lever-lto` (the release machine), from A.2's rows; `plan` and `keep` over both.

### D. The protocol

**D.1 The commits.** K′ is main with WS-P5.1 merged: its `manytalk` main's byte for byte
(`--expect-default` the release machine's `096a6a30…`, WS-P4.5's L0; on the administrator's Windows
machine the code sections' digest P5.1's smoke reads). Every measured build is a merge onto K′, so
it carries the kit (P4.1's finding 2): `measure/heap` (WS-N4.1), `measure/lto` (the lever branch),
`measure/heap+lto`, `measure/switch` (N4.1's switch commits alone); `zeroed` is K′ with the feature
`zeroed-semispaces`.

**D.2 The layouts**: C.1's seed found again on K′ (`platform_study.py seed`; N = 1 on both machines
for 0.2.1's candidate), B.2's check at every build (C.3).

**D.3 The sessions.**

- *The administrator's Windows machine, `lever-p5`*: base, heap, lto and heap+lto at L0 and L1 on
  every target and guard row — five rounds; three for the scaling rows, the collector's heap rows,
  the clean build and the longest benches (ADR-026's notes of P4.1, departure 13) —; `zeroed`, heap
  under the switch and the switch alone on `interp` under the reference executor, the reference
  suite and the charge, as data. One session: the candidate is in it whatever the verdicts.
- *The release machine, `lever-lto`*: base and lto at L0 and L1, the targets at five rounds, the
  guard rows at three (D63 item 2), the clean build at L0; `diag.inline-gap` (C.6) in one hold;
  C.7's proof of the heap's branch as a build-only part outside the holds.
- *Quiet, holds, records*: as ADR-026 C.3 — D55's limits (1 % on the administrator's Windows
  machine, 5 % on the release machine) with WS-P4.2's start rule of 60 s, the settle and the floor
  before each part, a run at the limit repeated once and kept marked; each hold at most 60 minutes,
  projected at most 48 by `plan`, one at a time per machine in the integrator's windows, started
  detached on the administrator's Windows machine with ProBalance's state read before it; D.7's line
  a run, the records outside the repository; C.3's band watch.
- *Results*: `RESULTS.md` sections "The levers' follow-ups (ADR-027): the release machine", "…:
  the administrator's Windows machine" and "…: the verdicts", whose headings do not name the
  baseline; the slices' notes are this record's.

**D.4 The budget** (projected from P4.1's per-command costs; `plan` fixes it from P5.1's smoke):

| machine | holds | what |
|---|---:|---|
| the administrator's Windows machine | about 10, some 8 hours of the lock, one window | four pairs on the guard rows and both levers' targets, the heap's rows on three pairs, the data configurations on three rows. Beside them, as data: N4.1's tests (about 2 hours) and P5.1's smoke (about 3); with a release the gate from a `git clone` (about 5 hours) and the archive at the tag |
| the release machine | about 3, some 2.5 hours | `lever-lto` and the gap's command; the proof by builds alone; with a release 4 more (the baseline over two layouts, as WS-P4.5's), D.4's run if the profile changed and the gate (about 3.2 hours) |
| the administrator's Linux machine | none | nothing of the round ships there |

*Why so few*: the heap's form is shown on the release machine by its code, not by holds; the
factorial shares one base pair across both levers and holds the candidate, which in ADR-026's
round took a second window of four holds; the data configurations run on three rows, not on the
heap's whole set; no cache, timer or segment heap remains to measure. ADR-026's levers took 21
holds on the administrator's Windows machine and 10 on the release machine.

### E. The release

*Options*: (a) **ManyTalk 0.2.2** at the round's end, should a lever be kept: the version
(`Cargo.toml`'s workspace version, the release gate's `release_version`, the CHANGELOG's cut); the
§34.4 baseline re-taken on the candidate with its reshuffle beside every row (ADR-026 C.2) —
`tools/baseline_check.py` refuses a baseline older than any code change, a Windows-only one
included —; D.4's run if the profile changed; the release gate over 1000 seeds on the release
machine and, from a `git clone`, on the administrator's Windows machine; the administrator's
acceptance; the tag and both archives, replacing 0.2.1's (D45). (b) **The kept levers wait on main**
for the next release, main's baseline reading "re-measure" until then. With no lever kept, the kit's
fixes ship nothing and no release follows. *Recommended: (a)*: the Windows heap reaches the people
who run 0.2.1 there only through a release, thin LTO's gain both platforms, and the gates are
0.2.1's.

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
- `docs/learn/getting-started.md`: section 3's switch paragraph, Windows-only (WS-N4.1, merged with its
  lever); `docs/maintain/development.md`: the profile row, the kit's `same-code` and sets, the crate rows of
  `mt-heap` and `mt-platform`; `docs/understand/architecture.md`: the platform layer's paragraph (the heap's
  access on Windows); `CONTRIBUTING.md`: a change confined to Windows proves the Mac's code
  unchanged with `same-code`; `README.md`'s status, `docs/maintain/roadmap.md` and `CHANGELOG.md` the
  integrator's, a line per kept lever at its merge.

### G. The slices

**G.1 Streams** (`docs/maintain/development.md`'s ownership; ADR-026 F.1's precedent): the Windows heap and
the switch WS-N's, WS-N3.1's successor, `mt-heap`'s files (WS-A's) in commits of their own and
`cli.rs`'s arm a small separate change (the integrator's file); the kit, the lever branch and the
measurements WS-P's; the version WS-H's.

**G.2 The slices.**

| slice | size | files | machines | after |
|---|---|---|---|---|
| WS-P5.1, the kit and the LTO lever | M | C.1 to C.8 (`tools/platform_study.py` and its tests, `benches/family_costs.rs`, `benches/gc_costs.rs`, `benches/support/`, a test in `crates/mt-conformance/tests/`); the branches `lever-lto-thin` and `lever-lto-fat` (one profile line each, `optimised`'s `lto = false`); its notes; rows for `docs/maintain/development.md` and `CONTRIBUTING.md` to the integrator | the release machine (smoke, C.1's seed, fat's data); the administrator's Windows machine (smoke, data) | this record merged, its defaults applying |
| WS-N4.1, the heap for Windows alone and the switch | L | B.1's and B.2's files; ADR-024 B.6's, ADR-007's and ADR-011's notes; getting-started's paragraph | the Mac (C.7's proof); the administrator's Windows machine for its tests (data) | this record merged; C.7 from P5.1's branch |
| WS-P5.2, the release machine | M | its `RESULTS.md` section; its notes | the release machine, about 3 holds | P5.1 merged; N4.1's branch ready (the proof) |
| WS-P5.3, the administrator's Windows machine | L | its `RESULTS.md` section; its notes | the administrator's Windows machine, about 10 holds in one window | P5.1 merged; N4.1's branch and the lever branch ready |
| WS-P5.4, the verdicts | S | `RESULTS.md`'s verdicts; its notes; the kept profile lines with ADR-021 E.4 (c)'s note; ADR-026's pointer; the kept levers' sentences (WS-H's files, commits of their own) | the Mac, documents only | P5.2, P5.3 |
| WS-P5.5, the baseline on the candidate (E (a)) | M | `RESULTS.md`'s "ManyTalk 0.2.2: the §34.4 baseline (release candidate …)"; its notes | the release machine, about 4 holds | the kept levers merged, the candidate cut |
| WS-H4.1, the version (E (a)) | S | `Cargo.toml`'s version, `scripts/release-gate.sh`'s `release_version` (WS-D's file, a commit of its own), the CHANGELOG's cut, the archives' names | the Mac | P5.4 |

**G.3 The order.** P5.1 and N4.1 start together once the administrator has decided H; P5.2 and P5.3
run side by side, each machine's holds one at a time; P5.4 states the verdicts; the integrator
merges the kept levers with their documents; with E (a) the candidate, P5.5, D.4's run, H4.1, both
release gates, the administrator's acceptance and the tag. A finding that needs code goes to the
integrator.

### H. The administrator's questions (defaults apply until decided)

1. **The release** (E). (a) ManyTalk 0.2.2 at the round's end should a lever be kept, with the
   baseline re-taken on the candidate, D.4's run if the profile changed and both release gates; no
   release when none is kept; (b) the kept levers wait on main. *Default and recommendation: (a).*
2. **The machines** (D.4). (i) The administrator's Windows machine **is needed again**: for N4.1's
   tests and P5.1's smoke as data (about 5 hours), then about 10 holds of at most 60 minutes in one
   window (some 8 hours of the lock) once both branches are ready, the background as D57 left it;
   with E (a) the release gate (about 5 hours) and the archive at the tag, a second visit. Not
   before the administrator has decided these questions; nothing of it is needed for this design.
   (ii) The administrator's Linux machine: not needed. *Default and recommendation*: (i) as stated;
   (ii) none.
3. **The switch** (B.2). (i) Its form: (a) every item under `cfg(windows)`, off by default, macOS
   refusing the option as unknown; (b) accepted on macOS without effect, as D62's record had it,
   the release machine then measured (A.1 (ii)). (ii) Should the form not be kept: the switch ships
   alone on WS-N1.3's path, or not at all. *Default and recommendation*: (i) (a); (ii) it ships
   alone — the administrator asked for it whatever the path (D62), and it costs the default nothing.
4. **The keep rules that are judgements** (A). (i) The heap's form against the base: 2 % on the
   reference suite or `interp`'s mean at both layouts, or any gain below 1 − σ; (ii) thin LTO: 2 %
   on `interp`'s mean or a suite at both layouts on one machine, or any gain below 1 − σ (D64:
   execution time decides); (iii) the commit charge within 10 %; (iv) should C.7's proof fail and
   the leak stay: the form measured on the release machine by A.1 (ii) (about 3 holds), or not
   kept. *Default and recommendation*: (i) and (ii) 2 %, a gain under it not worth a release's
   gates; (iii) 10 %; (iv) measured.
5. **Fat LTO** (B.3). (a) Named, its smoke reading as data; (b) measured beside thin, a pair more
   in every LTO command (about two holds more on the administrator's Windows machine, one on the
   release machine). *Default and recommendation: (a)*: thin LTO imports what fat would inline
   across the crates, and the record has no reading of either at one unit.

The choices left to the administrator's taste stand as proposed: the slices' numbers, the sets' and
the commands' names, the sections' headings.

### I. What the round does not do

No segment heap and no method cache (not kept, ADR-026 P4.4), no stack band and no study of it
(D60), `x86-64-v3` beyond B.7's recipe, no JIT, no Linux as a shipped platform, no change to any
machine's configuration (D55; the administrator: "please ask before changing any configurations"),
D39's criteria unchanged. No host name, alias, account, share or absolute path in anything
committed.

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
- The administrator's Windows machine is needed for one window of holds and, with a release, one
  gate.

## Alternatives

- *(d) as built on every platform* (B.1 (iv)): D65's rule (ii) on the release machine.
- *Windows copies of the accessors* (B.1 (iii)): two texts to keep in step.
- *The release machine measured for a Windows-only lever* (A.3 (a)): holds that read the layout.
- *A profile for the archive alone* (B.3 (c)): what ships would be neither measured nor tested.
- *Two sessions on the administrator's Windows machine*, the levers first and the candidate after: a
  second window for rows the factorial reads in the first.

## Amendments to earlier ADRs

Pointers, each written by the slice that builds it (F): ADR-024 (B.6), ADR-026 (its follow-ups),
ADR-021 (E.4 (c)), ADR-007 (the note on `mt-platform`), ADR-011 (A.2's note of 2026-11-01).

## Open questions (defaults apply until decided)

The five questions are H's, decided by D69 below; nothing else is left open.

## The administrator's decisions (D69, 2026-11-06)

The administrator, on H's five questions: "All as recommended". So:

1. **The release**: (a), ManyTalk 0.2.2 at the round's end should a lever be kept — the baseline
   re-taken on the candidate with its reshuffle beside every row, ADR-024 D.4's run if the release
   profile changed, the release gate over 1000 seeds on the release machine and, from a `git
   clone`, on the administrator's Windows machine —; no release when none is kept (E).
2. **The machines**: (i) the administrator's Windows machine as asked — WS-N4.1's tests and
   WS-P5.1's smoke as data, then about ten holds of at most 60 minutes in one window, their timings
   measurements, and with a release the gate and the archive at the tag, a second visit; (ii) the
   administrator's Linux machine not needed (D.4).
3. **The switch**: (i) (a), every item under `cfg(windows)`, off by default, macOS refusing the
   option as unknown, so that the Mac's binary stays main's; (ii) should the heap's form not be
   kept, the switch ships alone on WS-N1.3's path (B.2).
4. **The keep rules**: (i) the heap's form at 2 % on the reference suite or `interp`'s geometric
   mean at both layouts on the administrator's Windows machine; (ii) thin LTO at 2 % on `interp`'s
   mean or a suite at both layouts on one machine it ships to; (iii) the commit charge within 10 %
   of the base's; (iv) should C.7's proof fail and the leak stay, the form measured on the release
   machine by A.1 (ii), about three holds (A).
5. **Fat LTO**: (a), named, its smoke reading as data (B.3).

## The administrator's decisions (D70, 2026-11-06)

WS-P5.1's smoke runs (data, one round a configuration) read fat LTO ahead of thin on both machines:
on the administrator's Windows machine `interp`'s geometric mean at 0.752 / 0.747 of the base's time
against thin's 0.834 / 0.815, its clean build 1.67 times the base's against thin's 1.09; on the
release machine 0.946 / 0.945 against thin's 0.987 / 0.952. The integrator asked whether to measure
fat LTO beside thin, D69's question 5 having left it named. The administrator: "Measure fat beside
thin". So:

1. `lto = "fat"` is a lever pair of its own beside thin in both sets (`lever-lto` on the release
   machine, `lever-p5` on the administrator's Windows machine, where the heap's form with fat LTO
   runs beside its form with thin, so that whichever LTO is kept is read with the heap in the same
   session, A.1).
2. Of thin and fat, the one kept is the better by A.2's LTO row (2 % on `interp`'s mean or a suite
   at both layouts on one machine it ships to); should both pass, the faster at both layouts. The
   build's time, the binary's size and the gates' build steps are recorded, not checked (D64).
3. D69 item 5 is replaced; the budget (D.4) grows by the fat pairs, `plan`'s count WS-P5.1 reports.

## The administrator's decisions (D71, 2026-11-06)

With fat LTO's pairs (D70) and the long commands split so that no hold passes 48 projected minutes,
`plan` put `lever-p5` at 24 holds (921 minutes) on the administrator's Windows machine and
`lever-lto` at 6 (244 minutes) on the release machine, about twice D69's budget there. The
integrator put three variants to the administrator: E5, 15 holds (about 9.8 hours) and 5 on the
release machine (about 3.3 hours); B′, 19 holds (about 11.7 hours), the guard rows alone at three
rounds; and A, as built. The administrator: "E5: 15 holds, ~9.8 h". So:

1. On the administrator's Windows machine (`lever-p5`): A.1's guard commands at three rounds (D63
   item 2's form), `interp`, the suites and `tx_costs` whole commands again; the heap's own target
   rows — `gc_costs --only heap`, `platform_costs --only commit`, D59's scheduling and layers rows —
   over the thin group alone, so that the heap's form with fat LTO is read on the guard rows only;
   D59's rows at three rounds; the data configurations (`zeroed`, `switch`, `heap+switch`) at L0
   alone: 15 holds, about 588 minutes, none above 48 projected.
2. On the release machine (`lever-lto`): the guard rows at three rounds: 5 holds, about 199 minutes.
3. The levers' target rows keep five rounds; the rules (A.1, A.2, D69 item 4, D70) are unchanged.

## Implementation notes of slice P5.1 (ADR-027, 2026-11-06)

Slice WS-P5.1 built C's kit fixes and answers and B.3's lever branches on main 59fdbe2d (D69),
measuring only: each part a commit of its own with its tests — C.7's `same-code` (3e5173fb, sent
to the integrator for WS-N4.1 at about 13:56), C.1's split (8e395dde), C.3's one-unit check
(6456fc80), C.4's families with C.8's sets (5bbe4a8a, a2d53897), the benches' C.2, C.5 and C.6
(7e21c5b1), `keep`'s reading of a table between doits' lines (d132a824), and after the smoke
runs, by the integrator's ruling and the administrator's decision D70, the scaling a body a command
and fat LTO's pairs in both sets (55aedfa2), `lever-p5`'s long commands in parts (c4c5843b) and the
sets as the administrator's decision D71 has them (1613f268) — and the lever branches
`lever-lto-thin` (d35594d6) and `lever-lto-fat` (0f569fa9), one commit each from 59fdbe2d. Nothing
ships: the release `manytalk` built from the slice's tree is main's byte for byte. Every timing
below is data, never a measurement: the slice's runs were smoke runs and diagnostics, without holds.

**What landed, by part.**
- *C.7 `same-code`* (`tools/platform_study.py same-code --build base=COMMIT --build lever=COMMIT
  --builds DIR [--json]`): each commit's release `manytalk` and image built in the tree a lever
  set builds its L0 in (`tree_name`, so that a base pair's L0 serves both), on Windows with the
  linker's map and its own commit's `tools/pe_imports.py --check`; compared: the code sections'
  digest (`code_digest`), the symbol tables — names and sizes, the sizes the gaps between `nm -n`'s
  addresses, since a Mach-O's symbol table holds none (on Windows the map's publics) —, the hot
  functions' addresses and page offsets, and the images; the files' SHA-256s printed beside them,
  never deciding. A fact not read on either side is not the same: nothing is proved by it. Exit 0
  when all four are the same, 1 on a difference. Tested on Mach-O fixtures that differ in a data
  section (the same code) and in `__text` (different), each fact deciding alone, and `nm`'s and a
  map's reading. End to end on the release machine (main 59fdbe2d against 3e5173fb): the same —
  the file `096a6a305cb31cab…`, the code sections `decaf01bef4f0b03…`, 7 944 symbols,
  `step::<Plain>` at 0x10009a1bc (page offset 8 636), the image `d9f88bba…`; 36 s for both builds.
- *C.1 `plan`'s split*: a command's own records first — of its own set, then of any set the
  records hold — and only then its machine's measured share of the command it was split from
  (`SPLIT_SHARES`, `split_source`: on the administrator's Windows machine the scaling's one-worker
  half 0.597 and its 15-worker half 0.451 of P4.1's smoke's `G.family_costs`, `interp`'s executors
  0.595 and 0.593; on the release machine 0.608 and 0.487, `interp` 0.699 on one worker and 0.766
  under the reference executor; the even split elsewhere), the share taking the bench's part and
  each half paying the driver's readings and settle whole (departure 1). Re-projected from
  P4.3's records, its candidate session's C03 commands move from 45.9 to 48.1 minutes against the
  50.0 it ran (−3.8 %); the test is modelled on those records, and `plan` prints the commands it
  took a share for.
- *C.2 the scaling's brackets* (`benches/family_costs.rs`, `support::bracketed_rounds`,
  `support::print_brackets`): every timed run of `scaling` and of its warm table goes through the
  support's `Bracketer` — a run read at the marking level repeated (`--tries N`), the last try kept
  marked when every try was —, the section's brackets listed after its table with the summary
  `plan` reads; `--brackets off` (and `--quick`) runs them back to back as before. The `Bracketer`
  takes its reading as a function, the machine's in the benches and a script's in the test
  (`tests/bench_support.rs`, the support included by its path: a busy first try repeated and the
  second kept unmarked; two doits alternating, a run kept marked when both tries read so).
- *C.3 B.2's check over every one-unit build* (`tree_one_unit`): one unit read from what a build
  builds — its Cargo variables (`CARGO_PROFILE_RELEASE_CODEGEN_UNITS`, the interpreter's crate's
  `…_PACKAGE_MT_INTERP_CODEGEN_UNITS`), else its tree's `Cargo.toml` (the release profile's
  `codegen-units`, or the interpreter's crate's override) —, whatever its role, so that the base,
  the candidate and the LTO builds of main's profile get the check at L1; the outcome is each
  build's record's `units`. Tested on stub trees of one and sixteen units, a base and a candidate
  of each, and a one-unit candidate whose seed leaves `step::<Plain>` in place taking `fn-32`.
- *C.4 `keep`'s families*: `--build ROLE:LEVERS=COMMIT` (`candidate:heap+lto`; a set may declare
  them, `Study.combines`) names the levers a role combines, recorded in every run's and hold's
  record; `keep` prints beside a candidate's (ii) each named family's (i) and (iii) on its rows
  (`family_rules`: `interp`'s mean, the suites, the probe, the prices); a lever that a candidate
  combines with another lever of the set is read over that lever's pair as well (A.1's factorial:
  the pair of both over the other's, its (ii) and its rules); the family `lto` (A.2: `interp`'s
  mean or a suite at most 0.98 at both layouts, the clean build's time and the binary's size
  recorded); the heap read against the base (D62 item 4: the reference suite or `interp`'s mean,
  the commit charge and the suites' peaks within 10 %), its remainder against zeroed-semispaces
  recorded beside it; `zeroed`, `switch` and `heap+switch` data with no rule of their own; the
  codegen unit's twice the build and 80 % share printed as "recorded (D64)"; the diagnostics'
  commands (`diag.`) not read. Tested on a candidate's records (the codegen unit and the timer:
  P4.3b's and P4.4's case), a factorial session's (each lever over the other's pair) and the
  recorded prices.
- *C.5 the soak's budget* (`gc_costs`, `support::image::soak_pass`): verified first (below); a
  class's run that spends the step budget is followed by its tests, each in a run of its own, as
  `manytalk test` gives them, every selected test counted and the table's last column naming how
  many ran apart (departure 2); a run that fails otherwise is not counted, as before. Tested over a
  stub runner whose second class ends at the budget.
- *C.6 every doit's line* (`support::image::doit_line`, `invocation_size`): every doit through the
  support prints one `- doit: LABEL argv=N env=M …` line — N its command line's bytes, each
  argument with its NUL, M its environment's `KEY=VALUE`s with theirs, as the process starts with
  them —, the counts and the clock after them where read (before, the line came only with counts
  or a clock). Tested: the line's format and the sizes of a command with a set and a removed
  variable.
- *C.8 the sets*: `lever-p5` (the administrator's Windows machine) — the base, `heap`, `lto` and
  `candidate` (both levers) at L0 and L1 on every target and guard row (A.1's guard rows, the
  heap's `heap.gc_costs`, `heap.commit`, `heap.d59-sched` and `heap.d59-layers`), five rounds and
  three for the scaling rows, the collector's heap rows and the longest bench; the commit charge
  (`heap.charge`) under every configuration; the clean build at L0 (`lto.build`, the base's and
  thin LTO's, three rounds); and as data `zeroed` (the base with the feature), `switch` (the
  switch's commits alone, run with `--zeroed-semispaces`) and `heap+switch` (the heap's builds
  under the switch) on `data.interp-reference` and `data.suite-reference` beside the base and heap
  pairs, three rounds (departure 4); `lever-lto` (the release machine) — the base and `lto`, the
  targets at five rounds, the guard row `G.tx_costs` at three and the scaling at its own three
  (departure 5), the clean build at L0, and `diag.inline-gap` (C.6: `diag.inline-gap.bench`, the
  scaling bench on 15 workers with `--brackets off`, and `diag.inline-gap.doit`, G.5's cold doit
  of 10 µs bodies through `manytalk run --workers 15`, `family_costs`' `g5` text character for
  character, on the tag v0.2.0's tree and the base's, three rounds), which a hold runs only where
  `--build v0.2.0=v0.2.0` names that tree (`Study.optional`, `without_unnamed`; departure 6).
- *After the smoke runs* (the integrator's ruling of about 17:30 and the administrator's decision
  D70 of 17:12, fat LTO measured beside thin): `family_costs`' scaling takes `--bodies 1,10,100`
  (`support::wants_body`) and A.1's scaling guard rows are one command a worker count and body
  (`G.family_costs-1-10us`, `scaling_rows`), each projected where it has no records of its own by
  its body's measured share of its worker count's command (0.27 to 0.42, `SPLIT_SHARES`), a chain
  of splits compounded (`split_chain`); `lto-fat` is a lever pair of `lever-lto` and of `lever-p5`,
  and `candidate-fat` (the heap with fat LTO, `Study.combines`) beside `candidate` in `lever-p5`, so
  that whichever LTO is kept has its combination with the heap in the session; `keep` reads both
  under the family `lto` and prints them side by side (`lto_forms`: each one's (i) and `interp`'s
  mean, and fat over thin). Twelve builds on every row of `lever-p5` took 24 holds in 921 projected
  minutes (15.4 hours, with its long commands split to fit a hold: c4c5843b), about twice D69's
  approval, and the administrator chose among the integrator's projected variants (D71, 17:40):
  **the sets as built at the slice's end** (1613f268) — `lever-p5` A.1's guard commands whole at
  three rounds over all six pairs, the heap's own target rows (`heap.gc_costs`, `heap.commit`, D59's
  sched rows, its futures demo a command of its own, and its layers, D59's at three) over the thin
  group alone (the base, the heap, thin LTO and their combination; heap with fat LTO read on the
  guard rows), the commit charge and the clean build as A.2's prices, and the data configurations at
  L0 alone; `lever-lto` A.1's guard commands at three rounds. Commands of one `together` key go into
  one hold (the inline gap's two programs alternate), and `keep` reads a data configuration at L0
  over the base and its reference (`data_l0`: the heap under the switch over the heap, the switch
  alone over zeroed). A test projects D71's holds from the smoke runs' records, reduced to a
  fixture.
- *B.3's lever branches*: `lever-lto-thin` — `[profile.release] lto = "thin"` and
  `[profile.optimised] lto = false` — and `lever-lto-fat` — `lto = "fat"`, the same `optimised`
  line —, one commit each from 59fdbe2d.

**Verification** (the brief's, and B.3's and C's "to be verified").
- *The default build is main's*: the release `manytalk` built from the slice's tree is main's
  byte for byte on the release machine (`096a6a305cb31cab…`, WS-P4.5's L0; `same-code` and every
  smoke part's `--expect-default`), and on the administrator's Windows machine its code sections are
  main's (`a914afa36ec1d799…`: `same-code` there, 26 766 symbols and the hot offsets the same),
  where the files differ (`80bf57f3…` against `cf4b8217…`, which `same-code` prints and does not
  check: a PE file carries more than its code); every image built from the slice's trees and the
  levers' is main's, `d9f88bba…6fe724`. The suites count main's 1 817 tests, 1 726 passed and
  91 skipped, under both executors at every layout of the release machine's smoke.
- *What `profiling`, `bench` and `optimised` inherit* (Found 4, B.3), read from `cargo build -v`
  on `lever-lto-thin`: `-C lto=thin` reaches the final artifact of `release` (`manytalk`),
  `profiling` (with `-C debuginfo=line-tables-only`), `bench` (every bench binary: `bench`
  inherits `release`) and `cargo test --release` (every test binary), the libraries built with
  `-C linker-plugin-lto` (bitcode only); `optimised` with the branch's `lto = false` gets `-C
  embed-bitcode=no` at sixteen units, and without that line it would inherit `-C lto=thin` at
  sixteen (checked with the line removed, not committed) — so the line is needed, as B.3 says.
- *What thin LTO inlines across the crates that one unit does not* (B.3), from the assembly the
  Mac emits for `x86_64-pc-windows-msvc` (`--emit=asm`, a no-op linker; at one unit a crate each
  crate's own, under thin LTO every module of the final link after LTO, the standard library's
  among them): main's build calls `Reservation::committed_words` at 1 819 sites in eight crates —
  `mt_interp` 1 083, `mt_facilities` 190, `mt_boot` 171, `mt_authority` 137, `mt_heap` 107,
  `mt_values` 94, `manytalk` 21, `mt_tx` 16 —, rustc's own cross-crate inlining taking none of
  them; after thin LTO none is left. Every call or jump from one crate's code into another's
  falls from 42 593 sites to 27 650 (the `.llvm.N` suffixes of ThinLTO's promoted symbols read
  as their originals); among those removed entirely: `SharedHeap::oop_body` (876 sites),
  `class_index_of` (314) and `locate` (124), `Space::shape_at` (97) and `Space::load` (65), the
  barrier's `slot_ok` (546) and `write_slot_trusted` (433), the standard library's futex
  `Mutex::wake` (638), `Formatter::write_str` (211), the allocator's shims `__rust_alloc`
  (1 552) and `__rust_dealloc` (9 102 to 64), and `Arc`'s `drop_slow` of the scheduler's and
  the ledger's tables. On Windows the two levers overlap as Found 3 says: thin LTO alone removes
  the calls B.1 (c) removes.
- *C.5's answer* (the composition, not the test nor the runtime), on K′'s tree — main's binary,
  the slice's tree building it byte for byte —, its L0 and L1 (seed 1), each class composed as
  `gc_costs --only soak` composes it and each of its tests in a run of its own, `manytalk run
  --workers 15` (2026-11-06 14:13 to 14:22 under the Mac's measuring lock; data):
  - `WeakReferencesTest` (the selection's 119th class, ten tests): composed, the run answered at
    L0 after 19.8 s (18.1 s of tests, 83 collections) and spent the step budget at L1 after 5.5 s;
    each test in a run of its own answered at both layouts — the two retried attempts' tests
    (R-28.4-01, -04: their spins) 8.9 to 14.2 s of tests' time each, the other eight 4 to 36 ms;
    four of the ten not succeeding here at both layouts, alone as composed.
  - `ActorDiagnosticsTest` (the 2nd, three tests), "read the same way": composed one pass and each
    test alone, every run answered at both layouts, all three succeeding (5 to 129 ms); composed
    three passes in one run as `sched_costs`' horizon composes it (three runs a layout), 53 to 57 s
    a run with 2 of its 9 tests not succeeding and 434 collections at both layouts, and once at L0
    the step budget spent — WS-P4.5's failure at L1 was that composition, its outcome varying run
    by run, not by layout.
  So a class's tests share one run's budget of the worker that runs it, which `manytalk test`
  gives each test alone; every test fits a run of its own. The fix is the bench's (C.5 above).
- *C.1's seed on K′* (the slice's tree, `platform_study.py seed`): 1 on both machines — on the
  release machine `-C metadata=placement-1` moves `step::<Plain>` from page offset 8 636 to 5 772
  in its 16 KiB page (`send_at::<Plain>` kept at 2 880), on the administrator's Windows machine from
  736 to 1 344 in its 4 KiB page.
- *B.2's check at every one-unit build* (C.3) in the smoke runs' preparation: the seed moved
  `step::<Plain>` in every one-unit build's L1 but one — on the administrator's Windows machine the
  zeroed-semispaces build's (2 736 at L0 and reseeded), whose L1 was so its `fn-32` (1 632): the
  first build of the kit to need B.2's fallback.

**The smoke runs** (data, never measurements: `run SET --runs 1 --no-hold --seed 1`, end to end,
the builds of departure 10).
- *The release machine*, `lever-lto` (2026-11-06 14:24 to 15:08 under the Mac's measuring lock,
  taken by the slice's own wrapper, no quiet waits; `--warm-ms 300`, as WS-P4.2's holds; fat LTO
  beside thin as `--extra lto-fat=… --extra-only G.interp-reference,G.interp-1,lto.build`): 39 runs,
  every one exit 0; the default build's check held (`096a6a30…`), every image main's but v0.2.0's
  own (`469685d6…`), the seed moved `step::<Plain>` at every one-unit L1 (the base's 8 636 to
  5 772, thin LTO's 1 480 to 15 136, fat's 13 424 to 5 304). Readings of 3 to 24 % beside other
  slices' work on the Mac. Read by `keep` over its records, one round a configuration: thin LTO's
  `interp` mean 0.987 / 0.952 (σ 0.035), the reference suite 0.908 / 0.939 and the suite on 15
  workers 0.963 / 1.020 (σ 0.053 to 0.060); the scaling's rows 0.91 to 1.09; the clean build 1.07
  times the base's; the binary 5 043 904 bytes against 5 063 408 (its code sections 2.5 % larger,
  3 327 740 against 3 245 420 bytes). The inline gap's two programs, one round: on K′ the bench's
  inline loop 844 ms and the driver's doit's 884, on v0.2.0's tree 997 and 1 008 (the bench's doit
  starts with a command line of 972 bytes, the driver's of 840; the doit is the bench's,
  `015c12ac26fe3073`, its `- doit:` label).
- *The administrator's Windows machine*, `lever-p5` (2026-11-06 14:49 to 17:07, one job started
  detached through WMI on the integrator's go, a `Wait-Process` waiter; the preparation's two no-op
  parts, 14:25 to 14:45, built and checked its sixteen trees): 130 runs, the hold's short clock
  probe and 129 commands, every one exit 0; the default build's check held (`a914afa3…`), every
  image main's, every `manytalk.exe` through its own commit's `tools/pe_imports.py --check`. Read by
  `keep`, one round a configuration: thin LTO's `interp` mean 0.834 / 0.815 (σ 0.014), the reference
  suite 0.876 / 0.872 and the suite on 63 workers 0.875 / 0.883, its clean build 1.09 times the
  base's (29.4 s), its binary 5 280 768 bytes against 5 085 696 (its code sections 4 379 648 against
  4 163 584), and over the heap's pair (A.1's factorial) 0.970 / 0.969; the heap's stand-in,
  WS-N4.1's 29798942, slower than the base — `interp`'s mean 1.281 / 1.256, every loop 1.20 to 1.67
  but `garbage` 0.48, the reference suite 1.43 / 1.44 —, its commit charge the base's (finding 8);
  the candidate 1.24 / 1.22. As data: zeroed-semispaces `interp` 0.702 / 0.733 and the reference
  suite 0.743 / 0.795 of the base's; the switch alone (on WS-N1.3's path, under the switch) 0.886 /
  0.881 and 0.918 / 0.920, 1.26 / 1.20 of zeroed's; the heap under the switch 0.99 / 1.00 of the
  heap's; every switched configuration's commit charge 4 209 MB against the base's 118.

**Fat LTO's one smoke reading** (D69 question 5 (a), data): on the release machine its `interp`
mean 0.946 / 0.945 of the base's (σ 0.001 over one run a configuration), its clean build 1.76
times the base's, its binary 4 615 696 bytes (0.912 of the base's; its code sections 3 198 468
bytes); on the administrator's Windows machine its `interp` mean 0.752 / 0.747 (σ 0.014), its clean
build 1.67 times the base's, its binary 5 117 440 bytes (1.006 of the base's; its code sections
4 296 192 bytes).

**The holds** (`plan SET --from` the smoke's records `--repeats-from` the machine's earlier holds:
WS-P4.2's on the release machine, WS-P4.3's on the administrator's Windows machine; at most 48
projected minutes each; a part's fixed cost from a no-op part on the release machine, 23.6 s, and
the smoke's own on the administrator's Windows machine, 72.9 s with the hold's short clock probe;
the sets as D71 has them — their configurations without records of their own costed as their
command's other configurations):

| machine | set | holds: `--only` groups (projected minutes) | minutes |
|---|---|---|---:|
| the release machine (WS-P5.2) | `lever-lto` (5) | `G.interp-reference,G.interp-1,lto.build` (45.1); `G.suite-reference,G.suite-15-default` (27.0); `G.tx_costs,G.family_costs-1-1us,G.family_costs-15-1us` (46.2); `G.family_costs-1-10us,G.family_costs-1-100us,diag.inline-gap.bench,diag.inline-gap.doit` (45.7; `--build v0.2.0=v0.2.0`); `G.family_costs-15-10us,G.family_costs-15-100us` (34.8) | 198.8 |
| the administrator's Windows machine (WS-P5.3) | `lever-p5` (15) | `G.interp-reference` (37.2); `G.interp-1` (37.0); `G.suite-reference` (35.1); `G.suite-63-default,heap.d59-layers` (47.6); `G.tx_costs,heap.charge` (47.1); `G.family_costs-1-1us,heap.d59-sched-loops-publication` (45.0); `G.family_costs-1-10us` (45.9); `G.family_costs-1-100us` (44.6); `G.family_costs-15-1us` (28.9); `G.family_costs-15-10us` (39.5); `G.family_costs-15-100us` (38.1); `heap.gc_costs` (29.3); `heap.commit,data.interp-reference` (44.4); `heap.d59-sched-demo,lto.build` (47.9); `data.suite-reference` (20.6) | 588.2 |

No earlier hold bracketed the scaling, so `plan` costs its repeats at zero; at `platform_costs`'
share of each machine's earlier holds they cost more. Against D.4's budget (about 3 holds, 2.5
hours, and about 10, 8 hours) the difference is C.2's brackets (a reading of about 2 s a scaling
run) and D70's fat pairs (twelve builds on the administrator's Windows machine, six on the release
machine). The variants the administrator chose from, projected by the same model on the
administrator's Windows machine (holds, minutes, the largest hold): (A) the sets after D70, 24,
921.2, 47.9; (B) the guard rows at three, 20, 759.0; (B′) B with `interp`, the suites and `tx_costs`
whole again, 19, 702.6; (C′) B′ with the heap's own rows over the thin group, 16, 615.1; (D′) C′
with D59's rows at three, 16, 607.0; (E5) D′ with the data configurations at L0 alone, 15, 588.2,
D71's; cuts that give up what a rule needs — the data rows dropped (14, 561.5), the scaling on one
worker dropped (13, 500.5), fat's pairs off `tx_costs` and the scaling (12, 526.7) — not proposed.
The release machine: 6 holds in 244.0 minutes after D70, 5 in 198.8 under B, D71's.

**What WS-P5.2 and WS-P5.3 need.**
- *The commits*: K′ (main with this slice merged) the base pair; `measure/lto` (`lever-lto-thin`
  merged onto K′), `measure/lto-fat` (`lever-lto-fat` onto K′), on the administrator's Windows
  machine `measure/heap` (WS-N4.1's form onto K′, once its slowdown is found: finding 8), and the
  combinations `measure/heap+lto` and `measure/heap+lto-fat`, `measure/switch` (its switch's
  commits alone). The seed is 1 on both machines.
- *A hold on the release machine*: `python3 tools/platform_study.py run lever-lto --out DIR --lock
  FILE --builds DIR --seed 1 --warm-ms 300 --expect-default 096a6a305cb31cab --build base=K′
  --build lto=measure/lto --build lto-fat=measure/lto-fat [--build v0.2.0=v0.2.0] --only IDS`, the
  `v0.2.0` tree named in the hold that runs `diag.inline-gap`; a first `--only no-such-command
  --no-hold` part builds every tree.
- *A hold on the administrator's Windows machine*: `… run lever-p5 … --seed 1 --expect-default
  a914afa36ec1d799 --build base=K′ --build heap=measure/heap --build lto=measure/lto --build
  candidate:heap+lto=measure/heap+lto --build lto-fat=measure/lto-fat --build
  candidate-fat:heap+lto-fat=measure/heap+lto-fat --build switch=measure/switch --only IDS`, the
  default's expectation the code sections' digest, as long as K′ changes no shipped code.
- *The verdicts*: `keep --records DIR …` over a set's parts on one machine; the heap and both LTO
  forms by their rules, the factorial's pairs and `lto_forms` beside them.

**Departures**, each the kit's choice or the integrator's ruling, recorded in the slice's progress
file:
1. *C.1's shares are a half's invocation over its parent's*, not the halves' split of their sum
   (0.57 and 0.43 on the administrator's Windows machine, 0.555 and 0.445 on the release machine, as
   C.1 gives them): shares that sum to one leave a parent's total as it was, and so P4.3's C03 at
   the 45.9 minutes the even split gave it; each half pays the bench's own start as well (its
   header's settle, the image, its warm-ups), so the halves sum above their parent (85.9 + 64.9 s
   against 143.9). And a half pays the driver's readings before and after it and its settle whole,
   the share taking the bench's part alone. With both C03's commands project at 48.1 minutes against
   the 50.0 they ran, the test's 5 %; either alone leaves them outside it (47.3 and 47.8).
2. *C.5's "unfinished tests" are every test of the class*: a class's run that ends at the budget
   answers nothing, so which of its tests had finished the bench cannot read without changing the
   class's doit — a progress line a test would make the rows of every class's run differ from the
   earlier sections', which C.5 keeps comparable. The class's partial run is dropped and each of
   its selected tests runs apart, so every test is counted once. A run that fails otherwise (an
   unhandled exception, as the horizon's composition met) stays "not counted", as before: C.5
   names the budget alone.
3. *Every doit prints its `- doit:` line* (C.6), not only the doits that read counts or a clock:
   "every doit's line" names the sizes, so a run's record holds one line a doit.
4. *The data configurations on rows of their own* (C.8, D.3's "on three rows"): `data.interp-
   reference` and `data.suite-reference`, the base and heap pairs beside the six data builds, at
   three rounds, and `heap.charge` under all fourteen configurations: with fourteen
   configurations `G.interp-reference` at five rounds would take about 65 minutes on the
   administrator's Windows machine, past a hold, which `plan` cannot split within a command.
5. *The release machine's scaling rows at their own three rounds* (D.3 reads "the targets at five
   rounds"): every invocation of the scaling is itself three runs' medians (G.5's method), and three
   is the kit's rule for the scaling rows since P4.1 (departure 11) and D.3's for the
   administrator's Windows machine; the scaling's commands a body each (the integrator's ruling)
   keep it.
6. *`diag.inline-gap` is two commands, `diag.inline-gap.bench` and `diag.inline-gap.doit`*, which
   `--only diag.inline-gap` selects together and the driver alternates as it does every
   configuration, the bench unbracketed (`--brackets off`) so that K′'s bench runs as v0.2.0's,
   which predates C.2, and as P2.3 and P4.5 ran it; and the tag v0.2.0's tree is an optional role
   of `lever-lto`, built and run only where `--build v0.2.0=v0.2.0` names it, so that the set's
   other holds build nothing of it.
7. *`lto.build` the base's and thin LTO's alone*, at L0 (A.2's price of thin LTO; an extra pair
   joins it, fat LTO's smoke reading), not the heap's or the candidate's on `lever-p5`: the heap's
   price is its commit charge.
8. *`keep`'s heap reads every set against the base now*, ADR-026's `lever-heap` records among them
   (their V4 reading against zeroed-semispaces stays printed, as data): one rule a family.
9. *`same-code`'s symbols' sizes are the gaps between `nm -n`'s addresses*: a Mach-O's symbol table
   holds no sizes; two builds whose code sections are equal have equal gaps, and a symbol whose
   size moved shows where code did.
10. *The sets' rounds and rows are D71's, not D.3's*: A.1's guard rows at three rounds on both
    machines (D.3: the targets at five), the heap's own target rows over the thin group alone on
    the administrator's Windows machine (heap with fat LTO read on the guard rows) and the data
    configurations at L0 alone — the administrator's choice of the integrator's variant E5 (above),
    every hold at most 48 projected minutes with D70's twelve builds; D59's futures demo a command
    of its own, since the heap's D59 sched rows over eight builds project at 48.1 minutes.
11. *The smoke runs' builds are throw-away merges onto the slice's branch* (refs
    `refs/p5.1-smoke/*`, removed at the end; ADR-026's notes of P4.1, departure 8): the base the
    slice's branch at a2d53897 (its default build main's), thin and fat LTO the lever branches
    merged onto it, and on the administrator's Windows machine, by the integrator's rulings during
    the preparation, the heap WS-N4.1's 29798942 (its form, code-complete), the switch its 8efd643c
    (the switch's commits alone) and the candidate the heap's merge with `lever-lto-thin` —
    stand-ins, none of it a lever's measurement; the first preparation part built the trees of the
    stand-ins the brief named before (`measure/n3.1-d`'s heap, WS-N4.1's earlier 012a3d48), unused.

**Findings**, for the integrator:
1. *Every doit's line broke `keep`'s reading of tables printed row by row* (C.6, found in the
   release machine's smoke and fixed, d132a824): `family_costs`' scaling prints its header first
   and its rows as they come, so the doits' lines fell between its rows, where `keep` ended the
   table — no scaling row was read. A `- doit:` line no longer ends a table's body. (Before C.6 the
   lines came only with `--perf` or a run clock, on the administrator's Linux machine.)
2. *C.2's brackets nearly double the scaling's invocation*: every timed run adds a reading of about
   2.3 s on the release machine (2.05 s on the administrator's Windows machine) — 27 runs on one
   worker, 27 more on fifteen —, so an invocation of `G.family_costs-1` took 139 s in the release
   machine's smoke against 79 s in WS-P4.1's. No earlier hold repeated a scaling run, so `plan`
   reads its share of repeats as zero; at `platform_costs`' (0.47 on the release machine in
   WS-P4.2's holds) `lever-lto` after D70 took 274.1 projected minutes against 244.0. Over twelve
   builds on the administrator's Windows machine one command a worker count passed a hold (69
   minutes on one worker), which the scaling a body a command answers. The release gate's
   step 5 reruns `family_costs --only scaling` and so lengthens too (`--brackets off` restores the
   earlier timing, the gate's choice to make).
3. *The budget's end in the soak follows the wait's wall time* (C.5, Found 5): of three passes
   at L1 on the release machine (`gc_costs --only soak`, K′'s L1 binary, the slice's bench; 15:32
   to 15:44 under the lock) `WeakReferencesTest`'s run spent the budget in two and
   its tests each ran in a run of their own — in the first its second test, a retried attempt's
   spin, spent the budget even alone and stayed "not counted" (986 tests counted of 987) —, and in
   the third no class ran apart; one pass before them ran none apart either. A test that spins
   until another process writes its flag can so spend the budget alone, on a slow moment: the
   bench now counts every test it can, and names the rest.
4. *A moved line in a shared file changes the file, not the code* (B.1's "to be verified" for
   `same-code`, the release machine, data): one comment line added at the top of `mt-heap`'s
   `space.rs` (a throw-away commit) leaves the code sections, the 7 944 symbols, the hot offsets
   and the image as they were, `same-code` exit 0, while 329 bytes of the file differ — 26 in
   `__DATA_CONST,__const` (the panic locations' line numbers) and 303 outside the sections (the ad
   hoc signature's page hashes). On the administrator's Windows machine main's and the slice's
   `manytalk.exe` differ as files with equal code sections, as P4.1 found.
5. *Thin LTO removes every call `committed_words` costs the shipped heap on Windows* (B.3 above),
   1 819 sites at one unit a crate: on Windows thin LTO and B.1 (c) overlap entirely on the calls,
   and the heap's form (B.1 (ii)) and thin LTO share part of their gain there — the factorial's
   readings (A.1) read it.
6. *Fat LTO the smaller and the faster in the smoke*, data (D69 question 5 (a)): `interp`'s mean
   0.946 of the base's against thin LTO's 0.987 / 0.952 on the release machine, a binary 9 %
   smaller, its clean build 1.76 times the base's against thin's 1.07; one run a configuration.
   Measuring its pair is the administrator's word (question 5 (b)).
7. *Thin LTO's code sections grow on both machines*, 2.5 % on the release machine and 5.2 % on the
   administrator's Windows machine (where its file grows 3.8 %, while it shrinks 0.4 % on the
   release machine): LTO inlines across the crates — on Windows the 1 819 calls of
   `committed_words`, B.3 above — and drops the dead code of the bitcode it imports.
8. *WS-N4.1's heap form slower than the base on Windows* (the smoke's stand-in 29798942; data,
   one round a configuration; sent to the integrator at about 17:15): `interp`'s mean 1.281 /
   1.256 and the reference suite 1.43, at both layouts, with thin LTO too (the candidate 1.24 /
   1.22), the collector's `garbage` loop alone faster (0.48), its commit charge the base's; under
   D62's switch, with plain words and no reservation, as slow (0.99 / 1.00 of the heap's), so the
   cost lies in what both arms share in that form. WS-N3.1's (d) read 0.80 to 0.95 of the base's.
   WS-N4.1's fix is its commit 9f287e44 (the accessor chain `#[inline(always)]` on the reservation
   arm alone; `same-code` the same, the integrator's word), its final head WS-P5.3's builds take.

## Implementation notes of slice N4.1 (ADR-027, 2026-11-06)

Slice WS-N4.1 built B.2's switch and B.1 (ii)'s access path on branch `ws-n4.1` from main 59fdbe2d
(D69), the switch first, in commits that build and pass alone, so that either can merge without the
other (D69 question 3 (ii)). The Mac served the code, the proof and the Windows target's assembly,
the administrator's Windows machine the tests and the commit charge — data, not measurements.
Commits, each stream's files apart:

- the switch (B.2): `mt-heap` 27a1b5fc (WS-A's files), `mt-values` 37b459d2 (a test's literal),
  `mt-boot` ad1bf284, `manytalk` 646457e6 (`session.rs`, the measuring build `placement`), `cli.rs`
  with `main.rs` f87de854 (the integrator's file), getting-started e6f1cb20 (WS-H's), ADR-024 B.6's
  note fad68c05 and the CHANGELOG's line 8efd643c — the switch's last commit;
- the path (B.1 (ii)): `mt-platform` d3ef7901, `mt-heap` bcde2b58, the notes of ADR-024 B.6, ADR-007
  and ADR-011 29798942, the CHANGELOG's line cccf66e9, and these notes;
- a fix of the switch, after them (fixes are new commits once the commits were named, departure
  7): 12eafe2d, `load_configured`'s documentation without its link to a private item, which
  `scripts/check.sh`'s rustdoc for Windows refuses. Merged alone, the switch takes it too;
- a fix of the path after WS-P5.1's smoke on the administrator's Windows machine: 9f287e44, the
  accessors' chain always inlined on the reservation's arm (finding 6, and the section after the
  findings).

**The switch as built** (B.2; D69 question 3 (a)). WS-N3.1's four commits ported onto WS-N1.3's
path, every item under `cfg(windows)`, off by default: `HeapConfig::zeroed_semispaces`;
`Space::zeroed` — on the reservation's arm the loader's arm, `Words::Plain`, a zeroed allocation the
process heap commits when it makes it, in the measuring build `zeroed-semispaces` that build's own
allocation —, chosen by `SharedHeap::new`; `Heap::load_configured`; `mt_boot::open_image_with` and
`open_image_bytes_with`; `RuntimeOptions::zeroed_semispaces` with `heap_config()`, the heap
`Session::open_with` opens the image into; the option in `parse_runtime_flag`, so that `run`,
`test`, `serve` and `verify --fixpoint` take it before the command or after it, `build` refusing it
after the command and `inspect` taking no runtime option; the help's lines
(`ZEROED_SEMISPACES_USAGE`: the charge, about 4 GiB of commit per process), printed after `USAGE` by
the general help, the help of an unknown command and `main.rs`'s usage error. On macOS the option
is a usage error with exit 2 (`unknown global option`, `unknown run option`) and the help does not
name it. The measuring build `placement` opens the image through an `open_image_with` of its own
on Windows, `measure/n3.1-d`'s resolution, its `open_image` the Mac's.

**The access path as built** (B.1 (ii)), under the reservation's arm, `cfg(all(windows,
not(feature = "zeroed-semispaces")))`:

- `mt-platform`'s `Reservation` carves, WS-N3.1's two commits with this record's citations: its own
  bump pointer (`carved`); `carve(words, limit, step)`, the commit up to the carve's end and a step
  beyond — the carve's own words alone when the step is refused — before one compare-and-swap of
  the pointer, retried in a loop (ADR-024 D.4 point 5); `reset`; `carved_words`, the words below the
  pointer, the one `unsafe` block added, with its `// SAFETY:` comment; `with_commit_limit` for the
  tests of a refused commit. `committed`, `committed_words`, `carved` and `carved_words` are
  `#[inline]`; the measuring build `placement`'s reservation gains the same from its lent start.
- `mt-heap`'s `space.rs`: off the arm `View<'a>` is `&'a Space`; on it a `Copy` struct of the words
  below the bump pointer and the base, with the methods the operations call on a space — `load`,
  `store`, `shape_at`, `address`, `index`, `covers` and `top`, the borrow's length —, so that
  `space.words[b + index]`, `space.load(i)` and `space.shape_at(i)` read alike under both;
  `Space::view` answers it. `Space::top`, `acquire` and `reset` are twins: off the arm main's text,
  on it the reservation's bump pointer, carve and reset for a reserved space and the space's own
  for plain words (`carve_bump`, its compare-and-swap retried). The arm's `words` module is
  WS-N3.1's (d).
- The operations: `SharedHeap::locate` views the space before main's check, which on the arm
  checks the index once, against the borrow; `object`, `body`, `oop_body`, `unit_word` and
  `byte_view` spell their borrow `View<'_>`; `raw_words` and the image's save view once; on the arm
  the allocator's fill writes through one subslice of the object after its carve (WS-N3.1's
  departure 3); the copier's `from` and `to` are views — on the arm the to-space viewed again after
  each carve in `Copier::open`, the to-space itself an arm-only field, and the copy a pair of
  subslices —; `SymbolTable::find` and the ephemeron index take views. Every other body is main's
  text. `mt-heap` holds no `unsafe` of Windows.

*Tests*: on Windows `the_two_carves_answer_alike` (a reserved and a zeroed space get the same
starts, refusals, tops and views before and after a reset) and
`a_borrow_covers_what_was_committed_when_it_was_made` (a view made before a carve does not cover
its chunk, one made after does), with the reservation's tests of the heap adapted
(`a_semispace_commits_ahead_of_its_carves`, `a_refused_commit_carves_nothing`) and `mt-platform`'s
two of the carve; on every platform `a_copy_past_its_to_space_bound_borrows_again_after_each_carve`;
the switch's test of the heap (a heap made with it allocates, collects, saves and loads as one
without it, its semispaces whole from the start), of `mt-boot`'s corpus image and of the CLI's
grammar, all Windows-only, and off Windows a test that the option is unknown. On the Mac `cargo
test --workspace` passes at both the switch's last commit and the path's code.

**The proof** (A.1, C.7): WS-P5.1's `same-code` (3e5173fb, run from a detached worktree of it), the
base main 59fdbe2d.

| lever | code sections | symbols | `step::<Plain>` | `send_at::<Plain>` | image | the file |
|---|---|---|---|---|---|---|
| 8efd643c, the switch's last commit | the same, `decaf01bef4f0b03…` | the same, 7 944 | the same, offset 8636 | the same, offset 2880 | the same, `d9f88bba…` | differs |
| 29798942, the path's code | the same | the same | the same | the same | the same | differs |

So did 37b459d2, 012a3d48 and 17e5e161, the same code before the history's one rewrite (departure
7). The files differ in 107 bytes of `__DATA_CONST,__const` — the panic locations, whose lines the
inserted `cfg` lines moved — and in the ad-hoc code signature, which hashes the file's pages; every
code section is main's byte for byte. B.1's "to be verified" is so answered: a shared file's moved
lines change the panic locations' data alone, and the files differ while the code does not.

**Found 7, verified.** D62's form (b) of the switch — one Mac-visible match arm in
`parse_runtime_flag` accepting the option without effect, a throw-away commit (8e7858d4) never on
the branch — reads different: `parse_runtime_flag` 64 bytes longer, `step::<Plain>` at offset 8700
for 8636, `send_at::<Plain>` at 2944 for 2880, 2 343 symbols moved or resized, the image the same. A
Mac-visible line of the switch in `cli.rs` moves the functions linked behind it, the hot loops among
them, so the switch is Windows-only for the proof to hold.

**The Windows target's assembly** (the brief's step 4: `cargo rustc --release -p <crate> --lib
--target x86_64-pc-windows-msvc -- --emit asm` on the Mac, without linking, in archived trees of
59fdbe2d and 17e5e161, whose code is 29798942's but for a test; the release profile, one codegen
unit):

| | main | the path |
|---|---:|---:|
| calls to `committed_words` in `mt-heap`, `mt-interp`, `mt-authority` | 107, 1 083, 137 | 0, 0, 0 |
| of them in `Copier::fwd` | 10 | 0 |
| `step::<Plain>`: calls to `committed_words`; calls in all | 3; 127 | 0; 117 |

What calls into the reservation are left are a chunk's: `carve`, `reset`, `commit_to`. The fill
(`Heap::alloc_with`) paid on main per word the arm's test, a call, the bounds check and the store,
and on the path writes eight plain stores an iteration with one add, compare and branch, and a
one-word loop for the rest. The copy paid per word two tests, two calls, two checks, the load and
the store, and on the path is load/store pairs unrolled by four. An accessor
(`SharedHeap::class_index_of`, 93 instructions on main, 88 on the path) pays the arm's test, the
loads of the reservation's bump pointer and base and one compare of the index, no call: the zeroed
arm's count, as WS-N3.1 found for (d).

**What ran on the administrator's Windows machine** (data; a work directory of the slice's own, a
clone of a bundle of the branch at 29798942, Rust 1.99.1 set for it, every command under a time
limit, while WS-P5.1 prepared there; nothing of the slice runs there any more, and its work
directory stays for the integrator to remove):

- `mt-heap`'s and `mt-platform`'s tests, the Windows-only ones among them: debug 42, 1 (and 1
  ignored), 35 and 9; the measuring build `placement` 43, 1, 35 and 10; `zeroed-semispaces` 38, 1
  and 35; `mt-heap` in release 39, 1 and 35; the CLI's unit tests 47; `mt-boot`'s corpus test with
  the switch. The first run, at 17e5e161, failed two tests (departure 7).
- The negative control: with the copier's view after each carve removed, the copy test panics at
  the copy's first store ("the len is 0 but the index is 1"); the tree restored after it.
- Both suites, 1 817 tests, 1 726 passed and 91 skipped each time: under the reference executor
  (61.4 s) and on 63 workers (60.9 s), and so with `--zeroed-semispaces` (62.3 s, 62.2 s).
- `MANYTALK_GC_STRESS=7` under the reference executor: `Conformance-Execution` (19 tests, 37.8 s),
  `Kernel-Tests.Ephemeron` (12), `Kernel-Tests.Weak` (99), `Conformance-Transfer` (31),
  `Conformance-Values` (11) and `Conformance-Allocation` (45), all passing; with the switch
  `Conformance-Execution`, `Kernel-Tests.Weak` and `Conformance-Allocation`, and so on 63 workers
  with `--timeout 120`, all passing. `MANYTALK_GC_STRESS=97` with `--level0` over
  `Conformance-LevelZero`: 47 passing, with the switch 47.
- The commit charge of `run --eval '3 + 4'` (`tools/proctree.py`'s peak, three runs each, the same
  each time): the base 59fdbe2d 118 MB, the path 118 MB, the path with `--zeroed-semispaces`
  4 209 MB — ADR-024's notes of N2.1 read 118 and 4 209.
- Data timings left to WS-P5.1's smoke and WS-P5.3's holds, by the integrator.

**"To be verified by the slice"**, the slice's items:

- *Found 7*, whether a Mac-visible line of the switch changes the Mac's code: yes (above).
- *B.1, the files' SHA-256s*: the files differ by the panic locations' data and the code signature,
  the code not at all (above).

**Departures.**

1. *`Heap::load_configured` hands the semispaces' kind to `load_with` through a thread-local scope*
   (`LoadSemispaces` in `image.rs`), which `load_with`'s heap configuration reads under
   `cfg(windows)`, where WS-N3.1 moved `load_with`'s body of 240 lines into `load_configured`: that
   is a Mac-visible change C.7 refuses, and a Windows twin of the body would be two texts. The
   configuration's base, reservation and semispaces are honoured; its threshold and stress mode
   are the default's, as `load_with`'s are, and no caller passes others.
2. *`open_image_with` and `open_image_bytes_with` are Windows twins* of `open_image` and
   `open_image_bytes` (their few statements twice), for the same reason.
3. *`USAGE` keeps its text*: the Windows help line is a constant of its own printed after it, not a
   template of the whole text (`SERVE_USAGE`'s form), so that the hunk in the integrator's file
   stays small.
4. *`View` has `index`, `covers` and `top` beside B.1's four methods*: `index` is
   `Copier::index_in_from` — the from-space's view ends at its bump pointer, which the collection
   does not move —, `covers` and `top` keep `SymbolTable::find`'s text. `View::shape_at` is the
   arm's text of `Space::shape_at`, one of the two compiled at a time.
5. *On the arm `Space::load`, `store`, `shape_at` and `index` are the tests' alone*
   (`cfg(any(test, …))`), since every operation reads a view there.
6. *The fill and the copy have twins of their loops on the arm* (the subslices); the copier's other
   passes keep main's text through the views, every access checked.
7. *The history was rewritten once*, before hand-back and with the integrator's acceptance: the
   first Windows run, at 17e5e161, failed a test of the help — a `"\` continuation at the start of
   `ZEROED_SEMISPACES_USAGE` had swallowed its two leading spaces — and an assertion of
   `a_borrow_covers_…` that a zeroed header word is no shape (it reads as an empty pointer object).
   The fixes went into their commits (f87de854, bcde2b58) and the switch's documents before the
   path; nothing was measured or merged from the old commits.
8. *The brief's data timings* (its step 5's last item) were not taken, by the integrator.

**Findings.**

1. *One codegen unit keeps the calls*: main's Windows build holds 1 327 calls to `committed_words`
   at one unit, where WS-N3.1 counted 1 530 at sixteen, as Found 3 says.
2. *A Windows `Space` grew from 48 to 56 bytes* (the reservation's commit limit and bump pointer;
   the space's own pointer stays for plain words), visible in `SharedHeap`'s field offsets in the
   assembly; nothing else of the layout changed.
3. *On the arm every copy needs the view after each carve*, not only one past `copy_bound`: the
   to-space's view after its reset is empty, so the negative control fails at the copy's first
   store, and every collection test pins the view.
4. *A Windows-only test caught a Windows-only text*: `scripts/check.sh` compiles the Windows tests
   (clippy) but runs none, so the help's misalignment showed only on the administrator's machine.
5. WS-N3.1's finding 2 (`copy_bound` a bound of the usual case, not of every copy) stands; the copy
   past it is now a test on every platform.
6. *A view of three words broke the accessors' inlining at one codegen unit*: out of line,
   `SharedHeap::object`'s answer went through memory at nearly every heap operation, and the path
   ran the interpreter's loops at 1.28 of the base's time on the administrator's Windows machine —
   the section below, with its fix. The assembly of the fill, the copy and `class_index_of` above
   was right and missed it: it read functions, not which of them the interpreter calls out of line.

**After the hand-back: the slowdown on the administrator's Windows machine and its cause**
(2026-11-06). WS-P5.1's smoke there (data, one round a configuration) read the path at 29798942
slower than the base — `interp`'s mean 1.281 / 1.256, every loop 1.20 to 1.67 but `garbage` 0.48,
the reference suite 1.43 — and as slow under `--zeroed-semispaces`, where the words are plain: so
the cost lay in what both arms share, not in the reservation's carved words. The Windows target's
assembly gave the cause. `SharedHeap::object` (`locate`, the view and the shape) was no longer
inlined: `mt-interp` called it out of line 1 314 times and `mt-authority` 99 times, its answer
`(View, usize, Shape)`, nine words, written to memory and read back at nearly every heap operation.
On main, and in the measuring build `zeroed-semispaces`, the pieces out of line are `oop_body` (578
and 560 calls) and `locate`, whose `(&Space, usize)` comes back in two registers. The view is three
words where `&Space` is one, which took the chain past what the inliner keeps at one codegen unit.
The fix (9f287e44): on the reservation's arm alone `locate`, `object`, `body` and `oop_body` are
`#[inline(always)]` (a `cfg_attr` pair, main's `#[inline]` off the arm), and so are the arm's
`Space::view`, `words::carved` and `View`'s `top`, `load`, `store` and `shape_at`. The chain
collapses into each public accessor, whose answer is a word in a register: no call to `object`,
`oop_body`, `locate` or `shape_at` is left in `mt-interp` or `mt-authority`; out of line stay
`slot` (683 calls), `header1` (367) and `set_slot` (260), each self-contained. The proof holds
(`same-code`: 9f287e44 has main's code).

*The data* (the administrator's Windows machine; `platform_costs --only interp`, three timed runs a
build after a warm-up, the builds alternating over two rounds in reverse orders, the machine at 1 to
2 %; data, not measurements), the geometric means over the eight loops against the base 59fdbe2d,
reference executor / one worker:

| build | first session | second session |
|---|---:|---:|
| d3ef7901 alone (`mt-platform`'s `#[inline]`s on WS-N1.3's path) | 0.772 / 0.767 | 0.777 / 0.769 |
| 29798942, the path before the fix | 1.284 / 1.287 | — |
| 9f287e44, the fix | — | 0.717 / 0.720 |

With the fix every loop runs faster than the base: `loop` 0.748 / 0.752, `send` 0.775 / 0.780,
`SmallInteger` 0.707 / 0.702, `Float` 0.827 / 0.837, `object` 0.795 / 0.793, `Array` 0.716 / 0.714,
`garbage` 0.455 / 0.460, `Plain` 0.796 / 0.804 — about the measuring build `zeroed-semispaces`'
level (0.702 / 0.733 of the base in WS-P5.1's smoke). WS-P5.3's holds measure it.

*The tests again, at 9f287e44* (the administrator's Windows machine, data): `mt-heap`'s and
`mt-platform`'s tests in every form as before (debug 42, 1, 35 and 9; `placement` 43, 1, 35 and 10;
`zeroed-semispaces` 38, 1 and 35; release 39, 1 and 35), the CLI's 47 and the corpus test; the
negative control failing as it must; both suites under both executors with and without the switch,
1 726 passed and 91 skipped each time (33.5 s, 34.2 s; with the switch 33.7 s, 34.4 s — WS-P5.1's
smoke read the base's reference suite at 41.3 s); `MANYTALK_GC_STRESS=7` over the six packages and
the switch's and 63 workers' three, all passing; `Conformance-LevelZero` at 97 under `--level0`, 47
and 47; the commit charge 118 MB, 118 MB and 4 209 MB with the switch, as before.

**The integrator's review at the merge** (2026-11-07). An independent read-only review of the branch
at 8b84a5cd (2026-11-06; 9f287e44 adds only the `#[inline(always)]`s of the reservation's arm) found
no critical, high or medium defect. One low finding, not a regression: should an oop pass between
workers only through a Relaxed `set_slot` and a Relaxed `slot`, no happens-before exists, and the
reader's acquire load of the carved mark could, in the abstract memory model, miss the carve and
panic at the view's bounds check; main's check (`i < space.top()` over a Relaxed bump pointer) has
the same exposure, so the view adds none, and x86-64 cannot show it. Two informational: a stale TLAB
index, were `refresh` ever skipped, now panics where it wrote into the new space before;
`Reservation::with_commit_limit` is public on the shipped type, for the tests, and can only refuse
commits. The code merged is the code measured: the merge's tree outside the documents equals
`measure/heap`'s (110de0b6), and `same-code` shows the release machine's code unchanged (WS-P5.4's
verdicts).

## Implementation notes of slice P5.2 (ADR-027, 2026-11-07)

Slice WS-P5.2 measured the round's LTO levers and C.6's gap on the release machine (D.3, G.2's
row; the administrator's decisions D70 and D71), measuring only: no code changed. The numbers are in
`crates/mt-conformance/benches/RESULTS.md`'s section "The levers' follow-ups (ADR-027): the release
machine". The run records stay in the slice's scratch directory on the release machine (D.3): one
`runs.jsonl` a hold, every command's output beside it.

**What ran.** The base was K′ `e20529ff` (main with WS-P5.1 merged); the levers `measure/lto`
4caec676 (`lever-lto-thin` d35594d6 onto K′) and `measure/lto-fat` dc1adb71 (`lever-lto-fat`
0f569fa9 onto K′); C.6's tree the tag v0.2.0 (7f80d796). The plan was `plan lever-lto` from
WS-P5.1's smoke and no-op records, the repeats from WS-P4.2's ten holds: 5 holds, 198.8 projected
minutes, D71's. Before the first hold, outside the holds:
- every tree built by one `--only no-such-command --no-hold` part, 18:50 to 18:54 on 2026-11-06,
  without the lock; every hold found the trees fresh, so no build ran during a hold;
- the default build main's `manytalk` byte for byte (`096a6a305cb31cab…`, the driver's
  `--expect-default` at that part and every hold); every image of K′ and both LTO forms main's,
  `d9f88bba…6fe724`, v0.2.0's its own (`469685d6…`);
- B.2's check at every one-unit L1 (C.3): the seed (N = 1, D.2) moves `step::<Plain>` in all three
  (the base 8 636 to 5 772, thin 1 480 to 15 136, fat 13 424 to 5 304), so every L1 is the reseeded
  build; every binary is the one WS-P5.1's smoke built (the same SHA-256s);
- one `family_costs --bodies` command end to end (P5.1's "Not done"): `G.family_costs-1-10us`
  through the driver over all six builds (`--no-hold --runs 1`, 18:54 to 19:01 under the lock,
  data), the bench printing the 10 µs rows alone and `keep` pairing every row.

Five holds then measured under the Mac's lock, 214.0 minutes of it between 20:13 on 2026-11-06 and
00:50 on 2026-11-07, the longest 48.4 minutes, every one of the 227 runs exiting 0, the floors 2.39
to 3.50 % (H1's first floor 5.81 % refused, its one retry with `--no-build` at 3.50 %): H1
`G.interp-reference,G.interp-1,lto.build` (48.4 minutes), H2 the suites (23.9), H3 `G.tx_costs` and
the scaling's 1 µs rows (47.6), H4 the scaling's 10 and 100 µs rows on one worker and
`diag.inline-gap` with `--build v0.2.0=v0.2.0` (46.1), H5 the 15-worker 10 and 100 µs rows (48.0).
Each re-projected itself after its first round at 57 minutes or less (39.6 to 53.2): none was split.

**What `keep` reads on this machine** (data for WS-P5.4; RESULTS.md has every row):
- thin LTO: `interp`'s mean ρ₀ 0.965, ρ₁ 0.969, σ 0.012; the reference suite 0.965 / 0.965 and the
  suite on 15 workers 0.970 / 0.969; (i) True; (ii) False, 7 rows above 1 + σ; its clean build 1.08
  times the base's, its binary 0.996 of the base's (recorded, D64);
- fat LTO: 0.966 / 0.959, σ 0.013; the suites 0.974 / 0.956 and 0.984 / 0.959; (i) True; (ii)
  False, 3 rows above 1 + σ; its clean build 1.75 times, its binary 0.912;
- `lto_forms` (D70): fat over thin, `interp`'s mean 1.001 / 0.990, σ 0.013;
- C.6: the bench's inline loop of G.5's 10 µs bodies on 15 workers over G.5's cold doit's, 1.032
  (1.001 to 1.041 by round) on v0.2.0's tree, 0.925 (0.922 to 0.974) on K′'s.

**Departures**, each the integrator's ruling or the kit's rule, recorded in the slice's progress
file:
1. *The start condition's waiting.* The slice's scratch wrapper is WS-P4.2's (D.3's start rule of
   60 s below 5 %, its 60-minute bound, its re-projection after round 0 at 57 minutes). Its first
   wait ran 45 minutes without a quiet start (19:01 to 19:46: the administrator's session, readings
   at a median of 6.0 %) and went to the integrator, who ruled: wait, the start rule unchanged, the
   own polling light. From 19:47 the wrapper read once every 90 s while the Mac read 5 % or more
   (back to back from a reading below it, for the 60 s), and waited up to three hours a hold.
2. *Seven runs a lasting disturbance touched are kept in the readings*, not voided: a settle of ten
   readings or more before the run (the slice's watch rule), two in H1's second round, one in H3's
   first, four in H5's last. Each came after its hold had measured for 11 to 39 minutes; the benches
   marked and repeated the runs read at the limit, as the protocol has it; and voiding a hold would
   have cost the window a hold. `keep` read without them moves no rule's outcome: the means by
   0.0002 at most, the suites not at all, thin LTO's rows above 1 + σ from 7 to 8 (one row's σ
   narrowing), fat LTO's the same 3 (RESULTS.md gives both readings).
3. *H1's first two pre-waits stopped by the slice*, no lock taken: at 19:01 to start the wrapper
   detached from the session's tool, whose time limit could have ended a hold, and at 19:47 for the
   light polling of departure 1.

**Findings**, for the integrator and WS-P5.4:
1. *Every row above 1 + σ is a transaction's*, for both forms: the scaling's elapsed times inside
   `Transaction atomic:` on 10 and 100 µs bodies (thin 1.037 to 1.083, on 1 and 15 workers; fat
   1.008 to 1.059) and, for thin LTO, `tx_costs`' owned read inside one (1.023 / 1.018, σ 0.018).
   The same commands' inline loops, the rows outside a transaction, `interp` and the suites read
   faster at both layouts; the scaling's 1 µs rows lie within 1 + σ. P5.1's smoke, one round, read
   those rows above 1 + σ as well.
2. *The inline loop's gap follows the binary* (C.6): measured alternately in one hold, the bench's
   inline loop reads 3.2 % above the doit's on v0.2.0's tree (P2.3's 5 %) and 7.5 % below it on K′'s
   (P4.5 read them alike), every round on its side. The doit itself reads 960 ms on v0.2.0's tree
   and 905 on K′'s. Whether this answers C.6 as "0.2.0's code" is WS-P5.4's reading.
3. *On this machine every row of `lever-lto` has three rounds*: thin LTO's target rows (A.2) are
   A.1's guard rows here, and D71 item 2 puts the guard rows at three (the set as WS-P5.1 built it,
   1613f268; its departure 5 for the scaling). D71 item 3's "the levers' target rows keep five
   rounds" so reaches no row of this set.
4. *The plan under-costs H5*: projected at 34.8 minutes, re-projected at 42.4 after its first
   round, held 48.0. The 15-worker scaling's 10 and 100 µs invocations took 69 s on average with
   their brackets (49 % of H5's bracketed runs repeated, beside `mediaanalysisd`), where `plan`
   costs a body's command by its share of the 15-worker command (`SPLIT_SHARES`) and no earlier
   hold's repeats of the scaling (P5.1's finding 2). All five held 214.0 minutes against 198.8.
5. *The Mac's background decided the starts.* The window opened at 19:01 and the first hold began
   at 20:13: the administrator's session (WindowServer, `coreaudiod`, `avconferenced`, Terminal),
   the session of the agents driving the round (about 17 % of a core) and `top`'s own readings kept
   the Mac at 5 to 7 %; `mediaanalysisd` (about 3.2 cores), an XProtect scan and Spotlight's
   knowledge updater followed, H2's start waiting 54 minutes. Inside the holds `runningboardd` and
   `homed` (H1), `corespotlightd` (H3) and `mediaanalysisd` with WindowServer (H5) touched the runs
   of departure 2.
6. *The stack band* (ADR-026 C.3): no lever's row above 1 + σ moves by the band's size at one layout
   alone; the moves flagged are gains at one layout (thin LTO's and fat LTO's inline loops on 15
   workers, fat LTO's `tx_costs` owned write repeated outside) and the base's own layout move of
   +0.040 on one scaling row. No layout was measured again.

**What the slice changed.** RESULTS.md's section and these notes; no code, no default, no check.
`tools/baseline_check.py` reads the release tree's section as before (its output unchanged, the
"re-measure" main's since the kit's merge).

## Implementation notes of slice P5.3 (ADR-027, 2026-11-07)

Slice WS-P5.3 measured the round's levers on the administrator's Windows machine (D.3; the
administrator's decisions D69, D70 and D71). The set is `lever-p5`: one factorial session over the
base, the heap's path for Windows alone, thin and fat LTO and each LTO with the heap, every build at
two layouts, and the data configurations at L0. Measuring only: no code changed. The numbers are in
`crates/mt-conformance/benches/RESULTS.md`'s section "The levers' follow-ups (ADR-027): the
administrator's Windows machine", `keep`'s output beside them. The run records stay in the slice's
scratch directory on the release machine (ADR-025 E): a directory for each hold, every command's
output and the suites' results files beside them, every `token=` redacted on the machine. The
verdicts are WS-P5.4's.

**The commits** (the integrator's launch): K′ = `e20529ff` (main with WS-P5.1 merged); measure/heap
`110de0b6` (WS-N4.1's branch at `9441810e`, with its fix `9f287e44`, onto K′); measure/lto
`4caec676`; measure/lto-fat `dc1adb71`; measure/heap+lto `0250e1f5`; measure/heap+lto-fat
`c0ea3489`; measure/switch `e0cafbcb`; the seed 1; `--expect-default a914afa36ec1d799`.

**The preparation** (2026-11-06, 18:50 to 19:17; data, no hold):
- One `git bundle` of the seven commits went to the machine over the ssh link and was cloned in the
  slice's work directory. The clone's `HEAD` is K′, every commit resolved, and the toolchain is
  rustc 1.99.1.
- The plan is `plan lever-p5` from WS-P5.1's Windows smoke records, with WS-P4.3's holds' repeats:
  D71's fifteen holds, 588.2 projected minutes, the largest 47.9, none to split. It was copied into
  the slice's plan.
- `lever-p5`'s no-op part (`--only no-such-command --no-hold --no-clock-probe`, 18:53 to 19:07)
  built the set's 14 trees and checked them:
  - the default build's code sections are main's, `a914afa36ec1d799…`;
  - every image is main's, `d9f88bba…6fe724`;
  - every `manytalk.exe` passed its own commit's `tools/pe_imports.py --check`;
  - B.2's check ran at every L1 (C.3: every build is one codegen unit), and the seed moved
    `step::<Plain>` in each, so every L1 is the reseeded build.
- The dry runs of the fifteen hold lines selected exactly the plan's commands.
- **One `family_costs --bodies` command end to end** (the brief; WS-P5.1's "not done"), 19:08 to
  19:17: `G.family_costs-15-1us`, `--runs 1 --no-hold`, over the set's twelve configurations. The
  driver passed `--only scaling --workers 15 --bodies 1`, the bench printed the 1 µs rows alone with
  their brackets, and `keep` read their 30 rows, every row paired and none unsplit.

**What ran.** Sixteen holds back to back, 2026-11-06 19:17 to 2026-11-07 05:00: 9 h 32 min of them
in 9 h 42 min.
- The plan's fifteen took 549.7 minutes against its 588.2, the longest, H13, 44.0. H16 took 22.6
  minutes: the integrator's extra hold, below.
- Each hold was one job started detached through WMI, under the work directory's lock, and one
  driver invocation: the plan's line verbatim, `--limit 3300`, the tree limited to what was left of
  3 600 s.
- Every command exited 0, and every hold ended within its 60 minutes.
- No part was refused at its start (floors 0.52 to 0.99 %), so the driver's retry never ran.
- Every build was the prepared one in every hold, and the default build's check held in each. No
  hold rebuilt a build or rewrote an image.
- Of the bracketed benches' 2 880 timed runs, 944 were repeated and 798 kept marked (27.7 %).
- ProBalance was off before every hold (`OocOn=false`), and its log names nothing in any hold's
  window. The link held, and the machine did not reboot.

Nothing of the slice runs on the machine and no lock of it is left (read at 05:00). The work
directory and the share's folder stay for the integrator to remove.

**`keep`'s readings in brief** (H01 to H15, ρ₀ / ρ₁ of the base's time; data, the verdicts
WS-P5.4's):
- `heap`: `interp`'s mean 0.726 / 0.723 (σ 0.014), the reference suite 0.794 / 0.793; (i) True; the
  commit charge 118.0 MB as the base's.
  - Its (ii) is False on two rows alone, D59's 15-worker round trips in
    `heap.d59-sched-loops-publication` (H06).
  - Read from H16 alone, as pre-registered, no row of that command lies above 1 + σ.
- Thin LTO: `interp` 0.842 / 0.834, the suites 0.871 / 0.869 and 0.876 / 0.869; (i) and (ii) True;
  the clean build 1.10 times the base's, the binary 1.038.
- Fat LTO: `interp` 0.760 / 0.754, the suites 0.795 / 0.812 and 0.804 / 0.806; (i) and (ii) True;
  the clean build 1.73, the binary 1.006. Fat over thin (`lto_forms`): `interp` 0.902 / 0.904.
- The factorial (A.1), `interp`'s mean:
  - `candidate` over `lto`'s pair 0.832 / 0.831, its (ii) False on two `heap.d59-layers` rows;
  - over `heap`'s pair 0.966 / 0.960, its (ii) False on two `heap.d59-layers` rows;
  - `candidate-fat` over `lto-fat`'s pair 0.930 / 0.920, its (ii) False on one scaling row;
  - `candidate-fat` over `heap`'s pair 0.974 / 0.960, its (ii) True.
  - Both candidates' own (ii) is True over the base.
- The data at L0 (D71), `interp`'s mean:
  - `zeroed` over the base 0.703;
  - the switch alone over the base 0.887, and over `zeroed` 1.260;
  - the heap under the switch over the heap 1.012;
  - every switched configuration's commit charge 4 209.4 MB.

**Departures**, each recorded in the slice's plan and progress files:

1. *The transfer over the ssh link* (the brief): the bundle, the job scripts and the records went by
   `scp` to and from the share's folder on the machine, every `token=` redacted there before
   anything came back; no other folder was touched.
2. *The preparation's no-op part without the short clock probe* (`--no-clock-probe`, as WS-P3.9's
   and WS-P4.3's preparations): a part that runs no command needs no probe.
3. *Each hold followed by a `Wait-Process` waiter* (the integrator's launch), not WS-P4.3's silence
   until the projected end. One `ssh` session a hold, opened at the job's start, before its floor,
   held `Wait-Process` on the job's process until its end, then read the job's marker and the
   system's boot time. Nothing else reached the machine during a hold.
4. *The window re-projected from its own records* (`plan`'s model, the slice's script). After H01
   the bracketed benches repeated half their timed runs (finding 1), and the scaling, which no
   earlier hold had bracketed, was costed at `platform_costs`' share. That put H07 and H08, one
   command each, at 60.5 and 58.8 minutes. The integrator ruled (2026-11-06 20:04) that a hold still
   at 57 or more after H06's re-projection should run with its limit raised to 90 minutes for that
   one command (the machine's standing grant of 2026-11-02 18:15). After H06 (the scaling's own
   share, 0.20) they stood at about 51.5 and 50.1 and ran under 60 (42.9 and 42.3): the grant was
   not used.
5. *H16, a sixteenth hold* (the integrator's ruling of 2026-11-07 01:55, its option chosen at 01:56;
   ADR-026 C.3's band read per set, here on a target row). The rows were H06's two D59 15-worker
   round trips, whose ρ moved by about the band's size at one layout alone and lay above 1 + σ:
   `(Task execute: [ i ]) value` (ρ₀ 1.090, ρ₁ 1.000, σ 0.087) and `([ i ] future) value` (1.025 /
   1.094, σ 0.079).
   - The condition: `keep` over H01 to H15 still found them the only rows that made the heap's (ii)
     False while its (i) was True. It did.
   - The hold: `run lever-p5 --only heap.d59-sched-loops-publication --runs 5 --no-build`, the
     command's eight prepared configurations (the driver selects commands, not configurations:
     finding 4), `lto` and `candidate` as data, read for nothing.
   - Pre-registered: the heap's (ii) on the command's rows read from H16's records alone, H06's
     beside it, never combined; no further re-measure; the rest of H06 stands. H16 read 1.043 /
     1.028 (σ 0.082) and 1.045 / 1.040 (σ 0.073), no row of the command above 1 + σ.
6. *`keep` between holds deferred while the Mac's measuring lock was held* by WS-P5.2's holds
   (`keep` over the window's records is seconds of a core). It ran after H01, H03, H04 and H10 to
   H15, each time over every hold so far, with the band's check; the summaries and the builds' check
   (a fraction of a second) ran after every hold.
7. *The section's `keep` reading is over H01 to H15*, H16's apart (departure 5).

**Findings**, none acted on (the slice measures only):

1. *The background was higher than in WS-P4.3's window*: the floors read 0.52 to 0.99 % against
   0.40 to 0.70 %, and 27.7 % of the bracketed timed runs were kept marked against 11.0 % (H01: 130
   of 290). No process of ours or of the study was there; the rest is the administrator's, recorded,
   never fought. One reading of 9.69 % followed H08's round-2 run under `candidate-fat-L0` (the run
   marked, the next one's start 0.57 %).
2. *The plan under-costs the scaling's repeats*: no earlier hold bracketed the scaling, so `plan`
   reads its share as zero (WS-P5.1's finding 2 foresaw it). Here its brackets repeated 0.20 to
   0.27 of their timed runs on one worker and 0.29 to 0.42 on fifteen. A later plan can take its
   repeats from this window's holds (`--repeats-from`).
3. *The smoke's heap stand-in made the plan over-cost the heap's runs*. WS-P5.1's smoke ran
   WS-N4.1's 29798942, the form before its fix, at 1.28 to 1.43 of the base's time, while the
   measured heap runs at 0.72 to 0.79. Every heap and candidate run was so projected too long: the
   suites' holds ran 26.1 and 36.5 minutes against 35.1 and 47.6, D59's demo with the clean build
   34.4 against 47.9.
4. *The driver cannot restrict a command to some of its configurations*. `--only` selects commands;
   a role `--build` leaves unnamed is built from the checkout's `HEAD` under its own name, not
   dropped (only a set's optional roles are; `lever-p5` declares none). So H16 ran its command's
   eight configurations for the heap's pair (for the kit, should a later re-measure need it).
5. *`keep`'s heap remainder against `zeroed` reads no row when `zeroed` runs at L0 alone* (D71):
   `against_zeroed` needs both layouts. The section computes it at L0 from the same medians:
   `interp`'s mean 1.027 (`garbage` 0.885, `Plain` 1.121), the reference suite 1.080 (for the kit).
6. *The band* (C.3) over H01 to H15: 57 lines.
   - 21 are lever rows whose ρ moves by the band's size at one layout alone. Four of them lie above
     1 + σ: the two D59 rows above, in ms and µs, measured again in H16 and within 1 + σ there. The
     rest lie within it, most on `heap.d59-layers`, D59's round trips and the commit charge's wall.
   - 36 are the base's own layout moves: `heap.d59-layers`' per-entry rows up to −20.0 % and
     +18.8 % (σ up to 0.23), `heap.commit`'s system-allocator rows up to −15.0 %, and `G.interp-1`'s
     `object` loop +4.6 %.
   - None was measured again but H16's.
7. *`best`'s mask lands in either group* (WS-P4.3's finding 7): the short probe's best-ranked
   processor ran in group 1 at about 5.04 GHz in 9 holds and in group 0 at about 5.33 GHz in 7. The
   unpinned load ran on group 0's processors 6 to 8 (5.29 to 5.66 GHz).
8. *A follow-up script edited while it ran* (the slice's own, H02): bash re-read the changed file
   and ran the hold's waiter a second time, which returned at once and fetched the same archive
   again; nothing else repeated, and no script was edited while running after it.

## Implementation notes of slice P5.4 (ADR-027, 2026-11-07)

Slice WS-P5.4 stated the round's verdicts (G.2's row; A.1, A.2, E; the administrator's decisions D69
to D71), documents only: no hold ran on either machine and no code changed. The verdicts are in
`crates/mt-conformance/benches/RESULTS.md`, section "The levers' follow-ups (ADR-027): the
verdicts", written from main c90f946d, both machines' sections merged.

**What was read.**
- This record whole, with D69 to D71 and the notes of P5.1, P5.2 and P5.3, and WS-N4.1's notes on
  its branch (`ws-n4.1` at 9441810e: the form, its slowdown on Windows and the fix 9f287e44).
- Both machines' sections of RESULTS.md; ADR-026's notes of P4.4 and its verdicts' section, the
  precedent of form; `tools/platform_study.py`'s module documentation (`keep`, `same-code`) and
  `docs/maintain/development.md`'s rows of it.
- `keep`, run from the slice's tree, whose kit is K′'s (no file of it changed since `e20529ff`):
  - the release machine's `lever-lto` H1 to H5 as measured, and the same holds without the seven
    disturbed runs (WS-P5.2's departure 2). The prebuild part, the `--bodies` check and H1's
    three set-aside attempts lie outside the holds and were left out;
  - the administrator's Windows machine's `lever-p5` H01 to H15 together, H06 alone and H16 alone,
    the preparation and the `--bodies` check left out. All three outputs equal WS-P5.3's own byte
    for byte, as text and as JSON.
- The integrator's two `same-code` outputs of 2026-11-07 01:23: K′ against `measure/heap` and
  against `measure/switch`.
- WS-P4.3's `band.py` over the slice's own `keep` output on both machines: the slices' lines.
- Where a reading asks for a figure `keep` does not print, the slice computed it from the
  medians of `keep --json` in its scratch directory: the heap's remainder against
  `zeroed-semispaces` at L0, and the time the scaling's transaction adds over its inline loop.

**Each reading applied** (the brief's, each recorded in the slice's progress file):
1. *LTO by A.1.* Both forms ship to both machines (A.2), so each needs (ii) on both. On the release
   machine both read (i) true and (ii) false, in the records as measured (thin LTO 7 rows above
   1 + σ, fat 3) and without the disturbed runs (8 and 3): neither is kept, whatever the
   administrator's Windows machine reads. (ii) was true in neither reading, so no message went to
   the integrator. Both machines' (i) to (iii) and `lto_forms` are stated as data.
2. *D70 item 2* chooses between forms that pass. Neither passes, so thin against fat is data: fat
   over thin 1.001 / 0.990 (σ 0.013) on the release machine, 0.902 / 0.904 (σ 0.016) on the
   administrator's Windows machine.
3. *The heap's (ii) on the administrator's Windows machine*, by the integrator's ruling of
   2026-11-07 01:55, pre-registered before H16 ran: `heap.d59-sched-loops-publication` from H16
   alone, H06 beside it, never combined; every other row from H01 to H15. Verified: over H01 to H15
   the heap's (ii) is false on exactly H06's two 15-worker round trips (four of `keep`'s lines, each
   row in ms and in µs per iteration), and none of its other 153 rows lies above 1 + σ; H16 alone
   puts none of the command's 50 rows above it. So (ii) is true there.
4. *The heap's (ii) on the release machine is C.7's proof* (A.1): `same-code` read K′ `e20529ff`
   against `measure/heap` `110de0b6` and against `measure/switch` `e0cafbcb` as the same code, exit
   0 both times — the code sections `decaf01bef4f0b03…`, 7 944 symbols, `step::<Plain>` at page
   offset 8 636, `send_at::<Plain>` at 2 880, the image `d9f88bba…` —, the files' SHA-256s
   differing, printed and not checked (`096a6a30…`, `d1a60537…`, `4a202fcd…`, 5 063 408 bytes each).
5. *The heap's (i) and (iii)* by D69 item 4: `interp`'s mean 0.726 / 0.723 (σ 0.014) and the
   reference suite 0.794 / 0.793 (σ 0.019) at most 0.98 at both layouts; the commit charge of
   `run --eval '3 + 4'` 118.0 MB, the base's, and the suites' peaks 0.999 to 1.012 of the base's.
   Its remainder against `zeroed-semispaces` recorded at L0 (departure 1). **The heap's form is
   kept.**
6. *The factorial* (A.1): with neither LTO form kept, its pairs count for no verdict and are given
   as data, among them WS-P5.3's two `heap.d59-layers` rows of the heap over thin LTO's pair.
7. *D69 item 3*: the switch ships with the heap's form, its default path read through the heap's
   verdict, its charge (4 209.4 MB against 118.0) stated, its rows at L0 as data.
8. *The stack band* (ADR-026 C.3): the rows named with the slices' notes; neither machine measured
   a layout again (H16 measured a command at the same layouts and seed).
9. *C.6* answered by its own rule from the v0.2.0 tree's reading (finding 2).
10. *E (a)* (D69 item 1): a lever is kept, so ManyTalk 0.2.2 at the round's end. ADR-024 D.4's run
    does not follow: no LTO line is kept, so the release profile does not change.

**Departures**:
1. *The heap's remainder against `zeroed-semispaces` at L0 alone*, from `keep --json`'s medians,
   since `keep` reads it at both layouts and `zeroed` ran at L0 alone (D71; WS-P5.3's finding 5):
   `interp`'s mean over the reference executor's eight loops 1.027, the reference suite 1.080:
   WS-P5.3's figures.
2. *The time a transaction adds over the inline loop* (elapsed − inline loop, the scaling's rows),
   computed from the same medians to name what the records show of WS-P5.2's finding 1's cause:
   arithmetic over the records, not a measurement.
3. *No CHANGELOG line*: round-rules asks for one, but the brief makes `README.md`,
   `docs/maintain/roadmap.md` and `CHANGELOG.md` the integrator's.
4. *The kept lever's sentence written before its merge*: `docs/understand/architecture.md`'s platform
   paragraph (WS-H's file) in a commit of its own, to be merged with WS-N4.1's branch, as ADR-026's
   notes of P4.4 (departure 3) wrote theirs.

**Findings**, for the integrator and the administrator:
1. *Every LTO row above 1 + σ follows the iterations run inside an attempt* (WS-P5.2's finding 1, a
   later round's question). The scaling's bodies run as members of one transaction's family, their
   inline loop outside it. Thin LTO adds about 6 to 17 ns to each iteration a body runs inside the
   transaction, about alike for the three bodies (fat LTO 2 to 15), while the inline loops read
   0.92 to 1.02 of the base's. So the 1 µs bodies' 1 000 000 iterations stay within σ, and the 10
   and 100 µs bodies' 5 000 000 lie above it where the members run one after another (window 0, or
   one worker), not where 15 workers run them side by side; `tx_costs`' owned read inside a
   transaction is the same path. The interpreter runs an attempt's steps under
   `exec::step::<InAttempt>`, whose placement the records do not hold: they hold `step::<Plain>`'s
   and `send_at::<Plain>`'s. On the administrator's Windows machine the same rows read 0.86 to 0.92
   for thin LTO. Nothing was measured for the cause.
2. *C.6's K′ reading is warm against cold*. The driver passes `--warm-ms 300` to every bench, so
   K′'s bench inserts a busy-wait of 300 ms before each doit's clock (its command line of 972
   bytes), while `diag.inline-gap.doit`, a probe, runs cold (840 bytes). On v0.2.0's tree both ran
   cold: v0.2.0's bench predates the warm rule and its output names none. So C.6's answer rests on
   v0.2.0's tree alone — the gap back on 0.2.0's binary, 1.032 (1.001 to 1.041 by round): 0.2.0's
   code, not P2.3's session —, and K′'s 0.925 compares a warm doit with a cold one. The records
   hold no cold reading of both programs on K′'s binary; P4.5's on the same `manytalk` read them
   alike (888 against 890 ms).
3. *Fat LTO on the administrator's Windows machine, a question for the administrator.* There both
   forms read (i) and (ii) true, fat LTO at `interp`'s mean 0.760 / 0.754 and over thin 0.902 /
   0.904; over the heap's pair 0.974 / 0.960 with (ii) true, the heap with fat LTO 0.707 / 0.694 of
   the base's. A.2 ships LTO to both machines, so this is no verdict. It raises whether the Windows
   build alone should carry an LTO form — a profile or setting the Windows build alone reads, where
   Cargo's `[profile.release]` is one for every target (Found 4) — and what the release machine's
   proof would then be, B.3 (c) having refused a shipped build that is neither measured nor tested.
   No design is recommended.
4. *The factorial's `heap.d59-layers` rows*: should an LTO form be kept later, the heap's form over
   its pair would be read there, and over thin LTO's pair two of those per-entry rows lie above
   1 + σ (1.306 / 1.656, σ 0.484; 1.387 / 1.091, σ 0.380), rows of tens of nanoseconds on which the
   base's own layouts differ by up to 20 %.
5. *D59's 15-worker round trips move between holds by about the band's size*: the heap's
   `(Task execute: [ i ]) value` read 1.090 / 1.000 in H06 and 1.043 / 1.028 in H16, its
   `([ i ] future) value` 1.025 / 1.094 and 1.045 / 1.040; in H16 the heap with thin LTO, read for
   nothing, put the latter at 1.083 / 1.018 (σ 0.073). Rows whose spread reaches their σ.
6. *The kit's findings*, each named in the section with whether it is a follow-up: `plan`'s
   under-costing of the scaling's repeats (no code follow-up: a later plan reads this round's
   bracketed holds with `--repeats-from`); D71 item 3's five rounds reaching no row of `lever-lto`
   (no follow-up for this round; a later decision states the rounds of a target row that is a guard
   row too); the smoke's heap stand-in over-costing the plan (none); the driver unable to restrict a
   command to some of its configurations (a kit follow-up, should a re-measure need it); `keep`'s
   remainder against `zeroed` at L0 alone (a kit follow-up); the background, `best`'s mask and the
   slice's edited script (none).
7. *For 0.2.2's gates*: their step 5 reruns `family_costs --only scaling`, whose brackets (C.2)
   nearly double its invocation (WS-P5.1's finding 2); `--brackets off` restores the earlier
   timing, the gate's choice.

**What the slice changed**: RESULTS.md's verdicts' section and these notes; ADR-021 E.4 (c)'s note
on LTO and ADR-026's pointer from its "Verification at the release" to this record (a commit of
their own); `docs/understand/architecture.md`'s platform paragraph for the kept heap's form and its switch (a
commit of its own, WS-H's file). No code changed, and `Cargo.toml` is untouched. This record stays
Proposed.

## Implementation notes of slice P5.5 (ADR-027, 2026-11-07)

Slice WS-P5.5 re-took the §34.4 baseline on 0.2.2's release candidate on the release machine (E (a);
G.2's row; the administrator's decision D69, item 1), measuring only: no code changed. The numbers
are in `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.2.2: the §34.4 baseline
(release candidate 1fdd6443)", the section `tools/baseline_check.py` reads from now on, placed
before "Commands". The run records stay in the slice's scratch directory on the release machine
(ADR-025 E): a JSON line a try, every output beside it.

**What ran.**

- *The candidate*: main 1fdd6443, pushed at 07:29 on 2026-11-07 — 0.2.1's release with the round's
  kit (e20529ff), its measurements and verdicts, the kept lever (the heap's access path for Windows
  alone and D62's switch, WS-N4.1, merged as 20681422) and the version 0.2.2 (WS-H4.1).
- *The builds* (07:34 to 07:36, under the lock), WS-P4.5's: `platform_study.py seed --build
  base=1fdd6443 --max 1`; the seed moves `step::<Plain>` from page offset 6 308 to 11 252, so L1 is
  `-C metadata=placement-1` (B.2's check; no `fn-32`). L0's `manytalk` is `f695cb07…` (5 062 448
  bytes), L1's `6a97cfc5…`; both build the image `4a5c49ba…`; e4b4bfb rebuilt WS-P4.5's binary and
  image byte for byte.
- *The code against 0.2.1's* (the brief: "equal code is expected, not assumed"): not equal (finding
  1). `same-code` located it, build-only under the lock (07:36 to 07:37): K′ `e20529ff` against
  `393e6028` (main after WS-N4.1's and WS-P5.4's merges, still 0.2.1) the same, exit 0; `393e6028`
  against the candidate different in code, symbols, hot offsets and image, exit 1. The integrator
  was told with the plan (07:37) and ruled at 07:38: measure L0 as it is, state the cause and that
  0.2.1's numbers are another layout of the same code, name every row beyond its range, and a move
  of the stack band's rows at L0 to the integrator before the next hold.
- *The plan* (sent 07:37, kept at 07:38): WS-P4.5's four holds and tools, three commands moved
  (`strings` and `subdivisions` from H3 to H1, the futures demo from H2 to H4) so that the scaling's
  brackets and the horizon's spread kept each hold within 48 projected minutes; 147.8 projected
  minutes. At 07:40 the integrator added the stack band's rows read directly (departure 3), into H1
  (43.6 projected minutes with them): 158.5 in all.
- *The holds* (WS-P4.5's `hold.py` with WS-P5.2's light polling: a reading every 90 s while the Mac
  read 5 % or more; started detached, back to back by WS-P4.5's chain): H1 08:07:55–08:49:02 (41.1
  min), floor 2.99 %; H2 08:50:42–09:42:15 (51.5 min), floor 2.87 %; H3 09:48:48–10:28:54 (40.1
  min), floor 3.00 %; H4 10:33:13–11:05:29 (32.3 min), floor 2.87 %; 165.0 minutes of the lock,
  every command exiting 0, no hold void, no command deferred. H1's start waited 26.7 minutes of
  readings (Spotlight, `mediaanalysisd`, `searchpartyd`, the readings near 5 %), H3's 6.5, H4's 4.3.
  After H1 the slice read the band's rows before H2 began (a pause file held H2's pre-wait) and told
  the integrator at 08:49: no move.
- *Kept marked after two tries*: `plain-1280` (H1), `scaling@L1` (H2), `horizon@L0` and `horizon@L1`
  (H3) and `futures-demo@L1` (H4), every one by readings at its section's edges; RESULTS.md's holds
  table gives each reading.

**The checks** (D39, D46; C.2: `L0 (L1)`, the `reshuffle` column reported, never checked), as
`baseline_check.py` reads them: G.5's 10 µs bodies outside a transaction **10.02×** (9.75×) against
8×, Q.2's 100 µs bodies inside one transaction **8.75×** (8.74×) against 7×, D38's row **5.51×**
(5.47×) against 5×; warm 10.83× (10.69×), 8.84× (8.87×) and 5.58× (5.45×). 0.2.1's candidate read
9.76× (9.42×), 8.72× (8.94×) and 5.52× (5.50×). At 1 280 and 2 560 bytes of environment every check
holds at both layouts. `tools/baseline_check.py` is green against the section without
`--with-benches`, and with it (its rerun of `family_costs --runs 3 --only scaling`, bracketed:
10.08×, 8.64×, 5.49×).

**Departures**, each the integrator's ruling or the slice's, recorded in its plan and progress
files:

1. *WS-P4.5's departure 1 again* (the integrator, 07:38): L0 and L1 alternate run by run where a
   bench alternates builds itself and in the checks' doits; every other command ran one invocation
   per layout, back to back, the pair's order reversed from command to command, so its reshuffle is
   a back-to-back pair's.
2. *The scaling bracketed* (C.2, the bench's default since WS-P5.1), where WS-P4.5's ran
   unbracketed: as the gate's step 5 and `baseline_check.py --with-benches` run it. It took about 12
   minutes an invocation against 4.4, and `--only conflict`, the same runner, 143 s against 52
   (finding 5).
3. *The stack band's rows, added* (the integrator, 07:40): `platform_costs --runs 3 --only interp
   --mark-at 5.00 --warm-ms 300` under the reference executor and on one worker, one invocation a
   layout, back to back, the order reversed between the two, at H1's end: WS-P5.2's driver's flags,
   its three rounds as `--runs 3`, so that its base rows on K′ (0.2.1's layout) compare as data from
   another session. These two commands alone ran with the warm rule.
4. *H1's first pre-wait set aside* (07:38:50 to 07:40:38, the lock never taken), stopped by the
   slice to add the band's rows; and a pause file that held H2's pre-wait from H1's end until the
   slice had read the band's rows (36 s).
5. *No smoke run*: WS-P4.5 ran every command once with `--quick` before its holds; here every
   command was WS-P4.5's at its command line, the two benches the kit changed run as main has them,
   and the morning's quiet moments went to the holds.
6. *A marked command's second try is kept*, the wrapper's rule, also where the first read fewer runs
   kept marked: `scaling@L1`'s second try kept 18 of its 135 bracketed runs marked, its first 7.
7. *E.4 (a)'s counts at L0 alone*, as WS-P4.5's; `level0_costs`' flag-on sibling section not asked
   for.
8. *A row's range*: the brief's "a row that moves beyond its range" read as the span of its two
   layouts (C.2), a row beyond it where 0.2.2's span and 0.2.1's do not meet; RESULTS.md names every
   such row.

**Findings**, for the integrator and the release's documents:

1. *A version's bump re-lays out the release machine's build.* With one codegen unit, WS-H4.1's
   change of the workspace version (0.2.1 to 0.2.2, `Cargo.toml` and `Cargo.lock`; nothing else of
   it reaches the code) moved L0's code sections from `decaf01b…` to `3fe4ee10…` and `step::<Plain>`
   from page offset 8 636 to 6 308; `__text` 3 241 660 bytes against 3 241 916. Cargo folds a
   crate's version into the metadata of every crate of the workspace, as `-C metadata=placement-N`
   does a seed, so every release is a reshuffle of its code: 0.2.2's L0 and L1 are a third and a
   fourth layout of 0.2.1's code. The heap's form leaves the Mac's code as it was in its merged form
   too (K′ against `393e6028`, the same), so A.1's proof holds for what ships; the candidate's code
   differs from 0.2.1's by the version's layout alone.
2. *No layout landed in the stack band*: `interp`'s loops at L0 read 0.979 to 1.016 of K′'s L0
   (`object` 1.011 and 1.006), at L1 0.978 to 1.008 of K′'s L1; C.1's `Plain` loop through e4b4bfb
   0.986 to 1.009 of 0.2.1's L0; the checks' inline loops 0.97 to 1.02 of 0.2.1's.
3. *126 of the 521 values set beside 0.2.1's moved beyond their range*, 21 by 3 % or more
   (RESULTS.md, "Rows beyond 0.2.1's range", every one named). Most of the large ones are in-process
   rows of the TM that follow the version, not the seed: an establishment's 256 verdict entries
   257.5 (267.0) ns against 434.3 (406.1), its 256 undo and redo entries, the relabels, a retry's
   rollback of 1 001 and 10 001 entries (2.17 and 20.33 µs against 2.42 and 22.67) — each version's
   two layouts agreeing, three of them back at 0.2.0's values. WS-P4.5's item 3 read their move from
   0.2.0 as the new code's; with the code unchanged they moved back, so that reading does not hold,
   and the records do not tell what they follow. No image-level row moved with them.
4. *The rest beyond 3 %*: three differences of loops at the benches' resolution (a future's
   overhead, an aborts-and-extensions rate of 0.003 against 0.002, a one-entry rollback of 0.12
   against 0.08 µs), and single rows of a few per cent at both layouts — an ASCII String's `size`
   with its last character not ASCII (+4.1 %), a commit's cost per further written cell (+4.1 %),
   one worker's futures in the futures demo (−3.7 %), the serial run's 1 µs inline loop (−3.4 %) and
   a few in-process rows of the TM by about 3 %.
5. *The scaling with C.2's brackets costs time*: about 12 minutes an invocation of `--runs 3 --only
   scaling --warm` (153 bracketed runs, each with a reading of about 2.3 s, repeats beside them),
   where WS-P4.5's unbracketed invocations took 4.4; H2 held 51.5 minutes against 39.5 projected,
   `scaling@L1` running twice. The release gate's step 5 and `baseline_check.py --with-benches`
   rerun the section so (WS-P5.4's finding 7: `--brackets off` restores the earlier timing, the
   gate's choice).
6. *C.5's fix at work*: in `gc_costs`' soak pass WeakReferencesTest's run spent the step budget at
   both layouts and its ten tests ran apart, so every selected test is counted (987, as 0.2.1's);
   the share of the tests' time reads 4.29 % at L0, 0.2.1's 4.29 %. The horizon's composition, left
   as it was, ends classes at the budget or at an unhandled `TestFailure` run by run, as WS-P5.1
   read it.
7. *The background decided the starts*: the morning's readings sat near the limit (the
   administrator's session, Spotlight, `mediaanalysisd`, `searchpartyd`, `biomesyncd`), H1's start
   waiting 27 minutes; inside the holds the marked commands' edges read up to 25 %, the benches
   repeating what they read so.

**What the slice changed.** RESULTS.md's section and these notes; no code, no default, no check.
This record stays Proposed.

## Verification at the release (integrator, 2026-11-07)

Main 34786023, pushed, on the release machine (Mac16,6: 12 performance and 4 efficiency cores, the
machine of ADR-021 E.6, whose checks bind by D39) and on the administrator's x86_64 Windows machine
(ADR-024, D52). Its code is the release candidate's, 1fdd6443: every commit after it changes
documents alone, and `tools/baseline_check.py` finds no measured file changed since. It holds,
since 0.2.1's release (b99789ef), the merges of this round: D68 (d1927981), this record
(4131c4d4), D69 (59fdbe2d), D70 (0eee448d), WS-P5.1's kit and the LTO levers' branches with D71
(e20529ff, K′), WS-P5.2 (edd10159), WS-P5.3 (c90f946d), the kept lever — the heap's access path
for Windows alone and D62's switch, WS-N4.1 (20681422) —, WS-P5.4's verdicts (393e6028), WS-H4.1's
version 0.2.2 (1fdd6443, the release candidate), WS-P5.5's baseline on the candidate (a9154365)
and the CHANGELOG's cut (34786023). The release profile is 0.2.1's, so ADR-024 D.4's run without
the ARMv8.1 atomics, which 0.2.1's release made on its new profile, was not repeated.

E (a)'s release is met:
- **The release gate on the release machine.** `scripts/release-gate.sh --seeds 1000
  --with-benches` (`MT_MEASURING_LOCK` the session's lock) passed every step on 34786023 in 3 h
  18 min: step 0 the binaries and a fresh image; step 1 the stage-6 gate in 5 240 s — the soak's
  993 tests, 902 passing and 91 skipped, over parallel seeds 1..1000 on 15 workers in 3 461 s, the
  fault-injection soak's 234 tests in 254 s, the Rust rows, the exit tests, the model check, the
  interleavings and the plans: stage gate 5 with all 240 rows, stage gate 6 with all 290, every
  test over 1000 seeds —; step 1b the stage-7 gate in 4 613 s — the differential check of 3 259
  test outcomes, 65 pass traces and 400 workload runs, none disagreeing with the reference executor
  without the flag, the soak under `--level0` (993 tests, 949 passing and 44 skipped, in 4 093 s),
  its fault-injection soak (234 tests in 255 s), the collector's stress and one worker under the
  flag, and stage gate 7 with all 292 rows of stages 1 to 7 —; step 2 the fixpoint (6 964 methods,
  7 861 blocks, 0 differences, 17 s); step 3 the statement under both executors, with and without
  `--level0`; step 4 the thirteen browser legs (95 s); step 5 the baseline, WS-P5.5's section on
  the candidate with its three checks at L0 (10.02×, 8.75× and 5.51× cold, 10.83×, 8.84× and 5.58×
  warm, the reshuffle's 9.75×, 8.74× and 5.47× beside them, reported), the bench's rerun reading
  9.79×, 8.81× and 5.67× (627 s, the scaling's brackets included: WS-P5.4's finding 7); step 6 the
  clean-machine quickstart (73 s); step 7 `scripts/check.sh` (1 165 s); step 8 the version, 0.2.2;
  step 9 the archive (9 377 233 bytes, its smoke test passing). No log held a session token.
- **The release gate on the administrator's machine** (ADR-024's "verified", D52): a `git clone` of
  a bundle of 34786023 into a fresh work directory, then `scripts/release-gate.sh --seeds 1000` at
  63 workers and 47 test threads, with Rust 1.99.1, in 3 h 51 min (0.2.1's run: 5 h 06 min). Every
  step passed on the first run: step 1 the stage-6 gate in 6 390 s (0.2.1's: 8 393 s), the soak's
  993 tests over parallel seeds 1..1000 in 4 546 s (6 303 s), all 240 rows of stages 1 to 5 and all
  290 of stages 1 to 6; step 1b the stage-7 gate in 6 060 s (8 259 s), its differential check of 3
  259 test outcomes, 65 traces and 400 workload runs disagreeing nowhere, the soak under `--level0`
  in 5 377 s (7 287 s) and all 292 rows; step 2 the fixpoint at 0 differences; step 3 the statement;
  step 4 the thirteen browser legs (121 s), none logging a console error; step 5 the baseline's
  three checks read as information, not the release machine's (D39); step 6 the quickstart; step 7
  `scripts/check.sh` (1 084 s); step 8 the version, 0.2.2; step 9 the archive
  `manytalk-0.2.2-windows-x86_64.zip` (9 780 040 bytes, its smoke test passing). The gate is no
  measurement: its shorter times are one session's, beside the kept lever's rows (WS-P5.3),
  not in their place. No log held a session token, and no process of the run was left.
- **The suite.** 1817 SUnit tests, 1726 passing and 91 skipped, under each executor; 1773 passing
  and 44 skipped with `--level0`; a fresh image of 580 classes and 6 964 methods (runtime layout
  version 10), 12 810 912 bytes, its SHA-256 the same on both machines,
  4a5c49ba02254bac34f7d4c240f281b4906fbca01eee8760b353cf154edfac90.
- **The archives** (E (a); ADR-024 E): `manytalk-0.2.2-macos-arm64.tar.gz` and
  `manytalk-0.2.2-windows-x86_64.zip`, each with its `.sha256`, which replace 0.2.1's as the
  supported series' (D45); the tag's archives are built again on the tagged commit, since they
  carry the documents this acceptance changes.

The administrator's decisions at the release (D72; the administrator, 2026-11-07: "Accept and
release", and on fat LTO for the Windows build alone "Record for later"):

1. **This record** accepted as built, with the departures in its slices' notes and the amendments
   made at the merges — F's pointers in ADR-024 (B.6), ADR-026 (its follow-ups), ADR-021 (E.4 (c)),
   ADR-007 (the note on `mt-platform`) and ADR-011 (A.2's note) —; 0.2.2 released: the integrator
   tags the release commit `v0.2.2` and attaches both archives and their `.sha256` to it in the
   repository (`CONTRIBUTING.md`, "The release").
2. **The round's worktrees**: the slice worktrees of the levers' follow-ups removed, with the slice
   branches merged into main, once the tag and the archives are out; the branches not merged — the
   LTO levers' branches and the measured commits the records cite (`measure/*`) — kept in the
   integrator's clone.
3. **The administrator's machine**: the work directories of the round's slices and of the gate's run
   there, their toolchain overrides and the share's transfer folders removed by the integrator once
   the Windows archive of the tag is built.
4. **Fat LTO for the Windows build alone** (WS-P5.4's finding 3: on the administrator's Windows
   machine fat LTO read (i) and (ii) true, `interp`'s mean at 0.760 / 0.754 of the base's and 0.902
   / 0.904 of thin LTO's): recorded for a later round as an open question — a profile or setting the
   Windows build alone reads, and what the release machine's proof would then be (B.3 (c)); nothing
   is designed or measured now.

Follow-ups recorded in the notes, none needed for 0.2.2:
- Fat LTO for the Windows build alone (item 4); the cause of the transaction rows both LTO forms put
  above 1 + σ on the release machine (WS-P5.2's finding 1, WS-P5.4's finding 1), unmeasured.
- The kit (WS-P5.4's finding 6): the driver cannot restrict a command to some of its
  configurations; `keep`'s remainder against `zeroed-semispaces` reads L0 alone. The gate's step 5
  with the scaling's brackets nearly doubled (WS-P5.4's finding 7), `--brackets off` the gate's
  choice.
- The version's bump re-lays out the release machine's one-unit build (WS-P5.5's finding 1): a
  release's version change acts as a reseed, so its baseline is taken after the bump, as here; the
  transaction manager's in-process rows that followed the version rather than the seed (WS-P5.5's
  notes) are not traced.

## Amendment (ADR-028: the follow-ups placed, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) places "Verification at the release"'s
follow-ups: fat LTO for the Windows build alone (M row 4a, the administrator's "Record for later",
D72 item 4) and the cause of the transaction rows both LTO forms slowed on the release machine (4b)
are deferred to a later platform round, and P5.4's finding 6 (4c) with them; P5.4's finding 7,
`--brackets off` for the release gate's step 5 (4d), is slice WS-D9.3's; P5.5's finding 1 (4e) is
applied as a rule — the close's baseline taken on the candidate after the version's bump (ADR-028
L.3, slice WS-P6.3) —, its cause deferred with 4b.

*Slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* nothing changed here.

## Amendment: Thin LTO measured again (D187, 2026-12-11)

Round PF (slices WS-PF4 and WS-PF4L, 2026-12-10 and 11) measured B.3's two forms again on main
5011ac04, at L0 and L1, on the release machine, the administrator's Windows machine and the Linux
machine: six release builds a machine, one image, the `interp` rows with the JIT off, the scaling
rows on 15 workers with the JIT off and on and on one worker with it off, and the suite, five
rounds alternating, the release machine's first hold in D150's 10 % form and the others under
D55. The records, every ratio and the builds' SHA-256s: `RESULTS.md`, "Thin and fat LTO measured
again (WS-PF4, WS-PF4L; D187)".

- **Thin LTO: no row slower on any machine.** `interp`'s geometric mean 0.958 / 0.962 of the base's
  time on the release machine, 0.973 / 0.971 on the administrator's Windows machine, 0.951 /
  0.947 on the Linux machine; the suite 0.969 / 0.970, 0.964 / 0.960 and 0.931 / 0.981 (within
  at L1); the JIT-on rows within about ±2.5 %. The clean build 0.97 to 1.01 times as long, the
  binary 0.998 to 1.035 times as large. November's rows above 1 + σ inside a transaction (B.3's
  verdict by A.1 (ii)) did not recur where measured: the 10 and 100 µs bodies inside a
  transaction, on one worker and on 15, read a gain, within or layout on every machine, none
  slower (layout: the administrator's Windows machine's 10 µs bodies at window 16, 1.171 / 0.831,
  D75; the 1 µs bodies and `tx_costs`' owned read were not measured again).
- **Fat LTO: the same gain on the interpreter and one row slower**, the 10 µs bodies on 15 workers
  inside one transaction at window 0 (1.050 / 1.039 on the release machine, 1.086 / 1.075 on the
  administrator's Windows machine; the Linux machine reads it a gain), where it inlines
  `Scheduler::wait_for_runnable` into `Executor::idle_wait`; its clean build 1.53 to 1.60 times
  as long.
- **November's Windows reading is not reproduced**: fat LTO's `interp` 0.760 / 0.754 there (D70)
  is 0.954 / 0.944 today, thin's 0.842 / 0.834 is 0.973 / 0.971 — the gain belonged to 0.2.2's
  Windows build, not to the machine. "Fat LTO for the Windows build alone" (D72 item 4, ADR-028's
  M row 4a) is closed by D187: not taken.

**The administrator's decision D187** (2026-12-11, item 2): `lto = "thin"` in the release profile
on every platform, in place of B.3's `lto = false`; fat LTO and a Windows-only fat form not. Fat
LTO would be worth another look only with the idle path's inlining held in the code (an
`#[inline(never)]` on it, say): a proposal, not measured.

**As built (slice WS-K84):**
- `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `debug = false`.
  `profiling` and `bench` inherit it, thin LTO included, so that they profile and measure what
  ships; `cargo test --release` and the release gate's release tests link with it.
- `[profile.optimised]` keeps `lto = false`, written out as B.3 asked: a clean build of
  `manytalk` takes the same 12 s either way, but its test binaries pay thin LTO's link
  (`mt-conformance`'s `tx_families` and `tx_stress` 9.8 s against 3.9 with `--no-run`).
- The shipped thin build of ws-k84 is the thin L0 arm's code: same size, 48 bytes apart (the
  Mach-O header's UUID and the code signature).
- *B.3's atomics question (ADR-024 D.4, points 5 and 8)*, counted with `otool` in the release
  binaries: the default build has no load-exclusive/store-exclusive loop with or without thin LTO
  (`casal` 398 → 485, `ldaddal` 163 → 164, the inlined copies); with D.4's
  `RUSTFLAGS="-C target-feature=-lse,-rcpc"` thin LTO's build has `ldaxr` 935, `stlxr` 3 005 and
  no `casal` or `ldaddal` left, where the run without LTO kept the precompiled standard library's
  20 and 1 (WS-N1.1): on macOS thin LTO compiles the standard library's own functions with the
  run's features, so D.4's run reaches them there. Not so on the Windows target: the standard
  library's own functions keep their own attributes under thin LTO, the target's baseline
  (WS-PF5's symbol-by-symbol comparison of the x86-64 builds; a thin `+lse` probe for
  `aarch64-pc-windows-msvc` reads `ldaxr` and `stxr` in `Once::call` and `park_timeout`, `casal` and
  `ldaddal` at its own call site). The atomics inlined into the workspace's code follow the build's
  features, LTO or not; the standard library's own functions keep the target's baseline, as before
  D187, and D.4's probe sees both kinds (ADR-024's amendment of 2026-12-11, its A.4 and D.4's
  points 4, 5 and 8). The run itself (point 5) is the integrator's on the next release candidate.
- The release gate's step 5, its only steps that judge speed, holds with thin LTO: the rerun of
  G.5's checks with the JIT off read 10.06× and 10.18× (at least 8×), 8.48× and 8.56× (7×), 2.91×
  and 2.88× (2.5×) in one hold under D55, the `lto = false` build beside it within 1 %
  (`RESULTS.md`, "The release gate's step 5 with thin LTO"). Its static part asks for a new
  baseline anyway, as on main: the next release candidate measures it with thin LTO.
