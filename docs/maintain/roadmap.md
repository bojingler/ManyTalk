# Roadmap

Where ManyTalk stands on `main`, what comes next and in which order, and what is done. The
rounds follow [the engine plan](archive/engine-plan.md), each started on the administrator's word. The
administrator's decisions are in [decisions.md](decisions.md), each round's design is its ADR
([adr/](adr/README.md)), each release's changes are in the [CHANGELOG](../../CHANGELOG.md), and the
project's background is the administrator's [history](../understand/history.md). The text of earlier versions
of this file, milestones M0 to M9 with their scopes and exit criteria among them, is in the
repository's history (`git show v0.4.0:docs/maintain/roadmap.md`).

## Where things stand

**ManyTalk 0.11.2** (2027-01-01; D280) is the current release, after 0.11.1 (D275) the second with repairs alone of 0.11.0 (2026-12-31; D259, D262, D266). 0.11
brings TESSERA into the repository, lends parts of a shared collection, and lifts most of 0.10's known limits. The 0.11 series is the one supported series (D45); it is repaired
from a branch at its tag, since `main` goes on to 0.12. The 0.10 series, the first on the Foundation Specification of 2026-12-24
(D221, D241), ended with 0.10.2 (2026-12-28; D260).
- **Platforms and formats:** macOS on Apple Silicon and Windows 11 on x86_64; image format 4, bytecode 2,
  runtime layout 16. An image of an earlier format is refused (D201): rebuild it with `manytalk build`.
- **The JIT** ([ADR-036](adr/ADR-036-jit.md)): on by default wherever the parallel executor runs, for `run` and
  `serve` without an option (D269), `--jit off` the opt-out; the reference executor, the default of `test`,
  `mcp` and `verify --fixpoint`, stays the interpreter. The §34.4 scaling checks bind with the JIT on from
  0.9.0 (D206), in the 0.8 series with it off (D172).
- **The language:** the reference language, stages 1 to 6 under both executors. Restricted Level 0
  (stage 7) is behind `--level0` and broader Level 0 (stage 8) behind `--level0=broad`, each off by
  default. What it leaves out, stage 9 among it, is refused before effect with a test
  ([the staged-conformance statement](conformance.md)).
- **The collector:** [ADR-032](adr/ADR-032-parallel-copying.md)'s parallel copying, which stops the
  world, with [ADR-034](adr/ADR-034-sliding-compaction.md)'s sliding compaction where a copy would
  not fit under the ceiling, and [ADR-033](adr/ADR-033-zoning.md)'s frozen code region on by
  default.
- **MCP:** `manytalk mcp`, `serve --mcp`, application projects and the Claude Code plugin
  `manytalk` with its guide ([ADR-035](adr/ADR-035-claude-code-mcp.md)).

**What 0.11.0 brought** (the CHANGELOG has each):
- **TESSERA**, the extension with remote objects, and what it needs in the kernel, the runtime and the command
  line (D256; ADR-T01);
- **a large project's first start** under `serve` and `mcp`, which the supervisor took for a hang (ADR-035 J.6);
- **the first part of what 0.10.0 left to 0.11** (D258):
  - ranges of a shared storage that are registered and lent (§4.14.1, D247), a waiting order for each slot, a
    control that an actor uses in all its turns (§4.14.4), and members of an ended subregion registered anew;
  - footprint descriptors that name what they cover and grant nothing of it (§7.5, D248), and a graph lent in
    parts that children have built (D250);
  - no handler in between for what a handler's block signals (§5.5.5, D249), a `TransactionFailure` for an
    exception that left a transaction and that nobody handles (D228), and the first exit of a handler that counts
    in a failing scope (§10.8, D251);
  - collected actors as the specification has them, and finalizers as an optional facility (D252);
  - a runtime layout that every command compares before it opens an image or a kernel;
- **the second part of it:**
  - loans of many parts, whose cost grows with what they name, and numbers of 64 bits for regions and footprints
    (ADR-018);
  - a recursion without an end that ends its own process and not the program (§27.6.1; ADR-003);
  - source text of any depth, compiled or refused, on a stack of its own (§28.3; ADR-004);
  - long numbers read and written in short steps under any selected region, and arithmetic that asks for its memory
    first (§1.11, §27.6.1);
  - what a verdict on an access rests on once the lock is released, asked again after each allocation (ADR-018);
  - an MCP endpoint that looks at the length of what a request names before it uses it (ADR-035 E.6);
- **TESSERA's repairs before 0.11:** a home that no request can stop for good, a turn that ends where its rejection
  arises, object IDs that are given out once, a node at rest that does less, keys that every replica finds alike, and a
  new leader that looks for what waits;
- **the stage gates' soaks side by side** where a machine has the processors (`tools/machine.py soak-jobs`);
- **checks that see a stale reference:** the verifying binary has the debug assertions, and the classes whose objects
  cross a boundary run with a collection at every 100th allocation.

**Released in 0.10.0** (the CHANGELOG's `[0.10.0]` has each): the Foundation and the Companion of
2026-12-24, as drafts (D227), and what 0.10.0 takes from them (D221):
- **Restarts** (§5.5, §18.5; [ADR-040](adr/ADR-040-restarts-and-their-transfers.md)): code around a
  signal offers recoveries, and a handler chooses one, also out of a transaction, which is then
  abandoned.
- **Restart offers** (§19.12, §11.9.8; [ADR-041](adr/ADR-041-restart-offers.md)): answer plans,
  supervised children, transfer producers and collections that ask, and failures that tell what was
  on offer.
- **Leaving a transaction** through a handler that has entered it abandons it, whichever way it
  leaves (§18.5); a `^` out of a cleanup saves neither a failing transaction nor a cancelled process
  (§8.3, §18.4), and `signal` in a handler forwards nothing (§18.1, D229).
- **The owner cancels its task scope and goes on** (§10.5).
- **How a process and a task scope fail** (§§5.4, 8.4, 10.8; D234 to D239): nothing in a cleanup brings
  them back, a failing body cancels its scope and not the owner, and a handler outside the scope decides
  how the owner goes on. An error in the body is asked about before the body fails.
- **Whether an exception can be resumed** is asked once, at its signal (§5.5.5, D232).
- **Value classes that inherit fields** compare by them (§1.7.1; ADR-004), and inherited constraints hold.
- **Array literals are values** (§1.11; [ADR-042](adr/ADR-042-array-literals-are-values.md)), an
  identity object never equals a value (§1.7.4), and limits count what a value is (§1.4).
- **Isolation and progress:** no transaction holds a refused access beside the same access made
  (§3.4.1), and one that nobody disturbs completes (§16.8.2, D224).
- **Stricter rules** for leases, lent and sealed regions, write-once bindings and empty footprints
  (§§4.9, 4.12 to 4.21).

Of the matrix's 959 rows 717 have tests, 11 are withdrawn, 121 wait as known deviations (stage 10) and 110
belong to optional facilities that are left out (stage 9).

**Released in 0.9.3:** a `^` in a nested block of a child that signals, shared storage lent on that returns to
its lender alone, waits for borrowed storage that end and keep their turn, very large transactions that no longer
make others fail, and numbers with huge exponents. The CHANGELOG has it in short, and `git show
v0.10.0:docs/maintain/roadmap.md` the slices one by one.

**Released in 0.9.2:** allocation refused in a region sealed or handed over, forged capabilities
refused, a transaction's view kept when authority comes back to it, and comparisons linear in the
values' stored size. The CHANGELOG has it in short, and `git show v0.9.3:docs/maintain/roadmap.md` the slices
one by one.

**Released in 0.9.1:** cleanups that run whole, a cancellation that goes on after an error in one,
limits that answer beside a cleanup that never ends, wakes for nothing outlasted, and six stale
references held. The CHANGELOG has it in short, and `git show v0.9.2:docs/maintain/roadmap.md` the slices one
by one.

**Released in 0.9.0:** the hashed symbol table and method dictionaries and a method cache of the
image's size, low space, trusted slot reads in one locate, resized objects that carry their size,
workers that sleep through a long stop, and a wake that could be lost. The CHANGELOG has it in
short, and `git show v0.9.1:docs/maintain/roadmap.md` the slices one by one.

**Released in the 0.8 series:** the JIT, on by default under the parallel executor (0.8.0), round L's
first library slices and the size audit's first fixes (0.8.1), the process-local young space behind
`--low-latency`, the idle trigger and applications of tens of thousands of classes (0.8.2). The rows
are under [Done](#done), the CHANGELOG has each release in short, and `git show
v0.9.0:docs/maintain/roadmap.md` the slices one by one.

[releases.md](../use/releases.md) has a line for each release.

## What comes next

Each round starts on the administrator's word. Since D167 the JIT's slices run in D164's order.

What is released from `main` from now on is **0.12**. The 0.11 series is repaired from a branch at its last tag, now
`v0.11.2`.

`main` carries since 0.11.0:
- `#resume` on offer for a `ZeroDivide` outside its process, to answer plans and supervised children (D244), and a wait for the
  next settled child of a task scope (§10.3, D246);
- a process that names itself inside a transaction keeps the name (§4.9), and it is settled who is asked for an error in a
  cleanup block of a failing scope or in the exception selector of a handler (§§5.5.5, 10.8);
- TESSERA: a request without an answer sent again under its key by the restart `#sendAgain`, backups of a running group, and
  the repair of the six faults that 0.11's release page names, and of a home that stayed silent after a change of the leading node. A group is not
  brought back from a backup yet: that works in tests alone and is switched off;
- an evaluation, in the workspace or over MCP, that waits at its error on request until somebody chooses how it goes on: a restart, a
  value, the message sent again after its method is defined, or giving up (D243, D267);
- a failed assertion in a child counted as a failure of the test, a real error beside it as an error (D245);
- `run` and `serve` on all cores and with compiled code without an option, `--reference` the way back (D269; ADR-011's
  amendment);
- a project that says in its `project.st` what `manytalk run` evaluates, `#run : 'Account demo'` (D273);
- the first minutes: `manytalk new` (D270), a page that says where to begin, and messages that name no internal document (D269);
- checks that run at GitHub, where everybody sees them, on Linux, macOS and Windows (D269);
- the programs of fourteen well-known benchmarks (D269);
- loops whose rounds have their own variables (D272).

What follows, in this order (D258, D262, D269): the rest of what 0.10.0 leaves; the extensions; then one version with repairs
alone, and after it the debugger.
- **what the independent assessment suggested** (D269):
  - done: well-known benchmarks (Richards, DeltaBlue, those of "Are We Fast Yet") against Pharo on the same machine
    ([the comparison](../../examples/are-we-fast-yet/README.md#compared-with-pharo), D277): 18.9 times Pharo's time on average;
  - **five steps for the speed on one core** (D276), after the changed class layouts: `at:` with its primitive in itself, elements of an
    Array in machine code, a send cache of four classes, the other primitives without a second look-up, Floats in the
    reference. Expected: about 6 times Pharo's time. Then the comparison is measured anew. Matching Pharo is no goal, and nothing
    further is planned here: the features below go first;
  - the JIT in a macOS virtual machine, where macOS offers no per-thread switch of the write protection and ManyTalk interprets;
  - the package for Linux, which the checks at GitHub do not make yet;
  - after the features that are decided, **one version with repairs alone**; then **the debugger** (§31; it was part of M10),
    before any new feature of the language; then dates and times, files, and a client for HTTP;
  - later, a page that compares ManyTalk with its relatives, once there are numbers to compare;
  - open: a review of the memory, the compiler and the transactions by somebody from outside: it needs a person whom we don't have yet;
- the record of a region that a process has released goes while the process lives on: today it stays until the process
  has ended, 1.2 KB each;
- **the known deviations of stage 10** ([the statement](conformance.md#the-known-deviations-stage-10) has their 27 rows), what
  is left of the ten cases that D221 put off, in this order (D265), each part with an estimate of its cost before it begins.
  The first, a changed class layout that reaches the instances that exist (§28.3), is complete (D274): its 8 rows pass. What is left
  of it is no row: a change where the live objects fill more than about half of a `--heap-limit` that the user has set. Today it is refused
  there;
  1. transfers, each step built on the one before, are complete: the judgment of a transfer by its whole unit (§4.17), a message
     that carries a unit (§15.11.2), the control of its region for the new owner (§4.17.5), and an actor that starts with one
     (§15.12). The administrator decides what becomes of `Actor spawn:` in 0.12, and whether two units of one message may refer
     to each other (§15.11.3);
  2. contexts that live and die with their activation (§28.1; 6) and protected runtime objects that no reflection
     makes a second time (§28.2; 4), before the debugger, which needs both;
  3. shared regions: a structured child that allocates there itself (§4.21.2; 8), and an extent in which accesses wait
     for a grant (§4.14.5). In that, reads and writes of slots wait already; an allocation is missing (9);
- **the documents in four layers** (D264, D268), so that each page either describes the present or is history:
  - *Learn*, short tutorials that build on each other; *Use*, the references of the language, the library, the command line
    and the tools; *Understand*, the architecture and, in its own directory, the specification; *Maintain*, the design
    records, the decisions, the measurements and the history;
  - the skills of the plugins are no layer of it: they are made for a coding agent and keep their form;
  - done: the layers and the moves; Learn in eleven steps, tried twice by an AI in the role of somebody who is new to it; the
    language's reference; the web tools' page divided into use, protocol and development. `scripts/check.sh` runs the examples;
  - done since: the library's reference, by what one wants to do; the guide to Claude Code divided by reader; four pages that
    explain the ideas (ownership, processes and tasks, transactions, errors and restarts);
  - next: `conformance.md` divided; in the library's reference priorities and pools, `SharedCache`, lending parts of a
    `SharedStorage`, subregions and `ChildAuthority`;
- the consolidation of the specification into its nine layers, with its one renumbering (D227, D253);
- **extensions such as TESSERA**, in this order (D257): a project that names other projects it builds on, where today
  it knows the kernel alone; a skill of the plugin `manytalk` by which Claude proposes TESSERA where it fits, and
  sets it up once the user has said yes; a dialog of the browser tools that adds an extension;
- **headers of classes that `manytalk build` accepts and the running image refuses** (found with the language's reference): `ValueObject`
  as superclass without `#kind`, whose objects don't understand `=`; `#kind : #value` below `IdentityObject`; a variable named
  `self`; `#bytes` with `#instVars`; subclasses of `String`. Unknown keys are ignored without a word. Both should apply one rule.
  Beside them: an exception's `messageText` still crosses where `#omitting` names it (§19.11.8), a value made by `#globals` gets
  no `initialize`, and an object from `basicNew` can be used without `complete` (§1.3);
- **the first start of a large project:** the snapshot of its sources leaves the slice of the image, which answers
  nobody meanwhile, and which the supervisor still ends after 120 s;
- **a stop of the world with many processes:** `flush_parked_caches` costs about 400 instructions for every live
  process, 4 million at 10,000;
- **TESSERA after its merge:** a loop that turns without a rest while something stands unread on a connection, a bound on what
  one request allocates, and a group brought back from its backup;
- a faster multiplication of large Integers, quadratic today, and one long product or quotient in short steps, as their
  reading and printing have them: until then it holds its worker;
- **text is written byte by byte,** each through the barrier: some 6 ns a byte, so that an append of 200 bytes takes
  about 1.3 µs and `,` of two Strings of 100 about 3 µs. By words it would take a fraction of that, for every program
  that makes text;
- for the readings: nested blocks whose answer plans do not apply walk the frames again for each plan,
  and each offer walks again from the signal, so N nested blocks cost about N²/2 frames;
- what 0.10.0 costs beside 0.9.3 by instruction counts (217 programs on one worker, half of them within 1 %):
  - a failure that leaves a task or a transaction, about a fifth more, cause open, and with a payload the
    count for the size limits (§1.4, §19.8), 1.6 times at 64 elements and 3.2 times at 1,024: its working
    lists start empty for each failure;
  - signals sent on through 100 nested handlers and more, up to twice at 1,000: `pass` looks for a signal
    that it doesn't use, `outer` walks the frames again;
  - a cleanup that a return runs, which looks for a boundary down to the bottom of the stack;
  - `awaitOutcome` of a failure and an allocation in a region's `allocateDuring:` with the JIT, a quarter more;
- what the baseline found beside those: an interpreted loop on two workers or more takes up to 1.6 times 0.9.3's
  cycles for the same instructions, where its data lie badly in memory, which data is open; a capture plan made
  without a child, 1.47 times; commits of many threads on disjoint cells, 14 % fewer a second.

**After 0.10.0** (D211), the readings and the optimizations that wait:
- **A timed night on the administrator's Windows machine**: ADR-039 H's rows, a park and a wake, a
  yield, and the length of a stop under GC stress, where a test's 0.9.0 readings were 133 to 188 ms
  against 0.8.2's 108 to 131, not explained; the workers' sleep through a long stop (WS-PF7) is the
  first suspect.
- **An index for `sendersOf:`** (round PF's C4): about 155 ms a query at 10 000 methods, linear in
  their number; kept from the change notifications, over the hashed dictionaries.

| Order | Item | Design record | Status | What decides it |
|---|---|---|---|---|
| 1 | The JIT's next slices: the cost per entry into compiled code and per callback | ADR-036 B.3 and its notes of WS-J6 and WS-J6b | J6 and J6b done; the three §34.4 checks bind with the JIT on since 0.9.0 (D206) and hold | the slice's readings |
| 2 | Round L, the everyday library: L1a (objects, reflection, exceptions, numbers, printing, `assert`, `Random`, `ScaledDecimal`, `Point`), then L1c (`Bag`, `SortedCollection`, `Stack`, collections, strings, streams), L1b (`allInstances` within what the caller may see), L3 (date and time), L6 (encodings, Markdown); files and a network client after TESSERA's merge | [library-audit.md](archive/library-audit.md); an ADR for `allInstances`, one for files | L0, L1a (with `ScaledDecimal`) and L1c done; L1b next, an ADR first | TESSERA's merge for files, the network and moving `SystemClock` |
| 3 | Waiting workers beside the copy | ADR-032 B.3, B.4 | read on the x86-64 machines; nothing built | the administrator's word, any look bounded (D75) |
| 4 | The tuning after the collector and the JIT, D38's 5× among it, an open target bound to no release (D208, D242, D263; an iteration inside a transaction costs what it did at 0.7.0, D172) | the engine plan, section 4 | after J5 | readings after both (D82) |
| 5 | Level 0 inside transactions | ADR-028 M rows 1d and 2 | after the JIT's first release | whether it pays, which depends on the floor |
| 6 | The Level 0 levers' re-measurement | [ADR-029](adr/ADR-029-level0-levers.md) | deferred (D79, D81) | a larger corpus, the calibration fixed first |
| 7 | M10 Extensions (stage 9) | none yet | after the JIT's first release (D164 (4)) | its design round |

### The JIT (item 1)

- **Its constraints:** the engine plan's section 3.
  - The reference executor stays the interpreter and the oracle (`--reference` with `--jit on`
    is a usage error).
  - The JIT is on by default under the parallel executor (D164 (2), J5's go D172); the §34.4
    checks bind with it on since 0.9.0 (D206).
  - `Plain` comes first, transactions (J3) before the default is switched on, and Level 0 stays
    interpreted (D164 (3)).
- **Its sizes:** the next slice S to M (J1 to J5 are done, released in 0.8.0).
- **Its platforms:**
  - arm64 macOS first, x86-64 Windows second (J2);
  - Windows on arm64 keeps compiling;
  - Linux on x86-64 since 0.12 (ADR-036 C.6).
- **WS-J6, done:** G.5's loss with the JIT on came from the quantum counted in steps, not from
  the entry into compiled code: a compiled body passed through the scheduler 13 times as often.
  The quantum outside an attempt is now 8 times the steps under the JIT; G.5 reads at least 8×
  with the JIT on at both layouts and on x86-64.
- **WS-J6b, done:** the scaled quantum inside an attempt runs as sub-quanta of 1 024 steps, so a
  doomed member still notices within 1 024 steps (ADR-020), a re-executed one included; window 16
  gains 6–31 % per iteration, most at 8 workers. Holds compare per iteration: the bench sizes
  each arm's bodies by its own inline loop (ADR-036's notes of WS-J6).
- **The cost per entry, next:** a callback, `Task execute:` and gc-burst inside a transaction
  still cost more with the JIT; the three levers are the primitive inline cache (A.5), a lighter
  helper boundary and A.4's handshake.
- **Levers after J1, each a bounded look (D75):**
  - the frozen region's addresses in code;
  - the method cache kept across collections for the region's entries (ADR-033 H.7: not taken
    in J1, ADR-036 B.6);
  - the barrier's removal;
  - T2 and T3, after J5's readings.

### Round L, the everyday library (item 2; D168)

- **What the corpus still lacks:** ANSI's `DateAndTime`, `Duration` and file streams;
  `allInstances`; date and time beyond the clocks' milliseconds; files beyond whole ones and a
  network client; Markdown. `Json`, `Base64`, `Hex` and `Sha1` sit in `Web-Server`.
- **L0, the audit, is done** ([library-audit.md](archive/library-audit.md)): of ANSI's 522 entries 291
  are present, 20 different and 211 missing; of 245 everyday selectors 97, 5 and 143. Its
  section 7 gives each slice's selectors, its section 8 the decisions taken as D174.
- **Its slices, in order:**
  - L1a and L1c are done, `ScaledDecimal` with them (D175, D176);
  - L1b, next: `allInstances` within what the caller may see (§28.4), an ADR first;
  - L3, `Date`, `Time`, `DateAndTime` and `Duration` as values, ISO 8601, fixed offsets, reading the
    clock's primitives (`SystemClock` moves out of `Web-Server` only after TESSERA's
    merge, which changes that package);
  - L6, the encodings in a library package, and Markdown;
  - L4, files, and L5, a network client, after TESSERA's merge, on its primitives.
- **Its rules:** the corpus's (ADR-009 P8 to P11, D9). Everything the round adds sees only what the
  caller may see. Each slice reports the image's growth and the check's added time.

### After the JIT and round L (items 3 to 7)

- **Waiting workers beside the copy:** a collection paused longer with workers waiting beside the
  copy threads. On the administrator's Linux machine, 127 − k waiting workers beside k copy threads
  paused 11 to 46 % longer than none; on the administrator's Windows machine, 0 to 13 % at 63
  workers (ADR-032's notes of WS-P9.2). It is a reading: nothing is built for it, and nothing ships
  for Linux.
- **The tuning** reads once the collector and the JIT both exist (D82):
  - the idle costs (`--level0`'s +3.29 % in 0.4.0 against ADR-022 G.5's 2 %, no longer a condition
    of a release);
  - WS-P7.2's reverted fix;
  - D60's optimisations (the stack band left out);
  - LTO's rows (ADR-028 M rows 4b and 4c; 4a, fat LTO for Windows alone, closed by D187: the
    release profile takes thin LTO everywhere, fat LTO not);
  - the interpreter-scheduling transients (ADR-029 K row 11);
  - the method cache's key on x86-64, which costs up to about 4 % on loops of hits at
    `--gc-frozen-code off` (D159).
- **Level 0 inside transactions:** speculation inside transactions, with the finer recovery of
  closed children behind whole-outer-attempt retry. It adds a mode.
- **The Level 0 levers:** deferred references in heap slots, borrowed read-only storage, owned reads
  under validation, cluster-aware helpers and adaptive precision. They were studied and not built
  (D81), and are to be re-measured on a larger corpus, the study's calibration fixed first (D79).
- **M10 Extensions:**
  - replay (§32, including deterministic service completions in reference mode, ADR-011);
  - broader native integration;
  - public `become:`;
  - parcels loaded as transfer units (§4.17–4.20), with the compatibility parcel
    ([compatibility-plan.md](../use/compatibility-plan.md));
  - persisted non-quiescent images;
  - a Linux VM as a platform that releases are made for; the runtime and its tests run there today, and the checks at GitHub (D269)
    need no more than that;
  - what is left of Unicode text (D168): normalisation, an order for a language, digits and separators beyond ASCII; letters and
    case are there (D278);
  - no longer the debugger, with edit and restart: it comes before M10, after the version with repairs alone (§31; D269). The
    error-report viewer stands in for it until then (D37, D243).

  Its parcels supply the larger corpus the levers want.

**Settled or parked:**
- Zoning's stages I and T are not built, for now (D135).
- The count-up's choice on large heaps stays as it is; `--gc-threads` with the cores less one is
  the advice from about half a GiB live (D108, D109).
- The concurrent collector (ADR-030, ADR-030A) is parked, to be reopened if heaps grow well beyond
  the counted ones (D93).

### TESSERA, the extension with remote objects (D256)

Its own roadmap is `tessera/ROADMAP.md` in the repository. What follows the merge is the administrator's to
order: the restoration of a home from a backup (T44), and `CodeControl`, code as part of a home's state (T61),
which completes the specification's Phase 0. Two costs are known and left for later: an idle node takes about
an eighth of a core, and a voter syncs each entry by itself. A release archive holds the extension's specification and
design record; whether and when it holds the extension is the administrator's decision (T82, T85).

### Smaller items

Each is recorded in the documents for the stream that next works there:
- **A wait for a commit that ends in an error** (0.9.3's known limit; ADR-019 D.6): who waits for
  another commit's hold gives up after a fixed number of looks, with a wrong error or a fatal one.
  0.9.3 made the holds short, so that it takes ten million slots or more; the wait itself should
  last as long as the commit does.
- **A worker that is held up keeps its queue** (0.9.3's known limit; §27.2): `pick_parallel` looks
  into another worker's queue only when its own and the injection queue are empty. The queue handed
  on before a call that may block costs nothing on a pick; a look every so many picks covers long
  primitives too and has to be timed.
- **A child's default lease beneath a quota under `--low-latency`** (0.9.3's known limit; ADR-018
  C.6): the local route doesn't look at the quota.
- **Shared regions and the footprints of shared storages never retire** (ADR-019's notes of
  WS-A9.4; 0.10.0's known limit): a region keeps its record, its tag and its control, a footprint
  of a storage its record, for the session. In 0.10.0's gate, whose tests make many, the simple
  tests of the soak's second half took three times as long: every batch that retires a region
  walks all footprint records (`AuthorityTables::retire`). A collection that finds no control and
  no descriptor could retire both, as it reclaims a shared storage; an index of the footprints by
  region would end the walk.
- **What `--level0` runs ahead of a pending error** (0.9.3's known limit; §2.6): an allocation that
  cannot succeed, and a loop without a barrier.
- **A lease returned inside a nested selection** (RV-RG): the end of the inner `select:during:`
  signals `OwnershipError`, since the outer selection's lease is gone, and the inner region stays
  selected until the outer block ends. The outer selection should be restored as a refusing one,
  which the lease branch of the allocation path has no place for (ADR-018 C.2).
- **A test that needs a session of its own** (RV-RG): `ToolSessionTest`'s
  `testListsTheStreamNewestFirstWithTheVersionsOfAChange` fails with several seeds in one session,
  in 0.9.1 too; the cause was not examined.
- **The abort boundary's copy of a payload** (`Encoder::copy_out`, WS-EQ's probes): a shared part is
  copied once for each path to it, so `v -> v` 13 times exceeds `payload_nodes` and the exception
  arrives as `TransactionFailure`; a map from the original to its copy would keep the sharing.
- **Two small ones beside WS-RG's repairs**: the boundary engine admits an instance of a protocol
  class before it looks at the tag, so an imitated one crosses and is refused only by the
  primitives; `Warning >> defaultAction` writes on the `Transcript` under the program's selection
  and is refused in a sealed region.
- **The browser's word of a gap after a class change** (ADR-035's notes of slice WS-MV1): a flush of
  the change notifier between a class sequence's advances of the epoch and its one record reports a
  gap first, and the page's reload takes the place of its own "Defined …". Its compare view may then
  name "another writer", or the method's writer before, since `latestOf` of a method reads no record
  of its class. Either the sequence tells the notifier that its record is on the way, or the page
  keeps its own status and waits for the name. `tools/browser_check.py` allows for both since 0.9.1.
- **The young space's on form, what WS-Y7 left** (ADR-037 K.8; D197): an actor's turn still
  costs 7 % with the switch (the attach and detach of each quantum, and its domain living one turn,
  departure F3); the compiled instance-variable store reads 1.046, near D193 (5)'s 5 %; the off form
  under `--parallel --jit on` read 1.0094 of the build before the young space at five placements
  (P2 and P3 1.011), outside D196's rule; the suite's wall with the switch was not read again. Both
  of WS-Y7's holds ran under D150's form (the release machine in use, 8–10 %).
- **The young space's remaining parts** (ADR-037 H, J.6 and the notes of WS-Y3 and WS-Y4):
  Level 0 with the switch, refused today (M); the off form's paths that still test the switch
  (`new_object`, `new_array`, `copy_array`, `build_environment`, `copy_shared`); Float and
  LargeInteger boxes allocated global under the switch; the compaction's evacuation of space 3,
  serial on the leader; the decommit of a worker's local pages on Windows (N5).
- **The check's leg at `--heap-limit 48M`** (WS-LS1; ADR-032 E.11.6): the image suite under the
  parallel interpreter runs there so that a false low-space signal fails it. Its margin shrinks as
  the corpus, and with it the frozen region, grows; raise the limit before it is a cause of noise.
- **G.5's 10 µs bodies inside a transaction on x86-64** (WS-PF7, RV-PF7): the row's times fall in
  two modes, about 226 to 257 ms and 275 to 318 ms, in every build read, so a median of a few runs
  moves by 15 % by chance; no stop and no sleep is in the row. The cause is unknown; until then
  read the row's modes, not its median.
- **No reserved bit is left in the object header** (ADR-006's note of slice WS-PF6): the resized
  objects took bit 7 (D205), TESSERA's stand-ins bit 6; a later barrier needs another place.
- **The size audit's slices** ([size-sensitivity-audit.md](archive/size-sensitivity-audit.md), section
  9; the administrator, 2026-12-08: test runs are not to be trusted to find size edge cases, and
  applications will add many classes and methods), in D179's order after 0.8.1:
  - the selector index kept from the change notifications (F16's second half; M; above), so
    that no walk ends inexact after `walkAttempts`;
  - selective invalidation of the method cache and the inline caches (D201 (4): only the entries a
    method change affects; 68 % of the suite's misses and nearly all of a load's follow the global
    epoch today): a record of its own, the installation of a selector no class implements without
    an epoch move first (ADR-039 C.4); bound to no release;
  - F24, found by RV-K94 and not yet measured: a doit's boundary warnings walk every class and
    every method's pragmas (`doit_warnings_in_image`), O(C + M) for each `run --eval`, MCP
    evaluation and `Session::doit_warnings`; the audit proposes the table kept per
    code-modification epoch (section 9, item 13).
- **The JIT's growing region, what remains** (WS-K80; D185; ADR-036's notes of the slice):
  - a grown region keeps its pages after a flush (resident on macOS, committed on Windows), and
    each worker's inline-cache array grows with the code, about 32 MiB at 1 GiB: giving the pages
    back is planned in the notes, not built;
  - a stale census (the dead code a collection has not yet freed) can let a region grow where a
    flush would have done, bounded by the limit;
- **`manytalk test --jobs N --parallel`** (WS-AVL): each session takes the default workers, 127 on
  a 128-thread machine, so 128 jobs run 16 256 workers; a default divided among the sessions.
- **The JIT's baseline templates for the bit operations** (D188; WS-PF5): `bitShift:`, `bitAnd:`,
  `bitOr:`, `bitXor:` (443 000 calls in the suite, through a primitive) and a `highBit` primitive,
  each within the baseline instruction set.
- **The executor's idle wait in a busy image** (WS-AVL): about 6.5 M voluntary context switches a
  parallel run in every parking mode, the system time parking leaves; a lever of its own. The workers
  of an idle image sleep until they are woken (ADR-011's amendment); a busy one's still look every 2 ms.
- **The remaining pollers** (WS-K89): a browser tab's session (`hasInput:` every 20 ms),
  `McpHttpExchange >> await` (every 20 ms an exchange in flight), `ConnectionTask >>
  awaitRequestHead`, `McpEndpoint >> awaitClosing` (at a stop only), the host loop's 20 ms slices,
  the floor's look every 2 s while read-only and `SharedQueue`'s yielding `next` and `nextPut:`;
  each can wait on the event count.
- **The idle trigger's follow-ups** (WS-K92; ADR-032 E.10's notes): a timed reading on a quiet
  machine on mains, its pauses against the 100 ms bound (one untimed idle copy took 110 ms against
  84 predicted); a fixed part of a stop in the prediction; a margin where the machine is
  contended; the cheap decision each of the endpoint's 1 s wakes now costs.
- **A planner crash, once** (2026-12-15, a check's `build --project`): a segmentation fault in the
  compiler's binding analysis while it read a list whose memory was invalid, in one thread,
  before any heap existed; the path has no `unsafe`, and 144 reruns passed. If it recurs, a
  memory-safety fault on the planner's path or a miscompilation: its crash report is kept.
- **A compile error inside a closure inside an inlined loop** (WS-K90's review): a debug build's
  code generator underflows its loop depth on that error path (`1 to: 3 do: [ :i | 3 ifNotNil: [
  :v | v := 4. [ v ] ] ]`); a release build reports the error as it should.
- **Round PF's leftovers** (WS-K84, WS-K87): a class's save takes longer the more methods it has
  (about 50 ms with none to 430 ms at 260, at opt-level 1, in interpreted Smalltalk), worth a look
  at application size; the compaction's own `verify_marked` as a phase of its job (about 6 % of a
  verifying form) and verify_heap's first walk in parts (about 3 %); the run-chain tests excuse a
  slide whose threads did not run side by side and alike, so a defect that delays a helper only
  now and then passes them (stated in their comment, tallied in the check's log).
- **WS-K96's leftovers:** a one-way actor turn that fills the heap through its own frames reports
  its line, but its reporter gets no `ResourceExhausted` (the description cannot be built while the
  turn's frames root what it allocated; emptying them first, as `Process::empty` does, is untested);
  a transactional operation's member out of memory in a retried transaction is not forced by a
  test.
- **Tests under load:**
  `McpEndpointTest>>testTheSeamHasNoSecondPath` timed out once under a profiler (WS-K87), and
  `SharedCopyTest>>testDeepCopiesOfSharedCollectionsUnderCommitsKeepTheirInvariants` and
  `CorpusParseTest>>testParsesClassGroup15` reached their 10 s in the check's verifying forms at
  15 workers beside two other checks (WS-K91), each passing alone; a bounded look (D75) at each.
  Two more on main as on the young space's branch: a Level 0 debug assertion in the unwinding
  (`unwind.rs`) under heavy load, about once in 1 400 runs on either, and
  `McpEndpointTest>>testTheLoopHandsACancelWhenTheEvaluationsPidIsRecorded`, which timed out at
  10 s once in a check's verifying leg and not again in 5 900 runs beside six suites. On a second
  build machine under a load of 88 to 355 (2026-12-17, and at about 290 on 2026-12-22):
  `ConcurrencyFacilitiesTest>>testUnitsLeftSealedAndDiscardsRetireWithTheirOwners`
  timed out at 10 s in the JIT's parallel leg at 31 workers, the oracle passing it. Two of
  mt-heap's `shadow_tests` fail at times on a heavily loaded machine and pass alone:
  `a_near_whole_slide_runs_its_chain_within_n_over_t_and_the_cap_with_a_buffer_a_thread` and
  `copy_threads_raised_at_run_time_find_their_buffers` (WS-S3's look). And mt-heap's library tests
  built with `gc-census` and the verifiers together, no form of the check's, fail at times with an
  index out of bounds: that measuring build keeps its remembered sets per process, not per heap.
- **An interrupted release gate leaves its side-by-side parts running**: `scripts/release-gate.sh`
  ended on SIGINT, its stage gates and soaks went on until they were stopped by hand (seen in a
  rehearsal of 0.9.0's gate); `check.sh` stops its own.
- **Two tests of the `SystemChangeNotifier` do not repeat with their seed** under the reference
  executor: `SystemChangeNotifier >> life` subtracts two readings of the real clock (found by the
  review of slice WS-WK; with both fixed every run of the soak list repeats). A clock of the
  scheduler's, or a life the tests set, would.
- **Three tests pass with their first seed only**, under the parallel executor:
  `McpEndpointTest>>testAPrimitivesChangeIsAnInstalledEntry`, `testEveryChangeGoesThroughTheJournalsOneSeam`
  and `ToolSessionTest>>testListsTheStreamNewestFirstWithTheVersionsOfAChange` leave changes behind
  that their second seed meets. The checks and gates run them with one seed.
- **Two runs of the whole suite under `--level0` differ in a few tests' checkpoint counts** (found by
  RV-M2 and WS-M2, on the tree before 0.9.0 as well; every outcome the same): both runs that were
  followed part first in the turns `BehaviorSnapshotTest>>testMethodDictionarySnapshotsStayConsistentUnderInstallsAndRemovals`
  leaves over (269 to 290). What moves that count is not known; a bounded look (D75).
- **`do:` over a hashed collection with the JIT off** (WS-K100's walk; WS-M3's hold): 1.011 to 1.016
  of the slot order's time at 2¹⁴ and at 2²⁴ slots alike, so the walk's own code and not the memory;
  with the JIT on 1.002 to 1.009. An open look (D75).
- **The threads a collection plans on today's image** (WS-M3's hold; ADR-038's notes of the slice):
  min(knee, L ÷ V₀) with the symbol table's array counted in L, so that at a knee of 15 a collection
  plans 15 threads where it planned 12 before 0.9.0, and a pause's p99 is 0.85 ms for 0.68; at a
  knee of 8 it is 0.63 for 0.62. Slice WS-S3c took the array out of L, and WS-M3's last hold read
  it: the threads of before 0.9.0 at every knee and V₀ both trees met, and a pooled p99 1.060 of
  what it was then, for 1.273. The median pause stays 0.018 ms longer.
- **The settings a measurement drops are listed in several places** (`check.sh`, the gates,
  `baseline_check.py`, `level0_diff.py`; WS-M2 found three gates behind): one list in `tools/` that
  the scripts read.
- **A re-form's rebuild of the symbol table** (ADR-038's notes of slice WS-S3) is one thread's: 2.9 %
  of the re-form's stop in today's image, 13.6 % at 10 000 classes and 18.6 % at 30 000 (0.3, 4.5
  and 11.9 ms of 10, 32 and 65 ms, counted, for scale only). It places each Symbol by those before
  it, so it is another algorithm than the shared weak pass; only `RuntimeDiagnostics
  collectCodeGarbage` leads a re-form.
- **Level 0's tables at run time** (WS-K82): sized when the session opens, so an application
  loaded into the image later keeps the start-time sizes; growing them on evictions is the option
  left.
- **`ActorReclamationTest>>testFarMoreActorsThanTheCapacitySpawnAndCloseInOneSession` under load**
  (WS-K83's sweep): 50 to 90 ms on a quiet machine, 2 to 8 s beside other builds' tests, against
  its 10 s limit; it timed out at four salts in one loaded window and passed alone. A bounded look
  (D75) at what it waits for.
- **A global the runtime looks up by name** (found by WS-K76's review; 0.8.1's known limits):
  rebinding one, `Smalltalk at: #TransactionEffectError put: 3` say, stops the VM at its next use
  with a fatal error. The runtime's well-known classes want a binding of their own, or a refusal
  to rebind them.
- **A deep copy into a shared region** (WS-K75; 0.8.1's known limits): `aSharedRegion
  allocateDuring: [ anOwnedGraph deepCopy ]` raises `BoundaryViolation`, since the walk's map and
  the shallow copies would hold the caller's objects from the shared region.
- **The witness datum filter:** a candidate's witness log deduplicates its datums through a 64-way
  direct-mapped filter keyed on the object's address and the datum (`tm::WitnessEntry::way`), the
  pattern WS-K71 replaced in the read set. A candidate that re-scans more than 64 locations takes
  a new entry on most of its re-reads, fills `WITNESS_ENTRIES` (2^16) after about 65 000 reads
  and re-runs as the head at its turn: speculation lost, never a failure (ADR-020 F.6 and its
  amendment of WS-K71). The read set's exact index does not carry over directly — the filter keys
  on addresses, which a collection moves, and holds datums, not versions —, so an exact index of
  its own, keyed by identity hash, unit and datum, is the fix.
- **Level 0 and a child's fresh objects:** a structured child's new objects are never admissible
  operands of a speculative attempt (`mt-interp`'s `level0.rs`, the operand checks), though the
  child may write and copy them. Whether admitting them pays is for the Level 0 stream.
- **The Claude Code walkthrough:** parts 5.5 to 6 of the administrator's walkthrough await their
  next session, with WS-MC5's fixes in place (D160). They cover:
  - the take-over's notice to a session attached before the writer ends;
  - a third start and kill;
  - an approval left unanswered.
- **The reference executor with a Level 0 form:** every collection copies at one thread, a rule
  made for the old method cache's dependence on addresses. Whether a seed repeats at every
  copy-thread count with the identity-hash cache, so that the rule may go, is to be measured
  (ADR-026's notes of WS-SC1, finding 3).
- **macOS `calloc`:** it clears a freed block it reuses in full, so a heap made after another was
  dropped clears two of the allocator's zeroed blocks whole:
  - the class table's 40 MiB as it is made (a second default heap 42.7 MiB resident, made in
    1.7 ms);
  - where heaps compact, the side tables' about 46 MiB at its first compaction.

  Mappings for these tables would widen the gap (ADR-032's notes of WS-K30 and WS-K37).
- **The attempt gate's floor:** `scripts/check.sh` asks each JIT lane for at least one entry into
  compiled attempt code (WS-J3b3), which catches attempts run interpreted, not a loss of one kind
  of attempt (family members, `atomicNested:` layers) among tens of thousands of entries; a floor
  as a share of the entries, as the exit stress's ratio is, would (WS-J3b3's review, note 1).
- **`tag:`'s refusal:** `Exception >> tag:` refuses in a class whose `tag` is its own, found by
  `whichClassIncludesSelector: #tag`; an application subclass that overrides `tag`, even calling
  `super tag`, refuses `tag:` too (WS-L1a's review). A marker of its own would be exact.
- **The member test at scale 1:** `run_quanta` loads a process's bottom frame each quantum outside
  an attempt to find a family member (WS-J6b), with the JIT off too, where it changes nothing; a
  guard on the scale would make the JIT-off path exactly 0.8.0's code (WS-J6b's review).
- **WS-K67:** `ToolSessionTest>>testCountsTheWorkersOfAParallelCollect` fails under `--workers 2`
  on the administrator's Windows machine, on 0.8.0's tree too, with the JIT on and off: its branch
  for fewer than 4 workers assumes that no member runs while the test asks, which two workers do
  not keep. A fix of the test.
- **A class moved to another package over MCP** (found by TESSERA, 2026-12-15): `define_class` with
  another `#package` writes the new file and asks for the old one to be removed by hand, since the
  sources writer deletes no file; removing it makes the project diverge, and the next write waits
  for an `adopt_changes` that does not say what a removed file whose class now lives elsewhere
  does. The move should delete the old file itself, as the image knows the class moved, or
  `adopt_changes` should say that such a removal changes nothing.
- **An MCP reconnect:** after a client's reconnect, an old server's supervisor was seen alive for
  over a minute; WS-K63's bound starts at the end of its input, which the client may not have
  closed. To be told apart (the supervisor's standard input) when it is next seen.
- **The `Float` row:** a `Float`'s boxed result is completed as a value whose hash goes through
  big integers, half the `Float` row's time (WS-J0A). It is a fix of its own, outside the JIT.
- **A process-local store under restricted Level 0:** `processLocalSet` (and the other
  process-state rows) have no speculative form, and one store at a test's start moved Level 0's
  schedules from the reference executor's in seven family tests (0.8.1's release gate; the test
  default of `Random` is now made at its first use instead). Whether a process-local store can be
  admitted, or its guard kept from moving the seeded schedule, is ADR-022's to decide.
- **The other arrivals' wakes:** an invalidated member is now woken after its owner's
  `#childInvalidated` (0.8.1's gate, F-34.3-058); the establishments (`establish_exhaustion`, the
  turn's) still wake before `#childEstablished`. No test asserts that order today; the same
  order there would keep a checkpoint's pass ahead of the member's continuation.

## Open questions for the administrator

None on the Foundation: the four that stood here are decided (D247 to D250) and come with 0.11.
- **The decision queue:** no question in it is open. Its thirteen items are decided
  ([decisions.md](decisions.md), "The decision queue").

## Done

Each row's detail is in its design records, its release's CHANGELOG entry (compressed as releases
age, in full in the release's tag) and `git show v0.4.0:docs/maintain/roadmap.md`.

| Milestone or round | Release | Done | Design records | What it brought |
|---|---|---|---|---|
| M0 Foundation | — | 2026-10-17 | ADR-001 to ADR-008 | the repository, the specification, the workspace, the conformance matrix and four spikes |
| M1 Executable reference core (stage 1) | — | 2026-10-17 | ADR-009, ADR-010 | the corpus compiled into an image, the interpreter, process-owned regions, the web tools |
| M2 Scheduler and independent concurrency (stage 2) | — | 2026-10-18 | ADR-011 to ADR-015 | the reference and parallel executors, futures, tasks, shared storage; immutable temporaries, `under:` plans, sealed class-side state |
| M3 Actors (stage 3) | — | 2026-10-18 | ADR-016, ADR-017 | actors, turns and mailboxes; the system services as actors |
| M4 Structured execution (stage 4) | — | 2026-10-19 | ADR-018 | grants, borrows, allocation leases, task scopes, parallel collections |
| M5 Transactions (stage 5) | — | 2026-10-21 | ADR-019 | `Transaction atomic:`, one transactional memory with strong isolation, failure export |
| M6 Closed parallel transactions (stage 6) | — | 2026-10-23 | ADR-020 | closed child transactions in families, the speculation window |
| M7 First outcome | 0.1.0 | 2026-10-28 | ADR-021 | the in-image compiler at the fixpoint, code modification, the editing browser, the release gate |
| M8 Restricted Level 0 (stage 7) | 0.2.0 | 2026-11-02 | ADR-022, ADR-023, ADR-024 | `--level0`, weak references, the Windows version |
| The platform study | — | 2026-11-04 | ADR-025 | one measurement set on three machines, and placement; measuring only |
| The platform levers | 0.2.1 | 2026-11-06 | ADR-026 | the release build in one codegen unit; Windows' timer thread |
| The levers' follow-ups | 0.2.2 | 2026-11-07 | ADR-027 | Windows' heap access path; `--zeroed-semispaces` |
| M9 Broader Level 0 (stage 8) | 0.3.0 | 2026-11-10 | ADR-028 | `--level0=broad` |
| The Level 0 levers | — | 2026-11-10 | ADR-029 | a study, closed and nothing built (D81) |
| The collector's evidence round and build (steps R0, R1P) | 0.4.0 | 2026-11-17 | ADR-030 and ADR-030A (both parked), ADR-031, ADR-032 | parallel copying alone (D93): the count-up, the heap rule and its ceiling |
| The checks side by side (WS-K22) | 0.5.0 | 2026-11-17 | ADR-021's WS-K22 amendment | `scripts/check.sh` in lanes, the release gate in phases, the same coverage; 1000 seeds kept (D112) |
| 0.4.0's leftovers in tests and comments (WS-K21) | 0.5.0 | 2026-11-17 | ADR-028's and ADR-032's WS-K21 notes | three mt-heap tests robust under `--release`; three Level 0 tests hardened; comments cite decisions by number |
| One attempt's large graph (WS-R1P.10) | 0.5.0 | 2026-11-17 | ADR-032 A.4's WS-R1P.10 amendment and notes | batch claims of a label's objects: inside its attempt the 128 MiB graph pauses 5.19 ms at 15 copy threads, where 0.4.0 paused 375 ms; on x86-64 4.6 ms at 63, where 0.4.0 paused 53 ms |
| Windows' processor groups (WS-N5) | 0.5.0 | 2026-11-20 | ADR-024's section "Windows' processor groups for the workers" (D123) | the default 63 workers and Windows' own placement at every count; the spread in the measuring build `worker-groups` alone |
| Sliding compaction (step RC) | 0.5.0 | 2026-11-21 | ADR-034 | a full collection compacts the heap in place where its copy would not fit under the ceiling, `--gc-compact auto` the default: a live set up to about 98 % of `--heap-limit`; on Windows the commit charge within the ceiling |
| Zoning's evidence round (step RZ) | — | 2026-11-22 | ADR-033 A to F, "Outcome", "Stage C, the frozen code region" | the store site a no-op (released in 0.5.0); stages I and T prototyped and read on a branch, not built (D135) |
| Shadow slides (WS-RC6) | 0.6.0 | 2026-11-21 | ADR-034 A.4's amendment (D132) | the slide's chains of waits bounded at 256 regions, 0.5.0's known limit |
| Stage C, the frozen code region (step RZB) | 0.6.0 | 2026-11-26 | ADR-033 "Stage C's build" (D135, D136) | the image's code in a region no collection copies or traces, on by default, `--gc-frozen-code off` its opt-out; the re-form `collectCodeGarbage`; the verifiers as gates; on macOS and Windows |
| The method cache of two ways (WS-SC1) | 0.7.0 | 2026-11-27 | ADR-026 B.5 as amended for 0.7.0 (D153, D159) | 1 024 sets × 2 ways by the selector's identity hash: hits no longer follow where selectors lie, the `Plain` loop's cost with the frozen code region gone (D152's known limit) |
| Claude Code with a running image (MCP's own release) | 0.7.0 | 2026-11-29 | ADR-035 (D119, D122, D140) | `manytalk mcp` and `serve --mcp`, the plugin `manytalk` and its guide, recovery and supervision, several writers on one image with notices, a gate and the user's approvals, files on disk taken in on the user's word, a read-only process taking writing over; on macOS and Windows |
| A cheaper interpreter step (T0) | 0.8.0 | 2026-12-01 | ADR-036 question 7 (D164); ADR-005's amendment of WS-T0 | the frame's bytecodes located once per activation, the decode inlined: `Plain` at 0.70 of the step's time on the release machine, 0.83 on Windows; behaviour and layouts unchanged |
| The JIT's design round (step J0) | 0.8.0 | 2026-12-02 | ADR-036 (D163, D164, D167) | where the interpreter's time goes (WS-J0A, the measuring build `interp-stats`), the design and its eight questions decided, a spike on arm64 read go (WS-J0C: `Plain` at 0.17 of T0's time), the administrator's go |
| The JIT (steps J1 to J5) | 0.8.0 | 2026-12-07 | ADR-036 (D164, D171 to D173) | the crate `mt-jit`: every method compiled at its first activation, on arm64 macOS and x86-64 Windows, inside a transaction's attempt too, on by default under the parallel executor; `Plain` at about 0.29 of its interpreted time |
| The JIT's quantum (WS-J6, WS-J6b) | 0.8.1 | 2026-12-09 | ADR-036's notes | the parallel quantum as long in time as the interpreter's: the three §34.4 checks hold with the JIT on |
| Round L's first library slices (L0, L1a, L1c) | 0.8.1 | 2026-12-09 | [library-audit.md](archive/library-audit.md) (D174 to D176) | the everyday protocol of objects, numbers, collections, strings and streams; `ScaledDecimal`, `Random`, `Point`, `Bag`, `SortedCollection`, `Stack` |
| The size audit's first fixes | 0.8.1, 0.8.2 | 2026-12-18 | [size-sensitivity-audit.md](archive/size-sensitivity-audit.md) (D179, D185) | transactions, Level 0's tables, the JIT's region, loads, builds and the test runner at 30 000 classes |
| Round PF, the check and the builds | 0.8.2 | 2026-12-18 | D187 | `scripts/check.sh` in about 5 minutes where it took 31, no coverage traded; thin LTO; `manytalk test --jobs N` |
| Round GC0, the stops inside requests | 0.8.2 | 2026-12-18 | ADR-032 E.10 (D189) | an MCP endpoint that waits for events, the idle trigger, `ifNil:` inlined |
| The process-local young space | 0.8.2 | 2026-12-18 | ADR-037 (D193, D195 to D197) | `--low-latency`, off by default: each process collects its short-lived objects without stopping the others |
| Low space | 0.9.0 | 2026-12-23 | ADR-032 E.11 (D200) | the almost-out-of-memory signal: standard error, `RuntimeDiagnostics lowSpace`, MCP clients and browser tabs |
| Round PF's second round (C1 to C3) | 0.9.0 | 2026-12-23 | ADR-006, ADR-011 A.2 (D205) | trusted reads in one locate, resized objects with their logical size, stopped workers that sleep |
| Hashed symbols and method dictionaries | 0.9.0 | 2026-12-23 | ADR-038, ADR-039 (D201) | image format 2: loading a class, making a Symbol and finding a method cost the same at every size; a method cache of the image's size |
| What 0.9.0 left (WS-EN, WS-CX, WS-LIM, WS-WK, WS-MT) | 0.9.1 | 2026-12-23 | ADR-003, ADR-011, ADR-035 (D209, D211 to D213) | cleanups run whole and an accepted cancellation goes on; limits answer beside a cleanup that never ends; six stale references rooted, five of them in every release since 0.1.0 |
| The changes to the Foundation | 0.10.0 | 2026-12-27 | ADR-040 to ADR-042; ADR-018, ADR-019 (D221 to D255) | restarts and restart offers, answer plans, supervised children, a task scope that its owner cancels, array literals as values, stricter rules for transactions, cleanups and cancellations; image format 3, a full §34.4 baseline |
| Repairs of 0.10.0 | 0.10.1, 0.10.2 | 2026-12-28 | ADR-003, ADR-011, ADR-018, ADR-019, ADR-040, ADR-041 (D258, D260) | nothing of an unfinished transaction or of another process gets out; a recursion without an end and a number too large end their own process, not the program |
| TESSERA and the first two parts of what 0.10.0 left | 0.11.0 | 2026-12-31 | ADR-T01, ADR-018, ADR-003, ADR-004 (D256 to D262) | remote objects as an experiment in the repository; parts of a shared collection lent; secured connections; source text and numbers of any size in short steps; image format 4, a full §34.4 baseline |
