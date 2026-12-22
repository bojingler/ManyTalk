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

ManyTalk 0.8.2, the 0.8 series' second patch release (the administrator's decision D198): main since
0.8.1, below. A process-local young space is behind `--low-latency`, off by default (ADR-037; D193,
D195): each process allocates its short-lived objects in a space of its own and collects it without
stopping the others, every collection of the heap taking the local spaces with it, under every
executor, interpreted and compiled, on both platforms; on the heavy 1 GB MCP session no global stop
over 50 ms falls inside a request, and without the switch the interpreter, the JIT and the suite run
within 1 % of their time before it (D196). The idle trigger collects once when an image has been
quiet (on under `serve` and `mcp`), and the MCP endpoint and its workspaces wait without polling.
The System view counts the collections by trigger and pause, the idle trigger, the transactions and
the JIT. At application size `build --project` builds 30 000 classes, loading classes at run time
stays linear, and Level 0's predictor tables and the JIT's code region, which grows up to
`--jit-code-limit` (1 GiB), follow the image. A process's fatal VM error is reported, and a process
other than the main one that runs out of memory gives its creator a `ResourceExhausted` (D199).
Identity is the VM's (D190), and the compiler inlines the `ifNil:` family. The development build is
optimised at level 1 and the release build uses thin LTO (D187), and `scripts/check.sh` runs its
tail side by side: about 5 minutes on the release machine, quiet and warm, where it took 31. For
macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout
10 as in 0.8.1. Built with rustc 1.100.1 (20ddd0171 2026-11-25) on both platforms; the archives
`manytalk-0.8.2-macos-arm64.tar.gz` and `manytalk-0.8.2-windows-x86_64.zip`, which replace 0.8.1's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents, each with its
SHA-256 beside it.

### Added

- **The System view's pressure counters** (slice WS-E11; the counters' plan's groups A, C and D,
  the administrator's words of 2026-12-15; ADR-021, ADR-032 E, ADR-019 N and ADR-036 as amended).
  Four sections, every number a count of what happened, counted where a collection or a
  transaction's attempt ends — the JIT's reading counts nothing of its own — and never per store,
  allocation, send or exit:
  *Collections by trigger and pause* — every global collection by what asked for it (the heap
  rule's threshold, a request, the idle trigger, a save, the idle trigger's memory backstop, and
  under `--low-latency` the young space's space 3 full) and by its pause (below 1 ms, 1 to 10, 10
  to 50, 50 to 100, 100 ms and more, the hiccups of 50 ms and more), each summing to the
  collections; *The idle trigger* — its collections, the gaps it declined by reason, the last and
  the longest predicted pause against the actual one (counted since WS-K92, shown now);
  *Transactions over the session* — the commits, the retries (conflicts and waits apart) and the
  aborts by cause, beside the Processes view's live attempts; *The JIT* — the setting, the code
  table's entries and those compiled, the code's bytes against the region's size and
  `--jit-code-limit`, the flushes and growths, and the exits to the interpreter by cause where
  `MANYTALK_JIT_STATS` merges them. `RuntimeDiagnostics collections` gains eleven elements after
  its five, `RuntimeDiagnostics transactions` and `jit` are new, `diag.system` answers `triggers`,
  `pauses`, `idleTrigger`, `transactions` and `jit`. The interpreter's step and send, the hot
  primitives and their callees list as before (the counts kept off the structures they read).

- **The process-local young space timed: the off form within 1 % of main** (slice WS-Y6, the
  holds D195 (4) made a condition of the merge, the administrator's decision D196; ADR-037 K.7;
  `crates/mt-conformance/benches/RESULTS.md`, "WS-Y6"). Without `--low-latency`, against main at
  five code placements on the release machine: the interpreter's eighteen rows 0.29 % slower, the
  JIT's 0.79 %, the reference suite's wall 0.25 % (D196: at most 1 %), no row above its spread at
  three placements. With the switch: no global stop over 50 ms inside a request of the heavy 1 GB
  MCP session (15 in five runs without it) and none meeting a client polling beside it, the
  longest stop 79 to 41 ms; garbage-heavy code 15 to 33 % faster; the suite's wall 2.7 to 3.2 %
  slower under the reference executor and 7.4 % under the parallel one with the JIT, allocation of
  live objects 5 to 15 %, a compiled reference store about 3.3 ns (5.5 %), an actor's turn 15 to
  17 %, a big evaluation 5 %.

- **The process-local young space's remaining parts** (slice WS-Y4, ADR-037 H as built, ADR-034's
  amendment; the administrator's decisions D193 and D195). *Compaction with the local space*:
  `--low-latency` takes every `--gc-compact` setting — `always`, the ceiling's `auto`, a requested
  compaction —; a compaction marks the local space's objects where they lie and moves the reached
  ones to the compacted semispace's end, in their order, so the layout stays one at any thread
  count, and a frozen region's re-form reads them too. A heap whose live words sit between half
  its ceiling and the ceiling, which ran out of memory under the switch, compacts as it does
  without it. *Deep recursion through an unaudited primitive*: a local collection reads the
  process's frames from the stack's low-water mark since its last freeze (the frames' generation
  stamps), so that a recursion 8 000 deep calling `Smalltalk at:put:` reads four frames a level
  where it read the whole stack at each (its local collections 106 ms where they took 730,
  untimed). *The System view*: a section "The process-local young space" — what is in force, the
  share of the words allocated locally and the words left global by reason, the freezes by cause
  with the footprint bound's first as the fragmentation pressure D193 (6) asks for, the local
  collections (over 1 ms, the frames read), the escapes, the space now, what the global stops took,
  the unaudited primitives that froze the most and the checks —, and the Processes view's columns
  Local words and Local freezes (`RuntimeDiagnostics localSpace` and `processes` appended,
  `diag.system`'s `localSpace`; nothing counted without the switch, and what is counted at every
  allocation counted by each worker and added at its slow points). *The store test*: a holder in a
  granule that holds an escaped object is answered inline when it is plain itself (the interpreter
  and the compiled code on arm64 and x86-64), the suite's out-of-line entries 18.1 M to 0.51 M.
  *Without the switch*: `basicNew`, `basicNew:` and `shallowCopy` no longer test it (their rows'
  off forms main's instructions, ADR-029 H.2's listing). `scripts/check.sh` runs a fifth
  `--low-latency` leg, the interpreter's on the verifying binary with `--gc-compact always`. Level 0
  with the switch stays refused (ADR-037's notes of WS-Y4: its reading); Float and LargeInteger
  boxes are allocated global under the switch.

- **The process-local young space under `--low-latency`** (slice WS-Y3, ADR-037's second build slice
  under D193 and D195; ADR-037 A to H; `docs/cli.md`, "The process-local young space"). With the
  switch each process allocates its short-lived objects — closures, contexts, arrays, what
  `basicNew` and the audited primitives make, up to 8 KiB each — in a local space of its own
  (space 3, `base + 3·SPACE_STRIDE`), outside transactions' attempts; an object that would become
  reachable from another process escapes in place, at the store that would publish it or where the
  runtime hands it over (the boundary engine, an actor's message, a new process's roots, a settled
  value, `objectId`). After `--gc-local-budget` words (1 MiB by default, `MANYTALK_GC_LOCAL_BUDGET`)
  a process collects its own space without stopping the others, recycling lines in place; survivors
  past four budgets, or chunks past eight, freeze it global in place, and so does an unaudited
  primitive, a native step that hands something over and every way into an attempt (the review
  RV-Y2's four conditions); a primitive that creates a process or hands its arguments over escapes
  them and allocates global while it runs, without a freeze (slice WS-Y3b's `handover` rows), and an
  ended process's chunk that holds escaped objects is adopted by the next process that needs one,
  its free lines reused. The local spaces count against `--heap-limit` and `--heap-fixed` with the
  global heap: past the ceiling an allocation takes the global route and its orderly out-of-memory
  failure (the review RV-Y3's F1: a stop's copy aborted the process before). Every collection of the
  heap takes the local spaces with it (a copy; since WS-Y4 a compaction too, `--gc-compact always`
  no longer refused). `RuntimeDiagnostics collectLocalGarbage` collects the sender's space
  on request (D193 (3)), `RuntimeDiagnostics localSpace` answers the counters, the footprint bound's
  freezes apart (D193 (6)). The reference executor's local collections fall at exact counts, run
  after run. The JIT's code under the switch locates the local space and tests C.3's (ii) inline on
  arm64. Without the switch nothing changes: the off twins' `step` and `send_at` keep main's
  instructions at both layouts, the hot store primitives but for the heap's span check (three spaces
  to four, the same instruction count), and the JIT emits what it emitted. Checks:
  `MANYTALK_LOCAL_VERIFY` (I1 over the Rust holders outside a local collection's roots, the escaped
  objects' referents, the hole check, H's main clause: no global, escaped or foreign object names a
  plain local one), `MANYTALK_LOCAL_STRESS`, `MANYTALK_LOCAL_POISON`, `MANYTALK_LOCAL_RETAIN` (a
  safe row's calls), the test build `heap-verify`'s assertion that no `Unengaged` store stores a
  local object; `scripts/check.sh` runs four `--low-latency` legs — the three executors with the
  checks on, the reference executor under local stress with poisoned lines — and reads their counts.
  Untimed, as built (slice WS-Y3b): the suite's threshold stops at 1 MiB fall from 67 without the
  switch to 7 under the reference executor and 8 under the parallel one (the prototype's 5), its
  local collections are 24 K, 3 % of the local words escape; the recorded MCP sequence's global
  stops inside a request after its setup fall from 1.65 a 1 000 requests without the switch to none,
  the idle trigger now counting the escaped words as allocated (ADR-037's notes of WS-Y3b; the timed
  readings are WS-Y4's). The barrier verifier's log no longer records stores into the local space,
  which overflowed it under the switch and hid the active space's words at the same index, and a log
  a quarter full ends its interval by a collection (the verifying build's).

- **The young space's store test inline on x86-64** (slice WS-Y5, under D195; ADR-037 C.3,
  F.3; ADR-036's notes of WS-Y5). With `--low-latency` the JIT's x86-64 code tests the store's
  predicate before each reference store as arm64's does — (i) the value outside the local space in
  four instructions, (ii) the holder in the running process's own local chunk in eleven —, where
  until now every compiled reference store under the switch went to the interpreter's on twin.
  Without the switch the JIT emits what it emitted before, byte for byte (the emission digest and
  the golden listing unchanged). Tested on the Mac: per method as many predicates as arm64's, the
  x86-64 predicate modelled instruction by instruction and arm64's run natively against one model
  of the test over 1 386 stores, its instruction forms checked against LLVM's assembler. Run on
  x86-64 on the administrator's Windows machine and the Linux machine (in WS-Y4's form): the
  predicate natively over its model's 1 914 stores, the local space's Windows arm's tests, and the
  image suite's `--low-latency` legs, every outcome the oracle's but one test that the run's
  missing `--timeout 60` left to the local checks' cost (24 s with them, 0.1 s without).

- **`--low-latency`: the process-local young space's switch, and its store test in every
  executor** (slice WS-Y2, the first of ADR-037's build under the administrator's decision D195;
  ADR-037 C.3, F.3; `docs/cli.md`, "The process-local young space"). `run`, `test`, `serve`,
  `verify --fixpoint` and `mcp` take `--low-latency`, off by default and refused with `--level0`;
  with it every store of a reference into a heap slot tests, before it stores, whether its value
  lies in the local space (space 3), and a value there takes an out-of-line path — which finds
  nothing yet: nothing is allocated locally before WS-Y3, and the answers are the same with the
  switch and without it. The interpreter runs `Plain`'s on twin (`PlainLowLatency`), chosen once
  per dispatch, whose stores test with no test of the switch, and so do the primitives that store
  on hot loops (`at:put:`, `instVarAt:put:`, the string builder's), whose on forms the registry
  holds in a table of the twin's; the other primitives' and the runtime's stores test the switch
  first; under the reference executor alike; the JIT compiles `Plain` code
  with the test inline on arm64 (four instructions before each reference store) and, until WS-Y5,
  sends each compiled reference store to the interpreter on x86-64. Without the switch the
  interpreter's off twins keep their instructions (ADR-029 H.2's listing: none added) and the JIT
  emits what it emitted before, byte for byte (a digest test over every template and 3 000
  generated methods). `scripts/check.sh` runs the image suite with the switch under the reference
  executor, the parallel interpreter and the JIT, each paired with the reference executor's run
  and each showing by its `MANYTALK_JIT_STATS` counts that the switch took effect
  (`low_latency_quanta`, the JIT's `local_stores`).

- **ADR-037 (Accepted, D193): a process-local young space, prototyped and measured** (slice WS-Y0,
  the administrator's decisions D191 and D193; documents only on main). ADR-030's level one
  revisited on today's heap: one local space per process, an escape test at the store site with
  escapes in place, non-moving local collections with line recycling, a live bound and a footprint
  bound, every global stop taking the local spaces; behind `--low-latency`, off by default, its
  budget `--gc-local-budget` (1 MiB). A prototype on a measuring branch that never merges answered
  its four questions and was timed (`crates/mt-conformance/benches/RESULTS.md`, "WS-Y0"): on the
  heavy 1 GB MCP session the global stops over 50 ms inside requests went from 23 % of the big
  evaluations to none, local pauses never above 0.06 ms; its costs about 2 ns a compiled store, 6 to
  8 % on allocation-heavy compiled code (3 to 4 % interpreted), about 5 % on a big evaluation's
  latency and 3 to 4 % on the image suite's wall, with no wall-time gain; the garbage row runs 27 to
  38 % faster. E.5's alternative, collecting at an attempt's end, is parked (D192). D193 builds it
  in this form unless the last readings advise against it, weighing the whole gain against the whole
  cost (K.6).

- **The young space's audit of the primitives** (slice WS-Y1, the build's first slice; ADR-037 B.2,
  the administrator's decision D195). Every primitive row carries a class for the process-local
  young space, `EscapeClass` (ADR-030 D.2's column `escape`), one byte in the row's padding:
  `Freeze`, the default — the allocation domain freezes before the row runs and the row's
  allocations are global while it runs —, `Safe` — its allocations may go local — or `EscapeArgs`
  — its arguments escape first. Read row by row in the
  census's ranking, 77 rows are safe and 2 escapeArgs (`actorSend`, `sharedAtPut`), each with the
  reason its code gives in `corpus/PRIMITIVES.md`'s new section "The young space's audit"; they
  take 99.9 % of the primitives' calls in the administrator's recorded MCP sequence and the image
  suite, and allocate 94 % and 88 % of the words those censuses give the primitives. Nothing reads
  the column yet; tests hold the table to the registry, read that no safe row's calls leave a live
  word behind and that an escapeArgs row's argument reaches another domain as itself
  (`crates/manytalk/tests/young_space_audit.rs`). ADR-037 now escapes a completed value where it
  crosses, not at its completion, takes the interpreter's pinned oops among a local collection's
  roots and names format and class among the route's conditions; the `Host` trait states that a
  host keeps no oop past a call. Nothing changes for a program.

- **The idle trigger: one collection when an image has been quiet** (slice WS-K92, round GC0's
  M1, the administrator's decision D189; ADR-032 E.10; `docs/cli.md`, "The idle trigger"). Once no
  worker has stepped a process, no process is runnable and no request is in progress for 0.5 s,
  and no actor's turn is pending, the idle worker that claims the quiet gap collects the heap if
  the words allocated since the last collection reach half the heap rule's budget, or a tenth of
  the live words where the predicted pause is 10 ms or more (the administrator's ruling), and the
  predicted pause (the live words times the idle collections' pause per word, or the fastest
  recent collection's where that is less) is within 100 ms: once a gap, an ordinary stop, a
  requested collection to the rule. After 180 s of the same gap a requested compaction gives an
  idle semispace of 64 MiB or more back. `--gc-idle`, or `MANYTALK_GC_IDLE`, sets it —
  `off`, `on` (`500:half+grown10@10:100:180`) or
  `<T ms>:<quarter|half|grown10[@ms][+…]>:<fits ms>[:once][:<backstop s>]` —; it is on under
  `serve` and `mcp` and off under `run`, `test` and `verify --fixpoint`. `manytalk mcp`'s and
  `serve --project --mcp`'s supervisor tells its child how many of the client's requests it owes
  an answer (`{"requests": n}`), the trigger's "request in progress". An image that polls is
  never quiet for 0.5 s, so the trigger has its effect with the endpoint that waits without
  polling (WS-K89). Nothing is added to the allocation path; `RuntimeDiagnostics idleTrigger`
  answers its counts, and `gc-log` records its collections under the cause `idle`.

- **`manytalk test --jobs N`: the tests in N sessions side by side** (slice WS-K86; the
  profiling round's item B1, D187; `docs/cli.md`, "Sessions side by side"). The process started
  selects the tests as before and runs those whose method declares `<runsAlone>` — the three tests
  that time themselves by the wall clock — first, alone in its session; then N processes of the
  same binary, each a fresh session from the same image with the same options, run the other
  tests' shares, planned longest first by test class (a class above the fair share split into its
  tests) from an earlier results file's `duration_ms` (`--timings FILE`, else the file `-o`
  names), else dealt out in name order. The lines, transcript, summary, reports, results file
  (in name order) and exit status have a run of one job's form; a session that ends before it
  reported its share is named with the tests it did not report and its status ends the run, with
  no results file. At most twice the machine's hardware threads run side by side (each session
  holds two file descriptors), and a session checks that its image holds the classes the run
  selected. On the release machine the suite takes 16.5 s at four and 9.4 s at eight
  against 56.1 s, under `--parallel` 10.7 s and 5.9 s against 37.5 s. One job stays the default,
  and the checks and gates run so. Every class alone and every test alone in a session of its own
  gave the whole run's outcomes: no test depends on running after another.
- **The suite under varied salts** (WS-K83; the size audit's slice 10,
  `docs/size-sensitivity-audit.md` section 7): the whole suite under the reference executor and
  `--workers 4` with the JIT off, under 128 salts, and with the JIT on under 64, found one test
  that passed by a lucky hash order (below) and no runtime defect. `tools/size_sweep.py` takes
  salt ranges (`--salts default,1..32`), runs each test whose outcome moved again alone under its
  salt and under its baseline's (`rerun`, `run --rerun`: *load*, else exit 1), fails on a leg that
  fails as a run or a point without legs, and continues an interrupted run (`--resume`); the
  audit gives the command a release gate runs.

- **The architecture's parts follow the modules** (slice WS-D4; the administrator's decision D194;
  `docs/development.md`, "Conventions"; `docs/architecture.md`, "What no part describes"). Each of
  the architecture's ten parts names under its title, in a `**Modules:**` paragraph, the crates,
  the single source files where a crate spans parts, the corpus packages and the tools it
  describes; the index names what no part describes — tests, benchmarks, fixtures, generated
  files, the documents, the development's tools —, each with its reason. A file belongs to a
  part that names it exactly, else to the test rows, else to the entries that name it most
  specifically. `tools/architecture_check.py`, in `scripts/check.sh`'s lane P, fails on a tracked
  file that no part and no exemption names, on a part's entry that names no file, and on a commit
  since `origin/main`'s merge-base that changes a part's module without changing that part or
  carrying a line `Architecture: unchanged (reason)` on one line, each commit against its own map
  and its parent's. It judges the commits that descend from D194's commit or were committed after
  it, a merge as a whole only when it brings in a commit not judged (never one that takes
  `origin/main` in), and a change that leaves a Rust file's text outside its `#[cfg(test)]`
  modules as it was as a test's; where no range exists (no `origin/main`, a shallow checkout) it
  says why and checks the map alone. `tessera/`, the application project TESSERA's merge
  brings, is in no part: its own documents describe it. A dry run over the 51 commits from 0.8.1
  to batch AY would have failed 24, 14 of which changed the single architecture document of the
  time; the history stays as it is.

### Changed

- **Out of memory in a process is `ResourceExhausted` where it was created** (the administrator's
  decision of 2026-12-17, D199; slice WS-K96; ADR-011 C.3, ADR-031 J.2, ADR-032 E.8). A process
  other than the main one that runs out of memory outside an allocation lease — a Task, a
  `future`, a scope's fork, an invocation of a structured operation, an actor's turn — ends, its
  fatal error reported (Fixed, below), and its creator now meets `ResourceExhausted` wherever it
  observes it: a Task's or a `future`'s `value` signals it, `exception` answers it, an actor's reply
  signals it and its reporter is told it, a `ScopeFailure`'s, `CollectionFailure`'s or
  `ReductionFailure`'s entry is a typed `ResourceExhausted` description — inside a transaction too,
  a transactional operation's member —, so `on: ResourceExhausted do:` catches it, the class a
  lease's refusal signals. Until now the creator met `IndependentFailure` carrying a
  minimal `#vmFault`, a VM defect's. The process settles a record that allocates nothing — its
  frames still hold all it allocated, so a description made then would fail exactly when it filled
  the heap itself — and the creator's first observation makes the typed description in its own
  context, the process and its live set gone; where even that finds no memory, the minimal
  description of reason `#applicationExhaustion` stands in. The main process's out of memory still
  ends the program, exit status 1; other fatal errors, an element count beyond the allocation limit
  among them, keep the minimal `#vmFault`.
- **The process-local young space's on form toward the prototype's cost** (slice WS-Y7, the
  administrator's decision D197 (3); ADR-037's notes of WS-Y7 and K.8). With `--low-latency`: a
  primitive's call costs the off form's and one test where an audited safe row runs (its class and
  the retention check's setting read inline, the store inlined whole) — what a compiled `at:put:`
  paid, since it reaches the primitive through the send helper, not compiled code's store test; an
  allocation the local route takes bumps in the worker's frame for its process, B.1's conditions
  read from the request and the process, the size cut with the header words counted (a review's fix:
  objects of 1 023 and 1 024 slots went local), the rest held by the frame until it ends or a
  collection is due, so that every local collection falls where the route alone puts it; an actor's
  turn reuses the ended domain's record, counts a chunk's pinned lines by the bitmap's words and
  hashes the space's maps cheaply; compiled code's own store test, met by a method's
  instance-variable stores, is four instructions shorter on arm64 (ten where fourteen to a local
  holder's answer), its answer the same. Untimed, instructions with the switch over without it,
  main's build against this one: a store through `at:put:` under the JIT +108 to +54, `basicNew`
  +256 to +3 an object, `new:` +132 to −96, an actor's turn +11 257 to +6 179, a compiled
  instance-variable store +18.5 to +13.6. Timed on the release machine under D150's 10 % form (the
  machine in use), on over off at two layouts under the JIT: a store through `at:put:` 1.024 / 1.016
  (before 1.057 / 1.053), a compiled instance-variable store 1.046 / 1.046, `basicNew` 1.038 / 1.015
  (1.137 / 1.145), `new:` 1.013 / 1.006 (1.124 / 1.121), an actor's turn 1.077 / 1.066 (1.169 /
  1.169); the off form under the parallel suite 0.94 % over main before the young space, the median
  of five placements. Without the switch nothing changed: the off twins' listings are main's.

- **Identity is the VM's** (slice WS-K93; the administrator's decision D190; ADR-004's amendment,
  ADR-036's notes, ADR-023's amendment). The runtime answers `==` and `~~` before any lookup, for
  every receiver: the special selector, a send of either, every `perform:` form and the JIT's
  helper alike. A class whose lookup is its own, or that understands neither selector, answers
  identity too. No class but `Object` may define either. Both compilers refuse such a method,
  `Object class` included, as the policy error `#identityDefinition`
  (`PolicyRule::IdentityDefinition`), and `addSelector:withMethod:` refuses to install one with
  `ProtectedSemanticsError`. That covers the build, the live compiler, the browser, MCP and a load
  from disk; `IdentityOverrideFixture` is gone.

  The `== nil` fast path returns in the interpreter and in both JIT templates (arm64, x86-64):
  nil against any other immediate or reference answers false without a send. An identity fast path
  asks `identityEqual` for two different references, neither of them nil.

  nil, true and false are the one instance of their class each. `basicNew` and `basicNew:` refuse
  `UndefinedObject`, `True` and `False` with the Error an abstract class's `basicNew` signals
  ("cannot instantiate True"). `fromFields:` refuses them with `ValueConstructionError`. Every copy
  answers the receiver, and the image loader refuses an image that carries a second instance.

  The three classes take no subclass, with a refusal that says why: the Tonel reader, the boot
  planner, `ClassDefinitionReader` and `classDefine` (`primDefine:`, `PackageManager`, MCP's
  `define_class`, a new version re-parented there). `Boolean` stays open. Nor do they take a new
  version: `classDefine` refuses the three names. No warning was added for
  defining the `ifNil:` family.

  Untimed on the release machine (ADR-004's amendment), per iteration:

  - `ifNotNil` row: 0.96 of main's time interpreted, 0.80 compiled;
  - an `== nil` test of a heap object or a SmallInteger: about 0.81 interpreted, 0.23 compiled;
  - `~~ nil`: 0.43 interpreted, 0.10 compiled;
  - rows without an identity test, one-argument sends among them: unchanged within about 2 %, run
    to run.

- **The compiler inlines `ifNil:`, `ifNotNil:`, `ifNil:ifNotNil:` and `ifNotNil:ifNil:`** (slice
  WS-K90; the administrator's decision D189, round GC0's measure; ADR-004's amendment). With
  literal blocks and a receiver other than `super`, the form is an identity test with nil — `dup
  pushNil sendSpecial ==` and a jump, no new bytecode —, the not-nil arm's parameter a binding of
  the enclosing scope, as in Pharo and VisualWorks; `Kernel-Compiler` mirrors it and the
  whole-corpus fixpoint holds. What a program sees change: an override of these selectors is
  reached only by a send with a block held in a variable or by `perform:`, and `UndefinedObject
  basicNew` (construction storage) is no longer taken for nil by them. Each such site made a
  closure and materialised a context before: the suite allocates 32 % fewer words under the
  reference executor (297 M to 202 M, 109 to 72 threshold collections) and 28 % fewer under the
  parallel executor, an MCP edit session 40 % fewer, an idle MCP endpoint's polling about 64 %
  fewer (126 to 42 collections an hour); timed, the suite's wall falls 1.2 to 1.7 % under both
  executors and an `ifNotNil:` loop over objects takes 0.60 of its time, the other `interp` rows
  unchanged (`RESULTS.md`, "WS-K90"). The test of a non-nil receiver is a send of `==`; since
  slice WS-K93 (above) no class overrides `==` and the nil test is a fast path in both executors.
  Code browsing
  names the four as inlined selectors (`ToolSession class >> inlinedSelectors`, now checked against
  `CodeGenerator class >> inlinedSelectors`). `platform_costs`' `interp` gained the row `ifNotNil`,
  and `tools/level0_diff.py rows` the same loop.
- **A safe callable over immutable bindings shares one environment** (slice WS-K91; round GC0's
  measures, D189; ADR-011 D.1's amendment). An invocation built one synthetic `Context` per
  captured scope level every time — three quarters of the scaling rows' allocation. A callable
  whose template holds immutable bindings only (no snapshotted cell) now gets one read-only
  environment, built with its template, which every invocation runs in, from any process or
  worker: `asSafeCallable`'s and a parallel collection's or reduction's common callable. Callables
  with a snapshotted cell, and one-shot ones, build a private environment per invocation as before
  (§6.9.4). G.5's operation carves 8.2 words a body inside `Transaction atomic:` instead of 40.2,
  6.6 outside instead of 20.4, and no longer collects once a run inside; its 10 µs bodies inside
  a transaction on 15 workers take 12 % less (D38's check 2.89× → 3.28×), and no scaling row is
  slower. `SafeCallable` gains a sixth slot, `ENVIRONMENT`, without a runtime-layout change: an
  earlier image's five-slot callables read as having none (ADR-005's amendment).
- **The MCP endpoint and its workspaces wait without polling** (slice WS-K89; the administrator's
  decision D189, round GC0's M0; ADR-035's notes of the slice, ADR-011's amendment, ADR-019's
  note). `McpEndpoint >> serveFrom:`, `McpHttp >> serveRound` and an MCP workspace's durable
  session slept 20 ms whenever a round found nothing to do; each now reads its process's event
  count, looks at its inputs and waits for an event or its next deadline, parked in the runtime.
  Every input signals the waiter: a watched queue's or cell's publication (`SharedReference >>
  watchAt:`, `SharedQueue >> watchPuts`, `watchTakes`), a watched settlement (`Future >>
  watchSettlement`), `manytalk mcp`'s line channel; the wait is `Processor
  awaitEventAfter:forMillis:` with `eventCount`. Six new rows, each forbidden in a transaction:
  `sharedWatchCell`, `sharedUnwatchCell`, `processUnwatchAll`, `processEventCount`,
  `processAwaitEvent`, `futureWatch`. Every store of a shared cell's value goes through one
  store function and is announced after its release (`mt_authority::shared::store_value`,
  `watch::published`); a store into a storage nobody watches costs one load of its `STATE` word,
  whose new `WATCHED` bit marks a watched storage. A one-second backstop looks
  at every input without allocating and counts work no signal announced (`missedWakes`, named on
  the Transcript). `serveTasks` scans nothing without a task or an approval, and the approvals only
  once the earliest of their deadlines passed. A quiet image with a workspace open wakes about
  twice a second (37 and 90 times before) and allocates nothing (240 and 306 million words an hour
  before); the replays' median latency falls by 47 to 80 % (TESSERA's sequence 40.0 → 18.3 ms);
  the timed holds find the hot paths' cost within noise.
- **`scripts/check.sh` runs its tail side by side** (slice WS-K85; the profiling round's A1 and
  A3, the administrator's decision D187: no coverage trade). Every test, form, seed, stress
  interval, verify form, limit and lane runs as before, with the same assertions; what changed is
  how they run. After the five lanes the tail runs the test binaries that time themselves alone,
  then the reference executor's suite alone, then everything else side by side: the parallel
  executor's suite and legs, the verifying binary's four runs, and the JIT's gates, the exit
  stress in two shards. A new lane F builds (under `nice`, as lanes L and I do) and runs the
  measuring and test builds' tests in `target/check-features` beside the other lanes, so nothing
  relinks `target/debug/manytalk`, and the step that rebuilt the default binary at the end is gone.
  SIGINT or SIGTERM to the check now stops every process it started, and only those, before it
  ends by that signal: the runs side by side ignore SIGINT, as a script's background commands do.
  The tools' tests run module by module, eight at once (`tools/tool_tests.py`);
  `tools/level0_diff.py workloads` and `rows` take `--jobs N` (the check runs eight), and
  `results` takes `--jit-sum`, a count summed over a suite's shards. `tools/suite_shards.py` plans
  the shards by class from the reference run, and refuses fewer classes than shards. The
  executor's six collector-stress tests, which time nothing, run beside the other binaries
  (`tools/test_binaries.py`'s `SHARED_TESTS`); the rest of that binary still runs alone. The
  default build's test binaries copy the check's one image (`MT_TEST_KERNEL_IMAGE`) where each
  test built its own (WS-PF1 counted about 140 builds of the same bytes per check); the check
  fails if any step changed that image. On the release machine, quiet and warm, with WS-K84's
  profiles (opt-level 1), two checks took 280 and 277 s, where 5011ac04's took 31 min; the tail's
  longest runs are now the verifying binary's collector-stress forms, about two minutes each.

- **The verifying builds' heap and region verifiers cost a fraction of their time, the same
  checks after the same collections** (slice WS-K87; round PF's item D1, D187 (4); ADR-033 G.8 and
  ADR-034 E.4 as amended; test builds only, nothing shipped changes). WS-PF3 found them at 28 to
  29 % of the verifying forms' processor time, serially inside the stop, while the stopped workers
  yielded beside them. The region verifier keeps its bitmaps with its snapshot — built again after
  a re-take (the load, each re-form) or when the outward list or the list of first words is no
  longer the one they were built from — and compares the region with the snapshot 64 words at a
  time; every word is still compared at every check, so that a header changed after the bitmaps
  were built is caught at its own word. The heap verifier walks the objects twice instead of
  keeping a list of every shape. Both verifiers' scans run in parts over the collection's threads
  through the heap's job slot (the stopped workers, the woken copy threads), the fault reported the
  first a scan in order finds. Building the bitmaps from a corrupted list is a fault where WS-FC4's
  bitmaps panicked on an index, passed by their slack to the next 64 words, or let an outward
  entry that is no oop slot (a header, a length word) leave its word unchecked: earlier than and
  at least as strict as the old fault; a region object past the region's top is one of the heap
  verifier. Five seeded defects (`MANYTALK_FROZEN_DEFECT` `cached-word`, `cached-header`,
  `cached-outward`, `cached-two-parts`, `cached-header-outward`) corrupt the region after the
  bitmaps were kept, each caught at the next collection, the lower of two faults in two parts
  named under the parallel executor (`tests/frozen.rs`). Timed at L0, release verifying binaries,
  the base against the slice (`crates/mt-conformance/benches/RESULTS.md`, "WS-K87"): ver-ref
  84.9 s against 66.7 s, ver-15 93.0 s against 72.2 s (system time 360 s against 78 s),
  compact-region 96.2 s against 75.8 s, compact-noregion 107.7 s against 101.4 s, jit-verify
  72.2 s against 51.4 s, every run passing; untimed, the test build's step at opt-level 1 47.9 s
  against 32.8 s.

- **The JIT's code region grows on its misses up to `--jit-code-limit`, flushes dead code at
  once, and otherwise waits for its code to pay for itself** (slice WS-K80; the size audit's F9;
  the administrator's decision D185; ADR-036 A.4 as amended). A working set whose compiled code
  exceeded the 64 MiB budget, called in a cycle, was compiled again at every pass, each full region
  flushed whole: the audit's round robin over 300 000 methods compiled 900 164 times in three
  passes, the JIT slower than the interpreter. The region now reserves its limit's address space —
  `--jit-code-limit <size>` or `MANYTALK_JIT_CODE_LIMIT`, 1 GiB by default, from 16K to 1024G (on
  Windows 4095M, the unwind table's 32-bit offsets) — and starts with 64 MiB usable. A full region
  compiles nothing more — its code runs on, and what it does not hold runs interpreted — and
  decides in a world stop with the census of its code: at least half of it dead (methods the
  collector let go, doits run once), it is flushed at once; otherwise, below its limit, once the
  further activations of methods it refused and the recompilations of methods a payback flush
  took reach an eighth of its compilations since its last flush (one hot refused method activated
  that often is enough), it doubles, nothing moving; otherwise it waits until the steps the
  workers have run since its last flush reach sixteen for each byte of its code, deciding again
  after a step a byte, and is flushed whole. The suite no longer flushes (grown once to 128 MiB,
  19 480 compilations against 22 612); the round robin grows to 256 MiB without a flush (261 770
  compilations against 900 164); 150 000 doits flush 5 times at 64 MiB (87 390 compilations
  against 150 296). Under `MANYTALK_JIT_STRESS=exit` a full region is flushed at once, as before,
  and `MANYTALK_JIT_CODE_BUDGET` stays a test knob of a fixed size: neither grows. Memory: on
  Windows the section is reserved and committed as the region grows, so that its commit charge is
  the region's size (64 MiB at first, at most the limit and 4 KiB) instead of the whole budget
  when made; a grown region keeps its pages after a flush, resident on macOS and committed on
  Windows (returning them is a follow-up); each worker's inline-cache array grows with the code
  compiled, about 32 bytes a kilobyte at the suite's density — 2 MiB at 64 MiB, 32 MiB at 1 GiB,
  for each worker. The Windows half ran on the administrator's Windows machine (WS-K80W): the unit
  tests and the suite with the JIT on pass there — grown twice, to 256 MiB, x86-64's code being
  larger —, at the default, at 16K and at the 4095M ceiling; a page committed through one view is
  committed in the other, and a growth is charged to the system's commit charge by its size, not
  to the process's private bytes (the reservation adds its page tables, about a 256th of it).
  `MANYTALK_JIT_STATS`' line gains the steps counted (`steps`), the lookups and compilations a
  full region deferred (`deferred`), one worker's largest inline-cache array in bytes
  (`ic_bytes`), the region's size (`budget`) and its growths (`grows`); `MANYTALK_JIT_CENSUS`
  (measuring) writes the live and dead code at each decision and flush.

- **Loading classes at run time stays linear at size, and the live compiler looks a global up by
  name** (slice WS-K81; the size audit's F20, for the classes, and F21; ADR-021's notes of the
  slice, ADR-005's note).
  - *A class's subclasses.* Its `SUBCLASSES` Array holds the direct subclasses in link order, then
    nil spare room: a class's publication stores it at the count under the world stop, or moves the
    entries into an Array of twice the count when it is full. Before, each publication copied its
    superclass's whole Array one entry longer. `subclasses`, `allSubclasses` and the class walks
    answer what they did, a saved image holds exact Arrays, and the image format is unchanged.
    Nothing unlinks, as before: a removal and a new version leave the old class linked.
  - *The globals table's insertion* is one search and one shift under the stop. It has no bulk form,
    since each class is bound and announced on its own (ADR-021 C.3).
  - *The live compiler.* `ImageView::global_binding` is a binary search, and compilations, doits,
    their warnings and a class definition's generated method ask the globals table for each name
    they meet (`mt_boot::ImageGlobals`). Before, each copied every global's name.
  - Loading 10 000 classes under `IdentityObject` took 23 s against 62 s in today's image and 62 s
    against 256 s in the application-size one (30 000 classes), with no growth from the first
    thousand to the last. Those are untimed runs on a busy machine; Symbol interning (F8) is now
    three quarters of what remains at that size. A method naming a global compiles in 1.3 ms
    against 3.1 ms there.

- **Level 0's predictor tables follow the image's size** (slice WS-K82; the size audit's F3 to F5;
  ADR-029's notes of the slice, ADR-022 H.2, ADR-028 J.4 and R.1). Each worker kept 1 024 method
  records and 1 024 site records in two-way sets, and the workers shared 4 096 direct-mapped words,
  whatever the image: of 1 000 live candidate methods 42 % kept their lessons on a worker, of 4 000
  under 1 %, and the shared table kept 78 % of 1 000 keys, 9 % of 10 000. The interpreter now counts
  the image's methods when the session opens and gives each worker a record and a site record per
  four methods, and the shared table a word per method, each rounded up to a power of two, at least
  the old sizes and at most 2^18 records and 2^20 words. The sizes are fixed when the session opens:
  an application loaded into the image at run time keeps them, and only a session opened on an image
  that holds it counts its methods. The shared table's sets are two-way: a third key takes the way
  of the lesson worth least, a countdown before a lasting suppression (it always gets in, so a set
  of two lasting lessons gives one up). Today's image (9 884 methods) gets 4 096 records and 16 384
  words, a 300 000-method application 131 072 and 524 288. Measured with the tables' own set
  functions, at 1 000, 4 000 and 10 000 live keys the records keep 91, 43 and 5 % on today's image
  and 100, 99.9 and 98.9 % at application size, the shared words 99.4, 92 and 64 % and 100 % at
  application size. A worker's tables take 96 KiB of records today (24 KiB before), and 80 KiB of
  site records once a site has a lesson; 3 MiB and 2.5 MiB at application size, filled at the
  worker's first use. The shared table is allocated and zero-filled at the first lesson (4 MiB at
  application size, about 0.4 ms untimed, other workers' first lessons waiting on it), so a session
  without the flag has none; each later read or publication passes the allocation's check and reads
  the generation once more, so that a worker 2^14 resets behind neither reads nor publishes a word
  whose stamp a later generation shares. The reset before each test's seed costs the same at every
  size: records carry their predictor's stamp, and shared words 15 bits of the generation (8
  before), so a reset moves a stamp and empties only the method cache's 2 048 summary bytes, and the
  shared words once in 2^14 resets. The method cache names a record by a `u32` (a `u16` before). The
  same image gives the same sizes, so a seed's trace does not move from one run to the next. Over
  today's whole suite the predictor's evictions fall from about 5 800 to 324 under either form, with
  every outcome as before. Level 0 stays advice: a lost lesson costs an attempt, never an answer.

- **The build profiles: the development build optimised at level 1, the release build with thin
  LTO** (slice WS-K84; the administrator's decision D187, round PF). `[profile.dev] opt-level = 1`,
  with debug assertions and overflow checks kept and written out, in place of D64's unoptimised
  debug build: every test binary runs in about 105 s where it took 585, `scripts/check.sh` in
  about 17 minutes where it took 31 (slice WS-PF1), for a clean debug build of 16 s instead of 8
  and an incremental one after an interpreter edit of 4.3 s instead of 1.4. `[profile.release]
  lto = "thin"` on every platform, in place of ADR-027's `lto = false`: measured again at both
  code layouts on the release machine, the administrator's Windows machine and the Linux machine
  (slices WS-PF4 and WS-PF4L), the interpreter runs at 0.95 to 0.97 of the time and the image
  suite at 0.93 to 0.98, no row slower, the clean build 0.97 to 1.01 times as long; fat LTO is not
  used (a transaction row 4 to 9 % slower on two machines, the build 1.5 to 1.6 times), and
  November's Windows reading of fat LTO, 0.76, did not recur (0.95). The release gate's step 5
  holds with it (10.06×, 8.48× and 2.91× against 8×, 7× and 2.5×). `profiling` and `bench`
  inherit thin LTO; `optimised` keeps `lto = false`, written out (`crates/mt-conformance/benches/
  RESULTS.md`, "Thin and fat LTO measured again"; ADR-027's amendment; `docs/development.md`, "The
  build profiles").
- **`docs/architecture.md` is an index of ten parts** (slice WS-D3; the administrator, 2026-12-15),
  one file each in `docs/architecture/`, named by subject: the layers, the object header,
  ownership and authority, processes and the scheduler, **the heap and the collector** (part 5,
  new), transactions, syntax, sources and the image, Level 0, the bootstrap and the corpus, and
  the web tools and MCP. The heap part gathers the shared heap with its collector, the weak
  references and the heap on Windows, which were spread over the processes' part and the platform
  layer, and opens with an overview of the heap's spaces, the one collector and the designs
  parked or Proposed. The paragraphs moved unchanged but for their links and the pointers left
  where they were; the index gives each part's sections and what it holds.
- **Built with rustc 1.100.1** (20ddd0171 2026-11-25), the stable toolchain since 2026-12-17
  (slice WS-T100): `THIRD-PARTY-NOTICES.txt` and its list name it, the crates and their texts
  as under 1.99.1; the code its new lints flag rewritten, the dependencies cargo now calls
  unused dropped or made dev-dependencies, nothing behaving differently.

### Fixed

- **The Processes view's Cancel… is within reach again in a narrow window** (found by 0.8.2's
  release gate, step 4: the browser legs `--cancel-evaluation` and `--cancel` failed on the Mac).
  The two local columns WS-Y4 added, Local words and Local freezes, pushed the processes table's
  Server control column out of a 1 200-pixel window, where no click reached its Cancel… button.
  The local columns now show only where some process has a local domain, that is under
  `--low-latency` (blank without it, as before), and the table scrolls sideways where the window is
  narrower than its columns. The browser assets in the image regenerated (`web/embed.py`).
- **The benches find the release binary under Cargo 1.100** (found by 0.8.2's release gate, step
  5: `family_costs` printed no rows). Cargo 1.100 builds a bench into
  `target/release/build/<package>/<hash>/out/`, not `target/release/deps/`, so the benches'
  `beside_bench` looked for `manytalk` one directory below `target/release/`; it now takes the
  nearest of the five directories above the bench that holds the binary.
- **A collection's helper no longer calls through half a published reference** (slices WS-K98 and
  WS-K99, the review RV-K99; ADR-032 A.3's note of 2026-12-17). The heap's job slot, where a
  collection's leader offers its job — the copy, the compaction, the frozen region's re-form, the
  verifiers' scans — to the stopped workers and the copy threads, held the address of a two-word
  reference on the leader's stack. The source stored both words before the release store that
  published the address, but the compiler moved one: in the heap verifier's build AArch64's
  load/store pair optimizer (LLVM 23.1.1's) merged the second word's store with a later store into
  one store pair after the release store, and a helper that entered between the two crashed (batch
  BC's check, a segmentation fault in the verifying binary's leg with `--gc-compact always` and the
  region off; once in about a hundred runs of WS-K98's stress of the leg on a loaded machine; built
  without that pass, the store comes first). The slot now holds the job's own address and how a
  helper takes part in it as two atomic words, stored that one first by a call that is never
  inlined and stores nothing but the slot's words, after the leader has written its job, so no
  plain store is left beside the release store for the pass to move past it; a helper reads
  nothing of the leader's frame but the job. The shipped builds stored both words in time. One job
  at a time is now enforced: the second word is the slot's claim, taken by a compare-and-swap and
  cleared last at the retract, so two heaps sharing the copy threads never pair one job's address
  with another's entry (a job that finds the slot claimed runs without helpers). `copy_model.rs`
  model-checks the new word with two seeded defects, the entry stored after the address and the
  entry cleared before the retract's wait.
- **`build --project` of an application of 4 000 classes and more** (slice WS-K94; the size
  audit's F22 and F23, found by the design round WS-S0). The boot's walk for the kernel's classes
  tested each class it visited against every application class, O((K + A) × A) steps, and an
  application of 4 000 classes failed the build at the step budget ("Smalltalk bootstrapExcept:
  exhausted the step budget"); it now looks each class up by the name it was defined under in a
  dictionary of the application's classes (`Behavior nameOf:`, so the privileged boot still sends
  an application class nothing), about 305 steps a class. The load step looked each method's
  selector up by a copy and scan of the whole symbol table, O(M × S), and found the live
  compiler's `ScaledDecimal` by a walk of the class table for each method, O(M × C), which every
  compilation at run time paid too: `ImageView::find_symbol` is a binary search of the sorted table
  in place, the globals table's search with it, and `code_classes` takes the class from the
  session's values. An application of 3 000 classes boots in 0.03 s where it took 3.5 s and loads
  in 0.3 s where it took 2.2 s; one of 30 000 classes and 300 000 methods builds in 10.4 s
  (untimed; the size audit, section 6).
  `build` reports the boot's steps (`boot: Smalltalk … done in 0.04 s, 1474837 steps`). Forced by
  `an_application_of_4000_classes_builds` and a count of the boot's steps at A, 2A and 4A classes
  (`manytalk/tests/project.rs`) and of the keys a table's search reads (`mt-boot`'s inspect tests).
- **A process's fatal VM error is reported, no longer dropped** (slice WS-K96; found by WS-K95,
  on 0.8.1 too; ADR-011 A.1's "settle; report"). A process other than the one the command runs —
  a Task, a `future`, a scope's fork, an invocation of a structured operation, an actor's turn —
  that met a fatal VM error, such as running out of memory outside a lease under `--heap-fixed`,
  settled `Failed` with the minimal `VmFault` and nothing reached standard error: an unhandled
  `ZeroDivide` in a Task printed its report, a Task out of memory nothing, and a program waiting
  for it spun with no sign of why. Its settlement now reports one line through the session's
  reporter, where an unhandled exception's report goes — standard error under `run`, the
  `Transcript` service under `serve` and `mcp`, the test's quiet record under `test` —, in every
  executor, the JIT on or off:
  `fatal interpreter error in process 7 (a Task): allocation failed: out of memory: 8000002 words
  requested, semispace capacity 4194304 words` — the pid, the process's name when it has one,
  what it is (`a Task`, `a Future`, `a fork of a TaskScope`, `an invocation of a structured
  operation`, `a turn of actor 'hog' for #makeRoomAtLast:`, `the init turn of actor …`) and the
  error as the command's own line gives it. The main process's line, `manytalk run: fatal
  interpreter error: …`, is unchanged and still the only one for it.
- **A panic of a world stop's leader ends the process at once** (slice WS-K88; found on the
  administrator's Linux machine). A panic between a round's open and its close — a verifier's
  fault after a collection, a quiescence round's work — unwound the leader while the other
  workers waited for a release it would never give, and the session's drop then joined them for
  ever: every seeded defect of the region verifier at 4, 15 and 127 workers was named and the
  process hung. Where the JIT compiles (macOS on arm64, Windows on x86-64) the same panic aborted
  only because the doit's collection ran through a JIT helper's send, an `extern "C"` function
  that cannot unwind; with `--jit off` the Mac hung as Linux did. Now, with another worker
  stopped, the leader's panic ends the process in every build, its message printed first and one
  line naming the stop and the workers it held (`mt-heap: worker 0 panicked inside a
  collection's round, 3 other workers stopped: …`); a `Heap::stop_world` unwound by a panic
  likewise. A leader alone (the reference executor) unwinds as before. The heap's unit test aborts
  three stops in child processes; the region's two-faults test runs under the JIT and without it,
  each run held to a minute.
- **`scripts/check.sh` on Windows and under a signal to a lane** (slice WS-K88). Lane P's tool
  tests named their temporary directory relative to the checkout, which no relative path reaches
  on another drive (the administrator's machine keeps its temporary files there): it is named by
  its absolute path. The stage gates' step-runner harness started `python3`, an app execution
  alias there that failed to start now and then under lane P's load (bash's exit 126): it starts
  this interpreter, as a gate's Windows branch does. The interrupt's trap read the check's
  processes with `ps -A -o`, which Git Bash's `ps` lacks, and its view holds few of them (6 of 68):
  on Windows it now stops the Windows process tree below the check's shell and its runs' shells
  (`tools/proctree.py --stop-below`, each process id held to the creation times that tie it to its
  holder, since Windows reuses ids, a run's from its own start to its own end, recorded as it starts
  and as it exits). On POSIX each
  run side by side starts in a process group of
  its own, and the trap — on SIGINT, SIGTERM and now SIGHUP, a terminal's hangup, alike —
  takes every member of those groups with the shell's descendants, so a lane subshell ended at once
  by a TERM no longer leaves its cargo, test binary and manytalk running; its SIGKILL follows its
  SIGTERM within 2 s by the shell's clock, well before the release gate's limiter's SIGKILL to the
  check's group at 5 s.
- **Three tests that failed on the x86-64 machines without a defect** (slice WS-K88).
  `run.rs`'s count-up test ends its 32 MiB ceiling's run at `#memory` whatever two threads did
  against one: V₀ fixed by a test knob, `MANYTALK_COUNT_UP_BREAK_EVEN`, so no sweep runs (at
  `opt-level` 1 beside the binary's other tests the sweep found no break-even on the Windows
  machine, 1 run in 3, and `#noBreakEven` came first, as D.4's order has it). The run-chain tests
  fail an overloaded machine as overloaded, with the tally and each slide's count, and name a seat
  never side by side a missing helper only where the other seats were side by side together in at
  least half the slides (beside 128 busy processes on the Linux machine, "the seats [3] were never
  side by side" 5 times in 5). And the stage gates' step-runner test (above).

- **Two tests whose bounds assumed an unoptimised debug build** (slice WS-K84, for D187's level
  1). The supervisor's `a_signal_after_the_end_of_the_input_lets_a_working_child_finish` queued
  sixty saves to outlast the signal's six seconds; at level 1 they were all answered first. It now
  times sixteen saves one at a time (thirty-two where their times differ by half or more) and
  queues twice what the signal's wait and the progress limit need at the fastest save's time,
  at least sixty, so that a load that falls after the probes leaves the queue long enough, and at
  most half the test's patience at the slowest; when a load falls all the same between the
  probes and the queue, the attempt whose queue was short is not judged and a second, sized from
  the rate the first ran at, is; twenty a class at most over the example's four
  classes and as many more as it defines: a save's time grows with its class's methods (about
  50 ms at none to 430 ms at 260 in one class at level 1), and over four classes a quiet run's 804
  saves had kept the child 112 s past its signal, against a patience of 180. And the sliding
  compaction's shadow tests held a slide's run chain to n ÷ T + k + 64 for T copy threads, which
  presumes all T run side by side: on a busy machine at level 1 a stopped thread misses the
  shorter slide (the run 770 against 597 under 45 % load, up to 3 842 under 97 %). The test builds
  now read each thread's stalls and its time a region at the slide. A slide whose T threads were
  side by side, none stalled past k ÷ 2 regions, and slid alike (the fastest's share at their
  rates at most n ÷ T + k ÷ 2) is held to n ÷ T + k + 64 as before; a test slides again for up to
  10 s for one and until every thread was side by side once, and fails unless some slide in that
  time ran within the bound. Slides excused as stalls are not held — a defect that shows only
  there passes —, and each test prints a tally of its slides, those held and those excused past
  the bound. With two of the
  release machine's 16 processors kept busy, a slide at 15 threads had all 15 side by side at
  under 1 % of slides, and ran within the bound at all but one of 1 308. A new test seeds the
  review's defect M1, one buffer for four threads and for fifteen, and shows every slide past the
  bound (2 119 regions or more in 861 readings, quiet and loaded). The three run one at a time,
  and the release gate runs them alone, after its lanes.
- **A test that passed by a lucky hash order** (WS-K83).
  `McpEndpointTest>>testARetryWhoseArgumentsComeInAnotherOrderIsTheSameCall`'s precondition, that
  its two argument orders render as two texts, held only where two String keys collide in a
  `Dictionary`'s table, under 7 of 64 salts. The retry's order is now chosen from the hashes the
  test meets — the swap, else every member reversed, which renders otherwise wherever two collide
  —, with the class comment a sixth member.

- **Two tests that failed now and then, found by 0.8.1's release gate.** `browser_check.py --attempts`'
  stubbed renderings of the processes view wait for its last refresh: a refresh the view started
  meanwhile (an activity event's, or its timer's) superseded the script's own, and the script read
  a table that was not there (2 of 5 runs; the leg waived for 0.8.1 alone, D183). And
  `ActorTest>>testTurnParkedOnARequestKeepsExclusion` waits for busy's init turn to end before it
  compares the wait chain's target turn with busy's active turn: a message's turn has its pid from
  its acceptance on, so asker's turn could park while busy's init turn still ran (1 of 8 soaks of
  `ActorTest` under `--parallel --level0=broad`).
- **`manytalk test` takes a failure beside a turn a passing test left queued for a knock-on**
  (slice WS-K79; the size audit's F19). The runner recorded only each actor's active turn. A
  passing test that ended while its actor's init turn still ran left the turn of the message it
  sent queued behind it, unrecorded. When that turn then held a later test to its limit, the
  failure counted as the later test's own: `what_a_test_leaves_never_reaches_the_next` under load,
  in 0.8.1's first check after its release. A turn an actor accepted after the test began, active
  or queued, is now a leftover turn, counted one by one in `leftover turns: …` and
  `leftover_turns`. An actor's turns are named as one entry however many messages wait (`an active
  turn and 3 queued turns of 'A' (processes 42 to 47)`), and they stay a knock-on suspect until the
  last of them has run (ADR-022's amendment of the slice). A new probe test forces the state under
  every executor, with a thousand queued messages and a passing test between. Twelve copies
  of the test side by side failed 38 of 222 runs before and none of 163 after. The test also
  accepts its knock-on's first run ending at the step budget's cap of every step, which a spinning
  turn can reach before the time limit under load.
- **The region retirement's count no longer overflows beside a forced batch** (slice WS-K79). A
  batch due at a worker's scheduling decision while a forced batch ran alone computed its count's
  `n + 1` before it was refused, on `usize::MAX`: a panic in a debug build, a value wrapped and
  thrown away in a release build, so 0.8.1 is unaffected (since 49d9a9a6; seen in a review under
  4 workers). The count is now raised only when the batch may run, and a unit test runs a batch
  beside an exclusive one. The same eager form in the collector's phase words cannot overflow: a
  phase counts at most 4 096 busy threads in its low 16 bits, so the word is never all ones.

### Known limits

- **The §34.4 checks bind with the JIT off, D38's at 2.5× for the 0.8 series** (D172, still in
  force; D198): the JIT-on readings stand beside them as data; 0.9.0 decides the arm again.
- **The §34.4 baseline is 0.8.0's** (D182, kept by D198): the release gate's step 5 reran the three
  checks, G.5, Q.2 and D38's row with the JIT off, on 0.8.2's tree, the cost categories not
  measured again; 0.9.0 measures the whole baseline again.
- **Two tests of `check.sh`'s interrupt handling fail on Windows** (D202; found by 0.8.2's Windows
  release gate, step 7): `tools/tests/test_check_interrupt.py` hands its bash program, 9 121
  characters since WS-K88's last commit, to `bash -c` as one argument, which Git Bash's runtime cuts
  at 8 186 characters, so bash exits 2 before the lanes start. `check.sh`'s trap itself works on
  Windows (both tests pass with the program run from a file); the test's fix lands after the tag.
- **The young space is an experiment** (`--low-latency`, off by default; ADR-037):
  - Level 0 with the switch is refused, either form, in either order;
  - its costs with the switch on, after WS-Y7 (on over off under the JIT, two layouts): a store
    through `at:put:` 1.024 and 1.016, a compiled instance-variable store 1.046, `basicNew` 1.038
    and 1.015, `new:` 1.013 and 1.006, an actor's turn 1.077 and 1.066; WS-Y6 read the suite's wall
    2.7 to 3.2 % slower under the reference executor and 7.4 % under the parallel one with the JIT;
  - Float and LargeInteger boxes are allocated global under the switch; a compaction evacuates
    the local spaces serially, on the leader; a worker's local pages are not given back on Windows.
- **Out of memory in a process** (D199; WS-K96): a one-way actor turn that fills the heap through
  its own frames reports its line, but its reporter gets no `ResourceExhausted`; a transactional
  operation's member out of memory in a retried transaction is not forced by a test. The main
  process's out of memory ends the program, as before. No almost-out-of-memory signal yet
  (ADR-032 E.11, accepted by D200, built after 0.8.2).
- **The idle trigger has its effect only on an image that does not poll** (WS-K92, WS-K89): a
  browser tab's session (every 20 ms), an MCP HTTP exchange in flight and `SharedQueue`'s yielding
  `next` and `nextPut:` still poll; its pauses are not yet read on a quiet machine against its
  100 ms bound (one untimed idle copy took 110 ms against 84 predicted).
- **The JIT's growing region** (WS-K80; D185): a grown region keeps its pages after a flush
  (resident on macOS, committed on Windows), each worker's inline-cache array growing with the code
  (about 32 MiB at 1 GiB); a stale census can let a region grow where a flush would have done,
  bounded by the limit.
- **Level 0's tables are sized when the session opens** (WS-K82): an application loaded into the
  image later keeps the start-time sizes.
- **`manytalk test --jobs N --parallel`**: each session takes the default workers (127 on a
  128-thread machine).
- **The size audit's remaining findings** (D179): the selector index is still not kept from change
  notifications (F16's second half; a walk that meets an edit ends inexact); a method's
  installation still scans its class's selectors (F20's rest); a doit's boundary warnings walk
  every class and method (F24, each `run --eval` and MCP evaluation); at 0.9.0 Symbol interning
  (F8) and hashed method dictionaries (F6), image format 2 (ADR-038, ADR-039, accepted by D201).
- 0.8.1's limits that still hold, as they were: a parallel callback costs more with the JIT; the
  JIT's longer quantum; a deep copy into a shared region raises `BoundaryViolation`; a copy that
  reads a shared object behaves as a transaction; rebinding a global the runtime looks up by name
  stops the VM; and 0.8.0's that 0.8.1 kept. 0.8.1's limits on the JIT's code budget (F9), loading
  classes and the live compiler's global lookups at run time (F20's classes, F21) and Level 0's
  tables (F3 to F5) are lifted.

## [0.8.1] - 2026-12-09

ManyTalk 0.8.1, a patch release of the 0.8 series (the administrator's decision D181): main since
0.8.0, below. Under the parallel executor the JIT's quantum is about as long in time as the
interpreter's (slices WS-J6 and WS-J6b), and the JIT-on arm meets the three §34.4 checks, which
still bind with the JIT off (D172): G.5 9.15× against 8×, Q.2 8.60× against 7× and D38's row 3.43×
against 2.5× in WS-P15's column on main. Round L's first library slices (D174 to D176) bring the
library audit's L1a and L1c protocol — objects, reflection, exceptions, numbers, collections,
strings and streams —, `ScaledDecimal` and its literal (`1.50s2`; the specification's §1.8.4
revised), `Random`, `Point`, `Bag`, `SortedCollection` and `Stack`. `copy` and `deepCopy` read a
shared object's state in one moment, and `deepCopy` copies what the caller may read into the
region its result goes to (D178, D180). The size audit's fixes (WS-K70's findings; slices WS-K69,
WS-K71, WS-K74 and WS-K76 to WS-K78; D179) keep Level 0's predictor, a transaction's read set and
undo log, the globals' lookups and walks, the test runner and the Tonel reader correct and linear
at application size (30 000 classes). The JIT, Level 0's two forms and the collector are 0.8.0's.
For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime
layout 10 as in 0.8.0. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the
archives `manytalk-0.8.1-macos-arm64.tar.gz` and `manytalk-0.8.1-windows-x86_64.zip`, which
replace 0.8.0's as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows),
`kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents,
each with its SHA-256 beside it.

### Added

- **The everyday object, reflection, exception and number protocol of the library audit's L1a
  table** (slice WS-L1a; D174). `Object`: `assert:`, `assert:description:` (signalling the new
  `AssertionFailure`, an `Error`), `deepCopy`, `instVarNamed:`, `instVarNamed:put:`, `isFloat`,
  `isDictionary`, `isEmptyOrNil`, `ifNotNil:ifNil:`, `displayNl`, `printStringLimitedTo:`.
  `Behavior`: `allSuperclasses`, `instVarNames`, `allInstVarNames`, `instSize`, `allSelectors`,
  `whichClassIncludesSelector:`, `sourceCodeAt:`, `classVarNames`, `theNonMetaClass` (class
  metadata, §28.4). `BlockClosure >> argumentCount` and `assert`, `Character >> isAlphaNumeric`.
  `Exception`: `tag`, `tag:`, `isNested`, `resignalAs:`. `Number`: `asFloatD`, `asFloatE`,
  `asFloatQ`, `asFraction` (exact for a `Float`), `raisedToInteger:`, `reciprocal`, `roundTo:`,
  `truncateTo:`, `**`, `log`, `log:`, `floorLog:` (exact), `printShowingDecimalPlaces:`,
  `degreesToRadians`, `radiansToDegrees`, `readFrom:` (a numeric literal from a string or a read
  stream). `Integer`: `numerator`, `denominator`, `allMask:`, `anyMask:`, `noMask:`, `bitAt:put:`,
  `highBit`, `isPrime`, `atRandom`, `<<`, `>>`, `printStringRadix:` (`'16rFF'`, D174 (2)),
  `printOn:base:showRadix:`, `printPaddedWith:to:`, `printStringHex`. `Float`: `tan`, `arcSin`,
  `arcCos`, `log`, and on the class side binary64's characterization (`radix`, `precision`,
  `emax`, `emin`, `denormalized`, `epsilon`, `fmax`, `fmin`, `fminNormalized`,
  `fminDenormalized`). `deepCopy` (D174 (3), as D180 amends it: slice WS-K75, in "Changed")
  copies the receiver and each object of a region it reaches, once each, keeping sharing and
  cycles, and answers values, read-only objects, classes and the protocol objects as themselves;
  it asks the new primitive `objectIsInRegion`, and `isNested` the new primitive
  `exceptionEnclosingSelectors` (both transactional). The hashed collections, `WeakIdentitySet`
  and `WeakIdentityKeyDictionary` among them, deep-copy by adding the copies of their members
  afresh, so that a lookup finds a copied key, whose hash is its own. `resignalAs:` unwinds to
  the signal environment, running the `ensure:` blocks between, and signals the replacement
  there, where the handler that was active is armed again (the new primitive
  `exceptionResumeEvaluating`). `tag:` is undone by an abort and refused (`InvalidArgument`) by
  `TransactionFailure`, `IndependentFailure` and `CodeChangeRefused`, which answer a tag of
  their own. `Exception >> signalerText` answers the text the signaller gave, or nil: the
  package manager's refusals and the tool session's failure texts read it, so that their texts
  stay as they were when `description` changed (`CompileError` and `VerifyError` answer nil).
- **`Random`** (`Kernel-Numbers`; D174 (4)): xoshiro128** with fmix32 seeding, every step in
  SmallInteger arithmetic, so that `Random seed: 42` draws the same on every platform and under
  both executors (a golden test holds its first values); `next`, `nextInt:`, `next:`, `seed:`.
  A generator is an owned object whose draws an aborted attempt rolls back; `Random new` seeds
  from the operating system's entropy through the `entropyBytes` primitive, which `Random`
  binds itself (`Random class >> entropyBytes:`, a row of `corpus/PRIMITIVES.md`), and is
  refused inside a transaction.
  `SequenceableCollection` and `ValueSequence` `atRandom` and `shuffled`, and `Integer >>
  atRandom`, draw from the process's default generator, made at its first use: from the run's
  seed in the process that runs a test (a `runCase` on its stack), from entropy otherwise. A
  process the test forks seeds its own
  default from entropy at its first use, so that its first `atRandom` inside a transaction is
  refused: seed it first (`Random seedDefault:`).
- **`Point`** (`Kernel-Values`; D174 (7)): a value class made by `Number >> @` (`3@4`), equal and
  hashed by its coordinates, with `+ - * /`, `dist:` and the printString `3@4`.
- **`ScaledDecimal` and its literal** (`Kernel-Numbers`; slice WS-L1a2; the administrator's
  decisions D175 and D176): ANSI's `<scaledDecimal>`, an exact rational in lowest terms with a
  scale, the number of fraction digits it prints, and a fourth representation of the baseline
  numeric domain (§1.8.4): equal, hashed and ordered by its exact value whatever its scale, so `0s2
  = 0`, `1.5s1 = (3/2)`, `1.5s1 = 1.5` and `1.5s1 = 1.50s2` with equal hashes, a `Set` given `0`,
  `0s2` and `0.0` holds one member, and `1.5s1 < 2`; `1.5s1 == (3/2)` is false and `1.5s1
  printString` is `'1.5s1'`. The literals `1.50s2`, `1s2`, `-3.25s2`, `3s` and `1.25s` compile on
  both compilers and read with `Number readFrom:`; a literal's scale is the greater of the written
  one and its fraction digits, ManyTalk's choice (D176) so that every literal's printString reads
  back (`1.5s0` has the scale 1, `3.14159s2` the scale 5). A scale is at most 1000 (the
  specification asks for a bound of at least 1000): a literal written with a radix or with a greater
  scale is refused, and so are a constructor's and `asScaledDecimal:`'s; a completed one a crafted
  image holds is no number and prints its fields. No literal has both a scale and an exponent:
  `1.5e2s2` is the Float `1.5e2` sent the unary message `s2`, as in ANSI's grammar and Pharo. The
  value is the exact fraction and the scale governs printing only (D176): arithmetic is exact and
  keeps the larger scale; an `Integer` or a `Fraction` takes the scale of the `ScaledDecimal`, a
  `Float` makes the result a `Float`; `Number >> asScaledDecimal:` keeps the exact value; printing
  rounds a half away from zero to the scale, in base 10 only. So `(1/3 asScaledDecimal: 2) = 0.33s2`
  and `(0.1 asScaledDecimal: 2) = 0.10s2` are false though each pair prints the same, a hashed
  collection can hold keys that print alike, the printString of a value finer than its scale does
  not read back equal, and `roundTo:` gives the value exact at the scale. A `ScaledDecimal` is a
  `#scalar` in escape schemas and export projections. The disassemblers print a literal with the
  fewest fraction digits that hold it (`1.5s2`). No runtime layout changed: a loaded image finds the
  class by class, the one besides the other numeric ones whose descriptor declares `#numeric`,
  whatever global names it, and refuses an image with two; `mt-values` reads it as
  `Number::ScaledDecimal`.
- **`Bag`, `SortedCollection` and `Stack`** (`Kernel-Collections`; slice WS-L1c, D168, compatibility
  row 19): owned identity collections, whose updates an aborted attempt rolls back. `Bag` is ANSI's
  `<Bag>` and its factory, counting occurrences by `=` and `hash`, equal elements as occurrences
  of the first added (`add:withOccurrences:`, `occurrencesOf:`, one occurrence removed at a
  time, `collect:` a `Bag`). `SortedCollection` is
  ANSI's, a subclass of `OrderedCollection` kept in its sort block's order (`<=` by default): `add:`
  inserts by a binary search after the elements the block lets precede it, so equal elements keep
  their adding order; `sortBlock:` re-sorts; `at:put:`, `addFirst:`, `addLast:` and every
  positional add are refused; `select:`, `copyFrom:to:`, `,` and the `copyReplace…` refinements
  answer a `SortedCollection` with the same block, `collect:` and `reverse` an
  `OrderedCollection`. `Stack` is Pharo's: `push:`, `pop`, `top`, `do:` from the top down.
- **The everyday collection, string and stream protocol of the library audit's L1c table** (slice
  WS-L1c; D174). `Collection`, and `ValueSequence` for the values: `ifEmpty:`, `ifNotEmpty:`,
  `ifEmpty:ifNotEmpty:`, `isNotEmpty`, `includesAll:`, `includesAny:`, `detect:ifFound:(ifNone:)`,
  `collect:thenSelect:`, `select:thenCollect:`, `flatCollect:`, `flattened`, `groupedBy:`, `fold:`,
  `reduce:`, `sum`, `sum:`, `detectSum:`, `max`, `min`, `detectMax:`, `detectMin:`, `average`,
  `difference:`, `intersection:`, `union:`, `asBag`, `asByteArray`, `asSortedCollection(:)`,
  `asDictionary`, `rehash`, `with:with:with:with:`; on the values also `occurrencesOf:`,
  `anyOne`, `sorted`, `sorted:` (a sequence of the species: `'hello' sorted` is `'ehllo'`).
  `SequenceableCollection` and `ValueSequence`: ANSI's `at:ifAbsent:`, `after:`, `before:`,
  `findFirst:`, `findLast:`, `from:to:do:`, `from:to:keysAndValuesDo:`, `indexOf:ifAbsent:`,
  `indexOfSubCollection:startingAt:(ifAbsent:)`, `copyReplaceAll:with:`,
  `copyReplaceFrom:to:with:`, `copyReplaceFrom:to:withObject:`, `copyReplacing:withObject:`,
  `copyWithout:`, `reverse`, `with:do:`, and Pharo's `withIndexDo:`, `withIndexCollect:`,
  `collectWithIndex:`, `pairsDo:`, `first:`, `last:`, `allButFirst:`, `allButLast:`, `copyUpTo:`,
  `copyAfter:`, `copyUpToLast:`, `copyAfterLast:`, `copyReplacing:with:`; on `Array` and
  `OrderedCollection` `atAll:put:`, `atAllPut:`, `replaceFrom:to:with:`,
  `replaceFrom:to:withObject:`. `OrderedCollection`: `add:after:`, `add:afterIndex:`,
  `add:before:`, `addAll:after:`, `addAll:afterIndex:`, `addAll:before:`, `addAll:beforeIndex:`,
  `addAllFirst:`, `addAllLast:` (each insertion moves the elements after it once),
  `removeAtIndex:`, `removeFirst:`, `removeLast:`. `Dictionary`: `keyAtValue:`, `removeAllKeys:`,
  `removeAllKeys:ifAbsent:`, `at:ifPresent:ifAbsent:`, `keysSortedSafely`, `keysAndValuesRemove:`,
  `newFrom:`; a dictionary's `flatCollect:`, `groupedBy:` and `union:` work on its values and
  answer Arrays, while `intersection:` and `difference:` filter its entries by their values and
  answer dictionaries, as `select:` and `reject:` do (`WeakIdentityKeyDictionary`'s too).
  `String`: `between:and:`, `max:`, `min:`, `subStrings:`, `subStrings`, `lines`,
  `tokensBasedOn:`, `trimBoth`, `trimSeparators`, `includesSubstring:caseSensitive:`,
  `startsWith:`, `format:` (`{1}`, `{name}`), `join:`, `capitalized`, `match:` (`*` and `#`,
  ignoring case), `padLeftTo:`, `writeStream`; `String class >> lf`, `crlf`, `with:with:` to
  `with:with:with:with:`, `new:withAll:` (also `Array`'s), `streamContents:`; `ByteArray class >>
  with:` to `with:with:with:with:`. Streams: `Stream >> nextLine`, `nextMatchFor:`, `skipTo:`,
  `upToAll:`; `PositionableStream >> close`; `WriteStream >> flush`, `lf`, `space:`, `tab:` (and
  `StringBuilder`'s); `WriteStream class >> with:` and `ReadWriteStream class >> with:` (writing
  after the sequence's elements); `TranscriptStream >> endEntry`. ASCII case and separators until
  M10 (D168).
- **Text write streams over strings answer a `StringBuilder`** (D174 (6); slice WS-L1c):
  `WriteStream on: String new`, `WriteStream with: 'abc'` (seeded), `String new writeStream` and
  `String class >> streamContents:` give a builder, whose `contents` is the finished `String`;
  `WriteStream on:` a builder answers it emptied. `ReadWriteStream on:` and `with:` a `String`
  answer a `TextReadWriteStream`, an owned stream over the characters that reads back as Pharo's
  does (the seed kept, `reset` reading from the start, `contents`, `upTo:` and `upToEnd` Strings),
  and refuse a `StringBuilder`, which does not read back, with `InvalidArgument`.
- Compatibility rows 42 to 49 (the audit's P3 to P10); rows 10 and 12 now `kernel`.
- `docs/library-audit.md`, round L's audit (slice WS-L0; D168): the corpus against the public ANSI
  draft's protocols, selector by selector — 522 entries of 93 protocols, 291 present, 20 different
  and 211 missing —, and against 245 everyday selectors of Pharo 12 and VisualWorks 7.x — 97
  present, 5 different, 143 missing —; the defects met on the way (among them a non-resumable
  `ZeroDivide`, `//` and `rem:` by a float zero raising a plain `Error`, and
  `WriteStream on: StringBuilder new` failing); the exact scope of slices L1 (in two parts, L1a
  then L1c), L1b, L3, L4, L5 and L6; eight decisions for the administrator before L1, each with a
  recommendation; ten proposed compatibility rows.
- `docs/size-sensitivity-audit.md`, the size-sensitivity audit (slice WS-K70), after WS-K69's
  failure at exactly 654 classes: every hashed table, hard limit, size-driven threshold, order and
  seed read for how the corpus's size and layout change what runs. Twenty-one findings, among them
  the read set's dedup filter that exhausts a family member re-reading two colliding locations
  (F1, the subject of slice WS-K71), the test runner's leftovers failing later tests (F19),
  today's suite already overflowing the JIT's 64 MiB code budget once, quadratic global walks,
  Symbol interning and run-time class loading, and the Tonel parser quadratic in a class file's
  size. Also the headroom of every limit and table at Pharo size (10 000 classes, 150 000
  methods) and at application size (30 000 classes, 300 000 methods); the forcing tests and runs
  (`manytalk build --salt 348` brings WS-K69's deadlock back before its fix); proposed fix
  slices. `tools/size_sweep.py` builds and runs the sweep's images.
- **The JIT column on main** (slice WS-P15; D164 (8), D171, D172), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s section "The JIT column on main (`3c1bf8b0`)": main's
  JIT-on arm, the binary's default, at both code layouts over every command 0.8.0's baseline read
  in two arms, beside 0.8.0's JIT off and JIT on, per iteration where the bench sizes its bodies.
  Not a baseline. The three checks on the JIT-on arm: G.5 9.15× against 8× (0.8.0's JIT on 7.20×),
  Q.2 8.60× against 7×, D38's row 3.43× against 2.5×; 32 of 720 times and rates above 1.05 at both
  layouts, among them J3b3's two inside-attempt rows, WS-K71's exact index. The rows read once in
  0.8.0 that a change since could move were read again. Measured on the night of 2026-12-08 under
  D55's quiet rule.

### Changed

- **The specification admits scaled decimals to the baseline numeric domain** (§1.8.4, a compatible
  revision under §1.8.3, made on 2026-12-08; D175): integers, fractions and floating-point values
  keep their equality, hashes and order, and a scaled decimal compares with each of them by its
  exact value, its scale, from 0 to an implementation-defined bound of at least 1000 (ManyTalk's is
  1000), belonging to the representation, so that a number has one scaled-decimal representation for
  each scale. Three conformance rows, F-34.3-231 to F-34.3-233: equality whatever the scale, equal
  numbers of all four kinds hashing alike, and the total order across kinds.
- **The parallel executor's quantum is longer in steps under the JIT, and about the same in time for
  code the JIT speeds up** (ADR-036 B.3 as amended, ADR-018 G.4, ADR-011 A.2, ADR-020 E.3; slices
  WS-J6 and WS-J6b). While a session's JIT is on, the quantum is 8 times the scheduler's 1 024
  steps. Inside a transaction's attempt it runs as 8 parts of 1 024 steps (slice WS-J6b), so that a
  transaction's members still check for a doomed transaction, and for their turn, every 1 024 steps,
  while they pass through the scheduler only every 8 192 (WS-J6 had kept 1 024 there); a member
  waiting outside its attempt, which may begin a new one, runs those parts too. The reference
  executor, `--jit off` and Level 0 keep 1 024. The number of steps a process runs on its worker
  before it returns to the scheduler's loop (timers, a host's deadline) is unchanged. Compiled code
  counts the interpreter's steps but runs about ten times as many a µs (about 18 on x86-64), so a
  quantum of 1 024 steps lasted a tenth of an interpreted one. A `parallelCollect:` invocation of
  10 µs then passed through the scheduler 13 times with the JIT against once without, on shared
  queues and locks whose cost grows with the workers. That was 0.8.0's known limit: G.5's 10 µs
  bodies read 7.20× with the JIT against 10.19× without. Now such an invocation passes through the
  scheduler as often in both arms. The same time holds only for code the JIT speeds up about 8 times
  or more: under `--jit on`, code that runs interpreted (a method not yet compiled, or refused), is
  bound by calls into the runtime, or runs compiled inside an attempt (2 to 3 times faster there)
  gets a quantum up to 8 times longer in time: at worst about 58–75 µs against 7.3 µs for
  interpreted code outside an attempt, and longer for interpreted code inside one, whose steps cost
  more. Other processes are still served (§27.2 promises eventual service only), and the time until
  a collection or a cancellation reaches a running process is unchanged. The steps a process counts,
  its answers and every step budget below the quantum are unchanged. Measured: G.5's 10 µs bodies at
  15 workers with the JIT on read 10.06× and 9.92× on the release machine (two layouts; 0.8.0's code
  7.39× and 7.14×) and 10.56× on the administrator's Windows machine (6.10×); with the JIT off
  nothing moved. With WS-J6b, G.5's operation inside a transaction (window 16) ran in 0.69 to 0.92
  of WS-J6's time per iteration at 1 and 8 workers, every other row with the JIT on within 1.05
  (RESULTS.md). The fixed cost of an entry into compiled code and of a call back into the runtime
  (about 0.1 µs a callback) is unchanged; ADR-036's notes of the slice name its three remaining
  levers.

- **`ZeroDivide` is resumable** (slice WS-L1a), as ANSI's `<ZeroDivide>` and Pharo's: a handler
  may `resume:` the division with a value. Level 0 is unchanged: a signal ends a speculative
  attempt whatever `isResumable` answers (§25.4), and the handler runs outside it.
- **`Exception >> description` answers the signaller's text** (slice WS-L1a), read from the
  field, else the class's name; `ZeroDivide`, `KeyNotFound`, `SubscriptOutOfBounds` and
  `MessageNotUnderstood` answer their own text only when the signaller gave none. An HTTP
  500's body stays the error's class name, never its text, which may tell internal detail.
- **`RuntimeDiagnostics seed` answers a LargeInteger for a `--seed` of 2^62 or more** (slice
  WS-L1a; `schedulerSeed`), where it failed, and with it the seeding of every test.

- **`Dictionary >> collect:` answers a dictionary with the same keys** (D174 (5); slice WS-L1c), as
  ANSI's and Pharo's; it answered an `OrderedCollection` of the results, which `values collect:`
  answers now.
- **`String >> ,` costs a constant number of steps, `ByteArray >> ,` 16 a byte** (slice WS-K68 in
  WS-L1c). Two strings join through the builder's primitives: 64 interpreter steps for 100 000
  and 3 characters, where `ValueSequence >> ,` took 10 540 147 (105.4 a character, through an
  `OrderedCollection` and a second builder). Two byte arrays join through a `ByteBuffer` of the
  joint size: 1 600 144 steps for 100 003 bytes (16.0 a byte), where they took 11 840 192
  (118.4); a constant cost waits for TESSERA's ByteBuffer copy primitives. An empty side answers
  the other (a `String` for a `Symbol`). Step counts of the interpreter's statistics build, not
  timed.
- **`SharedDictionary >> collect:` answers an owned dictionary with the same keys** (slice WS-L1c),
  as `Dictionary >> collect:` does; it answered an `OrderedCollection` of the results.
- **A project's extension of a kernel collection named like one of L1c's selectors is now an
  override** (slice WS-L1c): `sum`, `max`, `detectMax:`, `ifEmpty:`, `ifNotEmpty:`,
  `copyReplaceAll:with:`, `join:`, `format:`, `lines` and the rest of the audit's L1c table are
  the kernel's, so `save_method` refuses an extension of that name, which the converting skill
  once suggested writing, as it refuses every override of a kernel method: delete it and use the
  kernel's.
- `docs/compatibility-plan.md`: row 19 names `SortedCollection`, `asSortedCollection` and
  `asSortedCollection:` the kernel's since slice WS-L1c (D168), in-place `sort:` staying the
  parcel's; rows 1 and 14 follow slice WS-L1c; the plan links the library audit.
- `copy`, `shallowCopy` and `deepCopy` state when a copy is consistent (the administrator,
  2026-12-08): the caller's own objects cannot change while they are copied, but a region-0 or
  shared region's object is read slot by slot, so outside a transaction `shallowCopy` alone may mix
  two states (a collection's count from one, its elements from another), and inside `Transaction
  atomic:` it is one consistent view — where `copy` and `deepCopy` make such an object's copy since
  slice WS-K72 (the next entry). Since slice WS-K75 (D180) `deepCopy` copies every object of a
  region it reaches, the whole graph read in one moment, and the comments of `deepCopy` and `copy`
  state that rule.
- **`copy` and `deepCopy` of a shared object are consistent** (slice WS-K72; the administrator's
  decision D178). A region-0 or shared region's object, which another execution may write, is copied
  inside `Transaction atomic:` (`IdentityObject >> atomicCopy`): its slots and the array its
  `postCopy` copies are one state, a commit between two of the reads runs the copy again, and inside
  the caller's transaction the copy is part of it. Before, a copy made outside a transaction could
  take a collection's count or indices from one commit and its array from another. The test is the
  new primitive `objectIsShared` (`Object >> basicIsShared`, a basic method not to be overridden;
  transactional), a header load and the shared tags' filter: the caller's own and the read-only
  objects keep the path without a transaction, one primitive send more per `copy`, and the
  collections' `postCopy` copies their array with `shallowCopy`, an `Array`'s copy, one send instead
  of three. A copy of an owned `OrderedCollection` of 3 or `Set` of 10 takes 13 interpreter steps
  where it took 16, `#(1 2 3) copy` 10 where it took 7 (step counts, not timed). The slice made a
  shared receiver's `deepCopy` from that snapshot, only the receiver read in the transaction; slice
  WS-K75 (D180, the next entry) replaced that with one transaction for the whole graph and removed
  the snapshot path (`SnapshotCopies`, `deepCopyOfSnapshot`). Only the protocol objects and the
  `Kernel-Shared` facilities opt out, each defining `deepCopiesBySnapshot` to answer false. The deep
  copy used to keep the original's array, so a later commit to the original showed through it. For a
  shared receiver a copy now behaves as a transaction does: a copy of a collection that others keep
  committing to may retry without bound (no serial mode), an exception `shallowCopy` or `postCopy`
  lets escape arrives reconstructed and not resumable (or as a `TransactionFailure` when its class
  declares no escape schema), a `Notification` or `Warning` stays inside the copy's transaction, a
  `postCopy` may run more than once and must change only the copy (an effect there fails with
  `TransactionEffectError`), and in a runtime without the transaction hooks a region-0 object's copy
  fails. The `Kernel-Shared` facilities copy as their class comments say: `SharedDictionary copy`
  answers a `Dictionary` snapshot of its entries, where it answered a second facade over the same
  storage; `SharedQueue`, `AtomicSharedQueue`, `SharedCache`, `WriteOnce`, `SharedReference`,
  `SharedStorage`, `SharedStorageControl` and `SharedRegion` refuse `copy` (`shouldNotImplement`;
  compatibility row 51); `deepCopy` answers each as itself.
- **`deepCopy` copies what it may read, into the caller's region, in one moment** (slice WS-K75;
  the administrator's decision D180, which amends D174 (3)). Reading suffices: every object of a
  region the walk reaches is copied once, keeping sharing and cycles — the caller's own, what a
  read-only lease lends it, region 0's and the shared regions' objects, which it answered as
  themselves — into the caller's allocation domain, `allocateDuring:` included. Answered as
  themselves, never read: values, read-only objects, runtime-protected storage (classes, methods,
  contexts, processes, futures, task scopes), the protocol objects and the `Kernel-Shared`
  facilities, and now the system's facilities `Smalltalk`, `Transcript` and `Processor` and the
  variables whose identity is their meaning, `DynamicBinding` and `ProcessLocal` (the cell of every
  class-side `local` variable: `Exception`'s tags, `Random`'s default), whose classes opt out as
  the others do (`deepCopiesBySnapshot`). An object the caller may not read fails the copy as its
  read fails: `OwnershipError` (an object a lease covers only in part, a returned lease),
  `AccessSuspended` for an owner whose object is lent; until now the copy answered such an object
  as itself. The copy is one moment's state: the walk (the new `DeepCopies`, an
  `IdentityDictionary`) runs outside any transaction while it reads only what no other execution
  writes, and when it is about to read an object another execution may write it starts again from
  the receiver inside one `Transaction atomic:`; inside the caller's transaction, and while
  `allocateDuring:` selects a shared region, it runs in one from the start. So a deep copy of an
  owned `Array` holding two shared collections sees an invariant between them kept, where it
  shared them. Such a deep copy behaves as a transaction does: it retries without bound, an
  exception escaping it arrives reconstructed and not resumable (as a `TransactionFailure` when its
  class declares no escape schema, so an application's `Error` caught around the deep copy of an
  owned graph changes class once the graph reaches a shared object), a `Notification` or `Warning`
  stays inside, and a class's own `deepCopyInto:` runs inside the transaction, where I/O, actor
  requests and futures are refused (`TransactionEffectError`). A limit:
  `aSharedRegion allocateDuring: [ anOwnedGraph deepCopy ]` raises `BoundaryViolation`, the walk's
  map and a shallow copy in the shared region holding the caller's objects. `deepCopy` runs no
  `postCopy` (it never did for an owned object); the snapshot path of slice WS-K72 is gone, and
  the primitive `objectIsOwned` (`Object >> isOwnedByCaller`, slices WS-L1a and WS-K73, never
  released) is replaced in its row by `objectIsInRegion` (`Object >> basicIsInRegion`), a header
  read: whether the object's tag names a region's subdivision. `OwnedByCallerTest` became
  `DeepCopyContextTest`. For a class extension of the walk (`walk:`, `afterWalk`,
  `defersCopyOf:`), every slot, member and dictionary entry a copy holds is asked of the map — the
  hashed collections, the weak ones and `Bag` included —, so a deferred referent keeps its place,
  recorded as `{ copy. role. referent. extra }`; `DeepCopyDeferringFixture` tests the hook. A
  rebuilt collection's subclass now has its own named slots deep-copied, which a `Set` or
  `Dictionary` subclass's deep copy left aliased to the original's objects, and `Bag` has a
  `deepCopyInto:` of its own that rebuilds it from its elements' copies and counts, in a
  dictionary of its counts' class.
- `docs/architecture.md` is restructured for reading (slice WS-DOCA): each part opens with what it
  covers and its design records, and long paragraphs became subsections, tables and lists (187
  headings instead of 11, none over 120 words). Measured readings, superseded states and design
  history moved out, pointing to `RESULTS.md` and the ADRs. Three statements were corrected
  against the code: no `TxPolicy` trait exists (only `Quiescer` and `Roots`), the 0.8 baseline is
  the current one, and class-level changes are checked (ADR-035).
- **Global lookups, the tools' walks of the globals and the class list stay linear at size**
  (slice WS-K76; the size audit's F7 and F17, and F16's walk; ADR-021's notes of the slice).
  - *The globals table.* Its keys have always been sorted by name. The interpreter's lookups are
    now binary searches where they scanned the table: `Smalltalk at:`, `includesKey:`,
    `bindingAt:`, `classNamed:` and `Interpreter::global`. `at:ifAbsent:` makes one search where
    it made two. The live compiler's lookups still scan (the audit's new F21). Each key is the
    interned Symbol of its name. `Smalltalk at:put:` binds a completed Symbol made by
    `Symbol basicNew:` as the interned Symbol it is `==` to, and refuses an uncompleted, mutable
    one with `Error`, before any effect. 0.8.0 bound either as a key of its own, which a lookup
    by the interned Symbol did not find. A lookup by such a completed copy now finds the global
    of its spelling.
  - *The bound classes.* `Smalltalk boundClasses` (the primitive `globalBoundClasses`) answers
    the classes bound to their own names in one pass. The package manager's selector index,
    `classesInPackage:`, the package census and the browser's Find class read it. They walked
    `Smalltalk keys` with a lookup per key, which was quadratic in the globals.
  - *The class list.* `Smalltalk allClasses` answers the runtime's list of the linked classes
    sorted by name (`linkedClassesByName`), kept per code-modification epoch, where it sorted
    every class at each call. `classNamed:` of a name no global binds searches that list
    (`linkedClassNamed:`, also behind the tool session's class lookups) where it walked every
    class.
  - *Answers.* They are unchanged; `SystemDictionaryTest` holds them to the walks they replace,
    inside a transaction too and after each kind of code change.
  - *Measured.* The sweep's probes, untimed, release builds, while other slices were building;
    `docs/size-sensitivity-audit.md` section 7 has them at three sizes. At application size
    (`c30000m10`), before → after: `allClasses` 2.4 s → 1 ms; `classNamed:` of an absent name
    149 → 0 ms; 1 000 absent globals 111 → 0 ms; the walk of `Smalltalk keys` 3.4 s → 25 ms;
    `sendersOf:` 37 → 2.9 s; `implementorsOf:`'s first query, the index's build, 8.4 → 5.9 s,
    now linear in the methods.
  - *Left for the next release.* The selector index kept from the change notifications, so that
    a walk that meets an edit no longer ends inexact (F16's second half).

### Fixed

- **What the release gate found on the candidate** (0.8.1's gate, 2026-12-09):
  - an invalid family member re-executes only after its owner has passed `#childInvalidated`: woken
    before it, the member could run ahead on another worker of the parallel executor
    (F-34.3-058's witness failed in 1 of 15 soaks over seeds 1..1000 on 0.8.0's tree, in 14 of 20
    on the candidate's, where the new library code had widened the window; 0 of 20 now);
  - a test's default `Random` is made at the test's first use of it, from the run's seed, rather
    than stored before every test: that store moved restricted Level 0's schedules from the
    reference executor's (seven family tests' traces in the stage-7 differential check);
  - the release gate's fixed-heap determinism legs size the heap in KiB, the image and 3 MiB (at
    22M, the image rounded up to a MiB, no collection fell), and its aligned comparison of the
    suite leaves out `RandomTest`'s entropy test, whose allocation differs from run to run;
  - `docs/architecture.md` names `RESULTS.md` as a path, since the archive ships no `crates/`;
  - on the fixed candidate, two tests: `TransactionTest`'s code-change tests wait for the change
    notifier's turns of their installs (one left running ended inside a later traced test, where
    restricted Level 0 and the reference executor timed it differently), and `manytalk test`'s
    probe of a turn's Task also ends once the turn has ended (under load the Task could end
    before the probe looked, and the probe waited to its time limit).
- **`manytalk test` keeps what one test leaves running from the next, and sizes its limits to the
  image** (slice WS-K77; the size-sensitivity audit's F19 and F10). After every seed the runner
  cancels the test's process, if it did not settle, and every live child the test began and every
  child those began, however many of the creators in between settled (each child record now carries
  an origin, the process whose work it is part of, copied from its creator, or from its operation
  for a parallel collection's invocation: 8 bytes), now also those of a test that settled — never
  an actor's turn nor what a turn began (D40); what still lives after the grace — a process that
  ignores its cancellation, or a failing test's active actor turn (at application size a timed-out
  `sendersOf:` left `PackageManager`'s walk running, which failed 11 later tests) — ends with the
  session: the next tests run in a session opened afresh from the image, which a normal run never
  needs. The test's message, its results entry (`leftovers`) and the summary (`fresh sessions: …`)
  name what lived. A later test that ends at its time limit, a deadlock or the step budget's cap of
  every step while a passing test's active turn lives (reported, never cancelled: D40), or whose
  failure names such a process, is a knock-on, run once more in a fresh session, both runs reported
  (`knock-ons: …`, `knock_on_of`); an assertion's failure, or an error naming none, counts as it is.
  The step budget counts the test's own processes and those begun after it, never an earlier one's
  (`MANYTALK_TEST_STEP_BUDGET` sets a smaller one, a test knob). The step budget, the parallel
  executor's 10 s and the grace grow in proportion to the image (its methods over 12 000 or classes
  over 1 000, at least 1; not an explicit `--timeout`): today's image keeps its limits, and a scaled
  run states its scale and lists the tests that passed only within it (`slow at size: …`,
  `slow_at_size`). At application size (`c30000m10`, the limits ×30.7) the suite ends with 1 error
  with the JIT off and 1 with it on, where main's runner on the same image ends with 74 (the audit's
  run: 80 and 61), and no failure names another test's process (28 there): of the 47 tests that
  failed alone one still fails, `McpEndpointTest>>testTheSeamHasNoSecondPath`, whose nine
  `sendersOf:` walks outlast even the scaled 307 s; 37 and 44 tests are listed slow at size, the
  slowest at 174 s. The run takes longer, as the tests it ended at 10 s now complete (1 807 s
  against 1 109 s, JIT off).
- `Float >> integerPart` answers a `Float` (`-2.5 integerPart` is `-2.0`), as ANSI, Pharo and
  VisualWorks; it answered an `Integer` (slice WS-L1a).
- `//`, `\\`, `quo:` and `rem:` signal `ZeroDivide` for a float zero divisor, as for an integer
  zero; they raised a plain `Error` (`cannot truncate Infinity`) (slice WS-L1a).
- `Dictionary >> addAll:` and `Dictionary class >> withAll:` take a dictionary, storing its keys
  and values (ANSI); they failed, adding the values as Associations (slice WS-L1c).
- `String >> asNumber` reads every numeric literal through `Number class >> readFrom:`
  (`'3.14' asNumber` is `3.14`, `'16rFF' asNumber` 255); it read an Integer's digits only and
  answered 3 (slice WS-L1c); `'1.50s2' asNumber` is the `ScaledDecimal` `1.50s2`.
- `WriteStream on: StringBuilder new`, `WriteStream on: String new` and
  `ReadWriteStream on: String new` failed once written to; the first two answer a builder now
  (D174 (6)), the third a `TextReadWriteStream` (slice WS-L1c).
- **Level 0's predictor places every candidate method** (slice WS-K69; ADR-022 H.2, ADR-028
  J.4, ADR-029 K row 6's replacement rule). A method record's two-way set is chosen by a hash of
  the class index and the selector, and a method whose set held two other methods' lessons got no
  record and was never a candidate on that worker. Candidacy therefore depended on the size of
  the class table, a metaclass's index being the class count plus its class's. With 654 classes
  `Level0Fixture class >> slowPure:` shared its set with two lessons the `Conformance-LevelZero`
  harness teaches, so its chain never opened. Seven scripted tests under `--level0=broad` (five
  under the parallel executor) then waited forever for `#level0Validated` or
  `#level0Published`. Such a wait is possible only in a schedule script. Programs ran the send
  inline and answered the same, but lost the speculation. A full set now gives a method that may
  be a candidate the way of a record no send has used since the set's last eviction, else of the
  record that keeps least that nothing else keeps: a lasting suppression first, then the shorter
  countdown, then the shorter zero-overlap run. The evicted record's lesson goes to the workers'
  shared table for its method's next placement, its zero-overlap run included, in three new bits
  of the table's word. So three methods whose sends meet in one set still reach their
  suppression, each after at most 44 zero-overlap attempts on a worker. A method that may never
  be a candidate, a method whose shared lesson lasts and a worker that only observes an outcome
  take a free way only. A countdown checks that its record is still its method's, and ends its
  entry's candidacy when the record lasts. A record gone since the classification is placed
  afresh at the candidacy, from the entry's byte rather than a second walk of the bytecodes. The
  measuring build `level0-stats` counts the evictions in a last column, `evictions`. The
  `level0-bound` census's case (a), a candidate method classified without a record, no longer
  occurs; it reports 0, and `tools/level0_bound.py` no longer counts case (b) as lost.
- **`deepCopy` copied a structured child's own objects** (slice WS-K73; D174 (3); replaced before
  release by slice WS-K75, D180, in "Changed"). A `TaskScope` fork, a parallel collection's
  callback and a member of a transaction's family allocate into their invoker's region (§4.3), so
  `deepCopy`'s test of the caller's ownership answered their own new objects, and what they
  borrowed exclusively, as themselves: `TestRunner isolated`, which runs each test as such a fork,
  failed 7 of `DeepCopyTest`'s 9 cases (as the MCP tool `run_tests` reported) while `manytalk
  test` passed them. The slice asked what the caller held as its own instead; slice WS-K75 copies
  what the caller may read, and `DeepCopyContextTest` checks each kind of execution and runs
  `DeepCopyTest` under the isolated runner.
- A transaction's read set holds each location once (slices WS-K71, WS-K74; WS-K70's finding F1;
  ADR-019 D.3, ADR-020 F.6). Its 64-way dedup filter alone let two locations of one way, re-read
  in turn, take an entry at every read — cells 1 and 65 of one `SharedStorage` always, two
  one-cell storages by hash luck —, so a parallel child inside `Transaction atomic:` that re-read
  them 2^20 times ended with `#applicationExhaustion` (`ResourceExhausted`), and an outer
  attempt's set, memory and validation grew by every read (a scan of 100 cells 1 000 times kept
  72 028 entries).
  The filter now fronts an exact index; the key mixes the unit in before the product, the orec
  stripes keep theirs. Up to 8 entries recorded into a way another entry holds are listed beside
  the filter (WS-K74; ADR-019's amendment), and the index is built only at the ninth, so a set
  whose locations collide in a way by chance — a third of 8-location sets — builds none: untimed,
  8 such locations read twice take 11 181 of the program's instructions in the read path, against
  11 075 before WS-K71 and 12 332 with its index at the first collision, 16 locations 22 272
  against 22 101 and 24 525; the filter's common paths make no call, a re-read it answers costs
  667 instructions (681 before WS-K71). Timed (`RESULTS.md`, WS-K71's hold): transactions whose
  locations keep to distinct filter ways, as neighbouring cells do, unchanged; an access over
  1 000 distinct locations about 6–8 ns more with WS-K71's index, whose first access WS-K74 probes
  once (untimed, 7 % fewer instructions than WS-K71's).
- **The Tonel reader counts a class file's method lines in one pass** (slice WS-K78; the size
  audit's finding F18). Each method's line was counted from the start of its file, so a class
  file of n methods took n passes, quadratic in the class's size: with one class of 20 000 methods
  added the corpus built in 9.52 s instead of 0.57 s, and a class of 100 000 did not build in
  minutes. `mt_syntax::LineCursor` carries the count from one offset to the next, and
  `parse_methods` keeps one per file; `Span::line_column` answers through it, its positions
  unchanged. `mt_syntax::line_columns` answers several offsets in one pass whatever their order:
  the boundary warnings of `build` and `lint` and of the `compilerWarnings` primitive take their
  positions through it, where each warning counted from its method's or doit's start. The
  in-image compiler mirrors it: `Scanner class >> linesAndColumnsOf:in:` counts the positions of
  `tokensOf:` (each token counted from the start before) and of `BoundaryWarning class >>
  textsOf:in:`, which `MethodCompiler class >> warningsFor:in:` (the browser's save) and the
  `Recompiler` use. Every corpus method's line and the positions of 4 744 errors planted near
  each file's end are as before (9 996 methods compared), and the images built before and after
  are byte for byte the same. With one class of 10 000 or 20 000 methods added the corpus builds
  in 0.4 to 0.6 s (3 s and 10 to 13 s before, side by side on a shared machine), with 200 000 in
  1.2 s. A forcing test bounds the line counting of a 2 000-method class's parse by one pass over
  its file; counted from the start for each method it scans the file 992 times.
- The undo log of a transaction's owned writes keeps each unit once per segment (slice WS-K71;
  WS-K70's finding F2; ADR-019 C.2): two units of one filter way, written in turn, logged an entry
  at every write, so the log and its rollback grew by every write. The same exact index backs its
  filter, behind the same spill of 8 entries (WS-K74): untimed, colliding writes cost fewer of the
  program's instructions than before WS-K71, neighbouring ones what they cost with it.

### Known limits

- **The §34.4 checks bind with the JIT off, D38's at 2.5× for the 0.8 series** (D172, still in
  force; D181): the JIT-on readings stand beside them as data; a later release is back at 5×
  unless decided again.
- **A parallel callback costs more with the JIT** (ADR-036 E.6; D172, still in force): about
  0.1 µs more an invocation, 1.2 to 1.3 times the JIT off's; the entry into compiled code and
  the exit, each invocation or element, are unchanged by WS-J6.
- **The JIT's longer quantum** (WS-J6): under `--jit on`, code that runs interpreted, is bound by
  calls into the runtime, or runs compiled inside an attempt gets a quantum up to 8 times longer
  in time (about 58–75 µs against 7.3 µs outside an attempt).
- **A deep copy into a shared region** (WS-K75): `aSharedRegion allocateDuring: [ anOwnedGraph
  deepCopy ]` raises `BoundaryViolation`, the walk's map and a shallow copy in the shared region
  holding the caller's objects.
- **A copy that reads a shared object behaves as a transaction** (WS-K72, WS-K75): it may retry
  without bound (no serial mode); an exception escaping it arrives reconstructed and not
  resumable (a `TransactionFailure` when its class declares no escape schema); a `Notification`
  or `Warning` stays inside; a `postCopy` may run more than once, and a `deepCopyInto:` runs where
  I/O, actor requests and futures are refused.
- **The selector index is not kept from change notifications** (WS-K76, deferred to the next
  release): a walk that meets an edit ends inexact (the size audit's F16, second half); the live
  compiler's global lookups still scan (F21).
- **The §34.4 baseline is 0.8.0's** (D182): `RESULTS.md`'s baseline was measured on 0.8.0's
  candidate; for 0.8.1 the release gate's step 5 reran the three checks — G.5, Q.2 and D38's row,
  with the JIT off (D172) — on 0.8.1's tree, the rest of the baseline (the cost categories) not
  measured again. The next release outside the 0.8 series measures the whole baseline again.
- **The size audit's other findings** (D179): after 0.8.1 the JIT's code budget (F9: today's
  suite overflows the 64 MiB region once), loading code at run time (F20) and Level 0's tables
  (F3 to F5); at the 0.9 boundary Symbol interning (F8) and the method cache with hashed method
  dictionaries (F6), both changing the image format.
- **Rebinding a global the runtime looks up by name stops the VM** (found by WS-K76's review, as
  in 0.8.0): `Smalltalk at: #TransactionEffectError put: 3`, or at another class the runtime
  raises or creates by its global name, ends the next use with a fatal error naming the class as
  missing.
- 0.8.0's limits that still hold, as they were: what the JIT leaves to the interpreter, the rows
  the JIT reads slower, what the JIT's gates leave, and the method cache. 0.8.0's limits on G.5's
  JIT-on reading (WS-J6) and on Level 0's predictor following the image's layout (WS-K69) are
  lifted.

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
