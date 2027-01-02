# 9. Bootstrap phases and the ManyTalk-native corpus

**Modules:** `crates/mt-boot` · `crates/mt-boot/src/image.rs` · `crates/mt-boot/src/declared.rs` ·
`crates/mt-boot/src/projection.rs` · `crates/manytalk/src/build.rs` ·
`crates/mt-interp/src/primitives` · `crates/mt-interp/src/class_order.rs` ·
`crates/mt-interp/src/subclasses.rs` · `crates/mt-interp/src/kernel_classes.rs` ·
`corpus/Kernel-Objects` · `corpus/Kernel-Collections` ·
`corpus/Kernel-Numbers` · `corpus/Kernel-Text` · `corpus/Kernel-Exceptions` ·
`corpus/Kernel-Closures` · `corpus/Kernel-Values` · `corpus/System` · `corpus/SUnit` ·
`tools/baseline_check.py` · `tools/literal_arrays.py`

The image is built from the corpus's Tonel sources in three phases: Rust lowering, an in-image boot
that runs the corpus's own initialisation, and self-hosting, reached as the in-image compiler and
its fixpoint. Build-time initialisation lives in the corpus, so no run initialises anything at its
start. The corpus is ManyTalk-native: kernel protocols written for the runtime's facilities, under
the well-known class and method names.
[ADR-009](../../maintain/adr/ADR-009-bootstrap-phases-and-native-corpus.md) governs the phases (accepted
2026-10-17); ADR-021 B governs self-hosting and ADR-021 E the baseline.

## The three phases

Each phase hands a heap to the next:

1. **Rust lowering** (`mt-boot`). The corpus is read, compiled and lowered into a pre-boot heap:
   classes, methods, literals, descriptors, escape schemas, globals, special objects. Nothing in
   this phase runs Smalltalk, so the instances bound to the packages' `#globals` have `nil`
   fields.
2. **In-image boot** (`manytalk build`, ADR-009 phase 2). The interpreter starts on that heap and
   sends `Smalltalk bootstrap` from a privileged shared-region process, whose allocations carry
   `IMAGE_SHARED_TAG` and are readable by every later process. The corpus method initialises the
   globals (`bootstrapGlobals`), runs the class-side `initialize` methods (`bootstrapClasses`)
   and checks the image (`bootstrapCheck`). A global that a manifest declares with `nil` gets its value from such a
   method, by an assignment, before the globals are sealed: `EvaluationWaitSeconds`, 600, in `EvaluationWait
   class >> initialize` (D267). The boot process is dropped and the image is saved
   with the `BOOTED` flag.
3. **Self-hosting** (M7; ADR-021 B.3, B.4), reached as a **mechanism and a fixpoint**. The
   in-image compiler (`Kernel-Compiler`, [part 7](syntax-sources-image.md#the-in-image-compiler))
   compiles every method the tools install: the browser's save, a class defined at run time, a new
   version ([part 10](web-tools-and-mcp.md)). The bootstrap fixpoint recompiles
   every method of the corpus in the image, the generated ones included, to the bytecode `build`
   installed, byte for byte: 0 differences (`manytalk verify <corpus> <image> --fixpoint
   --parallel`, the release gate's step 2).

Build-time initialisation therefore lives in the corpus, never in Rust, and never at run start:
`run`, `test` and `serve` initialise nothing.

**An application's build** (`build --project`, ADR-035 B.7). The boot sends `bootstrapExcept:`
with the application's class names. Its walk of the hierarchy looks each class it visits up by the
name it was defined under (`Behavior nameOf:`) in a dictionary of the application's classes and
compares by identity, so the privileged process sends an application class nothing and the walk
is linear in the classes (WS-K94; the size audit's F22). The load step after it installs each
method from the host: `ImageView`'s lookups probe the hashed symbol table (ADR-038 B) and a class's
hashed method dictionary (ADR-039; WS-M1) and search the sorted globals table in place, and the
live compiler's classes take `ScaledDecimal` from the session's values (F23).

**Phase 3's limits.** `manytalk build` keeps the Rust lowering of phase 1 to build the image (the
administrator's decision D37, question 14: the fixpoint only, a self-hosted build deferred,
ADR-009's phase 3 amended), and doits stay on the Rust compiler (question 13). Parcels (M10) will
be the first build-time users of the in-image path. ADR-021 was accepted as built (D39), its
sixteen questions decided by D37.

## The corpus

The corpus is ManyTalk-native rather than an import of a standard library:

- kernel protocols adopt shared storage, values, safe callables, structured concurrency, actors
  and transactions as the milestones deliver them (the per-milestone table is in
  `corpus/README.md`);
- methods are written to be Level 0-friendly: pure or immutable-read wherever possible,
  barrier-free hot paths, stated effects;
- class concepts are reconsidered under the well-known class and method names, so existing
  application code keeps working;
- classic behaviour the kernel deliberately lacks is logged in `docs/use/compatibility-plan.md` for a
  deferred compatibility parcel rather than built into the kernel.

## The classes the runtime knows by name

The runtime makes and reads instances of kernel classes, signals them and sends to them. The image's
table of well-known classes has 83 of them by position. Some forty others it knows by name
(`KERNEL_CLASSES` in `mt-interp/src/kernel_classes.rs`): the errors it signals, `RegionDescriptor`,
`CapturePlan`, `ChangeJournalBinding`, whose bindings go along with a message, and the like. Each is the first class of its name in the heap's class table, found
once, when the session begins, and `Interpreter::global_class`, `signal_named` and
`is_kind_of_global` answer from that table
([ADR-014](../../maintain/adr/ADR-014-sealed-class-side-state-and-system-services.md)'s amendment on the
runtime's own names).

- **A program that binds such a name to something else, or removes it,** changes nothing for the
  runtime. The kernel's Smalltalk code follows the binding like any code.
- **The compiler at run time** finds its classes by the same rule (`ImageView::kernel_class`), so that it
  and the runtime never hold two different ones.
- **An application** may remove such names in its load step: its image is saved, opens and runs.
- **`FieldRemoved`** is there for a changed class layout: old code goes to a variable that is
  removed, whatever has its name now
  ([part 7](syntax-sources-image.md#code-under-a-changed-class-layout)). Nothing signals it yet.
- **A new name** goes into the table. A debug build ends at one that isn't there, and
  `every_class_the_runtime_names_is_in_the_table` finds it in the sources.
  `nobody_asks_the_globals_for_a_class_of_the_kernel` counts the places that ask for a global.

## Letters and case

What is a letter, and which one is its capital, the runtime asks Rust's standard library (`primitives::text`), so there is
no table of Unicode of its own and no dependency for one.

- **`characterProperty`** answers `isLetter`, `isUppercase` and `isLowercase`, and **`characterCase`** the two conversions of a Character: one
  character for one, itself where the mapping has several. **`stringCase`** maps a whole text and may change its length.
- **The compiler's letter is the same one:** the lexer and `isLetter` both ask `char::is_alphabetic`. The image's own `Scanner` approximates it
  beyond Latin-1 (ADR-021).
- **The version of Unicode is that of the toolchain** that built the program (`RuntimeDiagnostics unicodeVersion`). So two builds of one release may
  differ in a letter that is new. No image format holds it, and a replica of a TESSERA home applies what the leader computed.
- **Names in protocols stay ASCII:** `WebText lowercase:` for HTTP, and `codePoint < 128` beside `isLetter` in the names of data files, tools, views
  and workspaces.

## Array literals and Arrays

`#( … )` is a `LiteralArray` (Kernel-Collections), a value below `ValueSequence`; `Array` stays the
mutable identity collection (§1.11; ADR-042). The two share the reading protocol, since both roots
have it (ADR-010), and never compare equal.

- **Between them:** `asArray` answers a new mutable Array, `asLiteralArray` the literal with the same
  elements or `ValueConstructionError`. Derived sequences (`collect:`, `,`, `copyFrom:to:`) are Arrays.
- **`isArray`** is the question for "an array of either kind", in the corpus as in the primitives that
  take an Array of arguments, names or specifications (`Interpreter::is_array`). Primitives that write
  into their argument ask for `Array`.
- **A method answers one kind** where its answer is compared: the package manager's classification
  compares a header's lists with a class's, so each of them is an `Array`, the empty one too.
- **`tools/literal_arrays.py`** finds the comparisons a literal takes part in and converts the
  assertions from what the tests saw (ADR-042 G).

## The library's everyday protocol

Three primitives serve selectors the corpus cannot write alone (WS-L1a; D174;
`docs/maintain/archive/library-audit.md`, L1a), a fourth is `copy`'s test for a shared receiver (WS-K72; D178;
"Copies" under the shared regions), a fifth rounds an exact number, and a sixth, `objectIsProtected`
(`Object >> basicIsProtected`), tells a protected runtime object (§28.2; "Protected classes" under ownership). They are appended at the
end of the table, so that no row's index moves.

- **`objectIsInRegion`** (WS-K75; D180), `Object >> basicIsInRegion`, answers whether an object
  is an identity object whose tag names a region's subdivision — the caller's, another
  execution's, region 0's or a shared region's —, a header read with no authority asked:
  `deepCopy` copies such an object (unless its class opts out) and answers every other one as
  itself, its read failing at the barrier when the caller may not read it. It takes the row of
  `objectIsOwned` (WS-L1a, WS-K73's `mt_authority::holds_as_own`), never released, which asked
  whether the caller held the object as its own. `deepCopy` keeps sharing and cycles through
  `DeepCopies` ("Deep copies" under the shared regions). The hashed collections, the weak ones
  included, rebuild from their members' copies, whose hashes are their own. A read-only object is its own deep copy, and its
  `copy` is a new, writable one (§28.2).
- **`objectIsShared`** (WS-K72; D178), `Object >> basicIsShared`, answers whether an object is
  region 0's or a live shared region's (`mt_authority::shares`): `copy` takes such an object's
  copy inside `Transaction atomic:`, and `deepCopy` walks its whole graph inside one.
- **`contextIsLive`, `contextProcess`, `blockHome` and `blockVariableAt`** (§28.1, §6.8.11): whether a context's activation runs, whose it is, and the home
  of a block and what its variables hold for the process that made it. `Context` and `BlockClosure` answer a `HomeDescriptor` where there is no home to show. Who walks a
  stack after an exception was handled, as `TestRunner` does for the cause of another one, asks `isLive` first. Where in its source a context is,
  the compiler's package answers (`sourceRange`, [part 7](syntax-sources-image.md)).
- **`exceptionIsNested`**, ANSI's `isNested`, is a handler search that asks the handlers `outer` would
  ask and runs none: it stops where that search stops (an abort boundary; a task scope's for an
  `Error`) and answers whether one takes the exception (ADR-040 C). `exceptionEnclosingSelectors`, which
  answers the selectors of these handlers, is there for the kernel of an image that 0.11 built.
- **`exceptionResumeEvaluating`**, ANSI's `resignalAs:`, is `exceptionResume`'s unwind with
  `Pending::Resume { evaluate: true }`, in three steps: the frames above the `HandlerRun` frame
  are dropped and their cleanups run; the `HandlerRun` frame is popped without a value, its
  handler armed again by `prune_handlers`; the replacement's signal block is invoked over the
  waiting `signal`, whose value becomes the block's. `MessageNotUnderstood >> sendAgain` uses it with
  a block that sends the message once more.
- **`numberAsFloat`**, `Fraction >> asFloat` and `ScaledDecimal >> asFloat`, answers the nearest
  Float to the exact value (`mt_values::Number::to_f64`). The quotient of the two parts' Floats, the
  method before it, is rounded three times, and is no number when both parts are out of range. The
  runtime's conversion rounds once: it divides to 55 bits, or to a quarter of the least subnormal,
  and keeps a remainder in the last bit.
- **An exception that no handler is handling** (`Process::find_handler`) has no signal to act on:
  the completions, `outer`, `pass` and `isNested` signal `CannotReturn` where they are sent (§5.5.6;
  `Exception >> signalNotActive:`).

`Random` (xoshiro128**, SmallInteger arithmetic only) binds `entropyBytes` itself;
`schedulerSeed` answers a LargeInteger past the SmallIntegers.

**The third root** (ADR-T01 B.1, D.1–D.5, D.11; the decisions T10 and T53 to
T57). `Kernel-Objects` adds `RemoteObject`, a third root under `Object`, which the boot planner
admits (`mt_boot::plan`, F.7), and `RemoteStandIn`, the stand-ins' protocol; `basicNew` refuses
both and `isAbstract` answers true for both. `Object` itself stays refused as a superclass, by
the planner, `classDefine` and the classifier alike, which name the three roots. A resident of a
`RemoteObject` subclass is an identity object of its home's region; outside its home it is a
stand-in ([part 2](object-header.md#formats)), made by `standInNew` alone
(`RemoteStandIn class >> for:oid:timeline:`, which hands it to its class's `objectOfStandIn:`: in a
turn at the object's home TESSERA answers the object) and read by `standInOid` and `standInTimeline`.
A home makes a resident with `privateNewWithOid:` (`residentNew`), so that its identity hash is its
OID's from the start, as its stand-ins' is. Its variables stay as they are while the image runs: the
class side's `layoutAdvice` says why in a pragma, for `PackageManager` to show, and an extension declares its own (ADR-021's
amendment "New variables by the tools"). A
message the protocol does not define goes to the class side's `remoteForward:arguments:to:`, and a
copy to its `remoteCopyOf:mode:in:`; by default both signal `RemoteRouteMissing`, and TESSERA's
packages route them to the home. A deep copy that meets a stand-in (each begins with `LocalDeepCopies`, which
adds nothing to `main`'s walk) walks with `RemoteDeepCopies`, a `DeepCopies`
that defers the stand-ins it meets until its walk is complete and then asks each one's route once.
A member or a key that holds a stand-in is placed after whatever it holds, when none is left that it may hash by.
Where the walk met a stand-in, the collections that stored other objects are rehashed at the end.
TESSERA's route copies in a deeply immutable remote object and refuses a mutable one with
`DeepCopyRefused`, which `deepCopyIfRefused:` answers with its block. `level1Copy` keeps the
stand-ins (`RemoteLevel1Copies`). A graph without stand-ins is copied as before.

## What a failed test says

A failed assertion says the same thing whether it runs in the test itself or in a child of it (the
administrator's decision D245). The rule stands in one place, `TestCase >> runCase`, and all three runners
read its result: `manytalk test`, which looks at the exception that ends the test's process, `TestRunner
isolated` with the tools above it, and `TestResult >> runCase:` in the calling process.

- **What ends the test.** `runCase` evaluates `setUp`, the test and `tearDown` with a `TestEnding`. It is the exception
  selector of the handler around the test, so the search asks it about everything that nothing in the test has
  taken, and it notes an error without handling it. A failed assertion or a skip of the test's own passes on by
  itself. `tearDown` has a handler of its own, since those outside have ended where an exception ends the process
  (§5.4); after an error of the test all that it says is an error, whose message names both.
- **The entries.** `TestEnding` handles a `StructuredFailure`, and an `IndependentFailure`, a
  `TransactionFailure` and `NoResult`, which carry the description of another failure. `CombinedFailureReader`
  goes through what they retain, however deep: the children's failures, the failure of a scope's body, the
  failures of the operation itself. An exception is known by its class, a `FailureDescription` by the class
  that its schema names, or by its class name where it has none, and never by its text or the name of its tag
  (`CombinedFailureReader class >> does:describe:`, which `TestResult` uses as well). What a failure says it
  has left out (`omitted`, `isTruncated`) counts as something other than an assertion, and so does one that
  tells of nothing.
- **The outcome.** Failed assertions alone, or beside skips, are signalled afresh as one `TestFailure`, skips alone as
  one `TestSkipped`, caused by the exception that was read. Its message names the children. With anything
  else among the entries the exception passes on, an error, and its message gets what failed in the children;
  the runtime's report shows that text (`Interpreter::describe_exception`).
- **An assertion in a scope's body** leaves the test first. A `TestFailure` is no `Error`, so the search for a
  handler does not end at the scope (§10.8), and a runner's handler takes it while the children still run.
  Where a child then fails, its failure replaces the transfer that the handler has begun, and reaches the
  test case after it. `TestEnding` therefore keeps an assertion that such a handler takes (`isNested`), and reads
  it with what follows. `TestRunner` and `TestResult` record one outcome for a test, the last, but no
  assertion and no skip replaces an error.
- **In the program** nothing changes: the exception stays a `ScopeFailure`, which neither `on: TestFailure do:`
  nor `should:raise:` takes for an assertion.

## The hashed collections' one walk

`Set`, `Dictionary`, their identity variants, `Bag` (which counts in a `Dictionary`) and the weak
collections probe linearly from `hash \\ capacity`, so a table's slots lie in the order of the
hashes' remainders, which place an entry in every other table too. Taken into another table in that
order the entries fill it from its start, in one run that every probe walks (WS-K100; the size
audit's F25). The cure is the walk, not the probe: `HashedCollection class >> slotsOf:do:` visits up
to 64 slots ascending and a larger table in seven lanes, slots 1, 8, 15 and so on, then 2, 9, 16.

- **One place knows it.** The hashed collections' `do:` and `associationsDo:`, the weak collections'
  and `SharedDictionary`'s over its snapshot of the buckets call it; no other method of the corpus
  reads a table in an order of its own. The host reads two ascending (`host.rs`'s
  `hashed_collection_array`): the Dictionaries of a run-time value class's constraints and
  projection. Lookups, insertions and removals are as they were. `growTo:` rehashes ascending:
  the new table is twice the old one.
- **Weak entries go at a transfer too.** `WeakArray` and `Ephemeron`, and with them the weak collections, lose an entry
  when a collection finds that nobody holds its object, and also when a transfer leaves the object behind in its region
  ([part 3](ownership-and-authority.md#the-quiescence-handshake)). The corpus sees no difference: the slot is `nil`.
- **Positions.** The parallel and transactional operations take theirs from `do:` (`asArray`) before
  the first callback (§11.2, §20.2), so the reference executor and the parallel one agree.
- **The failure exporter** reads the slots itself, sending nothing (§19.11.5):
  `projection.rs`'s `table_walk` is the same order, which `HashedWalkTest` compares.
- **The lists a person or a diff reads are sorted** where they are made (class definitions, Tonel,
  the browser's and MCP's); a collection's own `printString` and inspector follow `do:`.

## The primitive table and the versions

- **Versions.** `manytalk version` prints the image format, bytecode and runtime layout versions
  beside the workspace version (ADR-021 G.2).
- **Placeholder rows.** A placeholder row always fails. It says that it is a placeholder
  (`PrimitiveEntry::placeholder`), never its function's address, which a linker may fold with
  another's (WS-K61); `corpus/PRIMITIVES.md` marks such rows. ADR-021's rows of B.2, C.3, D.3, E.1
  and E.4 (h) began as sixteen placeholders for WS-B6 and WS-A11 (M7.0; ADR-021 K).
- **A row without room for its answer.** Where the length of an answer follows from the arguments, the row asks the heap for it
  first (`Heap::could_hold_bytes` for the product of two large Integers) and computes afterwards. For want of room it fails into its
  method, which signals. Where the limit of the run refuses (ADR-019 B.12, "a limit on what a run allocates"), no row
  fails: it ends with `VmError::AllocationLimit`, and its method does not run.
- **The young space's column** (ADR-037 B.2, ADR-030 D.2; slice WS-Y1, D193, D195). Each row
  carries an `EscapeClass` beside its transaction and Level 0 classes, one byte in the row's padding
  (the row stays 48 bytes): `Freeze`, the default of every constructor — the allocation domain
  freezes before the row runs and the row's allocations are global while it runs —, `Safe` — its
  allocations may go local —, `EscapeArgs` — its receiver's and arguments' closures escape
  first — or, since WS-Y3b, `Handover` — a row that hands other processes its closures and, a
  creation, the creator's dynamic bindings, which escape first, its allocations global while it
  runs, no freeze. The audit read the rows in the census's ranking (WS-GC3: the administrator's
  recorded MCP sequence and the image suite) and gave 77 rows `Safe` (78 with WS-Y3's
  `collectLocalGarbage`, 125 with WS-Y3b's reads of the suite's hottest freezes, 126 with WS-RG's
  `allocationDomainAdmits`, 140 with fourteen of TESSERA's (ADR-T01, table F and B.4), 144 with the four accesses by name of WS-LY5, 147 with the three of letters and case, 148 with `actorSenderBinding`, 150 with the two of a collection's element, 151 with `objectIsProtected`; `Handover` for
  `childCreate`, `actorSpawn`, `scopeFork`, `actorClose`, `sharedStorageCreate` and
  `regionCreate`)
  and 2 `EscapeArgs` (`actorSend`, `sharedAtPut`), each with the reason its code gives in
  `corpus/PRIMITIVES.md`'s "The young space's audit": they take 99.9 % of the primitives' calls in
  both and allocate 94 % of the words the census gives the primitives in the sequence, 88 % in the
  suite. A row is `Safe` when its function stores references only through the store site, keeps
  none past the call in Rust memory but its own process's record (an address kept as a cache's key
  counts), holds one across an allocation only in a root a local collection reads, hands none to
  another domain but through the store site or the boundary engine, and re-enters Smalltalk only by
  frames of its own process; `behaviorMethodDictionary`'s native frame is read with its row, and
  `stringAt` on WS-Y3's fix of the worker's string positions (space 3's recycling count kept in
  the word of the next way, compared at a lookup of a String of space 3, which forgets every way
  at another count). `send_at`'s on twin reads the column around each call (WS-Y3;
  [part 5](heap-and-collector.md#the-process-local-young-space)), and the tests
  (`crates/manytalk/tests/young_space_audit.rs`: the table against the
  registry, each safe row's probe reaching its function and leaving no live word after its calls,
  `stdioReadLine` reached through `manytalk mcp`'s line channel, each escapeArgs row's argument
  reaching another domain as itself, and since WS-Y3 the probes under `--low-latency` with the
  local space's checks on, the retention check around every safe row's call among them — the
  worker's String positions left out of its reading, their epoch being `stringAt`'s fix;
  `objects.rs`' unit test: every reader of `behaviorReadOf` a safe row).
- **The on twin's table** (ADR-037 F.3, ADR-030 J.4 (a); slice WS-Y2, D195 (3)). The registry
  (`PrimitiveRegistry`) holds a second table of the same length after the rows, for `Plain`'s twin
  under `--low-latency`: each row the first table's, but where `LOW_LATENCY_FUNS` gives the
  function `::<PlainLowLatency>` — the rows whose functions store on hot loops in their mode's form
  (`basicAt:put:`, the collections' `at:put:`, `instVarAt:put:`, the string builder's `nextPut:` and
  `nextPutAll:`, `contextTempAt:put:`, `signal`), whose `::<Plain>` form tests nothing. `send_at::<M>` reads
  `entry_low_latency` where `Mode::LOW_LATENCY` holds, a constant, and `entry` otherwise; length,
  lookup, names and effects are the rows'. A row whose function comes to store in its mode's form
  is listed there, or the on twin runs its off form (the unit test holds the table to the list).
  Since WS-Y4 `basicNew`, `basicNew:` and `shallowCopy` are listed for their allocations (the
  reviews RV-Y3's F7, RV-Y4's N3): `::<Plain>` allocates on the global path with no test of the
  switch (and `shallowCopy` fills with none), `::<PlainLowLatency>` on the local route; with no
  `InAttempt` form, their `::<Plain>` serves every other mode, an attempt's objects being global
  and its domain frozen at its entry.
- **`compilerCompile`** is `Compiler compile: aString in: aBehavior classified: aSymbol`, the
  method twin of `compilerEvaluate` over `mt_boot::compile_method_into_image`. It compiles a method
  in a class's scope through the boot's own lowering and installs nothing, equal slot by slot to
  what `build` installed (`crates/manytalk/tests/compile.rs`); the browser's save (WS-E8.1)
  started from it.
- **The declarations record's pairs** (F.1) are read by `mt-core`'s constant and shape,
  `mt-boot`'s lowering, and `mt-interp`'s class-side store and `bindingsSeal` paths.
- **`basicResize`** (§4.13.4; D205; slice WS-PF6 and its review RV-PF6) shrinks an owned object
  by marking it (H0's RESIZED, [part 2](object-header.md#the-two-header-words)) and grows it back
  within its physical size; it refuses with `OwnershipError` a region-0 object, a shared region's,
  a closure and tag 0, and `Object >> basicResize:`'s comment names them. The primitives that spread
  or walk a program's Array — `valueWithArguments:`, `perform:withArguments:`, `fromFields:`, the
  footprint and borrow requests — read its logical size (`Interpreter::logical_len`).
- **Notifications and tool operations.** `SystemChange` has the six kinds of C.7, and
  `ToolSession` the eighteen operation names of D.1, D.3, D.5 and D.7 (`diag.workers` and
  `lifecycle.actors` cut, D37).

**TESSERA's rows** (ADR-T01 F; `corpus/PRIMITIVES.md`,
`corpus/Web-Server/PRIMITIVES.md`). Beside the stand-in's three (above) and the transactions' seven
([part 6](transactions.md#the-attempt-record-and-its-vocabulary)), the kernel table gains:

- **A Float's bytes** (H9; E.2, TESSERA's decision T12): `floatIeeeBytes` and
  `floatFromIeeeBytes`, `Float >> ieeeBytes` and `Float class >> fromIeeeBytes:`, eight IEEE 754
  bytes most significant first over `mt_values::float_ieee_bytes`, every NaN the canonical one.
- **SHA-384** (H6): `sha384Digest`, `Sha384 class >> digest:` and `hexDigest:` in `Kernel-Text`,
  FIPS 180-4 written with `std` alone (`primitives::sha384`).
- **Bulk byte copies** (H11): `byteBufferReplaceFrom`, behind `ByteBuffer >>
  replaceFrom:to:with:startingAt:`, a managed write through the mode
  ([part 3](ownership-and-authority.md#attempt-modes)) that stores what the inherited loop stores,
  overlapping ranges of one buffer included; and the pure `byteArrayCopyFrom`, behind
  `ByteArray >> copyFrom:to:`. Any other input runs the inherited method.
- **Clean blocks** (H10; T18): `blockCleanRefusal`, `blockCleanParts` and
  `methodCleanBlockAtCopying`. A closure is clean when its code and every block nested in it refer
  to no `self`, `super`, instance or class-side variable or `thisContext`, capture no outer `var`
  cell and make no non-local return. `BlockClosure >> cleanParts` answers
  `{ homeMethod. blockIndex. copiedValues }`, the index counted depth first in literal order, and
  `CompiledMethod >> cleanBlockAt:copying:` makes an equal closure from them
  ([part 7](syntax-sources-image.md#capture-and-authority-plans)); a refusal signals
  `CleanBlockError`.

The digest and the copies run whole in the one step of their send, unpolled: an entry of 1 MiB,
the largest a turn hands them, takes milliseconds. The four pure rows and `byteBufferReplaceFrom`
join the kernel table's third column, so Level 0's speculative attempts run them; the
stand-in's and the clean blocks' rows are guards there. The host rows `netConnect`, `netConnectBegin`,
`clockContinuousMicros`, the data directory's seven, the trust suite's ten (H8) and the secured
connections' seven (H7, H8) join `Web-Server`'s, whose `trustVerify` alone is pure and in the third
column
([part 4](processes-and-scheduler.md#system-services-and-the-web-listener-as-actors)).
`CleanBlockError`, `DeepCopyRefused` and `RemoteRouteMissing` have typed escape schemas, so each
crosses a transaction's boundary as itself. Runtime layout version 15 is the stand-in's; the image
format and the bytecode version are `main`'s, 3 and 2.

## Defining classes at run time

The runtime gives the one-writer path and the inspectors what they need (ADR-021 C.3, C.8, L.12,
D.3, D.7, E.1, E.4 e, E.4 h; WS-A11.1; ADR-021 "Implementation notes of slice A11.1"):

- **`mt_boot::define_class`** generalises `define_value_class` to a class of any kind — identity,
  value or abstract value — validated completely before anything is created. A value class's default
  equality key is every field of the chain and its own. An entry that names none and a constraint
  outside the vocabulary are refused with the boot planner's texts. An inherited field keeps the
  constraint that the nearest superclass records for it (ADR-004's amendment of 2026-12-25; [part
  7](syntax-sources-image.md#packages-declarations-and-the-image-format)).
- **The `classDefine` primitive** (`mt-interp/src/primitives/system.rs`) parses an Array of header
  pairs, refuses `Object` and a privileged-domain superclass, publishes the class-table entries
  under the world stop and answers the class unbound and unsealed.
- **The class side** gets the generated `initializeDeclaredBindings` that the boot would generate
  from the same header (`mt_boot::declared`, B7.1's text). The `ProcessLocal`, `DynamicBinding`
  and `WriteOnce` facilities that method would bind are built into region 0 from the rules — a
  literal, or a block as the safe callable `asSafeCallable` makes — so it never runs at run time.

| Primitive | What it does |
|---|---|
| `classSeal` | seals the bindings, re-using `bindingsSeal`'s mechanism |
| `classBind` | links and binds in one publication (a new version rebinds) |
| `classUpdate` | applies the ordinary header changes in place |
| `classReshape` | changes the instance variables of classes whose instances exist ([below](#a-changed-class-layout)) |
| `layoutEpoch` | answers the code epoch that the last of these changes made |
| `globalBinding` | answers the binding objects the literal frames hold |
| `globalRemove` | removes a name under `globalAtPut`'s protocol |
| `behaviorMethodDictionary`, `behaviorSubclasses` | snapshots: read one published version |
| `objectId` | observes ADR-001's lazy ID |
| `ownerOf` | answers an object's domain |
| `tagBudget` | counts the tag space |

- `classUpdate` regenerates the method for an added `local`, `dynamic` or `once` class variable and
  installs it as `behaviorInstallMethod` installs a method, through the same two steps: what the
  method dictionary needs allocated before the world stop, the entry stored within it (WS-M1). Its
  own two steps are apart as well (`PreparedUpdate`), so that a changed layout can take a header's
  changes along (WS-LY3).
- `Heap::collect` keeps the longest pause, the live words and the roots of the last collection
  for `collections`, and a lease record names its region in `RuntimeDiagnostics leases`.
  `leasesIssued` counts the leases that the running process has issued. Since
  WS-E11 `collectionStats` appends the collections by trigger and by pause bucket after its first
  five elements (`mt_heap::SharedHeap::collection_counts`). A collection
  that changes the shape of instances (§28.3) has a count of its own there, `byLayoutChange`.
- WS-E11's two diagnostics (the System view's group D): `transactionStats` (`RuntimeDiagnostics
  transactions`) answers the session's transaction totals, every worker's `TxCounters` summed (the
  retries and the aborts their parts' sums, so that a reading's sums hold), and `jitStats`
  (`RuntimeDiagnostics jit`) the code region's counts as they stand with the exits by cause where
  `MANYTALK_JIT_STATS` merges them, `nil` otherwise; both read-only records, counts only.
- `methodCacheStats` (`RuntimeDiagnostics methodCache`; ADR-039 I, WS-M2) answers the asking
  worker's method cache: the sets in force, whether the switch fixed them, and the count of the
  image's methods, which `classDefine`, `behaviorInstallMethod`, `classUpdate` and
  `behaviorRemoveSelector` keep inside their world stops.
- `localSpaceStats` (`RuntimeDiagnostics localSpace`; ADR-037, WS-Y3) answers the local space's
  counters in `mt_heap::LocalCounters::pairs`' order; WS-Y4 appended the System view's group B —
  the bounds in force, the words the route left global by reason, the slow collections, the
  frames the collections' roots read, the frozen and pooled words, the stops' words — and last
  `topRows`, the `Freeze` rows that froze the most as read-only `{ row. freezes }` records (the
  row's name a Symbol), the earlier elements in their places.
- `lowSpaceStats` (`RuntimeDiagnostics lowSpace`; ADR-032 E.11.4 part 1, WS-LS1) answers the heap's
  low-space levels (`mt_heap::SharedHeap::low_space`) as a read-only record, its state a Symbol
  (`#normal`, `#low`, `#critical`), the rest counts; a diagnostic. Since WS-LS2 `copyThreadStats`
  appends the job slot's refused claims (`refusedClaims`; ADR-032 A.3), the measuring build's
  probe record after it, and the low-space watchers' rows are `mt_facilities`' (`lowSpaceAwait`,
  `lowSpaceWatch`, `lowSpaceUnwatch`, `lowSpaceChanges`;
  [part 4](processes-and-scheduler.md#the-scheduler)).
- `AuthorityTables` keeps a sorted index of each region's valid range registrations, so that
  §4.13.4's disjointness test costs O(log n).

## A changed class layout

See: §28.3 ("Layout modification of identity classes"); ADR-021's amendment of 2027-01-01;
`mt_interp::reshaping`, `mt-interp/src/primitives/layouts.rs`.

`Behavior class >> privateReshape:` gives ordinary identity classes other instance variables while
instances of them exist. In one event every instance of the class and of the classes below it has the new
layout, in whichever region, actor or unit it lies. Nobody's authority is asked and nobody's changes: a lent object
stays lent. No method of an instance runs. `Behavior class >> primReshape:` does the same and announces it:
a record for each class whose header changes, with the properties that do, and one for each method. It refuses an evaluation of an MCP
workspace the change that takes values from objects, or that changes another writer's class.

One change may carry several classes, methods compiled for the new layout, and header changes
(comment, category, package, class variables). It is made whole or not at all:

1. **Before the stop** the plan is made for every class at or below a changed one. The class table says
   which these are, so classes that no name is bound to are among them: a removed one, a retired version,
   one whose definition was given up. What the change may not do is refused here. Then everything is allocated: lists of names,
   methods, larger dictionaries, bindings, and new bytecodes for all code whose slot numbers move
   ([part 2](syntax-sources-image.md)). The methods that come with the change have the numbers of the layout after it. Until the event
   installs them they have no class, so the event of another worker, or a later one where this one is only checked or refused, doesn't
   take them for code of the class. An error of the interpreter on the way refuses the change and ends nothing.
2. **In a clean stop** ([part 5](heap-and-collector.md#collection-rounds)) the plan is made again if code has changed
   meanwhile, and the rest compared: room in the dictionaries, the updated classes. Then the walk counts, and the heap's room is tested.
   Where it isn't enough, the event collects once and asks again. If the walk finds code that nobody had prepared, the event begins
   again with all the code that it found. From the second turn on the other workers wait at the gate, and none of them begins another
   operation unless the gate is opened for a step. So the turns come to an end, and test builds count them.
3. **The stores**: methods, headers, names, class records, the renumbered bytecodes. All machine code goes.
4. **Every root is visited** with the plan open. The undo logs of open attempts ([part 6](transactions.md#conflicts-and-retry))
   and the grants over named variables ([part 3](ownership-and-authority.md)) take their new numbers.
   Temporary footprints over named variables follow them.
5. **The copy** gives the instances their new shape and counts them.
6. The code epoch advances. It is the **layout epoch** from now on (`Interpreter::layout_epoch`): an attempt that
   began before it runs no further instruction. Cached verdicts on authority stay: a process keeps one about a tag alone,
   and never while a range is lent in it, whose numbers are all that the event changes there.

**How long the stop is** goes by the objects that live, not by how many of them change. At full size, 30,000 classes and 50 million
objects (2.4 GB) on 64 processors of a Linux machine in use, two runs on 2027-01-01, in ms:

| The change | The stop |
|---|---|
| a garbage collection, for comparison | 223 to 246 |
| one variable more for 10,000 objects | 266, 361 |
| for 1 million | 251, 303 |
| for 49 million | 311, 333 |
| for the class above all 30,000, which have no objects, with the methods of all of them renumbered | 302, 419 |
| other variables for a class without objects, which copies nothing | 55, 68 |

The process had 5.8 GB at most, twice what lives. Under `--heap-limit 4G` the changes that copy are refused after 1.1 to 1.5 s, in which the heap is collected
once to see whether that helps; nothing has changed then.

**A change is made up from what the classes were.** So it names the layout epoch under which its author read them.
If another change came in between, it is refused with `CodeChangeConflict`, and the author reads again.

**What is refused**, always before any effect: value classes; classes of protected objects, blocks and contexts
and those below them; remote objects, whose homes and replicas would hold different layouts; every class of the kernel's packages,
which is stricter than §28.3 and can't be left by another package's name; a class with an escape schema; a name twice in one layout. A removal is refused as long as a
bound method uses the variable and the change doesn't bring that method anew. And a change that takes one variable away
and brings another has to say (`#renamed`) whether they are the same. It can't give a variable the name of another one that stays.

**Who knows a variable by its number** finds the same one afterwards, or is asked to begin again:

| Who | How |
|---|---|
| methods, blocks, frames that run | renumbered in the event; an access to a removed variable signals `FieldRemoved` |
| undo logs, grants, temporary footprints | translated in the event; a grant over a removed variable covers nothing |
| machine code, inline caches | dropped |
| `instVarNamed:` | looks the name up at each access, in one step with it; a name that is no variable's is an error |
| deep copies | read all variables in one step, and store each copy as soon as it is made, where the object lies that it is the copy of (`basicNamedSlotsAfter:names:`, `basicReplaceNamedSlots:by:from:to:after:`): neither names nor numbers last over the sends in between |
| the inspector | reads all variables in one step, with their names |
| an export projection | refuses a change that takes away or renames a variable that it names |
| a compiler at work | the layout epoch under which it read the class is compared when its method is made |
| `instVarAt:` in a loop | nobody: it sees what is there at that moment |

**The layout stress** (`mt_interp::reshape_stress`, a test build) makes such events all the time while the image's own tests
run: the variables in another order, and some that no program sees ([development.md](../../maintain/development.md)).

## The §34.4 baseline

The performance baseline (ADR-021 E) measures every §34.4 category on a release candidate, at both
code layouts, with D39's checks. It lives in `crates/mt-conformance/benches/RESULTS.md`:

- **The baseline is the last section naming it.** The release gate's step 5
  (`tools/baseline_check.py`) reads the last level-2 section whose heading names the §34.4
  baseline. The section names its commit, and a later change to code, corpus or web makes the
  step ask for a re-measure.
- **Sections of data never name it.** Level 0's numbers behind `--level0` and `--level0=broad`,
  other machines and the studies are data, not checks; their headings do not name the baseline,
  which stays the flag-off one of the release machine (ADR-022 G.1; G.4 and G.5's go/no-go
  tables, ADR-028 L.3 and L.5 for broader Level 0's).
- **The studies** include the platform study (ADR-025; D54, measuring only), the platform levers
  (ADR-026; D60, D61), the levers' follow-ups (ADR-027; D68 to D71), the Level 0 levers
  (ADR-029), and the collector's rounds (ADR-031, ADR-032, ADR-034).
