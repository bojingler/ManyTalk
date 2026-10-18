# corpus

ManyTalk sources in Tonel format, one package per directory, one class per file (ADR-004).
The stage-1 kernel packages arrive with milestone M1d; see `docs/roadmap.md`.

Packages are the source of truth; `manytalk build corpus/ -o build/kernel.mtimage` compiles them
into an image and `manytalk verify` proves the image matches them.

## Packages (stage 1, M1d)

| Package | Contents |
|---|---|
| `Kernel-Objects` | `Object`, `IdentityObject`, `ValueObject`, `UndefinedObject`, `Boolean`/`True`/`False`, `Message`, `Behavior`, `ClassDescription`, `Class`, `Metaclass` |
| `Kernel-Values` | `ValueDescriptor`, `EqualityDomain`, `ValueClass` (façade; `named:fields:equalityKey:constraints:exportProjection:` establishes an export projection with the class, ADR-016 §3), `Magnitude`, `Association`, `Character` |
| `Kernel-Numbers` | `Number`, `Integer`, `SmallInteger`, `LargeInteger`, `Fraction`, `Float` — one privileged `#numeric` domain |
| `Kernel-Collections` | `Iterable`, the identity-branch root of the ADR-010 contract (`do:` required, the enumeration protocol derived from it); `Collection` (incl. the pure `sorted:` / `sorted`), `SequenceableCollection`, `ArrayedCollection`, `Array`, `OrderedCollection`, `HashedCollection`, `Set`, `IdentitySet`, `Dictionary`, `IdentityDictionary`; the value root `ValueSequence` (the same contract, method by method) and `Interval`; `Generator` (ADR-011 H.7: a consuming Iterable whose producer block becomes a `SafeCallable` run in its own `Task`, elements crossing through a `SharedQueue`; `on:`, `on:under:` (ADR-013), `capacity:` (before the first pull; `Error` afterwards), `do:`, `next`, `atEnd`, `peek`, lazy kind-preserving `collect:`/`select:`, `close`) with `GeneratorChannel` (consumer side) and `GeneratorYielder` (producer side, `yield:`, `yieldAll:`) |
| `Kernel-Text` | `String`, `Symbol`, `ByteArray` (values); `StringBuilder`, `ByteBuffer` (owned builders); `Stream` (abstract, under `Iterable`: a consuming `do:`, the read protocol over `next`/`atEnd`/`peek`), `PositionableStream`, `ReadStream`, `WriteStream` (put-only, not iterable), `ReadWriteStream`; the lazy `CollectStream` and `SelectStream` that `collect:`/`select:` on a stream answer |
| `Kernel-Processes` | `Process`, `ProcessorScheduler` (`Processor`: `activeProcess`, `yield`, `checkCancellation`), `Context` (incl. `tempNames`: the bindings a boundary-invoked activation imported, §28.1, F-34.3-041), `DynamicBinding`, `ProcessLocal` |
| `Kernel-Closures` | `BlockClosure`, `CompiledMethod` (selector, class, pragmas, protocol `category`, `sourceCode`, `primitiveName`), `CompiledBlock`, `CaptureManifest` (entries `{ name. level. index }`; `immutableBindingNames`, `mutableCellNames`, `allBindingNames`), `CapturePlan` (ADR-013: the one plan an operation takes with `under:`; three Array facets `snapshotting`, `borrowing`, `allocating` and the derived equality key `snapshotKey`; `snapshotting:`, `snapshotting:borrowing:allocating:`, `,`, `build:` over `CapturePlanBuilder` with `snapshot:`/`snapshotAll:`, `asIndependentPlan`, `printOn:` listing the elements) with `asCapturePlan` on `Object` (`InvalidArgument`) and `Array` (the snapshot shorthand `#(total)`), `SafeCallable` |
| `Kernel-Exceptions` | `Exception`, `Error`, `Notification`, `Warning`, the kernel errors, the §4.11.4 categories, `ExceptionSet`, `ExceptionEscapeSchema` (field kinds include `#projection` and `#described`, ADR-016 §3), `ExportProjection` (the established export-projection descriptor: `for:`, `describing:`, `fields`, `limits`, `kernel` for the built-in projections of the kernel collections and streams, `tagIdentity`), `BlockClosure` handler extension |
| `Kernel-Ownership` | `OwnedRegion`, `RegionControl`, `RegionDescriptor`, `FootprintDescriptor`, `AllocationDomain` |
| `Kernel-Concurrency` | the M2 facilities (ADR-011 C, F, H.1): `Future` (`state`, `isPending`/`isCompleted`/`isFailed`/`isCancelled`, `value`/`join`/`result`), `Task` (`execute:`, `execute:under:`, `execute:transferTo:`, `execute:transferTo:under:`, `observation`, `cancel`), the `BlockClosure` extension `future`/`futureUnder:`/`futureTransferTo:`/`futureTransferTo:under:` over `childCreate` (one `CapturePlan` per operation, ADR-013: independent operations take snapshot entries only); `CancellationCapability` (runtime-protected handle; protocol with WS-F2), `Outcome`, `CancellationDescription` (read-only descriptions), `FailureDescription` (the trusted encoder's output: `tag schema className delivery messageText fields fieldAt:ifAbsent: causes isTyped isDescriptive isOmitted isTruncated`, `reconstruct`, `FailureDescription class >> of:`), `IndependentFailure` (`on:`, `description`, `tag`, `isDescriptive`), `ProjectedDescription` (ADR-016 §3: the value the trusted encoder produces for a `#projection` field — `projection`, `className`, `fieldNames`, `fieldValues`, `fieldAt:ifAbsent:`, `fields`, `marks`, `isTruncated`, `truncationReason`, `isCycle`, `isUnreadable`, `hasNoProjection`, `isInherited`) |
| `Kernel-Shared` | M2 (ADR-011 E, H.2; spec §4.14): `SharedStorage` (`size:initial:`, `managedSize:initial:`), `SharedReference` (`at:`, `at:put:`, `readOnly`, `size`, `mode`, `isReadOnly`), `SharedStorageControl` (`readWrite`, `readOnly`; principal only), the `Object` extension `boundaryAssessmentFor:mode:` (Companion §5); `SharedDictionary` (ADR-011 H.2: one writer by convention, any number of readers through the read-only reference; buckets of immutable `SharedDictionaryEntry` chains; `new:`, `on:`, `at:`, `at:ifAbsent:`, `at:put:`, `at:ifAbsentPut:`, `removeKey:`, `keys`, `size`, `includesKey:`, the Iterable protocol over the values, `readOnly`) and `SharedQueue` (one producer, one consumer, bounded; `new:`, `on:`, `reference`, `nextPut:`, `next`, `nextOrNil`, `peek`, `isEmpty`, `isFull`, `size`; the waits are `Processor yield` polling until a wait primitive exists) — facades are process-owned, only the `SharedReference` crosses |
| `Kernel-Transfer` | M2 (ADR-011 C, H.3; spec §4.17, §33.5): `TransferUnit` (`define:`, `unseal`, `region`, `isSealed`), `TransferResult` (read-only descriptor; the extension `root:unit:` — written against the WS-F2 primitive `transferResultCreate` — and the §33.5 helper `build:`, R-33.5-01), `TransferReceiver` (the endpoint; protocol with WS-F2), `TransferAbandoned` |
| `System` | `SystemDictionary` (`Smalltalk`: globals, `allClasses`, `classNamed:`, the boot phase with `bootstrapSeal`, ADR-014; `at:put:` as code modification), `TranscriptStream` (`Transcript`), `Compiler`, `CompilationError`, the `Class` extension `classVarNamed:` / `classVarNamed:put:` (reflection compiled in the class's scope, so it meets the barrier an assignment meets), `RuntimeDiagnostics` (`processes`, `ledgerCounts`, `checkpointTrace`, `codeModificationEpoch`, `isSealed:`, `isReferenceFree:` — the reference-free mark of ADR-016 §2); the stage-2 harness of ADR-011 A.1 and G: `Checkpoint` (`reach:`, `await:`), `ScheduleScript` (`named:`, `checkpoint:`, `checkpoint:in:`, `checkpoint:for:`, `order:before:`, `sequence:`, `thread:sequence:`, `install`, `uninstall`, `isComplete`, `remaining`), `RuntimeFaultInjection` (`failAt:class:nth:during:`, `failAt:class:operation:nth:during:`) |
| `SUnit` | `TestCase` (with `runSchedule:during:` for scripted interleavings and `skip:` for a test that cannot run in this image), `TestResult` (`runCase:` in-process; `recordOutcome:for:` from an `Outcome`; passes, failures, errors and skips apart), `TestRunner` (in-process by default; `TestRunner isolated` runs each test in its own `Task` and records outcomes through `awaitOutcome`, ADR-011 H.4 — the corpus-side API; `manytalk test` keeps its host driver), `TestFailure`, `TestSkipped` (the skip, with a typed escape schema carrying the reason; `manytalk test` reports it as the status `skipped`, which `tools/conformance_results.py` never counts as passing) |
| `Kernel-Tests` | the kernel's own unit tests: `IterableContractTest` (the ADR-010 contract, parameterised by fixture hooks; concrete, its own fixture the literal `Array`) with one subclass per concrete iterable (`OrderedCollectionIterableTest`, `SetIterableTest`, `DictionaryIterableTest`, `IntervalIterableTest`, `StringIterableTest`, `SymbolIterableTest`, `ByteArrayIterableTest`, `ReadStreamIterableTest`, `ReadWriteStreamIterableTest`, `CollectStreamIterableTest`, `SelectStreamIterableTest`, `GeneratorIterableTest`), `StreamTest` (lazy transformation streams, the shared read protocol, the `WriteStream` decision), `SchedulerTest` (the reference executor: futures, scripted interleavings, role-bound checkpoints, cancellation at a park, the virtual clock, the diagnostics, the fault hook), and the M2 corpus protocol: `SharedQueueTest`, `SharedDictionaryTest`, `GeneratorTest`, `TestRunnerTest` (with `TestRunnerFixture`, whose class variable `'var Armed'` is rebound at run time, ADR-014 §2; the isolated leg waits for `awaitOutcome`), `ContextReflectionTest` (`tempNames`); `CapturePlanTest` (ADR-013: the plan value, its equality, composition, builder and printing, and `InvalidCapture` for a plan with requests on every independent `under:` façade), `ClassSideStateTest` (ADR-014, §4.9, §28.3: sealed class variables and class-side instance variables refuse ordinary and reflective stores, `var` ones stay boundary-validated cells, `Smalltalk at:put:` rebinds a sealed global as code modification, run-time classes are sealed by their definition) with `ClassSideStateFixture` and `ClassSideStateFixtureChild`; the memory-model tests of ADR-015 §6 that the parallel soak runs: `HandOverTest` (owned words and bytes checked after each hand-over between workers) and `SharedCellLitmusTest` (store buffering, message passing, IRIW on shared cells); ADR-016 §2–3: `ReferenceFreeValueTest` (the mark, deep values across futures and shared cells, the walk still bounding identity-bearing values, `#completedValue` in O(1)) with `ReferenceFreeLinkFixture` and `ReferenceFreeFailureFixture`, and `ExportProjectionTest` (descriptors, kernel and run-time projections, typed and descriptive delivery through a future, inheritance, truncation, cycles, no aliasing, no message to the described object, exhaustion) with the fixtures `ProjectionReportFixture`, `ProjectionNodeFixture`, `ProjectionSpecialReportFixture`, `ProjectionOpaqueFixture`, `ProjectionBoundedFixture`, `ProjectionNodeBudgetFixture`, `ProjectionNoisyFixture`, `ProjectionFailureFixture`, `ProjectionDescribedFailureFixture` |
| `Conformance-Values` | `ValueEqualityTest` (rows F-34.3-047..054) and its fixture value classes |
| `Conformance-Execution` | `ConformanceExecutionTest` (row F-34.3-001; `CannotReturn`, binding-block and reflective-store rejection, the ADR-012 assign-once rule of plain temporaries through `Compiler evaluate:` and the reflective-store rejection for a binding slot) |
| `Conformance-Ownership` | `ConformanceOwnershipTest` (rows F-34.3-015, F-34.3-016; region creation, allocation-domain restoration) |
| `Conformance-ValueEvolution` | `ValueEvolutionTest` (rows F-34.3-119..123, F-34.3-125, F-34.3-126) and the fixtures `ConformanceVersioned`, `ConformanceAccount` |
| `Conformance-SafeCallables` | `SafeCallableTest` (rows F-34.3-143..153, F-34.3-157: ordinary blocks inadmissible without `asSafeCallable` — a block answered as a future's result fails the future with a typed `BoundaryViolation` —, owned and owner-bound captures rejected, captured shared references keeping their mode, invocation-private cells, synchronous invocation, reflection limits, result validation) and the fixture `ConformanceDynamicContext`; every test passes (M2) |
| `Conformance-Concurrency` | `ConformanceConcurrencyTest` (rows F-34.3-006, F-34.3-013, F-34.3-106..110, F-34.3-131..133, C-6-001, C-6-002: owned mutable results — the safe boundary failure arrives typed as `BoundaryViolation` (ADR-011 F.3) —, region creation cancelled before and after acceptance at `#regionCreateBeforeAcceptance`, `awaitOutcome` as data, observer cancellation independent of the producer, repeated observations, the §8.11 handles — `Future >> cancel`/`cancellation` refuse with `OwnershipError` —, termination and surviving children); interleaving rows scripted with `runSchedule:during:`, one method per order, roles bound to process names; all 16 tests pass since M2 round 2 |
| `Conformance-Transfer` | `ConformanceTransferTest` (rows F-34.3-017, C-6-003: shared writes validated before mutation, shared references surviving their manager; shared-storage control, globals as shared storage, transfer-unit definition; the endpoint rows F-34.3-011, 026, 028..033, 112, the receiver leg of 146, C-6-010, C-6-015, C-6-016 — publication racing termination and claim, cancellation around claim acceptance, repeated claim, claim/abandonment orders, late completion after abandonment, managed discard, no implicit claim, stale assessments); all 28 tests pass since M2 round 2 — a producer whose outcome a test asserts is spawned with `Task execute:transferTo:` and observed through the task's `observation`, because `futureTransferTo:` answers the receiver (§8.11.3); R-33.5-01 is WS-C's: `TransferResultBuildTest` (the §33.5 helper `TransferResult build:`) |
| `Conformance-Exhaustion` | `ConformanceExhaustionTest` (rows X-27.6.10-01, X-27.6.10-02, F-34.3-027: the §27.6.10 injections through `RuntimeFaultInjection failAt:class:operation:nth:during:`, each asserting the governor fired; all 7 tests pass in the `--features fault-injection` build and skip — `TestCase >> skip: 'needs feature fault-injection'`, the results status `skipped` — without it, so the rows become passing only from the fault-injection build's results file) |
| `Conformance-Closures` | `ConformanceClosuresTest` (rows F-34.3-034..038, F-34.3-041, F-34.3-042 and the future leg of F-34.3-157: capture plans and boundary validation through safe callables and child creation, the `awaitOutcome` legs and the child's reflection protocol); every test passes since M2 round 2 |
| `Conformance-Schemas` | `ConformanceSchemasTest` (rows F-34.3-173..179, F-34.3-182, F-34.3-183, F-34.3-185, F-34.3-186: the trusted encoder and typed/descriptive delivery through `FailureDescription class >> of:` and `reconstruct`, the immutability of an established schema; F-34.3-188, repeated outcome observations through a future's `awaitOutcome` and `value` — the reconstruction `value` signals carries the observer's signal context, never the producer's; every test passes since M2 round 2) and its fixture exception classes `ConformanceTwinA`/`B`, `ConformanceSchemaless`, `ConformanceValidationFailure`, `ConformanceNoisyFailure`, `ConformanceCountingFailure`, `ConformanceValueCarrier`/`ConformanceNoteValue`, `ConformanceDescriptiveFailure`, `ConformanceChainFailure`, `ConformanceResumableFailure`, `ConformancePayloadFailure` |
| `Examples-ProgrammingModel` | the §33.6 programming-model examples as documented executable tests: `Example07ValueVersions` (E-33.6-07), `Example10InvocationPrivateCells` (E-33.6-10), fixtures `ExampleMoney`, `ExampleAccount`; M2 (ADR-011 H.9): `Example09CapturedBlockRejected` (E-33.6-09), `Example11SharedCallableState` (E-33.6-11), `Example21ObservationHandle` (E-33.6-21), and, written against `awaitOutcome`, `Outcome` and the cancellation capability of WS-F2, `Example05AwaitOutcome` (E-33.6-05) and `Example22CancellationDelegation` (E-33.6-22); narratives in `docs/programming-model/` |
| `Web-Server` | the in-image HTTP/1.1 and WebSocket server (work stream E, ADR-008): `NetListener`, `NetSocket`, `SystemClock`, `SystemEntropy`, `SystemFile` over the `mt-net` primitives (`Web-Server/PRIMITIVES.md`), `HttpServer` (the acceptor of ADR-011 H.5: one `Task` per connection, transcript fan-out through `Transcript privateTake` and per-connection `SharedQueue`s), `ConnectionTask` (the task body), `HttpRequestHandler` (routing and the upgrade), `ServerConnection` (the table record), `WebSocketConnection`, `SessionToken`, `Json`, `Sha1`, `Base64`, their tests |
| `Web-Tools` | `WebTools` (what `manytalk serve` runs), `ToolSession` (the WebSocket protocol, run in the connection's task: `eval.evaluate`, `transcript.*` over the session's `SharedQueue`, `session.ping`, the read-only browsing operations `code.packages`, `code.classes`, `code.class`, `code.protocols`, `code.source` of the system browser, `lifecycle.self` and the diagnostics operation `diag.processes` of the processes tool), `RecordingConnection` |
| `Web-Assets` | `WebAssets`, the page, scripts and styles of `web/` (`<mt-browser>`, `<mt-workspace>`, `<mt-transcript>`, `<mt-processes>`) as `ByteArray` values, generated by `web/embed.py` |

## Conventions

- One package per directory with a `package.st` manifest: an optional package comment (a string in
  double quotes), then `Package { #name : #'Kernel-Values', #requires : [ #'Kernel-Objects' ] }`.
  `#requires` is load order (superclasses first); references between methods are late bound.
  `#globals : { #Processor : #ProcessorScheduler }` asks the image builder to bind a global to a
  new instance of the class. `#temporaries : #classic` compiles the package's plain temporaries
  as Smalltalk-80 cells (ADR-012 §6, for unconverted code), and `#classVariables : #classic`
  keeps every class-side variable of the package a mutable cell that is never sealed (ADR-014
  §6); the default `#immutable` applies to every package of the corpus for both (`manytalk
  inspect corpus` lists the policies).
- One class per file `<Name>.class.st`: the class comment first (a double-quoted string; `""` is
  an embedded quote), then the header dictionary, then the methods. Extensions live in
  `<Name>.extension.st` and start with `Extension { #name : #Name }`.
- Header keys: `#name`, `#superclass` (`nil` for `Object` only), `#category`; identity classes
  `#instVars : [ 'x' ]`, `#classVars : [ 'Count', 'var Armed' ]`, `#classInstVars : [ 'origin',
  'var visits' ]` (ADR-014: a class-side variable is a constant, bound by the class-side
  `initialize` and sealed after the boot phase; the marker `var` inside the entry declares a
  mutable one, whose writers the class comment names), `#type : #variable | #variableByte` for
  indexed layouts; value classes `#kind : #value`, `#fields : [ #x, #y ]`,
  `#equalityKey : [ #x ]` (default: all fields), `#constraints : { #x : #number }` with the
  constraint vocabulary `#number #integer #text #value #identity`; abstract value classes
  `#kind : #abstract`; classes of a privileged exceptional domain (§1.8) `#domain : #numeric |
  #text | #symbol | #bytes | #character` (their descriptor comes from the runtime, `#fields` only
  names slots the compiler must know); exception classes `#escapeSchema : { #tag : #Name,
  #delivery : #typed | #descriptive, #fields : { #field : #kind }, #omitting : { #field : default },
  #causalLimit : 16 }`; any class `#exportProjection : { #fields : { #field : #kind },
  #limits : { #depth : 32, #nodes : 20000, #bytes : 1048576, #sequenceLength : 100 } }`
  (ADR-016 §3: validated completely when the class is established; a kernel collection or
  stream has a built-in one and declares none). A schema accounts for every stored instance
  variable of the class as a field or an explicit omission (§19.11.1; the image builder checks
  it, `BootErrorKind::Schema`),
  except the runtime-handled exception-control fields `signalContext` and `cause`, which are
  never payload and need no omission (ADR-011 F.2; listing `signalContext` under `#omitting`, as
  the M1 classes do, is accepted and redundant).
- Every method is preceded by `{ #category : #accessing }`; the pattern follows Tonel:
  `Point >> + aPoint [ ... ]`, `Point class >> x: ax y: ay [ ... ]`.
- Standard Smalltalk-80 syntax only (ADR-004): immutable locals are binding blocks
  `[:x | ...] value: expr` (the kernel uses the form in `Object>>printString`,
  `HashedCollection>>growTo:` and `TestCase class>>run`); `#( )` literals are read-only identity
  Arrays; string, symbol and byte-array literals are values; brace arrays are `Array with:...`
  sugar.
- Temporaries (ADR-012): a plain `| x |` is an assign-once binding (one assignment statement in
  its own scope, before any read or capture — the binding block above at that statement),
  `| x := expr |` an initialised binding, `| var x |` a mutable cell (accumulators, loop
  counters, anything a block assigns). Bindings cross boundaries by copy without a capture plan;
  plans name `var` cells only — `manytalk lint corpus` reports an entry that names a binding. The
  corpus was converted with `manytalk convert corpus --in-place` (2026-10-17); converting it again
  changes nothing (`crates/mt-boot/tests/temporaries.rs`). Tests whose subject is a snapshot
  declare their cells `var`.
- Capture plans (ADR-013): an operation that crosses a boundary has a plain form and one `under:`
  form whose argument is a `CapturePlan` or anything answering `asCapturePlan` — `[ ... ]
  futureUnder: #(total)`, `Task execute: b transferTo: r under: plan`, `asSafeCallableUnder:`,
  `Generator on: b under: plan` (then `capacity:`). Write the literal shorthand where the names
  are known (the lint checks it against the block's manifest); compose with `,` or build with
  `CapturePlan build: [ :plan | plan snapshot: #total ]`. Never put a plan facet in a selector:
  `manytalk lint corpus` reports a keyword-per-facet selector (`futureSnapshotting:`) and
  `--fix` rewrites it.
- Primitives are `<primitive: #symbolicName>` pragmas with a Smalltalk fallback body; every
  name is documented in `PRIMITIVES.md`, which the test `crates/mt-syntax/tests/corpus_syntax.rs`
  cross-checks together with the syntax of every method.
- Conformance tests are SUnit `test*` methods carrying `<conforms: 'F-34.3-047'>` pragmas
  (docs/conformance.md).
- The corpus is not an import of a standard library (ADR-009 Decision 3): class concepts are
  reconsidered from the ManyTalk perspective under the well-known names, methods are written to be
  Level 0-friendly (pure or immutable-read wherever possible; no barriers in hot paths; effects
  stated), and classic behaviour the kernel deliberately lacks is logged in
  `docs/compatibility-plan.md` for the deferred compatibility parcel.
- Boot phase (ADR-009): the image builder runs `Smalltalk bootstrap` in the privileged boot process
  before saving; initialisation of `#globals` instances and class-side `initialize` methods belong
  there, never in Rust. `bootstrapSeal` then seals class-side state and every global binding
  (ADR-014): no lazy initialisation (`^ Default ifNil: [ Default := ... ]` fails after sealing),
  no assignment to a global (`Smalltalk at:put:` rebinds one, as code modification), mutable
  class-side state only as a `var` declaration with a named writer.
