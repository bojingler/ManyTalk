# What is different in ManyTalk

The [README](../../README.md) has this in short. Here is each point with its design record. The thoughts behind the four largest have a
page each: [Ownership](ownership.md), [Processes and tasks](processes.md), [Transactions](transactions.md) and
[Errors and restarts](errors-and-restarts.md). ManyTalk implements the reference
language, stages 1 to 6 of its [specification](../../spec/foundation_specification.md) but for
[known deviations](../maintain/conformance.md#the-staged-conformance-statement-of-manytalk-011), under two executors. The *parallel
executor*, that of `manytalk run` and `serve`, uses all cores but one and compiles to machine code
([ADR-036](../maintain/adr/ADR-036-jit.md); `--jit off` interprets there too). The *reference executor*, that of `manytalk
test` and `mcp`, runs on one core and interprets, and a seed repeats a run. `--reference` and `--parallel` choose the other
one ([the command line](../use/cli.md#executors-seeds-and-the-clock)).

- **Ownership-controlled storage.** Possession of a reference and authority to access it are
  separate; every protected access is checked against the current logical process. An owner can lend its children an
  object, a part of one, or slots of a shared storage for the time of their work, and gets it back.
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
    cancels its siblings, and an owner that has what it needs cancels the rest and goes on.
    `parallelCollect:`, `parallelDo:`, `parallelReduce:initial:` and `parallelSort` run each element as such a
    child and answer in input order.
  - **Level 3, actors:** `Actor spawn:` creates an actor that owns its state and runs one message
    at a time from a bounded mailbox; `send:` is one-way, `request:` answers a `Task` for the
    reply.
- **Three kinds of object.** `Object` is abstract and has exactly three direct subclasses; every other class
  descends from one of them.
  - **`ValueObject`:** a value has no identity. Two values with the same content are the same, whoever made
    them, and a value that holds only values goes to any process. Its equality and its hash belong to the runtime and are no methods of the
    application. Array literals are values too, and equal no mutable `Array`.
  - **`IdentityObject`:** an object that is itself alone, whatever it contains. It has an owner, unless it is made in
    a region that several processes share.
  - **`RemoteObject`:** an object that lives in one place and is used from many. In its home it is an identity
    object like others. Everywhere else a *stand-in* takes its place: a small immutable object that goes to any
    process and sends its messages on to the home. The kernel has this root and the stand-ins; the homes are
    TESSERA's (below).
- **Transactions with execution-state rollback** and safe failure export across abort
  boundaries. A handler that enters a transaction and then leaves it discards what the transaction did.
- **More than one image.** TESSERA, an application project in ManyTalk's repository (`tessera/`), groups remote objects
  into homes and keeps every home on three machines at once, so that one of them may fail. A request runs at most
  once under its key, whatever is lost or tried again. What it needs is there for every program: secured connections to other
  machines, signatures, a directory for a program's own files, and runs without an end
  ([the command line](../use/cli.md#a-long-running-process)). TESSERA is new, and it is not in the download
  ([ADR-T01](../maintain/adr/ADR-T01-tessera-remote-objects.md)).
- **Errors offer ways to go on.** Code can offer restarts around an error, and whoever handles the
  error chooses one: within a process, out of a transaction, or between a child process and the one
  that made it. A supervised child waits at its error for the choice, and an answer plan makes it in
  advance. Across a boundary the choice travels as data; neither side reaches into the other's
  execution ([ADR-040](../maintain/adr/ADR-040-restarts-and-their-transfers.md),
  [ADR-041](../maintain/adr/ADR-041-restart-offers.md)).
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
