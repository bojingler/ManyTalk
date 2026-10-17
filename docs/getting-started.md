# Getting started

This walkthrough takes you from a checkout to evaluating ManyTalk code in a freshly built image.
It reflects the state after "first light" (2026-10-17); facilities that are not yet available are
listed at the end.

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
process, ADR-009: it initialises `Processor`, `Transcript` and the class-side state) and writes
`build/kernel.mtimage` (about 1.1 MB, in about 20 ms). Two builds of the same sources are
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

`Transcript` output goes to stdout; the last line is the expression's value. The value class
declared in the last example exists only in that process's image copy: declarations at run time
are the §28.6 new-version route, declarations in Tonel headers the ordinary one.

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

## 6. Not yet available

- `manytalk serve` (the browser tools) is the remaining milestone-1 deliverable: the web server
  and the transcript and workspace tools exist in the corpus but are not yet started from the CLI.
- Futures, tasks, actors, structured scopes and transactions arrive with milestones M2–M6; see
  [roadmap.md](roadmap.md).

## 7. Where to look next

- [development.md](development.md) — commands, repository map, work streams.
- [architecture.md](architecture.md) and [adr/](adr/README.md) — the load-bearing layouts and the
  decisions behind them.
- [conformance.md](conformance.md) — how the specification's required tests become matrix rows.
- `spec/foundation_specification.md` — the contract everything implements.
