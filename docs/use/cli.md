# The `manytalk` command line

`manytalk` is ManyTalk's one executable: it builds an image from the Tonel corpus, runs, tests and
serves images, and checks and converts the sources. This page lists every command, option and
environment variable the binary reads, and what the measuring and test builds add to them, each
with the ADR section or decision that decides it. It is written from the parser,
`crates/manytalk/src/cli.rs` (hand-written, no dependency,
[ADR-007](../maintain/adr/ADR-007-rust-dependency-policy.md)), and the commands' modules beside it;
`manytalk help` and `manytalk help <command>` print the same options in brief.
`tools/cli_doc_check.py` keeps the page complete ([section 8](#8-keeping-this-page-current)).

1. [Synopsis and commands](#1-synopsis-and-commands)
2. [The runtime options](#2-the-runtime-options)
3. [Each command's own options](#3-each-commands-own-options)
4. [Environment variables](#4-environment-variables)
5. [Measuring and test builds](#5-measuring-and-test-builds)
6. [Exit statuses](#6-exit-statuses)
7. [Diagnostics from inside the image](#7-diagnostics-from-inside-the-image)
8. [Keeping this page current](#8-keeping-this-page-current)

## 1. Synopsis and commands

```
manytalk [runtime options] <command> [arguments, options and runtime options]
manytalk --help | -h | --version | -V
```

- **Runtime options** ([section 2](#2-the-runtime-options)) go before the command or after it,
  among its own options (ADR-011 A), for `run`, `test`, `serve`, `mcp` and `verify --fixpoint`,
  whose session they configure; given to any other command, one is a usage error (slice
  WS-K25). Given twice, the later one wins, except that `--parallel` keeps the count an earlier
  `--workers N` gave.
- **Help.** Before the command, `--help` or `-h` prints the general help and `--version` or `-V`
  the version, whatever follows. After `build`, `inspect`, `verify`, `run`, `test`, `serve`,
  `mcp`, `convert` or `lint`, `--help` or `-h` prints that command's help, as
  `manytalk help <command>` does.
- **Values.** An option's value is the next argument (`--seed 7`, never joined to it by `=`, which
  makes an unknown option); `--level0=broad` is one word. Counts, seeds, `--salt` and `--id-key` are
  decimal or `0x` hexadecimal; `--gc-threads` and `--port` decimal; `--timeout` a decimal number of
  seconds, fractions allowed; sizes a positive integer with `K`, `M` or `G` (powers of 1 024; `64M`,
  `2G`; upper case only); `--web-port` decimal; `--mcp-tools` `all` or `read`; `--watch` and
  `--browser` `on` or `off`; `--approval` `call` or `task`.

| Command | What it does | Arguments | Reference |
|---|---|---|---|
| `help` | Prints the general help, or with a command's name that command's (exit 0; an unknown name prints the general help, exit 2) | `[command]` | — |
| `version` | Prints `manytalk <release> (image format F, bytecode B, runtime layout L)`: the release and the image format, bytecode and runtime layout versions this build expects — what a report of an image mismatch should quote (also `--version`, `-V`) | — | [ADR-021 G.2](../maintain/adr/ADR-021-m7-first-outcome.md) |
| `new` | Makes the folder of a new application project: `project.st`, a package for the program and one for its tests, and a `.gitignore` ([below](#a-new-project)) | `<path>` | [ADR-035 B.2](../maintain/adr/ADR-035-claude-code-mcp.md) |
| `build` | Compiles the corpus into an image: lower, run the boot phase (`Smalltalk bootstrap`), save; with further roots or `--project`, an application's image ([below](#application-projects)) | `<corpus-dir> [<root>…] -o <image>`, `--project <dir>` | [ADR-009](../maintain/adr/ADR-009-bootstrap-phases-and-native-corpus.md), [ADR-035 B](../maintain/adr/ADR-035-claude-code-mcp.md) |
| `inspect` | Describes an image (header, segments, classes, primitives, …) or, given a directory, the corpus's packages and their policies | `<image>` or `<corpus-dir>` | ADR-012 §6, ADR-014 §6, ADR-021 G.2 |
| `verify` | Recompiles the corpus and compares it with the image's header; with `--fixpoint` the bootstrap fixpoint | `<corpus-dir> [<root>…] <image>`, `--project <dir>` | [ADR-021 B.4, B.5](../maintain/adr/ADR-021-m7-first-outcome.md), ADR-035 B.3 |
| `run` | Evaluates an expression, or without one what the project's `#run` says ([below](#what-a-project-runs)), in a fresh process and prints the result; a program runs until it ends or is stopped ([below](#run)) | `--eval <expression>`, `[--image] <image>`, `--project <dir>` (with `--build-dir <dir>`), `--no-step-limit`, `--connect <port>`, `--connect <address>:<port>`, `--listen <address>:<port>`, `--data-dir <dir>`, `--keys-dir <dir>`, `--secrets-dir <dir>` | [ADR-011 A](../maintain/adr/ADR-011-m2-runtime-interfaces.md), [ADR-T01 F rows H5, H8, H12](../maintain/adr/ADR-T01-tessera-remote-objects.md) |
| `test` | Runs the image's SUnit tests, one process per test and seed, the run granted a scratch data directory and scratch key directories of its own ([below](#test)); with `--jobs N` in N sessions side by side ([below](#sessions-side-by-side---jobs)) | `--filter`, `--seeds`, `--coverage -o`, `--jobs`, `--timings` | ADR-011 A.1, ADR-022 J row 8, ADR-T01 F rows H5, H8 |
| `serve` | Serves the browser tools on 127.0.0.1 and prints their URL; with `--mcp` also the image's MCP endpoint at `/mcp` over Streamable HTTP, with a token of its own ([below](#the-mcp-endpoint-at-mcp)) | `--port`, `--open`, `--sources-dir`, `--token-file`, `--mcp` (with `--mcp-token-file`, `--mcp-tools`, `--watch`, `--approval`) | [ADR-008](../maintain/adr/ADR-008-web-protocol-and-security.md), ADR-021 D.6, G.4, [ADR-035 C.5, D.3](../maintain/adr/ADR-035-claude-code-mcp.md) |
| `mcp` | Serves the image's MCP endpoint over standard input and standard output, for Claude Code or another MCP client; with a project, its image built afresh and its sources root the endpoint's write grant ([below](#mcp)); `mcp header` prints the `Authorization` header of a `serve --mcp` for a client's headers helper | `--project <dir>` or `--image <image>`, `--web-port`, `--token-file`, `--open`, `--browser`, `--trace-file`, `--mcp-tools`, `--watch`, `--approval`, `--list-tools`; `header --token-file <file>` or `header --port <n>` | [ADR-035 C.3, D.3](../maintain/adr/ADR-035-claude-code-mcp.md), D127 |
| `convert` | Converts Tonel sources between classic Smalltalk and ManyTalk's defaults | `<dir> [--in-place \| --out <dir>]` | [ADR-012 §7](../maintain/adr/ADR-012-immutable-temporaries-by-default.md), ADR-014 §6 |
| `lint` | Reports capture-plan findings and the checks of the sources | `<corpus-dir> [--fix]`, `--project <dir>` | [ADR-013](../maintain/adr/ADR-013-one-plan-per-operation-under.md), ADR-021 C.2, F.6 |
| `pack` | Known to the parser, not implemented (parcels, M10): `manytalk pack: not implemented yet; see docs/maintain/roadmap.md`, exit 2 (`help pack` says the same, exit 0) | — | [roadmap](../maintain/roadmap.md) |

Giving no command is a usage error (`a command is required`, with a line on where to begin, which the general help has
too), and so is a word the parser does not
know (`unknown command`).

### Where the image comes from

`run`, `test` and `serve` look for their image in this order (`session::ensure_image`; ADR-021
G.1, slice WS-H1.1):

1. `--image <path>` (or `run`'s positional `<image>`): a path that names no file is an error;
2. `$MANYTALK_IMAGE`: an empty value counts as unset; a value that names no file is an error,
   never skipped;
3. `build/kernel.mtimage` in the working directory; one of another image format is refused, with its
   path and that of the image next to the executable it was taken over, and never rebuilt: rebuild
   it with `manytalk build` or remove it (ADR-039 G; slice WS-S1);
4. `kernel.mtimage` **next to the executable** — the directory of `std::env::current_exe`,
   canonicalised, so that a symlink into `PATH` resolves —: the release archive's layout, so that
   `./manytalk run --eval '3 + 4'` works from the unpacked archive with no `--image` and no
   `build/`;
5. when none exists, the command builds `build/kernel.mtimage` in the working directory, as
   `manytalk build` builds it, from `corpus/` in the working directory, else from `corpus/` next to
   the executable, and says so on standard error; with neither it fails, naming every place it
   looked, and a corpus that does not compile builds nothing (exit 1). On Windows that image is
   built on the reservation, as `build` builds it, whatever `--zeroed-semispaces` says. The
   checkout's corpus a project's kernel is found in ([below](#a-checkouts-binary)) is not looked
   for here.

**A `corpus/` of another version is refused, not built.** The kernel's sources name the runtime
layout they are written for (`corpus/Kernel-Objects/runtime-layout.st`; ADR-005's note on layout
16), and sources that name none are older. When it is not this binary's, `build`, `verify` and every
command that would build an image itself, also under `--project`, stop with exit 1 and write
nothing. The search does not go on to the next place. The message names the folder, both layouts and
the way out, in commands that can be pasted: the refused `build` or `verify` itself with the
`corpus/` that came with this binary in the old one's place, `manytalk build` for a command that
wanted to build its image, and with `--project` the `--kernel` to add. A path stands in them with
the quotes it needs, for `sh` on macOS and on Windows for both `cmd` and PowerShell. Some paths have
no form that arrives unchanged: one with a control character, and on Windows one with a `%`, a `$`,
a backquote or a typographic double quote. For such a path the message names the words of the
command and says that they are not one to paste. Where the command found the folder by its search,
and the search would go on to the binary's own, moving the folder away helps too, and the message
says so. `lint`, `convert` and `inspect` read such sources as before.

#### A checkout's binary

A binary that Cargo built in a ManyTalk checkout, `<checkout>/target/<profile>/manytalk`
(`target/release/`, `target/debug/`, any profile's directory), has no `corpus/` beside it, which
the release archive's layout gives (slice WS-CC3; [ADR-035 B.2](../maintain/adr/ADR-035-claude-code-mcp.md)).
It finds the checkout's: when no `corpus/` is in the working directory or next to the executable,
and the executable's directory — canonicalised, so that a link into `PATH` resolves — is
`target/<profile>/` under a directory that holds the workspace's `Cargo.toml` (one with a
`[workspace]` table), `crates/manytalk/Cargo.toml` and `corpus/`, that `corpus/` is the kernel's
for every `--project` without `--kernel`. The rule is narrow on purpose: no `corpus/` further up
the tree, none beside another workspace, none for a `CARGO_TARGET_DIR` elsewhere or a cross
build's `target/<triple>/<profile>/` (give `--kernel` there). It reads where the binary is, not
where its sources were: a `CARGO_TARGET_DIR` that names another ManyTalk checkout's `target/`
makes the binaries built there take that checkout's corpus. The order is kept: `--kernel`, then a
`corpus/` in the working directory, then one next to the executable come first. The build's
message names the corpus it took, `… from the kernel's corpus <dir> (the cargo checkout's that
built this binary) and the project's sources <dir>`.

Outside a project the rule does not apply (the slice's review, m1): a checkout's binary that finds
no image as [above](#where-the-image-comes-from) — no `--image`, no `$MANYTALK_IMAGE`, no
`build/kernel.mtimage` in the working directory, no `kernel.mtimage` beside it — fails, naming the
places it looked, rather than writing a kernel image into whatever directory it runs in. A release
binary there takes the `kernel.mtimage` beside it and writes nothing.

`inspect` and `verify` take their image as an argument. Every command refuses an image of another
image format, with the remedy: format 5 is read, and 0.11 wrote format 4. Within a format, `run`,
`test`, `serve` and `mcp` refuse an image of another runtime layout or bytecode version in the same
way, older or newer (`unsupported runtime layout version 16: this ManyTalk has runtime layout 18;
rebuild it with …`). Their refusal says when `$MANYTALK_IMAGE` named the image, and has the whole
command that rebuilds it where it lies, with its paths quoted as
[above](#where-the-image-comes-from): `manytalk build --project` for a project's image, and for any
other the build of the kernel alone. So a server's binary is swapped only with a fresh image
(ADR-023 G.8); `verify` reports the mismatch, and `inspect` reads the image and notes it. Under
`--project` none of this applies: the command builds the project's image afresh and loads it
([below](#application-projects)).

### Application projects

An **application project** ([ADR-035 B](../maintain/adr/ADR-035-claude-code-mcp.md); the administrator's
decision D119; slice WS-AP1) is a directory with a `project.st` at its root, in the STON form of
`package.st`, read by `mt_syntax::tonel::read_project`:

```
"Points and their kin."
Project {
	#name : 'Shapes',
	#sources : 'src',
	#run : 'ShapeCatalog kinds'
}
```

`#name` (required) names the project and its image, `<dir>/build/<name>.mtimage`: letters, digits,
`-`, `_` and `.`, beginning with a letter or a digit, and no Windows device name (`CON`, `NUL`, …).
`#sources` (default `src`) is the **sources root**, a relative path below the directory that stays
inside it once its symbolic links are resolved, under which every package is a directory with its
`package.st` and its class and extension files, exactly as in `corpus/`; the packages' `#requires`
name the kernel's packages as the kernel's name each other. `#run` (none by default) is a string with
the expression that the project runs ([below](#what-a-project-runs)). `#comment`, or a comment before the header, says what the
project is. Any other key is passed over, and the commands that build or check the project warn of it: `bank/project.st: the key
#rum is unknown and passed over: did you mean #run? …`. `examples/shapes` is one: two packages, one extending the kernel's `Integer`.
`examples/are-we-fast-yet` is a larger one, with nine.

<a id="a-new-project"></a>**`manytalk new <path>`** makes such a directory, ready to be opened, run and tested, and prints the three
commands for that, with the program's name as you typed it:

```console
$ ./manytalk new bank
Made bank: the project Bank, with the packages Bank and Bank-Tests.
To write in it:  ./manytalk serve --project bank --open
To run it:       ./manytalk run --project bank
To test it:      ./manytalk test --project bank
```

It holds `project.st`, whose `#run` is `3 + 4` until you write your own, `src/Bank/package.st` (requiring `Kernel-Objects`), `src/Bank-Tests/package.st` (requiring
`Bank` and `SUnit`) and a `.gitignore` for `build/`; no class. The project and its first package have the name of
the path's last part, with its first letter in upper case. So that part has the letters A to Z, digits, `-` and `_`
alone, 100 characters at the most, and begins with a letter or a digit; it is no Windows device name and no name of a
kernel's package: neither `system` nor `sunit`, and nothing that begins with `kernel-`. The rest of the path may have spaces and any letters. The command makes the last part alone, so
the directory it lies in must exist. It takes no option. A path that is there already is refused, unless it is an
empty directory. Then, and when a step fails, nothing is left that the command made, no file is overwritten, and the
exit status is 1; a missing path or a second one is a usage error, 2.

<a id="what-a-project-runs"></a>**What a project runs.** With `#run : 'Account demo'` in `project.st`,
`manytalk run --project bank` evaluates `Account demo`, exactly as `--eval 'Account demo'` would: the output, the answer, the exit
status, the signals, `--reference` and its step limit are the same. `--eval` wins over `#run`. A quote in the
expression is written twice, as in every string: `#run : 'Shop open: ''till 1'''`. Without `#run` and without `--eval`
the command builds nothing, shows the `project.st` with the line in it, and exits 2.

`build` compiles the expression into the image as its entry point, so the image runs it without the project:
`manytalk run bank/build/Bank.mtimage`. An expression that doesn't compile, or names a class that neither the project nor the
kernel has, is said with its place, `bank/project.st:5:10: #run: undeclared variable Acount`. For `build` and for
`run` without `--eval` it is an error, for `lint` a finding. `serve`, `mcp`, `test` and `run --eval` warn and go on, for the
browser may be where you put it right. Whether the objects understand the messages shows when it runs.

ManyTalk 0.11 passes over `#run` without a word: it builds, tests and serves such a project, and its `run` needs `--eval`.

`build`, `verify`, `run`, `test`, `serve` and `lint` take `--project <dir>`, and with it
`--kernel <dir>`: the **kernel's corpus** the image is built over, by default the corpus `run`
finds — `corpus/` in the working directory, else next to the executable, else the cargo checkout's
that built the executable ([above](#a-checkouts-binary)). A kernel of another runtime layout is
refused ([above](#where-the-image-comes-from)), but not by `lint`. Without `--project`, `--kernel`
is a usage error, and under it so are `--image` (`run`, `test`, `serve`), `--sources-dir` (`serve`)
and a root or a corpus directory given beside it (`build`, `lint`).

- **The roots** (B.3). The image is built from two roots, the kernel's corpus and the project's
  sources root, their packages ordered together by their requirements, the kernel's packages first
  in their own order (`mt_syntax::tonel::read_roots`). A package name the two roots define is an
  error, and so is a method two files define: an application never overrides a kernel method
  (D119, question 4). So is an extension of a kernel class whose selector a kernel superclass
  defines — an override in effect: an extension adds only a selector the class does not
  understand from the kernel —, and an application's class or `#globals` entry naming a global
  the kernel binds (`Transcript`, `Processor`); each error names both sides. An application
  class's own methods override its kernel superclass's as any subclass's do. `build <corpus-dir>
  <root>… -o <image>` builds the same from the roots named, in any order: the kernel's corpus is the
  root that defines the class `Object`, and every other is an application's. So it is for `verify`. A
  directory given with `--kernel` that doesn't define `Object` is an error before anything is built.
- **The application's packages** (B.4) are the package directories under the sources root, read at
  each start: their classes are initialised in the build's load step, `serve` confines the
  browser's write-back to them, `test` runs their tests and `lint` reports their findings.
- **The load step** (B.7, D119 question 5 (a)). The privileged boot (`Smalltalk bootstrapExcept:`)
  initialises and seals the kernel's classes alone and sends no message to an application class;
  the application's methods are installed only after it, by ordinary processes, then its classes'
  `local`, `dynamic` and `once` facilities are built as `classDefine` builds a run-time class's
  (ADR-021 C.8), its class-side `initialize` methods run in ordinary processes — in the packages'
  load order, superclasses first, under ADR-011 E.3 as a run-time class's, so that one storing a
  fresh identity object into a class-side binding fails the build with the violation's text — a
  facility made by hand among them, `DynamicBinding default:`, `ProcessLocal fresh:` or `WriteOnce
  rule:`: an application declares its forms in the header ([the
  language](language.md#class-side-state)) —, and its class sides are sealed. `build` reports
  the step's line, `load: …`.
- **The corpus hash** of a project image is the one definition over the packages of both roots in
  their load order, the kernel's first; over the kernel's root alone it is the kernel image's hash,
  unchanged. `verify --project` therefore proves the kernel's sources and the application's: an
  edit of either, or another release's kernel, is a mismatch. The hash has nothing of `project.st`, so
  `verify` compares `#run` with the image's entry point itself.
- **Afresh.** `run`, `test` and `serve --project` build the project's image before they load it —
  the image is a build artefact of the sources (D2) — with the build's messages on standard error,
  so that standard output keeps what the command prints. `run --build-dir <dir>` builds it into
  `<dir>/<name>.mtimage` instead and writes nothing under `<project>/build/`, so that processes
  started together on one project each build and load an image of their own ([`run`](#run)).
- **The write.** Every build, the kernel's included, writes its image to a temporary file beside
  the target, `.<name>.writing-<pid>-<n>`, flushed and renamed over it — the directory synced
  after the rename on POSIX —, so that no reader loads half an image and a failed build leaves the
  old image in place; a later build removes such a file a killed build left once it is ten
  minutes old.

## 2. The runtime options

`run`, `test`, `serve` and `verify --fixpoint` open a **session** — a heap, a scheduler, an
admission ledger (`session::RuntimeOptions`) — and the runtime options configure it; "all four"
below means these four. No other command takes one: each refusal below is a usage error, exit
status 2 ([section 6](#6-exit-statuses)), that names the option as given (slice WS-K25; ADR-011
A's amendment of 2026-11-19; until then they were accepted and changed nothing).

- **`verify` without `--fixpoint`** opens no session: a runtime option before the command or
  after it is refused ("`--seed` needs `--fixpoint`: …").
- **`build`** runs its boot phase with none of them, and `inspect`, `convert` and `lint` run no
  Smalltalk: before the command every one is refused ("`--seed` is not a build option: …"), before
  `build` `--level0` (either form), `--heap-limit`, `--heap-fixed`, `--gc-threads`,
  `--gc-placement`, `--gc-compact` and `--gc-frozen-code` with reasons of their own (the boot phase
  never speculates, ADR-022 A.1, I; the build forms no frozen region, ADR-033 G.1, G.5); after the
  command every one is an unknown option of it (`inspect` takes its path alone).
- **`--low-latency` with `--level0`** (either form), in either order, is refused ("`--low-latency`
  and `--level0` exclude each other: …"; ADR-037 F.3, J.6). It takes every `--gc-compact` setting
  since slice WS-Y4 (WS-Y3 refused `always` with it; ADR-037 H).
- **`--seeds` and `--timeout`** are `test`'s alone: given to `run`, `serve` or
  `verify --fixpoint`, before the command or after it, either is refused ("`--seeds` is not a run
  option: it applies to `test` alone").

A runtime option before the command changes no help form: `--help`, `-h` and `help` before the
command, and `--help` and `-h` after it, print the help as without it, and `--version`, `-V` and
`version` the version.

**Meant for:** *use* — for running programs; *tune* — a capacity a large program may raise;
*test* — for tests and for replaying a run; *measure* — for measurements and the collector's
checks. An environment variable stands in for its option only when the option is absent; one
whose value is unusable is reported on standard error (`manytalk: MANYTALK_GC_THREADS ignored:
…`) and ignored.

| Option | Value | Default | Environment | Commands | Meant for | What it does | Reference |
|---|---|---|---|---|---|---|---|
| `--reference` | — | the default of `test`, `mcp` and `verify --fixpoint` | — | all four and `mcp` | test | The deterministic reference executor: one worker, every scheduling decision drawn from the seed, so that the order of the processes repeats; nothing compiled | [ADR-011 A.1](../maintain/adr/ADR-011-m2-runtime-interfaces.md) |
| `--parallel` | — | the default of `run` and `serve` | — | all four and `mcp` | use | The parallel executor: the processors less one worker threads (`available_parallelism` − 1, at least one) over the shared heap, the real clock, compiled code where there is any; on Windows one processor group's processors less one (63 on two groups of 64), placed by Windows (the administrator's decision D123) | ADR-011 A.2; [ADR-024](../maintain/adr/ADR-024-windows-version.md) (the workers' groups), item 5 |
| `--workers N` | 1 to 4 096 | the processors − 1, at least 1 | — | all four and `mcp` | use | The parallel executor with N worker threads, the calling thread one of them (1: the parallel scheduler on one thread); on Windows the system places them at any count (D123) | ADR-011 A.2; ADR-024 (the workers' groups) |
| `--seed N` | integer | 1 | — | all four and `mcp` | test | The seed of every scheduling decision under the reference executor. `run` and `serve` take that executor for it, unless `--parallel` or `--workers` is given too; there it is a label of the repetition | ADR-011 A.1 |
| `--seeds A..B` | A ≤ B | — | — | `test` | test | Each selected test once per seed, the worst outcome counted | ADR-011 A.1, ADR-022 J row 8 |
| `--timeout S` | seconds > 0 | none under the reference executor, 10 s under the parallel one, scaled for a large image (slice WS-K77) | — | `test` | test | The wall-clock limit of one test | ADR-011 A.1, A.2 |
| `--band-weights a,b,c` | three integers | `1,4,16` | — | all four | tune | The weighted round-robin weights of the low, normal and high band | ADR-011 A.1 |
| `--ledger-children N` | integer | 65 536 | — | all four | tune | Admission-ledger capacity for child records | [ADR-003](../maintain/adr/ADR-003-process-scheduler-ledger.md) |
| `--ledger-endpoints N` | integer | 16 384 | — | all four | tune | Admission-ledger capacity for endpoint records | ADR-003 |
| `--ledger-actors N` | integer | 4 096 | — | all four | tune | The actor table: the actors that exist at once | [ADR-017 A.2, F.1](../maintain/adr/ADR-017-m3-actors-runtime-interfaces.md) |
| `--ledger-leases N` | integer | 16 384 | — | all four | tune | Lease records: the borrows and allocation leases alive at once | [ADR-018 A.5](../maintain/adr/ADR-018-m4-structured-execution-runtime-interfaces.md) |
| `--ledger-aggregates N` | integer | 4 096 | — | all four | tune | Scope records with their aggregates: the task scopes, parallel collections and reductions alive at once | ADR-018 A.5 |
| `--mailbox-capacity N` | integer ≥ 1 | 1 024 | — | all four | tune | The capacity of a mailbox spawned without one, which admits by rejecting | Foundation §15.10 |
| `--secondary-pool N` | 1 to 4 096 | none | — | all four | use | The secondary pool of `Task execute:on: #secondary`: N worker threads of its own under the parallel executor | §6.6, ADR-011 H.1 |
| `--orec-stripes N` | a power of two, 16 to 2²⁸ | 2¹⁸ (2 MiB) | — | all four | measure | The size of the striped orec table of the shared locations outside `SharedStorage` cells and `var` bindings | [ADR-019 D.1](../maintain/adr/ADR-019-m5-transactions-runtime-interfaces.md) |
| `--speculation-window N` | integer | 16 | — | all four | test | How many positions past a closed-child family's frontier may run ahead inside a transaction as candidates; 0 runs every member after its predecessors | [ADR-020 J.2](../maintain/adr/ADR-020-m6-closed-child-transactions-runtime-interfaces.md) |
| `--level0`, `--level0=restricted` | — | off | — | all four | use, an experiment | Restricted Level 0 (stage 7): a send of a pure method may run as a speculative attempt on a helper worker | [ADR-022 A.1](../maintain/adr/ADR-022-m8-restricted-level0-runtime-interfaces.md) |
| `--level0=broad` | — | off | — | all four | use, an experiment | Broader Level 0 (stage 8): restricted Level 0 whose continuation runs on past stores as segments | [ADR-028 A.2](../maintain/adr/ADR-028-m9-broader-level0.md) |
| `--heap-limit SIZE` | a size below `4096G` | a quarter of physical memory | — | all four | use | The heap's ceiling, its memory over both semispaces; on Windows its commit charge too | [ADR-032 E.8, E.9](../maintain/adr/ADR-032-parallel-copying.md), [ADR-034 C.6](../maintain/adr/ADR-034-sliding-compaction.md); D92, D124, D125 |
| `--heap-fixed SIZE` | a size below `2048G` | — | — | all four | measure, test | The heap held at SIZE instead; not with `--heap-limit` | ADR-032 E.8; [ADR-031 J.2](../maintain/adr/ADR-031-collector-evidence.md) |
| `--gc-threads N` | 1 to 4 096 (0 in the build `copier-oracle`) | the count-up | `MANYTALK_GC_THREADS` | all four | use | The threads each collection copies with; skips the count-up; changeable while the session runs ([at run time](#the-copy-threads)) | ADR-032 B, D.4, D.6; D107, D109 |
| `--gc-placement NAME` | `compact`, `spread` or `none` | `compact` with the count-up, `spread` without | `MANYTALK_GC_PLACEMENT` | all four | measure | Where the copy threads go | ADR-032 D.3 |
| `--gc-compact WHEN` | `auto`, `never` or `always` | `auto` | `MANYTALK_GC_COMPACT` | all four | use | Which full collections compact the heap in place instead of copying it; changeable while the session runs ([at run time](#compaction)) | [ADR-034 B.1, B.3](../maintain/adr/ADR-034-sliding-compaction.md); D116 |
| `--gc-idle SETTING` | `off`, `on` or `<T ms>:<quarter\|half\|grown10[@ms][+…]>:<fits ms>[:once][:<backstop s>]` | `on` (`500:half+grown10@10:100:180`) under `serve` and `mcp`, `off` under `run`, `test` and `verify --fixpoint` | `MANYTALK_GC_IDLE` | all four and `mcp` | use | The idle trigger: one collection of the heap once the image has been quiet for T, worthwhile and fitting, once a quiet gap, and the memory backstop ([the idle trigger](#the-idle-trigger)) | [ADR-032 E.10](../maintain/adr/ADR-032-parallel-copying.md); D189 |
| `--gc-frozen-code on\|off` | `on` or `off` | `on` (since slice WS-FC4; D136) | `MANYTALK_GC_FROZEN_CODE` | all four and `mcp` | use | Whether the load lays the image's code out in a region of its own that no collection copies or traces ([the frozen code region](#the-frozen-code-region)) | [ADR-033 G, H](../maintain/adr/ADR-033-zoning.md); D133, D135, D136 |
| `--low-latency` | — | off | — | all four and `mcp` | use, an experiment | Engages the process-local young space under every executor, interpreted and compiled: each process allocates its short-lived objects in a local space of its own and collects them without stopping the others; every collection of the heap takes the local spaces, a copy or a compaction alike ([the process-local young space](#the-process-local-young-space)); not with `--level0` (either form) | [ADR-037](../maintain/adr/ADR-037-process-local-young-space.md); D193, D195 |
| `--gc-local-budget SIZE` | a multiple of `32K` from `32K` to `1024M`, with K or M | `1M` | `MANYTALK_GC_LOCAL_BUDGET` | all four and `mcp` | use | The words a process allocates locally between two of its local collections, under `--low-latency` alone ([the process-local young space](#the-process-local-young-space)) | [ADR-037 A.2](../maintain/adr/ADR-037-process-local-young-space.md); D193 (1) |
| `--jit on\|off` | `on` or `off` | `on` under the parallel executor, so also for a plain `run` and `serve` (D164 (2), D269); the reference executor never compiles | `MANYTALK_JIT` | all four and `mcp`, `on` under the parallel executor alone | use | Whether the session runs bytecodes as compiled code between sends, arm64 on macOS and x86-64 on Windows, inside a transaction's attempt too ([the JIT](#the-jit)); `off` the opt-out; beside `--level0` (either form) accepted, and nothing compiled | [ADR-036](../maintain/adr/ADR-036-jit.md); D164, D167 |
| `--jit-code-limit <size>` | a size with `K`, `M` or `G` (powers of 1024), from `16K` to `1024G` (on Windows `4095M`) | `1G` | `MANYTALK_JIT_CODE_LIMIT` | all four and `mcp`, with the JIT on | use | The size the JIT's code region grows up to from its first 64 MiB, below `1G` lowering the default and above it raising it; at the limit a full region waits for its payback alone ([the JIT](#the-jit)); beside `MANYTALK_JIT_CODE_BUDGET` the region keeps the budget's fixed size | [ADR-036](../maintain/adr/ADR-036-jit.md) A.4; D185 |
| `--method-cache-sets N` | a power of two, 64 to 65 536 | a set per 8 of the image's methods, 1 024 to 16 384, resized as code loads | `MANYTALK_METHOD_CACHE_SETS` | all four and `mcp` | tune | The method cache's sets a worker, two ways of 32 bytes each, fixed for the session: 1 MiB a worker at 16 384, 4 MiB at 65 536 ([the method cache](#the-method-cache)) | [ADR-039 C.2, I](../maintain/adr/ADR-039-method-cache-and-hashed-method-dictionaries.md); D201 (5) |
| `--zeroed-semispaces` | — (the Windows build only) | off | — | all four | use, on Windows | The heap's two semispaces as zeroed allocations, half the ceiling each, committed at once; the compaction's side tables, committed whole at its first, about 1.1 % of the ceiling, and the frozen code region's words, about 27 MiB, above it | [ADR-027 B.2](../maintain/adr/ADR-027-levers-follow-ups.md), [ADR-034 C.6](../maintain/adr/ADR-034-sliding-compaction.md); D62, D69, D125, D126 |

### Executors, seeds and the clock

`manytalk run` and `manytalk serve` use the whole machine. Their processes run on several **workers**,
threads of the operating system over one heap, and methods are compiled to machine code where ManyTalk
can do that, on macOS on Apple Silicon and on Windows and Linux on x86-64. This is the **parallel executor**
([ADR-011 A.2](../maintain/adr/ADR-011-m2-runtime-interfaces.md)). The **reference executor** is for
finding mistakes: one worker, nothing compiled, and an order of the processes that repeats. Every
decision of the scheduler — how long a process runs while another one waits for its turn, whose turn
comes next — is drawn from a number, the seed.

| Command | Without an option | The other one |
|---|---|---|
| `run`, `serve`, also `serve --mcp` | parallel, compiled | `--reference`; `--seed N` for another order, which repeats too |
| `test`, `mcp`, `verify --fixpoint` | reference, seed 1 | `--parallel`, or `--workers N` |

The last of `--reference`, `--parallel` and `--workers N` counts, and each of them counts more than
`--seed N`: beside `--parallel` or `--workers` a seed only labels the run.

**What a program sees of several workers:**

- **Another order in every run.** Processes that don't wait for each other run at the same time. Which
  one is first, whose message an actor gets first and what stands in which line of the Transcript may
  be different every time. What ManyTalk promises stays: `value` waits, `parallelCollect:` answers in
  the order of the elements, and the messages and the lines of one process keep their order among
  themselves.
- **Mistakes that one worker may never show.** Two processes can't change the same object at the same
  time; ManyTalk refuses that before it happens. But a program can still count on an order that nobody
  promised: it looks whether a future is ready instead of waiting for it, say, or starts two
  transactions and expects the first one to be the first to commit. With one worker this may have gone
  well every time.
- **More threads and a little more memory.** On a Mac with 16 hardware threads `run --eval '3 + 4'`
  takes 4 ms longer than with `--reference`, 63 ms instead of 59, and a server that has just started has
  4 MiB more, 79 instead of 75.
- **The report of a deadlock** ends in `(parallel)` instead of the seed.

To find such a mistake, let the order repeat: `run --reference` does the same again and again, as long as
the program doesn't wait for the clock or the network, and `run --seed 2`, `--seed 3` and so on each
have an order of their own. In a test, `manytalk test --seeds
1..100` tries a hundred orders ([below](#test)), and `--parallel` adds the real thing.

**How many workers** there are, unless `--workers N` says so: the hardware threads less one, which stays
with the operating system and with what waits for files and the network, and at least one.

| Hardware threads | Workers | |
|---|---|---|
| 1 or 2 | 1 | one process at a time, compiled; `--workers 2` takes both of two |
| 4 | 3 | |
| 16 | 15 | |
| 128 | 127, on Windows 63 | |

On Linux a limit on the process counts, that of a container or of `taskset`. `--secondary-pool N` configures the secondary pool of `Task execute:on: #secondary` (§6.6): N
worker threads of its own beside the default pool's under the parallel executor, while the
reference executor's one worker serves both. **On Windows** `available_parallelism` answers one
processor group's processors, so the default is that group's less one (63 on the administrator's
machine of two groups of 64), which Windows itself placed over both groups, one to a core, in the
readings of 2026-11-20 (ADR-024's section, item 9). By the administrator's decision D123 the
default stays and Windows places the workers at every count, `--workers 65` and above included;
only the measuring build `worker-groups` gives each worker but the first its whole group
(`SetThreadGroupAffinity`), by the rule `MANYTALK_WORKER_GROUPS` names
([ADR-024](../maintain/adr/ADR-024-windows-version.md)'s section "Windows' processor groups for the workers").
Under `test` (and `build`'s boot phase) the reference executor sleeps on a virtual clock, so that a
sleep ends as soon as nothing else can run and replays with the seed; `run`, `serve` and
`verify --fixpoint` sleep on the monotonic clock, so `SystemClock sleepMillis:` lasts its duration
under either executor (ADR-011 notes "WS-K3"). The debugging guide,
[development.md](../maintain/development.md#debugging-and-fault-injection), says more on reference mode,
parallel mode and the capacities.

### Level 0

`--level0` (also `--level0=restricted`, slice M8.0;
[ADR-022 A.1](../maintain/adr/ADR-022-m8-restricted-level0-runtime-interfaces.md)) runs the session under
restricted Level 0, off by default: `RuntimeDiagnostics levelZeroMode` answers `#restricted`
(`#disabled` without the flag), and so does `StagedConformance current levelZero`. `--level0=broad`
([ADR-028 A.2](../maintain/adr/ADR-028-m9-broader-level0.md), slice M9.0) runs broader Level 0, `levelZeroMode`
answering `#broad`, the continuation running on past stores as a chain of segments released or
recovered at resolution since slice WS-L2.1 (`mt_interp::level0_chain`). Bare `--level0` stays
restricted (the administrator's decision D74, item 1). `run` and `serve` run it on all cores, as they
run everything, and `--reference` beside it is the deterministic form. Any other value (`--level0=wide`) is a usage
error, exit status 2, and `--level-0` is an unknown option. Under `test` and the reference executor
either form is a deterministic test form, whose outcomes are compared with the same tests' under
`--reference` without the flag, the oracle (ADR-022 A.2, F.2; ADR-028 A.3); under `serve` every
connection's doit runs under it, the served image inheriting the session's form; under `verify
--fixpoint`, the one `verify` form that runs Smalltalk, the fixpoint's process. Under the reference
executor with either form every copy of the heap runs at one thread
([`--gc-threads`](#the-copy-threads)).

**When it is worth it.** Level 0 needs workers, so give `--parallel` with it. The answers are the same with the flag or
without; what changes is when the work runs.

```sh
$ target/release/manytalk run --parallel --level0 --eval '| a b c d | a := 12000 factorial. b := 12001 factorial. c := 12002 factorial. d := 12003 factorial. (a + b + c + d) \\ 1000003'
401989
$ target/release/manytalk run --parallel --level0=broad --eval '| box a b c d total counts | box := Array new: 4. a := 12000 factorial. box at: 1 put: 1. b := 12001 factorial. box at: 2 put: 2. c := 12002 factorial. box at: 3 put: 3. d := 12003 factorial. box at: 4 put: 4. total := (a + b + c + d) \\ 1000003. counts := RuntimeDiagnostics levelZero. { total. counts at: 16. counts at: 17. counts at: 18. counts at: 25 }'
#(401989 4 4 0 4)
```

The second one shows, after the sum, the segments opened, released and recovered, and the stores logged. Under `--level0` each of its
stores waits for the sends before it, and all four counts are 0.

- **What gains:** a method with several independent sends of pure methods of 100 µs or more each, written as usual: there is no
  syntax, pragma or message for it. A send qualifies when its method stores into no object and uses no `thisContext`, has a loop or
  several sends of its own, and gets values, read-only objects, classes, or blocks that take along nothing but such. Under
  `--level0=broad` stores into the method's own objects, or into shared storage, may stand between the sends, as long as they don't
  use the results yet.
- **What doesn't:** loops and collections, whose block needs each result at once; anything inside `Transaction atomic:`; a method that
  reads or stores what can change; a send that takes less than about 5 µs; and a result that is stored at once
  (`box at: 1 put: 12000 factorial`). Under `broad` a block that the compiler doesn't inline (`do:`, `collect:`, `timesRepeat:`) ends
  the chain where it is made; those of `ifTrue:`, `and:`, `whileTrue:`, `to:do:`, `ifNil:` and their kin are inlined.
- **What costs:** code that only looks pure. If a method works long and then reads something that can change, signals, or calls a
  primitive that no attempt may run, that work is thrown away and done again. So put the effect first.

`RuntimeDiagnostics levelZero` answers the counts, `RuntimeDiagnostics withoutLevelZeroDo: [ … ]` runs a block without Level 0, and
`RuntimeDiagnostics resetLevelZeroPredictor` lets it learn anew. They are diagnostics: no decision of a program may depend on them.
The measured gains and costs are in `crates/mt-conformance/benches/RESULTS.md`; how it works is
[part 8 of the architecture](../understand/architecture/level0.md).

### The heap

**`--heap-limit SIZE`** ([ADR-032 E.8, E.9](../maintain/adr/ADR-032-parallel-copying.md); slice WS-R1P.3; the
administrator's decisions D92 and D94) is the heap's **ceiling**, its memory over both semispaces,
any size the address space allows below `4096G`, above or below the default: a quarter of physical
memory (`mt_platform::physical_memory`, a cgroup's or a Job Object's limit where lower; 4 GiB where
nothing answers; 32 GiB on the release machine). Each semispace reserves the ceiling
(`HeapConfig::ceiling_words`), the collection threshold's bound is the ceiling less the
compaction's side tables, about 0.98 of it, under `--gc-compact auto` and `always` and half of it
under `never` (ADR-034 B.1, B.3, C.1), and the heap rule (E.2) adapts the threshold below it,
keeping pauses near 2.5 % of the time. **The compacting bound** (C′, below) also reserves the
compaction's shadow pool (slice WS-RC6): a buffer of 32 KiB for each copy thread the machine
allows — `RuntimeDiagnostics heap`'s `copyThreadsMaximum`, the processors the process may use less
one, or the start's `--gc-threads` where higher —, at most a 128th of the ceiling: 480 KiB on the
release machine (15 copy threads). So the bound is the machine's: the same at every
start on one machine, whatever the count-up chooses and with or without `--gc-threads`, and
different on a machine with other processors, by at most the 128th; a bound meant to repeat is
stated per machine, with its `copyThreadsMaximum` (on a 64M ceiling 8 152 026 words at 15 and
8 148 016 at 16 or more). A ceiling below what the image needs is a usage error, exit status 2,
naming what it needs — under `--gc-compact never` twice the image, under `auto` and `always` the
image and its side tables, about 1.02 times it (ADR-034 C.3) —, and so is a ceiling the system
refuses to reserve; a refused default ceiling is halved, down to 2 GiB, and the lowering said once
on standard error. At the bound, a request that still does not fit after a collection is what heap
exhaustion is without it: `ResourceExhausted` under an allocation lease; in plain code the existing
fatal error of the main process, exit status 1, and in any other process — a Task, a `future`, a
scope's fork, an invocation, an actor's turn — a line on the session's reporter (`fatal
interpreter error in process 7 (a Task): …`) and `ResourceExhausted` where its creator observes it
(the administrator's decision of 2026-12-17, D199; slice WS-K96). Such a process ends without running
its cleanup blocks, `ensure:` and `ifCurtailed:` (§27.6.8). What it had borrowed, its allocation leases and the
transfers that nobody has claimed are returned or disposed of as at any other end. The ceiling counts the heap alone.
What the runtime takes beside it is not counted: its tables, the compiler's memory, the buffers of
files and connections, and the copies that arithmetic makes of long numbers, for a moment up to seven
times their length. The system is asked for the copies of numbers of a megabyte or more first.
Where it refuses them, the arithmetic signals an `Error`; a comparison with a Fraction or a Float
is a heap exhaustion then. Asking is no promise: where another thread or program takes the
memory in between, the program can still end.

**The ceiling also bounds the stacks of each process**, which lie beside the heap
([ADR-003](../maintain/adr/ADR-003-process-scheduler-ledger.md), "the bound of a process's stacks"): they may use as much
as the ceiling, and at most 1 GiB. A block that calls itself gets about 365,000 levels deep at `64M`, 1.4
million at `256M`, and 5.8 million at `1G` and above. Deeper, `ResourceExhausted` is signalled in the process,
and its handlers and `ensure:` blocks run. That is more than a full heap does: it ends the process without its
`ensure:` blocks.

**On Windows the ceiling bounds the commit charge too** ([ADR-034
C.6](../maintain/adr/ADR-034-sliding-compaction.md); the administrator's decisions D124 and D125; slice
WS-RC4). Windows charges the commit limit for every page the heap commits, touched or not, and a
copy commits its to-space ahead of what it carves — a copy chunk for every open attempt label —,
so before the slice a heap under `--gc-compact never` with a thousand attempts open was charged
twice its 1 GiB ceiling. Now the heap's charge, both semispaces' committed pages and the side
tables', is held within the ceiling: a pause whose charge, with what the heap commits before its
next collection, passes the ceiling gives back the excess alone, the pages never touched first,
and a copy commits ahead only within the room the ceiling leaves, committing past it on demand;
a pause within the ceiling gives nothing back. Within the room, a copy commits its to-space
up to the from-space's allocated words before anything moves and touches the survivors alone, so
the peak commit charge may reach about twice the largest copy's from-space while the working set
stays near the live data ([ADR-033](../maintain/adr/ADR-033-zoning.md)'s look of WS-W3). A copy may pass the
ceiling by the words it copies and one 16 MiB commit step, the pause returning within it. Where the
system refuses a commit past that room, the process's out-of-memory report comes inside the copy,
not before it (ADR-024 B.6 as amended). Nothing changes on macOS and Linux, which charge touched
pages, nor under `--heap-fixed`, which has no ceiling.

**The pages touched ahead** ([ADR-032 F item 3](../maintain/adr/ADR-032-parallel-copying.md) as amended; the
administrator's decision D138; slice WS-FC6): between collections a copying heap touches its idle
semispace ahead of the next copy, up to the live words, their growth since the last collection and
the copy's tails, so that the copy does not pay the first touch of its pages. After a requested
collection (`RuntimeDiagnostics collectGarbage` or `collectCodeGarbage`, a save's) no growth is
expected: a program that asks for a collection after its setup is not given pages its next copy
may never use (rung 10 at 1 GiB under the reference executor with the frozen code region: a
footprint of about 4 480 MiB where it was 5 000; ADR-033 H.5). The trade: a live set that grows
after the request pays its new pages' first touch inside its next full collection's pause, at the
first-touch cost per MiB ADR-032 F item 3 gives — about 50 µs on the release machine (Apple
Silicon), 178 µs on the Linux machine and 207 µs on the Windows machine (both x86-64) —, so
100 MiB of growth adds about 5 ms to that pause on the release machine and 18 to 21 ms on the
x86-64 machines, once.

**`--heap-fixed SIZE`** (E.8; ADR-031 J.2's hold of slice WS-K15, spelt `--heap-limit` until
slice WS-R1P.3) holds the heap at SIZE instead, below `2048G` (`HeapConfig::fixed_words`): the rule
inert, the logical threshold SIZE from the start, counted from the last copy's top, out of memory
once the live words and the words carved since reach SIZE, the reservation twice SIZE — so that its
collections fall at the same words at any copy-thread count: the study's held cells (`gc_costs`'
grids B) and runs whose collection points must not depend on the rule. With `--heap-limit` it is a
usage error, and so is a SIZE below the image (named in a semispace's words).

**`--zeroed-semispaces`** ([ADR-027 B.2](../maintain/adr/ADR-027-levers-follow-ups.md), the administrator's
decision D62; the Windows build's grammar and help alone, D69 question 3 (a)) takes both
semispaces as zeroed allocations committed at once — the ceiling's commit per process from its
start, at most 2 GiB — where by default the heap commits its reservation as it fills (ADR-024
B.6). Its ceiling is at most 2 GiB, so a `--heap-limit` above `2G` or a `--heap-fixed` above `1G`
beside it is a usage error (ADR-032 E.8, the review's N3; WS-R1P.3's review, m3). **Each
semispace is half the ceiling** (ADR-034 C.6; the administrator's decision D125, "Halve its
semispaces"; slice WS-RC4), so that its commit stays within the ceiling, where before it committed
twice 2 GiB at any ceiling: the threshold's bound is half the ceiling under every
`--gc-compact` setting, without the compaction's 0.98 of it, so **the live set it holds is below
half the ceiling** — about 1 GiB at its 2 GiB, where a compacting heap held up to about 1.96 GiB
under it before —, a compaction holding a live set past a quarter of the ceiling in place that the
copy's floor of twice it would not. So beside it a ceiling below twice the image is a usage error
under every `--gc-compact` setting, the message naming twice the image as what it needs (WS-RC4's
review, m4). The compaction's side tables are zeroed allocations under it
too, about 22.5 MiB at its 2 GiB ceiling, committed whole at the first compaction and freed when
given back (ADR-034 C.4; slice WS-RC3): **once the heap has compacted they are committed above
the ceiling**, about 1.1 % of it, since the semispaces stay exactly half the ceiling each (the
administrator's decision D126, "Keep half, document it"). **So are the frozen code region's
words** (ADR-033 H.5; slice WS-FC2), with the region formed (`--gc-frozen-code on`): the region is
a reservation of its own, committed as the load and each re-form fill it — about 27 MiB for the
kernel image —, above the semispaces' halves of the ceiling, as the side tables are.

**Low space** ([ADR-032 E.11](../maintain/adr/ADR-032-parallel-copying.md); the administrator's decision D200;
slice WS-LS1). Under a ceiling — `--heap-limit`, or the default — or `--heap-fixed`, the heap reads
at the end of every global collection its live words against the threshold's bound: it enters **low
space** at a collection that leaves 3/4 of the bound or more live (left at 0.6 or less) and, while
low, becomes **critical** after 5 allocation-driven collections in a row each leaving under 2 % of
the bound free (left at 5 %). `run`, `test`, `serve` and `mcp` write one line on standard error at
each entry, at most one a minute per level — the low level's a statement, `manytalk: low space: 82 %
of the heap's bound live after a collection (37.0 of 45.1 MiB, --heap-limit 64M)`,
the critical one's with advice, `manytalk: critical: 5 collections in a row left under 2 % of the
heap's bound free (0.6 %; 98 % of the time since in collections); give the program more memory or
let it free some`. A signal, never an error: a request that does not fit after a collection is out
of memory as before (E.8; D199). `test`'s results file names the run's episodes (`low_space`), and
the measuring build `gc-log` marks the collection that enters or leaves a level
(`low_space=enter|leave|critical`). `RuntimeDiagnostics lowSpace` reads the levels
([below](#7-diagnostics-from-inside-the-image)).

### The copy threads

**`--gc-threads N`** ([ADR-032 B, D.4, D.6](../maintain/adr/ADR-032-parallel-copying.md); slice WS-R1P.1) copies
each collection with N threads, the leader included, under either executor: the stopped workers take
the seats first, then copy threads of the heap's own, parked between collections and created after
the round of the first collection past 32 MiB live (`HeapConfig::copy_threads`,
`copy_threads_at_live_words`), so a small heap under the reference executor copies on its one
worker. N is 1 — the copy's one-thread setting, no helper — to 4 096 (0, the serial copy as the
collector's oracle, in the test build `copier-oracle` alone); another value is a usage error, exit
status 2. Without it `MANYTALK_GC_THREADS=N`, and without both the count-up.

**The count-up** (ADR-032 D.4 to D.6 as the administrator's decision D95 orders them; slice
WS-R1P.4). At every start, before the image loads, the session copies a scratch heap of its own:
first at one and at two threads over a doubling sweep from 64 KiB to 4 MiB, three runs of each
size, which finds V₀, the smallest copy two threads do faster than one by more than 10 % (the
medians; 72 or 143 KiB on the release machine); then a copy beyond the largest cache the machine
reports — the larger of V₀ and that cache and a quarter more: 20 MiB on the release machine, 32 MiB
assumed where none is reported — at 2, 4, 8 threads and on, doubling, to the cores less one (2, 4,
8, 15 on the release machine). It stops at the first step that gains less than 5 % over the best
and keeps the last step that gained, the **knee**, whose copy threads stay as the heap's. Its
budget, 100 ms (D97; the start waits for it, D96), is looked at before each step, and a step
started within it runs to its end: about 10 ms on the release machine, 32 ms on the
administrator's 64-core Linux machine, where the scratch heap alone is advised for huge pages
(`madvise(MADV_HUGEPAGE)`), and 25 ms on the administrator's Windows machine, its pages 4 KiB
(slice WS-R1P.2). The scratch heap's footprint, both semispaces, stays under the session's own
ceiling (`--heap-limit`, twice `--heap-fixed`, else the default) and its copy beyond the cache at
most 256 MiB: a copy over either bound is not made, the sweep runs alone, and the knee is D.6's
count (`#memory`; the integrator's ruling of 2026-11-13), as it is for one core, a refused scratch
heap and a budget spent before the knee's first step. The count-up counts to min(the cores, the
processors the process may use) less one. Each collection then copies with one thread below V₀ of
the last live words L and with min(knee, ⌊L ÷ V₀⌋) above it (`HeapConfig::copy_break_even_words`),
the symbol table's array, which no thread copies, not counted in L.
Nothing is kept between starts, and `RuntimeDiagnostics copyThreads` reports it. Where the
count-up cannot run (its scratch heap refused), D.6's fallback: the processors the process may use
less one, within 1 and 16. The count-up counts the machine as it finds it and nothing counts again:
on a busy machine give N, which skips it (D107); from about half a GiB live give the cores less one
(D109; [the collector](../understand/architecture/heap-and-collector.md#the-count-up) has the reasons).

**`--gc-placement NAME`** (ADR-032 D.3; slice WS-R1P.4) places the copy threads, never the workers:
`compact` (an L3 slice's cores, then the next slice's, SMT siblings last; the count-up's order and
its default), `spread` (one core of each slice in turn, SMT siblings last; the default where no
count-up runs, as under `--gc-threads` or `MANYTALK_GC_THREADS`) or `none` (the default of Windows'
reservation arm while its copy was serial, until slice WS-R1P.2 ported the parallel copy there;
since then that arm counts up and places as every platform does). The threads are pinned with
`sched_setaffinity` on Linux and `SetThreadGroupAffinity` over both processor groups on Windows. On
Linux the order is made around the start thread's processor, which leads the count-up's copies
(`/proc/thread-self/stat`): its core is left out, `compact` starts at its slice and `spread` ends at
it (D.3's amendment of 2026-11-13). On macOS `compact` and `spread` both run the copy threads at the
QoS class `QOS_CLASS_USER_INTERACTIVE` (performance cores first), and `none` leaves them at the
default. Without it `MANYTALK_GC_PLACEMENT=NAME`.

**One thread where a seed must repeat.** An image's save and its load copy at one thread whatever N
is, and so does every collection under the reference executor with either Level 0 form (ADR-032
question 2's scope as amended on 2026-11-12: Level 0's candidacy reads the method cache, whose
entries the layout decides, so a seed repeats only on one layout; `RuntimeOptions::copy_threads`).
There the start counts nothing up, unless `--gc-compact always` (below).

**At run time** (slice WS-E10.2; ADR-032 B, D.4 as amended). `RuntimeDiagnostics copyThreads: N`,
or the System reporter's *Tunables* row in the web tools (`system.set`,
[web-tools.md](web-tools.md)), sets the count while the session runs, with `--gc-threads N`'s
meaning: V₀'s rule off, every collection copying with at most N threads. N runs from 1 to the
processors the process may use less one (`RuntimeDiagnostics heap`'s `copyThreadsMaximum`); the
start's `--gc-threads` keeps its range of 1 to 4 096, and setting the start's count again is always
taken and brings the start's V₀ back. The world is stopped for the change, so it applies from the
next collection on, never inside one. Every count it can set finds the compaction's shadow buffers
waiting (slice WS-RC6): the pool is sized at the start by `copyThreadsMaximum`, or the start's
count where higher, so a raised count neither grows the pool nor moves the compacting bound. A
higher count's copy threads are made after the stop, where the heap makes copy threads at all (past
32 MiB live); a lower count leaves the threads beyond it parked. The copying bound counts a copy
chunk per thread, so `auto`'s switch is decided again (below). The count-up's knee stays reported in
`RuntimeDiagnostics copyThreads`; `RuntimeDiagnostics heap` reports the count in force. It is
refused under the reference executor with a Level 0 form, where every copy stays at one thread so
that a seed repeats.

**Replay.** A change a program makes, `RuntimeDiagnostics copyThreads:` or `compactionSetting:` in
its own code, is part of the run: under the reference executor it falls where the program and the
seed put it, so the run replays from its seed. A change from the System reporter, or from another
session's evaluation under `serve`, arrives when someone presses Apply: a run with such a change
does not replay.

### Compaction

**`--gc-compact WHEN`** ([ADR-034 B.1, B.3](../maintain/adr/ADR-034-sliding-compaction.md); slices WS-RC1,
WS-RC2, WS-RC2d) says which full collections compact the heap in place instead of copying it
(`HeapConfig::compaction`; `mt_heap::compact`). Without it `MANYTALK_GC_COMPACT=WHEN`, then
`auto`; another word is a usage error, exit status 2.

- **`auto`**, the default since slice WS-RC2: the collections whose copy fails B.2's test at the
  collection's start compact. Under a ceiling the active semispace's touched pages, the larger of
  the idle one's and the carved words with a copy chunk's tail for each copying thread and each
  label, and the side tables' touched pages must fit under the ceiling, else the collection
  compacts. On Windows, where the heap commits its reservation as it fills, the test also asks
  the system for the copy's commit ahead, and a copy whose commit is refused compacts instead of
  ending the process out of memory (ADR-034 B.2; slice WS-RC3). The threshold's bound is C′ from
  the start (the administrator's decision D116; C′ = (the ceiling − the shadow pool) × 16 384 ÷
  16 736 since slice WS-RC6, about 0.979 of it: the threshold and its side tables, the pool a
  buffer of 32 KiB for each copy thread the machine allows (`copyThreadsMaximum`, or the start's
  count where higher), at most a 128th of the ceiling, the bound so the machine's;
  `HeapConfig::compacting_bound_words`), so that
  `--heap-limit` holds a live set up to about 0.98
  of itself and a heap whose live words pass about a quarter of the ceiling compacts at the heap
  rule's floor of twice them instead of collecting more often. The **copying bound** — half the
  ceiling less the last copy's tails, a TLAB tail a worker and half the next copy's tails as the
  test counts them, a lane chunk a copying thread and a copy chunk an open label: a few MiB below
  half (`HeapConfig::copying_bound_words`) — divides the heap's pages: the pause that places the
  rule's threshold, or the live words and the leading request, past it is the **switch**, and a
  full collection that copies with the threshold and its round's request within it again is the
  **return**. While the threshold lies within it the heap copies with ADR-032's pages, as before;
  from the switch to the return the idle semispace is given back in every pause and not touched
  ahead, and the side tables are held, given back on the return and after any collection that
  leaves the heap copying (B.2, C.5). The rule reads ĉ per method (C.2); E.3's give-back after a
  shrink — since the administrator's decision D113 also, while the heap is switched, in every pause
  whose threshold lies within the copying bound, so that it returns after its live words drop —
  runs inside the pause over both semispaces (C.5). A heap under `--heap-fixed` or without a
  ceiling never compacts by the test, and a `--heap-limit` between about 1.02 times the image and
  about four times it loads already switched (its first threshold, twice the image, past the
  copying bound).
- **`never`**: every collection copies under half the ceiling as above; a ceiling below twice the
  image is refused (under the other settings, below the image and its side tables).
- **`always`**: every full and requested collection compacts under C′ — `--heap-fixed SIZE` under
  it holds about 1.02 SIZE where a copy holds twice SIZE, at the same collection points.

A compaction falls where the copy would, under counts and `--heap-fixed`, one layout at any thread
count: so under the reference executor with a Level 0 form a compaction under `always` takes the
collection's threads while every copy keeps one (ADR-034 A.8, question 7;
`HeapConfig::serial_copies`), and under `auto` the start stays at one thread with no count-up
there. An image's save and the count-up's scratch heap still copy. Where the side tables (2.2 % of
the reservation, made at the first compaction, touched ahead between rounds as the threshold
grows; on Windows reservations of their own, committed ahead of each compaction's mark and
decommitted when given back, slice WS-RC3) are refused, or on Windows that commit, the collection
copies within its reservation under every setting, the round's bound the copying bound with no
switch in its pause (a request that led it past the copying bound is out of memory), and the next
full collection asks for them again. The measuring setting
`budget`, C′ from the start, was retired when `auto` took its meaning (B.3, D116; slice WS-RC2d):
the word is a usage error like any other. `RuntimeDiagnostics collectGarbageCompacting` compacts on
request under every setting but `never` and gives the idle semispace's pages, the active one's
above the threshold and the side tables' back; `RuntimeDiagnostics compactions` reports
`{ compactions. lastMillis. maxMillis. lastLiveWords. lastMovedWords. densePrefixWords.
lastThreads. setting. switches. sideTableWords }` (B.4).

**At run time** (slice WS-E10.2; ADR-034 B.1 as amended). `RuntimeDiagnostics compactionSetting:
#always` (or `#auto`, `#never`), or the System reporter's *Tunables* row, changes the setting while
the session runs. The world is stopped for the change, so the next collection reads it from its
start, never a pause that has begun. `auto` and `always` are taken both ways. After any change of
either setting, `auto`'s switch is decided again by one rule. A heap whose threshold, carved words
or active semispace's touched or planned pages lie past the copying bound is switched, counted in
`switches` as a load's switch, and it returns only by B.2's return, in a pause. Entering `always`
ends a switch, with no return counted. `never` is taken where the heap holds what `never` from the
start would hold. It is refused while `auto` has switched, with the ceiling below twice the live
words, with the threshold past half the ceiling, and with pages a compaction touched beyond what
`never` holds. Each refusal names why and changes nothing. `compactions`' `setting` reports the
setting in force. Under the reference executor with a Level 0 form, a session started under `auto`
copies at one thread, and `always` set at run time compacts at one thread too (the session's
count); a session started under `always` compacts with the count it found.

### The idle trigger

**`--gc-idle SETTING`** ([ADR-032 E.10](../maintain/adr/ADR-032-parallel-copying.md); the administrator's
decision D189; slice WS-K92, round GC0's M1) collects the heap once when the image has been quiet
for a while, so that the next request does not meet the stop the words left before it would force
(`mt_sched::quiet`, `Executor::collect_if_quiet`). Without it `MANYTALK_GC_IDLE=SETTING`, then the
command's default: on under `serve` and `mcp`, whose images wait for requests in real time, off
under `run`, `test` and `verify --fixpoint`, whose collections stay where allocation puts them.
Another value is a usage error, exit status 2.

- **Quiet** — no worker stepping a process (an idle worker's look for work is none), no runnable
  process, no request in progress, for T; and then no actor with a message queued or a sender
  waiting behind a turn. A request in progress is the supervisor's word: `mcp` and `serve
  --project --mcp` count the client's requests the image owes an answer, an approval waiting in
  the client's dialog included. An image that wakes on its own — a poll, a periodic timer — is
  never quiet for long; `serve`'s listener and the browser tools' connections accept and poll in
  slices of 250 and 20 ms today, so there the trigger has nothing to do.
- **Worthwhile** — the words allocated since the last collection reach a share of the heap rule's
  budget (`quarter`, `half`) or a tenth of the live words (`grown10`; `grown10@N` only where the
  predicted pause is N ms or more); several joined by `+`, any of them passes. The default's
  `half+grown10@10` gives a large heap, whose stop a request would feel, the eager growth test, and
  spares a small one, whose stop is under a millisecond, the collections it would cost.
- **Fits** — the predicted pause, the live words times the pause per word of the last three idle
  collections (before the first, an idle copy's default: 2.64 ns over the copy threads) or of the
  fastest recent collection, whichever is less, is at most `fits ms`.
- **Once a gap** — a quiet gap, from the image turning quiet to its turning busy again, is decided
  once: one collection, or none. A timer due within the predicted pause puts the decision off.
  `:once`, round GC0's prototype's word, may be written and changes nothing.
- **The memory backstop** — after `backstop s` (default 180) quiet, counted from the last gap that
  followed allocation or a request (a wake that allocates nothing does not restart it), where the
  idle semispace holds 64 MiB or more and `--gc-compact` is not `never`, one requested compaction
  gives its pages back (`RuntimeDiagnostics collectGarbageCompacting`'s); `0` for none.

`on` is `500:half+grown10@10:100:180`. The collection is an ordinary stop: a requested one to the
heap rule (ADR-032 E.4), led by the idle worker that decided it, a process that becomes runnable
during it waiting as at any stop. The measuring build `gc-log` records it under the cause `idle`
(the backstop's under `compacting`), with `idle_predicted_ns=` and `idle_waited=`;
`RuntimeDiagnostics idleTrigger` answers its counts. Nothing is added to the allocation path; with
the trigger on, a scheduling decision reads one flag.

### The process-local young space

**`--low-latency`** ([ADR-037](../maintain/adr/ADR-037-process-local-young-space.md) C.3, F.3; the
administrator's decisions D193 (4) and D195; slice WS-Y2) engages the process-local young space,
off without it: `HeapConfig::low_latency`, fixed when the session's heap is made, read by every
executor. `run`, `test`, `serve`, `verify --fixpoint` and `mcp` take it, before the command or
after it; `build` refuses it, and so does a session with `--level0` (either form): Level 0 with the
local space is not built (J.6).

- **What it engages** (slices WS-Y2, WS-Y3): the session's heap reserves **space 3** (`base +
  3·SPACE_STRIDE`), and each process running outside a transaction's attempt allocates there —
  closures, contexts, arrays, number boxes, the objects `basicNew` and the audited primitives
  make, up to 8 KiB each — while every store of a reference into a heap slot tests whether it
  publishes such a local object: one that would become reachable from outside its process
  **escapes in place**, it and every local object it reaches marked global. When a process has
  allocated `--gc-local-budget` words since its last **local collection** (1 MiB by default,
  `MANYTALK_GC_LOCAL_BUDGET`), it marks what its own roots reach and recycles the rest in place,
  only that process waiting; a process whose survivors pass four budgets, or whose chunks pass
  eight after a collection (fragmentation), freezes its local objects global in place. Every
  collection of the heap — the threshold's, a request's, the idle trigger's, an image's save —
  takes every local object it reaches and empties space 3: a copy copies them with the semispace,
  and since slice WS-Y4 a compaction (`--gc-compact always`, the ceiling's `auto`, a requested
  one) moves them to the compacted semispace's end and a re-form (`collectCodeGarbage`, the
  ceiling's) reads them, as without the switch (ADR-037 H). `RuntimeDiagnostics
  collectLocalGarbage` runs the sender's local collection on request, and `RuntimeDiagnostics
  localSpace` answers the counters, which the browser's System view shows (slice WS-Y4). The
  answers are the same with the switch and without it.
- **How**: the interpreter runs `Plain`'s on twin (`PlainLowLatency`), chosen once per dispatch,
  whose own stores test without reading the switch, and so do the primitives that store on hot
  loops (`at:put:`, `instVarAt:put:`, the string builder's appends); the other primitives' and the
  runtime's stores test the switch first; the JIT compiles `Plain` code with the test inline
  before each reference store, on arm64 and on x86-64 alike, the miss to the interpreter's on
  twin.
  Code inside a transaction's attempt tests nothing: no local object exists there (ADR-037 H).
- **Without it** the interpreter runs its off twins, whose instructions are those before the
  switch existed, and the JIT emits the code it emitted before, byte for byte (ADR-037 F.3).

### The frozen code region

**`--gc-frozen-code on|off`** ([ADR-033 stage C, G.1 to G.5, H](../maintain/adr/ADR-033-zoning.md); the
administrator's decisions D133, D135 and D136; slice WS-FC1) says whether the session's load lays
the image's code out in a region of its own (`HeapConfig::frozen`). Without it
`MANYTALK_GC_FROZEN_CODE=on|off`, then `on`; another word is a usage error, exit status 2, and
`build` refuses it (its heap is the one a save writes). `run`, `test`, `serve`, `verify
--fixpoint` and `mcp` take it, before the command or after it.

- **`on`**: at the load, G.1's rule selects every compiled method and block, their inner objects
  and read-only literals (no binding: the globals' and the class variables' are rebound in place),
  every Symbol, `nil`, `true`, `false` and every completed value of the image — about 27 MiB of the
  kernel image — and lays them out at `base + 2·SPACE_STRIDE`, filled once. No collection,
  copy or compaction, requested or not, copies, marks or traces it; its slots that refer out of it
  (the methods' classes, the bindings: about 40 800, the **outward list**) are roots of every
  collection. Code compiled after the load lives in the ordinary heap, as before, until a
  re-form folds it in (below). The heap rule's floor counts the region's words, so that
  collections fall where they fall at `off`; a ceiling and a fixed heap count them once (G.2).
  WS-Z5r read the load about 5 ms longer (the rule's walk and the layout). The default since slice
  WS-FC4 (the administrator's decision D136; H.4).
- **`off`**, the opt-out (the default from slice WS-FC1 until slice WS-FC4): the heap's two
  semispaces alone, as before slice WS-FC1 — the way back for a workload of rung 10's shape at
  many workers (ADR-033 H.6, question 1).

What it changes for a program: nothing it may observe but the collector's work and
`RuntimeDiagnostics frozenCode` (`{ setting. words. objects. outwardSlots. formMillis.
loadMillis. reforms. declined. reclaimedWords. foldedWords. lastReform }`: the region's own cost
at the load and the whole load's time, and its re-forms;
[section 7](#7-diagnostics-from-inside-the-image)). Nothing stores into the region after the load:
the store paths that could — a method's literal, a Symbol, a read-only literal — refuse already
(G.4). A method replaced after the load leaves its region copy as floating garbage, at most the
region's words, and what only dead region code names stays reached (a removed global's value,
say; G.6, the review's m3) until a re-form or the next load.

**The re-form** ([ADR-033 G.7, H.9](../maintain/adr/ADR-033-zoning.md); the administrator's decision D136;
slice WS-FC3). `RuntimeDiagnostics collectCodeGarbage` asks for one; under a ceiling
(`--heap-limit`) and `--gc-compact auto` a collection whose copy B.2's test refuses with the region
counted tries one too where the estimate of the region's garbage — the words of the region's
methods an install replaced or a removal took out since the load or the last re-form — covers the
shortfall. In one stop: a full mark from
the roots with the region traced and its outward list no root; the region's dead objects reclaimed
by a slide over its range; the surviving new code — the installed methods compiled since the load
or the last re-form, their blocks, inner objects, read-only literals and the Symbols and completed
values they name, never a binding nor an open attempt's object — folded in above the slid top;
then the collection's copy, which no longer copies what was folded. Under a ceiling the copy must
fit B.2's test with the region's garbage counted; where it does not the re-form is declined and
counted, and the collection runs as it would have. The region is reserved beyond its load's words
(four times them, at least 64 MiB of address space, touched as a re-form fills it); a fold-in that
would pass it folds what fits. No option and no variable of the shipped binary: the measuring
build `frozen-knobs`' `MANYTALK_FROZEN_REFORM=<n>` re-forms every n-th collection for the checks.
**A session's heap with the region does not save**: `mt_heap::ImageError::FrozenRegion` names
G.5 (only `build` saves, from a heap no load gave a region). **On Windows** (since slice WS-FC2;
ADR-024 B.6 as amended) the region is a reservation of its own, committed up to its words as the
load and each re-form's fold fill it — about 27 MiB for the kernel image — and given back above a
re-form's new top; the heap's commit charge counts it once, so that `--heap-limit` holds the
semispaces, the compaction's side tables and the region together (D124, D125). **A known limit**
(the review of slice WS-FC2, n1): a re-form's fold commits the words it adds inside the stop,
after the copy's commit ahead was capped at the room the ceiling left, so during that stop the
charge may pass the ceiling by the words folded — the region's growth, which the semispace's copy
then no longer carries —; the rule step at the stop's end holds it within the ceiling again.

### The JIT

**`--jit on|off`** ([ADR-036](../maintain/adr/ADR-036-jit.md); the administrator's decisions D164 and D167;
slices WS-J1a, WS-J1b and WS-J5a) says whether the session runs compiled code. Without it
`MANYTALK_JIT=on|off`, then **`on` under the parallel executor**; another word is a usage error,
exit status 2. `run`, `test`, `serve`, `verify --fixpoint` and `mcp` take it, before the command or
after it.

**What "on by default" means** (D164 (2), D269). The JIT comes with the parallel executor, where it is
on unless `--jit off` or `MANYTALK_JIT=off` says otherwise: so a plain `manytalk run` or `serve` runs
compiled code. The reference executor never compiles: with `--reference`, and under a plain `test`,
`mcp` or `verify --fixpoint`, the session stays interpreted, and so does the Claude Code plugin's
server. Under either Level 0 form nothing is compiled (below).

- **`off`**: the interpreter alone; the opt-out under the parallel executor, the way back for a
  workload the JIT does not suit and the way to spare its memory (below). Until slice WS-J5a it was
  the default.
- **`on`**, the parallel executor's default: a process outside transactions and Level 0 (the `Plain` mode, ADR-036 D.1) runs each
  method and block, at its first activation, as arm64 code compiled from its bytecodes, on the
  interpreter's own frames, so that every exit leaves an interpreter frame and the interpreter
  takes over there (B.1). Compiled code runs temporaries, instance variables through the access
  check, literals, sealed globals, the outer temporaries, the special selectors' SmallInteger, Float and
  identity cases, jumps and closures' creation (slice J1a), and since slice J1b sends and returns:
  a send goes through its inline cache — a compiled method's frame pushed and its code entered —
  or through the interpreter's own send (a primitive, a marker method such as `ensure:`,
  `doesNotUnderstand:`), the code of a method or block it activates entered at once; a return
  pops its frame and goes on in its caller's code. `thisContext`, a non-local return and the global
  stores stay the interpreter's (A.5). Since slices J3b1 (arm64) and J3b2 (x86-64) code inside a
  transaction's attempt (`Transaction atomic:`) runs compiled too, in a mode of its own (D.3): a
  method is compiled once for outside attempts and once for inside, and no code of one runs in the
  other. It compares the code-modification epoch at its sends, backward jumps and sealed global
  reads, a change retrying the attempt as the interpreter does; it stores into an instance
  variable or an outer temporary of an object the innermost attempt or `atomicNested:` layer
  allocated in place, and into any other through the interpreter's store, which records the old
  contents for a rollback; its sends go through their inline caches or the interpreter's own send
  in the attempt's mode. **An explicit `on` needs
  the parallel executor**, which `run` and `serve` have without an option: with the reference executor
  — `--reference`, a `--seed` alone, or the default of `test`, `mcp` and `verify --fixpoint` — it is a
  usage error ("`--jit on` needs the parallel executor …"), since the
  reference executor stays the interpreter and the oracle (B.8); there `MANYTALK_JIT=on` is
  ignored, and the default asks for nothing. **Level 0 stays interpreted** (D.4 (b), D164; slice WS-J4): beside `--level0` or
  `--level0=broad` the session runs with no compiled code and no notice of its own — every
  process of a Level 0 session runs in Level 0's modes, which the JIT does not compile, or in an
  attempt, which runs interpreted under Level 0 —, and `MANYTALK_JIT_STATS` counts `compiled=0`;
  since slice WS-J5a's review such a session makes no code region either (below), so it never
  asks for one and gives no notice that the JIT is off, `--jit on` beside the flag included, on a
  build that makes no JIT as on one that does.

What it changes for a program: nothing it may observe — the answers, the exceptions and the step
counts are the interpreter's (B.3) — but its speed. The JIT compiles on macOS on arm64, since
slice WS-J2a on Windows on x86-64 and since slice WS-JL on Linux on x86-64. Where the session gets no executable memory it runs
interpreted. That is so where a system refuses it — some virtual machines and sandboxes, a binary
re-signed with the hardened runtime and no `allow-jit` entitlement (C.5 item 6), a Windows process whose
Arbitrary Code Guard prohibits dynamic code (C.3), a service that SELinux confines on Linux, or a limit on the
size of files there (`ulimit -f`) below the region's (C.6) —, and where this release builds no JIT: Windows and Linux on arm64,
macOS on x86-64. **The notice** `manytalk: the JIT is off: …; the program runs interpreted` (C.1), once
a process on standard error, is for a session that asked for the JIT (`--jit on`, `MANYTALK_JIT=on`). The default
asks for nothing and runs interpreted without a word. `RuntimeDiagnostics jit first` answers `#off` then, and the
System view of the browser shows it.

**Its memory.** A session that runs the JIT — every parallel session by default — makes its code region before anything runs: since slice WS-K80 (the administrator's
decision D185) the address space of its limit, **`--jit-code-limit <size>`** (1 GiB by default),
and 4 KiB of trampolines, of which the first 64 MiB are usable. On macOS the pages are committed
as code is written. So they are on Linux, a megabyte at a time: the region is a file in memory there, `/memfd:manytalk-code` in
`/proc/<pid>/maps`, mapped twice, writable and executable, and a container's memory limit counts its pages as shared memory. A core dump leaves it out, so there is no compiled code in
one. On Windows the region is one section backed by the paging file and mapped
twice, writable and executable; since slice WS-K80 the section is reserved and its pages committed
as the region grows, so that its commit charge is the region's size — 64 MiB at first, at most
the limit and 4 KiB —, beside the heap's (ADR-034 C.6); until then the section was charged whole
when it was made, 64 MiB. The charge is the system's, not the process's private bytes (Task
Manager's commit size): the section's pages are shared. The reservation adds its page tables to
the private bytes, about a 256th of the limit (4 MiB at `1G`), and its page entries to the
system's charge, about a 512th (slice WS-K80W, which ran the Windows half).
`--jit off` (or `MANYTALK_JIT=off`) makes no region, nor
does a session under either Level 0 form. The code lives in one region per process (C.1), shared
by the workers — a method is compiled once, by the first worker that runs it (A.3). **When the
region is full** — its size, its table (an entry per 256 bytes) or its inline caches' sites — it
compiles nothing more: its code runs on, and what it does not hold runs interpreted. Every
further activation of a method it so refused is a miss — not the first on each worker: a doit
compiled once shows nothing —, and so is a compilation of a method the payback rule's last flush
took away (not a flush of dead code's: the live part it drops compiles again because it was
dropped). The misses count activations, not methods: one hot method it refused, activated about
an eighth as often as the region compiled since its flush, is enough. A full region decides in
a world stop — at its fill, when its misses since its last flush or growth reach an eighth of the
compilations since its last flush, and again after each step a byte of its code while it waits —,
weighing the census of its code: when at least half of it is dead (methods the collector let go,
doits run once) it is **flushed at once**; otherwise, when below its limit the misses reached
their share — activations of methods it refused and recompilations, the working set's part it
does not hold —, it **doubles**, up to its limit, instead of flushing (not where its inline
caches' sites filled it, which a growth does not change): nothing moves, the code, the table, the
inline caches and the frames keep their addresses, and the methods it refused compile. Otherwise it waits until the steps the
workers have run since its last flush reach sixteen for each byte of its code (the payback rule,
slice WS-K80), and below its limit at least one step a byte while full, so that the misses can
show whether the working set fits; then it is flushed whole in a world stop and methods compile
afresh as they run. At the limit the dead code's flush and the payback rule are left. A method
whose code is larger than the region's whole size grows it at once. A grown region keeps its
pages after a flush — resident on macOS, committed on Windows — and each worker's inline caches
grow with the code, about 32 bytes a kilobyte at the suite's density (2 MiB at 64 MiB,
32 MiB at 1 GiB, for each worker), and 96 bytes more for each send that saw receivers of several
classes. The limit's sizes take `K`, `M` or `G`
(powers of 1024), from `16K` to `1024G` — on Windows to `4095M`, since the unwind table's offsets
from the region's base are 32 bits —; below `64M` the region starts at the limit and does not
grow; `MANYTALK_JIT_CODE_LIMIT` stands for the option, which wins; another value of either is a
usage error, of the variable reported on standard error and ignored. **`MANYTALK_JIT_CODE_BUDGET`**,
a test knob, gives the region a fixed size that never grows (the limit ignored), from `16K` to
`1G` (A.4; another value is reported on standard error and ignored): a small budget is the flush's
test. `MANYTALK_JIT_STRESS=exit`, a test setting, makes every entry point of compiled code
— every poll and every continuation after a send among them — exit once before it runs (B.1's
exit stress), and flushes a full region at once, never growing it; a small budget under it is the
flush's test. `MANYTALK_JIT_STATS` names a file (or `1` or `stderr`) to which the command appends,
as it returns, one line of the JIT's counts — methods compiled and refused, entries, the sends
made through the interpreter, inline caches filled, flushes, since slice WS-J3b1 the methods
compiled for attempts, the entries into their code and their stores made through the runtime
(`attempt_compiled`, `attempt_entries`, `helper_stores`), since slice WS-K80 the steps counted
(`steps`), the lookups and compilations a full region deferred (`deferred`), the largest
inline caches of one worker in bytes (`ic_bytes`), the sends among them that saw several classes
(`ic_wide`), the region's size (`budget`) and its growths (`grows`), exits by cause and, since slice WS-J1c, the collections `MANYTALK_GC_STRESS` forced
(`jit-stats: <the command line>: compiled=… attempt_entries=… exit_step_return=… gc_stress=…`),
since slice WS-Y2 the reference stores compiled under `--low-latency` (`local_stores`: each with
the store's test inline on arm64, out of line on x86-64) and the quanta the interpreter's
`--low-latency` twin ran, under either executor and with the JIT off too (`low_latency_quanta`;
[the process-local young space](#the-process-local-young-space)) —, a reading beside the
measurements (ADR-036 E.5) and what `scripts/check.sh`'s JIT gates read to know a run's settings
took effect and, since slice WS-J3b3, that its attempts ran compiled (`attempt_entries`), nothing
a program observes.
**`MANYTALK_JIT_CENSUS`** (slice WS-K80, measuring only) names a file (or `1` or `stderr`) to
which a line is appended at each decision of the full region and before each flush of its payback:
`jit-census: event=… size=… used=… entries=… live_entries=… live_bytes=… dead_bytes=… steps=…
grows=… flushes=…`, the event the decision (`flush`, `grow`, `wait`) or `payback` — the code bytes
of compiled methods that still live and of those the collector let go, what the decision weighed
and what a compacting flush would keep and drop (ADR-036's notes of the slice).

### The method cache

Each worker thread remembers the methods its sends found, by the receiver's class and the selector,
in a cache of its own of sets of two entries, 64 bytes a set
([ADR-039 C.2](../maintain/adr/ADR-039-method-cache-and-hashed-method-dictionaries.md)). By default its size
follows the image: a set per 8 of its methods at the session's start, rounded up to a power of two,
from 1 024 sets (64 KiB a worker) to 16 384 (1 MiB, from 65 537 methods on). When code loaded into the
session has doubled the methods, the next collection has every worker size its cache again. The
count is of the methods the image holds: those of a class since redefined or removed stay in it and
stay counted, and only the removal of a method lowers it.

**`--method-cache-sets N`** (the administrator's decision D201 (5)) fixes N sets for the whole
session instead, a power of two from 64 to 65 536. Set it higher for a session whose sends go to
more classes and selectors than the default holds — two entries a set; past them a send looks its
method up through the class chain —, and lower on a machine of many workers short of memory, or to
make a test's sends miss. Its memory is 64 bytes a set for each worker (4 MiB at 65 536) and, where
`--level0` considers a send, 10 bytes a set more (640 KiB): at 65 536 sets and 127 workers 508 MiB,
with `--level0` 587 MiB. A collection empties the cache in the same time at every size.
`MANYTALK_METHOD_CACHE_SETS` stands for the option, which wins; another value of either is a
usage error, of the variable reported on standard error and ignored. `build`, which has no such
option, takes the variable for its boot. The System view of the web tools
shows the sets in force (`RuntimeDiagnostics methodCache`).

## 3. Each command's own options

### `build`

`manytalk build <corpus-dir> -o <image> [options]` reads the Tonel packages under the directory,
compiles every method, lowers the result into a heap, runs the in-image boot phase (`Smalltalk
bootstrap` in the privileged shared-region process, ADR-009) and the work it left to quiescence,
and writes the image with its idle actors (ADR-017 H). Primitive effect categories come from this
binary's primitive table. Two builds of the same sources are byte-identical. The image is written
to a temporary file beside it and renamed over it. `manytalk build <corpus-dir> <root>… -o
<image>` and `manytalk build --project <dir>` build an application's image over the kernel's corpus
([application projects](#application-projects)): the kernel's build is unchanged by them, the same
corpus giving the same bytes.

| Option | What it does |
|---|---|
| `-o <image>`, `--output <image>` | The image file to write (required without `--project`; with it, `<dir>/build/<name>.mtimage` by default) |
| `--project <dir>` | Builds the application project at the directory over the kernel's corpus ([ADR-035 B.3](../maintain/adr/ADR-035-claude-code-mcp.md)) |
| `--kernel <dir>` | The kernel's corpus of `--project`'s build, instead of the one `run` finds |
| `--no-sources` | Keeps no method sources in the image (`verify --fixpoint` then refuses it) |
| `--no-boot` | Skips the boot phase: a pre-boot image, for tests of the boot; `run` and `test` warn on one |
| `--salt <n>` | The image's hash salt |
| `--id-key <n>` | The object-ID bijection key |
| `--extra-global <name>` | Declares a global defined outside the corpus (repeatable) |

Compile errors are reported as `file:line:column: message`, and no image is written (exit 1); a
failing boot fails the build with its report, and so does an actor that is not idle or holds a
region an image cannot carry. Boundary-capture warnings are printed and never fatal (`lint`'s
`boundary-capture`). No runtime option applies: before the command as after it one is a usage
error ([section 2](#2-the-runtime-options)).

### `inspect`

`manytalk inspect <image>` prints the header (format, bytecode and layout versions, salt, corpus
hash, flags), its entry point, the segments, the counts of classes, methods, symbols, globals, objects and
descriptors, the value-domain state, the well-known classes the image has, how many of the
primitives its methods declare this binary implements, and how many of its methods restricted Level
0's static candidacy summary lets speculate (`speculable methods: N of M`);
[development.md](../maintain/development.md#commands) lists every line. `manytalk inspect <corpus-dir>` lists
the packages in load order with their temporaries and class-variables policies (ADR-012 §6,
ADR-014 §6), classes, methods and requirements, and the class-side variables declared with a form.
It takes exactly one path and no option but `--help`; a runtime option before it is a usage error.
It takes no `--project` either: a project's image is `<dir>/build/<name>.mtimage`, which `build
--project` writes, and its sources root is no corpus on its own, its packages requiring the
kernel's.

### `verify`

`manytalk verify <corpus-dir> <image>` recompiles the corpus and compares its content hash, the
bytecode version and the runtime layout version with the image's header: exit 1 on any mismatch
(`mismatch: runtime layout version`). An image of another image format is refused before that, by
every command that reads one, with the remedy — `unsupported image format version 4: this ManyTalk
reads format 5; rebuild it with …` —; before 1.0 no older format is read
(ADR-039 G). Kernel sources of another runtime layout are refused too
([above](#where-the-image-comes-from)). `manytalk verify <corpus-dir> <root>… <image>` and `manytalk
verify --project <dir> [<image>]` compare an application's image with the hash over both roots
([application projects](#application-projects)), the project's image by default, and the entry point with the project's `#run`
(`mismatch: the entry point: …`; of an image without sources only whether it has one).

| Option | What it does |
|---|---|
| `--project <dir>` | Verifies the application project's image over the kernel's corpus and the project's sources root (ADR-035 B.3) |
| `--kernel <dir>` | The kernel's corpus for `--project` |
| `--fixpoint` | After the checks, the bootstrap fixpoint over the whole corpus ([ADR-021 B.4, B.5](../maintain/adr/ADR-021-m7-first-outcome.md)) |
| `--package <name>` | The fixpoint over this package's classes only; needs `--fixpoint` (else a usage error) |
| runtime options | The fixpoint's session: `--parallel`, `--workers`, `--seed`, `--level0`, the heap's and the collector's; each needs `--fixpoint`, before the command or after it (else a usage error), and `--seeds` and `--timeout`, `test`'s, are usage errors with it too |

**The fixpoint** (slices WS-B6.2 and WS-B6.3): every method that has a source — of every class of
the image, package by package in load order, or with `--package P` of the classes of P — is
recompiled in the image by the in-image compiler (`MethodCompiler`, under the package's
temporaries policy) and compared slot by slot with the method `build` installed — header,
bytecodes, temporaries, literals (Floats by IEEE bit pattern, bindings and classes by identity,
blocks with their manifests), pragmas. It runs `Recompiler fixpointReport` (`fixpointReportFor:
'P'`) in a process as `run --eval` runs an expression, but without a step budget; each package's
methods are compiled by the callbacks of one `parallelCollect:` (B.5), which `--parallel` and
`--workers N` spread over the parallel executor's workers; the comparison stays serial. It prints
one line per difference, `Class>>selector: <what>: image <x>, recompiled <y>`, with both
disassemblies, then `fixpoint: N methods, M blocks, D differences` and the wall time with the
executor. Exit 1 on a difference, when no class of the image belongs to the package, when the report
could not run, or for an image built with `--no-sources` ("no sources", before anything runs).

### `run`

`manytalk run --eval <expression> [--image <image>] [runtime options]` loads the image
([section 1](#where-the-image-comes-from)), compiles the expression as a doit on `nil`, runs it in a
fresh process and prints the result's `printString` from inside that process. `manytalk run
[--image <image>] [<image>]` runs the image's entry point instead, which is `#run` of the project that it was built from,
and so does `manytalk run --project <dir>` ([what a project runs](#what-a-project-runs)). The program runs on all cores but one,
with compiled code; `--reference` runs it on one, in an order that repeats
([what a program sees of it](#executors-seeds-and-the-clock)).

| Option | What it does |
|---|---|
| `--eval <expression>`, `-e <expression>` | The expression to evaluate; its compile warnings go to standard error |
| `--image <image>`, or the image as the one positional argument | The image to load |
| `--project <dir>`, `--kernel <dir>` | Builds the application project's image afresh and runs in it ([application projects](#application-projects)); not with `--image` |
| `--build-dir <dir>` | With `--project`: builds the project's image into `<dir>/<name>.mtimage`, the directory made when it is missing, instead of `<project>/build/<name>.mtimage`; with `--image` or without `--project` a usage error ([ADR-T01 F row H12](../maintain/adr/ADR-T01-tessera-remote-objects.md)) |
| `--no-step-limit` | With `--reference` or a `--seed` alone: runs the evaluation without the limit of 200 million steps ([below](#how-long-a-program-runs)). Without them there is no limit, and the option changes nothing |
| `--connect <port>` | Grants `netConnect` the loopback port `<port>`, 1 to 65535; repeatable. Without a grant the image connects only to the ports its own open listeners are bound to, and every other port signals `NetError` before any attempt; any other value is a usage error, and no other command takes the option ([below](#connecting-out)) |
| `--connect <address>:<port>` | Grants a connection to `<port>` at the address of another machine; repeatable. The address is a literal IPv4 or IPv6 one, `192.0.2.7:7401` or `[2001:db8::7]:7401`; anything else is a usage error before the image loads ([below](#beyond-loopback)) |
| `--listen <address>:<port>` | Grants a listener on `<port>` of one address of this machine, written as for `--connect`; repeatable. Without it the image listens on loopback alone. No other command takes it ([below](#beyond-loopback)) |
| `--data-dir <dir>` | Grants the image the directory `<dir>` to read and write files in, through `SystemData`: made when it is missing, opened when the process starts and held open, and locked for the process: one process per directory (T48); at most once, and given twice or empty a usage error; a path that cannot be a directory, or one another process holds, exits 1 before the image loads ([below](#a-data-directory)) |
| `--keys-dir <dir>` | Grants the image the directory `<dir>` of private keys, which it makes, uses and destroys by name through `SystemTrust` and never reads: made when it is missing, for its user alone, and locked for the process; at most once, and given twice or empty a usage error; a directory that others may enter, another user's, one another process holds, the secrets' own, or one in or around the data directory exits 1 before the image loads ([below](#keys-and-secrets)) |
| `--secrets-dir <dir>` | Grants the image the directory `<dir>` of enrollment secrets, under the same rules |
| runtime options | The session's ([section 2](#2-the-runtime-options)), but `--seeds` and `--timeout`, `test`'s alone: usage errors here |

The result is the last thing on standard output, on a line of its own: a line that `Transcript show:` left open is
ended before it. Everything that a process wrote on
the `Transcript` before the evaluation ended is printed before it, the lines of one process in their order.
The program is over with its evaluation: other processes that still run stop there, with `--reference` as
without it, and what they would have written after it is lost. Wait for a process that must finish, with
`value`, `join` or a task scope. An unhandled exception prints its report on standard error and exits 1; so does
a deadlock (every process parked), with `deadlock: parked at #x waiting for #y` and the seed, or
`(parallel)`. Without `--eval`, an image with no entry point prints so and
exits 2, and so does a project without `#run`, before it is built. On a pre-boot image `run` warns that global services are uninitialised.

#### How long a program runs

A program runs until it answers, fails or waits for ever, or until you stop it, with Ctrl+C for instance. An
endless loop doesn't end by itself: a script that may meet one needs a time limit of its own.

With `--reference`, or a `--seed` alone, a run repeats, and so does its end: an expression ends after 200 million
steps of its own process (`session::STEP_BUDGET`) with `step budget exhausted` and exit status 1. The work of other
processes while it waits, a `parallelCollect:`'s children for instance, doesn't count (ADR-028 O.4 item 3).
`--no-step-limit` lifts this limit too.

#### A long-running process

A process whose evaluation serves until it is stopped — a node of TESSERA's TM3 — is started with
these options ([ADR-T01 F row H12](../maintain/adr/ADR-T01-tessera-remote-objects.md), TESSERA's decision
T28):

```
manytalk run --project <dir> --kernel <corpus> --build-dir <node-dir> --no-step-limit \
    [--listen <address>:<port>]... [--connect <peer>]... \
    [--data-dir <node-data>] [--keys-dir <node-keys>] \
    [--secrets-dir <node-secrets>] --eval '<serve>'
```

- **`--no-step-limit`** matters with `--reference` alone ([how long a program runs](#how-long-a-program-runs));
  with it the same command serves under either executor. Nothing else about `run` changes: the Transcript echoed to
  standard output as it is written, a result printed after it, the exit statuses. A process without a
  limit keeps no copy of its Transcript in memory, which would otherwise grow with every line.
- **`--build-dir <dir>`** gives each process an image of its own, so that processes started
  together on one project neither write nor load one another's image, and nothing lands in
  `<project>/build/`; `run` takes no lock — `<project>/build/mcp.lock` is `mcp`'s and `serve
  --project`'s — and writes no file but the image, through a temporary file beside it.
- **Stopping.** `run` installs no signal handler and reads no standard input: `SIGTERM` or
  `SIGINT` ends it with the signal's default action (a shell reports 143 or 130), `SIGKILL` as
  ever, and the end of standard input changes nothing. Nothing is left to clean up — no lock, no
  token file, the Transcript's lines already written —; the image stays in the build directory
  for the next start's build to replace, and a process stopped during its build leaves its
  temporary file, which a later build into the same directory removes once it is ten minutes old.
  A background job a script starts (`manytalk run … &`) inherits `SIGINT` ignored, as every such
  job does: stop it with `SIGTERM`.

#### Connecting out

`netConnect` (`NetSocket class >> connectToPort:timeoutMillis:`) connects
to `127.0.0.1` alone, and there only to a port it is granted (TESSERA's decision T32): a port
one of the image's own open listeners is bound to — whichever of its processes bound it, from the
`netListen` until its close —, and the ports `--connect <port>` names, given once per port: a
node's peers, a caller's server. A listener closed since no longer counts: another program may
bind its port the next moment. Any other port signals `NetError` before any attempt, its text
naming the rule; never `nil`, which means "refused or not made in time, try again" and which a
granted port nothing listens on answers. `test`, `serve`,
`mcp` and every other command grant no port, so their images reach their own listeners alone. The
caller of TESSERA's example, with the ports of the identity authority and of a node, and the
directories that hold its trust and its key:

```
manytalk run --project <dir> --kernel <corpus> --build-dir <caller-dir>/build \
    --data-dir <caller-dir>/data --keys-dir <caller-dir>/keys --connect 7400 --connect 7411 \
    --eval "TesseraNodeExample exchangeWithNode: 'node-1' port: 7411 authorityPort: 7400"
```

#### Beyond loopback

`run`, and no other command, can (TESSERA's decision T70;
[ADR-008](../maintain/adr/ADR-008-web-protocol-and-security.md)'s last amendment) be granted addresses besides loopback:

- **`--listen <address>:<port>`** lets the image listen on that port of that address of this machine
  (`NetListener class >> onAddress:port:`). Its listeners on loopback need no grant, and one on a
  network address does not take connections on loopback.
- **`--connect <address>:<port>`** lets it connect to that port of that address (`NetSocket class >>
  connectToAddress:port:timeoutMillis:`, and `beginConnectToAddress:port:timeoutMillis:`, which does
  not wait for the connection).

An address is a literal one. IPv6 stands in brackets: `[2001:db8::7]:7401`. The command refuses, with
one sentence and exit status 2 before the image loads: a name, since none is resolved; an address for
several machines or for all of this one's (`0.0.0.0`, `::`, multicast, broadcast); a zone index; an
IPv4 address mapped into IPv6; a missing address or port, and port 0. Two spellings of one address are
one grant.

**No plain byte leaves loopback.** On a connection that goes beyond it, every read and write fails and
closes the connection until `NetSocket >> secureAs:` has given it TLS 1.3, whatever the image's code
does. TLS does not say who the other end is ([SECURITY.md](../../SECURITY.md)); TESSERA proves that over
the connection. The nodes of a TESSERA group on three machines are in
`tessera/docs/deploying.md`.

The system's firewall may ask when a process first listens on a network address. ManyTalk changes no
setting of it.

#### A data directory

`--data-dir <dir>`
([ADR-T01 F row H5](../maintain/adr/ADR-T01-tessera-remote-objects.md)) grants the image one directory to keep
files in, through `SystemData`'s class side: a node keeps its log, its term-and-vote record and its
checkpoints there. The directory is made, with its
parents, when it is missing, opened when the process starts and held open: the process keeps to
that directory, wherever its path leads later. Every path
the image names is relative to it: one to four names joined by `/`, each of 1 to 128 ASCII
letters, digits, `.`, `_` and `-`, neither `.` nor `..`; anything else signals `SystemDataError`
before anything is touched. A symbolic link anywhere on a path is refused, never followed,
also one put there while the operation runs. The
operations are `append:bytes:sync:` (with `sync_data` when asked), `read:from:count:` (at most
16 MiB a call), `sizeOf:`, `list:`, `delete:`, `replace:bytes:` (atomic: a temporary file beside
it, synced, renamed over it, the directory synced) and `truncate:to:`
([Web-Server's PRIMITIVES.md](../../corpus/Web-Server/PRIMITIVES.md)). Without the option the image
has no data directory and every operation signals `SystemDataError` naming it; `test` grants a
scratch one of its own ([below](#test)), and no other command grants any.

The directory is **one process's** (TESSERA's decision T48): two processes over one
node's log and vote could vote twice in a term. `run` takes the directory's exclusive lock before
the image is built or loaded, and a second `run` over it, by whatever path, exits 1 with
`--data-dir <dir>: in use by another process`. The lock is the operating system's file lock on
`.manytalk+lock` in the directory — `flock` on Linux and macOS, `LockFileEx` on Windows —, a
name the image's paths cannot hold, so the image never sees the file. It is held for the
process's life and released however the process ends, so a node killed and restarted over its
directory needs no cleanup; the empty file stays. Keep data directories on local disks, where
these locks hold between processes.

#### Keys and secrets

`--keys-dir <dir>` and `--secrets-dir <dir>`
([ADR-T01 F row H8](../maintain/adr/ADR-T01-tessera-remote-objects.md), TESSERA's decision T69) grant the
image a directory of private keys and one of enrollment secrets, for TESSERA's trust suite. The
image names a key and never sees one: `SystemTrust`'s class side makes a pair and answers its public
key (`generateKey:scheme:`, `publicKeyOf:`), signs with it (`sign:context:with:`), makes and derives
secrets (`generateSecret:`, `deriveSecret:from:info:`), makes and checks codes by them (`macOf:with:`,
`isMac:of:with:`), lists the names (`keyNames`, `secretNames`) and destroys what a name holds
(`destroyKey:`, `destroySecret:`). A name is a data path's one name; a new key takes a free one, and
nothing is overwritten. Without its option every such operation signals `SystemTrustError` naming it.
Checking a signature (`verify:of:context:key:scheme:`) uses no key of the process, needs no option
and works under every command, inside a transaction too
([Web-Server's PRIMITIVES.md](../../corpus/Web-Server/PRIMITIVES.md)).

They are two directories so that a deployment may keep them where one disclosure does not reach
both. Each is made when it is missing, with its parents, readable by its user alone, and each key is
one file in it. An existing directory is taken only when it is the user's own and closed to everyone
else (mode `0700`; on Windows its rights are not looked at, and one that `run` makes is given to its
user, `SYSTEM` and the Administrators). `run` refuses, with exit 1 before the image is built or
loaded, a directory that others may enter, one that another process holds — the lock is the data
directory's, `.manytalk+lock` —, one directory for both, and one that lies in the data directory or
holds it, where the image could read the files. **The files are not encrypted**: who reads one has
the key ([SECURITY.md](../../SECURITY.md)). `test` grants scratch ones of its own ([below](#test)), and
no other command grants either.

```
manytalk run --image kernel.mtimage --keys-dir node-1/keys --secrets-dir node-1/secrets \
    --eval "(SystemTrust generateKey: 'machine' scheme: #composite) size"
```

### `test`

`manytalk test [--image <image>] [options] [runtime options]` loads the image as `run` does,
selects the tests and runs each as `(Class selector: #sel) runCase` in a fresh logical process,
under the reference executor (ADR-011 A.1) or, with `--parallel` or `--workers N`, the parallel
one (A.2: `run.mode` `parallel`, a seed is a repetition, 10 s per test unless `--timeout`), once
per seed. The step budget (200 million steps, counted over the test's process and every process
begun after it), the parallel executor's 10 s and the grace below grow in proportion to the image —
its methods over 20 000 or its classes over 1 300, whichever is larger, at least 1; an explicit
`--timeout` is not scaled —, so today's image keeps them unscaled (slice WS-K77; the
size-sensitivity audit's F10). **The selection is the MCP tool `run_tests`'** (ADR-035 E.3; slice
WS-K64): every subclass of `TestCase` that answers `false` to `isAbstract`, and of each the
selectors its `testSelectors` answers, each once, so that a class-side override is honoured. A class
whose class side overrides `isAbstract`, `testSelectors`, `selectors` or `withAllSuperclasses`
(itself or a superclass below `TestCase`) is sent `isAbstract` and `testSelectors`, in a process of
its own before the first test, when a test of a selector its instances understand, or one of its
error entries below by name, would pass the project's filter and `--filter`; for every other class
the defaults' answers are read from the class table — `isAbstract` is true of `TestCase` alone, and
`testSelectors` answers the unary `test*` selectors of the class and its superclasses, `TestCase`
left out. A class whose `isAbstract` or `testSelectors` fails, or answers no Boolean or a selector
that is no Symbol, is one entry, `Package.Class>>isAbstract` or `Package.Class>>testSelectors`, an
`error` with the report, which runs no seed and which the filters keep. A recorded limit: a test
whose selector its class's instances do not understand (one an instance-side `doesNotUnderstand:`
answers) runs under a `--filter` its class's name passes, but a `--filter` only its selector passes
drops it, silently when another test matches.

| Option | What it does |
|---|---|
| `--image <image>` | The image to load |
| `--project <dir>`, `--kernel <dir>` | Builds the application project's image afresh and runs the tests of the application's packages alone, with the tests it adds to kernel test classes under its extension categories — the kernel's are the release's ([application projects](#application-projects)); not with `--image` |
| `--filter <text>` | Runs only the tests whose `Package.Class>>selector` contains the text; repeatable, a test runs when it matches any |
| `--coverage` | Writes the version-1 results file of [conformance.md](../maintain/conformance.md) to the file `-o` names (without `-o`: exit 2) |
| `-o <file>`, `--output <file>` | The results file; needs `--coverage` (without it a usage error, exit 2) |
| `--seed <n>`, `--seeds <a>..<b>` | One seed (default 1), or every seed of the range, the worst outcome counted (a parallel soak: `--parallel --seeds 1..1000`) |
| `--timeout <seconds>` | The wall-clock limit of one test, never scaled for the image. The test fails, and the next one runs. If an operation of the test doesn't come back, such as the product of two numbers of 60 million digits, the whole run ends nine limits later, 20 seconds at least and 10 minutes at most (four limits if that is more), with the status 1, a line on standard error that names the test, and no results file. Time in which the program was stopped doesn't count |
| `--test-budget <k>` | In a soak, stops a test's remaining seeds and fails it once its seeds have used k times the per-test limit: 20 by default, 0 for none; no limit, no budget (ADR-022 J row 8, slice WS-D8.1) |
| `--jobs <n>` | Runs the tests in n sessions side by side, each a process of its own, the tests that declare `<runsAlone>` first and alone (slice WS-K86; [below](#sessions-side-by-side---jobs)): 1 to 1024, 1 by default, one session as without the option; at most twice the machine's hardware threads, a line on standard error saying so |
| `--timings <file>` | With `--jobs` above 1: the earlier results file (`--coverage -o`'s) whose `duration_ms` plans the sessions; by default the file `-o` names when it exists; without `--jobs` above 1 a usage error (exit 2), since it would change nothing |

It prints one line per test, `Package.Class>>selector ... ok | FAIL: message | ERROR: message`
(under `--seeds` ending with the seeds run and the test's wall time, `ok [1000 seeds, 12.345 s]`),
then a summary; exit 1 when a test failed or errored, or when no test matches (a project without any
test yet, run without `--filter`, is `0 tests` and exit 0). Every run
grants the image a scratch data directory of its own, as `run --data-dir` grants one
([above](#a-data-directory)): `manytalk-data-<pid>-<n>` in the system's
temporary directory (`TMPDIR` on Unix, `TEMP` on Windows), made owner-only when the run starts and
removed with its files when it ends, also when a reader of its output that went away ends it early
(exit 141); a run stopped by a signal, Ctrl-C for instance, leaves it behind, and nothing removes it later. It is
empty but for what a test was writing, and may go as soon as the process `<pid>` has ended. No other command makes one:
`run` has the directory that `--data-dir` names, or none. The run's tests and seeds share it, as they
share the session, so a test names files of its own and removes them (`SystemDataTest`); a session
the run opens afresh after a test (the fresh sessions below) is granted the same directory, and
under `--jobs` each session side by side has one of its own, removed when that session's process
ends, also when its parent's end ends it. Beside it stand scratch directories of private keys and
of secrets, granted as `run --keys-dir` and `--secrets-dir` grant theirs
([above](#keys-and-secrets)), shared and removed likewise. Every
failure message names its seed; a deadlock is an `error`; an unhandled `TestSkipped` (`TestCase >> skip:`)
is `skipped` with its reason; a test stopped by its budget is an `error` naming the budget. An
assertion that fails in a child of the test, in a fork, a callback of a parallel collection, a future
or a transaction, is a `FAIL` as in the test itself, and the message names the child: `FAIL: [seed 1]
in child 2: Expected 3 but was 4`. The test is `skipped` when its children only skip, and an `ERROR`
when anything else failed as well, a cleanup for instance; cancelled children do not count (the
administrator's decision D245). After
each test the `Transcript` service is drained, and what the test began is cancelled: its process
when it did not settle, and every live child it began and every child those began, however many of
the creators in between settled (each record carries the process whose work it is part of, its
origin), a passing test's too — never an actor's turn nor what a turn began (D40) —, each run for
the grace (the test's limit once more) to unwind. What still lives then — a process that ignores its
cancellation, or a failing test's actor turn, active or queued — ends with the session: the next
tests run in a session opened afresh from the image, the test's remaining seeds are not run, its
message names what lived, and the summary lists the fresh sessions (`fresh sessions: …`; slice
WS-K77, the size-sensitivity audit's F19). A test that ends at its time limit, a deadlock or the
step budget's cap of every step (four budgets: its own budget never counts an earlier process's
steps) while a process an earlier test left lives (a passing test's active turn, or since slice
WS-K79 its queued one, live until it has run), or whose failure names such a process, is a knock-on:
it runs once more in a fresh session, its line naming the first run (`ok [a knock-on beside an
active turn of 'A' (process 42) left by P.C>>testX, rerun in a fresh session; first run ERROR: …]`)
and the summary listing it (`knock-ons: …`); an assertion's failure, or an
error naming no such process, is the test's own and never run again. Under a scale above 1 the
summary line states it (`limits ×23.6 for 30667 classes and 310000 methods` at the audit's
application size) and lists the tests that passed only within the scaled limits with their time and
steps (`slow at size: …`), a report, not a failure. The runner closes no actor: a collection
reclaims a finished test's idle actors that nothing reaches, as outside the runner, the runner
collecting between two tests once the tests since its last collection have left sixteen of them
(ADR-023 D.4; the administrator's decision D47, question 6; slice WS-W2.3). The actor turns that
outlived a test's seed — accepted after its process began, active or, since slice WS-K79, queued,
the turn of the runner's own `Transcript flush` left out — are reported after the summary
(`leftover turns: …`), never a failure (ADR-022 J row 8); an
actor's turns are counted one by one and named as one entry, `an active turn and 3 queued turns of
'A' (processes 42 to 47)`.
The results file holds `run.mode`, `run.seed` or `run.seeds`, and per test `seed` or `seeds_run` and
`failed_seeds`, `orders`, `checkpoints` — a failing entry's trace and, since slice WS-D8.2, a
passing single-seed scripted test's, which `tools/level0_diff.py --traces` compares —,
`duration_ms` and `leftover_turns`, and since slice WS-K77 `leftovers` (what outlived its
cancellation), a knock-on's first run (`knock_on_of`, `knock_on_process`, `knock_on_status`,
`knock_on_message`), `slow_at_size` and `steps`, and `run.limits_scale` above 1;
`tools/conformance_results.py` ingests it. It records the
executor and the seeds, not the Level 0 flag, so name the file after the run.

#### Sessions side by side (`--jobs`)

`--jobs <n>` (slice WS-K86; the profiling round's item B1, D187) runs the tests in n sessions side
by side, each a process of its own: on the release machine the image suite's 56.1 s took 16.5 s at
four and 9.4 s at eight, and under `--parallel` 37.5 s took 10.7 s and 5.9 s (slice WS-K86's hold,
`crates/mt-conformance/benches/RESULTS.md`). One job, the default, runs every test in the one
session as before the option, and `scripts/check.sh` and the gates run so: their comparisons —
collections over a whole run, pass traces between two runs — want one session.

- **The process started** opens its session and selects the tests as one job does, the class asks of
  slice WS-K64 and the error entries of a failed selection included. It runs first, one at a time in
  that session with nothing beside them, the tests whose method declares `<runsAlone>` — a test that
  times itself by the wall clock, or runs under a limit in real time a loaded machine could reach
  (`TestCase`'s class comment) —, then starts one process of its own binary per session, with the
  same arguments and `MANYTALK_TEST_SHARD` set, and hands each its share through its standard input:
  each test by its class's place in the class table, the class's name and the selector. It also
  reports first the error entries of a failed selection, which run no seed; the summary's `N alone`
  leaves them out. Each opens a session of its own from the same image and runs its share in name
  order as one job runs its tests: seeds, limits, budgets, knock-ons and fresh sessions alike, every
  runtime option and variable its parent's. A session finds the image by its path: one that finds
  another class at a test's place than the run selected — the file replaced meanwhile — runs none of
  its tests, says so on standard error, and exits 1, which ends the run as below.
- **The sessions' count.** At most twice the machine's hardware threads (`available_parallelism`)
  run side by side; above that `--jobs` runs that many and says so on standard error. Every session
  holds two of the process's file descriptors for the run, its pipes: under a descriptor limit lower
  than that and the process's own (`ulimit -n`; macOS's default soft limit is 256), sessions fail to
  start (`Too many open files`) and are reported as sessions that ended early.
- **The plan.** A share holds whole test classes, except that a class whose estimate is above the
  run's total over n is split into its tests (`McpEndpointTest` alone is a third of today's suite);
  the classes and split tests go longest first to the share with the least planned. The estimates
  are the `duration_ms` of the results file `--timings` names, else of the file `-o` names when an
  earlier run left it there; a test the file does not name — a new test, or a file of another
  selection — counts the median of all the tests the file names, those the run does not select among
  them, which plan nothing else. Without such a file the tests are dealt out in name order, one to
  each session in turn. Never more sessions than tests or classes to share; a line on standard error
  states the plan.
- **The output** has a run of one job's form: each test's line as its session reports it — so in the
  order the tests end, not in name order —, the transcript (the first session's, then the others' in
  the order of their shares), the summary, its `(… , --jobs 8: 3 alone, then 8 sessions side by
  side)` added, and the reports (`leftover turns`, `fresh sessions`, `knock-ons`, `slow at size`).
  The results file has the schema and the entries' order of a run of one job, and the exit status is
  the merged run's.
- **A session that ends before it reported its share** — a panic (101), a test build's verifier
  aborting (`SIGABRT`), a signal — is named after the reports with the tests it did not report
  (`--jobs: session 3 ended with signal 6 before it reported 12 of its 300 tests: …`), or, if it
  reported them all and then failed, as one that ended after it reported them; the others run to
  their end, and the command exits with that session's status (a signal's as a shell reports it, 128
  and its number), writing no results file, as a run in one session that ends so writes none. On
  Windows, which has no signals, an abort ends a session with an exception code (`exit status
  -1073740791`), and the command exits 1. Ctrl-C ends the process started and every session alike,
  the terminal's signal or the console's event reaching them all. A session whose parent ends — its
  standard input's end — ends at once.
- **What depends on the session's history.** Outcomes do not, unless a test depends on what ran
  before it: WS-K86's census ran every test class, and then every test, alone in a session of its
  own, and each kept the whole run's outcome and message. What a test records beside its outcome
  may: the leftover-turn report counts turns of image services an earlier test left; a scripted
  test's pass trace (`checkpoints`) can hold identity hashes and serials an earlier test moved, and
  an earlier test's leftover turn; and a knock-on — a test that failed at a limit beside what an
  earlier test of its session left, run once more in a fresh session — happens only when that
  earlier test shares its session, so the entry's `knock_on_*` fields, the `knock-ons` report and
  the fresh session the knock-on caused come and go with the plan, the rerun's outcome staying the
  test's. Compare such data only between runs of one job, or of one plan.
- **Measuring builds** report per process: each session writes its own report lines and appends to
  the same files (`MANYTALK_JIT_STATS`, `MANYTALK_GC_LOG`, …), so a count over the run is their sum.
  Each session sizes its collector's copy threads by its own count-up (D107) on a machine the other
  sessions keep busy; `--gc-threads` or `MANYTALK_GC_THREADS` skips it. Under `--parallel` every
  session has the workers `--workers` gives it. `MANYTALK_LEDGER_WATCH` prints its lines after a
  seed from every session, and its line at the end of the run once for each session: `ledger watch:
  session K: …` as each ends its share, then the process started's own.

### `serve`

`manytalk serve [--image <image>] [options] [runtime options]` loads the image as `run` does,
starts the image's web server (`WebTools`, [ADR-008](../maintain/adr/ADR-008-web-protocol-and-security.md)) on
127.0.0.1 with a fresh session token, prints one line
`serving http://127.0.0.1:<port>/?token=<token>` — the token is shown nowhere else, but in the
file `--token-file` names — and serves the browser tools until it is stopped. The server never
binds another address, and since slice WS-MC3 it answers only a request whose `Host` header names
it, `127.0.0.1:<port>` or `localhost:<port>` (else 403;
[ADR-035 D.3](../maintain/adr/ADR-035-claude-code-mcp.md)), and refuses a WebSocket upgrade from another
`Origin`. Transcript output is shown in the browser,
not on the terminal. The image runs on all cores but one, with compiled code: evaluations in several
tabs, and the processes of a program, run at the same time. `--reference` runs them on one, in turn
([what a program sees of it](#executors-seeds-and-the-clock)).

| Option | What it does |
|---|---|
| `--image <image>` | The image to load |
| `--port <n>` | The port to bind, 0 to 65535: default 8765; 0 picks a free port; a port that cannot be bound exits 1 |
| `--assets-dir <dir>` | Serves the page, scripts and styles from the files of the directory (the repository's `web/` while developing them) instead of the copies embedded in the image; the image may then read that directory |
| `--sources-dir <dir>` | Lets the browser's edits rewrite the Tonel files of the directory, a working copy of `corpus/` ([ADR-021 D.6](../maintain/adr/ADR-021-m7-first-outcome.md); [writing the sources](../understand/architecture/web-server-and-sessions.md#writing-the-sources)) |
| `--project <dir>`, `--kernel <dir>` | Builds the application project's image afresh and serves it, the browser's write-back granted the project's sources root and confined to the application's packages ([below](#serving-a-project)); it first takes the project's lock, as `manytalk mcp --project` does, and serves the project read-only while another process holds it (slice WS-MV5; [below](#the-mcp-endpoint-at-mcp)); not with `--image` or `--sources-dir` |
| `--open` | After the serving line, launches the default browser on the URL: `/usr/bin/open` on macOS, `%SystemRoot%\System32\cmd.exe /d /c start` on Windows (ADR-021 G.4, slice WS-E8.1; ADR-024 B.3). Off by default: the URL carries the session token ([SECURITY.md](../../SECURITY.md)), so opening it is opt-in. Under `--project --mcp` the supervisor opens it once, when its first child serves; a restarted child serves the same URL and opens nothing (slice WS-CC3). Since slice WS-CC3 a URL of any other shape than `http://127.0.0.1:<port>/?token=<32 hex digits>` is refused before the launcher runs, on every platform, a note on standard error. In a debug build `MANYTALK_OPEN_STUB` stands in for the browser in the tests ([section 4](#4-environment-variables)) |
| `--token-file <file>` | Also writes the URL with the page's token to the file, for a script (ADR-035 D.3; slice WS-MC3): created afresh, readable by its user alone (mode 0600 on POSIX; a directory it makes 0700), written before the serving line and removed at a clean stop and at `SIGHUP`, `SIGINT` and `SIGTERM` — only while it is still the file this server wrote, so that a second server given the same path keeps its own —, and after a kill or a crash by the next start ([below](#token-files-a-kill-leaves)). It replaces only an empty file or one manytalk wrote; a link, a directory or another file at the path is refused, exit 1, and so is the path of `--mcp-token-file`: each token has a file of its own |
| `--mcp` | Also serves the image's MCP endpoint at `/mcp` ([below](#the-mcp-endpoint-at-mcp)) |
| `--mcp-token-file <file>` | With `--mcp`: the file the MCP token is written to, alone — by default `~/.manytalk/tokens/<port>.mcp.token`, in the user's home and outside every project —, under `--token-file`'s rules; standard error names the file, never the token. Without `--mcp` a usage error |
| `--mcp-tools all\|read` | With `--mcp`: every tool (the default), or the read-only profile ([ADR-035 D.5](../maintain/adr/ADR-035-claude-code-mcp.md)) — browsing, the transcript, `image_info`, the diagnostics, `checkpoint` (which writes the journal, not code) and, since slice WS-MV3, `notices` (the hook's count) alone —, a boundary here: no request on `/mcp` evaluates, changes code or cancels, and the MCP token opens nothing else. Without `--mcp` a usage error |
| `--watch on\|off` | With `--mcp`: as `manytalk mcp --watch` ([below](#mcp)). Without `--mcp` a usage error |
| `--approval call\|task` | With `--mcp`: as `manytalk mcp --approval` ([below](#mcp)). Without `--mcp` a usage error |
| `--approve-in any\|browser` | With `--mcp`: as `manytalk mcp --approve-in` ([below](#mcp)); the page is this server's own. Without `--mcp` a usage error |
| `--writer <name>` | With `--mcp`: as `manytalk mcp --writer` ([below](#mcp)): every workspace a Claude Code session opens on this server with its `client` is the one writer `Claude Code <name>` (D146). Without `--mcp` a usage error |
| runtime options | The session's ([section 2](#2-the-runtime-options)), but `--seeds` and `--timeout`, `test`'s alone: usage errors here |

Both directories must exist and be directories (else exit 1). Under `--sources-dir` the image may
write, and read back, exactly the class, extension and `package.st` files of the directory's
package directories (`<Package>/<Class>.class.st`, `<Class>.extension.st`, `package.st`): after
every change — a method saved or removed, and since slice WS-E8.2 a class or package defined,
changed or versioned — the files it touches are rewritten (`fileWrite`), so that `manytalk build`
and `verify` from the directory see the change; a removal deletes no file but names the one to
delete by hand. The listener is an actor (ADR-017 J) whose turns park on their socket operations;
sleeps last their duration (the monotonic clock, ADR-011 notes "WS-K3"). **Stopping:** a line `stop`
or the end of standard input when it is a terminal (a console on Windows), a pipe or a socket, or
the page's Stop server button (`server.stop`), stops it cleanly, exit 0. Standard input at
`/dev/null` (`NUL` on Windows) or a file — a script's background job — stops nothing, so `nohup
manytalk serve … &` keeps serving; start a background job of an interactive shell with
`< /dev/null`. Ctrl-C ends the process at once. **Signals** (the administrator's decision D134;
slices WS-MC3b and WS-K38): with a token file — `--token-file`, or the MCP token's under `--mcp` —
`SIGINT` (Ctrl-C), `SIGTERM` and `SIGHUP` (the terminal closed) remove the files this server wrote
and still holds, and the process then ends as the signal ended it before, its status the signal's
(a shell reports 130, 143 and 129) — the signal sent again by `/bin/kill`; where that cannot run (a
minimal container without it), the process exits at once with 130, 143 or 129 as an exit code,
which a parent's `waitpid` tells from a signal —; a signal the process started ignoring — `SIGINT`
in a script's background job, `SIGHUP` under `nohup` — stays ignored, so such a job keeps serving
through it, as before. On Windows (the administrator's decision D139; slice WS-MC4) a console's
Ctrl-C and Ctrl-Break and its window closed remove the files too, through `SetConsoleCtrlHandler`,
and the process then ends with status `0xC000013A`, as the console's default handler ended it
before; a server started with Ctrl-C ignored (its parent ignored it) keeps serving through one,
and Ctrl-Break, which nothing ignores, still stops it. `SIGKILL` and a crash leave the files,
until the next start removes them ([below](#token-files-a-kill-leaves)).
A standard output or standard error whose reader went away ends the server quietly with status
141 (slice WS-K7) at whichever write meets it — the serving line, the MCP token's note, the
`stopped` line —, since slice WS-K38 only after it has removed its token files and released the
project's lock.

#### Token files a kill leaves

A server ended by `SIGKILL`, a crash or a console host that ends without its close event removes
nothing ([ADR-035 D.3](../maintain/adr/ADR-035-claude-code-mcp.md); slice WS-K53). So each token file `serve`
and `manytalk mcp --web-port` write has a **holder record** in the default token directory,
`~/.manytalk/tokens/`: a file the writing process holds the operating system's lock on
(`<pid>-<nonce>.held`, made as `<pid>-<nonce>.taking` and renamed once locked) and a record beside
it (`<pid>-<nonce>.holder`) naming the token file's kind, its identity and its path — no token —,
both readable by their user alone, removed with the token file. The system releases the lock with
its process, however that process ended, so every `serve` start, every `manytalk mcp --web-port`
start and `manytalk mcp header` remove the token files of every holder whose lock is free — each
only while it is still the file that holder wrote —, the starts naming them on standard error,
`manytalk serve: removed <file>, a token file of process <pid> that ended without its stop (killed
or crashed)`, the helper quietly; a live server's files stay, and a reused pid is never taken for
the holder, since the lock, not the pid, tells. A directory others may write into (on POSIX, a
mode with group or other write), and a record that is not the directory owner's alone, are not
trusted: nothing is recorded or removed there. A file in the directory that no
record names — written by manytalk 0.7.0 or earlier — is left as it is and named, `manytalk serve:
left <file>: which process wrote it cannot be told …`: remove it once no server of its port runs.
Without a home directory nothing is recorded, and the files stay as before.

**Connections that send no request** ([ADR-035 C.5, D.3](../maintain/adr/ADR-035-claude-code-mcp.md); slice
WS-RJ3) never reach the image. The port answers a connection only once it has sent its request's
whole head (16 KiB at most; a longer one is passed on, for the image to refuse), or a line of it
that presents the page's token (`?token=` on the request line) or the MCP token (`Authorization:
Bearer`). The others wait without a task of the image's: at most a quarter of what the descriptor
limit leaves once 64 descriptors are set aside — between 8 (an eighth of a limit below 64) and 64;
48 at macOS's default of 256, read when the server starts (`ulimit -n`; on Windows, which counts no
socket against such a limit, 64) —, each for ten seconds, the image's own wait for a head; when more
come, the oldest is closed unanswered, once it has waited 20 ms. A tab's WebSocket, an MCP
exchange and its event stream have sent their heads and are never closed by this. When no
descriptor is free all the same, the accept closes a waiting connection for the next one or waits
(up to 250 ms, doubling while descriptors stay short) and the server goes on serving: before the
slice a hundred silent connections a second took a server's descriptors, or its accept, within
seconds. Under `--project --mcp` the supervisor does the same on the port it holds, before it
connects to its child, and says on standard error, at most every ten seconds, `manytalk serve: no
file descriptor was free for a connection on the held port (the limit is <n>); the oldest
connection that sent no request is closed and the accept waits`. `manytalk mcp --web-port`'s
listener is held the same way.

#### Serving a project

Under `--project` ([ADR-035 B.4, B.5](../maintain/adr/ADR-035-claude-code-mcp.md); slice WS-AP1) the grant is
the project's sources root, confined by the host as `--sources-dir`'s directory is, and the image
is told the application's packages (`WebTools spawnListenerOn:assetsDir:sourcesDir:
applicationPackages:`). The sources writer then writes the files of an application package alone —
one under the sources root, or one the browser defines, which has no other root — and never a file
of the kernel's; and every change that would alter what the kernel's corpus defines is refused
before effect, as `refused` with the reason `kernel` and the fix in its text: saving a kernel
method that exists, under any category; filing a method into a kernel package (a new method on a
kernel class needs an extension category of an application package, `*Shapes`, and lands in that
package's `<Class>.extension.st`); an extension of a kernel class whose selector a kernel
superclass already defines, an override in effect (only a selector the class does not understand
from the kernel may be added); removing a kernel method or a protocol holding one; defining a
class into a kernel package, moving one into it, changing a kernel class's header or making a new
version of it, removing a kernel class or a kernel package; a class named like a global the image
binds (`Transcript`). Without `--project` nothing changes. Since slice WS-MV5 every `serve
--project` takes the project's lock as a marker ([below](#the-mcp-endpoint-at-mcp)): one process
writes a project's sources, and a second serves it read-only.

**Files changed on disk** ([ADR-035 K.7, K.8](../maintain/adr/ADR-035-claude-code-mcp.md); slice WS-MV5), under
`--project` and `--sources-dir` alike. The host keeps each Tonel file as the image last read, wrote
or took it in, and refuses a write over a file that changed since — a hand edit, a checkout,
another process —, never overwriting it; the browser's save of such a class is refused `conflict`
before any effect. While a tab is connected the image polls the files every two seconds (a directory
listing and an `lstat` per file; std alone, no file watcher), and the page names what changed on
disk with **Load from disk…**, which shows each change's difference and takes the files' versions
into the image (`code.diskChanges`, `code.loadFromDisk`; [the protocol](../understand/architecture/web-protocol.md#files-on-disk)).

#### The MCP endpoint at `/mcp`

Under `--mcp` ([ADR-035 C.5, D.3](../maintain/adr/ADR-035-claude-code-mcp.md); slice WS-MC3) the server also
serves the image's MCP endpoint (`corpus/Mcp-Server`) at `http://127.0.0.1:<port>/mcp` over
Streamable HTTP, beside the page and `/ws` on the same image: Claude Code, or any MCP client,
attaches to the running image, which a browser tab may share — under `--project` the endpoint's
code tools write the project's sources root, as the browser does. Standard error names the MCP
token's file once, `manytalk serve: the MCP endpoint serves http://127.0.0.1:<port>/mcp; its token
is in <file>`. A project's `.mcp.json` entry for Claude Code, with `manytalk mcp header` as its
`headersHelper`: [attaching to a running image](claude-code/shared-image.md#a-server-of-your-own). The image
runs on all cores but one, as under any `serve`, while `manytalk mcp` runs it on one: what an agent
starts side by side here may end in another order each time, which `--reference` prevents.

- **The MCP token**, a token of its own, made afresh at every start as the page's is, is presented
  only as `Authorization: Bearer <token>` on `/mcp`: a missing or wrong one — the page's among them
  — is 401 with `WWW-Authenticate: Bearer`, and the MCP token on the page or `/ws` is 403. It goes
  to its file alone, never to standard output, standard error or a log; a client reads it from
  there through `manytalk mcp header`, which Claude Code's `headersHelper` runs on every
  connection, so that a restarted server, whose tokens are new, is reached without an edit.
- **Each `POST`** carries one JSON-RPC request or notification. The modern revision 2026-07-28 is
  served statelessly: `MCP-Protocol-Version`, `Mcp-Method` and, for `tools/call`,
  `resources/read` and `prompts/get` (the endpoint offers no prompts, E.8), `Mcp-Name` (its
  `=?base64?…?=` form decoded) must match the body, else 400 with `HeaderMismatch` (-32020); an
  unknown method is 404, an unsupported revision 400. The
  legacy revisions 2025-11-25 and 2025-06-18 are served in a session: `initialize`'s response names
  its `Mcp-Session-Id`, which every later request names (else 400; a session the endpoint does not
  hold, 404), and `DELETE` with it ends the session. A notification is answered 202, `GET` 405.
- **The reply** is a JSON object, or — when the request carried a `progressToken` and a
  notification of it comes before the response — an event stream (`text/event-stream`,
  `X-Accel-Buffering: no`) of its `notifications/progress` and then the response.
- **Limits** ([ADR-035 E.4, E.6](../maintain/adr/ADR-035-claude-code-mcp.md)): a body of at most 1 MiB (a larger
  one is 413 with JSON-RPC's parse error, unread, a malformed `Content-Length` 400, each message
  the error's own text; the `Host`, `Origin` and token checks come before any body is read; every
  other route takes no body, and a `GET` that declares one is 400, any other method 405, before a
  byte of it is read — a body is read in time proportional to its length, about half a second for
  1 MiB in a release build, since slice WS-MC3b); an evaluation's `timeoutSeconds` and a test
  run's cap at most 240 s, below Claude Code's idle window on HTTP. **Cancelling**: under the
  modern revision a client's closing of the response stream cancels its request; under the legacy
  one a disconnect does not, `notifications/cancelled` does, and the cancelled request's `POST` is
  answered 202 with no body. A request still waiting when the server stops is answered 503, one
  the endpoint failed on 500, both with JSON-RPC's internal error (-32603).
- **Stopping** the server — a `stop` line, the end of a watched standard input, the page's Stop
  server button — closes every workspace with it and removes both token files (each only while it
  is still this server's). `SIGINT` (Ctrl-C), `SIGTERM` and `SIGHUP` end the process at once, as
  before, and remove both files first (D134; [above](#serve)); what ends it otherwise — `SIGKILL`,
  a crash, a console host that ends without its close event — leaves them, until the next start of
  `serve` or `manytalk mcp --web-port`, or `manytalk mcp header`, removes them (slice WS-K53;
  [above](#token-files-a-kill-leaves)); `manytalk mcp header` then refuses the dead token.
- **Supervised under `--project`** ([ADR-035 J.6](../maintain/adr/ADR-035-claude-code-mcp.md), the
  administrator's decision D122, J5 (b); slice WS-RJ2): the command binds the port once and keeps
  it, with both tokens, their files and the lock, and runs the image in a child process of the same
  binary (`MANYTALK_SUPERVISED=serve`), whose private listener on a port of its own the command
  forwards every connection to after a handshake of two secrets of 16 bytes of entropy per child:
  the command's, sent first, without which the child's listener answers nothing, and the child's
  greeting, without which the command forwards nothing — no process that connects to the private
  port learns the greeting, and none that takes a dead child's port receives a request; a
  connection that sends nothing waits among at most 64 pending handshakes for a second, off the
  serial accept, and delays no genuine one. The command forwards only a connection that has sent
  its request (slice WS-RJ3; [above](#serve)): one that has not costs it one descriptor and its
  child nothing. Standard
  error names the private port (`the image's process <pid> serves on its private port <n>`). The
  serving line comes once the first child serves. A child that crashes or hangs (as
  [`mcp`](#mcp) tells it: the health lines, a request's deadline and the endpoint's ping, here a
  `server/discover`; and a connection waiting `accept` while the image accepts none) is killed and
  a new one starts, which recovers the session from the change journal: the tabs reconnect on the
  same URL with the same page token, Claude Code's next request reaches the new image with the
  same MCP token, a `POST /mcp` the endpoint would take whose image died before its answer was
  whole is answered by the command (a tool error, tag `restarted`: the response, or the last event
  of its stream), and the token files are not rewritten. A request the image would refuse (no
  token, another `Host`) is neither tracked nor answered by the command. Three restarts
  within ten minutes stop it, exit 1. A `stop` line, the end of a watched standard input and the
  page's Stop server stop the child cleanly, and then the command; a signal ends the command as
  before (D134) and its child at once.
- **The project's lock** (slice WS-MC3b; since slice WS-MV5 a marker, ADR-035 K.7, K6 (b)): under
  every `--project`, `--mcp` or not, the command takes `<dir>/build/mcp.lock` before it builds, as
  `manytalk mcp --project` does, so that one process writes the project's sources: a second Claude
  Code session in the project attaches to this server. The lock refuses no start: a second `serve
  --project` or a `manytalk mcp --project` for the project **serves it read-only** — it names this
  process and its port (from `<dir>/build/mcp.writer`) on standard error, in `image_info`'s
  `readOnly`, in a banner of the page and in the refusal of every write (`readOnly`), keeps no
  change journal, and builds and loads an image of its own,
  `<dir>/build/<name>.readonly-<pid>.mtimage`
  (under the supervisor of `--mcp` the child's pid, its image removed at a restart too),
  removed at its stop. When this process ends — stopped or killed — a read-only process **takes
  writing over** (ADR-035 K.7; slice WS-MV10): it tries the lock every two seconds (under `--mcp`
  its supervisor does), and once it holds it it says what it is in `mcp.writer`, removes what a
  writer's start removes, opens the change journal under `--mcp` and then writes, a session the
  writer before left without its stop set aside as `build/journal/previous/1`, not recovered (a
  browser-only server sets it aside too); its page and its
  next MCP reply say so, and a file the writer before changed stays refused until it is taken in.
  Of two read-only processes one takes it, the other names it; the next start reads only. The clean
  stop releases the lock, and so do a start that fails and a standard output whose reader went away
  at the serving line (exit 141, the token files removed; slice WS-K38). On Windows the system's
  lock is held on `<dir>/build/mcp.held` beside it, so that the pid in `mcp.lock` stays readable
  while the lock holds (slice WS-K35).

### `mcp`

`manytalk mcp [--project <dir> [--kernel <dir>] | --image <image>] [--web-port <n>] [--token-file
<file>] [--open] [--browser on|off] [--trace-file <file>] [--mcp-tools all|read] [--watch on|off]
[--approval call|task] [--approve-in any|browser] [--writer <name>] [runtime options]`, or `manytalk
mcp --list-tools
[--project <dir> [--kernel <dir>] | --image <image>]`,
serves the image's MCP endpoint (`corpus/Mcp-Server`, [ADR-035 C.3](../maintain/adr/ADR-035-claude-code-mcp.md);
slice WS-MC1b) over standard input and standard output: the client — Claude Code, or any MCP
client — starts the command and owns the image. Each message is one line of JSON-RPC, the modern
revision 2026-07-28 served statelessly and the legacy ones through `initialize`; **standard output
carries the endpoint's messages alone**, and everything else — the build's messages, the
Transcript, the command's own notes — goes to standard error. No port is bound and no token is made
unless `--web-port` or `--browser on` asks, and no token is ever printed (D.2). The Claude Code
plugin `manytalk` starts it for the session's project ([Developing applications with Claude
Code](claude-code.md)), with `--watch` its `watch` option, `--browser` its `browser` option and,
since slice WS-MV8, `--writer` its `writer` option. It passes no runtime option and has no option
for one (the administrator's decision D170), so the plugin's session runs the **reference
executor**: one worker serves every process, task scope, parallel collection and actor of the
image, every scheduling decision drawn from seed 1, and the JIT does not run there: the reference
executor never compiles, and `--jit on` beside it is a usage error ([the JIT](#the-jit)); `image_info` names the executor and its workers (`executor` `reference`,
`workers` 1; `parallel` and the count under `--parallel` or `--workers N`). The parallel
executor, and with it the JIT, is a `.mcp.json` entry of one's own that passes `--parallel` or
`--workers N` ([Developing applications with Claude
Code](claude-code/shared-image.md#more-processors); slice WS-CC4).

| Option | What it does |
|---|---|
| `--project <dir>`, `--kernel <dir>` | With a `project.st` in the directory: takes the project's lock, `<dir>/build/mcp.lock` — since slice WS-MV5 a marker that refuses no start (ADR-035 K.7, K6 (b)): while another `manytalk mcp` or a `manytalk serve --project` holds it, this one serves the project read-only, naming that process on standard error, in `image_info`'s `readOnly` and in the refusal of every write, keeps no change journal and builds and loads an image of its own (`<dir>/build/<name>.readonly-<pid>.mtimage`, the pid the supervised child's, which removes it at its stop; a dead child's is removed at the restart); the supervisor takes the marker and tells its child, whose start line must say explicitly that it writes, else it serves read-only; since slice WS-MV10 a read-only supervisor tries the marker every two seconds and, once the writer ended, takes writing over — `mcp.writer` written, the leftovers removed, its child told (`{"floor": …}`), which opens the change journal before it writes, a session the writer before left without its stop kept as the previous one rather than recovered under the running image —, and `image_info` answers `readOnly` null and `tookOverFrom`; a lock whose holder is gone is taken over, since the operating system releases it with its process (on Windows the system's lock is held on `<dir>/build/mcp.held` beside it, so that the pid in `mcp.lock` stays readable while the lock holds; slice WS-K35) —, removes the temporary files an interrupted write left in the sources root (`.<name>.writing-<pid>-<n>` of a process that is gone, each named on standard error), builds the project's image afresh from both roots ([application projects](#application-projects)) and grants the endpoint's code tools the project's sources root, confined as `serve --project` confines the browser's ([serving a project](#serving-a-project)). Without a `project.st` there, the kernel image with no write grant and no lock, which `image_info`'s `note` says; never a failure for want of a project. Not with `--image` |
| `--image <image>` | Without `--project`: the image to serve, found otherwise as `run` finds it ([where the image comes from](#where-the-image-comes-from)) |
| `--web-port <n>` | Also serves the browser tools on 127.0.0.1 at the port (0 picks a free one) on the same image, sharing its sources writer, so that the developer watches the agent's work; a tab's **Cancel…** of a workspace's evaluation reaches the endpoint. Needs `--token-file` or `--open` (else a usage error, exit 2): standard output carries MCP messages alone, so the URL goes to the file, the browser or both. A connection that sends no request is held as `serve`'s are (slice WS-RJ3; [above](#serve)) |
| `--token-file <file>` | With `--web-port`: the file the browser tools' URL, with the page's token, is written to — created afresh, readable by its user alone (mode 0600 on POSIX), removed at a clean stop, and after a kill or a crash by the next start of `serve` or `manytalk mcp --web-port` ([token files a kill leaves](#token-files-a-kill-leaves)); standard error names the file, never the token ([SECURITY.md](../../SECURITY.md)). It replaces only an empty file or one it wrote; a link, a directory or another file at the path is a usage error. Without `--web-port` (or `--browser on`) a usage error. Optional with `--open` (slice WS-CC3): its readers are a script that connects to the page and the person; since slice WS-MC5 a restart of the image — a crash's, a hang's or `rewind_image`'s — writes the same URL again (the same port and token), or a new port's when the old one was taken; nothing else reads it, neither the plugin nor the image |
| `--open` | With `--web-port` (slice WS-CC3; ADR-021 G.4, as `serve --open`): once the browser tools serve, launches the default browser on their URL with `serve`'s launcher — `/usr/bin/open` on macOS, `%SystemRoot%\System32\cmd.exe /d /c start` on Windows, a URL the image's setup answered in any other shape than `http://127.0.0.1:<port>/?token=<32 hex digits>` refused first — and says so on standard error, naming the port, never the token; a launch that fails is a note there, not an error. **Once per command**: for the first image of the first supervised child alone — a child restarted after a crash or a hang, and the image a `rewind_image` restarts, serve the page on the same port under the same token (slice WS-MC5), so that the tab opened first reconnects to them, and open nothing, standard error saying `… serve the page on port <n> again, under the same token`; only when the port could not be bound again (another program took it meanwhile, and may have received the tab's reconnection) does the new image take a free one under a fresh token and the browser open on its URL ([SECURITY.md](../../SECURITY.md)). Off by default: the URL carries the page's token, and the launcher's argument is visible to local processes for a moment ([SECURITY.md](../../SECURITY.md)), so opening it is opt-in. Without `--web-port` (or `--browser on`) a usage error |
| `--browser on\|off` | `on`: the browser tools on a free port and the browser opened on them — `--web-port 0 --open` in one word, a `--web-port` given beside it keeping its port, a `--token-file` optional (slice WS-CC3) —; `off`, the default: neither, and nothing undone that `--web-port` or `--open` asked. `true` and `false` are taken too, and a value that begins with `${` — a placeholder Claude Code left unexpanded, a plugin installed before the option — is `off`, as `--watch` reads it. The plugin's `browser` option ([Claude Code](claude-code/setting-up.md#the-four-options)), a string flag its `.mcp.json` always passes |
| `--trace-file <file>` | Copies every line read and every message written, each after the milliseconds since the start and `<` or `>`, to the file, created afresh and readable by its user alone: what the client sent and was answered, sources and print strings among them. It replaces only an empty file or a trace; anything else at the path is a usage error |
| `--mcp-tools all\|read` | Every tool (the default), or the read-only profile ([ADR-035 D.5](../maintain/adr/ADR-035-claude-code-mcp.md); slice WS-MC3): browsing, the transcript, `image_info`, the diagnostics and, since slice WS-RJ1, `checkpoint` (it writes the journal, not code), and since slice WS-MV3 `notices` (the hook's count of other writers' changes) alone. Over stdio a profile, not a boundary: the process that starts the image owns it |
| `--watch on\|off` | Whether `watch_changes` answers with an MCP task — the tasks extension, for a request that carries it — that completes once another writer changed code a workspace depends on, or empty after ten minutes ([ADR-035 K.4 item 5](../maintain/adr/ADR-035-claude-code-mcp.md), the administrator's decision D140; slice WS-MV3): `off` by default, the plugin's `watch` option. `true` and `false` are taken too, and a value that begins with `${` — a placeholder Claude Code left unexpanded — is `off`. `image_info` names it (`watch`). Leave it off where Claude Code is set to wait for its calls ([Claude Code](claude-code/permissions.md#who-counts-as-one-writer)) |
| `--approval call\|task` | How a write that would replace a version another writer made asks the user (K.4 item 6): `call`, the default, on the `tools/call` itself — 2026-07-28's `input_required` and its retry, the legacy era's `elicitation/create` request —; `task`, as an MCP task waiting in `input_required` for the dialog's answer (`tasks/update`), for a request that carries the tasks extension, the workspace's other writes refused `awaitingApproval` meanwhile — K.4's fallback, should the plain call show no dialog. Either way the answer reaches the image, never the model, and a client that shows no dialog writes nothing (`approvalUnavailable`). `image_info` names it (`approval`) |
| `--approve-in any\|browser` | Where the user's approval of such a write is taken (K.4 item 6 as amended; the administrator's decision D142; slice WS-MV3b): `any`, the default — Claude Code's dialog or the browser page's **Approvals**, where a page serves the image, the first answer deciding —; `browser`, the page alone: the dialog then offers `continue`, which holds the call up to a minute for the page's answer, and `keep`, and no answer of the dialog's — nor of a hook that answers it — is a yes ([SECURITY.md](../../SECURITY.md)). `browser` needs `--web-port` or `--browser on` (else a usage error, exit 2). With a page and a client that shows no dialog, such a write is refused `approvalPending`, the approval waiting in the page for the model's repeated call. `image_info` names it (`approveIn`) |
| `--writer <name>` | One writer name for all of one's Claude Code sessions (K.4 item 6 as amended; the administrator's decision D146; slice WS-MV8): every workspace a session opens with its `client` is the writer `Claude Code <name>`, whichever session it is, so that a later session — and another working at the same time — replaces the earlier one's code without the user's dialog, and a grant (D145) is the name's, offered as `replace, and don't ask again for Claude Code <name>`; the notices, the base, the prompt hook's counts and the stdio binding of a workspace to its session stay the workspace's and its session's. The change journal's lines name the writer (`client`), so that the record restored at a later start keeps it. Visible ASCII — letters, digits and punctuation, no space —, at most 64 bytes, and not in a Claude Code session id's shape (a UUID, which would be that session's writer): anything else is a usage error (exit 2). The word `session`, an empty value, or none given: a writer per Claude Code session (D144) — the plugin's option says to type `session`, since Claude Code may hand a cleared option's default; `session` is never a name. A value that begins with `${` — a placeholder Claude Code left unexpanded, a plugin installed before the option — is the plugin's default, `ClaudeMCP`, as `--browser` reads its placeholder as `off`. The plugin's `writer` option ([Claude Code](claude-code/permissions.md#who-counts-as-one-writer)), `ClaudeMCP` by default. `image_info` names it (`writer`, `null` for none) |
| `--list-tools` | Prints the tool table of a fresh image — the `tools/list` definitions, one JSON object a line, in the table's order — and exits 0, serving nothing (ADR-035 H.5); with `--project` it builds the project's image under the project's lock, as a start does; not with `--web-port`, `--open`, `--browser on` or `--trace-file` |
| runtime options | The session's ([section 2](#2-the-runtime-options)), but `--seeds` and `--timeout`, `test`'s alone: usage errors here |

**Stopping** ([ADR-035 C.3](../maintain/adr/ADR-035-claude-code-mcp.md); the administrator's decision D127): the
end of standard input, `SIGINT`, `SIGTERM` and, since slice WS-K38, `SIGHUP` (the terminal closed;
one ignored at the start, under `nohup`, stays ignored: D139) are a clean stop — every workspace
closed, an evaluation that a signal finds running cancelled, the Transcript drained to standard error, the
messages handed to the output written, the lock released, exit 0. After a signal the image has 350
ms for its stop (Claude Code sends `SIGTERM` 100 ms after `SIGINT` and `SIGKILL` 400 ms after that),
after the end of the input 5 s; a stop the image does not finish in time exits 1, the lock released
all the same. After the end of the input the image first answers every line that came before it, however long that
takes, and then begins its stop, from where the 5 s count. So a script may pipe in its calls and close the input. An
`evaluate` or `run_tests` has its own limit (`timeoutSeconds`, 60 s by default). One that waits at its error
has answered its call, and nobody can choose any more: for that the image doesn't wait, nor for an approval. A call that stands still for the supervisor's `still`
(60 s, below) is ended with it. What a stop cuts off is answered too, a `tools/call` with the tag
`stopped`: that it was not begun, for what the image had not been handed, or else that nobody can say how far it came. Standard
error names it. A `rewind_image` at the end is answered by the image that it starts, which then stops. The supervisor waits while the image owes an answer to one of them (or works on the
host's side, or collects) and its health lines say it is alive, with no limit of its own. One left
idle — every line answered, no host work or collection under way — that has not begun its stop
within the supervisor's `stop` (5 s, below; slice WS-K63) is killed as a hung one — `manytalk mcp:
the image hung during its stop (idle after the end of the input, it did not begin its stop within 5
s)` — and the command exits 1, the lock released, so that an idle image never keeps the project
after its client closed the input. A signal meanwhile bounds only the time without progress (the
supervisor's `progress`, 5 s, below), as MCP's shutdown over stdio closes the input first and
signals later: the queued lines finish as long as each is answered within it, an answer, host work
or a collection starting it again; once it passes without any, the image gets the signal's stop —
the lines not yet taken dropped, an image that does not finish within the signal's 350 ms killed,
exit 1. So a single call that runs longer without an answer, a long synchronous save or compile, is
stopped: no temporary file is left and the sources stay intact, and the next start offers its write
again. An image still starting is waited for until it serves. A standard output whose reader went
away is a stop too. On Windows Claude Code closes standard input and ends the process tree 300 ms
later; a console's Ctrl-C and Ctrl-Break and its window closed are the clean stop there
(`SetConsoleCtrlHandler`, D139; slice WS-MC4), exit 0, a closed window's within the 4 s the handler
holds the system's close for. Lines on standard input longer than 1 MiB are dropped and answered as
a parse error; blank lines are skipped. A signal during the start is acted on between its steps —
the build and the image's load run to their end first —, and the command then stops before serving,
exit 0.

**Supervision** ([ADR-035 J.6](../maintain/adr/ADR-035-claude-code-mcp.md); the administrator's decision D122,
J4 (a); slice WS-RJ2). The process the client starts is a supervisor: it keeps the channel, the
project's lock, the signals and `--trace-file`, and runs the image in a child process of the same
binary (`MANYTALK_SUPERVISED=mcp` in its environment), joined by a pipe pair; standard error names
it once, `manytalk mcp: the image runs in process <pid> (supervised by process <pid>)`. The child
writes a health line five times a second from its first moment. It is taken for **hung** when no
line comes for `silence`; when, while it serves, no slice of its host loop ended for `slice` with
no collection and no work of the host's own under way (a unit's snapshot, the comparison of the
sources root; `round` with one, which counts from the last source file that such work has done, up to `work` in all); or when a request passed its own deadline — `call` for a browsing
call, `evaluate`'s and `answer_evaluation`'s `timeoutSeconds` and `margin`, `run_tests`' cap and `margin`, a call in a
workspace counted from the moment the workspace begins it, every deadline held while the image
builds or loads and while a request of the server's waits for the client (until the client
answers it, or the image withdraws it: an approval's question that expired or was answered in
the browser page, since slice WS-MV9; at most `hold`, ten minutes and a minute, after which the
supervisor withdraws it toward the client itself, said on standard error
(`… got no answer and no withdrawal within 660 s; withdrawing it toward the client`), answers it to
the image with a mark of its own, so that a call held on it is answered `approvalTimedOut`, and
takes every later answer to it for no question, said on standard error too
(`… which was withdrawn, is taken for no question`), since slice WS-K47) — **and** the endpoint
then answered no ping within `probe`: a passed deadline is a question to the endpoint (said on
standard error, `… got no answer within N s; asking the endpoint whether it is alive`), which it
answers whatever a call waits for — its workspace, an approval in Claude Code's dialog or in the
browser page, a long evaluation, a call of its own that takes long ([below](#a-call-that-takes-long)) —, its answer starting the deadlines again. A cancelled request
(`notifications/cancelled`) is forgotten: no deadline, no answer. The limits, defaults first
(`MANYTALK_SUPERVISOR_LIMITS`, `name=seconds` pairs, e.g. `call=60,probe=60`; a debug build, which
the tests run and Claude Code does not, triples every default but `hold`'s, never a value the
variable sets):

| Limit | Default | Why |
|---|---|---|
| `silence` | 5 s | the child writes five health lines a second from a thread of its own |
| `slice` | 10 s | a slice is 20 ms under `mcp`, 100 ms under `serve` |
| `round` | 120 s | a full collection of a large heap. For the host's own work, which goes over the source files, the time without a next one |
| `work` | 1,800 s | the host's own work in all, as long as it gets from file to file, and a tool call's work: so that work that goes round in circles is found too. A million files take far less |
| `still` | 60 s | how long a tool call's work may stand still before the endpoint answers no ping any more ([below](#a-call-that-takes-long)) |
| `call` | 30 s | J.6's browsing call; while a collection or the host's own work is under way, such as the start's snapshot of the sources, neither this nor `margin` nor `probe` counts, up to `round` a stretch, or `work` while it gets on |
| `margin` | 30 s | over the own limits of `evaluate`, `answer_evaluation` and `run_tests`. An evaluation that waits at its error has answered its call, so no limit counts for the wait |
| `probe` | 30 s | a browsing call's: the endpoint's answer to the ping |
| `accept` | 30 s | `serve`: a connection waiting while the image accepts none; the time of a collection or of the host's own work, such as the start's snapshot of the sources, does not count, up to `round` in all, or `work` while it gets on |
| `stop` | 5 s | `mcp`, after the end of the input or a gone output: an idle image — serving, every line of the client's answered, no host work or collection under way — that has not begun its stop within it is killed as a hung one, exit 1 (slice WS-K63); C.3's 5 s after the end of the input, which then count for the stop itself from its beginning. Only idle time counts: an image still answering the lines queued before the end, starting, or building and loading again is never ended by it |
| `progress` | 5 s | `mcp`, after a signal that came after the end of the input: how long a serving image may go without progress — an answer, host work, a collection — before it gets the signal's stop (slice WS-K63); each progress starts it again, so queued calls finish as long as each answers within it. The stop's limit after the end of the input, as `stop`'s; a save into a class of 1 500 methods takes about 4 s in a release build and sends nothing meanwhile |
| `restarts`, `window` | 3, 600 s | J.6: three restarts within ten minutes stop the restarting |
| `hold` | 660 s | for the tests alone (slice WS-K47): an approval's question lives ten minutes, so one open a minute longer is withdrawn; never tripled. A shorter `hold` changes how approvals behave: a question is withdrawn and its call answered `approvalTimedOut` before the user's ten minutes are up |

<a id="a-call-that-takes-long"></a>**A call that takes long**, such as an `adopt_changes` over thousands of files, is at work and not hung, however
long it takes, up to `work`. Meanwhile the endpoint answers pings and hears cancels. Beside a call that only reads, other workspaces
evaluate and run tests. Beside one that writes code, an evaluation that runs already goes on and is answered, and a new one
waits. Everything that reads or changes code waits for its turn, in order. A client that sends a progress token hears
every five seconds how far the call is. A cancel ends a reading call at once. A writing call, and an
`adopt_changes` that has begun to take files in, goes to its end, and the next reply says so. If a call's work stands still for
`still`, which means that nothing in the image runs that it could wait for, it counts as hung, and the image is restarted within about two minutes.

A child that **crashes** (exits without its clean stop) or hangs is killed — `SIGKILL`,
`TerminateProcess` on Windows — and a new one starts, said on standard error (`manytalk mcp: the
image crashed (…)`, `restarting it (restart 1 of at most 3 within 600 s)`): under `--project` its
start recovers the session from the change journal (below), so the files go back to the last closed
unit and what followed is offered. Every request the old image had in flight is answered once the
new one serves — a `tools/call` with a tool error, tag `restarted`, naming the crash or the hang
and the unit recovered to; any other request with JSON-RPC's internal error —, a question the old
image asked the client and left open is withdrawn (`notifications/cancelled`; slice WS-MV9) and
the new image names its own afresh, a legacy client's session goes on (its `initialize` is sent
to the new image again), and a workspace handle of the old image answers `closed`, "the image
restarted"; `image_info` names the restart (`restarted`).
**Three restarts within ten minutes stop the restarting**: the requests in flight are answered so
and the command exits 1, and Claude Code's **Reconnect** starts it afresh. A first start that never
served (a build that fails) is no restart: the command fails as before, the calls the client
made meanwhile answered with the start's failure and standard error saying why (`… before it
served`); an image that answered its client serves, ready line or not. The stops above are the
supervisor's: a signal or the end of standard input is passed to the child, which stops cleanly
within the same limits. A supervisor killed outright (`SIGKILL`) ends its child at once too, with
no clean stop, as a killed `manytalk mcp` always ended. Under `--web-port` the browser tools'
listener is the child's, and since slice WS-MC5 the page's token the parent's: the parent draws it
once and hands it to every child through the pipe (`pageToken`), and the port a child's listener
bound (`pagePort`, from the line `{"page": …}` the child sends after every bind, a rewind's too) to
every later one, so that a restart — and a rewind in the same child — serves the page on the same
URL and an open tab reconnects by itself; `--token-file` is written again with the same line.
`--open` opens nothing again: the first child's first image alone had the browser opened (a
restarted child's start line names the restart; slice WS-CC3), unless a port so kept could not be
bound again — another program took it meanwhile —, when the new image takes a free port under a
fresh token, which its page line hands the parent, and the browser opens on the new URL. A
`--web-port <n>` another program holds at the first start fails the start, as before.

**The channel is the serving process's alone**: the endpoint's process reads and writes the lines,
and every other process of the image — an evaluation, a browser tab's session, a test — is refused
both host primitives before effect, so that none forges a message to the client or takes one of its
requests ([SECURITY.md](../../SECURITY.md)). **Standard error never holds the image up**: everything
written to it passes a writer thread through a queue of at most 1 MiB, and what does not fit — a
client that does not read standard error — is dropped and counted in a last line; a standard error
whose reader went away ends nothing, and the clean stop runs.

**Recovery: the change journal and the snapshots** ([ADR-035 J](../maintain/adr/ADR-035-claude-code-mcp.md);
the administrator's decision D122; slice WS-RJ1). Under `--project` the command keeps the project's
change journal in `<dir>/build/journal/` (owner-only, [SECURITY.md](../../SECURITY.md)): every code
change, evaluation, test run and method an evaluation installed, appended before its reply, and at
each unit's close — a `checkpoint` call followed by a moment with no call in flight — a snapshot of
the sources root's Tonel files. A start that finds the last session's journal without its clean
stop (the process crashed or was killed) recovers it before the build, said on standard error: the
image's own writes since the last closed unit are taken back, hand edits kept, the methods
evaluations installed are installed again and everything after the unit is offered to the agent
(`replay_entry`, `replay_unit`); a start after a clean stop begins a new session, five kept. Since
slice WS-RJ2 a recovery's offer survives until a reply carries it: a clean stop whose start
recovered with entries offered, before any reply carried the report and with nothing journaled
since — a start by hand after a crash, say —, keeps the session, and the next start recovers to the
same unit and offers the same entries again. Before
every call the endpoint compares the sources root with its last snapshot and its writes since; a
file that no longer matches (Claude Code's rewind, a checkout, a hand edit) refuses the code tools
that write its class or package — a file a removal's reply asked to delete is expected —, and no
unit closes until `rewind_image` rebuilds the image from the files in the same process, the channel
kept (taking the files as they are needs the user's approval, which WS-MV3 brings). `manytalk serve
--project --mcp` keeps the journal and recovers at its start in the same way — and at its child's
restart (slice WS-RJ2) —; its `rewind_image` asks for a restart of the server. Nothing of
`build/journal/` is committed.

**`manytalk mcp header --token-file <file>`** (or **`--port <n>`**, the default file of the server
on that port, `~/.manytalk/tokens/<n>.mcp.token`; [ADR-035 D.3](../maintain/adr/ADR-035-claude-code-mcp.md);
slice WS-MC3) prints `{"Authorization": "Bearer <token>"}` from the MCP token's file of a
`manytalk serve --mcp`, exit 0: the header a client presents on `/mcp`, for Claude Code's
`headersHelper` — the token is in no configuration file, and `--port` keeps a project's committed
`.mcp.json` free of the user's home path. A file that cannot be read or holds no token is a message
on standard error naming the file, exit 1. Since slice WS-K53 it first removes the token files whose
server ended without its stop ([token files a kill leaves](#token-files-a-kill-leaves)), quietly;
when the file asked for is one of them it prints no header, but `manytalk mcp header: the manytalk
serve --mcp on port <n> (process <pid>) that wrote <file> ended without its stop (killed or
crashed), so its token opens nothing; the file is removed: start the server again`, exit 1. A file
no record names — a server of 0.7.0 or earlier — is read as before. It takes no runtime option.

### `convert`

`manytalk convert <dir> [options]` converts the Tonel packages of a corpus or of one package
directory — of a project, its sources root (`<dir>/src`) or one of its packages, not the project's
directory; `convert` takes no `--project` — between classic Smalltalk and ManyTalk's defaults,
with the compiler's own analysis
([ADR-012 §7](../maintain/adr/ADR-012-immutable-temporaries-by-default.md),
[ADR-014 §6](../maintain/adr/ADR-014-sealed-class-side-state-and-system-services.md)). To `#immutable`, the
default direction, it marks `var` on every plain temporary that breaks the assign-once rule —
reassigned, assigned inside a block or an expression, read or captured before its assignment,
never assigned —, and on every class variable or class-side instance
variable that a method of its class, a subclass or an extension assigns outside a class-side
`initialize`; nothing else changes. Converting converted code changes nothing; the output is
re-read and re-analysed before it is written; package manifests are never edited.

| Option | What it does |
|---|---|
| (none) | A dry run: the changes are listed and counted, nothing is written |
| `--in-place` | Rewrites the changed files |
| `--out <dir>`, `-o <dir>` | Writes a converted copy of the packages, all their files, to the directory; not with `--in-place` |
| `--to-classic` | The inverse: drops the `var` markers (temporaries and class-side declarations) and expands `\| x := e \|` into `\| x \| x := e.`, for export; round-trips with the default direction |
| `--initialised`, `--initialized` | Also folds a scope's first binding statement into `\| x := e \|`; not with `--to-classic` |
| `--verbose`, `-v` | Lists every marked temporary with its reason |

### `lint`

`manytalk lint <corpus-dir> [--fix] [--loop-variables]` compiles the corpus as `build` does and reports, as
`file:line:column: <check>: …`, the capture-plan findings of ADR-012 and ADR-013, and, as
`file:line`, the checks of the sources (slice WS-C8.2); exit 1 on findings. A plan is checked when
its block is a literal (the receiver, or the first block argument). `manytalk lint --project <dir>
[--kernel <dir>] [--fix] [--loop-variables]` compiles the kernel's corpus and the project's sources root together, as
`build --project` does, and reports and fixes the findings of the application's packages alone
([application projects](#application-projects)).

| Check | What it reports | `--fix` |
|---|---|---|
| `redundant-snapshot` | A literal plan entry that names an immutable binding, or an empty literal plan | removes the names; an empty plan becomes the plain message (`futureUnder: #()` → `future`, `execute: b under: #()` → `execute: b`, `fork: b borrowing: #()` → `fork: b`, …) |
| `unknown-snapshot` | A name the block does not capture: `InvalidCapture` at run time | none |
| `plan-selector` | A keyword-per-facet selector such as `futureSnapshotting:`, or the specification's M4 forms `fork:borrowing:`, `fork:snapshotting:borrowing:allocating:`, `parallelCollect:allocatingFrom:named:`, `parallelDo:snapshotting:borrowingDisjoint:` and their kin on the structured operations | rewrites into the `under:` forms (below) |
| `boundary-capture` | A block literal sent to a boundary operation (`<boundaryBlock:kind:>`) that captures a `var` cell no literal plan names, or `self` of an identity class — the warnings `manytalk build` prints (slice A13) | none |
| `missing-class-comment`, `missing-package-comment` | A class file or a `package.st` without a comment (ADR-021 F.6; `file:line` of the header); the message cites `CONTRIBUTING.md`, the corpus's rule, except under `--project`, whose application has no such file (slice WS-K41) | none |
| `code-modification-primitive` | A `<primitive:>` declaration of `behaviorInstallMethod`, `behaviorModifyOf` (since slice WS-K44: the install, removal, seal, bind and update run on a class passed as an argument), `behaviorRemoveSelector`, `bindingsSeal`, `classBind`, `classDefine`, `classReshape`, `classSeal`, `classUpdate`, `globalAtPut`, `globalRemove` or `valueClassDeclare` anywhere but the class definitions of `Behavior`, `Class`, `ValueClass` and `SystemDictionary`, an extension method included (C.2, `file:line:column`): the change would be made without its change record | none |

`--loop-variables` also lists, as `file:line:column: loop-variable: note: …`, each `var` that is declared in the block of a
loop and captured by a block, and that all rounds shared before 0.12 (ADR-004's amendment). The program answers otherwise now
if that block outlives its round; to share the variable, declare it before the loop. It goes through methods, not through the
expressions that class-side variables begin with. The notes are no findings: they don't count for the exit status, and `--fix`
leaves them alone.

`--fix`'s rewrites (compatibility row 31): `futureSnapshotting: n transferTo: r` →
`futureTransferTo: r under: n`; `on: b snapshotting: n capacity: c` → `(on: b under: n) capacity:
c`; `fork: b borrowing: { q } allocating: { a }` → `fork: b under: q , a`; `parallelCollect: b
allocatingFrom: g named: #growth` → `parallelCollect: b under: (AllocationRequest fromLease: g
named: #growth)`; `parallelDo: b borrowingDisjoint: r` → `parallelDo: b under: (BorrowRequest
exclusiveEach: r)`; a `borrowing:` or `allocating:` argument that is no brace array → `under:
(CapturePlan snapshotting: n borrowing: q allocating: a)`. Unknown names, unknown facet keywords and
rewrites that would reorder effects stay to the author: exit 1 while findings remain.
`scripts/check.sh` requires no `boundary-capture` finding in the corpus; a test of the rejection
declares `<expectsBoundaryRejection>`.

## 4. Environment variables

### Read by every build

| Variable | Option it stands for | Read by | What an unusable value does | Reference |
|---|---|---|---|---|
| `MANYTALK_IMAGE` | `--image` | `run`, `test`, `serve` | A value naming no file is an error (exit 1); empty is unset | ADR-021 G.1 |
| `MANYTALK_GC_THREADS` | `--gc-threads` | all four sessions | Reported on standard error and ignored | ADR-032 D.4 |
| `MANYTALK_GC_PLACEMENT` | `--gc-placement` | all four sessions | Reported and ignored | ADR-032 D.3 |
| `MANYTALK_GC_COMPACT` | `--gc-compact` | all four sessions | Reported and ignored (`budget` too since slice WS-RC2d) | ADR-034 B.1, B.3 |
| `MANYTALK_GC_FROZEN_CODE` | `--gc-frozen-code` | all four sessions and `mcp` | Reported and ignored | ADR-033 H.3 |
| `MANYTALK_GC_IDLE` | `--gc-idle` | all four sessions and `mcp` | Reported and ignored | ADR-032 E.10 |
| `MANYTALK_GC_LOCAL_BUDGET` | `--gc-local-budget` | all four sessions and `mcp`, under `--low-latency` | Reported and ignored | ADR-037 A.2; D193 (1) |
| `MANYTALK_LOCAL_STRESS=N` | — | all four sessions and `mcp`, under `--low-latency` | A local collection at every N-th local allocation of a process (ADR-037 H's GC stress); a malformed value is reported and the settings' defaults kept | ADR-037 H |
| `MANYTALK_LOCAL_POISON=1` | — | as above | The words a local collection recycles are poisoned (ADR-030 L.3); `0` or unset, a filler header a hole | ADR-037 H |
| `MANYTALK_LOCAL_VERIFY=1` | — | as above | At every local collection and every process's end: I1 over the holders outside a local collection's roots, the escaped objects' referents and the hole check. These read all that is global, so where garbage makes up most of it, they ask for a global stop and check every process before it; each violation reported on standard error and counted (`RuntimeDiagnostics localSpace`'s `violations`) | ADR-037 H |
| `MANYTALK_LOCAL_RETAIN=N` | — | as above | Around every N-th call of a primitive the young space's audit calls safe (`1` every call): no Rust holder outside a local collection's roots names anew a local object of the caller's — its receiver, an argument, what the call allocated (reported and counted as a violation); `0` or unset, none | ADR-037 B.2 |
| `MANYTALK_LOCAL_FOOTPRINT=N` | — | as above | The footprint bound in budgets (8 by default; 0 none); a malformed value is reported and the defaults kept | ADR-037 D.3; D193 (6) |
| `MANYTALK_LOCAL_REPORT` | — | every command | The local space's counters as one line `local: <command>: key=value …` as the command returns — `RuntimeDiagnostics localSpace`'s, then the words each rule of the route left global (`global_attempt=` … `global_full=`), the local carves the ceiling refused (`ceiling_refusals=`), the compactions that took the local space (`compactions=`; slice WS-Y4), the out-of-line path's entries (`slow_paths=`), the freezes by what asked them (`freeze_by_<row>=`, the empty ones `freeze_empty_by_<row>=`), the native steps by kind (`native_by_<kind>=`), the words the tag rule kept global by class index (`tag_class_<index>=`) and the domains' ends (`end_frozen=`, `end_debited=`, `orphans_adopted=`, `orphan_words_adopted=`; slice WS-Y3b) —, appended to the file it names, or on standard error for `1` or `stderr`; unset, nothing | ADR-037 |
| `MANYTALK_JIT` | `--jit` | all four sessions and `mcp`, under the parallel executor (`off` its opt-out from the default `on`; ignored under the reference executor) | Reported and ignored | ADR-036 B.1, B.8 |
| `MANYTALK_JIT_STRESS=exit` | — | all four sessions and `mcp` with the JIT on | Any other value is reported and ignored | ADR-036 B.1 |
| `MANYTALK_JIT_CODE_BUDGET` | — | all four sessions and `mcp` with the JIT on | Reported and ignored (the region then starts at `64M` and grows, slice WS-K80) | ADR-036 A.4 |
| `MANYTALK_JIT_CODE_LIMIT` | `--jit-code-limit` | all four sessions and `mcp` with the JIT on | Reported and ignored (the default, `1G`) | ADR-036 A.4; D185 |
| `MANYTALK_METHOD_CACHE_SETS` | `--method-cache-sets` | all four sessions, `mcp` and `build`'s boot | Reported and ignored (the default) | ADR-039 I; D201 (5) |
| `MANYTALK_JIT_CENSUS` | — | all four sessions and `mcp` with the JIT on | A file it cannot append to: nothing written; unset, no census | ADR-036's notes of slice WS-K80 |
| `MANYTALK_JIT_STATS` | — | every command | A file it cannot append to is reported on standard error; unset, nothing is collected | ADR-036 E.5 |
| `MANYTALK_GC_STRESS=N` | — | every session, `build`'s boot included | Reported on standard error and ignored unless a whole number (since slice WS-J1c; before it, ignored unseen) | [development.md](../maintain/development.md#debugging-and-fault-injection) |
| `MANYTALK_ACCESS_ASKS=N` | — | every session of a build with debug assertions; the shipped binary doesn't read it | About one access in `N` to an object is made to begin again, as if a borrow had just been returned; any other value is unset | ADR-019, "the waiting-access selection" |
| `MANYTALK_TEST_FORGERIES` | — | every session of a build with debug assertions; the shipped binary doesn't read it | Any value lets a program make look-alikes of protected runtime objects with `basicNew` and `shallowCopy`, for the tests of what refuses them | ADR-002, "protected classes" |
| `MANYTALK_TRANSFER_ASKS` | — | every session of a build with the feature `heap-verify`; the shipped binary doesn't read it | `always` or `never`; any other value is unset | ADR-017, "a reference that the sender has kept" |
| `MANYTALK_GC_EAGER=1` | — | all four sessions | Any other value is off | ADR-032 B.4, G.4 |
| `MANYTALK_COUNT_UP_BREAK_EVEN=N` | — | all four sessions, where the count-up runs | Reported on standard error and ignored unless a whole number of words from 8 192 to 524 288 (64 KiB to 4 MiB, the sweep's sizes) | ADR-032 D.4; slice WS-K88 |
| `MANYTALK_LEDGER_WATCH` | — | `test` | Any value turns it on | development.md |
| `MANYTALK_TEST_SHARD` | — | `test` | Set by `test --jobs` for each session it starts, the number of its share from 1 (slice WS-K86); not for people: a process started with it waits for its parent's start line and exits 1 without one; any other value is unset | [`test`](#sessions-side-by-side---jobs) |
| `MANYTALK_TEST_STEP_BUDGET=N` | — | `test` | The step budget per test at scale 1 (default 200 000 000; slice WS-K77), for the runner's own tests, announced on standard error whenever it applies; reported and ignored unless a whole number above 0 | ADR-011 A.1 |
| `MANYTALK_SUPERVISED` | — | `mcp`, `serve --project --mcp` | Set by the supervisor for the child it starts, `mcp` or `serve` (slice WS-RJ2); not for people: a process started with it waits for its parent's start line and exits 1 without one; any other value is unset | ADR-035 J.6 |
| `MANYTALK_SUPERVISOR_LIMITS` | — | `mcp`, `serve --project --mcp` (the supervisor) | `name=seconds` pairs, separated by commas, over the defaults ([`mcp`](#mcp), "Supervision"); a malformed value is reported on standard error and the defaults kept | ADR-035 J.6, J.11 |
| `SystemRoot` | — | `serve --open` and `mcp --open` on Windows | Unset: `C:\Windows` | ADR-024 B.3 |

The option wins over its variable. `MANYTALK_JIT_STRESS`, `MANYTALK_JIT_CODE_BUDGET`,
`MANYTALK_JIT_STATS`, `MANYTALK_JIT_CENSUS`, `MANYTALK_GC_STRESS`, `MANYTALK_GC_EAGER`,
`MANYTALK_COUNT_UP_BREAK_EVEN`, `MANYTALK_LEDGER_WATCH` and `MANYTALK_TEST_STEP_BUDGET` are
debugging aids and test knobs the shipped binary reads too (the first four: [the JIT](#the-jit)):
`MANYTALK_GC_STRESS=N` collects at every N-th allocation of each worker, in either executor, with a
full world stop each time (`N=1`: at every allocation), turning a missed root into a prompt failure;
`MANYTALK_GC_EAGER=1` creates the copy threads with the heap instead of after the first collection
past 32 MiB live (`HeapConfig::copy_threads_at_live_words` 0), so that a check reads the copy at N
threads on the image's small heap; `MANYTALK_COUNT_UP_BREAK_EVEN=N` fixes the count-up's V₀ at N
words and runs no sweep, the knee then counted as after a sweep that found it (ADR-032 D.4), so
that a test reaches the knee's part — a ceiling too small for the knee's copy ends it at `#memory`
— whatever two threads did against one on the machine that day; that V₀ is also the session's
break-even for each collection's count (one thread below it, `HeapConfig::copy_break_even_words`),
as a sweep's would be, so the knob is a test's, not a tuning (`--gc-threads` is the override for a
start); `MANYTALK_LEDGER_WATCH` prints, after each test seed that ended
with more live endpoint records than it began with, `ledger watch: <test> [seed n] left k endpoint
record(s) live …`, and at the end of the run the most actor records that existed at once. The
harnesses of `crates/manytalk/tests` set `MANYTALK_GC_THREADS` to D.6's count unless the environment
sets it, so that their many short runs pay no count-up.

### Read only by measuring and test builds

None of these is compiled into the shipped binary; [section 5](#5-measuring-and-test-builds) names
the builds. "Report" variables write as the command returns: `1` or `stderr` to standard error,
any other value names a file the lines are appended to, unset nothing.

| Variable | Build | What it does |
|---|---|---|
| `MANYTALK_OPEN_STUB=FILE` | every debug build (`debug_assertions`: `cargo build`, `cargo test`), no feature | `serve --open` and `mcp --open` (`--browser on` among them) launch no browser; the URL they would open is appended to the file, one line, created readable by its user alone, a link or anything but a regular file there refused; empty is unset. For the tests, which never open a browser; the shipped (release) binary has no such knob (slice WS-CC3, its review's m2) |
| `MANYTALK_SUPERVISED_IGNORES_STOP=1` | every debug build, no feature | A supervised child of `mcp` takes no stop from its parent's `stop` line and no death from the end of its pipe after it: it serves on, its health lines going, so that `tests/supervisor.rs` sees the supervisor kill it, idle, after `stop` and release the lock (slice WS-K63); a child nobody kills ends by itself two minutes after its pipe ended; any other value is unset |
| `MANYTALK_SUPERVISED_HOST_WORK=FILE` | every debug build, no feature | While the file is there, the host's own work in a supervised child — a unit's snapshot, the rewind's comparison, the poll of the sources — goes on, two minutes at most, so that `tests/supervisor.rs` holds a slice up for as long as it needs; empty is unset |
| `MANYTALK_TEST_SHARD_ABORT=N` | every debug build, no feature | The session of `test --jobs`' share N aborts once it reported its first test, so that `tests/test_cmd.rs` sees the run end with that session's status and name the tests it did not report (slice WS-K86); any other value is unset |
| `MANYTALK_TEST_STOP_AT_WRITE=N` | every debug build, no feature | `serve` or `mcp` ends with status 86 at the N-th point that its writes of source files pass, three for each: before the temporary file, before its rename, and after it. `tests/serve.rs` and `tests/journal.rs` see what that leaves; it is said on standard error |
| `MANYTALK_BARRIER_STATS` | `barrier-stats` | Report: one line `barrier-stats: <command line> key=value …` (`serve` reports when it stops cleanly) |
| `MANYTALK_LEVEL0_STATS` | `level0-stats` | Report: restricted Level 0's per-method table, tab-separated, with a `# totals:` line |
| `MANYTALK_LEVEL0_TRACE=FILE` | `level0-trace` | Appends the shared cells' accesses in projection order under the reference executor, for `tools/level0_diff.py trace` |
| `MANYTALK_LEVEL0_BOUND=FILE` | `level0-bound` | Appends the Level 0 levers' census, one JSON report; under a `--level0` form K row 6's no-record candidacies |
| `MANYTALK_LEVEL0_BOUND_TIMING=FILE` | `level0-bound` | Samples the time inside primitives and collections (ADR-029 A.3's `π`) |
| `MANYTALK_GC_LOG` | `gc-log` | Report: one record per collection, then one `gc-rule:` line per step of the heap rule with its inputs and choice (r̂, ĉ, B*, the floor, the budget; ADR-032 E.2; slice WS-FC5's probe), in the records' order: the k-th line is the k-th record's collection. The count-up's copies of its scratch heap have neither a record nor a line (their lines, `clock=off`, came among the others until slice WS-K41 left them out); a fixed heap (`--heap-fixed`) takes no rule step, so its collections have records and no line; under `MANYTALK_GC_NURSERY` a copy's `budget=` is the rule's own, not the knob's budget in force, which the record's `nursery_words=` and `threshold_after_words=` give |
| `MANYTALK_GC_WHATIF=1` | `gc-log` | Adds to each compaction's record the plan's chain without shadows (`chain_uncut=`) and WS-RC5's dense-prefix what-ifs, work the measured pause otherwise does not carry; any other value is off (ADR-034 A.4, B.6; slice WS-RC6) |
| `MANYTALK_GC_CENSUS` | `gc-census` | Report: the census's counts |
| `MANYTALK_INTERP_STATS` | `interp-stats` | Report: one JSON object a command — the interpreter's events by count, the bytecodes by opcode, the primitives by name, the send sites by degree, the barrier's checks |
| `MANYTALK_GC_NURSERY=SIZE` | `gc-log`, `gc-census` | Places the collections every B_Y = max(N_Y, U) words carved above the last copy's top: bytes, or with `K`, `M`, `G`; at least 64K; a malformed value stops the start (ADR-033 D.2) |
| `MANYTALK_COUNT_UP_SALT=<per mille>` | `count-up-knobs` | The share of the count-up's scratch graph's words in salt, 0 to 700 (D105) |
| `MANYTALK_COUNT_UP_KNEE_TIMES=<n>` | `count-up-knobs` | Counts the knee on n times its copy as built, 1 to 16 |
| `MANYTALK_COUNT_UP_REF_STRIDE=<k>` | `count-up-knobs` | Links the scratch's pages every k-th slot, a divisor of 64; refused beside a salt above 0 |
| `MANYTALK_COUNT_UP_NIL=1` | `count-up-knobs` | Gives the scratch heap a `nil` of its own |
| `MANYTALK_GC_PROBE=1` | `count-up-knobs` | The probe of more threads on the session's full collections over 64 MiB live (D108; not shipped, D109) |
| `MANYTALK_FROZEN_CENSUS=FILE` | `frozen-census` | Appends the frozen code region's census: the rule's selection at the load, then one line a collection with the selected words still live and those found dead (ADR-033 stage C, G.6); followed through the base's collections, at `--gc-frozen-code off` |
| `MANYTALK_FROZEN_REPORT` | `frozen-knobs` | Report: the frozen region's words, objects, outward slots, the region's own cost at the load (`form_ns`) and the whole load's time (`load_ns`), the outward list's traces and their time, under `frozen-verify` the region's garbage, and since slice WS-FC3 its reservation and re-forms (the words reclaimed, folded and cut, the last one's phases); `frozen: no region` at `--gc-frozen-code off` (ADR-033 H.2, H.9) |
| `MANYTALK_FROZEN_REFORM=N` | `frozen-knobs` | A re-form of the frozen region (ADR-033 G.7, H.9) at every N-th collection beside the shipped triggers, for GC stress and C.4's determinism with re-forms (slice WS-FC3); a value that is no whole number stops the start |
| `MANYTALK_FROZEN_ROOM=WORDS` | `frozen-knobs` | The most words a re-form's fold-in takes, below the reservation's room, so that a test meets H.9's cut — what fits folded, the rest counted (`cut_words`) and left in the semispace; a value that is no whole number stops the start |
| `MANYTALK_FROZEN_MARK=every` | `frozen-verify` | The region's garbage counted at every collection, not only requested ones |
| `MANYTALK_FROZEN_DEFECT` | `frozen-verify` | A seeded defect, `store`, `outward`, `ids` or `symbols` (G.8), since slice WS-FC3 the re-form's `fold-tag`, `fold-forward`, `fold-outward`, `fold-symbols`, `reform-map`, `reform-ids` or `reform-slide` (H.9), since slice WS-K87 the kept bitmaps' `cached-word`, `cached-header`, `cached-outward`, `cached-two-parts` or `cached-header-outward` (G.8: a corruption made after the region verifier kept its bitmaps, at the first check that finds them kept; `cached-two-parts` writes the two words it changed to the standard error), which the region verifier or the heap verifier must catch (with `--gc-frozen-code on`) |
| `MANYTALK_SLIDE_ORACLE=1` | `heap-verify` | Every full and requested collection compacts by the layout oracle, but under `--gc-compact never`, where it copies (ADR-034 E.4) |
| `MANYTALK_RESHAPE_STRESS=N` | `reshape-stress` | Every N-th quantum of the session begins with the event of a changed class layout (§28.3): a few classes, picked at random from the seed N, have their variables put into another order, and get some that no program sees; unset, none |
| `MANYTALK_RESHAPE_STRESS_MODE` | `reshape-stress` | `order`, only the order of the variables changes; `size`, only hidden variables come and go; unset, both; any other value ends the process |
| `MANYTALK_RESHAPE_STRESS_CONTROL` | `reshape-stress` | The same events without a change of any layout: `discard`, every open transaction begins again, as after a change; `epoch`, only the code epoch moves, as after a saved method; any other value ends the process |
| `MANYTALK_RESHAPE_STRESS_REPORT` | `reshape-stress` | On standard error as a session ends: how many events there were and what they changed; `all`, each event as it happens too |
| `MANYTALK_PLACEMENT_REPORT` | `placement` | Report: one line `placement: key=value … -- <command line>` |
| `MT_PLACEMENT` | `placement` | `shift=00,offset=none,pad=0000`: moves the image's base, the semispaces and the executors' stacks (ADR-025 H.4, H.5); malformed options fail the run |
| `MT_CACHE_SIMS=on` | `placement` | Feeds every method-cache lookup to simulations of ADR-026 B.5's candidate caches |
| `MANYTALK_COMPACT_REGION_WORDS` | `compact-regions` | Read when the binary is **compiled**: the compaction's region size, a power of two from 512 to 8 192 words, 2 048 when unset |
| `MANYTALK_WORKER_GROUPS` | `worker-groups`, Windows | The rule the parallel executor's workers are given their processor groups by: `processors` (past one group's processors: 127 spread), `cores` (past one group's cores: 63 spread) or `none` (Windows' own at any count, as unset and in a shipped build, D123); a line `worker-groups: …` on standard error reports the assignment; another value is reported and ignored |

A malformed count-up knob stops the start too. The count-up knobs are read for every plan the
count-up makes.

### Read by the Rust tests, not by `manytalk`

| Variable | Read by |
|---|---|
| `MANYTALK_PHARO_SOURCES=<file>` | `mt-syntax`'s and `mt-compiler`'s Pharo source tests (skipped without it) |
| `MANYTALK_CONVERTED_SCRATCH=<dir>` | `mt-compiler`'s Pharo source test: where it keeps the converted methods |
| `MANYTALK_UPDATE_GOLDEN` | `mt-compiler`'s golden test: rewrites the golden disassembly file |

[development.md](../maintain/development.md#commands) has their commands; the tests' own `MT_*` knobs are
listed there too.

## 5. Measuring and test builds

`manytalk`'s Cargo features build binaries that are never shipped (`cargo build --release -p
manytalk --features <name>`; [development.md](../maintain/development.md#commands) has each build's command
and what it measures). The default build compiles none of them.

| Feature | Kind | What it adds to the command line | Reference |
|---|---|---|---|
| `fault-injection` | development | `RuntimeFaultInjection failAt:class:operation:nth:during:` installs a governor; elsewhere it answers `#notAvailable` | ADR-011 G |
| `barrier-stats` | measuring | `MANYTALK_BARRIER_STATS` | ADR-021 E.4 a |
| `level0-stats` | measuring | `MANYTALK_LEVEL0_STATS` | ADR-022's notes of slice L1.5 |
| `level0-trace` | measuring | `MANYTALK_LEVEL0_TRACE`; under the parallel executor nothing is recorded | ADR-028 K.2 |
| `level0-bound` | measuring | `MANYTALK_LEVEL0_BOUND`, `MANYTALK_LEVEL0_BOUND_TIMING` | ADR-029 A.2 to A.4, A.7 |
| `gc-log` | measuring | `MANYTALK_GC_LOG`, `MANYTALK_GC_NURSERY` | ADR-031 I.1, J.1; ADR-033 D.2 |
| `gc-census` | measuring | `MANYTALK_GC_CENSUS`, `MANYTALK_GC_NURSERY` | ADR-031 I.2, J.3 |
| `interp-stats` | measuring | `MANYTALK_INTERP_STATS` | The engine plan's J0 (D163) |
| `compact-regions` | measuring | The region size from `MANYTALK_COMPACT_REGION_WORDS` at compile time | ADR-034 E.2 |
| `count-up-knobs` | measuring | `MANYTALK_COUNT_UP_SALT`, `MANYTALK_COUNT_UP_KNEE_TIMES`, `MANYTALK_COUNT_UP_REF_STRIDE`, `MANYTALK_COUNT_UP_NIL`, `MANYTALK_GC_PROBE`; `RuntimeDiagnostics copyThreads` gains a thirteenth field (the twelfth before slice WS-LS2) | ADR-032 D.4, D.5; D105, D108 |
| `placement` | measuring | `MT_PLACEMENT`, `MANYTALK_PLACEMENT_REPORT`, `MT_CACHE_SIMS` | ADR-025 H.4, H.5; ADR-026 B.5 |
| `timer-period` | measuring, Windows | Nothing to give: a 1 ms system timer for the process's life; changes nothing elsewhere | ADR-025 V3 |
| `zeroed-semispaces` | measuring, Windows | Nothing to give: the zeroed semispaces always (the option `--zeroed-semispaces` asks for them per run), and with the region formed the frozen code region's whole reservation as a zeroed allocation, at least 64 MiB committed at once (slice WS-FC2), where the shipped build commits the region's words alone; changes nothing elsewhere | ADR-025 V4 |
| `worker-groups` | measuring, Windows | `MANYTALK_WORKER_GROUPS`: the workers' processor groups by a rule of the reading's, the only build that sets them (D123); changes nothing elsewhere | ADR-024 (the workers' groups) |
| `idle-events-only` | test | Nothing to give: an idle worker of the parallel executor sleeps until an event wakes it, without looking every 2 ms first, and for ten minutes where it is a second otherwise, so that a wake that is lost shows as a hang | ADR-011 (an idle worker sleeps until it is woken) |
| `copier-oracle` | test | `--gc-threads 0` and `MANYTALK_GC_THREADS=0`: every collection, the save and the load copied by the serial copy, the collector's oracle | ADR-032 A.2, G.4 |
| `heap-verify` | test | `MANYTALK_SLIDE_ORACLE=1`; the heap verifier after every collection, a fault a panic naming it | ADR-034 E.4, ADR-033 D.4 |
| `reshape-stress` | test | With `heap-verify`: `MANYTALK_RESHAPE_STRESS`, the layout stress, under which the image's tests must pass, and its `_MODE`, `_CONTROL` and `_REPORT` ([development.md](../maintain/development.md)) | ADR-021, the amendment of 2027-01-01 |
| `barrier-verify` | test | Nothing to give: each collection checks that no oop slot changed without the store site; one line on standard error as the command returns | ADR-033 B.8 |
| `frozen-census` | measuring | `MANYTALK_FROZEN_CENSUS`; nothing on Windows | ADR-033 stage C, G.6, H.2 |
| `frozen-knobs` | measuring | `MANYTALK_FROZEN_REPORT`, `MANYTALK_FROZEN_REFORM`, `MANYTALK_FROZEN_ROOM`; nothing on Windows. The region itself is the shipped binary's since slice WS-FC1 (`--gc-frozen-code`): the prototype's feature `frozen` and its variable that kept one space are retired | ADR-033 stage C, H.2, H.3 |
| `frozen-verify` | test | With `frozen-knobs` and `heap-verify`: the region verifier after every collection where `--gc-frozen-code on` formed the region, its exit line on standard error as the command returns (what it checked, or `nothing checked` at `off`); `MANYTALK_FROZEN_MARK`, `MANYTALK_FROZEN_DEFECT`; nothing on Windows | ADR-033 stage C, G.8 |

## 6. Exit statuses

| Status | When |
|---|---|
| 0 | Success; `help`; `serve` or `mcp` stopped cleanly |
| 1 | The command ran and failed: compile errors, a mismatch, a fixpoint difference, an unreadable or missing image, an unhandled exception, a deadlock, the step budget, a failing or erroring test, lint findings, heap exhaustion; `mcp`'s project lock held by another `manytalk mcp`, or a stop the image did not finish in time; `mcp` or `serve --project --mcp` after three restarts of their image within ten minutes (slice WS-RJ2) |
| 2 | A usage error — since slice WS-K25 also an option that would change nothing: a runtime option given to a command that opens no session, `--seeds` or `--timeout` given to a command other than `test`, `-o` without `--coverage` ([section 2](#2-the-runtime-options)); an image with no entry point, or a project without `#run` (`run` without `--eval`); a command not implemented yet (`pack`); `--coverage` without `-o`; a heap size the image or the system refuses |
| 141 | The reader of standard output or standard error went away before the command finished printing (`manytalk inspect <image> \| head`; slice WS-K7): what a shell reports for a process `SIGPIPE` stopped, nothing printed, on Windows too. Never `mcp`'s: its standard output's reader going away is a stop, exit 0, and its standard error ends nothing ([`mcp`](#mcp)) |

A **usage error** found by the parser prints `manytalk: <message>`, an empty line and the general
help on standard error, then exits 2 — among them, since slice WS-K25, every option that would
change nothing, named as given with where it applies ([section 2](#2-the-runtime-options)):

```
$ manytalk run --workers 0 --eval '3 + 4'
manytalk: `0` is not a worker count between 1 and 4096

manytalk — a parallel Smalltalk (ManyTalk 0.11: …
```

Usage errors found when the image is opened (a heap size below what the image needs, or more than
the system grants) print the message alone. A panic, in whichever worker thread, ends the process with Rust's status 101 — a
measuring build's malformed knob, a fault the test builds' verifier finds —, or, where compiled code called what panicked, aborts it
after the same message (`SIGABRT`, 134 in a shell), since a panic can't pass through compiled code. And a fault inside a
collection's copy, its work between rounds or a compaction aborts it (ADR-032 A.3, E.3; ADR-034
A.9), as `barrier-verify` does on a store that bypassed the site (`SIGABRT`, 134 in a shell).

## 7. Diagnostics from inside the image

What a session runs with, read from inside it (`corpus/System/RuntimeDiagnostics.class.st`; §31):

- `RuntimeDiagnostics workers` — the executor (`#reference` or `#parallel`), the worker threads
  and the pools (`#secondary` under `--secondary-pool`);
- `RuntimeDiagnostics actorCounts` — the actor table's capacity (`--ledger-actors`);
- `RuntimeDiagnostics speculationWindow` — `--speculation-window`;
- `RuntimeDiagnostics methodCache` (slice WS-M2) — the sets in force of the method cache of the
  worker that asks, whether `--method-cache-sets` fixed them, and the methods the image holds
  ([the method cache](#the-method-cache));
- `RuntimeDiagnostics levelZeroMode` — `#disabled`, `#restricted` or `#broad`, and
  `StagedConformance current levelZero` with it; `RuntimeDiagnostics levelZero` the attempts'
  counts;
- `RuntimeDiagnostics copyThreads` — the knee, V₀, the placement, the count-up's time, why it ended
  (`#knee`, `#cores`, `#budget`, `#noBreakEven`, `#oneCore`, `#refused`, `#memory`) and its steps,
  the threads the last collection copied with, and since slice WS-LS2 the job slot's refused claims
  (jobs that found it holding another heap's and ran without helpers)
  ([the count-up](../understand/architecture/heap-and-collector.md#the-count-up), with a reading explained);
- `RuntimeDiagnostics compactions` — the compactions and the `--gc-compact` setting in force;
- `RuntimeDiagnostics collections` — the collections' count and pauses;
- `RuntimeDiagnostics transferStops` — how often a transfer has made everything stand still to find out who holds something of its
  unit, and the longest time it took, in microseconds ([weak references](language.md#weak-references));
- `RuntimeDiagnostics lowSpace` (slice WS-LS1) — the heap's low-space level (`#normal`, `#low`,
  `#critical`), its signals, episodes and entries into critical, the last collection's live words,
  bound and room, the episode's least room and age, the critical row's length, the processes
  waiting for a signal, the level changes and the collections that entered each level
  ([low space](#the-heap));
- `RuntimeDiagnostics idleTrigger` (slice WS-K92) — the idle trigger's counts: on or off, its
  collections and the waits on them, the backstop's, the gaps it declined and the decisions put
  off, the last and the longest idle collection's predicted pause and pause in microseconds
  ([the idle trigger](#the-idle-trigger));
- `RuntimeDiagnostics heap` (slice WS-E10.2) — the ceiling (`--heap-limit`) or the fixed heap
  (`--heap-fixed`), the threshold, the carved and touched words, the last pause, the session's wall
  time, the copy threads and V₀ in force and `auto`'s switch; `RuntimeDiagnostics seed` — `--seed`;
- `RuntimeDiagnostics frozenCode` (slice WS-FC1) — `--gc-frozen-code`'s region: `#on` or `#off`,
  its words, objects and outward slots, the milliseconds the region itself cost the load (the
  rule's walk, the layout, the outward list, its IDs) and those the whole image load took, at
  either setting, and since slice WS-FC3 its re-forms — how many ran and were declined, the words
  reclaimed and folded, the last one's pause by phase (`collections`, `heap` and `compactions`
  count the semispaces alone); `RuntimeDiagnostics collectCodeGarbage` (slice WS-FC3) re-forms it
  ([the frozen code region](#the-frozen-code-region)).

Two of the options change while the session runs: `RuntimeDiagnostics copyThreads: N`
(`--gc-threads`) and `compactionSetting: aSymbol` (`--gc-compact`), each answering what it
replaced, from the next collection on ([the copy threads](#the-copy-threads),
[compaction](#compaction)). The web tools' System reporter shows all of it and sets both
([web-tools.md](web-tools.md)).

These are implementation observations: no decision of an application meant to have reference
semantics may depend on them (§21.6).

## 8. Keeping this page current

**The rule** (the administrator, 2026-11-19; [development.md](../maintain/development.md#conventions)): a
change that adds, removes or changes a `manytalk` command, an option, an environment variable the
binary reads, or a measuring feature's command-line effect updates this page in the same change.

**The check**, `python3 -I tools/cli_doc_check.py` (standard library only; `scripts/check.sh` runs
it in lane P beside `docs_check.py`), reads the sources and this page:

- every option literal the parser matches (`"--…"` and `"-…"` in the match arms of
  `crates/manytalk/src/*.rs`), every command word (`COMMANDS` and the arms of `cli::parse`), every
  `MANYTALK_*` name read through `env::var`, `env::var_os` or `option_env!` anywhere in `crates/`
  (a constant's name resolved to its string), every name the binary's crate reads so, and every
  feature of `crates/manytalk/Cargo.toml` must appear here in a code span;
- every option this page names in a code span of its own or in a `manytalk …` span, and every
  `MANYTALK_*` name it names anywhere, must still be in the sources.

Its allow-list, in the tool, names the spellings this page shows as refused (`--level-0`,
`--level0=wide`).
