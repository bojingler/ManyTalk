# Getting started

This walkthrough takes you from a checkout to evaluating ManyTalk code in a freshly built image
and in the browser. It reflects the state after "first light" (2026-10-17); facilities that are
not yet available are listed at the end.

## 1. Prerequisites

- macOS on Apple Silicon (the first target); the code is portable Rust.
- Rust on the stable channel (`rust-toolchain.toml` pins it; `rustup` installs it).
- Python 3 for the conformance tools.

```sh
git clone <this repository> ManyTalk && cd ManyTalk
cargo build --release
scripts/check.sh            # every gate: rustfmt, build, tests, clippy, rustdoc, matrix, tool tests
```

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
to `build/kernel.mtimage` (about 1.1 MB, in about 20 ms). Two builds of the same sources are
byte-identical.

```sh
target/release/manytalk inspect build/kernel.mtimage      # header, segments, classes, symbols, primitives
target/release/manytalk verify corpus build/kernel.mtimage # fails if the sources no longer match the image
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
$ target/release/manytalk run --eval '| n | n := 0. 1 to: 10 do: [ :i | n := n + i ]. n'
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
The value class declared in the last example exists only in that process's image copy:
declarations at run time are the §28.6 new-version route, declarations in Tonel headers the
ordinary one.

An unhandled exception prints a safe report (class, signal context, the sending methods) to
stderr and exits with status 1:

```sh
$ target/release/manytalk run --eval 'nil foo'
Unhandled MessageNotUnderstood
  MessageNotUnderstood>>signal
  UndefinedObject>>doesNotUnderstand:
  UndefinedObject>>DoIt
```

Compile errors (syntax, undeclared variables, the ManyTalk policy rules such as a statement after
`^`) are reported with line and column before anything runs. If `build/kernel.mtimage` does not
exist, `run` builds it from `corpus/` first and says so.

## 4. Change the corpus

Every class is one Tonel file (`corpus/<Package>/<Class>.class.st`): an optional class comment as
a double-quoted string, the header dictionary, then methods preceded by `{ #category : #name }`.
Value classes declare `#kind : #value` with `#fields` and `#equalityKey`; see `corpus/README.md`
for the conventions and ADR-004 for the reasons.

```sh
$EDITOR corpus/Kernel-Numbers/Integer.class.st
cargo test -p mt-boot --test corpus          # the whole corpus must read and compile
target/release/manytalk build corpus -o build/kernel.mtimage
target/release/manytalk run --eval '7 isPrime'
```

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
operation that crosses a process boundary has a plain form and an `under:` form, and a literal
Array of Symbols is the snapshot shorthand.

```smalltalk
| var total |
total := 100.
[ total + 1 ] futureUnder: #(total).                    "a Future answering 101"
[ :x | total := total + x. total ] asSafeCallableUnder: #(total).
Task execute: [ total * 2 ] under: #(total).            "and execute:transferTo:under:"
(Generator on: [ :yielder | yielder yield: total ] under: #(total)) capacity: 4.
#(total) asCapturePlan , #(count).                      "CapturePlan(#total #count)"
CapturePlan build: [ :plan | plan snapshot: #total ].   "the cascade form"
```

The plan is inert data; futures, tasks, generators and safe callables take snapshot entries only
(borrow and allocation requests are for the structured operations of M4, section 8). `manytalk lint corpus`
lists plan entries that are redundant (an immutable binding, or an empty plan: write `future`) or
unknown to the block, and `--fix` also rewrites the keyword-per-facet selectors of the
specification's examples (`futureSnapshotting: #(total)` → `futureUnder: #(total)`).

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

Class-side state is constants (ADR-014). A class variable (`#classVars : [ 'Limit' ]`) or a
class-side instance variable (`#classInstVars`) is bound by the class-side `initialize`, which the
boot phase runs, and sealed afterwards: an assignment anywhere else — a method, a doit,
`classVarNamed:put:` — fails with `ImmutableError`, so there is no lazy initialisation. Declare
`'var Hits'` for a variable that must change at run time (its stores accept shareable values
only) and name its writer in the class comment. Every global binding is sealed too:
`Smalltalk at: #Name put: value` is the one way to rebind a name. `manytalk convert` marks the
class-side variables that classic code assigns outside `initialize`.

## 5. Run the tests

The conformance suite lives in the image: every `TestCase` subclass of the corpus. `manytalk test`
runs each `test*` method in a fresh logical process and reports it; `--filter` selects by
substring of `Package.Class>>selector`:

```sh
$ target/release/manytalk test --filter Example
Examples-ProgrammingModel.Example07ValueVersions>>testValueVersionWorkflow ... ok
Examples-ProgrammingModel.Example10InvocationPrivateCells>>testIndependentInvocationPrivateCells ... ok
2 tests: 2 passed, 0 failed, 0 errors (0.001 s)
```

`--coverage -o build/results.json` writes the results file that flips the rows of the conformance
matrix (see [conformance.md](conformance.md)); the whole suite takes about a minute:

```sh
target/release/manytalk test --coverage -o build/results.json
python3 tools/conformance_results.py build/results.json --stage 1    # the milestone-1 gate
```

The `Examples-ProgrammingModel` package holds the executable examples the specification requires
(§33.6); [programming-model/](programming-model/README.md) has their narratives.

## 6. Open the browser tools

The image serves its own development tools (ADR-008). `manytalk serve` starts the in-image web
server on `127.0.0.1` with a fresh session token and prints the URL to open — the only place the
token is shown:

```sh
$ target/release/manytalk serve
serving http://127.0.0.1:8765/?token=3f2a9c0d6b8e4f1a7c5d2e9b0a6f4c3d
type stop (or press Ctrl-D) to stop the server cleanly; Ctrl-C ends it at once
```

Open that URL in Safari or Chrome. The main menu at the top has four items; the **Browser**
is selected when the page opens. It is a view-only system browser of the live image: pick a
package (say `Kernel-Numbers`), then a class (`Integer`) — the pane below shows the class
definition as a Tonel header and the class comment — then a protocol (`arithmetic`) and a
selector (`+`), and the pane shows the method source with its category, primitive and pragmas.
The **Instance** / **Class** switch above the protocols shows the class side. Everything is read
from the image, so what you see is what `manytalk build` compiled from `corpus/` (and
`manytalk verify` proves the two agree); editing arrives with milestone M7.

The **Workspace** item shows the workspace next to the transcript: the workspace evaluates the
selection or the current line with **Do it** (Ctrl/Cmd-D) and shows the result; **Print it**
(Ctrl/Cmd-P) inserts it after the selection. The transcript shows what the image writes to
`Transcript`: evaluate `Transcript show: 'hi'; cr. 3 + 4` and `hi` appears in the transcript
pane while `7` appears in the workspace. The **Transcript** item shows the same transcript full
width. The selected item is remembered per browser tab; the menu is keyboard operable (Tab to
it, Left/Right to switch). Without the token the page answers `403`; `--port 0` picks a free
port; `--assets-dir web/` serves the page from the working copy while you edit it. The
**Processes** item shows the task serving your tab (every tab has one, so a long evaluation
holds up its own tab only) and, labelled as diagnostics, the scheduler's processes, the actors
with their wait chains — a request cycle between actors is highlighted — and the admission
ledger's counts. [web-tools.md](web-tools.md) has the protocol, the security headers and the
process model (a listener actor, one task per connection).

**Stopping the server.** The listener is an actor (ADR-017 J); a clean stop cancels every
connection, closes the listener and exits with status 0 (`manytalk serve: stopped` on stderr):

- in the terminal that runs `serve`, type `stop` and Enter, or press Ctrl-D (end of input);
- from a program that started `serve` with a pipe as its standard input: write a line `stop`,
  or close the pipe;
- from the page: **Stop server…** in the Processes view (the `server.stop` operation).

Ctrl-C still ends the process at once. Standard input is watched only when it is a terminal, a
pipe or a socket: when it is `/dev/null` or a file — what a background job of a script or of a
non-interactive shell gets — nothing on it stops the server, and the hint says `press Ctrl-C to
stop`. A background job of an *interactive* shell still has the terminal as its standard input,
and reading it would suspend the server (`suspended (tty input)`), so start such a job with
standard input redirected:

```sh
nohup target/release/manytalk serve --port 8790 > build/serve.log 2>&1 < /dev/null &
```

The log then holds the URL with the token: keep it out of version control (`build/` is ignored).

## 7. Futures

A block becomes an independent child with `future` (milestone M2, ADR-011): the child runs in
its own process under the reference executor, and `value` on the `Future` parks the caller until
the result is there. Only values and protocol objects may cross: a captured process-owned object
is rejected with `BoundaryViolation`, and a process-owned result fails the future (observing it
signals `IndependentFailure`).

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

## 8. Structured concurrency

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
one `under:` plan lends it (ADR-013). Lendable storage lives in an explicit region; lending the
whole region read-only lets every callback read it, while nobody writes it:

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
the boundary …`, which names the capture and the fix. Values, read-only literals, safe callables and
shared storage cross without a plan: `#(3 1 2) parallelSort` sorts read-only slices in parallel
callbacks under the sort block converted to a safe callable (ADR-018 F.7).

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
12, 14, 23, 29 and 30 ([programming-model/](programming-model/README.md)) build graphs under
default and explicit leases, a recursive builder without an allocation plan and partitioned
initialization with temporary footprints; `Kernel-Tests/TaskScopeTest` and
`ParallelCollectionTest` cover the protocol.

## 9. Transactions

`Transaction atomic: [ ... ]` runs its block as one atomic, isolated transaction (milestone M5,
ADR-019; §16–19; its closed child transactions milestone M6, ADR-020, §20): its writes become
visible all at once when the block returns, or not at all.
Run the snippets as in section 8.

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
a `Notification` stays inside unless a handler there forwards it. The programming-model examples
16–19 ([programming-model/](programming-model/README.md)) walk through typed reconstruction, an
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
it.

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
The programming-model examples 4, 15 and 26 ([programming-model/](programming-model/README.md))
roll back an inserted node and a recursive construction, and show why transaction order is no
access authority (§20.13); examples 24 and 25 show that latency — a later callback's failure
detected at once, established and answered after an earlier callback's outcome — and that the set
of failures an aggregate reports depends on the schedule while their order does not (§20.12);
`Kernel-Tests/NestedTransactionTest` and `TransactionalCollectionTest` cover the protocol.

## 10. Not yet available

- Since slice WS-T2.2 a transaction reads and writes `var` class variables and class-side `var`
  slots as it reads and writes a `SharedStorage`'s cells. The web server's listener and the system
  services (`Transcript`, `SystemChangeNotifier`) are actors since M3, the connections stay tasks;
  the browser is view-only (editing, the inspector and the debugger arrive with M7).

## 11. Where to look next

- [development.md](development.md) — commands, repository map, work streams.
- [web-tools.md](web-tools.md) — the browser tools: starting them, the protocol, adding a tool.
- [architecture.md](architecture.md) and [adr/](adr/README.md) — the load-bearing layouts and the
  decisions behind them.
- [conformance.md](conformance.md) — how the specification's required tests become matrix rows.
- `spec/foundation_specification.md` — the contract everything implements.
