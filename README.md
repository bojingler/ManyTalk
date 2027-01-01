# ManyTalk

[![checks](https://github.com/bojingler/ManyTalk/actions/workflows/checks.yml/badge.svg?branch=main)](https://github.com/bojingler/ManyTalk/actions/workflows/checks.yml)

**ManyTalk is a Smalltalk whose processes really run at the same time**, on several processor cores, over the same
objects in one image. To make that safe it changes the language: every object that can change has an owner, and the runtime checks
who may use it. Futures, task scopes, actors and transactions are part of the language, not libraries.

It has no desktop of its own. Each image serves its tools to your browser, and [Claude Code](docs/use/claude-code.md) can
work in the running image beside you.

> **An experiment, and a young one.** One person directs it, and Claude Code has written most of it: the virtual machine in
> Rust, the library and most of these documents. The same goes for [TESSERA](tessera/README.md), its extension for objects that
> several machines keep together; the picture shows one of its classes. Both are tested hard and tell their limits openly, but
> nobody outside has reviewed them yet. Don't trust them with data you can't lose.

![The system browser on a class of TESSERA: packages, classes, protocols and methods, with a method's source below](docs/use/images/web-tools/browser.png)

## A look at the language

```smalltalk
"Each element gets a process of its own. The answers come back in order."
#(1 2 3 4) parallelCollect: [ :each | each * each ]          "#(1 4 9 16)"

"Fifty processes move money at the same time, and nothing is lost."
| account |
account := SharedStorage size: 2 initial: 100.
(1 to: 50) parallelDo: [ :i |
    Transaction atomic: [
        account at: 1 put: (account at: 1) - 1.
        account at: 2 put: (account at: 2) + 1 ] ].
{ account at: 1. account at: 2 }                             "#(50 150)"

"What would be a data race elsewhere is an error here, before anything has happened."
| list |
list := OrderedCollection new.
[ list add: 1 ] future value
"BoundaryViolation: the block cannot be spawned: it captures list (an OrderedCollection) …"
```

**On all cores, or in an order that repeats.** `manytalk run` and `serve` use all cores but one and compile a program to
machine code. With `--reference` it runs on one core, interpreted and in an order that repeats, which is best for finding
mistakes. `manytalk test` runs the tests that way, and on all cores with `--parallel`.

## Who it is for

"Anyone who ever wondered why this should not work", says the [mission statement](spec/mission_statement.md). Today that means:

- **Smalltalkers** who want to see their language use the whole machine.
- **People who design languages and runtimes:** ownership, structured concurrency, actors and transactions in one dynamic language,
  with a [specification](spec/foundation_specification.md) and tests that name its rules.
- **People who let an AI write software:** a live image that Claude Code can inspect and change while it runs, and a large
  system that was built this way.

It is not for you yet if you have a product to ship, or existing Smalltalk code to run: classic code needs changes.

## What it can't do yet

- **No debugger yet.** An error shows a report with the stack; the debugger is on the [roadmap](docs/maintain/roadmap.md).
- **Gaps in the library:** no dates and times, no file streams, no HTTP client, no way to call C.
- **Classic Smalltalk code doesn't run unchanged.** A temporary is assigned once unless it is declared `var`, and there is
  no `Semaphore`, no in-place `sort` and no `become:`. A compatibility package for such code is on the
  [roadmap](docs/maintain/roadmap.md), without a date yet; [its plan](docs/use/compatibility-plan.md) lists the differences.
- **Slower on Linux.** ManyTalk makes machine code on macOS and Windows alone and interprets on Linux. A download for Linux
  comes with 0.12; until then it builds there from source ([what is missing there](docs/use/installing.md#the-archive-for-linux)).
- **Its own specification isn't met as a whole.** [What is missing](docs/maintain/conformance.md#the-staged-conformance-statement-of-manytalk-011)
  is listed and tested.

Each release's known limits are in the [CHANGELOG](CHANGELOG.md).

## What is different

- **Holding an object and being allowed to use it are two things.** The runtime checks every access to protected storage against the process that
  makes it. An owner can lend an object, or a part of one, to its children and gets it back.
- **Work has a scope.** What a task scope starts has ended before the scope answers. A child's failure cancels
  its siblings.
- **Transactions take everything back,** local variables and private objects too, not only the shared ones.
- **An error can offer ways to go on,** and a parent process can choose one for its child.
- **Constant unless you say otherwise:** temporaries, literals and class-side state.
- **More than one image:** [TESSERA](tessera/README.md), an experiment in this repository, keeps objects on three machines at once, so that
  one of them may fail. It isn't in the download.

Why it is like that, what others do and what it costs: [Ownership](docs/understand/ownership.md),
[Processes and tasks](docs/understand/processes.md), [Transactions](docs/understand/transactions.md),
[Errors and restarts](docs/understand/errors-and-restarts.md).
[What is different, in full](docs/understand/what-is-different.md) has the four levels of parallelism and the design record behind each point.

## How it compares

| | Several cores, one image | What keeps shared objects safe |
|---|---|---|
| **ManyTalk** | yes | ownership checked at run time; transactions; actors |
| [Pharo](https://pharo.org) | [one core](https://akgrant43.github.io/Process-Priorities) for one image; more cores by more images | one process runs at a time; semaphores and mutexes where they may interrupt each other |
| [Smalltalk-2026](https://github.com/blakemcbride/Smalltalk-2026) | yes | locks and queues that the program uses |
| [RoarVM](https://stefan-marr.de/2010/11/roarvm-the-manycore-squeakvm/) (research, from 2010) | yes | semaphores and mutexes, as in classic Smalltalk |
| [GemStone/S](https://gemtalksystems.com) | several sessions on one shared, persistent store | transactions on the shared objects; local work stays as it is |

Other languages may do some things better. **Erlang** is decades ahead with actors, **Clojure** and Haskell with transactional
memory in daily use, and **Java** is getting structured concurrency as a standard (JDK 28). Checking ownership while a program runs is
current research: [Dala](https://arxiv.org/abs/2109.07541) (2021), and
[Dynamic Region Ownership](https://pldi25.sigplan.org/details/pldi-2025-papers/64/Dynamic-Region-Ownership-for-Concurrency-Safety)
for Python (2025). What is unusual here is to have them all in one Smalltalk that you can download and try.

**Speed:** the scaling benchmark compares an inline sequential arithmetic loop with a `parallelCollect:` operation that does the same
arithmetic: 100,000 independent pieces of about 10 µs each. On a Mac with an M4 Max the operation was 10.1 times as fast as the loop on 15
workers, and 3.8 times inside one transaction. The cost of starting and collecting the pieces is in these numbers; how much faster a
whole program gets is another matter. A hundred thousand tiny futures that one process starts one after the other gain nothing (253 ms
on 15 workers, 222 on one): `parallelCollect:` is made for those. These are our own measurements
(`crates/mt-conformance/benches/RESULTS.md` in the repository).

**On one core ManyTalk is slow:** it takes 18.9 times as long as Pharo 14 on average, over the twelve programs of "Are We Fast Yet" (5.3 to 34.9 times; [the
comparison, and why](https://github.com/bojingler/ManyTalk/tree/main/examples/are-we-fast-yet#compared-with-pharo)). Much of that will go as its compiler grows, and some will stay: ManyTalk checks at each access who may touch
an object, and can interrupt or take back what a program does. It is made for programs that use many cores safely, and not to win on one.

## Quickstart

**From the download,** for macOS on Apple Silicon and Windows 11 on x86-64: take it from the
[latest release](https://github.com/bojingler/ManyTalk/releases/latest), unpack it, and run
`./manytalk run --eval '3 + 4'`. The files aren't signed: [Installing](docs/use/installing.md) has the steps.

**From a checkout,** with `rustup` and Python 3 (on Windows with Visual Studio's C++ build tools too, in PowerShell or Git Bash):

```sh
cargo build --release                                           # builds the program, target/release/manytalk; the first time cargo downloads about 5 MB of crates
target/release/manytalk build corpus -o build/kernel.mtimage    # makes an image from the Smalltalk sources: "… 0 errors, 0 warnings", in about a second
target/release/manytalk run --eval '3 + 4'                      # prints 7
target/release/manytalk run --eval '([ 3 + 4 ] future) value'   # the same, worked out by a process of its own: prints 7
target/release/manytalk inspect build/kernel.mtimage            # says what the image holds
target/release/manytalk verify corpus build/kernel.mtimage      # compares the image with the sources: "ok: build/kernel.mtimage matches corpus"
target/release/manytalk test                                    # runs the tests on one core: some are skipped, none fails; about two minutes
target/release/manytalk test --parallel                         # runs them on all cores but one
target/release/manytalk serve                                   # serves the browser tools and prints their URL; type stop to stop
```

Open the printed URL, or let `manytalk serve --open` do it. Then learn ManyTalk in eleven short steps, from
[the first expression](docs/learn/01-the-first-expression.md) on.

## Why

> I fully understand that, from a didactic standpoint, the symmetrical version takes priority. However, I have never understood
> why the parallel version can’t also be a valid approach, too.

The idea is from the early 1990s, when its author first met Smalltalk: a language of great elegance whose makers had given it processes and a scheduler,
and for whom the question "who needs more than one processor?" probably never came up. For one person it was out of reach until AI could write
the code. [Background and Technical Overview](docs/understand/history.md) tells the story, and why a language still matters when
a machine writes the programs.

## More

- **Learn it:** [eleven short steps](docs/README.md#learn), from the first expression to an application of your own
- **Use it:** [the language](docs/use/language.md) · [the command line](docs/use/cli.md) · [the browser tools](docs/use/web-tools.md) ·
  [with Claude Code](docs/use/claude-code.md) · [examples](docs/understand/programming-model/README.md)
- **Know it:** [all documents](docs/README.md) · [releases](docs/use/releases.md) · [CHANGELOG](CHANGELOG.md) · [roadmap](docs/maintain/roadmap.md) ·
  [security](SECURITY.md)
- **Whose work it stands on:** [Credits](CREDITS.md)
- **Take part:** questions and suggestions are welcome; [Contributing](CONTRIBUTING.md) says how

MIT licence ([LICENSE](LICENSE)). The licences of the Rust libraries in the program are in
[THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
