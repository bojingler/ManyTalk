# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

### TESSERA (branch)

- TESSERA's changes — the extension's and those under ManyTalk's hood — are recorded by milestone in
  [tessera/CHANGELOG.md](tessera/CHANGELOG.md); at the merge with `main` the hood's entries come
  here.

## [0.9.1] - 2026-12-23

ManyTalk 0.9.1, the 0.9 series' patch release (the administrator's decision D213): main since 0.9.0,
below. It fixes what 0.9.0 left and what the reviews of those fixes found, and brings nothing new.
The cleanup of `ensure:` runs to its end when a cancellation waits, and a process that accepted a
cancellation ends cancelled even where a handler outside the cleanup caught an error of it. An
evaluation, an inspection, a test run and a browser tab answer at their limits beside a cleanup that
never ends. Six references that a collection could leave stale are held now, five of them in every
release since 0.1.0; the one a program could meet most easily gave a `ScopeFailure` a wrong `cause`
when the memory was full. **Images of 0.9.0 run as they are**: image format 2, bytecode 2 and
runtime layout 12, as in 0.9.0; the fixes of the library's own methods come with a rebuilt image
(`manytalk build`, or `build --project` for an application's). For macOS on Apple Silicon and
Windows 11 on x86_64. Built with rustc 1.100.1 (20ddd0171 2026-11-25) on both platforms; the
archives `manytalk-0.9.1-macos-arm64.tar.gz` and `manytalk-0.9.1-windows-x86_64.zip`, which replace
0.9.0's as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows),
`kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents,
each with its SHA-256 beside it.

### Fixed

- **`ensure:` runs its cleanup whole when a cancellation waits** (0.9.0's known limit, D209; §8.3,
  §8.5; ADR-003's amendment of slice WS-EN). A cancellation accepted after the receiver of `ensure:`
  had ended normally skipped the cleanup, or cut it off at its next send, in every release so far;
  the cleanup now runs to its end and the process is cancelled after it, as when the receiver is left
  by an error, by `^` or by the cancellation itself. A wait in a cleanup is therefore no
  cancellation point, however the receiver ended, and **a cleanup that never ends cannot be
  cancelled**. `ifCurtailed:` is as before.
- **A handler outside a cancellation's cleanup no longer ends the cancellation** (D212; §8.3, §8.5;
  ADR-003's amendment of slice WS-CX). When a cleanup that a cancellation runs signalled an error
  and an `on:do:` outside that cleanup handled it, the process went on as if it had not been
  cancelled, in every release so far. The handler still runs, but where it returns, falls off its
  end, retries or retries with another block, the cancellation goes on: its value is dropped,
  nothing is evaluated again, the remaining cleanups run and the process is cancelled. So it is for
  `^` out of such a cleanup, and inside a transaction, which is then rolled back where it was
  committed before. A handler inside the cleanup is as before, and so is an error that nothing
  handles: the process fails. The failure of a `TaskScope`, a parallel collection or a transaction
  whose cleanup failed still takes the cancellation's place, and what handles that failure goes on
  (§8.7, §8.9); a `ScopeFailure` now tells of the cancellation (`cancellation`) where the scope's
  own body had accepted it. A transaction that retries after such a failure no longer forgets the
  cancellation (§17.3; ADR-020 E.5): it is delivered at the retry, or, where another error aborts
  the transaction, after it.
- **A cleanup that never ends keeps no caller waiting** (§8.3; ADR-035 E.4 as amended; slice
  WS-LIM). `evaluate` and `inspect` past their limits, a client's cancel, `run_tests` and a browser
  tab's evaluation waited for a cancelled turn for as long as its cleanup ran. The session now gives
  it 5 s and answers without it: the error, `timeout` or `evaluationCancelled`, says that it was
  asked to stop and names the process that still runs in `stillRunning`, and that workspace or tab
  refuses evaluations with the new tag `evaluatorBusy` until it ends; a second cancel is passed on
  to it. `run_tests` and a tab's `test.run` give a test cancelled at its limit 2 s, record it as an
  error naming its process, run the tests after it and list it in `stillRunning`. `close_workspace`
  names the process it asked to stop. A cancel now ends a call whole: an `inspect` whose object and
  fields both print for ever was stopped in the first of its four requests and went on in the
  second, in 0.9.0 too. An evaluation whose cleanup fails after its cancel is `cancelled` in the
  change journal, with the error's text, where it was `failed`, and the workspace's reply has the
  error as `failure`. One whose own cleanup was running when the cancel came, and then failed, had
  no entry in the journal; it is `cancelled` there too. Nothing is ended inside a cleanup, and other
  workspaces, the endpoint and the image's stop go on. A healthy cleanup of more than 5 s is
  answered in the same way and ends later. The toolset stays 2.
- **A task scope's exit could deliver an object that a collection had moved** (ADR-018 E.6). A scope
  that ended without a join looked up two Symbols for its last states after it had made its failure,
  or read the value of a `^` or a handler's return through it. One of them, `#successful`, is new to
  a fresh image: if making it started a collection, the failure or the value was a stale reference,
  a crash or wrong memory. In every release since the scopes came, and rare: at most once in the
  life of an image's process, and only if a collection fell on that very place. No report of it is
  known. The Symbols come first now.
- **A turn's end used its outcome where a collection had moved it** (ADR-037 C.4), under
  `--low-latency` alone: an actor's next turn and a failure's report may collect before the ended
  turn's outcome leaves its process. No wrong result was seen. A debug build now asserts, in every
  mode, that the outcome is valid there. Found by a sweep for the like of the scope's exit: every
  test of the image in a process of its own, with a collection at every first allocation.
- **Four more stale references across a collection**, found by reading for the like of the scope's
  exit; each now has a test that forces it.
  - A structured operation whose failure could not be allocated delivered its minimal failure
    (§27.6.10, row 7) with a `cause` the collection had moved: a program out of memory could meet
    it.
  - `manytalk run --eval` and `verify --fixpoint` read a result again to name its class after its
    `printString` had failed.
  - A super send straight onto a primitive that collects and then parks kept its class in the frame
    that issues it again; no method of the image does that.
  - The projection of a stream whose position is a value of an aborted attempt copied that value
    out before it read the stream's collection.
- **About thirty tests that looked twice** (ADR-011 B.2; slice WS-MT): under the parallel executor a
  parked process may be woken for nothing and run for a moment, and a test that waited until it was
  parked and then read its row in a second look could miss it. The looks are repeated until they show
  the parked processes. The tests' defects alone.
- **A script's hold outlasts a wake for nothing** (ADR-011's fix notes of slice WS-WK). Under the
  parallel executor a process that a `ScheduleScript` held at a checkpoint could be woken before the
  release, and where its primitive does not come back to the checkpoint — `ActorControl >> close` at
  `#actorClosed` — it went on. It now holds until the release, a cancellation, or, in a
  transaction's family, a doom; the owner of a transactional operation held at `#scopeJoinParked`
  too.
- **A candidate waits for its turn through such a wake** (ADR-020 J.3; the same notes). Woken after
  a preceding position's grant had returned and before its turn, it went on ahead of its turn, was
  invalidated and ran a second time: work lost, never a wrong result.
- **`manytalk test` no longer reports its own `Transcript flush` as a leftover turn** (ADR-022 J row
  8).
- **A heap test's limit follows the kernel image** (`crates/manytalk/tests/frozen.rs`): 20M was fixed,
  and a somewhat larger kernel would have outgrown it.
- **A browser check that failed by chance** (`tools/browser_check.py --edit`; found by the first run
  of 0.9.1's gate). A class defined in the browser can be followed by the page's word of a gap,
  below; the check took it for a failure. It now wants the step's own status first and lets only
  that word take its place, where the image reported a gap. The check's defect alone, as old as the
  page's reload (0.6.0).

### Changed

- **0.9.0 accepted** (D210) and released; the roadmap moves to the next release. The entries of 0.8.2
  and 0.8.1 are condensed, each tag holding its full entry.

### Known limits

- **A cleanup that never ends cannot be cancelled** (§8.3). Its process goes on until the image
  stops; the reply that gave up waiting for it names it in `stillRunning`, and its workspace or tab
  refuses evaluations until it ends. A cleanup that is only slow, more than 5 s after a cancel, is
  answered in the same way.
- **A cancel at the very end of an evaluation or a test run** can be answered `evaluationCancelled`
  or `timeout` while the change journal says `succeeded`: the entry is written before the turn ends,
  and the journal is right about what ran.
- **The browser can say that the stream of changes had a gap, or that changes went by unheard, just
  after a class was defined or versioned**, in place of the class's own status. Nothing is lost: the
  page has read its lists again, and unsaved text is kept. The image counts code changes once a
  second for each connected tab against the records that announce them, and a count that falls
  between a class's change and its record reports a gap first (ADR-035: more notices, never fewer).
  The compare view opened by such a reload can name "another writer", or the method's writer before,
  until the record comes. Rare, and in every release since 0.6.0.
- **What `ensure:` costs now was not timed** (D211): three more instructions for each frame the
  interpreter pops. It is read with the next full baseline.
- **The search for stale references is no proof.** Every image test ran in a process of its own with
  a collection at every first allocation, and the places where compiled Rust code keeps a reference
  over a call that may collect were read; the Rust tests were not all run under that stress.
- **The full performance baseline was not measured again** (D207, D213): 0.8.0's stands, and the
  next one comes with 0.10.0. The release gate runs the three scaling checks again; in 0.9.0's they
  read 10.52 times for G.5, 9.05 for Q.2 and 3.76 for D38's row.
- 0.9.0's limits that still hold, as they were: images of 0.8 and older are not read; short pieces
  of work inside one transaction scale less than we want (D208), on Windows with two modes; the
  scaling checks count with the JIT on (D206); two interpreter loops read 1 to 2 % slower and a
  small image's median pause about 5 % longer than in 0.8.2; large hashed collections enumerate in
  another order than in 0.8; low space is a signal, never an error; and 0.8.2's that 0.9.0 kept.
  Lifted: the skipped cleanup of `ensure:` (D209).

## [0.9.0] - 2026-12-23

ManyTalk 0.9.0 opens the 0.9 series (the administrator's decisions D198 and D204): main since 0.8.2,
below. Its theme is size: loading a class, making a Symbol and finding a method no longer cost more
because the image is large. **Images of 0.8 have to be rebuilt**: the image format is 2, and every
command refuses an image of format 1 and names the remedy, `manytalk build`, or `build --project`
for an application's (D201). The symbol table and the method dictionaries are hashed (ADR-038,
ADR-039), the method cache follows the number of the image's methods (`--method-cache-sets` fixes
it), and a Set or Dictionary filled from another no longer costs the square of its size. In an image
of 30 000 classes, against main before these changes on the release machine, a class loads in a
quarter of the time (14.5 ms for 58.6), a new Symbol takes 0.6 µs where it took 1.4 ms, programs that
send to 4 000 and to 16 000 objects of as many classes take 0.73 to 0.86 of their time, and a
collection's pause is 8 % shorter (p99 4.05 ms for 4.40); a Set of 90 000 elements fills from another
in 0.41 s for 9.8. In today's kernel image a class loads in 0.84 of the time, and the test suite
takes 0.88 of 0.8.2's time under the parallel executor and 0.89 under the reference executor, where
the runtime's trusted reads now locate an object once. A heap that runs low says so before it is full
(D200): a line on standard error, `RuntimeDiagnostics lowSpace`, a notice to Claude and a banner in
every browser tab. The §34.4 scaling checks count in the configuration that ships, the JIT on (D206).
For macOS on Apple Silicon and Windows 11 on x86_64, with image format 2, bytecode 2 and runtime
layout 12. Built with rustc 1.100.1 (20ddd0171 2026-11-25) on both platforms; the archives
`manytalk-0.9.0-macos-arm64.tar.gz` and `manytalk-0.9.0-windows-x86_64.zip`, which replace 0.8.2's as
the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents, each with its
SHA-256 beside it.

### Added

- **Low space, the almost-out-of-memory signal** (ADR-032 E.11; the administrator's decision
  D200; slice WS-LS1). Under a ceiling or `--heap-fixed` the heap reads at every global
  collection its live words against its bound: **low** at 3/4 or more (left at 0.6), and while
  low **critical** after 5 allocation-driven collections in a row under 2 % free (left at 5 %),
  the young space's needed stops counted as allocation-driven (E.11.7's F1). `run`, `test`,
  `serve` and `mcp` write one line on standard error at each entry, at most one a minute per
  level; `RuntimeDiagnostics lowSpace` answers the levels' record; `gc-log` marks the collection
  (`low_space=enter|leave|critical`); `test`'s results file names the run's episodes. A signal,
  never an error: the out of memory of a request that does not fit is unchanged. `check.sh`'s
  suite legs guard E.11.2's margin — no episode at the default ceiling, nor at `--heap-limit 48M`,
  which the parallel interpreter's leg now runs under.
- **Watching for low space** (ADR-032 E.11.4 part 2 and E.11.10; slice WS-LS2).
  `RuntimeDiagnostics awaitLowSpaceAfter: aCount` answers the heap's signal count at once when it
  moved past `aCount` and otherwise waits (wait kind `#lowSpace`) until the executor wakes it after
  the signal's collection — at the same step of every run of a seed under the reference
  executor; with every process parked the wait is a deadlock. `watchLowSpace` registers a
  process's events with every level change, entries and exits, as `watchAt:` registers a cell's
  (`unwatchLowSpace` and `Processor unwatchAll` withdraw it), and `lowSpaceChanges` counts the
  changes without allocating. The System view's "The heap now" shows the level, the episodes and
  the least room, and its lists wrap a long value — the young space's "Global by reason" — within
  the section in a narrow window.
- **Claude and the browser tabs are told of low space** (ADR-032 E.11.10; D200; slice WS-LS4).
  Every workspace open on the MCP endpoint is told each entry into low space or critical and each
  exit by a notice of kind `lowSpace` heading its next reply — at most one, of the present state,
  however many changes came between two calls —, which holds no call, completes a watch task and
  is counted by the prompt hook; a workspace opened in low space is told with its first reply, and
  `image_info` shows the present state (`lowSpace`; additions, the toolset stays 2). The endpoint
  registers itself with the level changes, so a change ends its wait at once. A browser tab is
  pushed `system.lowSpace` at each change and `session.attached` carries a state that is not
  normal; the page shows a banner while the heap is low or critical. The workflow skill reports
  low space once and, on critical, what would help, acting on neither unasked.
- **`--method-cache-sets N`** (ADR-039 I; D201 (5); slice WS-M2) fixes the sets of every worker's
  method cache for a session of `run`, `test`, `serve`, `verify --fixpoint` or `mcp`: a power of
  two from 64 to 65 536, 64 bytes a set for each worker. `MANYTALK_METHOD_CACHE_SETS` stands for it.
  `RuntimeDiagnostics methodCache` answers the sets in force, whether they are fixed and the count
  of the image's methods; the System view's runtime options show them.

### Fixed

- **Tight heaps lose less of their room to chunk tails** (ADR-032 E.11.7's F2 and F3; slice
  WS-LS0). A TLAB's chunk is at most a quarter of the room the last collection left, divided among
  the workers, a request above half of it in a chunk of its own: under a fixed heap or a ceiling
  near the live words a few workers' first refills took the room while the others' chunks were
  dropped nearly empty (four workers at a tight fixed heap allocated 0.24 of the room between two
  collections, now 0.97; the default heap's sizes are unchanged). Under `--low-latency` one
  worker's TLAB is bounded too, a domain whose chunk is larger than the room left takes the room's
  whole granules, and the global stop space 3 asks is led only while the domain is still refused:
  four domains refused at once led four stops, now one.
- **A Set or Dictionary filled from another no longer costs the square of its size** (the size
  audit's F25; slice WS-K100). An enumeration supplied the entries in slot order, the order of the
  hashes' remainders, so a collection that grew while it took them — `addAll:`, `select:`, `Bag`, a
  program's own loop — filled from its start in one run that every probe walked: 4 146 interpreter
  steps an element for a Set of 10 000, 10 262 for 90 000, and thousands into a table of the same
  capacity. A table of more than 64 slots is now walked in seven lanes (`HashedCollection class >>
  slotsOf:do:`, the one walk of every hashed collection, the weak ones and `SharedDictionary`
  included). An element costs a Set, a Dictionary and their identity variants 330 to 530 steps
  whatever the source's load, as from a list, a Bag 735 to 928, the weak collections 545 to 918; a
  Dictionary filled from a `SharedDictionary` 413 to 462 up to five entries a bucket, and more from
  more crowded buckets. Lookups cost what they did, a walk 21 to 132 steps more. **The enumeration
  order of collections of more than 64 slots changes** (§11.2 leaves it open): `printString`,
  `asArray`, `keys`, JSON members and exported descriptions follow it. **A block that removes
  other elements from the collection it is walked on** now misses two to three in a hundred of the
  elements of a table three quarters full though they stay, and meets as many again (of 24 000 in
  32 768 slots 801 and 787 when half are removed half way), where one or two were disturbed
  before; enumerate a copy, or collect first and remove after. One that removes every second
  element it is given misses a quarter to a third of those that stay, as before, and now meets up
  to one in a hundred again. A test class's tests, the methods `remove_class` asks about and a
  refusal's latest writers are now sorted by name.
- **A process could wait for ever on a wait that was over** (ADR-011, "Fix notes (WS-MW)"; slice
  WS-MW), very rarely, under the parallel executor of every release since it came with M2. A worker
  that parks a process publishes it as waiting, then looks for a wake that came while it ran. If the
  operating system took the worker off its core between the two, the process could be woken, run on
  another worker and be told that its next wait had ended, and the late look then threw that second
  wake away: the process hung, and a program with nothing else to run ended with a deadlock report.
  A park now clears a remembered wake only once it has made the process runnable with it. No release
  was seen to hang: a scratch build that delays the workers at random and wakes processes for
  nothing found the defect, and a test now holds a worker at that point.
- **`check.sh`'s interrupt tests on Windows** (0.8.2's known limit; D202):
  `tools/tests/test_check_interrupt.py` hands its bash program to bash as a file instead of one
  `-c` argument, which Git Bash's runtime cut at 8 186 characters; both Windows tests pass again.
- **A heap test that hung on a loaded machine** (WS-K66, WS-K99; slice WS-S3), in two places: a
  collection waited for the handle of a worker that had finished, or for the main thread's while
  that attached the next worker, which waits for the collection. The test's defects alone.
- **Three transfer tests that could fail by chance** (C-6-016 and its two neighbours in
  `ConformanceTransferTest`; found once in 1 000 seeds by a rehearsal of 0.9.0's gate): a producer's
  endpoint fails before the producer's own outcome is published, and a claimer that arrives in
  between reads the producer as `#pending` for a moment. The tests now await its outcome
  (ADR-011's note on the publication order says so). The tests' defects alone, older than 0.9.0.
- **`FamilyDiagnosticsTest` allows for a needless wake** (ADR-011 B.2; found once in 1 000 seeds under
  `--level0` by a second rehearsal): a parked process may be woken for nothing and run for a moment,
  and a snapshot of the attempts taken then lists it as `#running` or without its wait. The class's
  snapshots are now taken again until the processes they name are parked. The test's defect alone.
- **Two tests of the test runner that looked twice** (`TestRunnerTest`, the hygiene's and the
  cancelled run's; the first failed about once in 1 000 seeds, seen since 0.8): they waited until a
  process was listed and then asked again, and the second look can miss one that runs for a moment.
- **A test that waited to see a task that never pauses**
  (`TransactionTest>>testRuntimeDiagnosticsCountsTheSessionsRetriesCommitsAndAborts`; found by the
  first run of 0.9.0's Windows gate, under a collection every 2 000 allocations and 256 copy
  threads): `RuntimeDiagnostics attempts` leaves out a process that a worker runs at that moment, so
  the test met its task only between two turns, seconds later on 63 workers and once not within its
  10 s. The task now says at a checkpoint that its attempt runs. The test's defect alone, in 0.8.2
  too.

### Changed

- **Image format 2: rebuild your images** (ADR-038, ADR-039 G; the administrator's decision D201;
  slice WS-S1). The symbol table and the method dictionaries of an image are hashed. An image of
  format 1 is refused, not converted, by every command that reads one, with the remedy in the
  message: `manytalk build`, or `build --project` for an application's. A `build/kernel.mtimage` an
  older checkout left in the working directory is refused too, naming the image next to the
  executable it was taken over. `manytalk version` prints `(image format 2, bytecode 2, runtime
  layout 12)`.
- **Interning a Symbol costs the same at every size** (F8; ADR-038; slice WS-S1). The symbol table
  is hashed by the Symbols' semantic hash and probed linearly, by one module (`mt_heap::symbols`)
  for the interpreter, the live compiler, the image reader and the collectors; a new Symbol moves no
  other entry, where it shifted every later one of a sorted array under the symbol lock: loading a
  class with 23 new names through `PackageManager` moved 7.1 million entries in an image of 30 000
  classes and moves none now, and a lookup reads 1.0 to 1.4 slots at every size where it read 13 to
  18. A collection still drops the Symbols nothing else holds, leaving tombstones the next rehash
  clears; a re-form of the code region rebuilds the table without them. The table takes 4 to 8 slots
  a Symbol after a rehash, 384 KiB more in today's image, and doubles as it grows. The loader
  refuses an image without a symbol table, with one a lookup could not trust, or with a completed
  Symbol whose name is not UTF-8 or whose stored hash is not its name's.
- **The symbol table's weak pass runs on the collection's threads** (ADR-038 H (d); slices WS-S3 and
  WS-S3b). One thread read the table's every slot while the copy ran on up to sixteen, 23 % of a
  global stop at 30 000 classes, and before that it copied the table's array while the others had no
  work. The slots are shared now where each thread has 8 192 of them, in the parallel copy and in the
  compaction (S3: the pass alone about 5 % at 30 000 classes, 6 % at 10 000, 8 to 9 % in today's
  image). The copy reserves the array's place and the pass reads its slots where they lay (S3b): the
  array and the pass together fell from 27 to 31 % of a stop to 7 to 11 % at application size, from
  17 to 19 % to 10 to 13 % in today's image, and without the code region from 18 to 24 % to 12 to
  16 % at application size. `gc-log` reads the pass of
  a compaction too, the helpers' end apart from it, and the array's part (`symbol_array_ns`).
- **A collection's threads are counted without the symbol table's array** (ADR-032 D.4 as amended;
  slice WS-S3c). The hashed table's array, 64 Ki slots in today's image, counted as words to copy
  though no thread copies it, so a small heap's collections asked for 15 or 16 threads where 12 have
  work. They ask for 12 again; at 30 000 classes nothing changes, nor do the live words reported and
  the heap rule. `--gc-threads N` still fixes the count.
- **A small symbol table's pass no longer waits for the copy's helpers** (ADR-038 H (d); slice
  WS-S3c). Above 8 threads today's table is settled by the leader alone, which began only when every
  helper had left the job; it settles while they leave now. `gc-log`'s `join_ns` holds what is left
  of the wait after the pass.
- **The job slot's refused claims are counted** (ADR-032 A.3, slice WS-K99's claim of the entry
  word; RV-K99's nit; slice WS-LS2): `RuntimeDiagnostics copyThreads` appends `refusedClaims`, the
  jobs that found the copy threads' slot holding another heap's and ran without helpers; the
  measuring build's probe record moves to the thirteenth field. The System view shows no claim
  counter and leaves it out.
- **Trusted slot reads in one locate** (round PF's C1; slice WS-PF6): the runtime's trusted reads
  (`read_slot_trusted`, `read_shared_slot_trusted`, the byte, word and bytes reads) check the format
  and the bounds and load over one locate of the object (`SharedHeap::slot_checked` and its kin),
  where they located it three times — about a fifth of the reference suite's CPU in WS-PF3's
  profiles. The barrier's reads keep their checks; the JIT's templates already tested the same
  predicate inline. Timed against main at both layouts: the reference suite in 0.89 of its time,
  the interpreter's rows 0.90 to 1.0, the scaling checks unchanged (RESULTS.md, WS-PF6).
- **Resized objects carry their logical size** (round PF's C2; the administrator's decision D205;
  slice WS-PF6): `basicResize:` sets H0's bit 7, RESIZED — one of ADR-006 hook 2's two reserved
  bits —, and writes the logical length into the object's dropped tail, the other dropped slots
  `nil` or zero. The interpreter's world table of resized objects is gone: it was a strong root, so
  every resized object stayed alive for the session, and after a few resizes every indexed-size read
  took its lock and a SipHash probe (3 to 10 % of the suite's CPU). The length now survives an image
  save, which dropped the table, and a growth back within the physical size is performed in place,
  its slots `nil` or zero, where every growth failed into the body. `basicResize:` now refuses with
  `OwnershipError` a region-0 object, which every process may write (a store or a transaction's
  commit landed on the length), and a block closure, whose slots only the runtime writes (the
  shrink cleared its outer context); `valueWithArguments:`, `perform:withArguments:` and the other
  readers of a program's Array use its logical size; the image loader refuses a RESIZED object
  without a valid length (the review RV-PF6). Runtime layout version 11: rebuild an image with
  `manytalk build`; the image format (1) and bytecode (2) are unchanged (ADR-001's amendment of
  slice WS-PF6, ADR-006's note).
- **The stopped workers sleep through a long stop** (round PF's C3; ADR-011 A.2 and ADR-032 B.1 as
  amended; WS-PF7): a worker parked at a safepoint or held in its managed wait spins, yields, and
  then parks until the release or a seat offer wakes it, instead of yielding through the whole stop
  — the system time a collection's idle workers spent in the kernel. No wake is lost (a model with
  three seeded lost wakes); the park's 50 ms timeout is a backstop whose wakes are counted
  (`SharedHeap::stop_sleeps`, 0 in a healthy run), and `gc-log` records each collection's whole
  stop with the wakes (`stop_ns`). Timed (RESULTS.md, WS-PF7): the verifying compact form's system
  time 91 → 12 s on the Mac and 61 → 5 s on Windows at 15 workers, its wall unchanged; at 127
  workers on Windows wall 0.975, system time 801 → 30 s; the ordinary parallel runs and scal15's
  walls within 1 %; G.5's 10 µs bodies inside a transaction read 15–17 % less speed-up on Windows
  (still above 2.5×), the medians of a row bimodal in both arms (its cause unknown) whose runs
  have no stop and no sleep (RV-PF7's counts), so not the mechanism's. The Mac's par and scal15
  rows stay unread.
- **Hashed method dictionaries** (ADR-039 B and C.1; the administrator's decision D201; slice
  WS-M1; the size audit's F20 and F6's scan). A class's method dictionary is hashed by its
  selectors' identity hashes, so a method cache's miss makes one short probe sequence in each class
  it passes, whatever the classes' sizes — 4.5 slots read a miss in the reference suite, where it
  compared 43 selectors —, and an installation or a removal costs the same in a class of 70 000
  methods as in a small one (a load of 2 000 methods into one class compared 1 000 selectors a
  method, now 2.7). A dictionary shrinks when removals leave fewer than a quarter of its slots
  taken. `Behavior >> methodDictionary` takes about a third of the steps it took (130 a method,
  whatever the class's size). The image loader checks every dictionary and refuses an image in which
  a selector could not be found, an entry is no Symbol with a CompiledMethod, or two dictionaries
  share an Array. A Symbol made by `Symbol basicNew:` and not completed can no longer be installed as a
  selector. Image format 2 and runtime layout version 12: rebuild an image with `manytalk build`
  (the kernel image is 0.7 % larger); the bytecode version (2) is unchanged.
- **A method cache of the image's size** (ADR-039 C.2; the administrator's decision D201; slice
  WS-M2; the size audit's F6). Each worker's method cache has a set of two entries per 8 of the
  image's methods, from 1 024 sets (64 KiB, the fixed size before) to 16 384 (1 MiB), 2 048 for
  today's image, and grows at a collection when loaded code has doubled the methods. Emptying it,
  as every collection does for every worker, is an increment where it wrote the whole cache. The
  reference suite misses 1.62 million times where it missed 1.77 million; at 30 000 classes a
  program that sends 4 000 methods to as many classes misses 0.5 of the 3 lookups a send brings
  where it missed all 3, and one of 16 000 still 2.5.
- **0.9.0's first two batches timed** (slice WS-M3; `RESULTS.md`, ADR-038's and ADR-039's notes),
  main against the tree before 0.9.0 on the release machine. At 30 000 classes a class loads in 0.25
  of the time, a program over 4 000 or 16 000 objects of as many classes takes 0.73 to 0.86, and a
  collection's pause is 8 % shorter (p99 4.40 to 4.05 ms). In today's image a class loads in 0.84, a
  Symbol's lookup by name takes 0.79, a new Symbol 0.5 µs for 65, and two of the interpreter's rows
  cost 1 to 2 % more. The parallel suite takes 0.98 of its time. The pauses decide against a second
  symbol table. Read again on the release's candidate, where a collection plans the threads it did
  before 0.9.0 (slice WS-S3c): in today's image the median pause is 5 % longer (+0.018 ms), p99 is
  level (0.613 and 0.616 ms) and p99 pooled over all runs 1.060 of what it was (0.61 to 0.65 ms;
  1.27 without that slice), a flag against a limit of 1.05 that does not hold the release. The three
  §34.4 scaling checks hold with the JIT on, at two code layouts: G.5 9.38 and 9.80 times (at least
  8), Q.2 8.97 and 8.86 (7), D38's row 3.69 and 3.74 (2.5). The mended park (WS-MW, above) costs
  nothing to be seen.
- **The job slot's compiler defect reported upstream** (ADR-032 A.3's note):
  [llvm/llvm-project#253694](https://github.com/llvm/llvm-project/issues/253694), the AArch64
  load/store pair optimizer moving a store below a store-release; it reproduces with LLVM main.
- **0.8.2 accepted** (D203) and released; the roadmap moves to 0.9.0.

### Known limits

- **Images of 0.8 and older are not read** (D201): rebuild them with `manytalk build`. A project's
  image is built afresh at every start and needs nothing. Before 1.0 no older image format is read.
- **A cancellation can skip or cut off the cleanup of `ensure:`** (D209; §8.3): when a process is
  cancelled just after the receiver of `ensure:` has ended normally, the cleanup may never begin, and
  a cancellation that arrives while that cleanup runs cuts it off at its next send. Earlier releases
  do the same; the fix comes with the next release. The cleanup runs whole without a cancellation,
  and when the receiver is left by an error, by `^` or by the cancellation itself; `ifCurtailed:` is
  not affected. Safe today: leave the protected block with `^`, in a method of its own,
  `work  [ ^ self doIt ] ensure: [ self cleanUp ]`, which a block started as a task then calls. A
  cleanup run that way cannot be cancelled, so it must end by itself. Library methods that use
  `ensure:` inside, such as `DynamicBinding value:during:`, keep the limit.
- **Short pieces of work inside one transaction scale less than we want** (D208). Bodies of about
  10 µs, run in parallel inside one transaction, reach about 3.7 times the speed of one worker on 15
  workers (3.65 to 3.82 over six readings of the candidate on the release machine, a Mac with an M4
  Max; 3.86 in its gate's first run). 0.9 is held to at least 2.5 times; 5 times stays an open target
  for a later release, bound to none.
- **The scaling checks count in the default configuration, the JIT on** (D206). In the 0.8 series they
  counted with the JIT off, so the two series' numbers are not to be compared.
- **The full performance baseline was not measured again** (D207): 0.8.0's stands, the three scaling
  checks are run again on each release (in the first run of 0.9.0's gate 9.57 times for G.5, 9.01
  for Q.2 and 3.86 for D38's row, all above their limits), and the next full baseline comes with
  0.10.0.
- **Two interpreter loops read 1 to 2 % slower** than before the format change (`RESULTS.md`, WS-M3):
  `ifNotNil:` in a loop (1.011 and 1.023 at two code layouts, not above 1.01 at both when read again)
  and a loop that allocates large Arrays (1.013 at both). `do:` over a Set takes 1.1 to 1.6 % more
  without the JIT, under 1 % with it.
- **A collection's median pause in today's small image** is about 5 % longer than before the format
  change (+0.018 ms, 0.327 to 0.345 ms; `RESULTS.md`, WS-M3), the p99 of a run level. Pooled over
  all runs p99 is 6 % longer (0.61 to 0.65 ms), above the 5 % set before the reading; without two of
  the 14 runs, which started with more copy threads, it would be 1.5 % (computed afterwards). At
  30 000 classes the pauses are 8 to 10 % shorter.
- **Large hashed collections enumerate in another order** (more than 64 slots; §11.2 leaves it open).
  A block that removes *other* elements from the collection it is walking now misses some that stay
  and meets others twice: of 24 000 elements, half of them removed half way, about 800 of the 12 000
  that stay were missed and as many met twice, where it was one or two. Enumerate a copy, or collect
  first and remove after.
- **Low space is a signal, never an error** (D200): a request that does not fit still ends as before.
- **On Windows** the speed-up of the 10 µs pieces inside one transaction varies from run to run, about
  3.3 to 4.2 times one worker's speed, in builds before and after this release's changes alike: the
  runs fall in a faster and a slower mode, whose cause is not known (WS-PF7).
- 0.8.2's limits that still hold, as they were: the young space behind `--low-latency` is an
  experiment with its costs, refused beside Level 0; a one-way actor turn that fills the heap gives
  its reporter no `ResourceExhausted`; the idle trigger has no effect on an image that polls; a grown
  JIT region keeps its pages; Level 0's tables are sized when the session opens; `test --jobs N
  --parallel` gives each session the default workers; the selector index is not kept from change
  notifications (F16), and a doit's boundary warnings walk every class (F24); and 0.8.1's that 0.8.2
  kept. Lifted: the interrupt tests of `check.sh` on Windows, the missing low-space signal, Symbol
  interning (F8), the method cache (F6) and a method's installation in a large class (F20's rest).

## [0.8.2] - 2026-12-18

ManyTalk 0.8.2, the 0.8 series' second patch release (the administrator's decision D198): a
process-local young space behind `--low-latency`, off by default (ADR-037), an idle trigger for the
collector, an MCP endpoint that waits without polling, and builds and loads at application size. For
macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout
10; built with rustc 1.100.1; the archives replaced 0.8.1's (D45).

### Added

- **The process-local young space, `--low-latency`** (ADR-037; D193, D195 to D197; slices WS-Y0 to
  WS-Y7): each process allocates its short-lived objects in a space of its own (`--gc-local-budget`,
  1 MiB) and collects it without stopping the others, under every executor, interpreted and
  compiled. On a heavy 1 GB MCP session no global stop over 50 ms falls inside a request. Without
  the switch the interpreter, the JIT and the suite run within 1 % of their time before it (D196).
- **The idle trigger** (ADR-032 E.10; D189; WS-K92): `serve` and `mcp` collect once when an image
  has been quiet, a collection is worthwhile and its predicted pause fits (`--gc-idle`).
- **`manytalk test --jobs N`** (WS-K86): the suite in N sessions side by side, merged as one job's.
- **The System view's pressure counters** (WS-E11): collections by trigger and by pause, the idle
  trigger, the transactions and the JIT, through `RuntimeDiagnostics` and on the page.
- The suite under varied salts (`tools/size_sweep.py --rerun`; WS-K83), and the architecture's parts
  held to the modules they describe (`tools/architecture_check.py`; D194).

### Changed

- **A process's out of memory is `ResourceExhausted` where the process was created** (D199; WS-K96);
  the main process's still ends the program.
- **Identity is the VM's** (D190; WS-K93): `==` and `~~` are answered before any lookup, no class
  but `Object` may define them, and nil, true and false are one instance each. **The `ifNil:` family
  is inlined** by both compilers (WS-K90): the suite allocates 32 % fewer words.
- **The MCP endpoint and its workspaces wait for events** (D189; WS-K89) in place of polling: a
  quiet endpoint wakes 1.2 to 2 times a second instead of 37 to 90, and the median latency falls by
  47 to 80 %.
- **At application size** (D179): the JIT's code region starts at 64 MiB and grows up to
  `--jit-code-limit`, 1 GiB (D185; WS-K80); loading classes at run time stays linear (WS-K81); Level
  0's predictor tables follow the image's size (WS-K82); a safe callable over immutable bindings
  shares one environment (WS-K91).
- **The builds and the check** (D187; WS-K84, WS-K85, WS-K87): the development build at optimisation
  level 1, the release build with thin LTO, cheaper verifiers, and `scripts/check.sh` side by side,
  about 5 minutes where it took 31. `docs/architecture.md` is an index of ten parts.

### Fixed

- **`build --project` of an application of 4 000 classes and more** (WS-K94), which ran out of its
  step budget; 30 000 classes and 300 000 methods build in 10.4 s.
- **A process's fatal VM error is reported** (WS-K96), where it settled without a word.
- **A collection's helper calling through half a published reference** (ADR-032 A.3; WS-K99), an
  LLVM miscompile seen in the heap verifier's build alone; the slot holds two words of its own now.
- **A panic of a world stop's leader ends the process** instead of hanging it (WS-K88), and
  `scripts/check.sh` runs on Windows with its temporary files on another drive and stops what it
  started on a signal.
- The Processes view's Cancel… in a narrow window; the benches under Cargo 1.100; `manytalk test`'s
  knock-ons beside a queued turn (WS-K79); several tests that failed by load or by a lucky hash.

### Known limits

What 0.9.0's entry carries over, as it was:
- **The young space is an experiment**: refused beside Level 0, either form; with the switch on, a
  store costs 2 to 5 % more under the JIT, an object 2 to 4 %, an actor's turn 7 to 8 %, the suite's
  wall 3 % (reference) to 7 % (parallel, the JIT on); Float and LargeInteger boxes stay global, a
  compaction evacuates the local spaces on the leader alone, and a worker's local pages are not
  given back on Windows.
- A one-way actor turn that fills the heap through its own frames reports its line, but its reporter
  gets no `ResourceExhausted`.
- The idle trigger has no effect on an image that polls: a browser tab's session, an MCP HTTP
  exchange in flight, `SharedQueue`'s `next` and `nextPut:`.
- A grown JIT region keeps its pages after a flush; Level 0's tables are sized when the session
  opens; `test --jobs N --parallel` gives each session the default workers.
- The selector index is not kept from change notifications (F16), and a doit's boundary warnings
  walk every class and method (F24).

0.9.0 lifted the others: the interrupt tests of `check.sh` on Windows, the missing low-space signal,
Symbol interning, the method cache and a method's installation in a large class.

The release's full entry is in its tag: `git show v0.8.2:CHANGELOG.md`.

## [0.8.1] - 2026-12-09

ManyTalk 0.8.1, a patch release of the 0.8 series (the administrator's decision D181): the JIT's
quantum as long in time as the interpreter's, the first library slices of round L, copies of shared
objects taken in one moment, and the size audit's first fixes. The JIT, Level 0's two forms and the
collector as in 0.8.0. For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10; built with rustc 1.99.1; the archives replaced 0.8.0's (D45).

### Added

- **The everyday protocol of round L** (D168, D174; WS-L0 to WS-L1c; [the library
  audit](docs/library-audit.md)): objects, reflection, exceptions, numbers and printing, `assert:`,
  then collections, strings and streams; `Random`, `Point`, `Bag`, `SortedCollection` and `Stack`;
  text write streams over strings answer a `StringBuilder`.
- **`ScaledDecimal` and its literal** `1.50s2` (D175, D176; WS-L1a2): an exact fraction whose scale
  governs printing alone.
- [The size-sensitivity audit](docs/size-sensitivity-audit.md) (WS-K70), and the JIT-on column of
  the §34.4 checks on main (WS-P15).

### Changed

- **The specification admits scaled decimals to the baseline numeric domain** (§1.8.4, a compatible
  revision; D175).
- **The parallel executor's quantum is 8 times the steps under the JIT** (WS-J6, WS-J6b), about the
  same in time for compiled code: G.5 at 15 workers 10.06× instead of 7.39×; a doomed member of a
  transaction still notices within 1 024 steps.
- **`copy` and `deepCopy` read a shared object's state in one moment**, and `deepCopy` copies what
  the caller may read into the region its result goes to (D178, D180; WS-K72, WS-K75).
- **`ZeroDivide` is resumable**; `Exception >> description` answers the signaller's text;
  `Dictionary >> collect:` answers a dictionary with the same keys (D174 (5)); `RuntimeDiagnostics
  seed` answers a LargeInteger for a seed of 2^62 or more; `,` on Strings costs a constant number of
  steps.
- **Global lookups and the tools' walks stay linear at size** (WS-K76): `allClasses` takes 1 ms
  instead of 2.4 s at 30 000 classes. `docs/architecture.md` restructured for reading.

### Fixed

- **A transaction's read set and undo log hold each location once** (ADR-019; WS-K71, WS-K74): two
  colliding locations, re-read in turn, exhausted a parallel child.
- **Level 0's predictor gives every candidate method a record** (WS-K69), whatever the number of
  classes.
- **`manytalk test` keeps what one test leaves running from the next** and sizes its limits to the
  image (WS-K77); a class file of 20 000 methods is read in one pass (WS-K78).
- An invalid family member re-executes only after its owner has passed `#childInvalidated`
  (F-34.3-058, found by the release gate).
- `Float >> integerPart`, `//` and `rem:` by a float zero, `Dictionary >> addAll:`, `String >>
  asNumber` and write streams over new Strings failed or answered the wrong kind of value.

### Known limits

What later entries carry over, as it was:
- **A parallel callback costs more with the JIT** (ADR-036 E.6; D172): about 0.1 µs more an
  invocation, 1.2 to 1.3 times the JIT off's.
- **The JIT's longer quantum**: code that runs interpreted, is bound by calls into the runtime or
  runs compiled inside an attempt gets a quantum up to 8 times longer in time, about 58 to 75 µs.
- **A deep copy into a shared region**: `aSharedRegion allocateDuring: [ anOwnedGraph deepCopy ]`
  raises `BoundaryViolation`.
- **A copy that reads a shared object behaves as a transaction**: it may retry without bound, an
  exception that escapes it arrives reconstructed and not resumable, a `postCopy` may run more than
  once, and a `deepCopyInto:` runs where I/O, actor requests and futures are refused.
- **Rebinding a global the runtime looks up by name stops the VM**: `Smalltalk at:
  #TransactionEffectError put: 3` ends the next use with a fatal error.
- 0.8.0's: what the JIT leaves to the interpreter, the rows it reads slower, what its gates leave,
  and the method cache.

The release's full entry is in its tag: `git show v0.8.1:CHANGELOG.md`.

## [0.8.0] - 2026-12-07

ManyTalk 0.8, the JIT's release (ADR-036; the administrator's decisions D163, D164 and D167): a
baseline JIT compiles each method and block at its first activation into arm64 code on macOS and
x86-64 code on Windows, onto the interpreter's own frames, with the interpreter's answers,
exceptions and step counts. It is on by default under the parallel executor (`--parallel`,
`--workers N`; D164 (2)), `--jit off` the opt-out; the reference executor, every session command's
default, never compiles. The interpreter itself takes about 0.70 of its time on `Plain`'s loop, and
0.7.0's known problems of the MCP commands are fixed. The language, Level 0's two forms and the
collector as in 0.7. For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10; built with rustc 1.99.1; the archives replaced 0.7.0's (D45).

### Added

- **The JIT** (ADR-036; slices WS-J1a to WS-J3b3; the crate `mt-jit`): `--jit on|off` and
  `MANYTALK_JIT` for `run`, `test`, `serve`, `mcp` and `verify --fixpoint`. Templates over the
  interpreter's frame records compile slot access with ADR-002's check inline, the special
  selectors' SmallInteger and identity cases, jumps and closures; sends go through a per-worker
  inline cache, returns go on in the caller's code, and code inside a transaction's attempt is
  compiled for the attempt. `thisContext`, non-local returns and global stores stay the
  interpreter's. One code region per process (`MANYTALK_JIT_CODE_BUDGET`, 64M), W^X on macOS, a
  dual-mapped section on Windows. On one worker `Plain` takes about 0.29 of its interpreted time,
  `send` 0.08, the compiler about 0.50 (`RESULTS.md`, the J sections).
- **The JIT's correctness as gates of `scripts/check.sh`** (ADR-036 B.8, B.11), paired outcome by
  outcome with the reference executor (`tools/level0_diff.py`), and **the release gate run as the
  release ships**, the JIT on by default (ADR-036 F; WS-J5a).
- `THIRD-PARTY-NOTICES.txt` in the repository beside `LICENSE` (D161).

### Changed

- **The JIT is on by default under the parallel executor** (D164 (2)): about 64 MiB of address
  space for its code region a parallel session (commit charge on Windows); a Level 0 session and
  `--jit off` make none.
- **A cheaper interpreter step** (D164 (7); WS-T0): `Plain` at 0.70 of its time on the release
  machine, 0.83 on Windows; no row slower.
- **The ownership test inside an attempt made cheap** (WS-J3a): an attempt's own cost over the same
  loop falls from 45 % to 1.6 % on `Plain`; **`String >> at:` in constant time a character** over
  non-ASCII Strings (WS-K54).
- **The §34.4 checks' bodies are sized by their duration** (D171), and **the checks bind with the
  JIT off** (D172), the JIT-on readings recorded beside them; D38's check is 2.5× for the 0.8
  series. 0.8.0's §34.4 baseline in `RESULTS.md` (WS-P14).
- The Claude Code guide says that the plugin's server runs the reference executor and how to get
  more workers (D170); `docs/web-tools.md` in two parts with screenshots (WS-K57).

### Removed

- Support for 0.7.x (D45).

### Fixed

- **0.7.0's MCP problems** (D160; WS-MC5): a method whose source begins with a comment is written
  to a Tonel file the next start reads (wrong since 0.1.0), and the writer refuses text that would
  not read back; the browser tab outlives a rewind; checkpoints close their own unit.
- `manytalk test` honours `isAbstract` and `testSelectors` (WS-K64); a `manytalk mcp` whose input
  ended no longer waits forever for a hung image (WS-K63); on macOS a read of a socket shut both
  ways answers the buffered bytes (WS-K55); several tests made independent of their neighbours.

### Security

- **A killed or crashed server's token files are removed at the next start** (WS-K53), and
  `manytalk mcp header` refuses a dead server's token.

### Known limits

The limits 0.8.1's entry carries over, as they were: what the JIT leaves to the interpreter (the
reference executor and Level 0 never compile; only macOS on arm64 and Windows on x86-64 compile),
the rows the JIT reads slower (an attempt's entry, callbacks entered anew), what the JIT's gates
leave, and the method cache's costs. The rest as in 0.7: the MCP commands' guards are a mistake
guard, not a sandbox (D143, D149); a termination signal that reaches `manytalk mcp` before its
reader has seen the input's end is taken as one before the end, and the calls queued behind the one
under way are not answered (MCP's shutdown, which waits, finishes them); every collection stops the
world, compaction's pauses run 2 to 3 times a copy's, and the frozen code region folds new code in
only at a re-form; what 0.8 leaves out is the staged-conformance statement's
(`docs/conformance.md`). G.5's JIT-on reading below 8× and Level 0's predictor following the
image's layout were lifted in 0.8.1.

The release's full entry is in its tag: `git show v0.8.0:CHANGELOG.md`.

## [0.7.0] - 2026-11-29

ManyTalk 0.7, MCP's own release (ADR-035; the administrator's decisions D136, question 4, and
D148): the MCP commands with which Claude Code — or any MCP client — develops an application in a
live image, a preview in 0.6, are released, and the method cache chooses its sets by the selector's
identity hash (D153); the language, Level 0's two forms and the collector as in 0.6. For macOS on
Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in
0.6. The archives `manytalk-0.7.0-macos-arm64.tar.gz` and `manytalk-0.7.0-windows-x86_64.zip`,
which add `THIRD-PARTY-NOTICES.txt` (D154), replaced 0.6.0's (D45).

### Added

- **A read-only process takes writing over when the writer ends** (ADR-035 K.7; D140; 0.6.0's
  known limit): a second `manytalk mcp --project` or `serve --project` takes the project's lock
  once the writer stopped, crashed or was killed, and opens the change journal before it writes;
  `image_info` names the writer before (`tookOverFrom`).
- **Packages edited in the browser and taken in from disk** (ADR-035 K.3, K.4, K.8): Edit package…
  edits a package's requirements and comment, and `adopt_changes`, on the user's yes, and Load from
  disk… take a `package.st` changed on disk in through the package manager's checks.
- **A third-party notice in both release archives** (D154; ADR-021 G.1 as amended):
  `THIRD-PARTY-NOTICES.txt` beside `LICENSE`, which `scripts/package.sh` generates from the
  toolchain's own records (`tools/third_party_notices.py`), refusing a binary that links a crate, a
  version or a toolchain the notice does not cover. ManyTalk links no crates.io crate.

### Changed

- **The MCP commands are no longer a preview** (ADR-035; D136, question 4): `manytalk mcp`,
  `serve --mcp`, their tools (toolset 2), the plugin `manytalk`, recovery, supervision and the
  several writers as 0.6.0 brought them, with the additions above; the guide [Developing
  applications with Claude Code](docs/claude-code.md) is the release's.
- **The method cache: 1 024 sets of two ways, chosen by the selector's identity hash** (ADR-026 B.5
  as amended for 0.7.0; D153, D159), where 1 024 entries were direct-mapped by a hash of the
  receiver's class and the selector's address: on 0.6.0's image the reference suite's misses fall
  from 6.5 to 12.7 million to 1.90 to 1.91 million, and on the release machine the suites run at
  0.979 to 0.988 of 0.6.0's time.

### Fixed

- **The `Plain` loop's cost with the frozen code region** (0.6.0's known limit; D152, D153): the
  loop runs at `on` at 0.995 to 1.010 of its time at `off` on the release machine, where 0.6.0
  read 1.12 to 1.14.
- On Windows a same-size rewrite within one clock tick of the image's own write is no longer
  missed (ADR-035 K.8, J.7; 0.6.0's known limit): a stamp is trusted only when read two seconds or
  more after the file's last write.

### Security

- **On Windows the change journal is its user's alone wherever the project lies** (ADR-035 J.8):
  every start of `manytalk mcp --project` and `serve --project --mcp` checks and repairs its
  access; the guarantee is the journal's own, not the project folder's.

### Known limits

- The MCP commands' problems the administrator's walkthrough found (D155, D160) — among them a
  method whose source begins with a comment, written to a Tonel file the next start could not read
  (since 0.1.0) — and the token files a crash or `SIGKILL` left were fixed in 0.8.0 (WS-MC5,
  WS-K53). The limits that still hold are in 0.8.1's and 0.8.0's entries.

The release's full entry is in its tag: `git show v0.7.0:CHANGELOG.md`.

## [0.6.0] - 2026-11-26

ManyTalk 0.6 (ADR-033's stage C, the engine plan's step RZB): the frozen code region — the image's
code laid out at the load in a region no collection copies or traces, on by default — with its
re-form; and, as a preview, the MCP commands with which Claude Code develops an application in a
live image. The language and Level 0's two forms as in 0.5; for macOS on Apple Silicon and Windows
11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.5. The archives
`manytalk-0.6.0-macos-arm64.tar.gz` and `manytalk-0.6.0-windows-x86_64.zip`, which add
`claude-code/`, replaced 0.5.0's (D45); the release was accepted by the administrator (D151).

### Added

- **The frozen code region** (ADR-033 stage C, G.1 to G.10 and H; the administrator's decisions
  D133, D135 and D136): the image's code — its methods and blocks, their literals, the Symbols and
  the completed values, 15.55 MiB for the kernel image — is laid out at the load in a region no
  collection copies or traces, no store barrier added, its code immutable by construction (G.4); on
  the release machine small programs copy 5 to 22 % of the MiB they copy without it at every
  collection. `--gc-frozen-code on|off` chooses; `RuntimeDiagnostics frozenCode` answers its record.
- **The re-form**, `RuntimeDiagnostics collectCodeGarbage` (ADR-033 G.7, H.9; D136), reclaims the
  methods replaced since the load and what only they reached, and folds the code installed since in.
- **The MCP commands, a preview** (ADR-035; D119, D122 and D136, question 4), released in 0.7.0:
  `manytalk mcp` over standard input and output (D127), `serve --mcp` on `POST /mcp`, 37 tools, the
  Claude Code plugin `manytalk` in `claude-code/` with its guide [Developing applications with
  Claude Code](docs/claude-code.md), recovery from the change journal and supervision (J, J.6).
- **Several writers on one image** (ADR-035 K; D139, D140 and D142 to D146): every code change is
  named after its writer, a write over another writer's version asks the user (D145), and the
  browser's views follow the image's code, a conflict opening a compare view (K.3; D147).

### Changed

- **The compaction's slide bounds its chains of waits** (ADR-034 A.4 as amended; D132), so that a
  heap that slides nearly whole no longer slides near one thread's rate (0.5.0's known limit).
- **A method is installed only in the class it was compiled for or a subclass of it** (D141;
  §28.3): `addSelector:withMethod:` refuses any other with `InvalidArgument`, before any effect.
- `manytalk serve` checks `Host` and `Origin` on every request before a token is read, and removes
  its token files on `SIGINT`, `SIGTERM` and `SIGHUP` (D134, D139).

### Fixed

- A settlement held at a scripted checkpoint resumes on the hold's release only (slice WS-K28;
  0.5.0's known limit, D128); on macOS a heap made after another was dropped in the same process
  no longer makes its semispaces resident whole (D130); a class whose class side overrides a
  message of the reflective protocol is browsed, edited and saved like any other (slices WS-K43,
  WS-K44; ADR-021 C.4 to C.6).

### Security

- **Trusted primitives take what they trust by identity, never by class or shape** (§28.2, §28.3,
  §4.13.3, §4.14.5; slices WS-K33, WS-K34 and WS-K40), and a request body or a WebSocket payload is
  read in time proportional to its length (slice WS-MC3b), both in every release since 0.1.0;
  connections that send nothing no longer take a server's descriptors or its accept (WS-RJ3).

### Known limits

- The `Plain` loop ran about 14 % longer with the region on the release machine, a collision in
  the method cache (D152; slice WS-PL1), fixed in 0.7.0 (D153). The region's own limits (D138) and
  the others that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.6.0:CHANGELOG.md`.

## [0.5.0] - 2026-11-21

ManyTalk 0.5 (ADR-034's build, the engine plan's step RC): sliding compaction beside 0.4's parallel
copy, the commit charge bounded on Windows, the collector's settings changed at run time and
application projects, with the language and Level 0's two forms as in 0.4; for macOS on Apple
Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.4.
The archives `manytalk-0.5.0-macos-arm64.tar.gz` and `manytalk-0.5.0-windows-x86_64.zip` replaced
0.4.0's (D45). ADR-034 was accepted as built (the administrator's decision D129).

### Added

- **Sliding compaction** (ADR-034 A; the administrator's decisions D102 and D104): a full
  collection may compact the heap in place — a parallel mark into a bitmap of live words, new
  addresses from prefix sums over regions and blocks (side tables of 2.2 % of the carved words, no
  forwarding word), the regions slid in the order their waits allow —, stopping the world as the
  copy does, with no barrier and the same layout at any thread count. `--gc-compact` chooses
  `never`, `auto` (the default, below) or `always`; `RuntimeDiagnostics collectGarbageCompacting`
  (D117) is a requested collection that compacts and gives memory back.
- **The collector's settings at run time** (ADR-032 B, D.4 and ADR-034 B.1 as amended; D120):
  `RuntimeDiagnostics copyThreads:` and `compactionSetting:`, which any code of the image may call.
- **Application projects** (ADR-035 B; D119, D121): a directory with a `project.st` whose packages
  build over the kernel's corpus (`--project <dir>`, `--kernel <dir>`); an extension of a kernel
  class adds only selectors the class does not understand (D121). The example is `examples/shapes`.
- **The System reporter** (slice WS-E10.2), **the browser's pane menus** (slice WS-E10.1) and
  **[the command line](docs/cli.md)**, a page of its own that `tools/cli_doc_check.py` checks.
- **The store site** (ADR-033 B; D101; slice WS-Z0): every store of an oop slot passes
  `SharedHeap::store_site`, shipped as a no-op, which the test build `barrier-verify` checks.
- The §34.4 baseline of 0.5.0 (slice WS-P11), the release gate's three checks 9.90×, 8.87× and
  6.12× cold; ADR-035 Proposed (D119, D122), its MCP endpoint in the image, not yet reachable.

### Changed

- **`--gc-compact auto` is the default** (ADR-034 B, C; D104, D113 and D116): a full collection
  compacts where its copy would not fit under the ceiling, so `--heap-limit` holds a live set up to
  about 98 % of itself where the copy held half; while the threshold stays within half the ceiling
  less a few MiB the heap copies as in 0.4. A ceiling is refused only below about 1.02 times the
  image, where 0.4 needed twice the image.
- **On Windows the ceiling bounds the commit charge too** (ADR-034 C.6, ADR-024 B.6; D124, D125):
  under `--gc-compact never` at `--heap-limit 1G` with a thousand attempts open 0.4 committed
  2.1 GiB with about 200 MiB touched, 0.5 about 1.1 GiB. `--zeroed-semispaces` holds half the
  ceiling a semispace, its commit the ceiling's, 2 GiB at most, where it was 4.3 GiB (D126).
- **Options that change nothing are usage errors**, exit status 2 (ADR-011 A's amendment; slice
  WS-K25); on Windows the default workers stay one processor group's processors less one (D123).

### Fixed

- A member of a sequential lending inside a transaction always starts as the head (ADR-020 H.5,
  C.3, J.2; slice WS-K23): a test counted one grant too many, the commit right, since 0.1.0.
- One attempt's large graph no longer pauses longer the more copy threads collect it (ADR-032 A.4
  as amended; slice WS-R1P.10; 0.4.0's known limit): G.2's graph of 128 MiB pauses 5.19 ms at 15
  copy threads on the release machine, where 0.4.0 paused 375 ms.

### Known limits

- Where the heap compacts, its pauses are longer than a copy's (ADR-034; D104). A heap that slid
  nearly whole waited in one long chain and a leftover wake-up could pass a scripted checkpoint
  (D128), both fixed in 0.6.0 (D132, WS-K28). The limits that still hold are in 0.8.1's and 0.8.0's
  entries.

The release's full entry is in its tag: `git show v0.5.0:CHANGELOG.md`.

## [0.4.0] - 2026-11-17

ManyTalk 0.4 (ADR-032's build, the engine plan's step R1P): the parallel copying collector, with the
language, the tools and Level 0's two forms as in 0.3; for macOS on Apple Silicon and Windows 11 on
x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.3. The archives
`manytalk-0.4.0-macos-arm64.tar.gz` and `manytalk-0.4.0-windows-x86_64.zip` replaced 0.3.0's (D45).
ADR-031 and ADR-032 were accepted as built (the administrator's decision D111).

### Added

- **The parallel copying collector** (ADR-032 A to C; D93, D94): every collection still stops the
  world, and its copy is made by the stopped workers and the heap's copy threads together, under
  either executor and on both platforms, the program paying no barrier. Against the administrator's
  50 ms and 5 % (D92) the default passed every counted sample but one on three machines; the churn
  over 512 MiB live paused 32.87 ms a collection on the release machine, where 0.3 paused 232.67 ms.
- **The count-up at every start** (ADR-032 D.3 to D.8; D94 to D98), choosing the copy threads per
  collection, about 11 ms of a start on the release machine; `--gc-threads` and `--gc-placement` its
  overrides, `RuntimeDiagnostics copyThreads` its record. **The heap rule** (E; D92, D94): pauses
  near 2.5 % of the time under a ceiling of a quarter of physical memory, `--heap-limit` the ceiling
  and `--heap-fixed` the hold. `mt-platform`'s foreign functions on macOS and Linux (D.8).
- The collector's checks as the release gate's step 1d; the collector's evidence round in
  `RESULTS.md` (ADR-030, ADR-030A, ADR-031; D82 to D93), which parked the concurrent collector; the
  §34.4 baseline of 0.4.0 over two code layouts, D39's checks 9.66×, 8.84× and 5.27× cold (D110).
- The Level 0 levers' study, closed without building (ADR-029; D78 to D81); ADR-033 (zoning) and
  ADR-034 (sliding compaction) Proposed, and `docs/engine-plan.md`, the collector before the JIT
  (D82).

### Changed

- The reference executor copies with threads too, a collection falling at the same point of a run
  at any thread count, so a seed repeats (ADR-032 C); under either Level 0 form it copies at one
  thread. `RuntimeDiagnostics levelZero`'s record has 30 fields (ADR-029 K row 10).

### Removed

- The serial copy as a shipped path, kept for the tests and the oracle build (ADR-032 A.2); support
  for 0.3.x (D45).

### Fixed

- A frame's stack slots no longer kept its temporaries' old values alive once the frame was
  materialised into a `Context` (ADR-032 F item 1); four tests' assumptions (WS-K16, ADR-029 K row
  7, two of `Level0ProgressTest`'s), the runtime unchanged.

### Known limits

- One broad Level 0 test's ordering check failed one seed of 1000 in the Windows gate, the test's
  assumption (D111); fixed in 0.5.0 (WS-K19). The limits that still hold are in 0.8.1's and 0.8.0's
  entries.

The release's full entry is in its tag: `git show v0.4.0:CHANGELOG.md`.

## [0.3.0] - 2026-11-10

ManyTalk 0.3 (milestone M9; ADR-028): the reference language and restricted Level 0 behind
`--level0` as in 0.2, and broader Level 0 (specification stage 8) behind `--level0=broad`, off by
default (D74, D76); for macOS on Apple Silicon and Windows 11 on x86_64, with image format 1,
bytecode 2 and runtime layout 10 as in 0.2. The archives `manytalk-0.3.0-macos-arm64.tar.gz` and
`manytalk-0.3.0-windows-x86_64.zip` replaced 0.2.2's (D45).

### Added

- **Broader Level 0**: while a method's pure sends run ahead on helper workers, the method runs on
  past its stores as a chain of at most eight segments, validated whole at an observation or a
  barrier, then released in issue order, or the first segment that can no longer be justified
  recovered and run again inline (§23.7, §24, §26); on 15 workers 3.05× for four and 4.84× for
  eight independent pure sends of 100 µs separated by stores. A predictor for segments learns by
  site (ADR-028 J.4).
- The stage-8 gate, `scripts/stage8-gate.sh`, the release gate's step 1c; the §34.4 baseline of
  0.3.0 over two code layouts, D39's checks 9.40×, 8.43× and 5.35× cold.

### Changed

- The interpreter's `step` has one outcome fewer in every mode's dispatch (D76): the `Plain` loop
  1.48 % faster with the flag off.

### Known limits

- `--level0`'s idle cost, about 3 % against ADR-022 G.5's 2 %, was accepted for 0.3.0 alone (D76,
  D77); 0.4.0 reads +3.29 %, to be read again in the tuning after the collector and the JIT (D82).
  The limits that still hold are in 0.8.1's and 0.8.0's entries.

The release's full entry is in its tag: `git show v0.3.0:CHANGELOG.md`.

## [0.2.2] - 2026-11-07

ManyTalk 0.2.2, a patch release of 0.2 at the end of the round "the levers' follow-ups" (ADR-027;
D69): the language, the tools and the formats as in 0.2.1 (image format 1, bytecode 2, runtime
layout 10), for macOS on Apple Silicon and Windows 11 on x86_64. Thin and fat LTO were measured on
both machines and not kept. The archives `manytalk-0.2.2-macos-arm64.tar.gz` and
`manytalk-0.2.2-windows-x86_64.zip` replaced 0.2.1's.

### Added

- `--zeroed-semispaces`, a run-time option of the Windows build, off by default: both semispaces
  committed at once, about 4 GiB per process (D62, D69).
- The §34.4 baseline of 0.2.2 over two code layouts: D39's checks 10.02×, 8.75× and 5.51× cold.

### Changed

- On Windows alone the heap's access path: a semispace's reservation lends the words below its bump
  pointer, so that a word access no longer calls into the platform crate; on the administrator's
  Windows machine the interpreter's loops at 0.726 and 0.723 of the round's base at two code
  layouts, the reference suite at 0.794 and 0.793. The release machine's code is unchanged.

The release's full entry is in its tag: `git show v0.2.2:CHANGELOG.md`.

## [0.2.1] - 2026-11-06

ManyTalk 0.2.1, a patch release of 0.2 at the end of the round "the platform levers" (ADR-026;
D62), after the platform study (ADR-025, measuring only): the language, the tools and the formats
as in 0.2.0 (image format 1, bytecode 2, runtime layout 10), for macOS on Apple Silicon and Windows
11 on x86_64. Two of the round's five levers are kept; the heap's access path (D65), the segment
heap and a larger method cache were measured and not kept. The archives
`manytalk-0.2.1-macos-arm64.tar.gz` and `manytalk-0.2.1-windows-x86_64.zip` replaced 0.2.0's.

### Added

- The platform study's kit, `tools/platform_study.py` and the bench `platform_costs`, and its
  readings on the release machine and the administrator's Windows and Linux machines, with the
  placement follow-up, in `crates/mt-conformance/benches/RESULTS.md` (data, not checks).
- The §34.4 baseline of 0.2.1, for the first time over two code layouts: D39's checks 9.76×, 8.72×
  and 5.52× cold.

### Changed

- The release build in one codegen unit (D64): the interpreter's loops at 0.956 and 0.927 of the
  round's base at the release machine's two code layouts, a clean build about 2.1 times as long;
  development's optimised commands build with `--profile optimised`.
- On Windows a timer thread ends the monotonic clock's sleeps (D62): `SystemClock sleepMillis: 1`
  lasts about 2 ms in place of the system's 15.6 ms tick.

The release's full entry is in its tag: `git show v0.2.1:CHANGELOG.md`.

## [0.2.0] - 2026-11-02

ManyTalk 0.2 (milestone M8; ADR-022 to ADR-024): the reference language as in 0.1, and restricted
Level 0 (specification stage 7) behind `--level0`, off by default (D49); for macOS on Apple Silicon
and, new, Windows 11 on x86_64. Runtime layout version 10, so an image of 0.1 is rebuilt; image
format 1 and bytecode 2. The archives `manytalk-0.2.0-macos-arm64.tar.gz` and
`manytalk-0.2.0-windows-x86_64.zip`.

### Added

- **Restricted Level 0**: a send of a pure method may run ahead on another worker as a speculative
  attempt, its result waited for where it is first used; an attempt reads only immutable data and
  what it allocated, anything else dropping it before any effect and the send running again in its
  place (§21.4). The stage-7 gate, `scripts/stage7-gate.sh`, checks it against the reference
  executor; on 15 workers four and eight independent pure sends of 100 µs ran 3.1× and 5.1× faster.
- **Weak references** (ADR-023): `WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary` and
  `Ephemeron`; the symbol table drops the Symbols nothing uses, and an idle actor nothing reaches
  is reclaimed.
- **The Windows version** (ADR-024; D52): `manytalk.exe`, Windows' system calls behind safe
  wrappers in the crate `mt-platform`.
- Durable browser sessions (D42), Implementors and Senders, the Workers column (D43) and the tools
  0.1 left out; a literal `under:` plan built once; retired region tags issued again.

### Known limits

- Broader Level 0 was left out (in 0.3.0), and a short sleep on Windows lasted the system's 15.6 ms
  tick (resolved in 0.2.1). The limits that still hold are in 0.8.1's and 0.8.0's entries.

The release's full entry is in its tag: `git show v0.2.0:CHANGELOG.md`.

## [0.1.0] - 2026-10-28

ManyTalk 0.1 (milestones M0 to M7; ADR-001 to ADR-021), the first outcome of the mission
statement: a Smalltalk image corpus and a VM for macOS on Apple Silicon, the reference language of
the Foundation Specification, stages 1 to 6 under both executors, Level 0 disabled; bytecode 2 and
runtime layout 9. The archive: `manytalk-0.1.0-macos-arm64.tar.gz`.

### Added

- M0 to M6 (2026-10-17 to 2026-10-23), stages 1 to 6: the corpus compiled by the Rust compiler
  into an image, the interpreter and process-owned regions behind the access barrier (M1); the
  seeded reference executor and the parallel executor, futures, tasks and shared storage (M2);
  actors (M3); structured execution with grants, borrows and allocation leases (M4); transactions
  (M5); closed parallel transactions (M6).
- M7: the in-image compiler at the bootstrap fixpoint (`manytalk verify --fixpoint`), code
  modification through `PackageManager`, the editing browser, the staged-conformance statement and
  the release gate, `scripts/release-gate.sh`, its three checks at 10.26×, 8.81× and 5.72× on the
  release tree.

### Known limits

- Restricted Level 0 and the Windows version came in 0.2.0, broader Level 0 in 0.3.0; 0.2.0 also
  built the tools cut to 0.1.x, a literal plan built once, the region tags' reissue and a cheaper
  member of a large structured operation, and closed the administrator's 8× target (D46). The limits
  that still hold are in 0.8.0's entry.

The release's full entry is in its tag: `git show v0.1.0:CHANGELOG.md`.
