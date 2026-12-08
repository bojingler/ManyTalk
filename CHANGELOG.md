# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on. Older entries are compressed as their releases age; each release's tag holds its
full entry, `git show vX.Y.Z:CHANGELOG.md`.

## [Unreleased]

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
  `fminDenormalized`). `deepCopy` (D174 (3)) copies the receiver and each identity object the
  caller owns that it reaches, once each, keeping sharing and cycles, and answers values,
  read-only objects, classes, others' objects and the protocol objects as themselves; it asks
  the new primitive `objectIsOwned`, and `isNested` the new primitive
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
  atRandom`, draw from the process's default generator, which `TestCase` seeds before every test
  from the run's seed, inside the test's handlers. A process the test forks seeds its own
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
- Compatibility rows 42 to 49 (the audit's P3 to P10); rows 10 and 12 now `kernel`.
- `docs/library-audit.md`, round L's audit (slice WS-L0; D168): the corpus against the public ANSI
  draft's protocols, selector by selector — 522 entries of 93 protocols, 291 present, 20 different
  and 211 missing —, and against 245 everyday selectors of Pharo 12 and VisualWorks 7.x — 97
  present, 5 different, 143 missing —; the defects met on the way (among them a non-resumable
  `ZeroDivide`, `//` and `rem:` by a float zero raising a plain `Error`, and
  `WriteStream on: StringBuilder new` failing); the exact scope of slices L1 (in two parts, L1a
  then L1c), L1b, L3, L4, L5 and L6; eight decisions for the administrator before L1, each with a
  recommendation; ten proposed compatibility rows.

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

- `docs/compatibility-plan.md`: row 19 plans `SortedCollection`, `asSortedCollection` and
  `asSortedCollection:` for the kernel in slice L1c (D168), in-place `sort:` staying the parcel's;
  the plan links the library audit.

### Fixed

- `Float >> integerPart` answers a `Float` (`-2.5 integerPart` is `-2.0`), as ANSI, Pharo and
  VisualWorks; it answered an `Integer` (slice WS-L1a).
- `//`, `\\`, `quo:` and `rem:` signal `ZeroDivide` for a float zero divisor, as for an integer
  zero; they raised a plain `Error` (`cannot truncate Infinity`) (slice WS-L1a).

## [0.8.0] - 2026-12-07

ManyTalk 0.8, the JIT's release (ADR-036; the administrator's decisions D163, D164 and D167): a
baseline JIT compiles each method and block, at its first activation, into arm64 code on macOS and
x86-64 code on Windows, onto the interpreter's own frames — its sends and returns through inline
caches, its blocks, and code inside a transaction's attempt —, the answers, exceptions and step
counts the interpreter's. **It is on by default under the parallel executor** (`--parallel`,
`--workers N`; D164 (2)), and `--jit off` is the opt-out. Every session command's default executor
is still the reference executor, which never compiles: a plain `manytalk run`, `test`, `serve` or
`mcp` stays interpreted, and so does the Claude Code plugin's server. The interpreter itself takes
about 0.70 of its time on `Plain`'s loop, and the problems 0.7.0's known limits named in the MCP
commands are fixed. The language, Level 0's two forms (which run interpreted) and the collector are
0.7's. For macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and
runtime layout 10 as in 0.7. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the
archives `manytalk-0.8.0-macos-arm64.tar.gz` and `manytalk-0.8.0-windows-x86_64.zip`, which replace
0.7.0's as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows),
`kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`, `THIRD-PARTY-NOTICES.txt` and the documents,
each with its SHA-256 beside it.

### Added

- **The JIT** (ADR-036; slices WS-J1a to WS-J3b3). `run`, `test`, `serve`, `mcp` and `verify
  --fixpoint` take `--jit on|off` (and `MANYTALK_JIT`). A session with the JIT runs each method and
  block, at its first activation, as machine code compiled from its bytecodes by templates on the
  interpreter's own frame records and value stack: temporaries and instance variables through
  ADR-002's check inline, literals and sealed globals, the special selectors' SmallInteger and
  identity cases, jumps with their polls, closures' creation and the outer temporaries' stores. A
  send tries its worker's inline cache and enters the callee's code, a miss going through the
  interpreter's own send; a return goes on in its caller's code. Inside a transaction's attempt a
  method runs code compiled for the attempt (D.3), which compares the code-modification epoch at its
  sends, backward jumps and sealed global reads and makes an owned store inline into an object the
  attempt allocated, through the interpreter's store with its undo entry otherwise. `thisContext`, a
  non-local return and the global stores stay the interpreter's, and every exit leaves an
  interpreter frame at its `pc`, the interpreter going on there. The code lives in one region per
  process shared by the workers, compiled once; a full region (`MANYTALK_JIT_CODE_BUDGET`, 64M by
  default) is flushed whole in a world stop. On macOS on arm64 the region is a `MAP_JIT` mapping,
  W^X per thread; on Windows on x86-64 one section mapped writable for the compiler and executable
  for the workers, with unwind data registered, refused with a notice under Arbitrary Code Guard.
  Elsewhere the session runs interpreted. With the JIT on, one worker, on the release machine
  `Plain`'s loop takes about 0.29 of its interpreted time, `send` 0.08, json 0.40 and the compiler
  0.50, and inside one attempt `Plain` 0.31 and the compiler 0.53; on the administrator's Windows
  machine, at its two layouts, `loop` 0.049 and 0.052, `send` 0.067 and 0.069, `Plain` 0.30, json
  0.40, the compiler 0.52 and `Float` 0.768 and 0.825 (the JIT-off build at the first layout reading
  slower, a layout's swing that row had shown before), and inside one attempt `Plain` 0.33 and 0.32
  and the compiler 0.54 and 0.55, `tx_costs`' attempts of 1 000 operations 0.31 to 0.71 (slice
  WS-W7; `crates/mt-conformance/benches/RESULTS.md`, the J sections).
  `MANYTALK_JIT_STATS` writes the JIT's counts as a command returns; `MANYTALK_JIT_STRESS=exit`, a
  test setting, exits at every entry point. A new crate, `mt-jit`, holds the arm64 and x86-64
  encoders and templates (ADR-007); the process's stacks and frame record are `#[repr(C)]` in every
  build (ADR-003's amendment), the runtime layout's number unchanged.
- **The JIT's correctness runs as gates of `scripts/check.sh`** (ADR-036 B.8, B.11; slices WS-J1c,
  WS-J3b3): the image suite, the stage-6 soak's selection, the Level 0 workloads and E.5's rows —
  five of them inside an attempt — under the JIT, paired outcome by outcome with the reference
  executor's by `tools/level0_diff.py`; the exit stress with the flush and moving collections; the
  verifying binary with the JIT on; each run having compiled and entered code, attempts' code
  among it. `MANYTALK_GC_STRESS` that is no whole number is now reported and ignored.
- **The release gate runs the release as it ships, the JIT on by default** (ADR-036 F; slice
  WS-J5a; `docs/conformance.md`, "The gate with the JIT on"): its parallel runs that state no
  `--jit` run compiled code, four runs keep the parallel interpreter beside them — the stage-6
  soak's selection and the fault-injection soak's, in the fault-injection build, over seeds 1 to
  min(N, 100), the fixpoint and the statement, each at `--jit off` —, and step 3's `jit-default`
  checks that the default compiled where the JIT compiles and that the reference executor and
  `--jit off` did not. The release gate and the stage-5 and stage-6 gates unset the JIT's settings
  at their start.
- **`THIRD-PARTY-NOTICES.txt` in the repository, beside `LICENSE`** (the administrator's decision
  D161; slice WS-K52): both release targets' notice in one file, which `scripts/check.sh` keeps
  equal to what `tools/third_party_notices.py` writes. Each archive still carries its own target's.
- The readings, numbers only, in `crates/mt-conformance/benches/RESULTS.md` (nothing of them ships):
  where the interpreter's time goes, with the measuring build `interp-stats` (WS-J0A, D163); J0's
  spike of a baseline JIT, which read go by ADR-036 E.6 (WS-J0C; D167); the JIT's guard rows with it
  off and its readings with it on, on both machines (J1a to J3b3, WS-W4 to WS-W6). The design
  records since 0.7.0: ADR-036, the JIT (Accepted, D167), its amendments of ADR-002, -003, -005,
  -007, -011, -015, -019, -020, -022, -024 and -028, and the slices' notes.

### Changed

- **The JIT is on by default under the parallel executor** (ADR-036 F, the administrator's decision
  D164 (2); slice WS-J5a). `--jit` defaults to `on` wherever `--parallel` or `--workers N` runs the
  parallel executor; `--jit off` or `MANYTALK_JIT=off` turns it off. Every session command's default
  executor is still the reference executor, which never compiles: a plain `manytalk run`, `test`,
  `serve` or `mcp` stays interpreted, without an error or a notice, and so does the Claude Code
  plugin's server, which passes no runtime option; `--jit on` beside the reference executor stays a
  usage error. The one notice that the JIT is off is given where the session asked for it (`--jit
  on`, `MANYTALK_JIT=on`) or where a system the JIT is built for refused it; where this build makes
  no JIT (Linux, Windows on arm64) the default runs interpreted without it. **Its memory:** each
  parallel session that does not opt out makes the JIT's code region before anything runs, 64 MiB
  of address space (`MANYTALK_JIT_CODE_BUDGET`) and 4 KiB of trampolines; on macOS the pages are
  committed as code is written, on Windows the region is one section backed by the paging file and
  mapped twice, charged to the commit limit whole when it is made — about 64 MiB of commit charge a
  parallel session beside the heap's. `--jit off` makes no region, nor does a session under either
  Level 0 form, which compiles nothing (`docs/cli.md`, "The JIT").
- **A cheaper interpreter step** (ADR-036 question 7 (b), the administrator's decision D164 (7);
  slice WS-T0): each worker keeps the places of the bytecodes it ran last while no collection has
  moved them, and the decode is inlined into the step. On the release machine `Plain`'s loop takes
  0.70 of its time, the compiler 0.74, json 0.72 and the reference suite's ten heaviest tests 0.73;
  on the administrator's Windows machine `Plain`, the compiler and json 0.83, 0.83 and 0.80; no row
  is slower. The bytecode, the image format and the frame record are unchanged.
- **The ownership test inside an attempt made cheap** (slice WS-J3a; ADR-019 B.8, C.2 and ADR-020
  A.5 amended): an attempt continues in the chunk it left when it is attached again, and the test
  tries the range of its last hit first, so that an attempt's own cost over the same loop outside
  falls from 45 % to 1.6 % on `Plain` and from 37 % to 2.6 % on the compiler.
- **`String >> at:` costs constant time a character in a loop over a String with characters beyond
  ASCII** (slice WS-K54): each worker remembers its last position in the last few such Strings it
  read, where every `at:` decoded from the first byte, a quadratic loop that took 30 % of the
  reference suite's ten heaviest tests.
- **The Claude Code guide says that the plugin's server runs the reference executor, and how to have
  more workers** (the administrator's decision D170; slice WS-CC4): `image_info`'s `executor` and
  `workers` say which runs; the guide's section 5.2 gives an entry of one's own with `--workers N`
  or `--parallel`, which bring the JIT, and the workflow skill teaches Claude the same steps. No
  manifest, option or behaviour of the plugin changed.
- **`docs/web-tools.md` in two parts, with a screenshot of each tab** (slice WS-K57): *Using the
  tools* for the page's user, one section per tab, and *Reference* for developers. The archives
  carry the seven screenshots with `docs/` (about 6 MB).
- **The §34.4 checks' bodies are sized by their duration** (the administrator's decision D171;
  slice WS-J5b; ADR-018 G.5, ADR-020 Q.2, ADR-021 D38). G.5's "1, 10 and 100 µs" bodies were fixed
  iteration counts, G.5's interpreted rate of M4: T0's interpreter ran a "10 µs" body in 5.19 µs
  and the JIT in 0.51 µs, so that the release gate's three checks read 2.55×, 2.00× and 0.34× with
  the JIT (8.80×, 7.28× and 3.55× without it) with nothing regressed. `family_costs` now chooses
  the iterations per body before its timed runs, in the same binary, JIT setting and worker count,
  so that each body takes its nominal duration within ±5 %, and prints L and the body's measured
  duration beside each speed-up; `tools/baseline_check.py` fails a check from 0.8 on whose recorded
  body lies outside its nominal ± 10 %. The ratified criteria stay 8× and 7×; D38's, 5× (D46) as
  D171 left it, is 2.5× for the 0.8 series by D172 (below).
- **The §34.4 checks bind with the JIT off** (the administrator's go/no-go of ADR-036 F, D172;
  slice WS-J5c). The JIT stays on by default. The release gate's three checks measure the runtime's
  parallel machinery and bind with `MANYTALK_JIT=off`, the JIT-on readings recorded beside them. On
  the candidate df19e2d0, 15 workers, the JIT off and on, the bench's `scaling` rows read G.5's
  10 µs bodies outside a transaction at 10.19× and 7.20× (at least 8×) and Q.2's 100 µs bodies
  inside one at 8.66× and 8.31× (at least 7×); D38's 10 µs bodies inside one read 3.02× and 3.27×
  in the cold doits, and 2.93× with the JIT off in the bench row that step 5 reruns. From 0.8 on
  `tools/baseline_check.py` reads each check's first number in the last checks table, the JIT-off
  arm's, the JIT-on arm's in parentheses beside it; its `--with-benches` reruns the bench with
  `MANYTALK_JIT=off` and without the caller's other `MANYTALK_JIT*`, `MANYTALK_GC_STRESS` or
  `MANYTALK_GC_FROZEN_CODE`, and fails on the release machine a bench whose header names another
  arm or none. D38's check is 2.5× for the 0.8 series (known limits below).
- **0.8.0's §34.4 baseline** (slice WS-P14; ADR-021 E; D164 (8)), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s sections "ManyTalk 0.8: the §34.4 baseline (release
  candidate df19e2d0)" and its idle rows': every category in two arms, the JIT on as it ships and
  `MANYTALK_JIT=off`, at both code layouts, beside 0.7.0's; the rows no JIT setting reaches (the
  in-process ones, the reference executor's, Level 0's idle rows) read once. Measured on the night
  of 2026-12-06 under D55's quiet rule, Level 0's idle rows in D150's form. Two bounded looks
  (D75) after its first hold: D38's lower ratio is the check's composition, not a regression, and
  G.5's with the JIT on is each element's entry into compiled code (known limits below).
  `tools/baseline_check.py` passes on it.
- The staged-conformance statement is ManyTalk 0.8's, its scope 0.7's: `StagedConformance current`
  answers the version `'0.8.0'`.
- **The plugin's workflow skill says what a made-up `client` does** (the administrator,
  2026-12-06): `open_workspace` drops an id that is not the session's without an error (`client`
  null, `clientRefused` false, kept as built by D166), so the workspace is a writer of its own and
  is never offered "don't ask again"; a missing grant is diagnosed from the answer's `client`.

### Removed

- Support for 0.7.x: only the current series, 0.8.x, is supported (the administrator's decision
  D45).

### Fixed

- **0.7.0's known limit, the MCP commands' problems** (the administrator's decision D160; slice
  WS-MC5): a method whose source begins with a comment is written to a Tonel file the next start
  reads (since 0.1.0: the writer took the pattern as the source's first words, and the next start
  failed until the file was repaired by hand), the writer refuses to write a file whose new text
  would not read back, and a start that meets an unreadable file names the definition; the browser
  tab of the plugin's `browser` option outlives a rewind and a restart, the image serving the page
  again on the same port under the same token; the guide names all four options for a command-line
  plugin install; `save_method`, `define_class` and `define_package` say `"absent"` in quotes for a
  new target's `base`; a checkpoint's label right after a turn's end closes a unit of its own, and
  `image_info`'s journal lists the last units with their labels; an answer in the browser page
  reaches the model's repeated call.
- **`manytalk test` honours a test class's `isAbstract` and `testSelectors`**, as the MCP tool
  `run_tests` does (slice WS-K64): a class that narrows itself to its own tests no longer runs its
  inherited ones, nor an abstract class's tests in it. The kernel's 2,139 tests are unchanged.
- **A `manytalk mcp` whose input ended no longer waits without end for an idle image that never
  stops** (slice WS-K63): such an image is killed 5 s later as a hung one (the supervisor's new
  limits `stop` and `progress`, `MANYTALK_SUPERVISOR_LIMITS`), the calls queued before the end still
  finishing while each answers within 5 s.
- **On macOS, a read of a network connection shut in both directions answers the bytes still
  buffered**, then end of file, as on Windows (slice WS-K55).
- **On Windows, a release build no longer takes `afterCommit` for a primitive it lacks** (slice
  WS-K61): the primitive table told a placeholder by its function's address, which the linker had
  folded with `afterCommit`'s; dispatch was right, `manytalk inspect` and the release statement test
  were not.
- Tests: nine tests of `CapturePlanTest`, `ActorTest` and `ActorMailboxTest` read their ledger
  baseline once the session-wide counts hold still, instead of depending on what earlier tests left
  running (slices WS-K58, WS-K58b); `manytalk mcp`'s `SIGHUP` test fails at once, saying so, where
  `SIGHUP` is ignored (slice WS-K62); `HttpServerTest`'s listener actor binds a port the system
  chooses, where a fixed 8799 met another run of the suite binding it at the same moment — the
  release gate's three reference runs, side by side in its phase B, reach the test within seconds
  of each other — or a throw-away server of the same range (slice WS-J5a); `manytalk mcp`'s test
  of a signal after the end of the input signals 2 s after closing the input (6 s in a debug build)
  and checks that the saves still queued then outlast the progress limit, so that a deadline the
  answers did not restart would fail it, where under load its signal could reach the parent before
  the parent's reader had read the end (slice WS-J5a). The product is unchanged: such a signal is
  still taken as one before the end (a known limit below).

### Security

- **The token files of a killed or crashed server are removed at the next start** (0.7.0's known
  limit; slice WS-K53), rather than left holding a token no server accepts, which `manytalk mcp
  header --port` handed a client for whatever then listened on the port. Each token file has a
  holder record in `~/.manytalk/tokens/` that its server holds the system's lock on; every `serve`
  and `manytalk mcp --web-port` start removes the files of servers that are gone and names them, and
  `manytalk mcp header` refuses a dead server's token, exit 1
  ([docs/cli.md](docs/cli.md#token-files-a-kill-leaves), [SECURITY.md](SECURITY.md)).

### Specification

- None consumed since 0.7.0; the specification and the matrix's 311 rows are 0.7.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **What the JIT leaves to the interpreter** (ADR-036): the reference executor, every session
  command's default, never compiles, nor does a Level 0 session, either form (D.4 (b));
  `thisContext`, non-local returns and the global stores run in the interpreter, compiled code
  exiting to it there. Only macOS on arm64 and Windows on x86-64 compile; a Linux, macOS x86-64 or
  Windows arm64 build runs interpreted. A workload whose code outgrows the region's budget flushes
  and compiles again and again, each flush a world stop.
- **Rows the JIT reads slower**: inside an attempt the empty transaction reads 1.073 of its time
  before J3b compiled attempts on arm64 (1.056 and 1.038 at the two layouts, read again on a quiet
  night for 0.8.0's §34.4 baseline) and 1.032 and 1.005 on x86-64 (slice WS-W7) — an entry into
  compiled code and an exit an attempt. `SharedStorage`'s write outside any attempt, 1.062 at one
  layout in J3b3's reading, reads 1.004 and 1.025 there: not reproduced. With the JIT on against
  off at both layouts the baseline also reads `(Task execute: [ i ]) value` 1.06 and 1.08 and the
  collector's burst inside one transaction 1.06 and 1.09, callbacks into blocks each entered anew;
  and 60 values with the JIT on, 50 with it off, lie beyond 0.7.0's range slower or in neither
  direction, named in the baseline's "Rows beyond 0.7.0's range": none of these traced (D75). Half
  of the `Float` row's time completes the boxed result as a value whose hash goes through big
  integers, a fix of its own outside the JIT.
- **What the JIT's gates leave**: `scripts/check.sh` asks each JIT lane for at least one entry into
  compiled attempt code, which catches attempts run interpreted, not the loss of one kind of attempt
  among tens of thousands of entries.
- **The §34.4 checks bind with the JIT off** (D172; above): they measure the runtime's parallel
  machinery — its forks, transactions and joins —, and the JIT-on readings stand beside them as
  data: a cost the JIT alone adds to a check's row shows there, not in the release gate's verdict.
- **G.5's 10 µs bodies outside a transaction read 7.20× with the JIT on**, under the 8× that binds
  the JIT off (10.19×; D172). Each `parallelCollect:` element starts interpreted, then pays six
  helper sends and three entries into compiled code, about 0.9 µs more an element on one worker;
  the JIT on against off reads 1.07 on 1 worker, 1.22 on 8, 1.34 on 12 and 1.35 on 15. It is not
  compilation (the warm operations read the same) nor the efficiency cores. The entry cost per
  element into compiled code is the next JIT slice.
- **A parallel callback costs more with the JIT** (ADR-036 E.6): about 0.1 µs more an invocation,
  1.2 to 1.3 times the JIT off's (`tx_costs g5`, the explicit scheduling overhead), above E.6's
  1.05 for any row — the entry into compiled code and the exit, each invocation (D172).
- **Which sends Level 0 tries follows the image's layout** (both forms; ADR-022 H.2, H.3), as in
  0.7: a method is tried only where its worker's predictor holds a record of it, in sets that two
  other methods' lessons can hold until one of them changes or `RuntimeDiagnostics
  resetLevelZeroPredictor` runs; the answers are unchanged.
- **The method cache**, as in 0.7 (ADR-026's notes of WS-SC1; D159): on x86-64 at
  `--gc-frozen-code off` its key costs up to about 4 % on loops of hits (at `on`, the default, those
  loops run faster than 0.6.0's); under the reference executor with a Level 0 form every collection
  still copies at one thread; the cache is emptied at every collection; `--level0`'s idle cost on
  the `Plain` row read 0.92 to 1.95 points above 0.6.0's.
- **The MCP commands' guards are a mistake guard, not a sandbox** (D143; `SECURITY.md`), as in 0.7:
  an evaluation runs arbitrary code in the image, and the approval dialog holds only where no Claude
  Code `Elicitation` hook or SDK callback answers it — the browser page's approval is the answer no
  hook can give (D142). What an evaluation keeps is stated (D149): a message of a service's own
  protocol sent past its class side carries whatever words its sender writes, an evaluation may add
  methods to the kernel classes trusted by their class, and a class-side `initialize` the package
  manager runs may still notify a forged package record. Under one writer name two sessions working
  at once replace each other's code unasked (D146).
- **What the MCP commands leave to a restart or to the user**: `run_tests` is the application's
  quick check; kernel tests need `manytalk test`'s fresh process. A package added or removed on
  disk, and a change of a package's policies or `#globals`, are taken in by a restart from the files
  alone. A take-over recovers nothing of the killed writer's unfinished session. A server that
  outlives a `/mcp` Reconnect leaves the new one read-only until it ends. A token file written by
  0.7.0 or earlier, whose server cannot be told, is left and named. A termination signal that
  reaches `manytalk mcp` before its reader of standard input has seen the input's end — the client
  closing the input and signalling at once, or a loaded machine delaying the reader — is taken as a
  signal before the end: the image is told to stop at once and given 350 ms (1000 ms in a debug
  build), and calls queued behind the one under way are not answered; MCP's shutdown, which waits
  between the close and the signal, finishes the queue (slice WS-J5a's rehearsal).
- **On Windows, what the journal's access and the files' stamps leave** (ADR-035 J.8, K.8), as in
  0.7: a process that opened `build/journal/` before a start's check keeps what it opened, and
  whoever may rename `build/` may replace it after the check: a project folder other accounts may
  write stays theirs to change. On FAT or exFAT the journal stays every user's to read, said on
  standard error; under a console code page other than 850 the system programs' accented letters
  come out wrong; a file rewritten to the same size with its time set back on purpose, or a clock
  that runs behind, can hide a change until the next.
- **The frozen code region, as in 0.6** (ADR-033 H.5; D138): rung 10's churn may make one collection
  more with the region; on the administrator's Linux machine its longest pause passes 50 ms at `on`
  in runs whose count-up chose 8 copy threads; on Windows under the reference executor the churn
  commits 0.9 to 2.1 GiB more than at `off`, within the ceiling (D124). New code is folded in only
  at a re-form, so a session that installs code and never meets one copies it at every collection.
  `--gc-frozen-code off` is the way back for such a workload.
- **Where the heap compacts, its pauses are longer than a copy's** (ADR-034), as in 0.6: 2.0 to 2.9
  times the copy at the count-up's threads on the release machine, 1.0 to 3.0 times on the x86-64
  machines; at the default ceiling no counted sample compacts (D104). A run of objects larger than
  two regions each still waits in one chain.
- **On Windows** (as in 0.6): the switch's decommit of 45 to 59 M words takes 16.5 to 30.6 ms of its
  pause on the administrator's Windows machine, and the commit cap's give-backs pay that rate; the
  commit charge may pass the ceiling inside a copy, a compaction or a re-form's stop by bounded
  amounts, the stop's end holding it within the ceiling again (ADR-034 C.6).
- **A copy chunk for every open attempt's label** (ADR-032 A.4; as in 0.6): a thousand open attempts
  carve about 500 MiB at a 1 GiB ceiling and make `auto` compact where the copy would fit (D118).
- **Every collection stops the world**, its pause growing with the live heap: a copy of 1 GiB at the
  cores less one paused 18 to 44 ms on the machines read. Zoning's stages I and T are not built
  (D135); the concurrent collector stays parked (D93).
- **The count-up's choice on large heaps and its cost** (D107 to D109; as in 0.6): from about half a
  GiB live give `--gc-threads` the cores less one; a start on a busy machine counts up short. Every
  start of `run`, `test`, `serve`, `verify --fixpoint` and `mcp` pays about 11 ms for it on the
  release machine and 27 and 34 ms on the administrator's Windows and Linux machines; `--gc-threads`
  skips it.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor sizes its heap for
  one thread's pause, so it holds more than the parallel executor for the same program; a parallel
  session's JIT adds its code region (above).
- **What 0.8 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.7, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`. An
  application project overrides nothing of the kernel (D119, D121).
- **What Level 0 gains and costs**, as in 0.6: broader Level 0 gains on several independent pure
  sends separated by stores inside one method (3.05× for four and 4.84× for eight of 100 µs on 15
  workers, as measured for 0.3), not on loops, collections or work inside a transaction (ADR-028
  G.4; D81); the chain's bounds are constants: eight segments, 4 096 log entries, 65 536 owner steps
  with a buffered write.
- On Windows a write blocked on a peer that stopped reading ends at its send timeout, at most 30 s;
  the x86_64 archive under ARM64 Windows' emulation is not supported. The tag budget: about 1.3
  hours of allocating parallel callbacks on 15 workers without a full collection exhausts it. Weak
  structures hold every entry strongly in class-side state and globals, shared regions, lent storage
  and inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` or `--project` writes
  them back; a new version of a class with subclasses is refused (D37, question 12); an actor an
  earlier evaluation spawned is listed but closed only by that evaluation or by itself (D50).
- The archives are unsigned, the macOS one not notarised (D37, question 15) and the Windows one
  subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token — or, for `/mcp`, the MCP token —
  controls the image; an authenticated user can spawn tasks and actors until the ledger and the
  actor table are full; an actor something still reaches, a busy actor and two actors in a request
  cycle stay; any code of the image may change the collector's settings at run time (D120); no TLS.
- **D38's check, 10 µs bodies inside one transaction, is 2.5× for the 0.8 series** on the release
  machine (D172 as amended, by D38's own rule: the bench row that step 5 reruns read 2.93× with the
  JIT off, its runs 2.85 to 3.08× — the cold doits 3.02× —; less D38's margin, about 0.83 (5× under
  6.04×), that is 2.43×, rounded to the half: 2.5×). From 0.9 on the check is 5× again unless a new
  decision says otherwise; 5× stays the target of the tuning round, and the administrator's 8× is
  closed (D46). Nothing regressed: T0 made an iteration outside a transaction 1.7 times cheaper,
  not its cost inside one, so a 10 µs body (D171) now takes about 100 iterations where 0.7.0's took
  50, and the operation inside the transaction follows L on both binaries; 0.7.0's own binary reads
  4.28× at 100 iterations, and read 5.92× at 50 only because its slower interpreter filled 10 µs
  with them.
- A test of `mt-heap`'s, `auto_tests`'
  `a_request_that_fits_after_the_collection_it_leads_is_served_beside_refilling_workers`, hung once
  under the machine's load and passed on its rerun: a race of the test, it seems, not yet looked
  into.

## [0.7.0] - 2026-11-29

ManyTalk 0.7, MCP's own release (ADR-035; the administrator's decisions D136, question 4, and D148):
the MCP commands with which Claude Code — or any MCP client — develops an application in a live
image, a preview in 0.6, are released: `manytalk mcp` and `serve --mcp`, the Claude Code plugin
`manytalk` and its guide, recovery, supervision, and Claude Code beside the browser and other
writers on one image. New beside them: a second process takes writing over when the writer ends, a
package is edited in the browser and its `package.st` taken in from disk, and on Windows the change
journal is its user's alone wherever the project lies. The method cache chooses its sets by the
selector's identity hash, two ways a set (D153), which ends the `Plain` loop's cost with the frozen
code region, and both archives carry a third-party notice (D154). The language, Level 0's two forms
and the collector are 0.6's. For macOS on Apple Silicon and Windows 11 on x86_64, with image format
1, bytecode 2 and runtime layout 10 as in 0.6. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13) on
both platforms; the archives `manytalk-0.7.0-macos-arm64.tar.gz` and
`manytalk-0.7.0-windows-x86_64.zip`, which replace 0.6.0's as the supported series' (D45), hold
`manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`, `corpus/`, `spec/`, `claude-code/`,
`THIRD-PARTY-NOTICES.txt` and the documents, each with its SHA-256 beside it.

### Added

- **A read-only process takes writing over when the writer ends** (ADR-035 K.7; the administrator's
  decision D140; 0.6.0's known limit). A second `manytalk mcp --project` or `serve --project`, which
  serves the project read-only while another process writes it, tries the project's lock every two
  seconds and, once the writer stopped, crashed or was killed, takes it: it opens the project's
  change journal, and only then writes. A write over a file the writer changed that this image never
  took in stays refused until the file is taken in — `adopt_changes` on the user's yes, Load from
  disk… — or the server restarts from the files. Claude Code hears of it once, in its next reply
  (`floor`), `image_info` names the writer before (`tookOverFrom`), and each browser tab's banner
  says so. Of two read-only processes one takes over and the other names it.
- **Edit package… in the browser** (ADR-035 K.3, K.4): the packages' menu edits the selected
  package's requirements and comment, saved against the record the pane read — another writer's
  change meanwhile opens the compare view, as a class's does —, the package manager's refusals in
  its own words, the tab the change's writer. Disabled for `(unpackaged)` and, under a project, for
  the kernel's packages.
- **A `package.st` changed on disk is taken in** (ADR-035 K.8; 0.6.0's known limit):
  `adopt_changes`, on the user's yes, and Load from disk… take its requirements and comment in as a
  redefinition of the package under the writer `disk`, through the package manager's checks, so that
  one naming a package the image does not hold or making a cycle is reported and left untaken, never
  half applied. A difference of formatting alone is no change.
- **The notices of files on disk say when a change went** (ADR-035 K.8): a file back at what the
  image last read or wrote there is announced `returned`, nothing to take in, and the browser's bar
  of changed files clears; a file that does not read as Tonel is announced `unread` and is offered
  neither to `adopt_changes` nor to Load from disk…. The Changes view shows both marks.
- **`manytalk mcp`'s supervisor withdraws a question nobody answered** (ADR-035 J.6): an approval
  the client neither answered nor withdrew within 660 s is withdrawn toward the client
  (`notifications/cancelled`) and said on standard error, the call held on it ends
  `approvalTimedOut`, nothing written, and the client's later answers to it reach no question.
- **A third-party notice in both release archives** (the administrator's decision D154; ADR-021 G.1
  as amended): `THIRD-PARTY-NOTICES.txt` beside `LICENSE` gives the licences and copyright notices
  of what the executable contains besides ManyTalk — the Rust standard library and the crates built
  into it, `compiler_builtins` with LLVM's compiler-rt, core's Unicode data and, on Windows, a line
  on the statically linked C runtime. `scripts/package.sh` generates it from the toolchain's own
  records (`tools/third_party_notices.py`) and refuses a binary that links a crate, a version or a
  toolchain the notice does not cover; `scripts/check.sh` warns, and the release gate's step 0
  fails, on a toolchain the list is not for. ManyTalk links no crates.io crate; the archives of
  0.6.0 and earlier stay as published.
- The readings, numbers only, in `crates/mt-conformance/benches/RESULTS.md` (nothing of them ships):
  stage C at both settings on the release machine (WS-P12.1, read after 0.6.0's tag) and the method
  cache's prices on the release machine and the administrator's Windows machine (WS-SC1). The design
  records since 0.6.0: ADR-026 B.5 as amended for 0.7.0 (D153, D159), ADR-021's amendments of C.5
  and G.1, and ADR-035's notes of its slices.

### Changed

- **The MCP commands are no longer a preview** (ADR-035; D136, question 4): `manytalk mcp`,
  `serve --mcp`, their tools (toolset 2, as in 0.6.0), the plugin `manytalk` with its options
  `manytalk`, `watch`, `browser` and `writer`, recovery, supervision and the several writers are
  released as 0.6.0 brought them, with the additions above, and the guide [Developing applications
  with Claude Code](docs/claude-code.md) is the release's.
- **The method cache: 1 024 sets of two ways, chosen by the selector's identity hash** (ADR-026 B.5
  as amended for 0.7.0; the administrator's decisions D153 and D159). It was 1 024 entries
  direct-mapped by a hash of the receiver's class and the selector's address, so that which sends
  shared an entry followed where the collector and the frozen code region placed selectors. A send's
  set now comes from the class and the selector's identity hash, the same wherever the selector
  lies, and a fill takes the set's empty way, else its least recently used: 64 KiB of entries a
  worker, restricted Level 0's bytes 6 KiB beside them under the flag alone. On 0.6.0's image the
  reference suite's misses fall from 6.5 to 12.7 million, varying with the placement, to 1.90 to
  1.91 million at every placement counted. On the release machine the reference suite and the suite
  on 15 workers run at 0.979 to 0.988 of 0.6.0's time (three rounds) and the `Plain` loop at
  `--gc-frozen-code on`, the default, at 0.88 to 0.91; on the administrator's Windows machine
  (x86-64) the `Plain` loop at `on` runs at 0.86 to 0.89, `level0_costs`' idle rows at 0.86 to 0.90
  and the suites at 0.93 to 0.99 (at `off`, the known limits).
- A package's listing no longer grows slower with the retired versions a session left there (ADR-021
  C.5's amendment): `list_classes` and the browser's classes pane read the package manager's retired
  versions, kept apart by package, instead of walking every linked class of the image, which WS-SL1
  timed at 39 ms for Web-Tools and 120 ms with 32 retired versions linked; the answers are
  unchanged.
- The staged-conformance statement is ManyTalk 0.7's, its scope 0.6's: `StagedConformance current`
  answers the version `'0.7.0'`.

### Removed

- Support for 0.6.x: only the current series, 0.7.x, is supported (the administrator's decision
  D45).

### Fixed

- **The `Plain` loop's cost with the frozen code region** (0.6.0's known limit; D152, D153):
  `OrderedCollection>>removeFirst` and the `isEmpty` it sends shared a slot of the direct-mapped
  cache at `--gc-frozen-code on` and evicted each other at every iteration, 2 000 046 misses against
  70 at `off`. In one set of two ways they no longer do: the loop misses 68 times at both settings
  and at every layout counted, and runs at `on` at 0.995 to 1.010 of its time at `off` on the
  release machine, where 0.6.0 read 1.12 to 1.14.
- **On Windows a same-size rewrite within one clock tick of the image's own write is no longer
  missed** (ADR-035 K.8, J.7; 0.6.0's known limit): Windows gives a file's stamp its size and time
  alone and NTFS's clock ticks every few milliseconds, so such a rewrite kept the write's stamp and,
  once two seconds had passed without a poll or a compare, was missed for good. The poll and the
  change journal's compare now trust a stamp only when it was read two seconds or more after the
  file's last write — git's "racily clean" rule —, and read and hash a file read sooner at every
  look until one finds the same bytes late enough.
- A test or an evaluation can no longer add a package's name to the change notifier's registry with
  a forged record: a record of a package kind is taken only from the package manager's own turn, and
  refused with `InvalidArgument` from any other process. A forged name each seed had made a soak
  slower seed by seed; an extension category's package is now found by a lookup of its candidates,
  not by a walk of every name the registry knows.
- Tests: three of the Windows timer thread's tests no longer race the thread they test (ADR-026's
  notes of WS-N3.2), one of which failed once in a Windows release gate; the class-side override
  table's short check also checks the source written, the journal's record and a new version;
  Example 20's harness starts broader Level 0's predictor afresh instead of recompiling the
  example's two computations: the in-image compiler's own records, made under the flag, could fill
  `interestOn:`'s predictor set at some layouts of the image, so that it ran inline and the release
  gate's stage-8 step failed the example (slice WS-K50); `scripts/check.sh` runs the example under
  `--level0=broad`; the MCP endpoint's three cancel tests, a browser tab's among them, cancel an
  evaluation once it is held at its checkpoint, not as soon as its pid is recorded: a cancel in
  between ended it before the checkpoint, and the test's schedule was incomplete, once in a Windows
  release gate (slice WS-K51). The product is unchanged.

### Security

- **On Windows the change journal is its user's alone wherever the project lies** (ADR-035 J.8;
  0.6.0's known limit). A project outside the user's profile, on a second drive for instance, gave
  `build/journal/` its drive's access, which on the administrator's Windows machine let every
  authenticated user modify the journal and every member of `Users` read it — the sources of
  evaluations and their print strings, secrets included. Every start of `manytalk mcp --project` and
  `serve --project --mcp` now checks and repairs it: the directory holds exactly three entries — the
  user, `SYSTEM` and the Administrators, full control each —, protected from its parent's, the user
  owns it and all it holds, and everything in it inherits those entries alone, what an earlier start
  or another account left there included; a link or junction there, or any step that fails, leaves
  the session without a journal, said on standard error. The guarantee is the journal's own, not the
  project folder's (known limits).

### Specification

- None consumed since 0.6.0; the specification and the matrix's 311 rows are 0.6.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **The MCP commands still have problems, to be fixed in the next release** (the administrator's
  decision D160; their Claude Code walkthrough of 2026-11-29, D155, stopped in its part 5):
  a method whose source begins with a comment before its pattern is written to a Tonel file the
  next start cannot read (since 0.1.0: the writer counts the pattern's words without skipping a
  comment), and the image's start then fails until the file is repaired by hand; after a
  rewind the browser tab of the plugin's `browser` option stops answering and no new one opens,
  while `/mcp` offers no **Reconnect** for a server that stays connected; a command-line
  `claude plugin install … --config` sets only the options it names, so the server's command
  `manytalk` must be given too; without the plugin's skills `save_method`'s description leaves
  `base` `"absent"` for a new method unclear; a checkpoint's label was not found in the
  journal. The follow-up slice WS-MC5 takes them up.
- **Which sends Level 0 tries follows the image's layout** (both forms; ADR-022 H.2, H.3; slice
  WS-K50): a method is tried only where its worker's predictor holds a record of it, in one of 512
  sets of two ways chosen by class index and selector, and a lesson lasts until its method changes,
  so a set holding two other methods' lessons leaves the method inline until one of them changes or
  `RuntimeDiagnostics resetLevelZeroPredictor` runs; the answers are unchanged, only the speed-up
  and the diagnostic counts differ.
- **On x86-64 at `--gc-frozen-code off` the method cache's key costs up to about 4 % on loops of
  hits** (ADR-026's notes of slice WS-SC1, part X; the administrator's decision D159): on the
  administrator's Windows machine three of ten cells of `level0_costs`' idle rows read 1.014 to
  1.040 of 0.6.0's time at `off`, just above the rows' spread, with the flag off as much as with it
  on, where 0.6.0 had no collision; the key's chain of dependent loads costs on every lookup. At
  `on`, the default, the same loops run at 0.86 to 0.90 of 0.6.0's. A cheaper path for the key, the
  selector's hash read without `locate`'s general checks, is the tuning round's, after the JIT.
- **What the method cache leaves open** (ADR-026's notes of WS-SC1): under the reference executor
  with a Level 0 form every collection still copies at one thread, a rule made for the old cache's
  dependence on addresses, which the new cache may make needless (not yet measured); the cache is
  still emptied at every collection, whether to spare the entries whose selector and method lie in
  the frozen code region being J0's to weigh (ADR-033 H.7); and on the release machine `--level0`'s
  idle cost on the `Plain` row reads 0.92 to 1.95 points above 0.6.0's, the rows' times within their
  spread.
- **Two rows the baseline moved and a bounded look kept** (RESULTS.md's "The moved rows, read
  against 0.6.0 interleaved"; D75): read interleaved with 0.6.0, the class side's dynamic binding
  read with its default costs about 25 to 30 ns more (1.197 and 1.228 of 0.6.0's at the two
  layouts), moved by the method cache's binary and not by a miss, not traced further; and
  `tx_costs`' class-variable rows inside a transaction read 8 to 9 % above 0.6.0's, from the code's
  placement, with no interpreter function changed. The baseline's other upward moves were the
  session's, not the release's.
- **The MCP commands' guards are a mistake guard, not a sandbox** (D143; `SECURITY.md`): the
  notices, the gate and the approvals protect against the model acting on stale knowledge or
  overwriting the user's work by mistake; an evaluation runs arbitrary code in the image, and the
  approval dialog holds only where no Claude Code `Elicitation` hook or SDK callback answers it —
  the browser page's approval, whose token the user's deny rules keep from the model, is the answer
  no hook can give (D142). What an evaluation keeps after WS-MV6 is stated (D149): a message of a
  service's own protocol sent past its class side carries whatever words its sender writes — a
  change record naming the tools, `mcp`, a recovery or no writer makes the image's own code
  replaceable without an approval —, an evaluation may add methods to the kernel classes trusted by
  their class, and a class-side `initialize` the package manager runs may still notify a forged
  package record. Under one writer name two sessions working at once replace each other's code
  unasked, by the user's choice of the setting (D146; the notices still tell each of the other's
  changes).
- **What the MCP commands leave to a restart or to the user**: `run_tests` is the application's
  quick check, following a test class's own `isAbstract` and `testSelectors`; kernel tests need
  `manytalk test`'s fresh process. A package added or removed on disk, and a change of a package's
  policies or `#globals`, are taken in by a restart from the files alone. A take-over sets the
  killed writer's unfinished session aside in `build/journal/previous/1` and recovers nothing of it:
  what that writer installed by evaluation and never wrote is not installed again, and its entries
  after its last unit are not offered. A crash, `SIGKILL` and a console host that ends without its
  close event leave `serve`'s token files.
- **On Windows, what the journal's access and the files' stamps leave** (ADR-035 J.8, K.8; WS-W2's
  notes): a process that opened `build/journal/` before a start's check keeps what it opened, and
  whoever may rename `build/` may put another directory in its place after the check: a project
  folder other accounts may write, its sources, its image and `build/` among it, stays theirs to
  change. On a file system without ACLs (FAT, exFAT) the journal stays every user's to read, said on
  standard error (untested: no such volume was at hand); the messages of the system's programs are
  decoded from code page 850, so under another console code page their accented letters come out
  wrong, what is decided reading SDDL and exit statuses alone. A file rewritten to the same size
  with its time set back on purpose, after a stamp read late enough, is not seen until its next
  change, and a clock set back, or a file system whose clock runs two seconds or more behind the
  process's (a network share), can make a stamp look settled too soon.
- **The frozen code region, as in 0.6** (ADR-033 H.5; D138): rung 10's churn may make one collection
  more with the region — at 15 workers at 512 MiB and 1 GiB live on the release machine, once or
  twice at 16 copy threads over 512 MiB on the administrator's Windows machine —, each pause shorter
  but its share of the time higher where the extra collection falls; on the administrator's Linux
  machine the same churn's longest pause passes 50 ms at `on` in runs whose count-up chose 8 copy
  threads (51.23 and 53.15 ms, `off` at 47.17 to 49.18), at 16 threads both below; on the Windows
  machine under the reference executor the churn commits 0.9 to 2.1 GiB more than at `off` that it
  never touches, within the ceiling (D124). New code is folded in only at a re-form —
  `collectCodeGarbage`, a ceiling's pressure, or the next build —, so a session that installs code
  and never meets one copies it at every collection (about 1.6 KiB a method), and a removed global's
  value or a class that only replaced region code named stays reached until then. On the release
  machine two single collections in the prototype's holds were slower within D92's numbers and the
  load is about 5 ms longer; on Windows under `--zeroed-semispaces` the region's words lie above the
  ceiling's commit, as the side tables do (D126). `--gc-frozen-code off` is the way back for such a
  workload.
- **Where the heap compacts, its pauses are longer than a copy's** (ADR-034's consequences; as in
  0.6): at the same collection points a compaction paused 2.0 to 2.9 times the copy at the
  count-up's threads on the release machine and about 1.6 times at one thread, 1.0 to 3.0 times on
  the x86-64 machines; at the default ceiling no counted sample compacts, and below about twice the
  live words memory is paid with pause (D104). Since the shadow slides only a run of objects larger
  than two regions each still waits in one chain.
- **On Windows** (as in 0.6): the switch's decommit of 45 to 59 M words takes 16.5 to 30.6 ms of its
  pause on the administrator's Windows machine, and the commit cap's give-backs pay that rate inside
  their pauses; the commit charge may pass the ceiling inside a copy by at most the words it copies
  and a 16 MiB step, inside a compaction that `auto` chose without a switch by the side tables'
  share (about 2.2 % of the carved words) and inside a re-form's stop by the region's growth, the
  stop's end holding it within the ceiling again (ADR-034 C.6).
- **A copy chunk for every open attempt's label** (ADR-032 A.4; as in 0.6): each label open at a
  collection gets a copy chunk of its own, 512 KiB at a 1 GiB ceiling, so a thousand open attempts
  carve about 500 MiB for 28 MiB live and make `auto` compact where the copy would fit (D118).
- **Every collection stops the world**, its pause growing with the live heap: a copy of 1 GiB at the
  cores less one paused 18 to 44 ms on the machines read. Zoning's stages I and T are not built, for
  now (D135); the concurrent collector stays parked (D93).
- **The count-up's choice on large heaps and its cost** (D107 to D109; as in 0.6): from about half a
  GiB live give `--gc-threads` the cores less one (15 on the release machine, 63 on a 64-core
  Threadripper), an advice from three machines' readings; a start on a busy machine counts up short.
  Every start of `run`, `test`, `serve`, `verify --fixpoint` and `mcp` pays about 11 ms for it on
  the release machine and 27 and 34 ms on the administrator's Windows and Linux machines;
  `--gc-threads` skips it. On the x86-64 machines a live set that grows after a requested collection
  pays its new pages' first touch in the next full pause, about 180 to 210 µs a MiB against the
  release machine's 50. Waiting workers beside the copy paused it 11 to 46 % longer on the
  administrator's Linux machine, 0 to 13 % on the Windows machine: a reading, nothing built.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor sizes its heap for
  one thread's pause, so it holds more than the parallel executor for the same program.
- **What 0.7 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.6, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`. An
  application project overrides nothing of the kernel (D119, D121).
- **What Level 0 gains and costs**, as in 0.6: broader Level 0 gains on several independent pure
  sends separated by stores inside one method (3.05× for four and 4.84× for eight of 100 µs on 15
  workers, as measured for 0.3), not on loops, collections or work inside a transaction (ADR-028
  G.4; D81); `--level0`'s idle cost on the `Plain` loop read +2.98 % on 0.5.0's release candidate
  against ADR-022 G.5's 2 %, which no longer binds a release (D82). The chain's bounds are
  constants: eight segments, 4 096 log entries, 65 536 owner steps with a buffered write.
- On Windows a write blocked on a peer that stopped reading ends at its send timeout, at most 30 s;
  the x86_64 archive under ARM64 Windows' emulation is not supported. The tag budget: about 1.3
  hours of allocating parallel callbacks on 15 workers without a full collection exhausts it. Weak
  structures hold every entry strongly in class-side state and globals, shared regions, lent storage
  and inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` or `--project` writes
  them back; a new version of a class with subclasses is refused (D37, question 12); an actor an
  earlier evaluation spawned is listed but closed only by that evaluation or by itself (D50).
- The archives are unsigned, the macOS one not notarised (D37, question 15) and the Windows one
  subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token — or, for `/mcp`, the MCP token —
  controls the image; an authenticated user can spawn tasks and actors until the ledger and the
  actor table are full; an actor something still reaches, a busy actor and two actors in a request
  cycle stay; any code of the image may change the collector's settings at run time (D120); no TLS.
- The regression check of 10 µs bodies inside one transaction is checked at 5× on the release
  machine; the administrator's 8× target is closed (D46).

## [0.6.0] - 2026-11-26

ManyTalk 0.6 (ADR-033's stage C, the engine plan's step RZB): the frozen code region — the image's
code laid out at the load in a region no collection copies or traces, on by default, so that small
programs copy a fraction of what 0.5 copied at every collection — with its re-form, which reclaims
replaced code and folds new code in; and, as a preview, the MCP commands with which Claude Code
develops an application in a live image: `manytalk mcp` and `serve --mcp`, the Claude Code plugin
`manytalk` and its guide, recovery, supervision, and Claude Code beside the browser and other
writers on one image. The language and Level 0's two forms are 0.5's. For macOS on Apple Silicon
and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.5. Built
with rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the archives
`manytalk-0.6.0-macos-arm64.tar.gz` and `manytalk-0.6.0-windows-x86_64.zip`, which replace 0.5.0's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/`, `claude-code/` and the documents, each with its SHA-256 beside it. The release
gate over 1000 seeds on the release candidate d3c22e8e passed every step on the release machine,
step 5 once slice WS-P12.1 had measured 0.6.0's §34.4 baseline under the machine's working load
(the administrator's decision D150); on the administrator's Windows machine the first candidate's
gate found five failures, each fixed and the fixes passed in a partial rerun, the stage soaks not
run again. Both archives are built from d3c22e8e, the tagged commit adding records only; accepted
by the administrator (D151).

### Added

- **The frozen code region** (ADR-033 stage C, G.1 to G.10 and H; the administrator's decisions
  D133, D135 and D136). At the load `run`, `test`, `serve`, `verify --fixpoint` and `mcp` lay the
  image's code — its methods and blocks, their literals, the Symbols and the completed values,
  2 038 557 words (15.55 MiB) for the kernel image, in a reservation of 64 MiB — out in a region of
  its own that no collection copies or traces; the region's slots that point out of it are listed
  at the load, so that a collection takes them as roots, and no store barrier is added. Its code is
  immutable by construction (G.4: the primitives that could write it refuse, WS-K33's and WS-K34's
  fixes under Security below). On the release
  machine small programs copy 5 to 22 % of the MiB they copy without it at every collection and
  the `serve` soak 5.7 %, no number of the administrator's 50 ms and 5 % failing where the copy
  alone passes (`RESULTS.md`, "Zoning: the frozen code region's timed readings").
  `--gc-frozen-code on|off` (`MANYTALK_GC_FROZEN_CODE` when the option is absent) chooses; `build`
  forms no region, and a heap with one does not save (G.5). On Windows the region is formed as on
  macOS, a reservation of its own on the semispaces' reservation arm, committed up to its words as
  the load and each re-form's fold fill it and given back above a re-form's new top; the heap's
  commit charge counts it once, so that `--heap-limit` holds the semispaces, the compaction's side
  tables and the region together (ADR-024 B.6; D124, D125). `RuntimeDiagnostics frozenCode`
  answers its record: the setting, its words, objects and outward slots, what forming it and the
  whole load took, and the re-forms' counts.
- **The re-form**, `RuntimeDiagnostics collectCodeGarbage` (ADR-033 G.7, H.9; D136). In one stop
  a full mark with the region traced, the methods replaced since the load or the last re-form and
  what only they reached reclaimed by a slide over the region, the code installed since folded in
  above it, then the collection's copy, which no longer copies what was folded: after
  `Kernel-Compiler` was saved again whole, a re-form left the region at its load's words and each
  later collection copied 106 568 words where it had copied 208 621. Under a ceiling and `auto` a
  collection whose copy would not fit re-forms first where the region's garbage covers the
  shortfall. The region's address space is reserved at four times its load's words, at least
  64 MiB, the room a re-form folds into.
- **The frozen code region's checks**, in `scripts/check.sh` and the release gate (ADR-033 G.8,
  D.4): the test build `frozen-verify` beside `barrier-verify` and `heap-verify`, its region
  verifier after every collection under GC stress with the region formed — the reference executor,
  15 workers, `--gc-compact always` — and its seeded defects of the region and the re-form; the
  release gate's step 1d runs every aligned comparison and determinism test, copying and
  compacting, with the region formed and again at `off`. The serial oracles, the copy's and the
  compaction's layout oracle, know the region.
- **The MCP commands, a preview** (ADR-035; the administrator's decisions D119, D122 and D136,
  question 4): Claude Code — or any MCP client — develops an application in a live image of it,
  browsing, evaluating, changing code through the code tools with every change written to the
  project's Tonel files, and running tests in the image. MCP's own release, 0.7.0, follows this
  one; until then the tools, their replies and the plugin's options may change.
  - **`manytalk mcp`** serves the image's MCP endpoint over standard input and output, one
    JSON-RPC message a line (ADR-035 C.3; D127): with `--project <dir>` it builds the project's
    image afresh and grants the code tools its sources root; `--list-tools` prints the tool table,
    `--web-port` shares the image with the browser tools, `--open` (or `--browser on`) opens the
    browser on them, `--trace-file` copies every line, `--writer` names the writer (below). The
    end of standard input, `SIGINT`, `SIGTERM` and `SIGHUP` stop it cleanly, and on Windows a
    console's Ctrl-C, Ctrl-Break and closed window (`SetConsoleCtrlHandler`, D139).
  - **`manytalk serve --mcp`** serves the same endpoint as Streamable HTTP on `POST /mcp` beside
    the browser tools (ADR-035 C.5, D.3), both eras of MCP, with a token of its own presented as
    `Authorization: Bearer` (`--mcp-token-file`; `manytalk mcp header` prints the header for
    Claude Code's `headersHelper`), so that Claude Code attaches to a running image a browser tab
    may share; `--mcp-tools read` serves the read-only profile.
  - **37 tools** (toolset 2): the image's information, workspaces, evaluation and inspection, the
    transcript, the class and package readers — a class read and changed without a message to it,
    whatever its class side overrides, and `class_references` listing the code still bound to a
    removed class —, the code tools, each write against the `base` its reader answered (`stale`
    otherwise), `define_package` redefining a package's comment and requirements, `run_tests`
    (the application's SUnit tests in a turn of the session, each under a time limit), the
    diagnostics, and the tools of recovery and of other writers below.
  - **The plugin `manytalk`** in `claude-code/`, a marketplace of one plugin, installed from the
    archive (ADR-035 H; [docs/claude-code.md](docs/claude-code.md)): its server `image` starts
    `manytalk mcp --project` for the session's project; its options `manytalk` (the binary),
    `watch`, `browser` and `writer`; six skills — the workflow, the language, concurrency, testing,
    diagnostics and converting classic Smalltalk —; hooks that close a unit of recovery at every
    stop and prompt; the command `/manytalk:rewind-image`. `tools/plugin_check.py` holds it to the
    release; its evals are the administrator's to run. The guide **Developing applications with
    Claude Code** gives the setup on macOS and Windows, attaching to a running image, the
    workflow, the tools, security and permissions, troubleshooting and recovery.
  - **Recovery** (ADR-035 J; D122): under a project `build/journal/` keeps every code change,
    evaluation and test run, one line each before its reply, and a snapshot of the sources at each
    unit's close (`checkpoint`). A start after a crash recovers the session — the image's writes
    taken back to the last unit, hand edits kept — and offers what followed to `replay_entry` and
    `replay_unit`; a file that no longer matches the image (Claude Code's rewind, a checkout, a
    hand edit) refuses the tools that would write over it, and `rewind_image` rebuilds the image
    from the unit the files match.
  - **Supervision** (ADR-035 J.6; D122): `manytalk mcp` runs its image in a child process and
    watches it, a health line five times a second and a deadline for every request; a child that
    crashes or hangs is killed and a new one started, which recovers from the journal, the calls
    in flight answered `restarted`; three restarts within ten minutes stop it. Under `serve
    --project --mcp` the parent holds the port and both tokens across a restart, and the tabs and
    Claude Code reconnect on the same URL.
  - **On Windows** (slice WS-MC4, on the administrator's Windows machine): the host, the
    supervisor's child and its forwarding, the console handler and the guide's setup in PowerShell
    walked through; a Tonel file saved with a byte-order mark is read as without it, and a file
    rewritten with the same size within moments of its last write is read again whatever its
    stamp.
  - **Several writers on one image** (ADR-035 K; the administrator's decisions D139, D140 and D142
    to D146). Every code change is numbered and named after its writer — a Claude Code session,
    the browser, the files on disk, the image's own code —, and a dependency registry in the
    classic form (`addDependent:`, `update:with:from:`) tells each reader of what changed. A
    workspace hears another writer's change to what it read or watches as a notice at the head of
    its next reply, and the gate refuses its writes, evaluations and test runs until it has been
    told (`dependenciesChanged`); `watch_changes` is an MCP task that completes on such a change.
    A write over another writer's version asks the user by MCP elicitation — replace, keep, or
    replace and don't ask again for this writer (D145) — or in the browser page
    (`--approve-in any|browser`, D142); the answer reaches the image, never the model. A question
    that ends unanswered — expired, answered in the page, its call or workspace ended — is withdrawn
    from the client (`notifications/cancelled`); question ids are unique per start of the image, so
    that a late answer to a crashed image's dialog is taken for no other question; a retry is
    recognised whatever the order of its arguments' keys; and the supervisor's hold for an open
    question is bounded. A writer replaces its own code unasked: by default every Claude Code
    session the plugin serves is the one writer `Claude Code ClaudeMCP` (the option `writer`,
    `manytalk mcp --writer`, `serve --mcp --writer`; D146), so that today's session replaces what
    yesterday's saved, and with the word `session` each session is a writer of its own across
    `claude --resume` and a restart (D144). Files changed on disk under a running image are
    noticed by a poll and never overwritten: `adopt_changes` takes them in on the user's approval.
    A second process on a project serves it read-only, naming the writer to attach to.
- **The browser follows the image's code as several writers change it** (ADR-035 K.3; D140; the
  browser check's legs `--edit` and `--disk`): its views update when anyone changes what they show,
  naming who and when; an editor whose method or class changed underneath, or a save refused
  `stale`, opens a compare view — base, theirs and yours side by side — with Keep mine, Take theirs
  and Merge, so that nothing is overwritten unseen, between browser tabs too (D147); the
  **Changes** view lists the image's changes by writer with their differences, **Follow** opens
  each method a Claude Code workspace saves, the lists mark what Claude's workspaces depend on, and the Processes view shows the sessions'
  activity. The **Approvals** view answers the approvals the MCP endpoint asks, and **Load from
  disk…** takes in files changed on disk. Class references lists the code still bound to a removed
  class, marked.
- The readings, numbers only, in `crates/mt-conformance/benches/RESULTS.md` (nothing of them
  ships): the frozen code region's prototype read in holds on the release machine beside zoning's
  stages I and T (ADR-033 D.4, D.5, "Outcome"), the re-form's and the budget look's holds (WS-FC3,
  WS-FC5), the slide's chains with shadow slides on the x86-64 machines (WS-RC6), and stage C on
  both x86-64 machines at both settings (WS-P12.2: the counted samples under the reference
  executor and at the machine's workers, the re-form's rows, rung 10 at equal copy threads, the
  Windows commit charge with the region, the guard rows and the `serve` soak). The measuring
  builds `frozen-knobs`, `frozen-verify` and `frozen-census` never ship.
- The design records since 0.5.0: ADR-033's amendments "Stage C, the frozen code region" and
  "Stage C's build" (D133, D135, D136), with zoning's outcome (stages I and T not built, for now);
  ADR-035's sections J, recovery, and K, Claude Code beside the browser and other writers, with
  their amendments by their slices; ADR-034's shadow slides (D132).

### Changed

- **The frozen code region is on by default** (the administrator's decision D136; ADR-033 H.3,
  H.4): `--gc-frozen-code off` (or `MANYTALK_GC_FROZEN_CODE=off`) opts out, the way back for a
  workload of rung 10's shape at many workers (known limits). What a program may observe is
  unchanged but the collector's work and `RuntimeDiagnostics frozenCode`.
- **The compaction's slide bounds its chains of waits** (ADR-034 A.4 as amended; the
  administrator's decision D132): a region whose chain of waits would pass 256 regions slides into
  a buffer of its own and is copied back once its waits are done, so that a heap that slides nearly
  whole no longer slides near one thread's rate — 0.5.0's known limit; on the administrator's
  Linux machine the `switch` row's longest slides took 0.06 to 0.19 of 0.5's. The layout is
  unchanged at any thread count; the buffers, one of 32 KiB per copy thread, are counted with the
  side tables in C′.
- **A method is installed only in the class it was compiled for or a subclass of it** (the
  administrator's decision D141; §28.3): `addSelector:withMethod:` — and the browser,
  `PackageManager` and the build, which compile for the class they install in — refuse any other
  with `InvalidArgument`, before any effect. Before, a method of another hierarchy could be
  installed, and its stores to the receiver's variables wrote whatever slot their index named.
- **`manytalk serve`** checks `Host` and `Origin` on every request before a token is read (a page
  that DNS rebinding points at the loopback fails first), refuses a request body on every route but
  `/mcp` before reading it, and removes the token files it wrote on `SIGINT`, `SIGTERM` and `SIGHUP`
  — on Windows on a console's Ctrl-C, Ctrl-Break and closed window — before it ends as the signal
  would (the administrator's decisions D134 and D139); `nohup manytalk serve` keeps serving after
  its terminal closed.
- **A requested collection's touch-ahead expects no growth** (ADR-032 F item 3 as amended; D138):
  after `collectGarbage`, `collectCodeGarbage` or a save's collection the idle semispace is touched
  ahead up to the live words, no longer up to their growth since the last collection, which a
  request does not predict: rung 10 at 1 GiB under the reference executor peaks at 4 484 MiB with
  the region and 4 481 without it, where the copy alone peaked at 4 534.
- The staged-conformance statement is ManyTalk 0.6's, its scope 0.5's: `StagedConformance current`
  answers the version `'0.6.0'`.

### Removed

- Support for 0.5.x: only the current series, 0.6.x, is supported (the administrator's decision
  D45).

### Fixed

- A settlement held at a scripted checkpoint resumes on the hold's release only (ADR-011 C.3; slice
  WS-K28; 0.5.0's known limit, D128): a wake left over from an earlier park could resume it, and
  `ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication` failed about one
  seed in 30 000 to 90 000 at 63 workers under `--level0`. A process cancelled while it holds at a
  checkpoint, or waits in `Checkpoint await:`, no longer stays listed there (WS-K29). Programs
  without a `ScheduleScript` run as before.
- On macOS a heap made after another was dropped in the same process no longer makes its
  semispaces resident whole (the administrator's decision D130): the semispaces are fresh mappings
  (`mmap`, `munmap`) backed as touched. A `run` that builds its image and then opens a session with
  1.5 to 2 GiB semispaces peaked at 4 235 MiB, now 150; the heap's unit tests at 44.7 GiB, now
  2.6.
- A class whose class side overrides a message of the reflective protocol — `name`, `package`,
  `superclass`, `isValueClass`, `methodDictionary`, `addSelector:withMethod:` and kin — is
  described, browsed, edited, saved, written to its file, removed, given a new version and
  recovered like any other (slices WS-K43 and WS-K44; ADR-021 C.4 to C.6): the tools, the
  classifier, the in-image compiler, the files and the boot read and change a class through
  `Behavior`'s class-side readers and writers (`Behavior nameOf:`, `superclassOf:`,
  `in:addSelector:withMethod:` and kin), which send it nothing, and compare classes by identity;
  defining or saving such an override warns that only the application's own code sees it.
- The release gate's quickstart allows each `manytalk test` line 300 s, where 60 s were too few on
  Windows for the image's suite, and the README says the suite takes about two minutes, not
  seconds (slice WS-K44b). The suite itself is shorter again: the override tests of WS-K44 work
  in scratch packages — six rows through a class's whole life, each in a package of its own, and
  the rest through a short check, the rows of one test sharing its package —, so that the suite
  runs in about 105 s on the release machine where it took about 175 s. The gate's summary names
  no longer fail under a locale whose decimal separator is a comma (`LC_ALL=C` for the step's
  `printf`).
- A Tonel file saved with a UTF-8 byte-order mark, as editors on Windows may save one, is read as
  without it, where the build refused it (slice WS-MC4).
- With the frozen code region formed, a `--heap-fixed` or `--heap-limit` the loaded image does not
  fit names what the image needs with the region counted once (slice WS-FC2b, found by the release
  gate): it named the semispace's words alone, "the fixed heap of 16777216 bytes is below what the
  image needs: 1048576 bytes" for the 17 MiB kernel image, where it now reads 17686520 bytes, as
  `--gc-frozen-code off`'s 17463416. Which sizes are refused is unchanged.
- A `MessageNotUnderstood` reconstructed beyond a boundary answers its `messageText`, where it
  signalled a new `MessageNotUnderstood` (slice WS-K39); the refusal of an owner-bound capability
  across a boundary names every owner-bound class.
- `manytalk lint --project` no longer cites `CONTRIBUTING.md`, which an application project does
  not have; and documents that the release no longer bore out are corrected (getting started's
  sections 4 and 8, example 8, the glossary, the command line).

### Security

- **An evaluation can no longer reach the web server's sockets or forge the change notifier's
  records** (ADR-035 K; slice WS-MV3b). Socket handles were small numbers any process could use;
  the host now binds every handle to the process that opened or accepted it and refuses every other
  process's use before effect. `SystemChangeNotifier notify:` copies a record into a `SystemChange`
  of plain data, read without a message to it, so that no evaluation's code runs in a browser tab's
  process or answers the user's approval there.
- **Plain data at the privileged processes' boundaries** (ADR-035 K; slice WS-MV6; the
  administrator's decision D149 for what stays): an actor's turn asks its behaviour whether it
  takes the selector (`acceptsActorMessage:`), and the services a program can reach — the change
  notifier, the package manager, the Transcript, the change journal's recorder, the listener, the
  sources writer — take their own protocol alone, each argument told by its class without a
  message to it, so that an object of a program's own class no longer runs its methods in a
  service's turn; what crosses back — a result's print string, an exception's text, the
  Transcript's — is a String; and an evaluation no longer gets the image's code counted as its own
  by a change record it notifies or by naming kernel packages the application's.
- **Connections that send nothing no longer take a server's descriptors or its accept** (slice
  WS-RJ3): a local process without a token that opened connections to `serve`'s port and kept them
  silent starved its accept, and took every descriptor of `serve --project --mcp`'s supervisor
  within seconds. A served port now answers a connection only once it has sent its request's head,
  or a line presenting a token; the others wait outside the image, a bounded number for ten
  seconds each, the oldest closed first. Under a flood of 200 silent connections a second, a
  genuine request is answered within 0.4 s.
- **The image's own code is another writer's to an evaluation** (the administrator's decision
  D143): what the build loaded and nobody changed since counts as the writer `image`, so an MCP
  workspace's evaluation is refused replacing it and the code tools ask the user. `SECURITY.md`,
  the guide and the workflow skill state what the notices, the gate and the approvals guard
  against: the model acting on stale knowledge or overwriting the user's work by mistake — a
  mistake guard, not a sandbox against a model that sets out to circumvent them, where Claude
  Code's permissions and the user's settings are the limit.
- **Trusted primitives take what they trust by identity, never by class or shape** (§28.2, §28.3,
  §4.13.3, §4.14.5; slices WS-K33, WS-K34 and WS-K40, found by the frozen code region's store
  audit): a class forged by `basicNew`, a forged `RegionControl`, `CompiledMethod`, `BlockClosure`,
  `Context` or capability handle could have a primitive write a method's literal, seal, bind or
  rebind what its slots named, or run unverified bytecodes; and a closure's copy given another
  context wrote that context. A behavior is now taken only when the class table records it,
  compiled code and every runtime capability only when runtime-protected, and nothing stores into a
  `BlockClosure` on a program's behalf. Each path has a test that failed before the fix. In every
  release since 0.1.0.
- **A request body or a WebSocket payload is read in time proportional to its length** (slice
  WS-MC3b): a body cost the square of its length — 1 MiB about 12 minutes of its connection's task,
  on any route and without any token, since a body was read before the route answered; now 1 MiB
  in about 0.55 s on the release machine. In every release since 0.1.0.

### Specification

- None consumed since 0.5.0; the specification and the matrix's 311 rows are 0.5.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **Rung 10's churn at 15 workers may make one collection more with the region** (ADR-033 H.5; the
  administrator's decision D138 (1); slice WS-FC5): at 512 MiB and 1 GiB live the region's cheaper
  copy keeps the heap rule's budget at its floor, and the loop may collect once more than at `off`
  — about 0.5 or 1 GiB more copied, 19 to 50 ms more in pauses —, each pause shorter but, at equal
  copy threads, its share of the time higher where the extra collection falls (3.10 to 3.13 %
  against 1.94 to 1.96 % at 1 GiB and 8 threads, 2.32 to 2.44 % against 2.15 % at 512 MiB and 15).
  `--gc-frozen-code off` is the way back for such a workload.
- **The region on the x86-64 machines** (slice WS-P12.2; ADR-033's notes): on the administrator's
  Linux machine (127 workers) and Windows machine (63), as on the release machine, every program
  of rung 11 copies about 5 to 19 % of the MiB it copies at `off` and spends a smaller share of its
  time in pauses; a re-form takes about as long as a requested compaction of the whole heap. Three
  effects there:
  - D138's extra collection at x86-64's thread counts: on the Windows machine rung 10's churn over
    512 MiB at 16 copy threads collects once or twice more in its loop at `on` (about 1 GiB more
    copied, each pause shorter, its share 1.57 % against 1.19).
  - On the Linux machine the same churn's longest pause passes 50 ms at `on` where `off` stays
    below, in runs whose count-up chose 8 copy threads: 51.23 against 49.18 ms under the
    reference executor, both at 8 threads, and 53.15 against 47.17 at 127 workers, `off` at 16 and
    32 threads; at 16 threads both stay below, `on` lower (39.61 against 47.67 ms).
  - On the Windows machine under the reference executor at `on` the churn over 512 MiB and 1 GiB
    commits 0.9 to 2.1 GiB more than at `off` that it never touches, the working set unchanged;
    the charge stays within the ceiling (D124).
- **What the region keeps or leaves to a re-form** (ADR-033 G.6, H.5; D138 (2)): new code is
  folded in only at a re-form — `collectCodeGarbage`, a ceiling's pressure, or the next build —, so
  a session that installs code and never meets one copies that code at every collection, as
  without the region (about 1.6 KiB a method); and a removed global's value or a class that only
  replaced region code named stays reached until a re-form or the next load. No trigger by the
  volume of new code is built.
- **Other effects of the region read on the release machine** (ADR-033 H.5): two single
  collections slower within D92's numbers in the prototype's holds (rung 10 at 128 MiB at 15
  workers one of 31 at 37.32 ms against 9.34; T4 under the reference executor one of nine at
  10.07 ms against 1.45); the load about 5 ms longer (`run --eval nil` 34.0 against 28.9 ms), the
  rule's walk; the method cache's lookups, indexed by the selector's address, at 0.33 to 0.93 of
  0.5's on seven programs and 1.06 on one. On Windows under `--zeroed-semispaces` the region's
  words, about 16 MiB, lie above the ceiling's commit, as the side tables do (D126).
- **The `Plain` loop runs about 14 % longer with the region on the release machine** (found after
  the release by slice WS-P12.1's readings, ADR-033's notes; the administrator's decision D152): of
  ADR-032 G.3's 61 guard rows read at `on` against `off` on one 0.6.0 binary, five lie above
  1 + σ, all the `Plain` loop of `tx_costs`, at 1.136 to 1.141 times `off`'s time under the
  reference executor and on one worker, at both code layouts (3 261 to 3 265 against 2 867 to
  2 875 ms); every other row lies within 1 + σ. Against 0.5.0 the same loop reads 1.12 to 1.14 in
  the §34.4 baseline's C.1 row and 1.158 to 1.208 in its interpreter rows. The prototype's
  readings and the Linux machine's showed no such cost. The cause (slice WS-PL1) is a collision in
  the method cache, 1 024 slots direct-mapped by a hash of the class and the selector's address:
  the region moves every Symbol, and with this image `OrderedCollection>>removeFirst` and the
  `isEmpty` it sends share a slot and evict each other once an iteration (2 000 046 misses at `on`
  against 70 at `off`, about 200 ns a miss); with the hash salted so that its slots fall
  otherwise, the loop runs at 1.009 of `off`'s time. A layout accident of this image, which any
  change to the kernel's code may move;
  `--gc-frozen-code off` is the way back for a workload it matters to.
- **Where the heap compacts, its pauses are longer than a copy's** (ADR-034's consequences; as in
  0.5): at the same collection points a compaction paused 2.0 to 2.9 times the copy at the
  count-up's threads on the release machine and about 1.6 times at one thread, 1.0 to 3.0 times on
  the x86-64 machines; at the default ceiling no counted sample compacts, and below about twice the
  live words, where 0.4 could not run, memory is paid with pause (D104). Since the shadow slides
  only a run of objects larger than two regions each still waits in one chain, each step one
  object's move.
- **Windows gives pages back slowly** (as in 0.5): the switch's decommit of 45 to 59 M words takes
  16.5 to 30.6 ms of its pause on the administrator's Windows machine, and the commit cap's
  give-backs pay that rate inside their pauses.
- **On Windows the commit charge may still pass the ceiling** (ADR-034 C.6): inside a copy by at
  most the words it copies and a 16 MiB step, inside a compaction that `auto` chose without a
  switch by the side tables' share, about 2.2 % of the carved words (as in 0.5); and inside a
  re-form's stop by the region's growth, the words its fold commits after the copy's commit ahead
  was capped, the rule step at the stop's end holding it within the ceiling again (ADR-033's notes
  of slice WS-FC2).
- **A copy chunk for every open attempt's label** (ADR-032 A.4; as in 0.5): each label open at a
  collection gets a copy chunk of its own, 512 KiB at a 1 GiB ceiling, so a thousand open attempts
  carve about 500 MiB for 28 MiB live and make `auto` compact where the copy would fit (D118).
- **Every collection stops the world**, its pause growing with the live heap: a copy of 1 GiB at
  the cores less one paused 18 to 44 ms on the machines read. Zoning's stages I and T are not
  built, for now (D135); the concurrent collector stays parked (D93).
- **The count-up's choice on large heaps and its cost** (D107 to D109; as in 0.5): from about half
  a GiB live give `--gc-threads` the cores less one (15 on the release machine, 63 on a 64-core
  Threadripper), an advice from three machines' readings; a start on a busy machine counts up
  short. Every start of `run`, `test`, `serve`, `verify --fixpoint` and `mcp` pays about 11 ms for
  it on the release machine and 27 and 34 ms on the administrator's Windows and Linux machines;
  `--gc-threads` skips it. On the x86-64 machines a live set that grows after a requested
  collection pays its new pages' first touch in the next full pause, about 180 to 210 µs a MiB
  against the release machine's 50 (ADR-032 F item 3; slice WS-K41). Waiting workers beside the
  copy paused it 11 to 46 % longer on the administrator's Linux machine, 0 to 13 % on the Windows
  machine: a reading, nothing built.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor sizes its heap for
  one thread's pause, so it holds more than the parallel executor for the same program.
- **The MCP commands are a preview.** Their tools, replies, options and the plugin may change in
  0.7.0. The notices, the gate and the approvals are a mistake guard, not a sandbox (D143): an
  evaluation runs arbitrary code in the image, and the approval dialog holds only where no Claude
  Code `Elicitation` hook or SDK callback answers it — the browser page's approval, whose token the
  user's deny rules keep from the model, is the answer no hook can give (D142; `SECURITY.md`).
  `run_tests` is the application's quick check: kernel tests need `manytalk test`'s fresh process.
  Under one writer name two sessions working at once replace each other's code unasked, by the
  user's choice of the setting (D146; the notices still tell each of the other's changes). What an
  evaluation keeps after WS-MV6 is stated (D149): a message of a service's own protocol sent past
  its class side carries whatever words its sender writes — a change record naming the tools,
  `mcp`, a recovery or no writer makes the image's own code replaceable without an approval —, and
  an evaluation may add methods to the kernel classes trusted by their class. A read-only second
  process does not take writing over when the writer ends (the next start does), and a package's
  record is not taken in from disk. `run_tests` follows a test class's own `isAbstract` and
  `testSelectors`. On Windows a same-size rewrite within one NTFS tick of the image's own write
  can be missed for good when no poll or compare runs within the next two seconds, and the change
  journal's access outside the user's profile is not yet verified. A crash, `SIGKILL` and a
  console host that ends without its close event leave `serve`'s token files.
- **What 0.6 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.5, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`. An
  application project overrides nothing of the kernel (D119, D121).
- **What Level 0 gains and costs**, as in 0.5: broader Level 0 gains on several independent pure
  sends separated by stores inside one method (3.05× for four and 4.84× for eight of 100 µs on 15
  workers, as measured for 0.3), not on loops, collections or work inside a transaction (ADR-028
  G.4; D81); `--level0`'s idle cost on the `Plain` loop read +2.98 % on 0.5.0's release candidate
  against ADR-022 G.5's 2 %, which no longer binds a release (D82). The chain's bounds are
  constants: eight segments, 4 096 log entries, 65 536 owner steps with a buffered write.
- On Windows a write blocked on a peer that stopped reading ends at its send timeout, at most 30 s;
  the x86_64 archive under ARM64 Windows' emulation is not supported. The tag budget: about 1.3
  hours of allocating parallel callbacks on 15 workers without a full collection exhausts it.
  Weak structures hold every entry strongly in class-side state and globals, shared regions, lent
  storage and inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` or `--project` writes
  them back; a new version of a class with subclasses is refused (D37, question 12); an actor an
  earlier evaluation spawned is listed but closed only by that evaluation or by itself (D50).
- The archives are unsigned, the macOS one not notarised (D37, question 15) and the Windows one
  subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token — or, for `/mcp`, the MCP token —
  controls the image; an authenticated user can spawn tasks and actors until the ledger and the
  actor table are full; an actor something still reaches, a busy actor and two actors in a request
  cycle stay; any code of the image may change the collector's settings at run time (D120); no
  TLS.
- The regression check of 10 µs bodies inside one transaction is checked at 5× on the release
  machine; the administrator's 8× target is closed (D46).

## [0.5.0] - 2026-11-21

ManyTalk 0.5 (ADR-034's build, the engine plan's step RC): sliding compaction — a full collection
compacts the heap in place where its copy would not fit under the ceiling, so that `--heap-limit`
holds a live set up to about 98 % of itself where 0.4 held half — beside 0.4's parallel copy, which
the heap keeps wherever the copy fits; on Windows the ceiling bounds the commit charge too; the
collector's settings changed at run time, the System reporter and the browser's pane menus, and
application projects; the language and Level 0's two forms as in 0.4. For macOS on Apple Silicon and
Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout 10 as in 0.4. Built with
rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the archives
`manytalk-0.5.0-macos-arm64.tar.gz` and `manytalk-0.5.0-windows-x86_64.zip`, which replace 0.4.0's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/` and the documents, each with its SHA-256 beside it. The release gate over 1000
seeds passed every step on the release machine, and on the administrator's Windows machine every
step but one seed of stage 7's soak (a scripted test's checkpoint passed by a leftover wake, below;
WS-K28, D128), once slice WS-K27 had fixed three stale checks of the tools and tests; ADR-034
accepted as built (the administrator's decision D129).

### Added

- **Sliding compaction** (ADR-034 A; the administrator's decisions D102 and D104). A full collection
  may compact the heap in place instead of copying it: a parallel mark into a bitmap of live words
  on the copy's threads, new addresses from prefix sums over regions and blocks (side tables of
  2.2 % of the carved words, no forwarding word), and the regions slid in the order their waits
  allow, every reference rewritten in the same pass. It stops the world as the copy does, adds no
  barrier, and lays the heap out the same at any thread count, so that a seed's collections still
  repeat under the reference executor; an image's save still copies.
  `--gc-compact never|auto|always` (`MANYTALK_GC_COMPACT` when the option is absent) chooses for
  `run`, `test`, `serve` and `verify --fixpoint`: `auto`, the default (below), `never` the copy
  alone, as in 0.4, and `always` a compaction at every full and requested collection.
- `RuntimeDiagnostics collectGarbageCompacting`, a requested collection that compacts and gives
  memory back — for an application about to go idle — whatever `--gc-compact` says but `never`,
  where it copies (the administrator's decision D117 keeps the name); and
  `RuntimeDiagnostics compactions`, the compactions' record: their count, the last and the longest
  pause, the words live and moved, the dense prefix, the threads, the setting, the switches and the
  side tables' words (ADR-034 B.4).
- **The collector's settings at run time** (ADR-032 B, D.4 and ADR-034 B.1 as amended; the
  administrator's decision D120): `RuntimeDiagnostics copyThreads:` sets the copy threads, at most
  the processors the process may use less one, and `compactionSetting:` the compaction's setting,
  `never` only where the heap holds what `never` from the start would; `RuntimeDiagnostics heap` and
  `seed` read the heap and the session's seed. Any code of the image may call them, as VisualWorks'
  `ObjectMemory` settings are open; `SECURITY.md` says what that allows.
- **The System reporter**, a view of the web tools (slice WS-E10.2): the options the session runs
  with, the heap now, the count-up's result and the counts (`diag.system`), the buttons **Collect
  garbage** and **Collect garbage, compacting**, and the copy threads and the compaction's setting
  changed while the session runs (`system.set`).
- **The browser's pane menus** (slice WS-E10.1): every list has a menu, its ▾ button or its context
  menu, holding the tool bars' former buttons, an entry that does not apply shown disabled; Find
  class (a prefix, capitals as `OC`, or a substring), Class references, the classes' Flat/Hierarchy
  switch, and New and Remove protocol, an empty protocol kept in the tab.
- **Application projects** (ADR-035 B; the administrator's decisions D119 and D121): a directory
  with a `project.st` (`Project { #name : 'Shapes', #sources : 'src' }`) whose packages build over
  the kernel's corpus; `--project <dir>` and `--kernel <dir>` for `build`, `verify`, `run`, `test`,
  `serve` and `lint`, and `build` and `verify` over several roots; the image `build/<name>.mtimage`,
  every build's image written atomically; the kernel booted alone and the application's methods,
  facilities and class-side `initialize` loaded after it in ordinary processes. An application's
  extension of a kernel class adds only selectors the class does not understand (D121), and under
  `serve --project` the browser writes back the application's packages alone, every change of the
  kernel's code refused before effect. The example project is `examples/shapes`.
- **[The command line](docs/cli.md)**, a page of its own (the administrator, 2026-11-19): every
  `manytalk` command, the runtime options with their values, defaults, environment variables and
  references, each command's own options, the variables the shipped binary and the measuring and
  test builds read, the features, the exit statuses and the diagnostics that report the options in
  effect; `tools/cli_doc_check.py`, run by `scripts/check.sh`, fails when the page and the sources
  part.
- **The MCP endpoint, in the image and not yet reachable** (ADR-035 C, D.5, E, J.9; the
  administrator's decisions D119 and D122): the corpus package `Mcp-Server`, a JSON-RPC 2.0 handler
  over `Json` for both eras of MCP, with 27 tools over `ToolSession`, the resources, the
  instructions, workspaces as durable tool sessions, and the change journal's seam,
  `ChangeJournal record:`, a no-op for now. No carrier runs it in this release: standard input and
  output (`manytalk mcp`) and HTTP come with the MCP release, which follows this one (D119).
- **The store site** (ADR-033 B; the administrator's decision D101; slice WS-Z0): every store of an
  oop slot passes one function, `SharedHeap::store_site`, the contract a young zone or a concurrent
  marker would fill and the JIT takes, shipped as a no-op, the shipped machine code unchanged. The
  test build `barrier-verify` checks at every collection that no store bypassed it, and
  `scripts/check.sh` runs the image suite under it.
- **The sliding compaction's checks**, in the release gate's step 1d and in `scripts/check.sh`
  (ADR-034 E.4): with every collection compacting (`--gc-compact always`), GC stress under both
  executors, the comparison of every collection over the suite and the fixpoint with the
  never-shipped oracle's, and C.3's determinism test under the heap rule and a fixed heap, under
  both Level 0 forms; in the test builds the heap verifier after every compaction and a serial slide
  of its own as the layout's oracle.
- The readings, numbers only, in `crates/mt-conformance/benches/RESULTS.md` (ADR-034 E, ADR-033 D;
  nothing of them ships): the compaction against the copy on the release machine and on the
  administrator's x86-64 Windows and Linux machines — per counted sample and setting, under the
  default ceiling and under ceilings of 1.25 to 3 times a sample's peak live words, the pause per
  live MiB from 10 MiB to 1 GiB at 1 to 127 threads, the switch and the return, Windows' arm; and
  for zoning what young and old zones would copy and record and the store barrier's costs on arm64
  and x86-64 (`spikes/gc-barrier`). The measuring builds `gc-log` (each collection's method, a
  compaction's phases, its chains and its words moved), `compact-regions` and `worker-groups`
  (below) never ship.
- The §34.4 baseline of 0.5.0 (slice WS-P11), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.5: the §34.4 baseline (release
  candidate d8f129a0)", the one `tools/baseline_check.py` reads: every category with the flag off on
  the release candidate over two code layouts, written L0 (L1), the criteria binding L0, 0.4.0's
  numbers beside them. The release gate's three checks cold at L0: 9.90× for 10 µs bodies on 15
  workers, 8.87× for 100 µs bodies inside one transaction and 6.12× for 10 µs bodies inside one
  transaction, against 8×, 7× and 5× (10.09×, 8.92× and 6.01× at L1, reported and not checked;
  11.05×, 9.17× and 6.15× warm).
- The design records since 0.4.0: ADR-035, Claude Code sessions with a running image, Proposed, its
  questions decided (D119, D122); ADR-033's and ADR-034's amendments by their slices.

### Changed

- **`--gc-compact auto` is the default** (ADR-034 B, C; the administrator's decisions D104, D113 and
  D116): a full collection compacts where its copy would not fit under the ceiling, and the heap
  rule's threshold may reach the ceiling less the side tables, about 0.98 of it. So `--heap-limit`
  holds a live set up to about 98 % of itself where the copy held half, and a heap whose live words
  lie between a quarter and half of the ceiling compacts at twice its live words where the copy
  collected ever more often. While the threshold stays within half the ceiling less a few MiB the
  heap copies and keeps its pages as in 0.4 — every counted sample at the default ceiling does —;
  past it the idle semispace's pages are given back, and once the live words fall back the heap
  copies again. A ceiling is refused only below the image and its side tables, about 1.02 times the
  image, where 0.4 needed twice the image; `--heap-fixed` copies under `auto`, and under `always`
  holds about 1.02 times its size instead of twice.
- **On Windows the ceiling bounds the commit charge too** (ADR-034 C.6, ADR-024 B.6; the
  administrator's decisions D124 and D125). Windows charges every page the heap commits, touched or
  not: under `--gc-compact never` at `--heap-limit 1G` with a thousand attempts open 0.4 committed
  2.1 GiB with about 200 MiB touched, 0.5 about 1.1 GiB. A pause whose charge would pass the ceiling
  gives back the excess alone, the pages never touched first, and a pause within it gives nothing
  back; a copy commits its to-space ahead only within the room the ceiling leaves and past it on
  demand, so that it passes the ceiling by at most the words it copies and a 16 MiB step, a refusal
  there ending the process inside the copy. The side tables are reservations of their own, committed
  ahead of a compaction's mark and decommitted when the heap gives them back, and under `auto` with
  a ceiling a copy the system refuses to commit compacts instead of ending the process (ADR-034 A.9,
  C.4). Nothing changes on macOS and Linux, nor under `--heap-fixed`.
- **`--zeroed-semispaces` holds half the ceiling a semispace** (the administrator's decisions D125
  and D126): its commit is the ceiling's, 2 GiB at most, where it was 4.3 GiB, with the side tables'
  1.1 % of the ceiling above it once the heap has compacted; the live set it holds stays below half
  the ceiling, and a ceiling below twice the image is refused.
- **Windows' workers** (the administrator's decision D123; ADR-024's section "Windows' processor
  groups for the workers", slice WS-N5): the parallel executor's default stays one processor group's
  processors less one, 63 on two groups of 64, and Windows places the workers at every count,
  `--workers` 65 and more included. In WS-N5's readings Windows spread the default over both groups
  itself and no spread by rule was faster; the measuring build `worker-groups` keeps one for later
  readings.
- **Options that change nothing are usage errors**, exit status 2 (ADR-011 A's amendment; slice
  WS-K25): a runtime option before `build`, `inspect`, `convert` or `lint`, or given to `verify`
  without `--fixpoint`; `--seeds` or `--timeout` given to `run`, `serve` or `verify --fixpoint`;
  `test -o <file>` without `--coverage`. Each message names the option and where it applies.
- The staged-conformance statement is ManyTalk 0.5's, its scope 0.4's: `StagedConformance current`
  answers the version `'0.5.0'`.
- `scripts/check.sh` and the release gate run their checks side by side, the same checks with the
  same flags (slice WS-K22): `check.sh`'s test binaries within three quarters of the memory beside
  its clippy runs and Python checks; the gate's short steps first, the three stage gates' runs and
  step 1d side by side, then their judging in order. The stage soaks keep 1000 seeds (the
  administrator's decision D112).
- The documents' history moved out of the way (the administrator, 2026-11-17): the entries of this
  file before 0.4.0 are compressed, each release's tag holding its full entry; `docs/roadmap.md`
  states where things stand and what comes next, and the decision log is `docs/decisions.md` (slice
  WS-K20).

### Removed

- Support for 0.4.x: only the current series, 0.5.x, is supported (the administrator's decision
  D45).

### Fixed

- A member of a sequential lending inside a transaction always starts as the head (ADR-020 H.5, C.3,
  J.2; slice WS-K23). A driver could claim a member between its predecessor's establishment and the
  move of the family's frontier, and start it as a candidate that read past its predecessor's write
  and was re-executed. The commit was right, but
  `TransactionLocalGrantTest>>testASequentialLendingInsideATransaction` counted one grant too many
  about one seed in 5 000 to 10 000 under the parallel executor at 15 workers, since 0.1.0.
- A request that fitted after the collection its worker led could be out of memory —
  `ResourceExhausted` under a lease, the fatal error in plain code — under several workers near a
  bound, the released workers' TLAB refills taking the room first: the request is now carved inside
  the round it led (ADR-032 E.8 as amended; slice WS-RC2).
- One attempt's large graph no longer pauses longer the more copy threads collect it (ADR-032 A.4 as
  amended; slice WS-R1P.10; 0.4.0's known limit): with helpers the copy claims a scan item's
  labelled objects in a batch, one compare-and-swap for as many as fit, where every object took one
  on its label's one chunk word. Inside its attempt G.2's graph of 128 MiB pauses 5.19 ms at 15 copy
  threads on the release machine, where 0.4.0 paused 375 ms, and 4.6 ms at 63 on the administrator's
  x86-64 Windows machine, where 0.4.0 paused 53 ms; one thread's layout is 0.4.0's byte for byte.
- `Level0Case>>assertResolvedIn:`, the order check of `Level0OperandTest` and the barrier rows, and
  under `--level0=broad` `seg14` and `Level0BarrierTest`'s row 10 look for the resolution after the
  region's first issue: an attempt a rewind abandoned still passes `#level0Resolving` until its
  shell is back (ADR-022 C.7, C.8; slices WS-K19 and WS-K21), which failed
  `testAReturnIsResolvedFirst` one seed in 1000 in 0.4.0's Windows gate (its known limit). The
  runtime is unchanged.
- Tests that could fail while the runtime is right, each made robust with its property unchanged
  (slice WS-K21): three of `mt-heap`'s unit tests under `--release`, the property suite's heaps
  (128 MiB semispaces, so that it peaks at 5.5 GB instead of 76.6 GB under cargo's 16 test threads),
  and `withoutLevelZeroDo:`'s test, which takes its window again until one counts no candidacy.

### Specification

- None consumed since 0.4.0; the specification and the matrix's 311 rows are 0.4.0's. Pending as
  then: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **Where the heap compacts, its pauses are longer than a copy's** (ADR-034's consequences;
  `RESULTS.md`, "Sliding compaction: the release machine's readings" and "Sliding compaction on
  x86-64"). At the same collection points a compaction paused 2.0 to 2.9 times the copy at the
  count-up's threads on the release machine (the 1 GiB churn 125 ms against 63 on 15 workers) and
  about 1.6 times at one thread; on the administrator's Linux machine 1.3 to 1.6 times at 15 threads
  and 1.0 to 1.35 from 63, and on the administrator's Windows machine, whose copy runs about twice
  the Linux machine's rate, 1.6 to 3.0 times from 32 threads. Rung 11's small heaps compact in 5 to
  7 ms. At the default ceiling no counted sample compacts. Under a ceiling that holds a large heap
  between a quarter and half of it the heap pays one longer pause rather than more collections (the
  1 GiB churn under three times its peak live words: 193 ms, where 0.4's copy paused 55; D116), and
  below about twice the live words, where 0.4 could not run, memory is paid with pause: reported,
  not counted against the administrator's 50 ms and 5 % (ADR-034 question 6; D104).
- **A heap that slides nearly whole waits in one long chain** (ADR-034 A.4; WS-P10.2's finding, not
  looked into, D75): where nearly every word of a large live set moves — the `switch` row's
  compactions of 42 to 73 M words on the x86-64 machines — the regions wait on each other in chains
  of up to 35 402 regions, and the slide runs near one thread's rate, up to 159 to 282 ms on 8 to 16
  threads (0.33 to 0.56 ms per live MiB, where the `compact` row's shorter chains slide at 0.05 to
  0.09).
- **Windows gives pages back slowly** (WS-P10.2's finding): on the administrator's Windows machine
  the switch's decommit of the idle semispace, 45 to 59 M words, takes 16.5 to 30.6 ms of its 21 to
  42 ms pause, and the give-back after the live words drop 26 to 35 ms — about 1.5 times the Linux
  machine's time a word and several times the release machine's (1.5 to 2.9 ms for 50 to
  67 M words). The commit cap's give-backs pay that rate inside their pauses.
- **A copy chunk for every open attempt's label** (ADR-032 A.4; WS-RC4's finding): each label open
  at a collection gets a copy chunk of its own, 512 KiB at a 1 GiB ceiling, so a thousand open
  attempts carve about 500 MiB for 28 MiB live. That carve is the copy's worst case, which makes
  `auto` compact where the copy would fit (at 256M seven collections of seven, at 1G three of seven;
  D118), and on Windows it is what the commit cap gives back. A smaller first chunk for a label
  would shrink all three; not built.
- **On Windows the commit charge may still pass the ceiling** (ADR-034 C.6): inside a copy by at
  most the words it copies and a 16 MiB step, within it again by that pause's end; inside a
  compaction that `auto` chose without a switch by the side tables' share, up to about 2.2 % of the
  carved words, beside the idle semispace's commit; and through side tables held across a capped
  copy. Under `--zeroed-semispaces` the side tables lie above the ceiling's commit once the heap has
  compacted, about 1.1 % of it (D126).
- **Every collection stops the world**, its pause growing with the live heap: a copy of 1 GiB at the
  cores less one paused 18 to 44 ms on the machines read, a compaction longer (above). Zoning by age
  and by provenance (ADR-033) is designed, its prototypes — an image zone, then tenuring — built and
  read on a branch that never merges, and not built: the administrator decides its build on those
  readings (D114). The concurrent collector stays parked (D93).
- **The count-up's choice on large heaps** (D108, D109). Its knee, read on a copy of some tens of
  MiB, stops mostly at 8 threads on the release machine, at 8 or 16 on the administrator's Windows
  machine and at 8, 16 or 32 on the administrator's Linux machine, where a heap of a GiB copies
  faster with more: rung 10's churn over 1 GiB live failed the 50 ms pause at the default in 0.4.0's
  readings (74.52, 96.43 and 84.29 ms) and passed at the cores less one (44.31, 18.83 and 26.85 ms
  under the reference executor). From about half a GiB live give `--gc-threads` the cores less one
  (15 on the release machine, 63 on a 64-core Threadripper; `MANYTALK_GC_THREADS` alike): an advice
  from three machines' readings, not a default. A start on a busy machine counts up short and keeps
  that count for the session: give `--gc-threads` there too (D107). The probe of more threads on a
  session's own collections is not shipped (D109).
- **The count-up's cost**: every start of `run`, `test`, `serve` and `verify --fixpoint` pays about
  11 ms on the release machine and 27 and 34 ms on the administrator's Windows and Linux machines,
  and holds 3.5, 50 and 57 MiB more before the image loads; `--gc-threads` skips it.
- **Waiting workers beside the copy.** On the administrator's Linux machine a collection with 127 −
  k stopped workers waiting beside k copy threads paused 11 to 46 % longer than with none, on the
  administrator's Windows machine 0 to 13 % at 63 workers: a reading, nothing built for it, and
  nothing ships for Linux.
- **Memory.** A session's heap may grow to its ceiling, a quarter of physical memory by default,
  before an allocation fails; `--heap-limit` bounds it. The reference executor, the default of `run`
  and `test`, sizes its heap for one thread's pause (κ, ADR-032 E.7), so it holds more than the
  parallel executor for the same program: with 512 MiB live its collection threshold read 3 766 MiB
  on the release machine, against 1 149 to 1 378 MiB on 15 workers (0.4.0's readings).
- **What 0.5 leaves out** (the staged-conformance statement, `docs/conformance.md`), as 0.4, each
  refused before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`.
- **An application project overrides nothing of the kernel** (D119, question 4; D121): an extension
  adds only selectors its kernel class does not understand, and a project's class or global named
  like a kernel global is refused, until parcels give overrides a home.
- **What broader Level 0 does not gain**, as in 0.4: loops and collections, since a block the
  compilers do not inline ends the chain where it is created and a speculative result lives only on
  the stack of the method that sent it; work inside a transaction, where nothing speculates; a send
  whose method reads storage the continuation may write, or borrowed storage (ADR-028 G.4). The
  levers that would open them were studied and not built (D81). Its gain is on several independent
  pure sends separated by stores inside one method, 3.05× for four and 4.84× for eight of 100 µs on
  15 workers, as measured for 0.3; Level 0 needs workers, and under the reference executor it gains
  nothing.
- **What Level 0 costs with nothing to speculate.** `--level0`'s idle cost on the dispatch-bound
  `Plain` loop reads +2.98 % on the release candidate, the median of five placements (+2.46 to
  +4.29 %; 0.4.0 +3.29 %), against ADR-022 G.5's limit of 2 %, which no longer binds a release
  (D82), and `--level0=broad`'s `idle-broad` row on the `Plain` loop reads −0.61 to +0.28 % of
  `restricted`'s over three sizes and two layouts (0.4.0 −4.00 to +0.13 %); read again in the
  tuning after the collector and the JIT (D82).
- **The flag-off rows against 0.4.0's.** Of the baseline's 537 values beside 0.4.0's, 184 lie
  beyond 0.4.0's range, 61 of them by 3 % or more (38 up and 23 down), against 94 and 14 that
  0.4.0's own two runs on the same binaries put beyond each other's; each is named in
  `crates/mt-conformance/benches/RESULTS.md`, among them the collector's root-set pauses at the
  base, 8 to 14 % longer, named beside the image's 8 % growth, and the members inside a
  transaction, faster.
- The chain's bounds: at most eight segments, 4 096 entries of its logs and 65 536 of its owner's
  steps while it holds a buffered write. No workload measured reached the entries; the bounds are
  constants of the runtime, not options.
- **A scripted checkpoint can be passed by a leftover wake-up** (D128; slice WS-K28's finding):
  under `--parallel --level0`, a process that a test's `ScheduleScript` holds at a checkpoint can be
  resumed by a wake left over from its earlier park and run past the hold. The conformance test
  `ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication` then fails with
  "Assertion failed", about once in 30 000 to 90 000 seeds at 63 workers and more often with fewer;
  it failed seed 701 of the Windows gate's stage-7 soak. Only tests that install a `ScheduleScript`
  can see it, programs never; 0.4.0 has it too. The fix follows 0.5.0.
- On Windows a write blocked on a peer that stopped reading ends at its send timeout, at most 30 s,
  not at a close; the x86_64 archive under ARM64 Windows' emulation is not supported.
- The tag budget: about 1.3 hours of allocating parallel callbacks on 15 workers without a full
  collection exhausts it, where such a workload collects about every half second.
- Weak structures hold every entry strongly in class-side state and globals, shared regions, lent
  storage and while their owner is inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` writes them back; a new
  version of a class with subclasses is refused (D37, question 12); an actor an earlier evaluation
  of a browser session spawned is listed but can be closed only by that evaluation or by itself
  (ADR-017 E.2; D50).
- The archives are unsigned, the macOS one not notarised (Gatekeeper; D37, question 15) and the
  Windows one subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token controls the image; an authenticated
  user can spawn tasks and actors until the ledger and the actor table are full; an actor something
  still reaches, a busy actor and two actors in a request cycle stay; any code of the image may
  change the collector's settings at run time (D120); no TLS.
- The regression check of 10 µs bodies inside one transaction is checked at 5× on the release
  machine, 6.12× cold on the release candidate (6.01× at L1); the administrator's 8× target is
  closed (D46).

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
  assumption (D111); fixed in 0.5.0 (WS-K19). The limits that still hold are in 0.5.0's entry.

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
  The limits that still hold are in 0.5.0's entry.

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
  tick (resolved in 0.2.1). The limits that still hold are in 0.5.0's entry.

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
  that still hold are in 0.5.0's entry.

The release's full entry is in its tag: `git show v0.1.0:CHANGELOG.md`.
