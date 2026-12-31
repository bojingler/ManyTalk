# Size-sensitivity audit: how the corpus's size and layout change runtime behaviour

Slice WS-K70, a fix-round audit. WS-K69 found Level 0's predictor refusing a method at exactly
654 classes: a metaclass's index is the class count plus its class's index, so the class count
chose the predictor set `Level0Fixture class>>slowPure:` fell into, and seven Conformance-LevelZero
tests deadlocked waiting for a speculation that never came.

This audit looks for every other place where the corpus's size or layout — class indices, the
allocation count before a program runs, the symbol table, the globals — changes what a program, a
test or a tool does. It reads the code rather than trusting test runs; the forcing tests and the
size sweep check what the reading found. The administrator added a second question on the way: the
headroom of every limit and table at the size of a Pharo or VisualWorks image (about 10 000 classes
and 100 000 to 150 000 methods) and of a large application (about 30 000 classes and 300 000
methods), and the walks by class or method count.

The code was read at 3e72d70b (2026-12-08) and WS-K69's branch at 7ca5187b, whose release binary
of 14:11 served the salt sweep's comparison. Line numbers are main's at a2b53ed7, which carries
WS-K69 (it moved Level 0's); the large points, the reruns and the JIT and loading runs used its
release build. An independent review of the first version added F19 and F20 and corrected F10.

Contents:

1. [How the audit was made](#1-how-the-audit-was-made)
2. [The findings](#2-the-findings)
3. [Limits and headroom at Pharo size and at application size](#3-limits-and-headroom-at-pharo-size-and-at-application-size)
4. [The hashed tables against the working set](#4-the-hashed-tables-against-the-working-set)
5. [Walks by class, method, symbol or global count](#5-walks-by-class-method-symbol-or-global-count)
6. [Forcing tests and forcing runs](#6-forcing-tests-and-forcing-runs)
7. [The size sweep](#7-the-size-sweep)
8. [No issue, and why](#8-no-issue-and-why)
9. [Proposed fix slices](#9-proposed-fix-slices)

## 1. How the audit was made

**What was read.** Every fixed-size table indexed by a hash or a modulus (`% N`, `& (N - 1)`,
n-way sets): the method cache, Level 0's predictor, its site records and the shared lessons, the
per-site tables of restricted Level 0, the JIT's code table and inline caches, the symbol table,
the globals table, the object-ID table, the transactional read set, witness log and undo log, the
ownership records' stripes and the code-place cache; what each does when two keys collide and
when it is full.

Then every hard limit — header fields, the class table, symbols, a method's
literals, temporaries and jumps, image fields, the frozen code region —, every threshold that the
image's size moves, every place where an outcome depends on an order (a hash's, a table's, an
allocation's), and every seed.

**The classes of a finding.** *Correctness*: a correct program answers wrongly or fails.
*Liveness*: a program or a test stops making progress. *Determinism*: the same program and seed
behave differently with another corpus size. *Advice*: a hint (a prediction, a lesson, a filter)
is lost or weakened; the program's answer cannot change. *Performance cliff*: a cost that jumps or
grows faster than linearly once a size passes a point. *No issue*: why it is safe (section 8).

**How each was checked.** A forcing test makes the condition happen directly, whatever the corpus's
size: crafted keys, colliding identity hashes found among fresh objects, a table's own functions.
A forcing run moves the hashes without changing the corpus (`manytalk build --salt N`) or runs a
measurement at a size no test reaches. The size sweep (`tools/size_sweep.py`, section 7) is the
cross-check: images of the corpus plus N generated classes, methods or selectors, the
size-sensitive legs run on each, every outcome compared.

## 2. The findings

Twenty-five findings above "no issue". Four of correctness: F1 a defect, F10 the tests' fixed
budgets, F16 the tools' inexact answers, F19 the test runner's leftovers. None of liveness after
WS-K69; two of determinism (F11, F12); four of advice (F2 to F5; F3 also a cliff at application
size); nine performance cliffs (F6 to F9, F18, F20, F22, F23, F25; F22 failed an application's
build at 4 000 classes) and six costs without a cliff (F13 to F15, F17, F21, F24).

The first report to the integrator listed F1 to F17; F18 came from the sweep's selector-heavy point,
F19 and F20 from the review, F21 from the review of slice WS-K76, F22 and F23 from the design round
WS-S0 (ADR-038's findings beside its question), both fixed by slice WS-K94, F24 from the review of
WS-K94, F25 from slice WS-M1, whose hashed method dictionaries met it. The audit missed F25: it read
the runtime's fixed tables and the walks whose length the image's size sets, and took a table that
grows for safe (section 8 says so of two); it did not ask in which order a growing table of the
corpus is filled, nor count a collection filled from another, which no test does above a few hundred
elements. Headroom is given against today's image (656 classes, 9 884 methods, 13 293 symbols, 659
globals), a Pharo-sized one (10 000 classes, 150 000 methods) and a large application (30 000
classes, 300 000 methods). "Size" in the fix column is the expected change: S a function or two, M a
module's mechanism, L a design change with an ADR.

| # | Place | Mechanism | Class | Headroom | Forcing | Proposed fix (size) |
|---|---|---|---|---|---|---|
| F1 | `mt-authority/src/tm.rs:272`, `:546-555` (`ReadSet::record`), bound `:254`; `orecs.rs:48` (`mix`) | The read set's dedup filter has 64 direct-mapped ways keyed by `mix(identity hash, unit) % 64`; `mix` adds the unit after the hash's product, so units 64 apart of one object always share a way, and two objects' locations share one by their identity hashes (1 in 64 per pair). A location re-read after another of its way was recorded takes a new entry: two such locations re-read in turn take an entry at every read. A family member's set is bounded at `RETAINED_READS` (2^20) entries: its read 2^20 + 1 answers `Conflict::Exhausted`, which ends its operation with `ResourceExhausted`. An outer attempt's set grows without bound, and an extension of `rv` and the commit revalidate every entry. | correctness | Not size-bound: any member that re-reads two colliding locations 2^19 times each, or scans more than 64 cells repeatedly. Which pairs collide moves with the corpus's size, the salt and the session's earlier allocations | Three `tm.rs` tests written by this slice, carried un-ignored on ws-k71; Smalltalk reproductions (section 6) | Exact dedup per location (an index as the redo buffer's), or the bound counted on distinct locations (M; slice WS-K71) |
| F2 | `mt-process/src/attempt.rs:180`, `:191`, `:243` (`UndoLog::log`); `mt-interp/src/level0.rs:338` (`LEVEL0_CHAIN_ENTRIES`) | The undo log's filter is the same kind of 64-way table (with a better mix: units 64 apart do not collide, two objects' slots 1 in 64). Two private locations of one way written in turn log again at every write: an outer attempt's log grows with the loop (memory; a rollback replays every entry); broader Level 0's chain (undo + reads + redo, `LEVEL0_CHAIN_ENTRIES` 4096) reaches its bound early and resolves. | advice | Not size-bound; which pairs collide moves with the identity hashes | `attempt::tests::re_writing_two_units_of_one_way_keeps_two_entries`, WS-K71's, on ws-k71 (100 000 writes of two units of one way left 100 000 entries before it) | Each unit once per segment (S-M; WS-K71) |
| F3 | `mt-interp/src/level0_predictor.rs:349` (`Predictor::set`); `mt-interp/src/level0.rs:352` (`PREDICTOR_ENTRIES`) | The predictor keeps 1 024 method records per worker, 512 two-way sets chosen by the class index and the selector's identity hash. WS-K69 places every candidate (evicting the record that keeps least alone), so no method is refused any more; what remains is how many lessons a worker keeps. With W live candidate methods, the share whose set holds at most two (they never evict each other) is 74 % at 500, 42 % at 1 000, 10 % at 2 000 and under 1 % from 4 000 on (section 4). | advice; performance cliff at application size | A Pharo-sized program with a few thousand candidate methods keeps few worker lessons; the shared table (F5) then carries them | `--salt 348` (section 6); WS-K69's `a_method_whose_predictor_set_other_methods_lessons_fill_is_still_a_candidate` | Size the table from the image's method count at session start, or grow it on evictions (M). **Fixed by WS-K82**: a record per four of the image's methods at the session's start, rounded up to a power of two, from 1 024 to 2^18 (4 096 today, 65 536 at Pharo size, 131 072 at application size). The sizes are fixed when the session opens: an application loaded into the image at run time keeps the start-time sizes, and only a session opened on an image that holds it counts its methods. After, the share that fits at 1 000, 4 000 and 10 000 live methods: 91, 42 and 4.5 % on today's image (which has 9 884 methods), 99.95, 99.3 and 96 % at Pharo size, 99.99, 99.8 and 98.9 % at application size (section 4). Forcing test `a_set_filled_past_two_ways_at_the_image_sized_table_still_places_every_candidate` |
| F4 | `level0_predictor.rs:456` (`place_site`) | A site whose set's two ways both hold lasting suppressions is not placed: the new site's lesson is lost on that worker and it keeps speculating (the shared table may still suppress it, `level0.rs:2310-2337`). | advice | As F3 for sites: 1 024 records, 512 sets | Existing `a_sites_record_is_kept_apart_from_the_methods_other_sites` | With F3's resizing (S). **Fixed by WS-K82**: the site records sized as the method records when the session opens (F3's shares and F3's limit for code loaded at run time), the policy kept; a site without a record reaches its lasting suppression through the shared table, two-way since the slice (F5), after its third lesson, its two countdowns lost on that worker. Forcing test `a_site_whose_set_lasts_twice_over_learns_its_lasting_lesson_through_the_shared_table` |
| F5 | `level0_predictor.rs:80` (`LESSON_ENTRIES`), `:574` (`LessonKey::slot`), `:653` (`teach`) | The shared lessons are 4 096 direct-mapped, tag-checked words: a collision overwrites another key's lesson, which is lost, never invented. 78 % of 1 000 live keys keep their word, 38 % of 4 000, 9 % of 10 000. | advice | Effective to about 2 000 keys | Existing `a_race_on_the_shared_table_only_loses_or_delays_a_lesson` | Two-way sets, or a table sized from the image (S). **Fixed by WS-K82**, both: a word per method when the session opens, rounded up, from 4 096 to 2^20 words (16 384 today, 524 288 at application size; code loaded at run time keeps the start-time size), in two-way sets, the lesson worth least giving its way (a countdown before a lasting suppression; a newcomer always gets in, so a set of two lasting lessons gives one up). After, at 1 000, 4 000 and 10 000 live keys: 99.3, 91 and 66 % on today's image, 100, 99.95 and 99.7 % at Pharo size, 100, 99.99 and 99.93 % at application size. Forcing test `a_collision_in_a_two_way_set_loses_the_weaker_lesson_and_makes_none_up` |
| F6 | `mt-interp/src/send.rs:57`, `:197` (`set_of`), `:255` (`victim`); misses `:448-483` | The method cache has 1 024 two-way sets keyed by class index and selector key, per worker, emptied at every collection. A miss walks the superclass chain and scans each method dictionary linearly (`own_method`). The hit rate falls from 98 % (Zipf access, 1 000 pairs) to 74 % at 10 000 pairs and 55 % at 100 000; under uniform access from 93 % to 20 % and 2 % (section 4). The JIT's inline caches take most sends off it when the JIT is on. | performance cliff | Today's suite fits; a Pharo-sized interpreter working set does not | Simulation with the cache's own set function (section 4) | A larger or image-sized cache, and hashed method dictionaries (L, object layout and image format). **The scan is fixed by slice WS-M1** (ADR-039, image format 2): a miss makes one probe sequence in each class it passes, 4.5 slots read a miss in the reference suite where it compared 43.0 selectors, and at most a bound times the classes for any sizes (`mt-interp`'s `tests/image.rs`: hierarchies 40 and 200 deep). **The size is fixed by slice WS-M2** (ADR-039 C.2): a set per 8 methods when the session opens, 1 024 to 16 384 (2 048 today, 16 384 at application size), taken again when a collection finds the methods doubled, `--method-cache-sets` for another; a clear is an increment at every size. A working set of 12 000 pairs at application size misses 17 % of its lookups where it missed all; 48 000 pairs still miss 83 % |
| F7 | `mt-interp/src/primitives/system.rs:40` (`global_index`), `:240` (insertion) | Every reflective global lookup (`Smalltalk at:`, `at:ifAbsent:`, `includesKey:`, `classNamed:`) scans the globals table linearly although it is sorted; `at:ifAbsent:` scans twice. An insertion is O(G) under a world stop. The walks `Smalltalk keys do: [ … Smalltalk at: … ]` are O(G²): `PackageManager.class.st:2030`, `:2168` (`buildIndex`), `:2284`; `ToolSession.class.st:2264`. Compiled code reaches globals through its bindings and is not affected. | performance cliff (quadratic, tool paths) | 3 µs a lookup today, 35 µs at Pharo size, 99 µs at application size; the walk 2 ms, 0.38 s and 3.2 s; the selector index's build 0.18 s, 3.1 s and 8.3 s; `sendersOf:` 0.15 s, 6.5 s and 35 s | Probe `absentGlobal1000` (section 7) | Binary search in `global_index` (S); the walks over `keysAndValuesDo:` (S). **Fixed by slice WS-K76**: every lookup of the interpreter's a binary search (the live compiler's are F21), each key the interned Symbol of its name, `at:ifAbsent:` one search, the walks over `Smalltalk boundClasses` (one pass). After, at application size: 1 000 absent globals 0 ms, the globals walk 25 ms, `sendersOf:` 2.9 s, the index's build 5.9 s, linear in the methods (section 7). The insertion still shifts (F20) |
| F8 | `mt-interp/src/runtime.rs:800-880` (`intern`); `mt-boot/src/live.rs:397-470` | Interning a new Symbol inserts it into the sorted symbol array, shifting every later entry one by one under the global symbol lock: O(S) per new Symbol, O(S²) for a load that brings S new selectors at run time. | performance cliff (quadratic) | 121 µs per new Symbol at 13 294 symbols, 1.4 ms at 173 294, 3.0 ms at 373 294 (each sorting first); loading 150 000 new selectors at run time into today's image would take over a minute in the shifts alone | Probe `intern2000` (section 7); since WS-S1 `mt-heap`'s `symbol_tests` (a million names, every rehash point) | A hashed symbol table, or sorted runs merged in bulk (L, image format). **Fixed by slice WS-S1** (ADR-038, image format 2): the table is hashed by the Symbols' semantic hash and an insertion moves no entry; the same loads count 0 entries moved at every point where the sorted table moved 24 900 to 745 000 a class (`lc`) and 125 000 to 7.1 million (`lp`), and 1.0 to 1.4 slots read a search at every size (ADR-038's notes) |
| F9 | `mt-jit/src/lib.rs:178` (budget), `:186` (`MAX_SITES`), `:553` (`max_entries`), `:1109-1112` (full), `:1247` (sites), `:1175` (IC resize) | The code table holds at most budget / 256 entries (262 144 at the default 64 MiB), the sites 2^22, the code 64 MiB; methods compile at first activation, and a full table flushes everything. A working set above the budget recompiles in a cycle. Each worker's inline-cache array grows to sites × 32 bytes. | performance cliff, reached today | The code budget binds first: the suite's compilations average 5.9 KB of code (131 MB for 22 136, 139 times their bytecode), so 64 MiB holds about 11 000 compiled methods and blocks; today's suite already flushes once. A Pharo-sized working set flushes continually | `MANYTALK_JIT_STATS` on the suite; the round-robin run (section 6); `MANYTALK_JIT_CODE_BUDGET=16K` (the flush's existing test) | A budget sized from the image's code, a partial flush (oldest or coldest first), or denser code (M). **Fixed by slice WS-K80** (D185; ADR-036 A.4 as amended twice): a full region decides in a world stop with the census of its code — mostly dead, the flush at once; below its limit, the repeated activations of the methods it refused and the recompilations reaching an eighth of its compilations, it doubles; otherwise it compiles nothing more until its code paid for itself (16 steps a byte since the last flush); it starts at 64 MiB and grows up to `--jit-code-limit` (1 GiB by default). After (untimed counts, `MANYTALK_JIT_STATS`; main 86b8e677 before): the suite 19 480 compilations and no flush (grown once to 128 MiB) against 22 612 and 1; the round robin 261 770 and no flush (grown to 256 MiB) against 900 164 and 8; the suite under `MANYTALK_JIT_CODE_BUDGET=16K` 56 723 compilations, 13 914 flushes and no error in 73 s against 183 million, 51 million and 47 tests over their limit in 1 121 s; a region full of dead code (150 000 doits) flushed at once, 87 390 compilations against 150 296. On Windows run by WS-K80W: the suite grows twice to 256 MiB there (x86-64's code is larger) and passes at the default, at 16K and at the 4095M ceiling |
| F10 | `manytalk/src/session.rs:165` (`STEP_BUDGET` 2·10^8), `:171` (10 s per test, parallel); `test.rs:909` | The per-test limits are fixed, but tests whose own work grows with the image — walks of every class or method, the corpus's own sources — end at the step budget or the 10 s limit once the image is large enough. | correctness (test outcomes) | Run alone, 7 tests fail at Pharo size (6 with the JIT off, 7 with it on) and 47 at application size (40 and 43), each at the step budget or the 10 s limit. The sweep's suites failed 15 tests at Pharo size and 85 at application size: upper bounds, as F19's knock-ons and three tests paused by holds are among them (section 7) | The reruns alone (section 7); sweep points c10000m14, c30000m10 | Budgets in proportion to the image, or such tests on a fixed selection (M). **Fixed by WS-K77**: the step budget, the 10 s and the grace in proportion to the image (×30.7 at application size; an explicit `--timeout` is not scaled), the tests unchanged. After, in the suite legs at application size (measured at a7ea1b0d): 1 error with the JIT off and 1 with it on (main's runner on the same image: 74 with the JIT off; 80 and 61 in section 7), `testTheSeamHasNoSecondPath`, whose nine `sendersOf:` walks outlast 307 s (slice 2's walks); 37 and 44 tests passed only within the scale and are listed `slow at size`, the slowest in 174 s |
| F11 | `mt-heap/src/alloc.rs:315`, `:646`; `lib.rs:1336-1341` | Every allocation takes the next identity hash from its worker's xorshift stream, seeded from the ID key, the worker and the salt and continued from the image. Every runtime identity hash — a `CompiledMethod`'s included — thus depends on how many objects the boot and the tests before allocated. A seed fixes the scheduler, not the hashes. They order `IdentitySet` and `IdentityDictionary` iteration and choose the predictor's and site sets, the orec stripes and F1's and F2's ways. | determinism | Any change of the corpus | Salt sweep (section 7) | None needed for programs; tests that print an identity-ordered collection should sort (S per test). **Slice WS-K83** ran the suite under 128 salts on both executors (64 with the JIT on): one test held only by a lucky order, of String keys in a `Dictionary`'s table, which the salt moves and the corpus's size does not; fixed in the test (section 7) |
| F12 | `mt-heap` heap rule (ADR-032 E: floor 2 × live words plus the initial threshold); `lib.rs:254` (`COPY_THREADS_AT_LIVE_WORDS`, 32 MiB) | Collection points move with the image's live words, and with them when weak references and ephemerons are cleared, the method cache emptied and the symbol table compacted. The copy threads start past a fixed 32 MiB of live words; the image's code lies in the frozen region (on by default), so its other objects alone count, and a large application's heap may cross it where today's never does (the path is tested on small heaps through `MANYTALK_GC_EAGER`). | determinism | Collection points: any change | `MANYTALK_GC_STRESS` and `MANYTALK_GC_EAGER` (existing), the sweep's large points | None |
| F13 | `mt-authority/src/orecs.rs:48`, `:89` (2^18 stripes) | Ownership records are striped by identity hash and unit: two unrelated locations of one stripe conflict falsely and retry. Age priority keeps it free of livelock. | cost | 1 in 2^18 per pair of hot locations | — | None |
| F14 | `tm.rs:2229-2242`; `mt-interp/src/families.rs:1562-1578` | The witness filter has 64 ways keyed by address; an exhausted witness log (2^16 entries) discards the candidate, which runs again as head. | cost | Not size-bound | Existing `read_sets_retained_reads_and_witness_logs_are_bounded` | With F1's fix if the same dedup applies (S) |
| F15 | `mt-interp/src/fetch.rs:56`, `:93` | The code-place cache has 256 direct-mapped ways keyed by address. | cost | A working set of a few hundred code objects | — | None |
| F16 | `PackageManager.class.st:2154-2175` (`buildIndex`), `:2075` (`sendersOf`), `:650` (`walkAttempts`) | The selector index is built by a walk of every global (F7's quadratic walk) and built again after any modification the manager did not make; a walk that meets a modification is repeated, and the third answers what it read, inexact, the index left unbuilt. The longer the walk, the likelier a concurrent edit: 8.3 s at application size. | correctness (inexact tool answers, likelier at size); cost | A tool session with concurrent edits at application size | Probes `implementorsFirst`, `senders` | F7's fixes; maintain the index from the change notifications (M). F7's fixes are slice WS-K76's: the build is linear, 5.9 s at application size where it took 8.3 s, a shorter window but not a closed one. The index kept from the change notifications goes to the next release |
| F17 | `SystemDictionary.class.st:109` (`classNamed:`), `:134` (`allClasses`); `PackageManager.class.st:396`; `ToolSession.class.st:4335`, `:4456`; `mt-values/src/lib.rs:169` via `mt-interp/src/lib.rs:1411` | Linear walks on tool paths: `allClasses` sorts every class by name at each call (32 ms today, 0.74 s at Pharo size, 2.4 s at application size), `classNamed:` of a name no global binds walks every class (4 ms, 52 ms, 140 ms), and `Interpreter::new` scans the class table once per worker. | cost (linear on tool paths) | Interactive tools at application size | Probes `allClasses`, `classNamedAbsent` | Cache the sorted list per code-modification epoch (S). **Fixed by slice WS-K76** (`mt_interp::class_order`, kept per epoch and class-table length): `allClasses` 1 ms and `classNamed:` of an absent name under 1 ms at application size. `Interpreter::new`'s scan stays (about a millisecond, no issue) |
| F18 | `mt-syntax/src/tonel.rs:2200` (`parse_methods`), `lib.rs:161` (`Span::line_column`) | Each method's line number is computed by counting lines from the start of its file, so parsing a class file of n methods costs O(n × file size). Today's corpus builds in 0.57 s; with one class of 5 000 methods added, 1.14 s; 10 000, 2.83 s; 20 000, 9.52 s — the added time quadruples as the class doubles —; 100 000 had not finished after 3.5 minutes, the time in `Span::line_column` (a sample). The same parse serves every code modification of such a class. | performance cliff (quadratic in a class's size); fixed | Classes of a few thousand methods (generated code) | Sweep points s5000, s10000, s20000; since WS-K78 `tonel::tests::the_lines_of_a_large_class_cost_one_pass_over_its_file` | Carry the line count forward through the file (S). **Fixed by WS-K78**: a `LineCursor` per file; s10000 and s20000 build in 0.4 to 0.6 s (base 2.9 to 3.6 s and 10.3 to 12.8 s side by side), s40000 in 0.5 to 0.7 s (40 to 44 s), s200000 in 1.2 s; lines and images unchanged |
| F19 | `manytalk/src/test.rs:853-861` (a test's end), `:879-905` (`cancel_leftovers`); the module documentation, `:71-77` | Every test of a run shares one session. A test that ends at its limit leaves its processes live; the runner asks them to cancel, runs them for one more time limit, then forgets the test and goes on. A process that does not settle by then keeps running beside the next tests: they time out while it runs, and their reports name it (`process N running`). The step budget counts every step a worker runs, the other processes' too (`mt-interp/src/executor.rs:523-526`), so a leftover also spends later tests' step budgets, and those reports name no process: the traced knock-ons are lower bounds. `cancel_leftovers` runs only while the test's own process is live, so the children of a test that settled are never cancelled. In the sweep's suites one leftover of `McpEndpointTest>>testTheSeamHasNoSecondPath` failed 11 later tests of four classes at application size, and leftovers of two tests failed three later ones at Pharo size. | correctness (test outcomes) | Not size-bound, but at size the first test to overrun starts it: at application size 30 of the 80 failures with the JIT off and 16 of the 61 with it on name another test's process | The trace of the suites' reports (section 7) | The runner ends a leftover that does not settle (without unwinding) or moves the next tests to a fresh session, and reports a later failure that names it as the first test's (M). **Fixed by WS-K77**: what outlives its cancellation ends with the session and the next tests run in a fresh one, what a settled test began is cancelled too (never what an actor's turn began), a failure at a limit beside a passing test's active turn, or one naming it, is run again in a fresh session and reported as a knock-on, and the step budget counts the test's own processes. After, at application size (measured at a7ea1b0d): no failure names another test's process (0 of 1 in either leg; main's runner on the same image: 28 of 74 with the JIT off, section 7: 30 and 16); one fresh session, after `testTheSeamHasNoSecondPath`'s `PackageManager` turn; no knock-on; `what_a_test_leaves_never_reaches_the_next` (`manytalk/tests/test_cmd.rs`) forces both cases. **Amended by slice WS-K79**: the runner kept only each actor's active turn, so a passing test that ended while its actor's init turn ran left the turn of the message it sent queued and unrecorded (a message's turn has its pid from its acceptance on), and a later test held to its limit by that turn failed as its own: test8 of that test under load, in 0.8.1's first check after its release. A queued turn is now a leftover turn and a knock-on suspect too, live until it has run, and an actor's turns are one entry in the reports and in the runner's record however many messages wait (ADR-022's amendment of the slice); `turns_queued_behind_an_init_turn_are_a_knock_on_suspect` forces it with a thousand queued messages |
| F20 | `mt-interp/src/primitives/system.rs:2111-2126` (`SUBCLASSES`), `:240` (the global); `primitives/objects.rs:1218` (the method dictionary) | Loading code at run time. A class definition copies its superclass's and its metaclass's superclass's `SUBCLASSES` arrays with one entry more and inserts its global at its sorted place (O(G), F7); a method's installation scans its class's selectors (O(M)); each under a world stop. Loading N classes under one superclass copies O(N²) words, N methods into one class compares O(N²) selectors. | performance cliff (quadratic) | 10 000 classes defined and bound at run time take 21.5 s in today's image (0.95 ms each in the first thousand, 3.3 ms in the last) and 137 s in the application-size one (10.8 to 16 ms each); a 30 000-class application loaded at run time would spend about 2.5 minutes in its class definitions alone, where the build takes 4.5 s. 20 000 methods into one class: 19.8 s, 0.88 to 1.09 ms each, the compiler's share dominating | The load runs (section 6) | `SUBCLASSES` grown by doubling, the globals and the method dictionaries hashed or filled in bulk (with F6, F7) (M). **Fixed by slice WS-K81 for the classes**: a class's `SUBCLASSES` is an Array with nil spare room, appended in place under the world stop and moved into one of twice the count when full (saved images hold exact Arrays); the global's insertion one binary search and one shift under the stop, no bulk form (ADR-021 C.3's order and each class's announcement come first). After, on a busy machine (untimed, both arms alike, section 6): 10 000 classes in today's image 23.3 s against 61.8 s, 2.2 → 2.8 ms each against 3.3 → 8.7 ms; in the application-size image 61.5 s against 256 s, 5.4 to 8.0 ms each without growth against 12.2 → 32 ms, three quarters of it Symbol interning (F8), which slice WS-S1 closed. The method dictionary's scan stayed until slice WS-M1. **Fixed by slice WS-M1 for the methods** (ADR-039, image format 2): an installation probes a hashed dictionary, 2.7 slots read a probe sequence where a load of 2 000 methods into one class compared 1 000 selectors each; 70 000 methods installed into one class and removed again read a bounded number of slots each (`mt-heap`'s `tests/method_dictionaries.rs`, `mt-interp`'s `tests/image.rs`) |
| F21 | `mt-boot/src/inspect.rs:504` (`ImageView::global_binding`), `:520` (`global_names`); `mt-boot/src/live.rs:879` (`compile_doit_into_image`), `:974` (`compile_method_into_image`), `:1173` (`doit_warnings_in_image`) | The live compiler's global lookups scan the globals table. `ImageView::global_binding` copies the table's keys and compares them in turn, for each global a compiled method or doit names (`LiveHeap::find_global_binding`); `global_names` copies every global's name, as a `String`, for each compilation, doit and warning check. Since WS-K76 the interpreter's lookups are binary searches; these are not. | cost (linear per global literal and per compilation, on code modification) | Not measured. At application size (30 659 globals) every compilation copies 30 659 names, and each global literal scans up to as many keys; a load of N methods pays N such copies, beside F20 | A method naming a global compiled into the application-size image | Binary search in `ImageView::global_binding`, the table being sorted; the names looked up on demand instead of copied (S). **Fixed by slice WS-K81**: `global_binding` a binary search for the first key of the name, and the compiler's scope (`mt_boot::ImageGlobals`, an `mt_compiler::GlobalScope`) asks the table for each name it meets instead of a copy of every name. After, at application size: a method naming `IdentityObject` compiled and installed 1.3 ms each against 3.1 ms before (4 × 250 compilations, section 6), as in today's image (1.2 ms) |
| F22 | `System/SystemDictionary.class.st:249-256` (`kernelClassesUnder:except:into:`, ADR-035 B.7's `bootstrapExcept:`); `manytalk/src/build.rs:121` (`application_classes`) (main at 86601f54) | `build --project`'s boot finds the kernel's classes by a walk of the hierarchy that stops at the application's, in the privileged boot process under the step budget (2·10^8). It tested each class it visited with `applicationClasses anySatisfy: [ :each \| each == aClass ]`, a scan of every application class: O((K + A) × A) steps for K kernel and A application classes. On the host the application's classes were gathered by a pass over the plan's classes for each application package, O(P × C). | performance cliff (quadratic); the build fails | An application of 1 000, 2 000 and 3 000 classes (4 methods each) booted in 0.55, 1.71 and 3.45 s, and one of 4 000 failed the build, "Smalltalk bootstrapExcept: exhausted the step budget" (WS-S0, a second build machine). Counted (WS-K94): 6.0, 13.6 and 34.3 million steps at 250, 500 and 1 000 classes, 30 484 and then 41 359 a class added | Since WS-K94 `manytalk/tests/project.rs`: `an_application_of_4000_classes_builds` (failed before, at the step budget) and `the_boots_steps_grow_linearly_with_the_applications_classes` (A, 2A, 4A classes: the steps a class adds under 1 000 and within a quarter of each other; 30 484 and 41 359 before) | An `IdentitySet`, or the classes marked (S). **Fixed by slice WS-K94**: the application's classes kept in an `IdentityDictionary` by the name they were defined under (`Behavior nameOf:`, which sends a class nothing; an `IdentitySet` would send each `identityHash`, which a class side may define), one lookup a visited class, the identity compared as before; the host groups the plan's classes by package in one pass; `build` reports the boot's steps. After: 305 and 318 steps a class added; 4 000, 10 000 and 30 000 classes boot in 1.5, 3.3 and 9.3 million steps, 0.04, 0.09 and 0.26 s (untimed, section 6) |
| F23 | `mt-boot/src/inspect.rs:288` (`ImageView::find_symbol`), `:601` (`method_at`); `mt-boot/src/live.rs:836` (`code_classes`) via `inspect.rs:823` (`scaled_decimal_class`) and `mt-values/src/lib.rs:169` (`with_scaled_decimal_of`); `manytalk/src/build.rs:306` (`load_application`) (main at 86601f54) | `build --project`'s load step asks `ImageView::method_at` for each method of the application (B.7's check that it is absent) and for each class (its `initialize`, its generated `initializeDeclaredBindings`). `find_symbol` copied the whole symbol table and compared each entry's bytes, O(S) a lookup; `method_at` copied the class's selectors too. Each method's assembly asked `code_classes` for the live compiler's classes, whose `ScaledDecimal` no name finds (D175): a walk of the class table, O(C) a method, as for each compilation, doit and class definition at run time. The load step was O(M × (S + C)). | performance cliff (quadratic) | The load step took 0.71, 1.94 and 3.11 s for 4 000, 8 000 and 12 000 methods (WS-S0); 0.60, 1.45 and 2.23 s for 2 000, 4 000 and 6 000 (WS-K94, main's build). With `find_symbol` alone fixed, 1.98 and 11.5 s for 20 000 and 60 000, a third of the latter in the class-table walk (a sample) | Since WS-K94 `mt-boot` `inspect::tests::a_sorted_tables_lookup_reads_logarithmically_many_keys` (the keys read for S and 2S keys); `image_round_trip`'s `builds_and_reloads_a_small_kernel` (every Symbol found) and `scaled_decimals_are_found_by_class_and_their_scale_is_bounded` (the class from the session's values, no walk) | A binary search of the sorted table (S). **Fixed by slice WS-K94**: `find_symbol` a binary search of the table in place for the first entry of the text, the search `global_binding` makes (one function for both), at most ⌈log₂(S + 1)⌉ + 1 entries read; `method_at` and `lookup` scan a class's selectors in place, the Symbol found once; `code_classes` takes `ScaledDecimal` from the session's values, found by class when the image opened. After: 0.09, 0.19 and 0.30 s for 2 000, 4 000 and 6 000 methods; 0.43, 1.40 and 7.0 s for 8 000, 20 000 and 60 000 (4 000, 10 000 and 30 000 classes), nine tenths of the last in interning each new selector, F8's sorted insertion. Since slice WS-S1 the symbol table is hashed and `find_symbol` probes it; the globals table's search is the binary one |
| F24 | `mt-boot/src/live.rs:1180` (`doit_warnings_in_image`), `:1135` (`boundary_table`); `manytalk/src/host.rs:920` (`compile_warnings`), `session.rs:2206` (`Session::doit_warnings`) (main at 86601f54) | A doit's boundary-capture warnings are checked against the image's boundary operations, the methods whose pragmas include `<boundaryBlock:kind:>`, and `boundary_table` finds them by a walk of every class and metaclass and of every method's pragmas, for each doit: `run --eval`, `Session::doit_warnings`, and the hosts' `compile_warnings`, which the MCP server's and the tools' evaluations reach. | cost (linear per doit in the classes and methods) | Not measured; at application size a walk of some 61 000 behaviors and 300 000 methods for each evaluation | — | The table kept per code-modification epoch, as `allClasses`' list is (F17), or the boundary operations recorded as their methods are installed (S). Found by the review of slice WS-K94; not fixed |
| F25 | `Kernel-Collections/HashedCollection.class.st:52` (`scanFor:`) under `Set.class.st:43` (`do:`), `Dictionary.class.st:232` (`associationsDo:`), `WeakIdentitySet.class.st:148`, `WeakIdentityKeyDictionary.class.st:251`; `Kernel-Shared/SharedDictionary.class.st:284` (at 97e37851) | The corpus's hash tables probe linearly from `hash \\ capacity`, and their enumerations supplied the entries in slot order, which is the order of those remainders. A collection that grows while it takes another's entries in that order fills from its start: once the source has been read past a multiple of the growing table's slots, a part of the table holds twice the source's load, in one run that every probe walks. `addAll:`, `withAll:` of a Set, `select:`, `collect:` into a Set, `Bag` and a program's own loop alike; a merge into a table of the same capacity is worse. | performance cliff (quadratic) | From about a thousand elements, whatever the image: 4 146 steps an element for a Set of 10 000 from a Set, 10 262 for 90 000 (from a list 349 and 341); the source's load decides, so 98 304 cost 375 and 100 000 cost 509 | `mt-interp` `tests/image.rs`' `…_in_linear_steps` tests; `HashedWalkTest` | **Fixed by slice WS-K100**: one walk, `HashedCollection class >> slotsOf:do:`, in seven lanes above 64 slots (section 6, with why seven); lookups unchanged |

## 3. Limits and headroom at Pharo size and at application size

Each limit and table, today and at the two sizes the administrator named: whether it is crossed,
and what crossing does. "Pharo size" is 10 000 classes and 150 000 methods; "application size"
30 000 classes and 300 000 methods. The sweep's points c10000m14 (10 656 classes, 149 884 methods)
and c30000m10 (30 656 classes, 309 884 methods) are those two sizes with today's corpus inside
(section 7). Fixed means a constant of the build; none of these is sized from the image.

| Limit or table | Size | Today | Pharo size | Application size | Crossing does |
|---|---|---|---|---|---|
| Class index (`header.rs:120`) | 2^24 | 1 312 indices (classes and metaclasses) | 20 000 | 60 000 | never reached: the class table's reservation comes first |
| Class table (`classes.rs:19`) | 2^20 records of 40 bytes, fixed: 40 MiB reserved, touched as used | 0.1 % | 2 % | 6 % | a clean `ClassTableError::Full` at 524 288 classes |
| Element count of an object (`header.rs:19`) | 24 bits + overflow word | — | — | — | not a limit |
| A method's literals, temporaries, jumps (`codegen.rs:113-115`) | 65 535 each | per method | per method | per method | a compile error naming the method |
| Symbols | unbounded (hashed since WS-S1: 2^k slots, at most half in use, rehashed into at least four times the live entries) | 13 293 | 173 294 | 373 294 | no limit; an insertion a few probes at every size (F8, fixed) |
| Globals | unbounded (sorted, scanned linearly) | 659 | 10 659 | 30 659 | no limit; each lookup O(G) (F7) |
| Methods of one class | unbounded (hashed method dictionary since WS-M1; linear before) | at most a few hundred | a few thousand | a few thousand | no limit; a cache miss probes, whatever the size (F6); the parse was quadratic in the file (F18, fixed by WS-K78: linear) |
| Image fields (`image.rs`) | 64 bits | 18.8 MB | 64.0 MB | 124.6 MB | not a limit |
| Frozen region (`frozen.rs:835-839`) | 32-bit word index (32 GiB); 4 × the image's code reserved | — | — | — | past 3 × the image's code loaded at run time, new code stays in the ordinary heap (a cost) |
| Method cache (`send.rs`) | 1 024 × 2, fixed, per worker; since WS-M2 a set per 8 methods, 1 024 to 16 384, or the switch's 64 to 65 536 | fits the suite (2 048 since WS-M2) | stops being effective (16 384 since WS-M2) | stops being effective (16 384 since WS-M2: 83 % hits at 12 000 pairs, 17 % at 48 000) | misses, each a probe sequence a class since WS-M1, a linear scan before (F6; section 4) |
| Predictor (`level0.rs:352`), site records (`level0_predictor.rs:75`) | 512 × 2 each, fixed, per worker; since WS-K82 a record per four methods, 1 024 to 2^18 | fits (4 096 since WS-K82) | lessons evicted (65 536 since WS-K82: 96 % of 10 000 live keep theirs) | lessons evicted (131 072 since WS-K82: 98.9 %) | advice lost (F3, F4; section 4) |
| Shared lessons (`level0_predictor.rs:80`) | 4 096 × 1, fixed; since WS-K82 a word per method, 4 096 to 2^20, two-way | fits (16 384 since WS-K82) | partly (262 144 since WS-K82: 99.7 % of 10 000) | mostly lost (524 288 since WS-K82: 99.93 %) | advice lost (F5) |
| JIT code table (`mt-jit/src/lib.rs:553`) | budget / 256 = 262 144 entries; 64 MiB of code | today's suite: 22 136 compilations, 131 MB over the run, one flush | a working set of more than about 11 000 methods and blocks flushes continually | as at Pharo size | the whole table flushed, everything recompiled (F9) |
| JIT sites (`mt-jit/src/lib.rs:186`) | 2^22, fixed | not measured | — | — | a flush |
| Read set of a family member (`tm.rs:254`) | 2^20 entries | a transaction's working set, not the image's | — | — | `ResourceExhausted` for the operation; F1 makes it a count of reads |
| Witness log (`tm.rs:260`) | 2^16 | as above | — | — | the candidate runs again as head (F14) |
| Level 0 chain (`level0.rs:338`) | 4 096 entries | as above | — | — | the chain resolves (F2) |
| Orec stripes (`orecs.rs:89`) | 2^18 | — | — | — | false conflicts, retried (F13) |
| Per-test step budget, time limit (`session.rs:165`, `:171`) | 2·10^8 steps; 10 s | the suite fits | 7 tests fail alone (15 in the suites) | 47 fail alone (85 in the suites) | the test fails (F10), and a leftover may fail later ones (F19) |
| The boot's step budget (`session.rs:167`, `Session::boot_except`) | 2·10^8 steps, the budget of every run the host bounds | 0.61 million (the kernel's `bootstrap`) | 3.3 million with 10 000 application classes | 9.3 million with 30 000 | the build fails, "exhausted the step budget": reached at 4 000 application classes before slice WS-K94 (F22); `build` reports the boot's steps since |
| Identity hash (`header.rs:597`) | 32 bits | 223 000 objects: about 6 pairs share a hash | 1.1 million: about 140 | 2.3 million: about 600 | nothing new: every table keyed by a hash compares the object too, but for the shared lessons' tag (advice, F5) and the orec stripes (a false conflict, F13) |
| Heap ceiling (`session.rs:971`) | a quarter of the memory (4 GiB where unknown, 2 GiB at least) | 19 MB image | 64 MB | 125 MB | not near: the heap rule sizes the collections from the live words (F12) |

## 4. The hashed tables against the working set

The question (the administrator's): how collisions and lost advice grow with the live methods or
sites, where each table stops being effective, and whether its size is fixed at build time. Every
table below is fixed by a constant at build time; none is sized from the image or grows.

**The model.** The set functions are multiplicative mixes of a class index and a selector's
identity hash (the method cache, the predictor) or of a method's hash, a code object's hash and a
`pc` (the site records, the shared lessons); the hashes are xorshift outputs, so a uniform model
fits. For W live keys over S sets of A ways, a key *fits* when its set holds at most A live keys:
those keys never evict one another, whatever the order of access. The share that fits is
P(Poisson(W / S) ≤ A − 1). The method cache's hit rate under access was simulated besides, with
its own set function (`MethodCache::set_of`), random selector hashes and two-way LRU replacement,
for uniform access and for Zipf(1) access (a few hot pairs, a long tail: closer to programs).

Share of W live keys that fit:

| W | method cache (1 024 × 2) | predictor (512 × 2) | site records (512 × 2) | shared lessons (4 096 × 1) |
|---|---|---|---|---|
| 500 | 91 % | 74 % | 74 % | 89 % |
| 1 000 | 74 % | 42 % | 42 % | 78 % |
| 2 000 | 42 % | 10 % | 10 % | 61 % |
| 4 000 | 10 % | 0.4 % | 0.4 % | 38 % |
| 10 000 | 0.1 % | 0 | 0 | 9 % |
| 30 000 and more | 0 | 0 | 0 | 0.1 % |

The method cache's hit rate (after a warm-up):

| W (class, selector) pairs | uniform access | Zipf(1) access |
|---|---|---|
| 500 | 97.6 % | 99.4 % |
| 1 000 | 93.1 % | 98.0 % |
| 2 000 | 74.8 % | 93.2 % |
| 4 000 | 47.6 % | 85.2 % |
| 10 000 | 20.4 % | 74.2 % |
| 30 000 | 6.8 % | 64.0 % |
| 100 000 | 2.1 % | 55.3 % |

**Where each stops being effective.**

- *The method cache* (F6) serves an interpreter working set of up to about 2 000 pairs; a
  Pharo-sized program's working set is ten thousand pairs and more, where a quarter (Zipf) to four
  fifths (uniform) of the interpreter's sends miss; a miss scanned method dictionaries linearly
  along the superclass chain until slice WS-M1 and probes them since. With the JIT on, a send site's inline cache answers before the method
  cache, so the cliff is the reference executor's and the interpreter's under `--jit off`, and the
  JIT's IC misses. Every collection empties the cache, so a GC-heavy run pays the misses again.
- *The predictor* (F3) keeps its lessons for up to a few hundred live candidate methods per worker;
  past about 2 000 almost every lesson is evicted by another and survives only in the shared table.
  The program's answer is unchanged; speculation is steered by what the shared table still holds.
- *The site records* (F4) behave as the predictor's method records.
- *The shared lessons* (F5) are the fallback: effective up to about 2 000 live keys, a third of
  4 000, under a tenth of 10 000.
- *The JIT's code table* (F9) is not hashed into fixed sets — its `HashIndex` grows — but it is
  bounded by the code budget; F9 (section 2) gives the bytes per compiled method.
- *The transactional filters* (F1, F2, F14) are bounded by a transaction's own working set, not the
  image's: 64 ways serve up to a few dozen locations re-read or re-written, and F1's mixing makes
  units 64 apart of one object collide whatever the size.
- *The orec stripes* (F13), 2^18 by identity hash: a false conflict between two hot locations is
  1 in 262 144 per pair; not a cliff at any image size.

A table that cannot serve an application-sized working set counts as a performance cliff: F3 and
F6 do, F4 and F5 with them.

**Since slice WS-K82** the predictor's records and site records and the shared lessons are sized
from the image's methods at the session's start (F3 to F5's rows; ADR-029's notes of the slice):
a record per four methods and a shared word per method, rounded up to a power of two, the shared
words in two-way sets. The shares that fit, by the Poisson model above and, second, by the
tables' own set functions over random keys
(`the_image_sized_tables_keep_what_the_size_audit_counts`):

| W | today: records (2 048 × 2) | today: shared (8 192 × 2) | Pharo: records (32 768 × 2) | Pharo: shared (131 072 × 2) | application: records (65 536 × 2) | application: shared (262 144 × 2) |
|---|---|---|---|---|---|---|
| 1 000 | 91.3 / 91.2 % | 99.3 / 99.4 % | 99.95 / 100 % | 100 / 100 % | 99.99 / 100 % | 100 / 100 % |
| 4 000 | 41.9 / 42.6 % | 91.3 / 92.4 % | 99.3 / 99.2 % | 99.95 / 100 % | 99.8 / 99.9 % | 99.99 / 100 % |
| 10 000 | 4.5 / 4.7 % | 65.5 / 64.4 % | 96.2 / 96.2 % | 99.7 / 99.7 % | 98.9 / 98.9 % | 99.93 / 100 % |

Today's image has 9 884 methods, so 10 000 live candidate methods on a worker cannot occur there;
the sizes follow the image, and so the shares hold where the working set grows with it.

## 5. Walks by class, method, symbol or global count

The administrator's fourth question: code that walks or sizes by class or method count, and where
that is quadratic, or linear on a hot path. Times are from the probes and commands at today's size
and at the application-size point (section 7); they are wall-clock and untimed in the project's
sense, recorded for scale, never compared against a threshold.

| Walk | Where | Order | Today | Application size | Verdict |
|---|---|---|---|---|---|
| Image open | `manytalk run --eval 0` | linear in the image | 0.05 s | 0.19 s (0.11 s at Pharo size) | no issue |
| Build | `manytalk build` | linear (one class's file was quadratic, F18, fixed by WS-K78) | 0.57 s | 4.5 s (1.9 s at Pharo size) | no issue; F18 fixed |
| Verify | `manytalk verify` | linear | 1.0 s | 2.1 s (1.1 s at Pharo size) | no issue |
| The fixpoint | `manytalk verify --fixpoint` (the whole corpus recompiled in the image, reference executor) | linear in the methods | 85 s of CPU | 233 s, 0 differences (142 s at Pharo size) | no issue beyond its length |
| Lint | `manytalk lint` | linear | 0.6 s | 2.9 s (1.4 s at Pharo size) | no issue |
| `Interpreter::new`'s class-table scan (`with_scaled_decimal_of`, `mt-values/src/lib.rs:169`) | once per worker at session start | linear | microseconds | about a millisecond | no issue |
| Reflective global lookup (`Smalltalk at:`, `includesKey:`) | `system.rs:40` | linear per lookup | 3 µs | 99 µs | F7; a binary search since WS-K76, under 1 µs |
| `Smalltalk keys do: [ … Smalltalk at: … ]` | the selector index's build, `classesInPackage:` (package removal, `classNamesInPackage:`), the browser's Find class (`ToolSession.class.st:2264`), `PackageManager.class.st:2284` | quadratic | 2 ms | 3.2 s (0.38 s at Pharo size) | F7; `Smalltalk boundClasses` since WS-K76, one pass |
| `implementorsOf:`, first query (the index's build) | `PackageManager.class.st:2154` | quadratic (the walk above) | 0.18 s | 8.3 s (3.1 s at Pharo size) | F7, F16; linear since WS-K76, 5.9 s |
| `sendersOf:` | `PackageManager.class.st:2075` | quadratic, and every method's literals | 0.15 s | 35 s (6.5 s at Pharo size) | F7, F16; linear since WS-K76, 2.9 s |
| `Smalltalk allClasses` (sorted by name at each call) | `SystemDictionary.class.st:134`; code export of a package (`ToolSession.class.st:4335`, `:4456`), package changes (`PackageManager.class.st:396`) | n log n, Smalltalk comparisons | 32 ms | 2.4 s (0.74 s at Pharo size) | F17; kept per epoch since WS-K76, 1 ms |
| `classNamed:` of a name no global binds | `SystemDictionary.class.st:109` | linear | 4 ms | 140 ms | F17; a binary search since WS-K76, under 1 ms |
| Interning new Symbols | `runtime.rs:800`, `live.rs:397` | linear per Symbol, quadratic per load | 121 µs a Symbol | 3.0 ms a Symbol (1.4 ms at Pharo size) | F8 |
| The dependency registry (`CodeRegistry`) | `CodeRegistry.class.st` | by aspects and dependents, indexed | — | — | no issue: sized by the registrations, not the image |
| MCP listings and the browser's class list | the walks above | as above | | | F7, F17 |
| Loading classes or methods at run time | `system.rs:2111-2126`, `:240`; `objects.rs:1218` | quadratic per load (the subclasses copied, the globals inserted, the selectors scanned) | 0.95 ms a class, 3.3 ms after 9 000 more | 10.8 to 16 ms a class (10 000 classes 137 s) | F20; the classes without growth since WS-K81 but for F8's interning, the methods since WS-M1 |
| An application's build (`build --project`): the boot's walk for the kernel's classes and the load step's lookups | `SystemDictionary.class.st:249` (`kernelClassesUnder:except:into:`); `build.rs:306` (`load_application`) with `ImageView::find_symbol`, `method_at` and `code_classes` | quadratic: (K + A) × A steps in the boot, M × (S + C) in the load step | — (the kernel has no application) | the build fails from 4 000 classes; 3 000 classes boot in 3.5 s and load 6 000 methods in 2.2 s | F22, F23; linear since WS-K94 but for F8's interning: `c30000m10` builds in 10.4 s (section 6) |
| A doit's boundary warnings | `live.rs:1180` (`doit_warnings_in_image`), `:1135` (`boundary_table`): every `run --eval`, MCP and tool evaluation | linear per doit in the classes and methods | not measured | not measured | F24 |

Nothing on an execution hot path walks by class or method count: compiled code reaches globals
through its bindings, sends through the method cache and the inline caches; the walks are the tools'
and the loader's. At application size they are the difference between an interactive tool and one
that takes seconds (Find class, `allClasses`) or tens of seconds (`sendersOf:`).

## 6. Forcing tests and forcing runs

Every finding above "no issue" but two has a forcing test, an existing test that already forces
it, or a forcing run; the tests force the condition whatever the corpus's size. F13 (a false
conflict between two stripes, retried) and F15 (a cache of code places) have none: their effect is
a cost the reading bounds.

**Written by this slice.** `tools/tests/test_size_sweep.py`, the sweep tool's tests (they pass),
is committed here. F1's three `tm.rs` tests were written here and are carried by WS-K71, which
fixes F1, without `#[ignore]`; on 3e72d70b they behaved so:

| Test | Finding | Before WS-K71 |
|---|---|---|
| `mt-authority` `tm::tests::re_reading_locations_of_different_ways_takes_one_entry_each` | F1's control | passes: cells 0 and 1, 10 000 rounds, two entries in a member and in an outer attempt |
| `tm::tests::a_family_member_re_reading_two_locations_of_one_way_is_never_exhausted` | F1 | fails: for cells 0 and 64 of one storage and for two one-cell storages whose hashes collide, the member's read 1 048 577 (2^20 + 1) answers `Conflict::Exhausted` after 1 048 576 entries for two locations |
| `tm::tests::an_outer_attempt_re_reading_two_locations_of_one_way_keeps_two_entries` | F1 | fails: 100 000 re-reads leave 100 001 entries (the third cell's included), 3 MiB of set (24 bytes an entry, capacity 131 072); an extension of `rv` forced by another transaction's commit and the writing commit each validate all 100 001 |

F2's forcing test is WS-K71's own, on ws-k71
(`attempt::tests::re_writing_two_units_of_one_way_keeps_two_entries`).

**Existing tests that force a finding.** WS-K69's
`a_method_whose_predictor_set_other_methods_lessons_fill_is_still_a_candidate`
(`mt-interp/tests/level0.rs:819`; F3: fills a predictor set whatever the class count, through a
hook); `a_sites_record_is_kept_apart_from_the_methods_other_sites` (F4: a site of a set whose two
ways last is not placed); `a_race_on_the_shared_table_only_loses_or_delays_a_lesson` (F5: collisions
lose, never invent); `read_sets_retained_reads_and_witness_logs_are_bounded` (F14);
`MANYTALK_JIT_CODE_BUDGET=16K`, under which the suite flushes the code table many times (F9);
`MANYTALK_GC_STRESS` and `MANYTALK_GC_EAGER` (F12).

**Smalltalk reproductions of F1** (the integrator's question 3: can an ordinary program hit it?).
On today's image, with `manytalk run --eval`:

- *Deterministic, no hash luck.* `ref := SharedStorage size: 65 initial: 0`, then a member,
  `Transaction atomic: [ #(1) parallelCollect: [ :x | 1 to: 600000 do: [ :k | s := s + (ref at: i) + (ref at: j) ] ] ]`:
  for `i = 1, j = 65` the operation fails, a `CollectionFailure` whose operation failure is
  `#applicationExhaustion`; for `i = 1, j = 2` it answers.
- *By hash luck.* Among 70 one-cell `SharedStorage` objects, the pairs whose ways collide are found
  by reading the attempt's read count (`RuntimeDiagnostics attempts`, readable inside the attempt):
  34 of 2 415 pairs on today's image, 31 on an image built with `--salt 12345`, and different pairs.
  The first colliding pair's member is exhausted on both images (2 and 64 on one, 2 and 34 on the
  other); a non-colliding pair's answers. The pairs move with the
  salt and even with the doit's text (its compilation allocates first); `--seed` does not move them.
- *An outer attempt.* Cells 1 and 2 re-read 100 000 times keep 2 read-set entries; cells 1 and 65,
  199 924, observed from another process.
- *A scan, the common pattern.* One attempt scanning a `SharedStorage` of N cells P times keeps 64
  entries for N = 64, P = 1 000; 2 063 for N = 65; 72 028 for N = 100; 100 000 for N = 1 000,
  P = 100. A member scanning 1 000 cells 1 049 times, or 100 cells about 14 600 times, is exhausted.

**Forcing runs.** The salt sweep (section 7) moves every Symbol's hash, and so every selector's
predictor set and every identity hash the boot hands out, without changing the corpus: the
corpus-independent run for F3 to F5 and F11.

It found WS-K69's failure again without its class count: on 3e72d70b (before WS-K69), today's corpus
built with `--salt 348` deadlocks six Conformance-LevelZero tests under `--level0=broad` on the
reference executor and four on the parallel one, the tests and the waits of WS-K69's report
(`#level0Validated`, `#level0Published`); 1 salt in 576 does. That image is the forcing run for
WS-K69's fix independent of the class count. The probes (section 7) measure F7, F8, F16 and F17 at
each size; the large and selector-heavy points measure F10 and F18.

**The JIT's round robin (F9).** On the application-size image under `--parallel`, one process sends
each of the padding methods once per pass (`perform:` over the objects and selectors, the work in a
future so that `run`'s step budget does not end it; beside the sweep's last suite run).

Over 20 000 distinct methods the first pass compiles them (41 ms), and the next two run compiled
(13 ms each), 2.6 times faster than with the JIT off (31 to 38 ms); 20 083 compilations, 13.4 MB
of code, no flush. Over 300 000 methods —
more than the code table's 262 144 entries and, at 657 bytes each, than its 64 MiB — every pass
recompiles every method: 900 164 compilations in three passes, eight flushes, 591 MB of code
generated, and each pass takes 556 ms against 471 ms with the JIT off. Methods of today's
corpus average 5.9 KB of code, so a working set of real methods crosses the budget at about
11 000.

**Loading at run time (F20).** One process defines, seals and binds N empty classes under
`IdentityObject` (`Behavior primDefine:`, `privateSealDefined`, `primBind`, as
`ClassDefinitionTest` does), or compiles and installs N methods into one new class (`Compiler
compile:in:classified:`, `addSelector:withMethod:`), the work in a future; each thousand's time
read with `SystemClock monotonicMillis`, one run at a time on a quiet machine.

| Load | Into | Total | Per item, first thousand → last |
|---|---|---|---|
| 1 000 classes | today's image | 0.95 s | 0.85 → 1.02 ms (per 250) |
| 10 000 classes | today's image | 21.5 s | 0.95 → 3.3 ms |
| 10 000 classes | the application-size image (30 656 classes) | 137 s | 10.8 → 16.1 ms |
| 20 000 methods, one class | today's image | 19.8 s | 0.88 → 1.09 ms (per 2 000) |

A class's cost grows with the classes already under its superclass and with the globals (each
definition copies the one and inserts into the other): about 0.26 ms more per thousand classes, so
loading N classes is quadratic, 2.5 minutes for 30 000 and over 20 for 100 000. A method's
installation grows with its class's selectors, but up to 20 000 the compiler's constant share
dominates.

**After slice WS-K81.** The same load of 10 000 classes, the arms built from main before the slice
and from the slice (profiling profile), one run of each at a time on a machine that other work kept
busy (50 to 96 % user CPU at the runs' starts and ends): untimed wall times, which compare the two
arms under alike conditions and not with the table above.

| Load | Into | Before | After |
|---|---|---|---|
| 10 000 classes | today's image | 61.8 s, 3.3 → 8.7 ms | 23.3 s, 2.2 → 2.8 ms |
| 10 000 classes | the application-size image | 256 s, 12.2 → 32 ms | 61.5 s, 5.4 to 8.0 ms, no growth |
| 1 000 methods naming a global (F21) | today's image | 1.2 ms each | 1.2 ms each |
| 1 000 methods naming a global (F21) | the application-size image | 3.1 ms each | 1.3 ms each |

In the application-size image a class's definition now costs the same in the last thousand as in
the first. A sample of the run puts three quarters of its time (75 % of the main thread's samples)
in interning Symbols — the class's name and its metaclass's, its category, its package —, whose
sorted insertion shifts some 370 000 Symbols (F8); in today's image 17 %. The remaining slight
growth in today's image is that shift and the globals table's one shift a class.

**An application's build at size (F22, F23; slice WS-K94).** `build --project` of generated
applications, untimed, on a second build machine with other work beside, the release builds
of main at 86601f54 and of the slice: WS-S0's shape (`size_sweep.py padding` as the project's one
package, `c<N>m<K>`) and the slice's test shape (N classes under `IdentityObject` in several
packages, an instance and a class-side method each). The boot's steps are the build's own count
(since the slice), which a machine's speed does not move.

| Application | Methods | Boot, main | Boot, the slice (steps) | Load step, main | Load step, the slice | Build, main | Build, the slice |
|---|---|---|---|---|---|---|---|
| 1 000 classes, test shape | 2 000 | 0.67 s | 0.013 s (0.56 M) | 0.60 s | 0.09 s | — | — |
| 2 000 classes, test shape | 4 000 | 1.87 s | 0.021 s (0.86 M) | 1.45 s | 0.19 s | — | — |
| 3 000 classes, test shape | 6 000 | 3.50 s | 0.028 s (1.16 M) | 2.23 s | 0.30 s | — | — |
| `c3000m4` | 12 000 | 3.61 s | — | 3.33 s | — | 7.5 s | — |
| `c4000m4` (WS-S0's failure) | 16 000 | fails: "exhausted the step budget" | 0.036 s (1.44 M) | — | 0.39 s | fails | 1.1 s |
| 4 000 classes, test shape | 8 000 | fails | 0.037 s (1.47 M) | — | 0.42 s | fails | 1.1 s |
| 10 000 classes, test shape | 20 000 | — | 0.089 s (3.30 M) | — | 1.40 s | — | 2.4 s |
| `c10000m14` (Pharo size) | 140 000 | — | 0.083 s (3.25 M) | — | 3.52 s | — | 4.8 s |
| 30 000 classes, test shape | 60 000 | — | 0.26 s (9.35 M) | — | 7.0 s | — | 9.1 s |
| `c30000m10` (application size) | 300 000 | — | 0.24 s (9.30 M) | — | 7.6 s | — | 10.4 s |

The boot now spends about 305 steps an application class whatever the size (main: 30 484 a class
from 250 to 500 classes, 41 359 from 500 to 1 000). What still grows in the load step is the
interning of each method's new selector, F8's sorted insertion (nine tenths of the load step of
30 000 classes of the test shape in a sample, whose selectors land amid the table; WS-S0's padding
selectors land near its end and shift few): ADR-038's S1. Before the slice's third fix the
class-table walk of `code_classes` took a third of that load step (11.5 s, F23's row).

**A hashed collection filled from another (F25; slice WS-K100).** Interpreter steps an element,
counted (`Interpreter::step`), the growing included. "Slot order" is the tree at 97e37851. A Set
takes a Set by a program's own loop; `addAll:` is the same walk, and the identity variants count the
same. One of these rows was timed (slice WS-M3's hold; one worker, the JIT off): a Set of 90 000
filled from a Set takes 0.41 s, where slot order took 9.8 s.

| Elements (the source's load) | From a list | From a Set, slot order | From a Set, seven lanes | Dictionary, slot order → lanes | Bag, slot order → lanes |
|---|---|---|---|---|---|
| 1 000 (49 %) | 367 | 513 | 386 | 557 → 420 | 1 139 → 756 |
| 10 000 (61 %) | 349 | 4 146 | 357 | 4 452 → 391 | 12 872 → 753 |
| 90 000 (69 %) | 341 | 10 262 | 338 | 11 004 → 372 | over 11 000 → 735 |
| 98 304 (75 %) | 344 | 375 | 334 | 412 → 368 | 770 → 751 |
| 100 000 (38 %) | 449 | 509 | 482 | 550 → 521 | 1 001 → 928 |

`select:` from a Set costs, for all its elements, half and one of them, 368, 216 and 57 steps an
element at 10 000 (slot order: 4 158, 271, 57) and 349, 205 and 52 at 90 000 (10 273, 892, 52). A
Set taken into another of the same capacity, 38 % full:

| Taken into | Slot order | Two lanes | Three | Five | Seven | Thirteen |
|---|---|---|---|---|---|---|
| 6 000 into 3 200 | 9 157 | 326 | 355 | 335 | 334 | 343 |
| 24 000 into 12 400 | 34 770 | 372 | 361 | 339 | 337 | 340 |
| 90 000 into 49 300 | over 10 000 | 2 942 | 355 | 342 | 341 | 347 |
| 98 304 into 49 300 | over 10 000 | 321 | 351 | 331 | 328 | 334 |

The weak collections, whose tables are their own, cost 545 to 829 steps an element (WeakIdentitySet)
and 627 to 918 (WeakIdentityKeyDictionary) at 1 000 to 100 000 elements. A Dictionary filled from a
SharedDictionary of 1 024 buckets costs 413, 422, 453 and 462 at 768, 1 536, 3 072 and 5 120
entries, where slot order cost 397, 3 735, 6 834 and 8 022. Buckets hold chains and can be more
crowded than the 3/4 the bound below assumes: at ten and twenty entries a bucket the cost is 912 and
1 319 (from a list 370), and `new:` with the number of entries avoids it.

*Why the walk and not the probe.* A probe start that depends on the capacity (`hash // capacity +
hash \\ capacity`) cures the growing table but not the merge at equal capacity (8 104 and 33 203
steps, the first two rows), and costs every lookup 4 to 7 steps of 110 to 150, at 12 elements 23 to
25. The walk leaves `at:`, `includes:`, `add:` and `at:put:` as they were, step for step, at every
size.

*Why seven.* Let a source of C slots at load d be read into a table of T slots, both powers of two.
A slot s has its home at s modulo T, so while T is at most C one lane of k passes over the table C /
T times, in sweeps T / k entries long. Seven is odd and 2^b modulo 7 is 1, 2 or 4, never 0:
successive sweeps of a lane fall on different remainders, and after the seven lanes every slot has
had its share. At any moment only the sweep under way is uneven, so that a part of the table holds
at most d / k more than the table's average, and T above C only spreads the entries further. An
average is at most 3/4, where a table grows, and so is d: the fullest part is at most 3/4 × (1 +
1/k) full — 1.5 with one lane and 1.13 with two, more entries than slots; 1.0 with three, where
probes have no bound; 0.90 with five; 0.86 with seven, about 25 probes at the worst spot; 0.82 with
eleven. The count over every pair of a source of 2^7 to 2^17 slots and a table of 2^6 up to as many,
in windows of 64 slots, agrees: 1.50, 1.13, 1.01, 0.92, 0.88 for one, two, three, five and seven
lanes. An even number shares a factor with every capacity, and many lanes gather entries at the
small scale again (127 lanes: 19 to 25 probes an entry in the simulation, seven 4 to 8, as a random
order has). The bound counts what the table already holds as part of its average, so a merge is
covered; capacities that `new:` makes other than powers of two repeat over their common divisor with
C, and stayed within the same probes in the simulation.

*The price where nothing is filled*: 21 steps a walk up to 64 slots and 132 above, none a slot —
`do:` over 1 000 slots 25 400 → 25 532 steps sparse and 29 528 → 29 660 full, over 100 000 slots
2 537 528 → 2 537 660 and 2 950 028 → 2 950 160, and the same differences for `keysAndValuesDo:`,
`detect:ifNone:` and `Dictionary includes:`; `size`, `isEmpty` and `includes:` are unchanged.

*A block that removes from the collection it is walked on.* The lanes pass each run several times,
so a removal of other entries disturbs the whole table under the walk, not only the run it stands
in. A Set of 24 000 in 32 768 slots, elements that stay but are never supplied / supplied twice:

| Removed by the block | Slot order | Seven lanes |
|---|---|---|
| every other element, once, half way (12 000 stay) | 2 / 1 | 801 / 787 |
| each element's double (14 586; 14 666 stay) | 0 / 1 | 640 / 706 |
| one in sixteen, once, half way (22 500 stay) | 2 / 1 | 434 / 504 |
| the element supplied, when even (14 146; 13 775 stay) | 4 300 / 0 | 3 582 / 243 |

No enumeration was defined under such a block, and the structured operations take a snapshot
(§11.2); HashedCollection's comment says what to do instead.

*Open, for a timed run*: seven slots are 56 bytes, less than a cache line, so each lane reads nearly
every line of the table, and a table far larger than the caches is streamed from memory seven times
instead of once, in constant strides. The elements and associations a walk then reads lie scattered
either way. Does `do:` over a Set of SmallIntegers with 16 million slots or more, which reads
nothing but the table, lose time to it, and how much?

## 7. The size sweep

`tools/size_sweep.py` builds an image per point from the corpus plus a generated package,
`Sweep-Padding`, that requires only `Kernel-Objects`: the load order puts it after the `Kernel-*`
packages and before `System`, so every later class's index and every metaclass's index move with
the padding — the mechanism of WS-K69's failure. The padding also moves every identity hash the
boot hands out after it (F11).

A point `c<N>` adds N empty classes, `c<N>m<K>` N classes of K methods each (every method a
selector of its own), `s<S>` one class of S methods. `--salts` builds the same point under other
hash salts. Each point records the build's time, the image's size, the time to open it, the legs'
outcomes and, with `--probes`, the walks of section 5; every test's outcome is compared with the
baseline point.

The legs: the Conformance-LevelZero
selection under `--level0` and `--level0=broad` on both executors, and the whole suite under
`--parallel` with the JIT off and on. All runs on one 16-core Apple Silicon machine,
outside any measuring hold. Until 15:22 four foreign processes kept four cores busy: the suites'
times of the fine steps and of the first large points ran beside them and are for scale only.

**The fine steps** (3e72d70b, before WS-K69): the image without the padding package and with it
at 0 to 32 empty classes (656 to 688 classes), each on the six legs.

No outcome moved: the Conformance-LevelZero selection 50 passed and 34 skipped under `--level0` and
84 passed under `--level0=broad`, on both executors, and the suite 2 238 passed and 132 skipped with
the JIT off and on, at every point. Four points showed one timeout each in `ToolSessionTest` under
`--jit off`: they were the points running when a measuring hold paused the sweep for 35 minutes (the
per-test limit is wall-clock); run again, they passed. Build 0.56 to 0.63 s, image 18.8 MB, open
0.04 s throughout.

WS-K69's count, 654 classes, lies below today's corpus and cannot be reached by adding classes.
The build and open times of the fine steps ran beside other load (outcomes are unaffected); the
retake of `c0` below matches them.

**The salt sweep** (`c0`, 576 salts: the default and 1 to 575). On 3e72d70b, the four Level 0 legs
for the first 64 salts and the two broad legs for the rest: one salt, 348, deadlocks six tests on
the reference executor and four on the parallel one under `--level0=broad`, WS-K69's failure
(section 6); every other salt passes. On main at a2b53ed7, with WS-K69: all 576 salts pass both
broad legs, 348 included, and so does WS-L1c's bisect image of the failure (84 of 84 on both
executors; 7 and 2 errors before WS-K69).

**The large and selector-heavy points** (main at a2b53ed7, with WS-K69). Each point on the six
legs, two points side by side: two `--parallel` suites shared the 16 cores, and until 15:22 the
foreign load as well, under a wall-clock limit per test. The build, open and probe figures were
taken again one after another on a quiet machine. `c10000m14` is Pharo size and
`c30000m10` application size (section 3); `c1000m100` holds 100 000 selectors in 1 000 classes,
`s<S>` one class of S methods.

| Point | Classes | Methods | Symbols | Globals | Image | Build | Open | Level 0 legs | Suite, JIT off | Suite, JIT on |
|---|---|---|---|---|---|---|---|---|---|---|
| today (`c0`) | 656 | 9 884 | 13 294 | 659 | 18.8 MB | 0.57 s | 0.05 s | all pass | all pass, 82 s | all pass, 45 s |
| `c1000m4` | 1 656 | 13 884 | 19 294 | 1 659 | 20.8 MB | 0.68 s | 0.05 s | all pass | all pass, 97 s | all pass, 55 s |
| `c10000m14` | 10 656 | 149 884 | 173 294 | 10 659 | 64.0 MB | 1.89 s | 0.11 s | all pass | 12 errors, 678 s | 12 errors, 272 s |
| `c30000m10` | 30 656 | 309 884 | 373 294 | 30 659 | 124.6 MB | 4.52 s | 0.19 s | all pass | 80 errors, 1 507 s | 61 errors, 1 440 s (paused 8 minutes by a hold) |
| `c1000m100` | 1 656 | 109 884 | 115 294 | 1 659 | 45.8 MB | 1.19 s | 0.08 s | all pass | 3 errors, 152 s | 2 errors, 90 s |
| `s5000` | 657 | 14 884 | 18 296 | 660 | 20.2 MB | 1.14 s | 0.05 s | all pass | all pass, 94 s | all pass, 45 s |
| `s10000` | 657 | 19 884 | 23 296 | 660 | 21.6 MB | 2.83 s | 0.06 s | all pass | all pass, 85 s | all pass, 48 s |
| `s20000` | 657 | 29 884 | 33 296 | 660 | 24.5 MB | 9.52 s | 0.06 s | all pass | 1 error, 101 s | 1 error, 61 s |

"All pass" is today's outcome: Conformance-LevelZero 50 passed and 34 skipped under `--level0`,
84 passed under `--level0=broad`; the suite 2 238 passed and 132 skipped. The Level 0 legs pass at
every size on both executors.

**The suites' errors are upper bounds.** Each ended at the step budget or at the 10 s limit, and
most at the limit: 8 and 7 of 12 at Pharo size (JIT off, on), 62 of 80 and 47 of 61 at application
size, 1 of 3 and 1 of 2 with 100 000 selectors, the one with a class of 20 000 methods. Three
sources inflate them:

- *Knock-ons (F19).* A failure whose report names a process of an earlier failing test as running.
  At Pharo size, 3 of 12 in each leg: the leftovers of
  `McpEndpointTest>>testTheSeamHasNoSecondPath` and of
  `ToolSessionTest>>testAnswersTheSendersOfASelectorThroughItsBlocks` failed
  `testTheSupervisorsWithdrawal…`, `testTheTabsOfThePage…` and `testChangesAHeaderInPlace…`. At
  application size 30 of 80 with the JIT off and 16 of 61 with it on; one leftover of
  `testTheSeamHasNoSecondPath` alone failed 11 later tests of `McpEndpointTest`, `McpHttpTest`,
  `McpJournalTest` and `SourcesWriterTest`. A knock-on that names no process is not counted, so
  these are lower bounds of F19.
- *Holds.* `McpEndpointTest>>testAPackageStChangedOnDiskIsTakenInOnTheUsersYes` (Pharo size, JIT
  off, 289 s) and `CorpusParseTest>>testParsesClassGroup2` (application size, JIT off, 287 s) ran
  across the pause of 15:21, `ToolSessionTest>>testAClassSideOverrideOfTheTableIsChecked…`
  (application size, JIT on, 480 s) across that of 15:55.
- *Shared cores.* Two `--parallel` suites ran side by side, under outside load until 15:22.

**Each failing test alone.** After the holds, every test that failed in either suite leg ran
again alone (`manytalk test --parallel --filter`, a session of its own), with the JIT off and on,
on images of the two points rebuilt from main's corpus, one run at a time:

| Point | Failed in the suites (off, on, either) | Fail alone (off, on, either) | Traced knock-ons that pass alone (off, on) |
|---|---|---|---|
| Pharo size (`c10000m14`) | 12, 12, 15 | 6, 7, 7 | 3 of 3, 3 of 3 |
| Application size (`c30000m10`) | 80, 61, 85 | 40, 43, 47 | 26 of 30, 15 of 16 |

The tests that fail alone are F10's count. At Pharo size: `CorpusParseTest` 2,
`McpEndpointTest>>testTheSeamHasNoSecondPath`, `ToolSessionTest` 4 (senders, Find class, the
special selectors, the retired index). At application size: `ToolSessionTest` 18,
`CorpusParseTest` 9, `McpEndpointTest` 9, `PackageManagerTest` 5, `RecompilerTest` 3,
`ClassDefinitionTest` 3. Of the 47, 14 ended at the step budget only and 33 at the time limit in at
least one leg (2 and 5 of the 7 at Pharo size). The other 8 and 38 passed alone in both legs:
knock-ons (F19, among them nearly every traced one), shared cores and holds.

Outcomes near the limits are not stable. At application size 1 and 5 tests that passed in a suite
leg failed alone in it, and seven tests pass alone with the JIT off (in 4 to 9 s) but exhaust the
step budget with it on (in 1 to 4 s), three the other way round.

**Order dependence.** The reading looked for outcomes that depend on an order: the iteration of
`IdentitySet`, `IdentityDictionary` and `Set` or `Dictionary` of identity-hashed keys (F11), the
tables' and the loader's orders (section 8). The tests were not searched one by one for an
assertion that holds by a lucky order. What ran under moved identity hashes: the whole suite at the
33 fine steps and the 8 large points (the padding moves every later identity hash), where no
outcome moved but for timeouts; the salt sweep's 576 salts ran only the Level 0 legs, so the suite
had never run under varied salts. Proposed as a sweep of its own (section 9), slice WS-K83 ran it:
one test passed by a lucky order
([the suite under varied salts](#the-suite-under-varied-salts-slice-ws-k83)).

The probes, in milliseconds (the retake):

| Point | `Smalltalk allClasses` | `implementorsOf:`, first | `sendersOf:` | 1 000 absent globals | `classNamed:`, absent | the globals walk | 2 000 new Symbols |
|---|---|---|---|---|---|---|---|
| today | 32 | 184 | 145 | 3 | 4 | 2 | 242 |
| `c1000m4` | 94 | 271 | 221 | 6 | 9 | 10 | 327 |
| `c10000m14` | 735 | 3 144 | 6 493 | 35 | 52 | 375 | 2 768 |
| `c30000m10` | 2 430 | 8 316 | 35 375 | 99 | 140 | 3 184 | 5 946 |
| `c1000m100` | 92 | 2 436 | 1 525 | 6 | 9 | 11 | 1 852 |

The globals walk grows as the square of the globals (from 10 659 to 30 659, 2.9 times as many,
it takes 8.5 times as long), a global lookup and a Symbol's insertion linearly, `sendersOf:`
faster than linearly in the methods (35 s for 310 000). A second `implementorsOf:` answers from
the index in 3 to 5 ms at every size.

**After slice WS-K76** (F7, F17). These are untimed readings, release builds, on 2026-12-09 while
other slices were building (15 to 85 % of the CPU busy). Before is main at `ca5df01c`; each
figure is in ms, before → after:

| Point | `Smalltalk allClasses` | `implementorsOf:`, first | `sendersOf:` | 1 000 absent globals | `classNamed:`, absent | the globals walk |
|---|---|---|---|---|---|---|
| today | 32 → 0 | 187 → 186 | 147 → 128 | 3 → 1 | 4 → 0 | 2 → 0 |
| `c10000m14` | 1 209 → 0 | 4 231 → 2 927 | 7 830 → 1 188 | 43 → 1 | 64 → 0 | 447 → 7 |
| `c30000m10` | 2 362 → 1 | 8 382 → 5 857 | 37 419 → 2 908 | 111 → 0 | 149 → 0 | 3 387 → 25 |

A second reading at `c30000m10` agreed within 10 %. The index's build is now linear in the methods,
about 19 µs a method: the selectors entered one by one in Smalltalk. `sendersOf:` is linear too.
The globals walk, a binary search a key, is G log G.

**What it would take beyond.** A point of 300 000 selectors in one class did not build in useful
time (F18); with F18 fixed by WS-K78 one class of 200 000 methods builds in 1.2 s. The suites at
application size took 25 minutes per leg, most of it in the failing tests' limits.

**The selector-heavy points after WS-K78** (F18 fixed; builds only, wall-clock, on a shared
machine at about 19 % load, outside any hold): main's corpus at ca5df01c with each point's
padding, built by the release binaries of ca5df01c and of the fix, two runs each, alternating.
The images of both binaries are byte for byte the same (checked at `c0` and `s20000`).

| Point | Methods | Build, base | Build, WS-K78 |
|---|---|---|---|
| `c0` | 10 000 | 0.56 s, 0.77 s | 0.62 s, 0.37 s |
| `s5000` | 15 000 | 1.15 s, 1.45 s | 0.48 s, 0.38 s |
| `s10000` | 20 000 | 2.94 s, 3.57 s | 0.60 s, 0.40 s |
| `s20000` | 30 000 | 10.26 s, 12.79 s | 0.60 s, 0.44 s |
| `s40000` | 50 000 | 39.6 s, 44.4 s | 0.73 s, 0.50 s |
| `s100000` | 110 000 | — | 0.75 s |
| `s200000` | 210 000 | — | 1.22 s |

### The suite under varied salts (slice WS-K83)

Section 9's slice 10. The salt sweep above ran the Level 0 legs alone; this one runs the whole
suite at today's size, the point `base` (the corpus without the padding package: 672 classes,
10 070 methods, 13 503 symbols), under 64 to 128 salts, in the leg forms of `scripts/check.sh`
with `--workers 4` in place of `--parallel`: the reference executor (`suite-ref`) and the
parallel executor with the JIT off (`suite-par-jit-off`) on the administrator's Linux machine
(x86-64, 128 logical processors, not quiet; 14 to 16 salts side by side, at most half the
processors), and with the JIT on (`suite-par-jit-on`) on the Mac, one or two salts side by side:
the JIT compiles on macOS on arm64 and Windows on x86-64 alone, and elsewhere `--jit on` runs
interpreted. Release builds of main at 86b8e677, on 2026-12-10, untimed.

| Run | Corpus | Salts | Legs, machine | Outcome |
|---|---|---|---|---|
| 1 | main (86b8e677) | default, 1 to 63 | `suite-ref`, `suite-par-jit-off`; Linux | default: 2 297 passed, 133 skipped in both legs; 114 outcomes moved, all of one test, which failed under 57 of the 63 salts in both legs |
| rerun | main | those 57 and the default | each failure alone (`rerun`) | all 114 fail alone again, the default passes alone: *reproduces alone* |
| 2 | with the fix | default, 1 to 127 | `suite-ref`, `suite-par-jit-off`, `--rerun`; Linux | 2 297 passed, 133 skipped under every salt in both legs: no outcome moved, nothing to rerun |
| 3 | with the fix | default, 1 to 63 | `suite-par-jit-on`, then `rerun --repeat 3`; the Mac | 2 297 passed, 133 skipped under 60 salts; one test reached its limit under salts 26 to 29 and passed alone, three times each: *load* (below) |

Each salt's legs took 73 to 92 s on the Linux machine with 14 or 16 salts side by side, the JIT-on
leg 38 s on the Mac when the machine is otherwise idle.

**Order dependence: one test.**
`McpEndpointTest>>testARetryWhoseArgumentsComeInAnotherOrderIsTheSameCall` (slice WS-MV9) shows
that a retry whose arguments come in another order is the same call: before WS-MV9 an approval
compared `Json render:` texts, which write a `Dictionary`'s members in its table's order, so two
members colliding in the table put the text at the mercy of the order they were added in. Its precondition, that the two orders it sends (`definition` and `base` swapped)
render as two texts, held only where those two keys collide. The keys are Strings, values whose
hash is a function of their contents and the salt (section 8): the salt moves it, the corpus's
size does not, so no size point could show it. Confirmed on the Mac alone at salts 1 and 3, under
the reference executor and `--workers 4` with the JIT off and on ("the orders render alike: the
test proves nothing"); it passes at the default. Under salt 3 the failure also left an active turn
of `SystemChangeNotifier` behind, which the runner cancelled in a fresh session; no later test
moved.

*The fix* (the test alone; the runtime unchanged): the retry sends `definition` and `base` swapped
where that renders otherwise, else every member in reverse order, which renders otherwise wherever
two members collide (under linear probing the first-added of two keys with one home slot takes
it, so a table that two opposite orders fill alike has every key at its home); the optional
`comment` is a sixth member, more pairs to collide. Where no two collide no order renders
otherwise, the comparison before WS-MV9 could not have refused the retry either, and the test
proves the retry alone. With WS-MV9's comparison put back (`canonicalTextOf:` answering `Json
render:`), the fixed test fails at the default and at salts 1, 3 and 4 and passes at 5, where the
six keys do not collide. Over the 64 salts of run 1 (a doit per salt), the swap renders otherwise
under 7, the very salts the test passed under; some order of the five keys under 33, of the six
under 46; and the reverse order exactly where some order does.

**Load: one test, four times.** In the JIT-on leg
`ActorReclamationTest>>testFarMoreActorsThanTheCapacitySpawnAndCloseInOneSession` reached the 10 s
limit under salts 26 to 29, the four runs of one three-minute window in which other slices' test
binaries oversubscribed the Mac (the leg took 78 s where it takes 38 s). Run alone, three times
under each of those salts and the default, it passed in 50 to 60 ms, and so did the whole leg under
those salts once the load had passed. The test's time follows the machine's load: 50 to 90 ms in
the legs of 38 to 44 s, 2 to 8 s in those of 60 to 74 s, 80 to 151 ms on the Linux machine; its
waits poll (`waitUntil:` yields up to 200 000 times and reads `RuntimeDiagnostics actors` at each
turn) while it spawns and closes twice as many actors as the table holds.

No runtime defect: no other outcome moved under any salt, and under the Linux machine's 14 to 16
salts side by side no test failed at a limit.

**The sweep as a release gate runs it** (`tools/size_sweep.py`, since this slice: salt ranges,
`rerun` and `--resume`):

```sh
python3 -B tools/size_sweep.py run --manytalk target/release/manytalk --out build/salt-sweep \
    --points base --salts default,1..32 --legs suite-ref,suite-par-jit-off,suite-par-jit-on \
    --workers 4 --jobs 3 --rerun
```

The default salt's run is the baseline of every other. `--rerun` then runs each test whose outcome
moved again alone (`--filter` its name, a substring match, a session of its own, its leg's executor
and options), `--repeat` times, under its salt and under the default, and classifies the
difference: *load* when every run alone shows the default's outcome (a timeout beside the other
jobs, a knock-on), *reproduces alone* when the runs under the two salts differ (an order
dependence or a runtime defect, which the message in `reruns.json` tells apart), *context* when
they agree but not with the default's outcome (the test hangs on what ran before it in the
sweep's session), *missing* when one of the two legs did not report the test at all. A leg that fails as a run (its limit reached, an exit status other than 0 or
1, no results) and a point that ran no leg are failures of their own: their tests are absent, not
moved, and are not rerun. The exit status is 0 when no outcome moved or every difference was load,
and 1 on any other class or such a failure; `report build/salt-sweep` prints the table, the
failures, the differences and the reruns again. `--resume` continues a run that a hold or a lost
session interrupted, keeping the points whose legs ran to their end; it does not compare the
binary, the corpus or the options with the earlier run's. Where
the JIT does not compile, `suite-par-jit-on` repeats `suite-par-jit-off`: run that leg on the
Mac or the administrator's Windows machine. `--jobs` × `--workers` below the cores keeps the
per-test limits (wall-clock) from failing tests that pass alone, and so does a machine no other
work loads (the load above).

## 8. No issue, and why

Each of these was read for size sensitivity and found safe; the reason is given.

- **The class index** is 24 bits (`mt-core/src/header.rs:120`): 16.7 million classes. The class
  table reserves 2^20 records of 40 bytes (`mt-heap/src/classes.rs:19`, `:107-113`), 40 MiB of
  virtual memory touched as classes come, a class and its metaclass each taking one: 524 288
  classes, 17 times the large application, whose 61 312 records touch 2.4 MB. Past it a class
  definition fails cleanly with `ClassTableError::Full` (`classes.rs:240`); nothing wraps.
  `ImmediateClasses` packs three indices in 21 bits each (`classes.rs:54-58`), within the
  reservation.
- **An object's element count** has a 24-bit header field with an overflow word for larger objects
  (`header.rs:19`, `:294`): a method dictionary or a symbol array of any size fits.
- **A method's literals, temporaries and jumps** are `u16` operands
  (`mt-compiler/src/codegen.rs:113-115`); a method past them is refused with a compile error
  (`:611`, `:747`, `:782`). The unchecked `as u16` casts (`:422`, `:1493` arguments, `:466`, `:858`
  instance variables, `:1475` scope depth, `:424`, `:1495` stack depth) are bounded by what the
  parser and the class definition accept long before 65 535; none depends on the image's size.
- **The image's fields** are 64-bit words (`mt-heap/src/image.rs`); the narrowing conversions are
  checked (`u32::try_from` at `:190`, `:480`). The frozen region numbers its words in 32 bits
  (32 GiB) and reserves four times the image's code for later fold-ins (`frozen.rs:835-839`): a
  session that loads more than three times the image's code at run time keeps the rest in the
  ordinary heap, a cost, not a fault.
- **Symbol lookup** was a binary search of the sorted symbol array, O(log S), and only insertion was
  linear (F8); since slice WS-S1 both probe a hashed table (`mt-heap/src/symbols.rs`). A Symbol's
  hash is its spelling's and the salt's, not an allocation's, so it does not move with the corpus.
- **The object-ID table** (`mt-heap/src/ids.rs:155`) is a growing hash map keyed by object; the
  JIT's `HashIndex` (`mt-jit/src/lib.rs:312`) grows too. Neither has a fixed capacity. (That a
  table grows does not make its filling linear: the corpus's own collections, F25.)
- **The process slots** are sharded by pid (`mt-sched/src/scheduler.rs:114`, `:884`), 64 shards:
  pids, not classes or methods, decide the spread.
- **Seeds.** A test's default `Random` is seeded from the run's seed at its first use (`Random class >> newDefault`);
  the scheduler's choices from `--seed`. No seed is derived from the corpus. Identity hashes are
  not seeded per test (F11): that is the one order the seed does not fix.
- **The identity hash** is 32 bits (`mt-core/src/header.rs:597`): among the image's 2.3 million
  objects at application size about 600 pairs share one (6 today). Every hashed table compares the
  object as well — identity collections, the JIT's `HashIndex`, the read set's and undo log's
  filters, the method cache (keyed by class index and selector) —, but for the shared lessons'
  tag, where two methods of one hash share advice (F5), and the orec stripes (F13).
- **The heap's sizes.** The heap rule's floor is max(L, initial − L) of the live words L, the
  frozen region's counted (`mt-heap/src/rule.rs:228`), so collections scale with the image rather
  than with a constant; the default ceiling is a quarter of the machine's memory
  (`manytalk/src/session.rs:971`), 4 GiB where unknown, against a 125 MB image at application
  size; an allocation chunk (TLAB) is 512 KiB whatever the image (`mt-heap/src/space.rs:90`); the
  compaction's side tables are a share of the heap (about 2 %, `session.rs:688`). The count-up
  prelude counts the copy threads on a synthetic scratch heap of its own within its 100 ms
  (`mt-heap/src/count_up.rs`), independent of the image.
- **The tag census** (`mt-heap/src/census.rs`) is a bitmap over the issued tags, kept between
  collections and cleared only where touched: its cost is per copied object, not per tag, and the
  tags are the program's regions, not its classes.
- **Tables keyed by pid or tag.** The lease holder filter buckets by pid
  (`mt-ledger/src/leases.rs:329`), the authority context's cache by tag
  (`mt-authority/src/context.rs:308`), the shared-tag filter by tag modulo 16 384
  (`mt-authority/src/tables.rs:691`): all conservative or checked on a hit, and sized by the
  processes and regions a program makes, not by the image.
- **Orders that look size-dependent but are not.** `Smalltalk allClasses` sorts by name; the
  packages load in an order fixed by their requirements and names (`manytalk inspect corpus`);
  the image builder fills the symbol table in the order of the spellings. None depends on an
  allocation; the symbol table's own order is its hashes' since slice WS-S1, and nothing shows it.

## 9. Proposed fix slices

In priority order: the runtime's fault first, then what makes the tools unusable at application
size and the JIT's budget, which today's suite already reaches, then the test runner's outcomes,
the other cliffs, and advice last. Sizes as in section 2.

1. **WS-K71, the read set's and the undo log's dedup (F1, F2; correctness; M).** Under way, briefed
   by the integrator from this audit's first report: exact deduplication per location, the three
   `tm.rs` tests and the Smalltalk reproductions its acceptance, and since its own commit the undo
   log keeping each unit once per segment (F2). Worth checking in the same slice: the witness
   filter (F14) on the same loops.
2. **Globals, walks and the selector index (F7, F16, F17; tool answers and cost; M).** Binary
   search in `global_index` (the table is sorted already) and one scan in `at:ifAbsent:`; the walks
   `Smalltalk keys do: [ … Smalltalk at: … ]` over a primitive that answers the bound classes (or
   `keysAndValuesDo:`); `allClasses`' sorted list kept per code-modification epoch; the selector
   index maintained from the change notifications, so that no walk can end inexact after
   `walkAttempts`. Brings Find class, the selector index and the package walks from quadratic to
   linear. *Done by slice WS-K76* but for the index kept from the change notifications, which
   goes to the next release (section 7 has the numbers after it).
3. **The JIT's budget at size (F9; M or more).** A code budget in proportion to the image's code, a
   partial flush (oldest or coldest first, which needs the code table's entries and the inline
   caches unlinked one by one), or denser code. Reached today: the suite flushes once, and a
   working set past the table makes the JIT slower than the interpreter (section 6).
4. **The test runner at size (F19, F10; test outcomes; M).** A leftover that does not settle after
   its cancellation is ended without unwinding, or the next tests run in a fresh session, and a
   later failure that names it is reported as the first test's; then the tests that grow with the
   image on a fixed selection of classes, or their budgets in proportion to it. The reruns alone
   (section 7) are the list. *Done by WS-K77*: a fresh session for the next tests, and the budgets
   in proportion to the image; one test of the 47 still fails (F10's row).
5. **The Tonel parser's line numbers (F18; S).** Carry the line count forward in `parse_methods`
   instead of counting from the file's start for each method. Done by WS-K78, with the boundary
   warnings' positions (build, lint, `compilerWarnings`) and the in-image compiler's
   `Scanner class >> tokensOf:` and `BoundaryWarning class >> textsOf:in:`.
6. **Loading at run time (F20; M).** A class's `SUBCLASSES` grown by doubling with a count (or
   linked), the global's insertion by slice 2's search and a bulk form for a package's classes; the
   method dictionary's scan goes with slice 8. *Done by WS-K81* for the classes: `SUBCLASSES` with
   spare room, doubled when full and saved exact; the insertion one search and one shift, without a
   bulk form (C.3's order and the per-class announcements come first). What a class's load still
   pays at application size was mostly F8 (section 6), which WS-S1 closed. *Done by WS-M1* for the
   methods, with the dictionaries of slice 8.
7. **Symbol interning (F8; L, image format).** A hashed symbol table, or sorted runs merged in bulk
   by the live compiler; the symbol table's layout is load-bearing (the image format), so with its
   ADR. *Done by WS-S1*: the hashed table of ADR-038, image format 2.
8. **The method cache and method dictionaries (F6; L, object layout and image format).** A cache
   sized from the image or larger, and hashed method dictionaries (a miss now scans each class's
   selectors linearly); the method dictionary's layout is load-bearing (ADR-026 B.5 and the image
   format). A cache past 65 536 slots widens `Level0Issue::cache_index: u16`
   (`mt-process/src/level0.rs:251`). *The dictionaries done by WS-M1* (ADR-039 B, option 2; image
   format 2): hashed by the selector's identity hash, one module for every reader, each validated by
   the loader. *The cache done by WS-M2* (ADR-039 C.2): sized from the image and resized as code
   loads, its clears an increment; 65 536 sets at most, so `cache_index` stays a `u16`.
9. **Level 0's tables at size (F3, F4, F5; advice; M).** After WS-K69: the predictor's and the site
   records' sizes from the image's method count at session start (or grown on evictions), the shared
   lessons two-way. It widens `Level0Issue::cache_index: u16` (`mt-process/src/level0.rs:251`) and
   the method cache's `level0_record: Vec<u16>` (`mt-interp/src/send.rs:171`), which hold a cache
   slot and a predictor record's index. *Done by WS-K82*: the three tables sized from the image's
   methods at the session's start, the shared lessons two-way and sized as well, `level0_record` a
   `u32`; `cache_index` holds the method cache's set and stays a `u16`, also with slice 8's sizes.
   The reset before each test's seed moves stamps instead of emptying the larger tables.
10. **The suite under varied salts (order dependence; S).** `tools/size_sweep.py --salts` with the
    suite's legs at today's size, a few dozen salts, JIT off and on, so that a test that passes by a
    lucky identity order shows (section 7); the salt sweep so far ran the Level 0 legs only. *Done
    by slice WS-K83*: one test fixed, no runtime defect, and the sweep in the form a release gate
    runs (section 7).

11. **The live compiler's global lookups (F21; cost on code modification; S).** A binary search in
    `mt_boot::ImageView::global_binding` (the table is sorted, one interned key a name since
    WS-K76's review), and the compiler's scope asking for a global's name instead of a copy of
    every name for each compilation. Found by the review of WS-K76. *Done by WS-K81*
    (`ImageGlobals`).

12. **An application's build at size (F22, F23; the build fails at 4 000 classes; S).** The boot's
    walk over an `IdentitySet` of the application's classes, or the classes marked, and
    `ImageView::find_symbol` a binary search of the sorted symbol table. Found by the design round
    WS-S0 (ADR-038). *Done by slice WS-K94*: the walk's lookup by name in an `IdentityDictionary`
    (no message to an application class), the search in place for the symbol and the globals
    tables alike, the class's selectors scanned in place, and `code_classes`' `ScaledDecimal` from
    the session's values instead of a walk of the class table per method, a third cliff of the
    load step the slice found by a sample (section 6 has the numbers).

13. **The doit's boundary table (F24; cost per evaluation; S).** `boundary_table` kept per
    code-modification epoch, as `allClasses`' list is, or the boundary operations recorded as their
    methods are installed. Found by the review of WS-K94; not measured.

14. **The hashed collections' walk (F25; quadratic from a thousand elements; S).** *Done by slice
    WS-K100*: one walk in seven lanes for every hashed collection of the corpus, the exporter's
    order with it.

15. **Elements chosen by their hashes (F25's rest; open, no slice).** No walk cures a table whose
    elements were chosen by hash: the first ten elements of each of many Sets of 1 000 come from the
    same few slots, and all want the same few slots of the Set they are put into. 1 000 such
    elements cost 29 944 steps each and 3 000 cost 47 270 (slot order 35 998 and 52 296), and
    sorting them first changes nothing (29 932 and 47 264). A probe start that differs from table to
    table might (not counted), at a price for every lookup (section 6); a program that takes a few
    elements of many collections can gather them in an OrderedCollection.

F13 to F15 need no slice of their own.
