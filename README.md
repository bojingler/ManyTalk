# ManyTalk

ManyTalk is a parallel Smalltalk: several CPU cores execute Smalltalk `Process` instances
simultaneously inside one image. Images are headless: each serves its own browser-based tools and
an MCP server through which Claude Code develops applications in the live image. ManyTalk runs on
macOS on Apple Silicon and on Windows 11 on x86_64, as a VM with its image and the Smalltalk corpus
the image is built from.

If you are interested in the motivation and history of the project, please visit [Background and Technical Overview](docs/history.md)

The language is defined by a normative semantic contract, the
[Foundation Specification](spec/foundation_specification.md), completed by the
[Companion](spec/companion.md). The specification is the contract; the implementation tracks its
coverage in a conformance matrix.

## Status

**ManyTalk 0.10.2** (2026-12-28) is the current release, for macOS on Apple Silicon and Windows 11
on x86_64. It repairs faults that 0.10.1 and 0.10.0 have, by which a recursion without an end or a number
that is too large ends the whole program, so whoever runs one of them should update; the images stay as they
are, and a process's stack has [a limit now](CHANGELOG.md). Coming from 0.9,
read [what to change in a program](CHANGELOG.md), since some rules give another result without an error, and
rebuild your images with `manytalk build`: the image format is 3, and an older image is refused, not
converted ([below](#the-release-archive)).

ManyTalk implements the reference language, stages 1 to 6 of the specification, under both
executors, and compiles to machine code under the parallel executor (`--parallel`, `--workers N`),
where a baseline JIT is on by default (`--jit off` the opt-out); the reference executor, every
command's default, stays interpreted. Implicit speculation (Level 0) is an experiment behind
`--level0` and `--level0=broad`, off by default; so is a process-local young space behind
`--low-latency`, in which each process collects its short-lived objects without stopping the
others ([ADR-037](docs/adr/ADR-037-process-local-young-space.md)). ManyTalk does not claim full
conformance: the [staged-conformance
statement](docs/conformance.md#the-staged-conformance-statement-of-manytalk-010) lists what it leaves
out, and what the specification requires and it does not meet yet.

**TESSERA**, an extension of ManyTalk, is for objects that several machines keep together: nothing is lost
with one of them, and a request runs at most once, however often it is sent. It is an experiment, new and run
in tests only, and not in the download. [tessera/README.md](tessera/README.md) in the repository tells how to
install and use it.

| Release | Date | What it brought |
|---|---|---|
| 0.1 | 2026-10-28 | The reference language (M0 to M7): processes on many cores over one heap, actors, structured execution, transactions, the in-image compiler and the browser |
| 0.2 | 2026-11-02 | Windows; restricted Level 0 behind `--level0` (M8); weak references |
| 0.2.1, 0.2.2 | 2026-11-06, 2026-11-07 | The platform levers: a faster release build; Windows' timer and heap access |
| 0.3 | 2026-11-10 | Broader Level 0 behind `--level0=broad` (M9) |
| 0.4 | 2026-11-17 | The parallel copying collector |
| 0.5 | 2026-11-21 | Sliding compaction; application projects |
| 0.6 | 2026-11-26 | The frozen code region; the MCP commands as a preview |
| 0.7 | 2026-11-29 | [Claude Code with a running image](docs/claude-code.md), the MCP commands released |
| 0.8 | 2026-12-07 | A baseline JIT under the parallel executor ([ADR-036](docs/adr/ADR-036-jit.md)) |
| 0.8.1 | 2026-12-09 | The kernel library's first round (`ScaledDecimal`, `Bag`, `SortedCollection`, `Random`, `Point`); the size audit's fixes |
| 0.8.2 | 2026-12-18 | A process-local young space behind `--low-latency`; the idle trigger; builds and loads at application size |
| 0.9 | 2026-12-23 | Large images: the symbol table and the method dictionaries hashed (image format 2, [ADR-038](docs/adr/ADR-038-symbol-interning.md), [ADR-039](docs/adr/ADR-039-method-cache-and-hashed-method-dictionaries.md)); a low-space signal |
| 0.9.1 | 2026-12-23 | Cleanups run whole and a cancelled process stays cancelled; time limits answer beside a cleanup that never ends; rare memory defects of earlier releases fixed |
| 0.9.2 | 2026-12-24 | Regions refuse allocation once sealed or handed over; a transaction stays consistent when a borrow returns; comparing deep or shared values neither crashes nor stalls |
| 0.9.3 | 2026-12-25 | A `^` in a nested block of a parallel task signals an error instead of ending the task as succeeded; shared storage lent on returns to its lender alone; waiting accesses are woken and keep their turn |
| 0.10 | 2026-12-27 | The new Foundation Specification, as a draft: restarts and answer plans, supervised children, a task scope that its owner cancels; stricter rules for transactions, cleanups and cancellations ([ADR-040](docs/adr/ADR-040-restarts-and-their-transfers.md), [ADR-041](docs/adr/ADR-041-restart-offers.md)); image format 3 |
| 0.10.1 | 2026-12-28 | Repairs of 0.10.0: nothing of an unfinished transaction or of another process gets out by a name or a restart; a method's name may begin with any letter; very large projects start |
| 0.10.2 | 2026-12-28 | Repairs of 0.10.1: a result too large for the heap is an error of the process that asks for it, and no longer the end of the program |

Each release's changes and known limits are in the [CHANGELOG](CHANGELOG.md), what comes next is in
the [roadmap](docs/roadmap.md), the administrator's decisions are in
[docs/decisions.md](docs/decisions.md), and the performance readings are in
`crates/mt-conformance/benches/RESULTS.md`.

## What is different

- **Ownership-controlled storage.** Possession of a reference and authority to access it are
  separate; every protected access is checked against the current logical process.
- **Four levels of parallelism.** Processes run on many cores over one heap. Levels 1 to 3 are
  explicit, each with its own semantics; Level 0 is an optimisation that must not change a
  program's answer.
  - **Level 0, implicit:** ordered speculation runs parts of an ordinary sequential program ahead
    on other cores and keeps only what the sequential run would have produced. Since 0.2 its
    restricted form (speculative pure prefetch) is behind `--level0`, since 0.3 its broader form
    (the continuation run on as a chain of segments) behind `--level0=broad`; both are
    experiments, off by default.
  - **Level 1, futures:** `[ … ] future` runs a block as an independent child process and answers
    a `Future`, whose `value` answers the result or signals the failure again, as often as asked.
    `Task execute:` adds the controls: cancellation and priority.
  - **Level 2, structured:** the children `scope fork:` makes in `TaskScope run: [ :scope | … ]`
    cannot outlive the scope, which answers only after all of them have settled; a child's failure
    cancels its siblings. `parallelCollect:`, `parallelDo:`, `parallelReduce:initial:` and
    `parallelSort` run each element as such a child and answer in input order.
  - **Level 3, actors:** `Actor spawn:` creates an actor that owns its state and runs one message
    at a time from a bounded mailbox; `send:` is one-way, `request:` answers a `Task` for the
    reply.
- **Values and identities.** `Object` splits into `ValueObject` and `IdentityObject`; value
  equality and hashing are runtime-protected, not application methods.
- **Transactions with execution-state rollback** and safe failure export across abort
  boundaries.
- **Errors offer ways to go on.** Code can offer restarts around an error, and whoever handles the
  error chooses one: within a process, out of a transaction, or between a child process and the one
  that made it. A supervised child waits at its error for the choice, and an answer plan makes it in
  advance. Across a boundary the choice travels as data; neither side reaches into the other's
  execution ([ADR-040](docs/adr/ADR-040-restarts-and-their-transfers.md),
  [ADR-041](docs/adr/ADR-041-restart-offers.md)).
- **What is ending, ends.** Once a failure or a cancellation is ending a transaction, a task scope
  or a process, a `^` in its cleanup code does not undo that. A transaction that is lost says so.
- **Immutable by default.** Temporaries are assign-once bindings unless declared `var`,
  class-side state is sealed after its class's initialisation, and every capture or authority plan
  is one explicit value passed with `under:` — what crosses a process boundary, and who may change
  shared state, is visible in the source (ADR-012 to ADR-014, accepted and
  implemented 2026-10-17).
- **A parallel copying collector that compacts where memory is tight and leaves the code in
  place.** Collections stop the world for a copy that the stopped workers and the heap's own copy
  threads make together, their number counted up on the machine at every start (since 0.4;
  ADR-032), and where a copy would not fit under the heap's ceiling the heap is compacted in place
  instead, so that a ceiling holds a live set up to about 98 % of itself (since 0.5; ADR-034); the
  image's code lies in a region no collection copies or traces (since 0.6; ADR-033's stage C);
  under the seeded reference executor a collection falls at the same point of a run at any thread
  count, so a seed repeats. A served image collects once when it has been quiet for a while, so
  that the next request does not meet the stop (since 0.8.2; ADR-032 E.10).
- **Headless by default.** The image serves its own browser-based tools and, since 0.7 (a preview
  in 0.6), an MCP server through which Claude Code works in the live image beside you (ADR-035).

## Quickstart

From a checkout, on macOS on Apple Silicon or Windows 11 on x86_64, with the stable Rust toolchain
`rust-toolchain.toml` names (`rustup` installs it; on Windows with Visual Studio's C++ build
tools) and Python 3. Every line's expected effect stands beside it; the block is what
`scripts/quickstart-check.sh` runs line by line on a fresh clone (ADR-021 G.5), so it is kept
true. On Windows it runs as written in PowerShell and in Git Bash — `target/release/manytalk` is
`manytalk.exe` there —, not in `cmd.exe`, whose quotes are double (ADR-024 B.9).

```sh
cargo build --release                                           # the VM, target/release/manytalk: cargo downloads the trust suite's crates from crates.io the first time (about 5 MB, ADR-007); seconds to minutes
target/release/manytalk build corpus -o build/kernel.mtimage    # compile the corpus into an image: "… 0 errors, 0 warnings", "boot: Smalltalk bootstrap done", under a second
target/release/manytalk run --eval '3 + 4'                      # evaluate an expression in that image: prints 7
target/release/manytalk run --eval '([ 3 + 4 ] future) value'   # spawn an independent child and await its result (the seeded reference scheduler): prints 7
target/release/manytalk inspect build/kernel.mtimage            # describe the image: versions, segments, classes, primitives, the idle actors it carries
target/release/manytalk verify corpus build/kernel.mtimage      # prove the image matches the sources: "ok: build/kernel.mtimage matches corpus"
target/release/manytalk test                                    # the image's SUnit suite, one process per test under the reference executor: every test passes or is skipped, none fails; about two minutes
target/release/manytalk test --parallel                         # the same suite on cores − 1 worker threads over one shared heap: the same counts
target/release/manytalk serve                                   # serve the browser tools on 127.0.0.1 and print their URL; type stop to stop
```

`manytalk test --jobs 8` runs the same suite in eight sessions side by side, each a process of its
own: the same counts and results file, the lines in the order the tests end, the transcript in the
sessions' order ([the CLI reference](docs/cli.md)).

Open the printed URL (it carries the per-launch session token), or start the server with
`target/release/manytalk serve --open` to have the default browser open it. The page opens on the
system browser of the live image, which edits it too — save a method, define a package or a class,
change a class's header (classified before it is saved; a descriptor-changing header becomes a new
version of the class), export the Tonel text —, with the workspace, the transcript, the processes
tool, the region and lease inspector and the object inspector behind the other menu items; the
edits live in the running image unless `serve --sources-dir corpus/` writes them back to the Tonel
files ([Getting started](docs/getting-started.md), section 7). A reload keeps the tab's session: an
evaluation still running answers afterwards, and the workspace's text and the browser's selection
come back. `run`, `test` and `serve` take `--level0` to run restricted Level 0 and
`--level0=broad` to run broader Level 0, each off by default, and `--gc-threads`, `--heap-limit`,
`--heap-fixed`, `--gc-compact`, `--gc-frozen-code` and `--gc-idle` for the collector ([Getting
started](docs/getting-started.md), sections 11 to 13); every command takes `--project <dir>` for an
application project of your own (section 7), and `manytalk mcp --project <dir>` serves its image to
Claude Code ([Developing applications with Claude Code](docs/claude-code.md)); [the command
line](docs/cli.md) lists every command, option and environment variable.
`scripts/check.sh` runs the build, test, lint and documentation gates.

## The release archive

ManyTalk 0.10 for macOS on Apple Silicon also comes as `manytalk-0.10.2-macos-arm64.tar.gz`, built by
`scripts/package.sh` with its SHA-256 beside it and attached to the repository's release `v0.10.2`
(ADR-021 G.1): the `manytalk` binary, a `kernel.mtimage` built from the `corpus/` it also carries,
this documentation and, since 0.7, the third-party notice — no installer, nothing to build.

**Coming from 0.9, rebuild your images.** 0.10 reads image format 3 (runtime layout 14), where 0.9
wrote format 2 and 0.1 to 0.8 format 1. Every command refuses an older image and names the
remedy; none converts it, since the sources can always rebuild it (the administrator's decision
D201). Rebuild an image you keep with `manytalk build`, or `manytalk build --project <dir>` for an
application's. A checkout's `build/kernel.mtimage` counts too: in that directory it takes precedence
over the archive's image, so rebuild it or remove it. The commands with `--project` build the
project's image afresh at every start and need nothing. A build of `main` reads image format 4
(runtime layout 16) and refuses an image of 0.10 in the same way.

```sh
shasum -a 256 -c manytalk-0.10.2-macos-arm64.tar.gz.sha256   # "manytalk-0.10.2-macos-arm64.tar.gz: OK"
tar xzf manytalk-0.10.2-macos-arm64.tar.gz                   # unpacks into manytalk-0.10.2-macos-arm64/
cd manytalk-0.10.2-macos-arm64
xattr -dr com.apple.quarantine .                            # only if a browser downloaded the archive: see the Gatekeeper note
./manytalk --version                                        # manytalk 0.10.2 (image format 3, bytecode 2, runtime layout 14)
./manytalk run --eval '3 + 4'                               # 7 — the image is found next to the executable, no --image needed
./manytalk verify corpus kernel.mtimage                     # "ok: kernel.mtimage matches corpus": the image was built from these sources
./manytalk serve                                            # the browser tools, as above
```

**Gatekeeper.** The archive is unsigned and not notarised (the administrator's decision D37,
question 15). A copy that a browser downloaded carries macOS's quarantine attribute, and Gatekeeper
then refuses to run `manytalk` ("cannot be opened because the developer cannot be verified" or
"Apple could not verify …"). Either remove the attribute from the unpacked directory after checking
the digest — `xattr -dr com.apple.quarantine manytalk-0.10.2-macos-arm64`, the line above — or, after
the first refusal, allow it under System Settings › Privacy & Security ("Open Anyway") and run the
command again. A copy fetched with `curl` or `git`, or built from source as above, carries no
quarantine attribute.

For Windows 11 on x86_64 it comes as `manytalk-0.10.2-windows-x86_64.zip`, built by the same
script on Windows with the same contents (`manytalk.exe` in place of `manytalk`) and its SHA-256
beside it (ADR-024 E.1). The executable needs no Visual C++ Redistributable. In PowerShell:

```powershell
(Get-FileHash .\manytalk-0.10.2-windows-x86_64.zip -Algorithm SHA256).Hash -eq (Get-Content .\manytalk-0.10.2-windows-x86_64.zip.sha256).Split(' ')[0]   # True
Unblock-File .\manytalk-0.10.2-windows-x86_64.zip                           # only if a browser downloaded the archive: see the SmartScreen note
Expand-Archive .\manytalk-0.10.2-windows-x86_64.zip -DestinationPath .      # unpacks into manytalk-0.10.2-windows-x86_64\
cd manytalk-0.10.2-windows-x86_64
.\manytalk.exe --version                                                   # manytalk 0.10.2 (image format 3, bytecode 2, runtime layout 14)
.\manytalk.exe run --eval '3 + 4'                                          # 7
.\manytalk.exe verify corpus kernel.mtimage                                # "ok: kernel.mtimage matches corpus"
.\manytalk.exe serve                                                       # the browser tools, as above; type stop to stop
```

**SmartScreen.** The archive is unsigned too (the administrator's decision D52). A browser marks a
file it downloaded, and Windows' own extraction passes the mark on to what it unpacks: started from
Explorer, SmartScreen may then say "Windows protected your PC" (More info, then Run anyway).
`Unblock-File` on the zip after checking its digest, the line above, removes the mark before the
extraction. With Smart App Control on, which a fresh installation of Windows 11 may have, Windows
refuses an unsigned program it does not know outright: the archive may then not run at all, and
the one way out is to turn Smart App Control off, which Windows may not let you turn back on
without reinstalling it (ADR-024 E.2).

`manytalk run`, `test` and `serve` find the image in this order: `--image`, `$MANYTALK_IMAGE`,
`build/kernel.mtimage` in the working directory, then `kernel.mtimage` next to the executable;
with none of them they build one into `build/kernel.mtimage` from `corpus/` in the working
directory or next to the executable. So `./manytalk` works from the unpacked directory and through
a symlink into your `PATH`, and a checkout's `build/kernel.mtimage` still wins inside the
repository. Since 0.6 the archive also carries `claude-code/`, the marketplace of the Claude Code
plugin `manytalk`, which the guide installs from the unpacked directory, kept in a
stable place with `manytalk` linked into your `PATH`
([Developing applications with Claude Code](docs/claude-code.md#31-manytalk-in-a-stable-place)).
An image is code — see [SECURITY.md](SECURITY.md) before running `manytalk` in a directory you do
not trust.

## Documentation

- [Getting started](docs/getting-started.md) — from a checkout or the archive to the image, the
  browser tools and editing in the browser, futures, structured concurrency, transactions,
  restricted and broader Level 0 and the collector
- [Web tools](docs/web-tools.md) — the system browser and its editing half, the workspace,
  transcript, processes tool, region and lease inspector and object inspector: URL and token flow,
  protocol ops, security headers, a durable session of two processes per tab, writing the sources
  with `--sources-dir`
- [The command line](docs/cli.md) — every `manytalk` command, option and environment variable,
  with its default and the decision behind it
- [Developing applications with Claude Code](docs/claude-code.md) — the guide (since 0.7; a preview
  in 0.6): Claude Code in a live image of an application project through the plugin `manytalk`
  in `claude-code/` — setup on macOS and Windows, attaching to a running image, the workflow, the
  tools, security and permissions, troubleshooting, recovery —, and the plugin's check and evals
- [Development guide](docs/development.md) — build, test, repository map, work streams
- [Architecture](docs/architecture.md) — load-bearing layouts, kept consistent with the ADRs: an
  index of ten parts in `docs/architecture/`, the heap and the collector
  ([part 5](docs/architecture/heap-and-collector.md)) among them; each part names its modules and
  is updated with them (D194)
- [Architecture decision records](docs/adr/README.md)
- [Roadmap](docs/roadmap.md) — where things stand, what comes next and in which order, what is
  done
- [Decisions](docs/decisions.md) — the administrator's decisions, which the records cite by number
- [Conformance](docs/conformance.md) — how the specification is turned into tests; the
  staged-conformance statement of ManyTalk 0.10, the stage-7 and stage-8 gates and the release
  gate with the collector's checks
- [TESSERA's specification](spec/TESSERA_foundation_specification.md) and
  [its design record](docs/adr/ADR-T01-tessera-remote-objects.md) — remote objects, an extension of
  ManyTalk. A release archive holds these documents, and its `manytalk` the parts under the hood; the
  extension itself is not in the archive but in ManyTalk's repository on GitHub, in the directory
  `tessera/` under the release's tag
- [Programming-model examples](docs/programming-model/README.md) — the §33.6 examples, each an
  executable class with its narrative
- [Compatibility plan](docs/compatibility-plan.md) — classic behaviour the kernel deliberately
  lacks, and the deferred bridges
- [Library audit](docs/library-audit.md) — the corpus against ANSI's protocols and the everyday
  Pharo and VisualWorks selectors, and round L's scope
- [Size-sensitivity audit](docs/size-sensitivity-audit.md) — where the corpus's size and layout
  change what runs, the headroom of every limit and table at Pharo size and at application size,
  and the size sweep
- [Engine plan](docs/engine-plan.md) — the concurrent collector and the JIT compiler: what is on
  record, what they must honour and in which order they come
- [Glossary](docs/glossary.md) — the specification's vocabulary and ManyTalk's
- [Contributing](CONTRIBUTING.md), [Security](SECURITY.md), [Changelog](CHANGELOG.md)
- [Third-party notices](THIRD-PARTY-NOTICES.txt) — the licences and copyright notices of the Rust
  standard library, the crates built into it and core's Unicode data, which the `manytalk`
  executable contains, for macOS arm64 and Windows x86_64 (beside [LICENSE](LICENSE); D161)

## License

MIT; see [LICENSE](LICENSE). Beside it, [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) holds
the licences and copyright notices of the Rust standard library, the crates built into it, core's
Unicode data and the crates.io crates of the trust suite, which the `manytalk` executable contains,
for both release targets (the administrator's decision D161); from 0.7.0 on, each release archive
carries the same file beside its `LICENSE` for its own target (D154). The trust suite's crates are a
closed list ([ADR-007](docs/adr/ADR-007-rust-dependency-policy.md)); every other third-party crate in
`Cargo.lock` serves the conformance tests and benches alone and is never shipped.
