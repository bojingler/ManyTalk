# 1. Layers

**Modules:** `Cargo.toml` · `crates/manytalk` · `crates/mt-interp` · `crates/mt-jit` ·
`crates/mt-platform` · `crates/mt-core` · `crates/mt-values` · `crates/mt-net` ·
`crates/mt-trust` · `crates/mt-scratch` ·
`tools/level0_diff.py`

ManyTalk is a stack of Rust crates under the `manytalk` command, its dependencies pointing
downward, with the kernel written in ManyTalk carried by the image above them. The implementation
principle is the specification's own foundational principle: ordinary code is logical sequential
execution, concurrency is exposed through explicit facilities, and provisional parallel work is
permitted only when its accepted behaviour remains justified by the reference language. The JIT
compiles onto the interpreter's own frames ([ADR-036](../../maintain/adr/ADR-036-jit.md)), and one crate holds
every foreign call of the platforms ([ADR-024](../../maintain/adr/ADR-024-windows-version.md)).

## The crates

```
manytalk (CLI)    build | inspect | verify | run | test | serve | lint    --reference | --parallel
                  | --level0 | --level0=broad (Level 0, off by default; part 8)
mt-boot           corpus → image, verify; doits, methods and classes lowered into a running image
mt-tx             transactions, closed children, failure export       (stages 5–6)
mt-facilities     futures, tasks, scopes, collections, reductions, actors
mt-interp         interpreter loop, method cache, closures, primitives; run_jit (--jit on);
                  what a transferred unit consists of (`unit_members`, `unit_region` for
                  the look that spares most messages the walk, and `unit_members::everybody`
                  where somebody else may hold something of it); which classes are
                  protected, and the raw operations that ask for it (`protected`, §28.2);
                  a context's reads, of a running activation alone (`primitives::processes`)
mt-jit            the JIT: arm64 and x86-64 templates on the interpreter's frames (ADR-036)
mt-sched          workers, pools, waits, helping, schedule injection   (implements Quiescer)
mt-process        Process, frames (#[repr(C)], ADR-036 B.10), cancellation, checkpoints
mt-authority      domains, regions, footprints, leases, escrow, access barrier
                  (consumes Quiescer)
mt-ledger         admission records (children, endpoints, actors; lease and scope types
                  from M4.0), minimal failure representation, settlement walkers
mt-values         descriptors, equality domains, completion, semantic =/hash,
                  == as representation identity, the numeric domain's total order
                  (integers, fractions, scaled decimals, floats; §1.8.4); comparisons
                  bounded in time, storage and native stack (part 2); the size of a value;
                  for TESSERA a Float's eight IEEE 754 bytes (ADR-T01 E.2, F row H9)
mt-heap           shared heap, worker handles + TLABs, chunks, moving GC, safepoint handshake,
                  IdTable, image I/O; the hashed method dictionaries (`method_dictionary`,
                  ADR-039); the parallel copy and its copy threads, the copy that gives the
                  instances of a changed class their new shape (`reshape`), the heap rule,
                  the count-up (ADR-032); the tag census; the weak policy, the ephemeron
                  fixpoint and the ephemeron roots' interface, the hashed, weak symbol table
                  and the Symbols' hash (`symbols`, `hash`; ADR-022 J row 5, ADR-023, ADR-038)
mt-core           Oop tagging, header layout, IDs, error categories; the stacks' type; the plan of a
                  changed class layout (`reshape`, §28.3), which slot of an instance goes where: the
                  collector's copy goes by it (`mt_heap`), and so does the renumbering of code
                  (`mt_bytecode::renumber`, `mt_interp::renumbering`), in one event that
                  `mt_interp::reshaping` leads
mt-syntax → mt-compiler → mt-bytecode      (compiler side; mt-bytecode is shared with the runtime)
mt-trust          for TESSERA the trust suite TS-1: composite and root signatures,
                  enrollment codes, keys by name in two directories, TLS's one configuration;
                  the one crate that links third-party ones (ADR-T01 F row H8, ADR-007)
mt-net            external effects: sockets, files, clock, entropy
mt-platform       the platforms' foreign calls behind safe wrappers (ADR-024; ADR-032 D.8)
mt-scratch        for the tests of every crate alone: the directories they work in; nothing of
                  it is in the program
```

Dependencies point downward. Two traits break the cycles the runtime would otherwise have:

- `Quiescer`: authority asks the scheduler for a safepoint handshake.
- `Roots`: the heap asks every holder of references to enumerate them for GC, told which visit of
  the collection's stop it is — once in a copy, twice in a sliding compaction's (to mark, then to
  rewrite) — and given the same oops in the same order each time (ADR-034 A.5; WS-RC0). The
  interpreter's world keys nothing by oops since WS-PF6, which took its table of resized objects
  away: a resized object carries its logical length (D205; [part 2](object-header.md)), so none
  of its visits rebuilds anything. A transfer that is being judged keys what it has found by
  address; its visit notes that the objects have moved, and the walk makes the index again before
  it goes on ([part 3](ownership-and-authority.md#the-quiescence-handshake)).

The interpreter reaches the tool that hosts it through a third trait, `Host` (`mt_interp::traits`:
the transcript, the compilers' entries, the `Web-*` operations), which roots nothing: a host keeps
no oop past a call, so that every collection, a global stop or a domain's local collection
(ADR-037), finds every live object among the roots it reads; the young space's audit counts three
host rows safe on that contract (slice WS-Y1;
[part 9](bootstrap-and-corpus.md#the-primitive-table-and-the-versions)). A byte object a host
service takes (a file's or a socket's bytes) is read up to its logical size, which `basicResize:`
may have made smaller than the physical one (slice WS-PF6's review RV-PF6; D205).

How the interpreter and authority treat a store or a conflict inside a transaction is decided by
mode-specialised dispatch ([part 3](ownership-and-authority.md#attempt-modes)), not by a trait: the
`TxPolicy` trait an earlier layer map named was never built (ADR-019).

The `manytalk` crate's session (`session.rs`) opens a command's heap from its options
(`--heap-limit`, `--heap-fixed`, else the default ceiling) and, for every session opened from an
image (`run`, `test`, `serve`, `mcp`), turns the heap's low-space reporter on with the setting its
line names (`RuntimeOptions::heap_setting_text`; ADR-032 E.11.4 part 1, WS-LS1;
[part 5](heap-and-collector.md#the-heap-rule-and-the-ceiling)); `test`'s results file carries the
session's episodes (`low_space`). `RuntimeDiagnostics lowSpace` is a diagnostics primitive of
`mt_interp` (`lowSpaceStats`); the feature `count-up-knobs` of `mt_interp` puts the probe's record
in `copyThreads`' thirteenth field since WS-LS2.
The session also starts the workers of the parallel executor, a thread each, and ends the program with status 101 if one of
them panics, or aborts it where compiled code lies between, as the main thread's worker does: the process that ran there is
lost, and whoever waited for it would wait for ever.

Above the crates, the image carries the kernel written in ManyTalk, built from `corpus/`
([part 9](bootstrap-and-corpus.md)). Among it are the in-image compiler
(`Kernel-Compiler`, [part 7](syntax-sources-image.md)), `PackageManager`,
the one writer of code modification (parts [7](syntax-sources-image.md) and
[10](web-tools-and-mcp.md)), and the web tools with their server
([part 10](web-tools-and-mcp.md)).

**The command's grants** (ADR-T01 F rows H4, H5, H8 and H12; TESSERA's
decisions T28, T32, T48, T69 and T70). `manytalk run` takes seven options for a node that serves
until it is stopped. `--no-step-limit` runs the evaluation without the step budget under the reference executor
too (`Session::run_own_unbounded`; the parallel one has none, D271) until it answers, fails, deadlocks or a signal's default action stops
the process, and keeps no copy of its Transcript. `--project … --build-dir <dir>` builds the
project's image into `<dir>` ([part
7](syntax-sources-image.md#packages-declarations-and-the-image-format)). `--connect <port>`,
repeatable, grants `netConnect` a loopback port besides those of the image's own open listeners;
`--connect <address>:<port>` and `--listen <address>:<port>`, repeatable, grant an address beyond
loopback to connect to and one to listen on. The pool holds them all (`Session::grant_network`, an
`mt_net::Reach`; `mt_net::address` reads an address). The ports that the image listens on are no secret within it: the host tells any
process of it which they are (`netLocalPort` with nil). `--data-dir <dir>` grants one data directory,
made when it is missing, opened before anything runs and held open (`HostSettings::data_root`, `mt_net::DataRoot`)
and locked for the process, so that a second process over it is refused. `--keys-dir <dir>` and
`--secrets-dir <dir>` grant a directory of key pairs and one of enrollment secrets, which the image
uses by name and never reads (`HostSettings::trust`, `manytalk`'s module `trust` over
`mt_trust::keys`): made when missing, closed to every other user, locked, and apart from each other
and from the data directory. `manytalk test` grants each run, and each child under `--jobs`, a
scratch data directory and scratch key directories of its own, removed at its end. No other command
grants a port beyond its listeners', a data directory or a key directory; the services behind the
grants are [part 4](processes-and-scheduler.md#system-services-and-the-web-listener-as-actors)'s. A thread beside the workers
watches over `--timeout` (`test/watch.rs`; ADR-011's amendment of 2027-01-01): worker 0 looks at the clock between two quanta, and
where a worker doesn't come back from an operation, the thread names the test and ends the process.

## The JIT

`mt-jit` compiles a method's or block's bytecodes into arm64 code on macOS and x86-64 code on
Windows and Linux, by templates that run on the interpreter's own frame records and value stack. Every exit
therefore leaves an interpreter frame at a `pc`, and the interpreter takes over there (ADR-036
B.1; WS-J1a, WS-J1b, WS-J1c, WS-J2a, WS-J3b1, WS-J3b2, WS-J3b3, WS-J5a).

### When it runs

- **The switch.** `--jit on|off`, on by default under the parallel executor
  (`session::DEFAULT_JIT`; WS-J5a), which `run` and `serve` take without an option.
- **The reference executor**, the default of `test`, `mcp` and `verify --fixpoint`, never compiles. It is
  the JIT's oracle (B.8; see [the oracle](#the-oracle-and-the-gates) below).
- **Two calling conventions.** The code of a method knows none: it jumps. Between it and Rust stand the entry and the helper
  trampoline alone, and for x86-64 there are two of each, for Windows and for Linux (`compile_x64::Convention`). Every system tests both as bytes.
- **Memory that runs** (`mt_platform::CodeRegion`). No page is writable and executable at once for any thread: on macOS a thread switches its own right to
  write, and on Windows and Linux the region is mapped twice, once to write and once to run.
- **No region.** Where this build makes no region (`mt_platform::JIT_BUILT` false) or the system
  refuses one, the default runs interpreted without C.1's notice, which only a session that asked for the
  JIT gets. A
  session under either Level 0 form makes no region (`RuntimeOptions::jit` false).
- **Level 0 stays interpreted** (D.4 (b); WS-J4). `run_for` gives a `--level0` session's quanta
  to Level 0's modes before it tests the JIT, `run_jit` being the only way into compiled code; the
  tests that say so read the JIT's own counts at zero.

### Running compiled code

`mt-interp`'s `run_jit`, which `run_for` chooses for a `Plain` quantum while the session's JIT is
on, enters compiled code at the frame's entry point and steps the interpreter between. It keeps
the invariants of ADR-036 B:

- no oop in machine code;
- ADR-002's check inline, its misses re-executed by the interpreter;
- every reference store through the store site's helper;
- the interpreter's polls and step counts;
- `locate`'s checks.

**The method cache** (ADR-026 B.5, ADR-039 C.2; WS-SC1, WS-M2) is each worker's own: sets of two
ways, 64 bytes a set, the set chosen by the receiver's class index and the selector's identity
hash.

- *Its size* follows the image's methods, counted at the session's start and by every class
  definition, installation and removal (those of a class since redefined or removed stay in the
  class table and stay counted): a set per 8 methods, a power of two from 1 024 to 16 384 sets (64 KiB to 1 MiB a
  worker), or what `--method-cache-sets` fixes. When the methods have doubled, a collection's
  clear asks for the new size and the worker's first miss after it allocates the arrays. Nothing is
  allocated inside the stop, and a refused allocation keeps the old arrays until the next
  collection.
- *An entry answers under its stamp*: the code epoch and the count of the cache's clears. So a
  code modification empties every worker's cache at once, and the clear of a collection, which the
  stop's leader makes for every worker, is one increment whatever the size.

**A method cache's miss** (ADR-039 B, C.1; WS-M1) walks the superclass chain and makes one probe
sequence in each class's method dictionary: from the selector's home slot, the low bits of its
identity hash, to the selector or the first free slot. The hash is read once for the chain, so a
miss costs what the number of classes it passes costs, whatever their sizes. The dictionaries'
layout and every change of one are `mt_heap::method_dictionary`'s
([part 7](syntax-sources-image.md#packages-declarations-and-the-image-format)).

**Sends and returns** are compiled (WS-J1b):

1. A send tries its worker's inline cache: the receiver's class index and the code-modification
   epoch it was filled under, held as data, no oop. A place where receivers of one class come has one
   entry of 32 bytes. When a second class comes, the place gets three more, so it remembers four
   classes (`mt_jit`'s `InlineCaches`). A fifth takes the entry of one of them.
2. On a hit it pushes the callee's frame record and jumps into its code.
3. On a miss it calls the interpreter's own send (`send_prelude`, the one function the
   interpreter's send and the caches' fill go through), entering the code of a frame the send
   pushed. A send of `=`, `~=`, `==` or `~~` always goes this way, but for the fast paths of the
   special selectors: the runtime decides by its operands before any lookup
   ([part 7](syntax-sources-image.md#protected-selectors-equality-and-hashes)).
   These fast paths are also the interpreter's (`exec.rs`, `special_fast_path`): `+`, `-`, `*`, `/` and the
   comparisons on two numbers that are immediates, and `//` and `\\` on two SmallIntegers, are no sends at
   all, unless no immediate holds the answer. Compiled code has the SmallIntegers' path at each
   place and ten routines beside the trampolines for Floats (`compile.rs`, `float_routine`).
4. A return pops its frame and jumps to its caller's continuation, which the worker finds in its
   own table by the send site the caller's record names.

**A send to a stand-in** (ADR-T01 D.2, the decision T10; ADR-036's amendment of
2026-12-03). `send_prelude` reads a receiver's H0 once, for its class index and its `REMOTE` bit. A
stand-in's selector is looked up in `RemoteStandIn`'s own method dictionary, and a miss is sent to
the stand-in's class as `remoteForward:arguments:to:` (`Interpreter::remote_forward`), in the
interpreter's send and the JIT's helper alike; a speculative attempt drops instead. `REMOTE` is
`Header0::SEND_PRELUDE_MASK`, so every compiled cache hit but a super send's, whose lookup class is its
site's, tests the receiver's H0 against it, and a
fill records no stand-in: no inline cache serves one. On `main` the mask is 0 and the test is not
emitted ([part 2](object-header.md#formats) describes the stand-in).

The process's two stacks are `mt_core::Stack`s with `#[repr(C)]` headers, and the frame record is
`#[repr(C)]` with a code field (ADR-003's amendments), for every build.

### Inside a transaction's attempt

Code inside a transaction's attempt is compiled too (D.3; WS-J3b1 on arm64, WS-J3b2 on x86-64):

- **Modes.** The mode is a compile-time parameter of the templates (`Plain`, `InAttempt`), as `M`
  is of `step::<M>`. A method is compiled once per mode it runs in, each a code-table entry of its
  own. Bit 31 of a frame's code field marks `InAttempt` code, so that no stamp a send writes or a
  return trusts joins code of two modes. A write-once rule outside a transaction (`InRule<M>`, §4.9.5)
  runs the code of its `M`, whose primitive calls go through the mode's send and so meet its gate.
- **Entry.** `run_for`'s attempts' arm (`run_in_attempt`) runs `run_jit::<InAttempt>`, which
  compares the attempt's code epoch inline at a cache's hit, a backward jump and a sealed
  binding's read.
- **Stores.** An owned store into an object the attempt's innermost label allocated is made
  inline. The label's range of its last hit is a window, which the worker's context copies at the
  entry and after every call into the runtime. Any other store goes through a helper that makes
  the interpreter's store, undo entry included.
- **Both architectures** use the same templates; x86-64's compares `rax` with the context's words
  where arm64 loads them into registers.
- **Step limits and recorded reads** (ADR-019 B.12 and C.12 as amended for
  ADR-T01 F rows H3 and H14). `run_for` reads the least live step limit of an attempt before each
  dispatch — one load and one compare without one — and hands the attempt's mode at most the
  steps left under it, keeping the rest of the quantum (`run_metered`); compiled code given that
  budget ends at its first poll past it. Every change that can lower the limit, a handler search
  that ends a pause among them (`mt_interp::unwind`), answers `Step::ModeSwitch`, so that the
  dispatch reads it again. Under a limit on what is allocated, the dispatch also gives the worker's heap the words left and
  takes the count back after its steps, 1,024 at most, and looks how high the process's stacks are (`run_within_allocation`); compiled code allocates through the runtime, so the
  heap's refusal reaches it like any error of a call. An attempt that records its owned reads runs interpreted:
  `run_in_attempt` enters no compiled code while the record is on, since compiled code loads owned
  slots inline, past the mode's hook
  ([part 6](transactions.md#private-storage-and-the-attempts-chunks)).

### Under `--low-latency`

The process-local young space's switch (ADR-037 F.3; D193 (4), D195; WS-Y2) is honoured by every
executor, and costs nothing where it is off
([part 5](heap-and-collector.md#semispaces-handles-and-the-store-site)):

- **The interpreter's twins.** `Mode` (`mt_interp::transactions`) has a store form, `Mode::Store`,
  and the constant `Mode::LOW_LATENCY` derived from it. `Plain`'s twin `PlainLowLatency` differs
  from it in that alone; `run_for` chooses it once per dispatch where the heap's switch is on
  (`run_low_latency`, out of line), interpreted or through `run_jit::<PlainLowLatency>`, and so do
  `Interpreter::step` and `Interpreter::send`. `send_at::<M>` reads the registry's on twin's table
  under the twin (`Mode::LOW_LATENCY`), whose hot store primitives are their `PlainLowLatency`
  instantiations (`LOW_LATENCY_FUNS`). The bytecodes' stores and the interpreter's own on their
  behalf — a materialised frame's temporaries, a new closure's slots, a frame's environment and its view,
  `doesNotUnderstand:`'s `Message` — go through the `_as::<M::Store>` forms of the barrier's and the
  runtime's stores, and since WS-Y3 its own allocations on those paths (a closure, a context, a
  builder's grown buffer) through `alloc_as::<M::Store>`: global with no test in the off twins and
  attempts, the local route with none in the on twin. `InAttempt` has no twin: every way into an
  attempt freezes the domain first and an attempt's objects are allocated global (WS-Y3; RV-Y2's
  (a), (b)), so that no plain local object exists while it runs; Level 0's modes have none, since
  the switch is refused with `--level0` (the command line, and the public `Interpreter::step` and
  `send`'s assertions besides `run_level0`'s). A return stores nothing into an environment.
- **The domain at the quantum** (WS-Y3). `run_low_latency` attaches the process's allocation
  domain at the quantum's start (`Heap::local_attach`, the running domain set for the predicate's
  (ii)) and detaches it at its end; `Interpreter::alloc` routes by B.1 and runs the domain's local
  collection when it is due ([part 5](heap-and-collector.md#the-process-local-young-space)). The
  reference executor does the same, so its local collections fall at exact counts of a domain's
  words and repeat run by run. Since WS-Y3b the on twin's native step (`step_native_low_latency`)
  reads the frame's kind — a handler's search and return, an unwind's continuation, a fault's
  completion, `allocateDuring:`'s return, a parked send reissued, the fault scope's answer and a
  parked access re-executed run as the bytecodes do, the other kinds freeze first —, `send_at`'s
  row class `Handover` escapes the row's closures and the process's dynamic bindings before the
  call and allocates global while it runs, and the route takes a frame's environment, and the
  `Context` that is the view of it, under the runtime tag local. Since WS-Y4 a local collection reads the process's roots from **the stack's
  low-water mark** (RV-Y3's hazard 7): the topmost frame whose generation stamp the domain's last
  collection that left nothing plain reachable saw (a freeze by marking, the live bound's escape,
  a whole freeze), and every frame above it — the frames below were not returned to since, so
  they name nothing allocated after it (`Process::local_roots_from`, `trace_local_roots`;
  `Heap::local_stack_mark`). `materialise` lowers the mark to an older frame it writes
  (`Context >> sender`'s), in every form but the off twins', which have nothing there; under
  `MANYTALK_LOCAL_VERIFY` the frames below the mark are read and a plain local object there is a
  violation. The stop that these checks ask for where they read mostly garbage is made at an
  allocation, and every parked process's frames below its mark are read in it
  (`local_stop_for_the_checks`; ADR-037's note of 2027-01-01). A recursion 8 000 deep through a
  `Freeze` row reads four frames a level where it read the whole stack at each
  (`young_space_stops.rs`).
- **Allocation's off form** (WS-Y4; the reviews RV-Y3's F7, RV-Y4's N3). `basicNew`, `basicNew:`
  and `shallowCopy` allocate in their mode's form (`alloc_instance_as::<M::Store>`,
  `alloc_as::<M::Store>`): their rows' `::<Plain>` call `alloc_instance_unengaged` or
  `alloc_unengaged`, the global path with no test of the switch, the functions `alloc_instance` and
  `alloc` were before it, and `shallowCopy` fills through `fill_slot_unengaged`; the on twin's
  table gives them `::<PlainLowLatency>`, the local route and the engaged stores with none.
  `Interpreter::alloc` keeps its one test for every other caller (ADR-037's notes of WS-Y4 list
  those left for the holds).
- **The on twin's costs** (WS-Y7; D197 (3)). `send_at`'s on twin reads a row's audit class inline
  and calls `local_before_row` for the other classes alone, and the retention check's setting
  inline (`retention_set`), so that a safe row's call costs the off twin's and a test; its store
  (`Heap::set_slot_as::<Engaged>`) is inlined whole into the hot primitive (`set_slot_inlined`)
  where it was a call more than the off twin's. `alloc_low_latency` tries **the fast path** first:
  B.1's conditions on the request and the process (`local_route_holds`, every condition of
  `local_route` but the slot's) and the worker's fast frame
  ([part 5](heap-and-collector.md#the-process-local-young-space)), a bump; anything else takes the
  route with its reasons, the due collection and the refill out of line
  (`alloc_low_latency_slow`), which open the frame again; a refill refused for a carved-out space 3
  asks the global stop and carves again, asking again only after a stop it parked through rather
  led (WS-LS0; ADR-032 E.11.7's F3 (a)). Debug builds assert that every object
  the fast path places passes `local_route` and B.1's size cut, headers counted (review RV-Y7's
  finding: the fast path's cut once missed them). Compiled code allocates through the helpers and
  so through the same path (ADR-037 B.1). In the fault-injection build an allocation through
  `Interpreter::alloc` asks for an injected shortage once, on this path, the slow one or the global
  one (`Interpreter::injected_shortage`, which names what never asks).
- **The command line** (WS-Y4). `--low-latency` takes every `--gc-compact` setting: the refusal of
  `always` with the switch and the session's `never` under it (WS-Y3) are gone, a compaction
  taking space 3 as a copy does
  ([part 5](heap-and-collector.md#sliding-compaction)).
- **Compiled code.** The worker that makes its JIT gives the region the heap's switch
  (`Region::set_low_latency`); `Plain` code is then compiled with C.3's predicate before every
  reference store, on both architectures (`local_predicate` in `compile.rs` and `compile_x64.rs`):
  (i) in four instructions (the context's `local_base`, a subtraction, a shift, a branch past the
  test), then (ii) — the holder within space 3's allocated words and its granule's owner entry the
  context's `running_domain`, read from `local_owner`, or since WS-Y4 the domain's LX with the
  holder's escaped bit clear, read from `local_escaped` — and the miss otherwise (arm64 since
  WS-Y3, x86-64 since WS-Y5, whose memory operands make (ii) eleven instructions to an L entry's
  answer, 24 to an LX entry's; arm64's ten and 21 since WS-Y7, fourteen and 25 before: space 3's
  base with its top's address and the owner table's address with the running domain each loaded
  by one `ldp`, the top compared shifted, the owner entry loaded by a scaled index, the same answer
  for every store). A `Plain` method's reference stores into an instance variable, a materialised
  context or an outer one meet it; a primitive's store (`at:put:`) is the on twin's, through the
  send helper. The miss's interpreter step is the on
  twin's, whose store takes the out-of-line path. Code of either mode compiled under the switch
  locates space 3 too (`locate`'s span four spaces, WS-Y3). Without the switch both emit the code
  they emitted before it existed, byte for byte (`mt-jit`'s test
  `the_off_emission_is_the_emitters_before_the_switch`, a digest over every template and 3 000
  generated methods).

### The quantum

The parallel executor's quantum under the JIT is `JIT_QUANTUM_SCALE` (8) times the scheduler's
steps (`Executor::run_quanta`, `quantum_scale`; ADR-036 B.3 as amended; WS-J6). Compiled code
counts the interpreter's steps but runs about ten times as many a µs; scaling keeps the quantum's
time for such code, and a structured invocation that outlives it passes the scheduler as often as
an interpreted one.

Inside a transaction's attempt, the scaled quantum runs as 8 sub-quanta of 1 024 steps (WS-J6b):

- each sub-quantum is a `run_for` whose entry polls a family member's doom and turn (ADR-020's
  doom poll, 1 024 steps apart as without the JIT);
- a family member outside its attempt, which may begin a new one, runs sub-quanta too;
- only the scaled quantum's end goes to the scheduler;
- the run-on bound counts a scaled quantum as 8 and a sub-quantum as 1, unchanged in steps.

### The code region and the code table

- **The region** is one of `mt-platform`'s (`CodeRegion`): on macOS a `MAP_JIT` mapping, W^X per
  thread; on Windows one section mapped twice, writable for the compiler and executable for the
  workers (WS-J2a).
- **The code table** is shared by the workers. A method is compiled once and published under the
  table's lock, with an `isb` (`cpuid` on x86-64) before a worker's first jump into code of a
  newer generation (ADR-015's H11).
- **Growth, weakness and flush** (ADR-036 A.4; WS-K80, D185). The region reserves its limit's
  address space (`--jit-code-limit`, 1 GiB by default) and starts with 64 MiB usable. Once its
  size, its table or its sites are full, it compiles nothing more and its code runs on, what it
  does not hold interpreted. Further activations of the methods it refused (not the first: a doit
  run once shows nothing), and compilations of methods a payback flush took, are misses. The full
  region decides in a world stop with the census of its code — at its fill, when its misses reach
  an eighth of the compilations since its last flush, and again after a step a byte while it
  waits: at least half of its code dead (the table holds its methods weakly, in the world's weak
  array, and the collector lets dead ones go), it is flushed at once; otherwise, below its limit
  with its misses at their share (not where its inline caches' sites filled it), it doubles,
  nothing moving, its pages kept after a later flush; otherwise it waits until the
  workers' steps since the last flush reach 16 a byte of its code (the payback rule) and is
  flushed whole. At the limit a working set past it, called in a cycle, compiles once in every
  payback period instead of at every pass. A changed class layout drops all code in its world
  stop (`Region::drop_code`; A.4's amendment). Under the exit stress, and with the fixed size of the
  test knob `MANYTALK_JIT_CODE_BUDGET`, the region never grows; under the stress it is flushed at
  once.
- **The JIT's reading** (ADR-036 as amended; WS-E11, the System view's group D). `RuntimeDiagnostics
  jit` (primitive `jitStats`) reads what the region already keeps — the setting, the table's entries
  and those with code with their bytes (`Region::census` counting every entry, which reads nothing
  of the runtime and so needs no world stop), the bytes published against the size now and the
  limit, the flushes, the growths, whether it is full — and counts nothing of its own. An exit is
  counted in its worker's `Stats` only; the readings merge those per quantum only while
  `MANYTALK_JIT_STATS` collects (`jit::peek_totals` reads the merge in place), so the exits by cause
  are shown then and `nil` otherwise: a merge of its own would be a lock per quantum.

### The oracle and the gates

The reference executor never compiles (B.8), so it is the JIT's oracle (B.11; WS-J1c, WS-J3b3):

- `scripts/check.sh` pairs every outcome of the image suite, the stage-6 soak's selection, the
  Level 0 workloads and E.5's rows under `--parallel --jit on` with its own, through
  `tools/level0_diff.py`;
- beside them run the exit stress with the flush and moving collections, and the verifying binary
  with the JIT on;
- the rows include five inside an attempt (three loops, stores into older objects, an aborted
  attempt's restored state);
- each of the four suites' runs must have entered `InAttempt` code (`MANYTALK_JIT_STATS`'
  `attempt_entries`), so that attempts run interpreted fail the gate.

## The platform layer

ManyTalk runs on macOS and, from 0.2.0 on, Windows 11 (ADR-024 B). Every difference between them
is an item or an arm under `cfg(windows)` beside the macOS code, so macOS compiles and runs what
it did.

### Foreign calls

Windows' foreign calls live in one crate, `mt-platform`, behind seven safe
wrappers (the continuous clock's and the many sockets' below among them), so
that `mt-net`, `mt-heap`, `mt-sched` and the CLI hold no Windows `unsafe` (ADR-007, D52):

| Wrapper for | Windows call |
|---|---|
| the entropy | `ProcessPrng` |
| a handle's file type | `GetFileType` |
| a socket's readability | `WSAPoll` |
| a reservation of address space | `VirtualAlloc`, `VirtualFree` |
| a high-resolution timer | `HighResolutionTimer`, a waitable timer and an event (ADR-026 B.4) |
| the continuous clock | `QueryInterruptTime`, from an api set |
| one wait for many sockets | `WSAPoll` |

**The continuous clock** (ADR-T01 F row H13, TESSERA's decisions T43 and T46;
ADR-007's amendment of 2026-12-03). `mt_platform::continuous_micros` answers microseconds since the
machine's boot on a clock that keeps counting while it sleeps, a lease holder's timer, which
`Instant` is not on macOS or Linux: `clock_gettime` with `CLOCK_MONOTONIC` on macOS, with
`CLOCK_BOOTTIME` on 64-bit Linux, and `QueryInterruptTime` on Windows, linked from the api set
`api-ms-win-core-realtime-l1-1-1` because Windows 11's `kernel32` does not export it. Elsewhere,
and where the call fails, it answers `None`, and the primitive fails, so no lease rests on a clock
that is not there. `mt-net` reads it for `clockContinuousMicros`, never answering below a reading
the process answered before, and so depends on `mt-platform` on every platform.

**Files from an open directory** (ADR-T01 F row H5, TESSERA's decision T48;
ADR-007's amendment of 2026-12-24). `mt_platform::Dir` is an open directory whose entries are
opened, made, renamed, removed and listed one name at a time and never through a link, which `std`
offers by whole paths alone: `openat` with `O_NOFOLLOW`, `mkdirat`, `renameat`, `unlinkat` and
`fdopendir`, `readdir`, `closedir` on macOS and 64-bit Linux; on Windows no foreign function, each
directory being opened as itself and held so that no one renames it. Its users are `mt-net`'s data
directory and `mt-trust`'s key directories, which also ask it whose the open directory is and who
may enter it (`Dir::standing`: owner and mode on Unix, by `geteuid` and `fstat`; not told on
Windows) and for files their owner alone may read (`FileAccess::CreatePrivate`).

**One wait for many sockets** (ADR-T01 F row H7; ADR-007's amendment of slice
tessera-carrier). `mt_platform::SocketSet` borrows connections and listeners, asks the system about
all of them in one call — `poll` on the Unixes, `WSAPoll` on Windows — and tells which can be read
from or written to. Nothing is registered with the system, so nothing has to be kept in step with
`mt-net`'s handle table, and the cost grows with the table, which `mt-net` bounds.

**The trust suite** (ADR-T01 F row H8, TESSERA's decisions T67 to T69; ADR-007).
`mt-trust` holds every algorithm of TESSERA's suite TS-1 and every private key. `verify` is a pure
function; `keys::KeyPairs` and `keys::Secrets` are the two directories, each locked for its process,
whose keys are read for one operation and zeroized after it; `carrier::Initiator` and
`carrier::Responder` make the two ends of a TLS 1.3 connection with one group, one cipher suite and
one signature scheme, without its socket, and the responder refuses an initiator that offers another
beside them. It forbids `unsafe`, takes its entropy from `mt-net`, and no other crate names an
algorithm.

**The carrier's seam** (slice tessera-carrier). `mt-net` moves a secured connection's bytes and knows
no TLS: its trait `Carrier` is a state machine that takes what the socket read, gives what the socket
is to send, and holds the plain bytes between, with no I/O of its own; `Carriers` makes one for a
role. `mt-trust` implements both (`carrier::Pair`, one initiator and one responder a process, each
made at its first use), and the host hands the pair to the pool (`ServicePool::carry_with`), so
`mt-net` stays without a third-party crate. What the pool does with it is [part
4](processes-and-scheduler.md#system-services-and-the-web-listener-as-actors)'s.

### The Windows arms

- **Serving.** `serve` watches standard input when it is a console, a pipe or a socket, and
  `--open` runs `cmd`'s `start` on the corpus's URL alone.
- **Paths.** The host turns the image's `/` paths into `\` under its canonical roots, and the
  sources writer refuses Windows' device names.
- **Sockets.** The blocking-service pool waits for a read with `WSAPoll` and never lets a receive
  time out. A write takes one timeout of at most 30 s, failing the connection when a send times
  out (Windows does not say how many of its bytes left).
- **Sleeping.** A sleep's deadline on the monotonic clock ends through a timer thread of the
  scheduler's own, which waits on that timer for the earliest pending deadline and fires the due
  ones. A 1 ms sleep lasts about 2 ms in place of the system's 15.6 ms tick, without
  `timeBeginPeriod` and without waking the idle workers more often (ADR-024 B.8's note).

The heap on Windows: see [part 5](heap-and-collector.md#the-heap-on-windows).

### The JIT on Windows

See: ADR-036 C.3, B.7; WS-J2a.

- The code region is one section backed by the paging file and mapped twice, writable and
  executable, after the test of the process's Arbitrary Code Guard. Since WS-K80 the section is
  reserved at the limit's size and committed as the region grows (`VirtualAlloc` on both views),
  so that its commit charge is the region's size; the limit stays below 4 GiB there (the unwind
  table's 32-bit offsets). Run on Windows since WS-K80W: a page committed through one view is
  committed in the other, and a growth is charged to the system's commit charge by its size, not
  to the process's private bytes.
- Compiled code reaches a space's words below the reservation's own bump pointer, as the views
  do; under `--low-latency` the predicate's (ii) compares the holder with space 3's reservation's
  carved top, committed as it is carved (WS-Y3's Windows arm, WS-Y5's predicate).
- The region registers its unwind data — the trampolines' frames, compiled code at the entry's
  depth from an `int3` just before it — so that Windows' stack walks pass through compiled code
  (`RtlAddFunctionTable`). The test of ADR-036's notes of WS-J2b and WS-J2c unwinds from every
  instruction of the trampolines and of two golden methods, each compiled as a fresh region's
  first code.

### ARM64, macOS and Linux

Windows on ARM64 is kept compiling by `scripts/check.sh` and pinned to the ARMv8.1
atomics the macOS suites run (ADR-024 A.4, D.4).

`mt-platform` serves macOS and Linux too (D94; ADR-032 D.8; WS-R1P.4): the
machine's memory for the heap's ceiling, its cores by L3 slice for the copy threads' count-up,
the copy threads' placement and the pages a heap gives back, the mappings of the semispaces and of
a process's large stacks (ADR-003), and the continuous clock and the files of an open directory
([above](#foreign-calls)). On Linux `serve`, `mcp` and `run` begin by making the process's table of
open files large, since later every thread that needs a place waits while it grows
(`make_room_for_descriptors`, which needs no foreign function). Each foreign function sits behind a safe wrapper with its `std`-only
fallback (ADR-007's note of 2026-11-12), but for the
open directory's, whose failure is the operation's.
