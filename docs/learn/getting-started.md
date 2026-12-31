# Getting started

This walkthrough takes you from a checkout — or from the release archive — to evaluating ManyTalk
code in a freshly built image, in the browser, and to changing the image's classes and methods from
the browser. It describes ManyTalk 0.11 (version `0.11.0`, with image
format 4: an image of 0.10 is rebuilt, section 2; with a baseline JIT under the
parallel executor, section 3; its collector copies in parallel, compacts the heap in place where the
copy would not fit and leaves the image's code in a region no collection copies; section 13), with
restricted Level 0 behind `--level0` (section 11), broader Level 0 behind `--level0=broad` (section
12) and, since 0.8.2, a process-local young space behind `--low-latency` ([the command
line](../use/cli.md#the-process-local-young-space)); what 0.11 leaves out is listed at the end.

## 1. Prerequisites

- macOS on Apple Silicon (the first target); the code is portable Rust.
- Windows 11 on x86_64 (ADR-024): Git for Windows (its Git Bash runs the scripts), Visual Studio's
  C++ build tools ("Desktop development with C++"), rustup with the stable toolchain, and Python 3
  answering as `python3`. In Git Bash every command of this guide runs as written; in PowerShell so
  does every line that names `target/release/manytalk` (`manytalk.exe` there) with its arguments in
  single quotes — a Smalltalk string inside them doubles its quotes, `'Transcript show: ''hi'''` —;
  `cmd.exe`, whose quotes are double, is not covered. On ARM64 Windows ManyTalk builds from source
  and is not tested; the x86_64 archive under Windows' x64 emulation is not supported (ADR-024 D.4).
- Rust on the stable channel (`rust-toolchain.toml` names it; `rustup` installs it).
- Python 3 for the conformance tools.

```sh
git clone <this repository> ManyTalk && cd ManyTalk
cargo build --release
scripts/check.sh            # every gate: rustfmt, build, tests, clippy, rustdoc, lint, matrix, links, tool tests
```

On Windows a running `manytalk.exe` — a `serve` left running — keeps `cargo build` from replacing it
(`failed to remove file … (os error 5)`): stop it first (ADR-024 B.14).

A build for the processor at hand is a source build of your own, never an archive or a gate's
binary (ADR-026 B.7; the administrator's decision D61). With `-C target-cpu=x86-64-v3` the compiler
may use AVX, AVX2, BMI1, BMI2, F16C, FMA, LZCNT and MOVBE beside x86-64-v2's instructions. Measured
under Linux on a Zen 5 processor, such a build ran the reference suite in 0.885 of the default
build's time (0.884 to 0.886 over two code layouts) and the interpreter's loops in 0.87 to 0.98 of
it (ADR-025 V5); on Windows it is not measured. `RUSTFLAGS` replaces `.cargo/config.toml`'s Windows
flags — the C runtime linked in, the main thread's 8 MiB stack (ADR-024 A.4) —, so give them with
it, in Git Bash:

```sh
RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/STACK:8388608 -C target-cpu=x86-64-v3" \
    cargo build --release -p manytalk
python3 tools/pe_imports.py target/release/manytalk.exe --check   # no C runtime DLL, an 8 MiB stack
```

The binary runs only on a processor with those instructions. They came with Intel's Haswell
generation (2013), AMD's Excavator (2015) and, in Intel's Atom line, Gracemont (2021), and every
Ryzen has them; some Intel processors sold since still lack AVX. No gate builds or runs one:
`scripts/package.sh` refuses to build with `RUSTFLAGS` set on Windows.

The release archive is the other way in: `manytalk-0.11.0-macos-arm64.tar.gz` holds the `manytalk`
binary, a `kernel.mtimage` built from the `corpus/` it also holds, these documents and the
specification — nothing to build. Check its digest and unpack it as [Installing](../use/installing.md)
shows (with its Gatekeeper note), then read
`target/release/manytalk` below as `./manytalk` in the unpacked directory, which finds the image
next to itself (section 3). On Windows the archive is `manytalk-0.11.0-windows-x86_64.zip`, with its
own lines and its SmartScreen note on the same page.

## 2. Build the kernel image

The sources in `corpus/` are the truth; the image is a build artefact.

```sh
target/release/manytalk build corpus -o build/kernel.mtimage
```

The command reads the Tonel packages, compiles every method, lowers classes, methods and literals
into a heap, runs the in-image boot phase (`Smalltalk bootstrap` in the privileged shared-region
process, ADR-009: it initialises `Processor`, `Transcript` and the class-side state, then seals
class-side state and global bindings, ADR-014), runs the work the boot left — the first turns
of the actors it spawned — to quiescence, and writes the image with its idle actors (ADR-017 H)
to `build/kernel.mtimage` (about 30 MB with the method sources, in under a second).
Two builds of the same sources are byte-identical.

**An image of an older ManyTalk is rebuilt, not reused.** 0.11 reads and writes image format 4, 0.10
wrote format 3, 0.9 format 2 and 0.1 to 0.8 format 1. Every command that reads an
image refuses an older one and names the remedy, `manytalk build` (or `build --project` for an
application's), and none converts it (the administrator's decision D201). Within a format an image
also has a runtime layout, 16 in 0.11, and since 0.11 every command that runs an image refuses one of
another layout in the same way. So rebuild your images with every new binary.

```sh
target/release/manytalk inspect build/kernel.mtimage      # header, segments, classes, symbols, primitives
target/release/manytalk verify corpus build/kernel.mtimage # fails if the sources no longer match the image
```

`verify` compares the corpus's content hash and the format versions with the image's header. With
`--fixpoint` it then runs the bootstrap fixpoint (ADR-021 B.4): the image's own compiler,
`Kernel-Compiler`, recompiles every method of the image from its source and compares the result
with the method `build` installed, byte for byte — the proof that the compiler in the image and
the Rust compiler that built it agree:

```sh
target/release/manytalk verify corpus build/kernel.mtimage --fixpoint --parallel   # "fixpoint: … 0 differences", under a minute
```

## 3. Evaluate expressions

`manytalk run --eval` compiles an expression as a doit, runs it in a fresh logical process inside
the image and prints the result's `printString`:

```sh
$ target/release/manytalk run --eval '3 + 4'
7
$ target/release/manytalk run --eval '100 factorial'
933262154439441526816992388562667004907159682643816214685929638952175999932299156089414639761565182862536979208272237582511852109168640000000000000000000000
$ target/release/manytalk run --eval '#(1 2 3) collect: [ :x | x * x ]'
#(1 4 9)
$ target/release/manytalk run --eval '(1 to: 5) inject: 0 into: [ :a :b | a + b ]'
15
$ target/release/manytalk run --eval '3 / 4'
(3/4)
$ target/release/manytalk run --eval '1.5 + 1'
2.5
$ target/release/manytalk run --eval '| var n | n := 0. 1 to: 10 do: [ :i | n := n + i ]. n'
55
$ target/release/manytalk run --eval "Transcript show: 'hi'; cr. 42"
hi
42
$ target/release/manytalk run --eval "(ValueClass named: #P2 fields: #(x y) equalityKey: #(x y)) fromFields: #(1 2)"
a P2
```

`Transcript` output goes to stdout; the last line is the expression's value. Since milestone M3
the transcript is a service actor (ADR-017 J): `Transcript show:` sends the text to it as a
one-way message, and its turns write it to the terminal — asynchronously, but in order per
sender. `run` waits for the service before it prints the result, so the output above always
comes first; code that must know its output was written sends `Transcript flush`, which answers
once everything written before it is out (`manytalk test` waits the same way after every test).
The value class declared in the last example is answered, not bound to a name, and exists only in
that run's image: `ValueClass named:…` is the §28.6 route for a new version of a value class,
while a class of any kind is defined into a package of the running image through `PackageManager`,
as the browser does it (section 7), and into the sources by its Tonel header (section 4). The
`n` of the sum is declared `var` because a block assigns it: a plain temporary is bound once
(ADR-012, section 4).

An unhandled exception prints a safe report (class, signal context, the sending methods) to
stderr and exits with status 1:

```sh
$ target/release/manytalk run --eval 'nil foo'
Unhandled MessageNotUnderstood
  MessageNotUnderstood>>signal
  UndefinedObject>>doesNotUnderstand:
  UndefinedObject>>DoIt
```

A handler can do more than answer a value for the whole `on:do:` expression. Code near the error
can offer a named recovery, a **restart** (§5.5), and the handler, which knows what the program
wants, chooses it. The rest goes on from there:

```sh
$ target/release/manytalk run --eval '[ #(1 0 4) collect: [ :each |
    [ 12 / each ] withRestart: #useValue do: [ :value | value ] ] ]
  on: ZeroDivide do: [ :e | e invokeRestart: #useValue with: 0 ]'
#(12 0 3)
```

`e restarts` lists what can be chosen, and `hasRestart:` asks for one name. A restart serves only the
process that established it.

Compile errors (syntax, undeclared variables, the ManyTalk policy rules such as a statement after
`^`) are reported with line and column before anything runs. `run`, `test` and `serve` find their
image in this order: `--image`, else `$MANYTALK_IMAGE` (a value naming no file is an error), else
`build/kernel.mtimage` in the working directory, else `kernel.mtimage` next to the executable —
the release archive's layout; when there is none, they build `build/kernel.mtimage` from `corpus/`
in the working directory, else from the `corpus/` next to the executable, and say so on standard
error.


On Windows, output written to a console shows any text; text that PowerShell captures or pipes is
decoded with `[Console]::OutputEncoding`, the console's code page unless you set it to UTF-8
(ADR-024 B.9).

On Windows a heap's two semispaces are address space that `manytalk` commits as the heap fills
(ADR-024 B.6), so `run --eval '3 + 4'` charges about 120 MB against the system's commit limit. The
Windows build's runtime option `--zeroed-semispaces` (ADR-027 B.2, the administrator's decision D62)
makes them zeroed allocations instead, which Windows commits when the heap is made: the ceiling's
commit per process from its start, each semispace half the ceiling (the administrator's decision
D125), so that on a machine with little memory a few such processes at once can reach the commit
limit; with it the heap's ceiling (section 13) is at most 2 GiB, the live set it holds below half
of it, and a larger `--heap-limit` is refused, as is a `--heap-fixed` above 1 GiB. Without it the
heap's commit stays within its ceiling too (ADR-034 C.6, D124). `run`, `test`, `serve` and
`verify --fixpoint` take it, before the command or after it, `build` does not; it is off by default,
and the macOS build does not know it.

The heap sizes itself under a ceiling, and its collector copies with several threads: section 13
says how, with the runtime options `--heap-limit`, `--heap-fixed` and `--gc-threads`.

**The executor and the JIT.** `run`, `test`, `serve` and `mcp` run the **reference executor** by
default: one worker, every scheduling decision drawn from a seed, and no compiled code, so a plain
`manytalk run` stays interpreted. `--parallel` (the cores less one) or `--workers N` runs the
**parallel executor**, and with it, on macOS on Apple Silicon and Windows on x86_64, the **JIT**:
each method and block is compiled at its first activation into machine code on the interpreter's own
frames, a loop of sends and arithmetic running in a third of its interpreted time or less; the
answers are the interpreter's ([ADR-036](../maintain/adr/ADR-036-jit.md)). `--jit off` is the opt-out, which
also spares the code region — the address space of `--jit-code-limit`, 1 GiB by default, of which 64 MiB are
usable at the start, on Windows as commit charge, and more as it grows — per session; with `--level0` nothing is compiled, and no region is
made. [The command line](../use/cli.md#the-jit) has the rules:

```sh
$ target/release/manytalk run --parallel --eval '| var n | n := 0. 1 to: 10000000 do: [ :i | n := n + i ]. n'
50000005000000
$ target/release/manytalk run --parallel --jit off --eval '| var n | n := 0. 1 to: 10000000 do: [ :i | n := n + i ]. n'
50000005000000
```

## 4. Change the corpus

Every class is one Tonel file (`corpus/<Package>/<Class>.class.st`): an optional class comment as
a double-quoted string, the header dictionary, then methods preceded by `{ #category : #name }`.
Value classes declare `#kind : #value` with `#fields` and `#equalityKey`; see `corpus/README.md`
for the conventions and ADR-004 for the reasons.

```sh
$EDITOR corpus/Kernel-Numbers/Integer.class.st   # say, add a method isPrime
cargo test -p mt-boot --test corpus          # the whole corpus must read and compile
target/release/manytalk lint corpus          # capture plans, boundary captures, class and package comments
target/release/manytalk build corpus -o build/kernel.mtimage
target/release/manytalk run --eval '7 isPrime'
```

The browser makes the same changes in the running image and, given the directory, writes them back
to these files (section 7).

Primitives are symbolic `<primitive: #name>` pragmas documented in `corpus/PRIMITIVES.md`; the
image inspector lists which ones this binary implements.

Temporaries come in three forms (ADR-012). A plain `| x |` is an assign-once binding: exactly one
statement `x := expr.` in its own method or block assigns it, before any read and before any
block uses it. `| x := expr |` binds it before the first statement (the initialiser is a literal,
a variable, a block or a parenthesised expression), and `| var total |` declares a classic mutable
cell for accumulators, loop counters and anything a block assigns. Bindings cross into futures and
safe callables by copy without a capture plan; only `var` cells need one. The compiler names the
fix when a temporary breaks the rule (`declare | var x |`); `manytalk convert <dir> --in-place`
adds the markers to classic code.

A capture plan is one value passed with the operation's one `under:` keyword (ADR-013): every
operation that crosses a process boundary has a plain form and an `under:` form, `CapturePlan
snapshotting: #(total)` is the plan that snapshots `total`, and an array literal of Symbols is the
snapshot shorthand. Both compilers build the plan of a literal in the `under:` position
once, when the method is compiled (ADR-022 J row 3), so the shorthand builds no plan when it runs.

```smalltalk
| var total |
total := 100.
[ total + 1 ] futureUnder: (CapturePlan snapshotting: #(total)).   "the standard form"
[ total + 1 ] futureUnder: #(total).                    "its shorthand: a Future answering 101"
[ :x | total := total + x. total ] asSafeCallableUnder: #(total).
Task execute: [ total * 2 ] under: #(total).            "and execute:transferTo:under:"
(Generator on: [ :yielder | yielder yield: total ] under: #(total)) capacity: 4.
#(total) asCapturePlan , #(count).                      "CapturePlan(#total #count)"
CapturePlan build: [ :plan | plan snapshot: #total ].   "the cascade form"
```

The plan is inert data; futures, tasks, generators and safe callables take snapshot entries only
(borrow and allocation requests are for the structured operations of M4, section 9).
`manytalk lint corpus` lists plan entries that are redundant (an immutable binding, or an empty
plan: write `future`) or unknown to the block, and `--fix` also rewrites the keyword-per-facet
selectors of the specification's examples (`futureSnapshotting: #(total)` →
`futureUnder: #(total)`).

**Work over a receiver.** The first thing a Smalltalk programmer types, `[ self compute ] future`,
fails for nearly every receiver: lexical `self` is an immutable binding with no boundary
exemption (§6.8.4), and an identity object is owned by the process or actor that made it. The
compiler warns about it — in `manytalk build`, in `manytalk run --eval` and beside the result in
the web workspace — whenever a block literal sent to a boundary operation (`future`, `Task
execute:`, `Generator on:`, `asSafeCallable`, `fork:`, `parallelCollect:` and the other methods
declaring `<boundaryBlock:kind:>`) captures `self` of an identity class, written or through an
instance variable, or a `var` cell its plan does not snapshot; the run-time failure names the
capture and the fix as well. The intended forms (`ExampleWorkOverAReceiver`):

```smalltalk
"Rejected: warning at compile time, BoundaryViolation at run time."
[ balance * rate ] future.

"1. Bind the values first: assign-once temporaries cross by copy."
| amount percent |
amount := balance.
percent := rate.
[ amount * percent // 100 ] future.

"2. Make the receiver an actor and ask it; inside a turn, capture Actor current, never self."
(savings request: #interestFor: with: 2) value.

"3. Lend it to structured work: allocated in an explicit region, borrowed by the plan."
#(1 2 3) parallelCollect: [ :years | self interestFor: years ]
    under: (BorrowRequest readOnly: region control wholeRegionFootprint).
```

`Compiler warningsFor: aString` answers the warnings without running anything. An actor spawned
without a spec has a mailbox of `Actor defaultMailboxCapacity` (1024) queued messages and refuses
a send beyond it with `MailboxFull`; `ActorSpec build: [ :spec | spec capacity: 16; admission:
#wait ]` declares another bound or waiting admission, and `spec unbounded` a mailbox bounded only
by the runtime's admission capacity (Foundation §15.10). Transferring
owned inputs into an independent future needs an input-transfer facility (§6.8.7) that ManyTalk
does not have yet.

Class-side state is constant by default (ADR-014): a class variable (`#classVars : [ 'Limit' ]`)
or a class-side instance variable (`#classInstVars`) is bound by the class-side `initialize`, which
the boot phase runs, and sealed afterwards: an assignment anywhere else — a method, a doit,
`classVarNamed:put:` — fails with `ImmutableError`, so there is no lazy initialisation. Every
global binding is sealed too: `Smalltalk at: #Name put: value` is the one way to rebind a name.
State that changes, or differs per process, takes another of the forms of §4.9.1. In standard
Smalltalk each is a constant holding a facility, bound in `initialize` and used through the
facility's `value` and `value:`; a header may declare it instead with a form word before the name,
and the plain name becomes the shortcut for that protocol — a read compiles to `value`, a store to
`value:`, the same bytecode as the standard form (ADR-021 F.1) —, while the facility is bound by a
class-side method generated from the header, `initializeDeclaredBindings`, which the browser shows
as derived:

| Form | Standard Smalltalk: bound in the class-side `initialize` | The shortcut: declared in the header, the plain name in methods |
|---|---|---|
| once | `Version := WriteOnce rule: [ StagedConformance current version ] asSafeCallable`; read `Version value` | `#classVars : [ 'once Version := [ StagedConformance current version ]' ]`; read `Version` |
| once, no rule | `Settings := WriteOnce new`; a program's start `Settings value: aValue` | `'once Settings'`; `Settings := aValue` |
| local | `Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable`; `Cache value at: #answer put: 42` | `'local Cache := [ Dictionary new ]'`; `Cache at: #answer put: 42` |
| dynamic | `Current := DynamicBinding default: nil`; read `Current value` | `'dynamic Current := nil'`; read `Current` |
| var | the classic class variable, a mutable cell (every plain one under a package's `#classVariables : #classic`) | `'var Hits'`; `Hits := Hits + 1` |

- `once Version := [ … ]` is computed by its first reader, in the reading process, then fixed
  (`WriteOnce rule:`); a later store fails with `ImmutableError`. The rule must answer shareable
  data — a value, a String, a number: an identity object the reading process makes cannot be
  stored into the shared cell (`BoundaryViolation`). So, with the inherited `new`, `[ self new ]`
  suits no class: an identity class's new instance is refused, and a value class answers `new`
  with `shouldNotImplement`; a value class's rule calls its factory (`[ self x: 0 y: 0 ]` for a
  factory `x:y:`, or `[ self new ]` where its class side defines `new` as one).
- The rule of a `once` binding computes and nothing else: it may do what a transaction may do, and a
  file, a socket, the clock, an actor send or a new process in it signals `TransactionEffectError`,
  since two processes that read at the same time may both evaluate it. A value that needs such an
  effect is declared without a rule, `once Settings`, and stored where the program starts:
  `Settings := self readSettings`. A read before that signals `UnboundBinding`;
  `self classVarIsBound: 'Settings'` asks without reading.
- `var Hits` is a shared cell with a named writer (name it in the class comment); its stores accept
  shareable values only, and a compound update such as `Hits := Hits + 1` is atomic only inside
  `Transaction atomic:`.
- `local Cache := [ Dictionary new ]` keeps one value per process (`ProcessLocal fresh:`): each
  process that reads it first gets a Dictionary of its own; `local Count` without a rule starts at
  `nil`. This rule is ordinary code of the reading process, so outside a transaction it may perform
  any effect. A rule of either form that reads its own binding signals `RecursiveInitialization`.
- `dynamic Current := nil` passes context to the work a process starts: `Current value: x during:
  [ … ]` binds it for the extent of the block, children included, and a store `Current := x` is a
  compile error.

State with several writers or with effects belongs in a service, an actor reached through a sealed
reference; a cache that several processes fill is a `SharedCache`. A class defined at run time —
in the browser, section 7 — gets these forms from its header, so its class-side `initialize` stores
only shareable data. So does a class of an application project (section 7): its class-side
`initialize` runs after the kernel's boot, in an ordinary process, and a facility it makes by hand
— the table's standard forms, `Current := DynamicBinding default: nil`, `ProcessLocal fresh:`,
`WriteOnce rule:` — is that process's own object, so the store fails with `BoundaryViolation` and
the build's load step with it, where the header's forms work. The standard form bound by hand
works in the kernel's corpus alone, whose `initialize` runs in the boot. `manytalk inspect corpus`
lists the forms a corpus declares, and `manytalk convert` marks the class-side variables that
classic code assigns outside `initialize`
([the compatibility plan](../use/compatibility-plan.md), row 32).

**Weak references** (since 0.2; ADR-023, spec §28.4). A structure that must not keep its entries
alive — a registry, an index, a cache of derived data keyed by identity objects whose lifetime
their other holders decide — holds them weakly: in a `WeakArray`, a `WeakIdentitySet` or a
`WeakIdentityKeyDictionary`, whose entries are `Ephemeron`s, each value held only while its key is
reached from elsewhere. An entry something else reaches is never lost; one nothing else reaches may
vanish at any collection, without a message to anyone — nothing is finalized, so an object that
owns a resource closes it through its own protocol —; and a value (`3`, a String, a Symbol) is
refused at the store, having no lifetime to end (the administrator's decision D47). Weakness works
where the structure is private, in a process's or an actor's own state: in class-side state or a
global (region 0), in a shared region, in lent storage or while its owner is inside `Transaction
atomic:`, every entry is held strongly. The corpus idiom is `ExampleForgettingRegistry`, a registry
of open documents that forgets the ones nothing holds:

```sh
$ target/release/manytalk run --eval "| registry report before | registry := ExampleOpenDocuments new. report := registry open: 'report'. registry open: 'scratch'. before := registry titles. RuntimeDiagnostics collectGarbage. { before. registry titles }"
#(#('report' 'scratch') #('report'))
```

## 5. Run the tests

The conformance suite lives in the image: every `TestCase` subclass of the corpus. `manytalk test`
runs each `test*` method in a fresh logical process and reports it; `--filter` selects by
substring of `Package.Class>>selector`, and a test runs when it matches any of the filters given:

```sh
$ target/release/manytalk test --filter Example07 --filter Example10
Examples-ProgrammingModel.Example07ValueVersions>>testValueVersionWorkflow ... ok
Examples-ProgrammingModel.Example10InvocationPrivateCells>>testIndependentInvocationPrivateCells ... ok
2 tests: 2 passed, 0 failed, 0 errors, 0 skipped (0.003 s, seed 1)
```

`--parallel` runs the same tests under the parallel executor — with the JIT, where it compiles
(section 3) —, `--seeds 1..100` once per seed.
`--coverage -o build/results.json` writes the results file that flips the rows of the conformance
matrix (see [conformance.md](../maintain/conformance.md)); the whole suite — some 4,000 tests, those that need
a build with the cargo feature `fault-injection` or the flag `--level0` (section 11) or
`--level0=broad` (section 12) skipped — takes about two minutes:

```sh
target/release/manytalk test --coverage -o build/results.json
python3 tools/conformance_results.py build/results.json --stage 1    # the milestone-1 gate
```

Every option of `test`, and the runtime options `run`, `test`, `serve` and `verify --fixpoint`
share, is listed with its default in [the command line](../use/cli.md).

The `Examples-ProgrammingModel` package holds the executable examples the specification requires
(§33.6); [programming-model/](../understand/programming-model/README.md) has their narratives.

## 6. Open the browser tools

The image serves its own development tools (ADR-008). `manytalk serve` starts the in-image web
server on `127.0.0.1` with a fresh session token and prints the URL to open — the only place the
token is shown:

```sh
$ target/release/manytalk serve
serving http://127.0.0.1:8765/?token=<32 hex digits>
type stop (or press Ctrl-D) to stop the server cleanly; Ctrl-C ends it at once
```

Open that URL in Safari or Chrome — or start the server with `--open`, which hands it to the default
browser (`/usr/bin/open`; off by default, since the URL carries the token, `SECURITY.md`). On
Windows `--open` hands the URL to `cmd`'s `start`, which opens the default browser (Edge unless you
chose another); see `SECURITY.md` on machines that log process command lines. The main menu at the
top has nine items — **Browser**, **Changes**, **Approvals**, **Workspace**, **Transcript**, **Processes**, **Regions**,
**Inspector** and **System** (the System reporter: what the session runs with and what its heap
does now, [web-tools.md](../use/web-tools.md)) —, and the Browser is selected when the page opens. It is
the system browser of the live image: pick a package (say `Kernel-Numbers`), then a class
(`Integer`) — the pane below shows the class definition as a Tonel header and the class comment —
then a protocol (`arithmetic`) and a selector (`+`), and the pane shows the method source with its
category, primitive and pragmas. The **Instance** / **Class** switch above the protocols shows the
class side. Everything is read from the image, so what you see is what `manytalk build` compiled
from `corpus/` (and `manytalk verify` proves the two agree) — until you change it: the pane is an
editor (section 7).

The **Workspace** item shows the workspace next to the transcript: the workspace evaluates the
selection or the current line with **Do it** (Ctrl/Cmd-D) and shows the result; **Print it**
(Ctrl/Cmd-P) inserts it after the selection, and **Inspect it** (Ctrl/Cmd-I) opens it in the
Inspector. A failed evaluation lists its logical stack under the status line — the class and
selector of each activation of your evaluation, `[] in` for a block —, which is where a debugger
would be: 0.11 has none (section 14). The transcript shows what the image writes to `Transcript`:
evaluate `Transcript show: 'hi'; cr. 3 + 4` and `hi` appears in the transcript pane while `7`
appears in the workspace; under `serve` it also shows the report of an error a callback did not
handle. The **Transcript** item shows the same transcript full width. The selected item is
remembered per browser tab; the menu is keyboard operable (Tab to it, Left/Right to switch).
Without the token the page answers `403`; `--port 0` picks a free port; `--assets-dir web/` serves
the page from the working copy while you edit it.

Every tab has a **session** of its own, which outlives a reload (the administrator's decision D42):
its front process serves the tab and every tool, and its evaluator actor runs the evaluations and
holds what they answered. While an evaluation runs, the workspace and the inspector do not react and
show the busy cursor, and the browser, the processes and regions views and the transcript keep
answering. A reload reattaches to the session — an evaluation still running answers afterwards, and
the workspace's text, the browser's selection and the inspector's object come back —; a duplicated
tab takes the session over, and the older tab says so and offers **Take it back** and **New
session**; a session whose tab is gone ends a minute after its connection closed, or a minute after
its running evaluation.

The **Processes** item shows your tab's session and, labelled as lifecycle facts, the actors it
holds — its evaluator, the server's listener and the actors your evaluations answered, each with the
turn it runs now; one an earlier evaluation spawned is listed, but only that evaluation or the actor
itself may close it (§15.7) —, and, labelled as diagnostics, the scheduler's processes with a
**Workers** column under a line of the busy workers of the total — the workers running each process,
its speculative attempts and the members of its structured operations, so that under `serve
--parallel` a `parallelCollect:` evaluated over fifteen workers shows 15 on its row —, the
transactions in progress (under `serve --level0` or `serve --level0=broad` Level 0's attempts beside
them, sections 11 and 12), the actors with their wait chains — a request cycle between actors is
highlighted —, the admission ledger's counts and the collector's. **Cancel…** on an evaluation's row
— your tab's or another's — cancels that evaluation, its session going on; on another session's row
it ends that session, whose tab reconnects to a new one. The **Regions** item shows the regions your
evaluations created and kept, and the leases and structured operations of the whole image. The
**Inspector** shows one object an evaluation answered: its class, kind, print string, hashes,
descriptor and named fields, a field with state one click away, its indexed elements a page of 64 at
a time, and its owner as a diagnostic; the numeric object ID only when you press **Observe ID**,
since observing an ID reserves it (§2.5). It reads under your session's authority: an object another
principal owns — an actor's, say — is shown as *not readable from this session*, never its contents.
[web-tools.md](../use/web-tools.md) has the protocol, the security headers and the process model (a
listener actor, a durable session of two processes per tab).

**Stopping the server.** The listener is an actor (ADR-017 J); a clean stop cancels every
connection, closes the listener and exits with status 0 (`manytalk serve: stopped` on stderr):

- in the terminal that runs `serve`, type `stop` and Enter, or press Ctrl-D (end of input);
- from a program that started `serve` with a pipe as its standard input: write a line `stop`,
  or close the pipe;
- from the page: **Stop server…** in the Processes view (the `server.stop` operation).

Ctrl-C still ends the process at once, and it first removes the token files a server with
`--token-file` or `--mcp` wrote (the administrator's decision D134), as `SIGTERM` and, since slice
WS-K38, the terminal's closing (`SIGHUP`) do — on Windows since slice WS-MC4 a console's Ctrl-C,
Ctrl-Break and closed window (D139). A kill or a crash leaves them, until the next start removes
them (slice WS-K53). On Windows the
hint says
`type stop to stop the server cleanly; Ctrl-C ends it at once` — the end-of-input key differs
between consoles (Ctrl-Z and Enter in a Windows console, Ctrl-D in Git Bash) —, `NUL` is Windows'
`/dev/null`, and Ctrl-C ends the process with status `0xC000013A`, as it did before the handler.
Standard input is watched only
when it is a terminal, a pipe or a socket: when it is `/dev/null` or a file — what a background job
of a script or of a non-interactive shell gets — nothing on it stops the server, and the hint says
`press Ctrl-C to stop`. A background job of an *interactive* shell still has the terminal as its
standard input, and reading it would suspend the server (`suspended (tty input)`), so start such a
job with standard input redirected:

```sh
nohup target/release/manytalk serve --port 8790 > build/serve.log 2>&1 < /dev/null &
```

In Git Bash the line above runs as it is. In PowerShell start the server through `cmd`'s
redirection, or with its input from an empty file (PowerShell's
`Start-Process -RedirectStandardInput NUL` takes `NUL` for a file in the working directory and
refuses it):

```powershell
Start-Process cmd -ArgumentList '/c target\release\manytalk.exe serve --port 8790 < NUL > build\serve.log 2>&1' -NoNewWindow
```

and stop it with the page's Stop server button or `Stop-Process -Id <its pid>`.

The log then holds the URL with the token: keep it out of version control (`build/` is ignored).

If `serve` cannot bind its default port, 8765, on Windows, the port may lie in a range Windows
reserves for Hyper-V or WSL — `netsh interface ipv4 show excludedportrange protocol=tcp` lists them
—: choose another with `--port` (ADR-024 B.11). The listener binds `127.0.0.1` only, which Windows
Defender Firewall does not ask about.

## 7. Edit in the browser

The browser edits the image it shows (ADR-021 D, milestone M7). Every change is one request to
`PackageManager`, the image's one writer of code modification, which compiles what the change
brings with the image's own compiler and applies it whole or refuses it before anything changes;
every open tab sees the change at once through change events. The editor is a plain `<textarea>` —
monospace, Tab inserts a tab, no syntax colouring (the administrator's decision D37, question 1).

Edits live in the running image and vanish with it — no image is saved at run time — unless the
server is given the sources directory, which writes every change the browser makes back to the
Tonel files (D37, question 9):

```sh
target/release/manytalk build corpus -o build/kernel.mtimage
target/release/manytalk serve --image build/kernel.mtimage --sources-dir corpus/ --open
```

- **Save a method:** pick a class and a method, edit, **Save** (Ctrl/Cmd-S); **New method…** in
  **Method ▾** opens a template, **Revert** reloads. A compile error is marked under the
  editor at its line and column, and the image keeps the method it had; a boundary-capture warning
  (section 4, "Work over a receiver") is listed under the editor. Ctrl/Cmd-I inspects the
  selection. A save is refused as stale when the method changed elsewhere since you loaded it:
  Revert, or save again on purpose.
- **New package… / New class…:** in **Package ▾** and **Class ▾**. **New package…** asks for the
  name, the packages it requires and a comment, and **Define** adds it. **New class…** opens a
  header template in the selected package, an identity class `MyClass` under `IdentityObject`: fill
  in the name, the superclass and the instance variables — for a value class `#kind : #value` and
  its `#fields` —, replace the comment, and **Save**.
- **Change a class:** edit its header or comment and **Save**. Save classifies first and changes
  nothing until it knows what kind of change it is. An ordinary change — the comment, the category,
  the package under equal policies, a class variable added — applies in place. A
  descriptor-changing one — the instance variables or a value class's fields, the superclass or the
  kind, the equality key, a class variable removed, among others — is never applied to the class
  (§28.6.1): the pane names the properties and offers **Create new version**, a new class under
  the name with the methods recompiled from their sources; the old class stays listed, marked
  `v1 retired` and read-only, and its instances keep working with it (§28.6.2, §28.6.6). A class
  with subclasses gets no new version in 0.1 to 0.11 (D37, question 12), and the pane names them. A
  rename, `Object` as the superclass and anything beyond the comment and the category of a kernel
  class are refused.
- **Remove class… / Remove package…:** removes the selected class or package after a confirmation;
  a package goes once its classes are gone, and a kernel class or a class with subclasses is
  refused. Files are never deleted: under `--sources-dir` a warning names what to delete by hand.
- **Export as Tonel:** the class's or the package's text, to paste into `corpus/` when the server
  runs without `--sources-dir`.
- **Implementors and Senders** (since slice WS-E9.1): **Method ▾** in the selectors' head, or
  a selector's context menu, lists the classes that define the selector or the methods that send
  it, above the source pane, a hundred at a time with **More**; choosing one browses it. A selector
  the compiler inlines or sends by a special bytecode (`ifTrue:`, `+`) is named as such, since no
  literal of a method records its sends.
- **The menus** (since slice WS-E10.1): every list has one, its **▾** button in the column's head or
  its context menu (the right button, Shift+F10); an entry that does not apply is greyed.
  **Find class…** (**Package ▾**) finds a class as you type — `OC` finds `OrderedCollection` —
  and browses it in its package; **Class references** (**Class ▾**) lists the methods that name the
  class; **Hierarchy** in the classes' head indents the classes under their superclasses; **New
  protocol…** adds an empty protocol, kept by the tab until a method is saved into it, and **Remove
  protocol…** removes a protocol with its methods after a confirmation.

Then `git diff corpus/` shows what the browser wrote, a rebuild takes it in, and `verify` proves
that the image and the sources agree:

```sh
git diff corpus/
target/release/manytalk build corpus -o build/kernel.mtimage
target/release/manytalk verify corpus build/kernel.mtimage
```

Only the browser's operations are written: a method installed by evaluating code in the workspace
changes the image alone. Where a debugger would be, 0.11 has the error-report viewer of section 6 —
a failed evaluation's logical stack, a callback's unhandled errors in the Transcript, **Cancel…**
for an evaluation — and no debugger (D37, question 2). [web-tools.md](../use/web-tools.md) has the
details, and [SECURITY.md](../../SECURITY.md) what `--sources-dir` grants.

### An application project

Your own code goes into a project of its own, not into `corpus/`
([ADR-035 B](../maintain/adr/ADR-035-claude-code-mcp.md)): a directory with a `project.st` naming it and its
sources root, under which every package is a directory as in `corpus/`, its `#requires` naming the
kernel's packages. `examples/shapes` is one —
`Shapes`, value classes and a catalog, with `Integer >> isSquare` filed under `*Shapes`, and
`Shapes-Tests`:

```
examples/shapes/
  project.st                      Project { #name : 'Shapes', #sources : 'src' }
  .gitignore                      build/
  src/Shapes/package.st           Package { #name : #Shapes, #requires : [ … ] }
  src/Shapes/Square.class.st      …
  src/Shapes/Integer.extension.st the kernel's Integer extended under *Shapes
  src/Shapes-Tests/…
```

Every command takes the project with `--project` (and the kernel's corpus with `--kernel`, by
default the `corpus/` beside you or beside the binary):

```sh
target/release/manytalk build --project examples/shapes      # examples/shapes/build/Shapes.mtimage
target/release/manytalk test --project examples/shapes       # its tests, from a fresh image
target/release/manytalk run --project examples/shapes --eval '9 isSquare'
target/release/manytalk verify --project examples/shapes     # both roots against the image
target/release/manytalk serve --project examples/shapes --open
```

The image is built from both roots, the kernel's first; a package name or a method both define is an
error, so the application never overrides a kernel method. An extension of a kernel class adds only
a selector the class does not understand from the kernel: one a kernel superclass defines would
override it in effect, and is refused too, as is a class named like a kernel global. Your own
classes override their kernel superclasses' methods as usual. The kernel boots first and alone; the
application's classes are initialised afterwards, in ordinary processes, so a class-side
`initialize` keeps shareable data in its class variables, as a class defined in the browser does.
`run`, `test` and `serve` build the image afresh each time. Under `serve --project` the browser
writes the project's `src/` alone: changes of the kernel's classes and methods are refused before
effect, and a new method on a kernel class — a selector it does not understand yet — is saved under
the application's extension category (`*Shapes`) into `src/Shapes/<Class>.extension.st`.
[cli.md](../use/cli.md#application-projects) has the details.

**With Claude Code.** The Claude Code plugin `manytalk` lets Claude develop such a project in a
live image of it — browse, evaluate and inspect, change the code with every change written to
`src/`, run the tests in the image and prove the files with `manytalk test --project .` —, the
image started by Claude Code for the session or a `manytalk serve --project . --mcp` that the
browser shares ([Developing applications with Claude Code](../use/claude-code.md); released in 0.7, MCP's
own release, a preview in 0.6).

## 8. Futures

A block becomes an independent child with `future` (milestone M2, ADR-011): the child runs in
its own process under the reference executor, and `value` on the `Future` parks the caller until
the result is there. Only values and protocol objects may cross: a captured process-owned object
is rejected with `BoundaryViolation`, and a process-owned result fails the future — observing it
signals a `BoundaryViolation` too, reconstructed from the failure the child published, as every
failure whose class declares a typed escape schema is (a failure of a class without one arrives as
an `IndependentFailure` carrying its description).

```sh
$ target/release/manytalk run --eval "([ 3 + 4 ] future) value"
7
$ target/release/manytalk run --eval "| a b | a := [ 1 to: 3 do: [ :i | Processor yield ]. 20 ] future. b := [ 22 ] future. a value + b value"
42
```

`Task execute: [ ... ]` answers the control handle (`observation`, `cancel`); `Checkpoint reach:
#name` and a `ScheduleScript` installed with `TestCase >> runSchedule:during:` force an
interleaving in a test; `manytalk test --seed N` replays a run and `--seeds 1..100` explores
interleavings; a run in which every process is parked ends with `deadlock: parked at #x waiting
for #y`. `Kernel-Tests/SchedulerTest.class.st` is the worked example.

`SystemClock sleepMillis: 200` parks the calling process for 200 ms. Under `manytalk run` and
`manytalk serve` — and with `--parallel` — a sleep lasts its duration in real time, in a workspace
evaluation as in a child it forks. Under `manytalk test` the reference executor ends a sleep on a
virtual clock instead, as soon as nothing else can run and no service operation is pending, so a
test's interleaving, sleeps included, replays from its seed and a test never waits for a sleep
(ADR-011 notes "WS-K3"):

```sh
$ target/release/manytalk run --eval "| t | t := SystemClock monotonicMillis. SystemClock sleepMillis: 200. (SystemClock monotonicMillis - t) >= 200"
true
```

On Windows a sleep ends through a timer thread of the scheduler's own, which waits on a
high-resolution timer, not on the system's tick of about 15.6 ms: a sleep of 1 ms lasts about 2 ms
there, its deadline rounded up to a whole millisecond, so 200 sleeps of 1 ms take about 0.4 s under
either executor, as on macOS (ADR-024 B.8's note, ADR-026 B.4). A sleep never ends early.

## 9. Structured concurrency

A *structured* child cannot outlive the operation that created it (milestone M4, ADR-018): a task
scope's forks, a parallel collection's callbacks and a reduction's combining steps have settled —
their cleanups run, their leases returned — before the operation answers, and one outcome is
delivered: the result, a failure aggregating the children's, or cancellation (§8.9). Save each
snippet below in a file and run it with `target/release/manytalk run --eval "$(cat snippet.st)"`.

**A task scope with forks.** `TaskScope run:` evaluates its block with a scope owned by the
current process; `fork:` admits a child and answers its `ScopedResult`, whose `value` is the
child's result once that child has settled — before the join it waits for that child alone;
`join` waits for every child (§10):

```smalltalk
TaskScope run: [ :scope |
    | first second |
    first := scope fork: [ (1 to: 1000) inject: 0 into: [ :a :b | a + b ] ].
    second := scope fork: [ 6 * 7 ].
    scope join.
    first value + second value ]
"500542"
```

So the owner may use one child's result while the others still run, and fork more children
with it — `second value` before the join above would wait for the second child only.
`isSettled` tells without waiting.

`scope cancel` stops the children whose results are no longer needed, and the owner goes on: the
join returns once they have settled, their `ensure:` blocks run.

```smalltalk
TaskScope run: [ :scope |
    | quick answer |
    quick := scope fork: [ 6 * 7 ].
    scope fork: [ [ true ] whileTrue: [ Processor yield ] ].
    answer := quick value.
    scope cancel.
    scope join.
    answer ]
"42"
```

`quick value` waits for the child that the owner has chosen. Where the first result of any child will do,
send `scope keepSettled` before the first fork and ask `scope nextSettled`: it answers the
`ScopedResult` of whichever child settles next, each child once, and nil when none is left.

A failing child cancels its unfinished siblings, and the join signals a `ScopeFailure` whose
`failures` describe the children's failures by fork position — safe descriptions, never the
child's exception object. The child's own unhandled-exception report goes to stderr:

```smalltalk
[ TaskScope run: [ :scope |
    scope fork: [ 1 / 0 ].
    scope fork: [ 42 ].
    scope join ] ]
    on: ScopeFailure
    do: [ :failure | failure return: failure failures first className ]
"#ZeroDivide"
```

**A parallel collection with a read-only borrow.** `parallelCollect:` runs one callback per
element, each a logical process of its own, and answers the results in input order (§11). A
callback may not capture an object its invoker owns — it would be a race — unless the operation's
one `under:` plan lends it (ADR-013). Lendable storage lives in an explicit region, or is a `SharedStorage`,
whole or in ranges of its slots; lending the whole region read-only lets every callback read it, while nobody writes it:

```smalltalk
| region rates footprint |
region := OwnedRegion create.
rates := region allocateDuring: [ Array with: 2 with: 3 ].
footprint := region control wholeRegionFootprint.
#(10 20 30)
    parallelCollect: [ :price | price * (rates at: 1) ]
    under: (BorrowRequest readOnly: footprint)
"#(20 40 60)"
```

Without the plan the same collection is refused before any callback runs, with `BoundaryViolation:
the callback cannot be invoked: it captures rates (an Array): a process-owned object cannot cross
the boundary …`, which names the capture and the fix. An empty collection is refused alike, though
it runs no callback: whether a program fails does not depend on its data happening to be empty
(§11.2). Values, read-only literals, safe callables and
shared storage cross without a plan: `#(3 1 2) parallelSort` sorts read-only slices in parallel
callbacks under the sort block converted to a safe callable (ADR-018 F.7).

While a region is lent as a whole it does not grow: an allocation under its `allocateDuring:`
signals `AccessSuspended` until the borrow has returned (§4.12.2). Lend a range or a subregion where
the owner goes on allocating.

**Growing the owner's graph.** A borrow authorizes access to existing storage. What a child
allocates belongs to the allocation domain its invoker had selected when the child was accepted —
the child's *default allocation lease* (§4.3) — so the owner selects its region around the scope,
and the child installs a new node into the borrowed slot with the borrow alone:

```smalltalk
| region parent slot |
region := OwnedRegion create.
parent := region allocateDuring: [ Array new: 1 ].
slot := region registerRangeOf: parent from: 1 length: 1.
region allocateDuring: [
    TaskScope run: [ :scope |
        scope
            fork: [ parent at: 1 put: (Array with: #grown) ]
            under: (BorrowRequest exclusive: slot).
        scope join ] ].
parent
"#(#(#grown))"
```

Only the child reaches the new Array until it settles; then it is a member of the region like any
other, which the owner reads and writes. With `AllocationRequest private` in the plan the child
allocates in a region of its own instead, and the same store fails with `BoundaryViolation`.

**An allocation lease.** An explicit lease gives the child a destination of the owner's choosing —
a region it does not select itself, a quota for the child's whole lease tree, or a lease the child
may not redelegate (`nondelegable`, §4.22.2). The child selects it with `allocateDuring:`, and the
plan composes both requests with `,`:

```smalltalk
| region parent slot |
region := OwnedRegion create.
parent := region allocateDuring: [ Array new: 1 ].
slot := region registerRangeOf: parent from: 1 length: 1.
TaskScope run: [ :scope |
    scope
        fork: [ :authority |
            (authority allocationNamed: #growth) allocateDuring: [
                parent at: 1 put: (Array with: #grown) ] ]
        under: (BorrowRequest exclusive: slot) , (AllocationRequest into: region named: #growth).
    scope join ].
parent
"#(#(#grown))"
```

The child finds its leases in its `ChildAuthority`; the borrow and the lease return when it
settles, and the owner reads what it installed. The specification writes such plans as keyword
facets (`fork:snapshotting:borrowing:allocating:`, `parallelCollect:allocatingFrom:named:`);
`manytalk lint --fix` rewrites them into the `under:` form. The programming-model examples 1–3, 8,
12, 14, 23, 29 and 30 ([programming-model/](../understand/programming-model/README.md)) build graphs under
default and explicit leases, a recursive builder without an allocation plan and partitioned
initialization with temporary footprints; `Kernel-Tests/TaskScopeTest` and
`ParallelCollectionTest` cover the protocol.

**Results that change hands.** `parallelCollectTransfer:` answers objects its callbacks built in
regions of their own and handed over, each the invoker's alone from then on (§11.9). The Array that
holds them is allocated in the selected allocation domain, which must be able to hold them. Under a
selected shared region or an explicit allocation lease the operation is refused with
`BoundaryViolation` before any callback runs (§11.9.9); select a region of your own around it:

```smalltalk
| shared workspace widgets |
shared := SharedRegion create.
workspace := OwnedRegion create.
widgets := shared allocateDuring: [
    workspace allocateDuring: [
        #(1 2) parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ] ] ].
(widgets at: 1) at: 1 put: #mine.
widgets
"#(#(#mine) #(2))"
```

## 10. Transactions

`Transaction atomic: [ ... ]` runs its block as one atomic, isolated transaction (milestone M5,
ADR-019; §16–19; its closed child transactions milestone M6, ADR-020, §20): its writes become
visible all at once when the block returns, or not at all.
Run the snippets as in section 9.

**A first transaction.** Writes to shared storage inside the block wait in the transaction and
are published together by its commit, so no other process ever sees one without the other; the
block's value answers `atomic:`:

```smalltalk
| account |
account := SharedStorage size: 2 initial: 0.
Transaction atomic: [
    account at: 1 put: (account at: 1) + 100.
    account at: 2 put: (account at: 2) + 1 ].
{ account at: 1. account at: 2 }
"#(100 1)"
```

**A retry you never see.** Four futures increment one shared counter a thousand times each. Run it
with `manytalk run --parallel`: the futures run on several workers at once, and a transaction
whose commit finds that the counter changed since it read it is discarded and runs again from its
start (§16.5) — no exception, no callback, nothing in the block tells:

```smalltalk
| counter workers |
counter := SharedStorage size: 1 initial: 0.
workers := (1 to: 4) collect: [ :w |
    [ 1 to: 1000 do: [ :i | Transaction atomic: [ counter at: 1 put: (counter at: 1) + 1 ] ]. w ] future ].
workers do: [ :each | each value ].
counter at: 1
"4000"
```

Without `Transaction atomic:` the same loop loses increments — two workers read the same value and
both write it plus one — and answers something like `1287`. Since the block may run more than
once, an effect that must happen once belongs after the transaction, or in `afterCommit:` below.

**An abort that hands back a typed exception.** An exception that no handler inside the
transaction accepts aborts it: every write is undone — shared cells, owned objects, variables
declared outside — and only then do the handlers outside run, on the restored state. They receive
a fresh reconstruction of the exception, of its own class when its escape schema asks for typed
delivery, with the payload the schema declares (here `ZeroDivide`'s dividend), which cannot be
resumed (§18.2–18.3, §19.11.8):

```smalltalk
| stock |
stock := Dictionary new.
stock at: #bolt put: 3.
[ Transaction atomic: [
    stock at: #bolt put: 0.
    10 / (stock at: #bolt) ] ]
        on: ZeroDivide
        do: [ :e | { e class name. e dividend. stock at: #bolt } ]
"#(#ZeroDivide 10 3)"
```

A class without a schema of its own, one whose schema asks for descriptive delivery, or one whose
payload the boundary refuses arrives as a `TransactionFailure` with its tag instead; a `Warning` or
a `Notification` stays inside unless a handler there forwards it. Where nobody takes one that has left the
transaction, its default action runs, and `atomic:` signals a `TransactionFailure` with it as the cause:
the program does not go on as if the writes had been kept (§18.2). The programming-model examples
16–19 ([programming-model/](../understand/programming-model/README.md)) walk through typed reconstruction, an
explicit omission, a refused payload and a descriptive domain tag.

**Effects after the commit.** An effect without a transactional variant — creating a future,
waiting for one, I/O, the clock, code changes — is refused inside a transaction before it
happens, with `TransactionEffectError` (§16.6). `Transaction afterCommit:` registers a block that
runs once the transaction has committed, and never for an aborted one or a discarded attempt; the
`Transcript` defers its output that way by itself:

```smalltalk
| cell |
cell := SharedStorage size: 1 initial: 0.
Transaction atomic: [
    Transcript show: 'inside, shown at the commit'; cr.
    cell at: 1 put: 42.
    Transaction afterCommit: [ Transcript show: 'committed '; show: (cell at: 1) printString; cr ] ]
```

`SharedDictionary` updates and the operations of a `SharedQueue` with many producers or consumers
are transactions of their own, and part of the caller's when it runs one: `Transaction atomic: [
counts at: #hits put: (counts at: #hits ifAbsent: [ 0 ]) + 1 ]` is an atomic increment by any
number of writers. `Kernel-Tests/TransactionTest` covers the protocol; the class comment of
`Transaction` describes what is built.

**Ordinary objects many processes share.** A `SharedRegion` holds ordinary objects that every
process holding a reference to one reads and writes through their methods (§4.14.5): its creator
manages it, any holder allocates into it with `allocateDuring:`, and an existing object never moves
in. Each read and write of a slot is one linearizable event, a store of a process-owned object is
refused with `BoundaryViolation` before the slot changes, and an update of several slots is atomic
only inside `Transaction atomic:` (with `manytalk run --parallel`):

```smalltalk
| region point workers |
region := SharedRegion create.
point := region allocateDuring: [ Array with: 0 with: 0 ].
workers := (1 to: 4) collect: [ :w |
    [ 1 to: 100 do: [ :i | Transaction atomic: [
        point at: 1 put: (point at: 1) + 1.
        point at: 2 put: (point at: 2) - 1 ] ]. w ] future ].
workers do: [ :each | each value ].
{ point at: 1. point at: 2 }
"#(400 -400)"
```

The class comment of `SharedRegion` lists who may do what; `Kernel-Tests/SharedRegionTest` covers
it. Blocks and exceptions made under `allocateDuring:` stay the process's own, in a shared region and
in an owned one (§4.14.5): publish what a failure says, its `messageText` or a description, in place
of the exception.

**Closed children: `atomicNested:`.** Inside a transaction a nested `Transaction atomic:` is
flattened: its block runs in place, its writes are the enclosing attempt's, and an exception
crossing it keeps its identity (§20.1). `Transaction atomicNested:` is a closed child transaction
instead (milestone M6, ADR-020; §20.14): when its block completes its writes merge into the
enclosing transaction, still unpublished until the outer commit; when an exception escapes the
block, its writes are discarded and the enclosing transaction's handlers receive a
reconstruction, recover and commit:

```smalltalk
| ledger audit flat |
ledger := SharedStorage size: 1 initial: 0.
audit := SharedStorage size: 2 initial: #none.
Transaction atomic: [
    ledger at: 1 put: 100.
    [ Transaction atomicNested: [
        audit at: 1 put: #recorded.
        Error signal: 'the audit fails' ] ]
        on: Error
        do: [ :e | audit at: 2 put: e messageText ] ].
flat := SharedStorage size: 1 initial: #none.
Transaction atomic: [
    [ Transaction atomic: [
        flat at: 1 put: #recorded.
        Error signal: 'the audit fails' ] ]
        on: Error
        do: [ :e | e return: nil ] ].
{ ledger at: 1. audit at: 1. audit at: 2. flat at: 1 }
"#(100 #none 'the audit fails' #recorded)"
```

The layer's `#recorded` is gone and the handler's recovery committed; the flattened block's write
stayed. Outside a transaction `atomicNested:` behaves as `atomic:`.

**A handler that enters a transaction.** `return:`, `retry` and `resume:` of the exception it handles
abandon a transaction they leave: what the block wrote is gone, and no error says so (§18.5). To keep
the work, let the transaction complete and return after it:

```smalltalk
| lost kept answers |
lost := SharedStorage size: 1 initial: #entry.
kept := SharedStorage size: 1 initial: #entry.
answers := {
    [ Error signal: 'busy' ] on: Error do: [ :e |
        Transaction atomic: [ lost at: 1 put: #written. e return: 7 ] ].
    [ Error signal: 'busy' ] on: Error do: [ :e |
        e return: (Transaction atomic: [ kept at: 1 put: #written. 7 ]) ] }.
{ answers. lost at: 1. kept at: 1 }
"#(#(7 7) #entry #written)"
```

What such an operation carries must be able to leave the transaction: an object that is older, a completed
value, or a block over such things, as in `e retryUsing: [ self fallback: mode ]`. The block keeps what a
temporary of the `atomic:` block held at the send; a variable of the handler block has what it held before
the transaction. For anything else the send signals `TransactionBoundaryError`, and nothing has been
undone.

A `^` out of the block commits, as reaching its end does.

**Parallel collections inside a transaction.** `parallelCollect:`, `parallelDo:` and the
reductions run inside `Transaction atomic:` too: every callback is a closed child transaction,
and the transaction establishes their outcomes in input order — a success merges, a failure
takes everything its callback did with it (§20.1–20.4):

```smalltalk
| cells |
cells := SharedStorage size: 3 initial: 0.
{ Transaction atomic: [
    [ #(1 2 3) parallelCollect: [ :i |
        cells at: i put: i * 10.
        i = 3 ifTrue: [ Error signal: 'the third fails' ].
        i ] ]
        on: CollectionFailure
        do: [ :failure | failure return: failure positions ] ].
  cells at: 1. cells at: 2. cells at: 3 }
"#(#(3) 10 20 0)"
```

The handler inside the transaction recovers, and the commit publishes what callbacks 1 and 2
wrote; callback 3's write never becomes visible. Without the handler the transaction aborts, and
none of it does. A plan's borrows and allocation leases become transaction-local grants, held for
the transaction and returned at each callback's establishment. `parallelCollectTransfer:` and task
scopes stay refused inside a transaction (§11.9.6, §10.6). Two things to know: later callbacks
run ahead of the earlier ones' establishment as candidates — up to `--speculation-window`
positions, 16 by default; `--speculation-window 0` runs them one after another in input order —,
each checked at its turn against what the earlier ones did and run again, invisibly, when that
contradicts what it read, so the outcome is the one of input order; and a later callback's failure
is established only after every earlier callback's outcome, so a transaction-compatible collection
gives no early failure response for long-running or irregular work (§20.12.3; the class comment of
`Collection`).
The programming-model examples 4, 15 and 26 ([programming-model/](../understand/programming-model/README.md))
roll back an inserted node and a recursive construction, and show why transaction order is no
access authority (§20.13); examples 24 and 25 show that latency — a later callback's failure
detected at once, established and answered after an earlier callback's outcome — and that the set
of failures an aggregate reports depends on the schedule while their order does not (§20.12);
`Kernel-Tests/NestedTransactionTest` and `TransactionalCollectionTest` cover the protocol.

## 11. Restricted Level 0

`manytalk run --level0` (and `test` and `serve`) turns on restricted Level 0, off by default: a
send of a pure method may run ahead on another worker while the method that sent it goes on, its
result waited for where it is first used. The answers are the reference language's, with the flag
or without (§21.4); what changes is the time — on 15 workers four independent pure sends of 100 µs
bodies inside one method run 3.1× and eight 5.1× faster, eight of 1 000 µs 6.4× (ADR-022's notes
of slices P2.2 and P2.3; `crates/mt-conformance/benches/RESULTS.md`, passes 2 and 3) —, and loops,
collections and work inside `Transaction atomic:` gain nothing. `RuntimeDiagnostics levelZero`
counts what speculated: an implementation observation that no application decision may depend on
(§21.6).

```sh
$ target/release/manytalk run --level0 --eval 'RuntimeDiagnostics levelZeroMode'
#restricted
$ target/release/manytalk run --parallel --level0 --eval '| a b c d | a := 12000 factorial. b := 12001 factorial. c := 12002 factorial. d := 12003 factorial. (a + b + c + d) \\ 1000003'
401989
```

The four `factorial` sends — a method with a loop, pure, its receiver a SmallInteger — each run as
a speculative attempt on a helper worker while the doit issues the next, and `+` waits for them; the
same doit without the flag answers the same, one `factorial` after another. Level 0 needs workers:
under the default reference executor `--level0` is its deterministic form, each attempt one more
scheduler entry that the seed interleaves with the method that issued it — a form for tests, which
gains nothing (section 8; `docs/maintain/conformance.md`, "Reference mode"). `manytalk test --level0` runs
the suite under the flag, `Conformance-LevelZero`'s tests among it, which run only there, and
`manytalk serve --level0` speculates in every evaluation of the workspace, the Processes view
listing the attempts under *Provisional attempts* with the badge *Level 0* and the session's counts
(section 6).

**What gains** is a method with several independent sends of pure methods of 100 µs or more each,
written as standard Smalltalk with nothing to change: Level 0 adds no syntax, pragma or message
(ADR-022 A.5). A send is a *candidate send* when its method's bytecode stores into no object and
uses no `thisContext` — a static summary decides, which `manytalk inspect` counts over the image —
and has a loop or several sends of its own, when its receiver and arguments are values, read-only
objects, classes or blocks that capture only immutable bindings (an object of the process's own only
as the receiver of a method that never reads it: neither its slots nor through a send to `self` or
`self` passed on; a method's own `^ self` reads nothing), and when the process is outside every
transaction; the guards drop an attempt at its first access to anything but immutable data and its
own allocations, before it has any effect, and the send then runs again in its place.
**What does not gain:** loops and collections — `collect:`, `inject:into:`, a `do:` loop — whose
block returns each result at once; work inside `Transaction atomic:`, where nothing speculates; a
method that stores into mutable state, never tried, or reads it, dropped once and then left alone
for a while by the predictor; a method that sends to `self` or passes `self` on, which speculates
only on a value, a read-only object, a class or an immediate and is refused at the send, cheaply, on
an object of the process's own (slice WS-L1.6); and sends whose own run is under the predictor's
floor of 5 µs (just above it, four 10 µs bodies side by side gain about 1.5× and eight about 2.0×;
slices WS-L1.5 and WS-P2.3). Code that only looks pure costs time: the corpus's own tests run 4.7 %
longer under the flag (measured on the tests both settings pass, slice WS-P2.3; 10–12 % before slice
WS-C9.1, 8 % before slice WS-L1.6), from attempts dropped and their sends run again in compiler-like
code. So *put the effect first*: a method that does long pure work and then reads mutable state,
signals, or calls a primitive no attempt may run throws that work away at each drop, and a `select:`
before a sort keeps the pure prefix short (the corpus's costliest pattern sorted every class of the
image before reading a method dictionary; ADR-022's notes of slices P2.2, L1.5 and C9.1).

`RuntimeDiagnostics levelZero` answers `{ mode. candidates. attempts. accepted. dropped. … }` —
the session's mode and its counts, every one 0 without the flag —, `levelZeroMode` the mode alone,
and `RuntimeDiagnostics withoutLevelZeroDo: [ … ]` evaluates a block with candidacy off in the
calling process. All three are diagnostics (§21.6, §31): a program that reads them, or turns
candidacy off, is outside the whole-execution refinement guarantee, and no decision of it meant to
have reference semantics may depend on them.

## 12. Broader Level 0

`manytalk run --level0=broad` (and `test`, `serve` and `verify --fixpoint`) turns on broader Level 0
(specification stage 8; ADR-028), off by default like `--level0`, whose bare form stays restricted
Level 0 (the administrator's decision D74, item 1). Restricted Level 0 stops at the continuation's
first store, which resolves the attempts issued so far. Under `--level0=broad` the method runs on
past its stores while its pure sends run ahead: as a **chain** of **segments**, one per speculative
attempt, the attempts themselves being section 11's, unchanged. A store into the method's own
objects is made in place and logged so that it can be undone; a read of shared storage is recorded
and a write to shared storage waits in a buffer (§23.1–23.5; ADR-028 B, C). When a result is first
used, or at a barrier, the chain is validated whole — which publishes nothing (§23.7.1) — and its
segments are taken in issue order: each is **released**, its buffered writes published as ordinary
writes, or, when it can no longer be justified — another process wrote what it read, its callee was
dropped, a method or the process's authority changed —, **recovered**: its stores undone, its logs
discarded and the continuation run again from its send. Every segment released before it stays
published, its writes never repeated or retracted: the irrevocable prefix (§23.6, §23.7.3; ADR-028
D). Level 0 needs workers: under the default reference executor `--level0=broad` is a deterministic
form for tests, as in section 11 (`docs/maintain/conformance.md`, "Reference mode").

```sh
$ target/release/manytalk run --level0=broad --eval 'RuntimeDiagnostics levelZeroMode'
#broad
$ target/release/manytalk run --parallel --level0=broad --eval '| box a b c d total counts | box := Array new: 4. a := 12000 factorial. box at: 1 put: 1. b := 12001 factorial. box at: 2 put: 2. c := 12002 factorial. box at: 3 put: 3. d := 12003 factorial. box at: 4 put: 4. total := (a + b + c + d) \\ 1000003. counts := RuntimeDiagnostics levelZero. { total. counts at: 16. counts at: 17. counts at: 18. counts at: 25 }'
#(401989 4 4 0 4)
```

Section 11's four `factorial` sends with a store into the doit's own `box` after each: under
`--level0` each store resolves what has been issued, so the sends run one after another, and under
`--level0=broad` the doit issues all four and goes on. After the sum come `segments`, `released`,
`recovered` and `storesLogged` of `RuntimeDiagnostics levelZero` (its fields 16, 17, 18 and 25):
four segments opened and released, none recovered, four stores logged. Without the flag and under
`--level0` the same doit answers `#(401989 0 0 0 0)`, the same sum without a chain: the answers are
the reference language's, with the flag or without (§21.4). What changes is when the work runs.

**What gains** is where restricted Level 0 stopped: a method with several independent sends of pure
methods of 100 µs or more each, separated by stores to the method's own objects or to shared cells
that do not use their results yet, written as standard Smalltalk with nothing to change — Level 0
adds no syntax, pragma or message (ADR-028 A.6). The doit above is that shape. How much it gains is
measured, not assumed, and a win is published, not required (ADR-028 L.1, L.2, L.5): on the release
machine's 15 workers four such sends of 100 µs, each followed by one store to the method's own
object, run 3.05× faster than without the flag and eight run 4.84× faster, where `--level0` gains
about 1.0×, its first store waiting for the first send (`crates/mt-conformance/benches/RESULTS.md`,
"ManyTalk 0.3: the go/no-go rows on the release candidate").
**What does not gain:** loops and collections — a block the compilers do not inline (`do:`,
`collect:`, `select:`, `inject:into:`, `detect:`, `timesRepeat:`, a block passed as an argument)
ends the chain where it is created, so most collection code ends its chain at its first block, while
`ifTrue:`, `ifFalse:`, `ifTrue:ifFalse:`, `ifFalse:ifTrue:`, `and:`, `or:`, `whileTrue:`,
`whileFalse:`, `repeat`, `to:do:`, `ifNil:`, `ifNotNil:` and their two-argument forms, which the
compilers inline, stay inside a segment (L.2) —;
results stored into objects, since a speculative result lives only on the stack of the method that
sent it and `box at: 1 put: 12000 factorial` waits for its send (H.1); and work inside `Transaction
atomic:`, where nothing speculates and which closes the chain first (I.4). The attempts themselves
are section 11's: a callee reads only immutable data and its own allocations, never storage the
continuation may write or borrowed storage (ADR-022 B.2; ADR-028 G.4, I.3). The corpus's own code is
expected to gain little — slice WS-C9.1's review found no such shape in it —, and its own tests
run 8 to 9 % longer under the flag, measured, not assumed (L.2). A send whose segments keep being
recovered by
other processes' writes is left alone at its own site after a few recoveries, the method's other
sends going on speculating (§26.3; ADR-028 J.4, slice WS-L2.3); fallback is inline execution, never
displaced (§26.3; J.3).

`RuntimeDiagnostics levelZero` answers the chain's fifteen counts after section 11's fifteen
fields — `segments`, `released`, `recovered` and its six causes `recoveredByInterference`,
`recoveredByDrop`, `recoveredByEpoch`, `recoveredByAuthority`, `recoveredByCancellation` and
`recoveredByExhaustion`, then `storesLogged`, `sharedReads`, `sharedWrites`, `writesReleased`,
`resolvedByStepBound` and `resolvedAtPickEnd` —, every one 0 without `--level0=broad`;
`levelZeroMode` answers `#broad`, and
`RuntimeDiagnostics resetLevelZeroPredictor` starts the predictor afresh on every worker. All are
diagnostics (§21.6, §31), as section 11 says of its fields: no decision of a program meant to have
reference semantics may depend on them. `manytalk test --level0=broad` runs the suite under the
flag, the stage-8 tests among it, which run only there, and `manytalk serve --level0=broad` runs
every evaluation of the workspace so, the Processes view's Level 0 line opening *Broader Level 0
(serve --level0=broad):* (section 6).

## 13. The collector

ManyTalk 0.11's collector is the stop-the-world copying collector of the earlier releases, its copy
made by several threads at once since 0.4 (ADR-032; the administrator's decisions D93 and D94),
since 0.5 compacting the heap in place where its copy would not fit under the ceiling (ADR-034;
the heap rule below), and since 0.6 leaving the image's code in a region of its own (ADR-033's
stage C; the frozen code region below): when a collection stops the workers, the stopped workers and the heap's own **copy threads** copy the
survivors together, and the program goes on when the last of them is done. A program sees nothing
else: allocation, stores and the safepoint poll are as they were, and under the reference executor a
collection falls at the same point of a program's run at any thread count, so a seed repeats
(ADR-032 C.3). What changes is how long a pause lasts. Against the administrator's numbers for the
counted samples — the longest pause at most 50 ms and the time in pauses at most 5 % of the run
(D92) —, a loop that churns a 512 MiB live heap paused 232.67 ms a collection on the release machine
with 0.3's serial copy and 32.87 ms with 0.4's default (`crates/mt-conformance/benches/RESULTS.md`,
"The collector's build on the release machine").

**The count-up.** At every start of `run`, `test`, `serve` and `verify --fixpoint`, before the image
loads, the session counts its copy threads up on a scratch heap of its own (ADR-032 D.4; D95 to
D97): first the **break-even volume** V₀, the smallest copy two threads do faster than one (71 to
286 KiB on the machines read), then a copy larger than the machine's largest cache at 2, 4, 8
threads and on to the cores less one, ending at the first step that gains less than 5 % — the
**knee**. Each collection then copies with one thread while the last collection's live words are
below V₀, and above it with one thread for every V₀ of them, the knee's at most. The start waits for
the count-up, within a budget of 100 ms: on the release machine it adds about 11 ms to a start
and 3.5 MiB of memory before the image
loads, on the administrator's 64-core Windows and Linux machines about 27 and 34 ms and 50 and 57
MiB. Nothing is kept between starts. `RuntimeDiagnostics copyThreads` answers what the start chose —
the knee, V₀ in words, the placement, the count-up's time in µs, why it ended (`#knee`, `#cores` at
the cap, `#budget`, …) and its steps as `{ threads. words. nanos }` —, then the threads that copied
the last collection and those it was offered, and an observer's comparison of every full collection
over 64 MiB live with the count-up, which only reports (D.5):

```sh
$ target/release/manytalk run --eval 'RuntimeDiagnostics copyThreads'
#(8 18367 #compact 10927 #knee #(#(2 2623356 3084166) #(4 2623356 1769750) #(8 2623356 1094583) #(15 2623356 1307875)) 0 0 0 nil false 0)
```

On the release machine this start chose 8 threads, the knee, and a V₀ of 18 367 words, 143 KiB, in
10.9 ms; its 20 MiB copy took 1.09 ms at 8 threads and 1.31 ms at 15. No collection had run yet, so
the last six fields are 0, 0, 0, `nil`, `false` and 0.

**The heap rule and its ceiling** (ADR-032 E). The heap collects when the space the last collection
left fills, and grows that space for a program that allocates fast, so that collections take about
2.5 % of the time, keeping at least twice the data that survives and giving memory back once the
program has been quiet for a while. Its ceiling is a quarter of the machine's memory, counted over
the heap's two semispaces. A copying collection needs room for a second copy of what survives, so a
copy alone holds a live set of up to half the ceiling; where a collection's copy would not fit under
the ceiling the heap is compacted in place instead (`--gc-compact auto`, the default; ADR-034), so
that a live set up to about 0.98 of the ceiling runs, its pauses longer than a copy's; a heap whose
data stays below about a quarter of the ceiling copies as before, and one between a quarter and
half of it is compacted with room for twice its data rather than collected more often (ADR-034
B.3, D116). `--gc-compact never` keeps the copy
alone, out of memory past half the ceiling, and `--gc-compact always` compacts every collection
(`MANYTALK_GC_COMPACT` when the option is absent). `RuntimeDiagnostics compactions` reports the
compactions, and `RuntimeDiagnostics collectGarbageCompacting` compacts on request and gives memory
back, for an application about to go idle. The runtime option `--heap-limit SIZE` sets the
ceiling, `64M` or `2G` (a positive integer with `K`, `M` or `G`, powers of 1 024, below 4096G),
above the quarter or below it; `--heap-fixed SIZE` instead holds the heap at SIZE, collecting when
it reaches SIZE and no later, to see how a program behaves with that much memory or to test the
collector (it copies under `auto`; under `always` it holds about 1.02 times SIZE instead of twice
it). `run`, `test`, `serve` and
`verify --fixpoint` take either, before the command or after it, never both; `build` takes neither.
A size below what the image needs stops the command with the image's size. What still does not fit
after a collection at the bound ends as heap exhaustion always does: with `ResourceExhausted` under an
allocation lease, and otherwise with the end of the process that asked for the memory. Its `ensure:` and
`ifCurtailed:` blocks don't run then. A child fails, and its creator sees `ResourceExhausted`; the main
process stops the program with a fatal error, exit status 1:

```sh
target/release/manytalk run --heap-limit 128M --eval '3 + 4'
target/release/manytalk run --heap-fixed 64M --eval '3 + 4'
```

[The command line](../use/cli.md) lists these options beside the collector's others, `--gc-threads`,
`--gc-placement`, `--gc-compact`, `--gc-frozen-code` and `--gc-idle`, with their environment
variables. `--gc-idle` is the idle trigger (ADR-032 E.10): a served image (`serve`, `mcp`) collects
once when it has been quiet for half a second, so that the next request does not meet the stop;
`--gc-idle off` turns it off, `--gc-idle on` turns it on for `run`. Under `test` it changes little:
the reference executor's virtual clock ends a sleep as soon as nothing else can run, so the image
is quiet in real time only while it waits for a file or a socket. `RuntimeDiagnostics idleTrigger`
counts what it did.

**The frozen code region** (ADR-033's stage C; the administrator's decisions D135 and D136). At
the load of `run`, `test`, `serve`, `verify --fixpoint` and `mcp` the image's code — its methods
and blocks, their literals, the Symbols and the completed values, about 27 MiB for the kernel image,
in a reservation of four times that — is laid out in a region that no collection copies or traces, the few slots of it
that point into the heap listed at the load; so a small program copies only its own data at every
collection, 5 to 22 % of the MiB it copied before on the release machine. Nothing changes for a
program but the collector's work: the region's objects are immutable, and no store barrier is
added. It is on by default; `--gc-frozen-code off` (or `MANYTALK_GC_FROZEN_CODE=off`) lays nothing
out, the way back for a heap of rung 10's shape at many workers, which may collect once more with
the region (the CHANGELOG's known limits). `RuntimeDiagnostics frozenCode` answers the region's
record, and `RuntimeDiagnostics collectCodeGarbage` **re-forms** it: the methods replaced since the
load and what only they reached are reclaimed, and the code installed since is folded in, so that
the collections after it no longer copy that code — worth a call after a long session of changes,
since new code is folded in only by a re-form (or the next build), a ceiling's pressure starting
one where it helps:

```sh
$ target/release/manytalk run --eval 'RuntimeDiagnostics frozenCode first'
#on
$ target/release/manytalk run --gc-frozen-code off --eval 'RuntimeDiagnostics frozenCode first'
#off
```

**`--gc-threads <n>`** copies every collection with n threads, the leader included, and skips the
count-up (`--gc-threads 1` is the serial copy; one thread under the reference executor with a
Level 0 form, so that a seed repeats); `MANYTALK_GC_THREADS=<n>` in the environment does the same
when the option is absent. The copy threads are then made after the first collection whose live
words pass 32 MiB, so a small heap copies with the collection's leader and the stopped workers
alone (ADR-032 B.4), and they are placed `spread`, one core of each L3 slice in turn
(`--gc-placement`, D.3). The count-up stays the default (the administrator's decisions D108 and
D109); two cases call for the option, each an advice from the readings below, not a default:

- **A busy machine.** The count-up reads the machine as it finds it at the start, and nothing counts
  again during the run (the administrator's decision D107: "it is ok that a busy machine results in
  a different tune-in as the machine can well also stay busy. So a CLI override would be a better
  idea to handle this."). On the release machine a start beside 15 busy threads chose one thread,
  and its collections of a 256 MB heap took 103 to 116 ms where 15 copy threads beside the same load
  took 34.5 ms (9.2 ms on a quiet machine; `RESULTS.md`, WS-P9.1's `oversubscribed` row). On a
  machine busy at the start, give the count with `--gc-threads <n>`.
- **Large live heaps.** From about half a GiB live, give the cores less one: `--gc-threads 15` on
  the release machine's 16 cores, `--gc-threads 63` on a 64-core Threadripper. The count-up's knee
  is read on a copy of some tens of MiB, and on the three machines read it stopped mostly at 8 on
  the release machine, at 8 or 16 on the administrator's Windows machine and at 8, 16 or 32 on the
  administrator's Linux machine, where a heap of a GiB copies faster with more threads. Rung 10's
  churn over 1 GiB live, a counted sample, paused 74.52, 96.43 and 84.29 ms on the three machines
  under the default and 44.31, 18.83 and 26.85 ms at the cores less one (the reference executor;
  39.99, 18.38 and 40.40 ms at the machines' default workers), and at that count every counted
  sample passed both numbers on all three machines; over 512 MiB the default's choice passed on each
  (32.87, 29.39 and 22.57 ms). `RESULTS.md` has the three machines' sections: "The collector's build
  on the release machine", "… on the administrator's Windows machine" and "… on the administrator's
  Linux machine".

## 14. What 0.11 leaves out

ManyTalk 0.11 is the reference language — stages 1 to 6 of the specification's sequence under both
executors, Level 0 disabled (§21.1) — in every execution without `--level0`, restricted Level 0
(stage 7) with `--level0` (section 11) and broader Level 0 (stage 8) with `--level0=broad` (section
12). It does not claim full conformance. The staged-conformance statement in
[conformance.md](../maintain/conformance.md#the-staged-conformance-statement-of-manytalk-011) lists what the
specification requires since its revision of 2026-12-24 and ManyTalk does not meet yet, transfer
arguments of messages among them. It also lists what ManyTalk
leaves out, each refused before it has any effect and each refusal tested: condition waits, finalizers, replay, public
`become:`, unrestricted native integration, describers, persisted non-quiescent images, parcels
(`manytalk pack` answers "not implemented yet"), a debugger, platforms other than macOS on Apple
Silicon and Windows on x86_64, and remote access to the tools and the MCP server. The image carries its own copy of the statement,
whose `deviations` and `leftOut` name, by facility, what the specification requires or offers and ManyTalk does
not have yet. Its Level 0 field is the session's, `#disabled`, `#restricted` or `#broad`:

```sh
$ target/release/manytalk run --eval 'StagedConformance current levelZero'
#disabled
$ target/release/manytalk run --level0 --eval 'StagedConformance current levelZero'
#restricted
$ target/release/manytalk run --level0=broad --eval 'StagedConformance current levelZero'
#broad
```

Beside the statement, the known limits of 0.11 that a program meets first (the [CHANGELOG](../../CHANGELOG.md) has all):

- An image of 0.10 or older is refused and has to be rebuilt (section 2); before 1.0 no older image
  format is read (D201).
- Many short pieces of work inside one transaction scale less than outside one: a `parallelCollect:` of
  bodies of about 10 µs reads about 3.5 to 3.9 times the speed of a sequential loop on 15 workers with the JIT on. 0.11 is held to
  at least 2.5 times; 5 times stays an open target, bound to no release (D263).
- A Set, Dictionary or Bag of more than 64 slots enumerates its elements in another order than in 0.8 and before,
  which no program may rely on (§11.2). A block that removes *other* elements from the collection it
  is walking may miss some of those that stay and meet some twice: enumerate a copy, or collect
  first and remove after.
- The JIT (section 3) compiles only under the parallel executor, and only on macOS on Apple Silicon
  and Windows on x86_64: the reference executor, every command's default, and a Level 0 session run
  interpreted, and so does a build for any other platform. `thisContext`, non-local returns and the
  global stores run in the interpreter, compiled code exiting to it there; a workload whose code
  outgrows the region grows it, doubling from 64 MiB up to `--jit-code-limit` (1 GiB by default),
  and a full region flushes and compiles again, each flush a world stop. Every parallel session
  outside Level 0 reserves the region's address space and makes its first 64 MiB usable, on Windows as commit charge, and a grown
  region keeps its pages after a flush; `--jit off` is the way out ([the command
  line](../use/cli.md#the-jit); the CHANGELOG's known limits).

- The browser's edits live in the running image unless `manytalk serve --sources-dir` or
  `--project` writes them to the sources (section 7), and a new version of a class with subclasses is refused (the
  administrator's decision D37, question 12).
- `manytalk build` builds the image with the Rust compiler; the in-image compiler compiles what
  the browser changes, and the fixpoint proves that the two agree on every method (section 2; D37,
  question 14).
- An image lineage holds at most 2³² − 3 region tags at once. Since 0.2 every full collection
  returns the retired tags no live object carries, issued again before the lineage's high-water
  mark grows, so only a workload that spends the budget between two collections exhausts it — about
  1.3 hours of allocating parallel callbacks on 15 workers without a collection, while such a
  workload collects about every half second —; the next region creation is then refused with
  `ResourceExhausted`. Compute-only callbacks and futures spend none (the statement's known limits;
  ADR-022 J row 5, slice WS-A12.3).
- Restricted Level 0 gains only what section 11 says: its deferred references live only on the
  stack of the method that issued them, so a store of one into an object waits for it (ADR-022
  D.2); nothing speculates inside a transaction (C.9); a send that touches borrowed storage runs
  inline (B.2); and the predictor's defaults — the floor of 5 µs on an attempt's own run, a method
  left alone after a drop or a refused operand, or after four attempts without overlap — are the
  measured ones (H.2; slices WS-L1.4 and WS-L1.5).
- Broader Level 0 gains only what section 12 says: a speculative result lives only on the stack of
  the method that sent it, so one stored into an object waits for its send (ADR-028 H.1); nothing
  speculates inside a transaction (I.4); and a callee reads neither storage the continuation may
  write nor borrowed storage (G.4, I.3). Each is a lever for a round after 0.3.0 (the
  administrator's decision D74, items 4 to 6).
- A weak structure in region 0, in a shared region, in lent storage or while its owner is inside a
  transaction holds every entry strongly (ADR-023 B.2), which the contract allows: no entry is ever
  promised to vanish (section 4).
- The collector stops the world for every collection, its pause growing with the live heap: at
  the cores less one a 1 GiB heap's copy paused 18 to 44 ms on the machines read (section 13). The
  count-up's choice falls short of that from about half a GiB live, where `--gc-threads` with the
  cores less one is the advice; a probe that tried more threads on a session's own collections was
  read and is not shipped (the administrator's decision D109). Where the heap compacts, its pause
  is longer than a copy's would be: on the release machine 2.0 to 2.9 times the copy's at the same
  collection points with the count-up's threads, about 1.6 times at one thread (ADR-034's readings;
  the CHANGELOG's known limits). Each attempt open at a collection takes a copy chunk of its own,
  512 KiB at a 1 GiB ceiling, so a thousand open attempts make `auto` compact where the copy would
  fit. With the frozen code region a churn over 512 MiB or 1 GiB live at 15 workers may make one
  collection more than at `off`, each pause shorter (D138), and code installed after the load is
  copied at every collection until a re-form folds it in. Zoning by age (ADR-033's stages I and T)
  is designed, its prototypes read on a branch, and not built (D135).
- Claude Code's tools (`manytalk mcp`, `serve --mcp` and the plugin), released in 0.7: their
  notices, gate and approvals guard against the model's mistakes, not against a model that sets out
  to circumvent them ([SECURITY.md](../../SECURITY.md); D143).
- The release archive is unsigned and not notarised: [Installing](../use/installing.md#gatekeeper) says what to do.

## 15. Where to look next

- [cli.md](../use/cli.md) — the `manytalk` command line: every command, option and environment variable.
- [development.md](../maintain/development.md) — commands, repository map, work streams.
- [web-tools.md](../use/web-tools.md) — the browser tools: starting them, the protocol, the sources
  directory, adding a tool.
- [claude-code.md](../use/claude-code.md) — developing applications with Claude Code: the plugin
  `manytalk`, its setup, attaching to a running image, the workflow, security, troubleshooting and
  recovery.
- [architecture.md](../understand/architecture.md) and [adr/](../maintain/adr/README.md) — the load-bearing layouts and the
  decisions behind them; the architecture is an index of ten parts in `architecture/`, the heap
  and the collector ([part 5](../understand/architecture/heap-and-collector.md)) among them.
- [conformance.md](../maintain/conformance.md) — how the specification's required tests become matrix rows,
  the staged-conformance statement and the release gate.
- [programming-model/](../understand/programming-model/README.md) — the §33.6 examples with their narratives, and
  [compatibility-plan.md](../use/compatibility-plan.md) — what classic Smalltalk code meets in ManyTalk.
- [glossary.md](../use/glossary.md) — the vocabulary.
- `spec/foundation_specification.md` — the contract everything implements.
