# corpus

ManyTalk sources in Tonel format, one package per directory, one class per file (ADR-004).
The stage-1 kernel packages arrive with milestone M1d; see `docs/roadmap.md`.

Packages are the source of truth; `manytalk build corpus/ -o build/kernel.mtimage` compiles them
into an image and `manytalk verify` proves the image matches them.

## Packages (stage 1, M1d)

| Package | Contents |
|---|---|
| `Kernel-Objects` | `Object`, `IdentityObject`, `ValueObject`, `UndefinedObject`, `Boolean`/`True`/`False`, `Message`, `Behavior`, `ClassDescription`, `Class`, `Metaclass` |
| `Kernel-Values` | `ValueDescriptor`, `EqualityDomain`, `ValueClass` (façade), `Magnitude`, `Association`, `Character` |
| `Kernel-Numbers` | `Number`, `Integer`, `SmallInteger`, `LargeInteger`, `Fraction`, `Float` — one privileged `#numeric` domain |
| `Kernel-Collections` | `Iterable`, the identity-branch root of the ADR-010 contract (`do:` required, the enumeration protocol derived from it); `Collection` (incl. the pure `sorted:` / `sorted`), `SequenceableCollection`, `ArrayedCollection`, `Array`, `OrderedCollection`, `HashedCollection`, `Set`, `IdentitySet`, `Dictionary`, `IdentityDictionary`; the value root `ValueSequence` (the same contract, method by method) and `Interval` |
| `Kernel-Text` | `String`, `Symbol`, `ByteArray` (values); `StringBuilder`, `ByteBuffer` (owned builders); `Stream` (abstract, under `Iterable`: a consuming `do:`, the read protocol over `next`/`atEnd`/`peek`), `PositionableStream`, `ReadStream`, `WriteStream` (put-only, not iterable), `ReadWriteStream`; the lazy `CollectStream` and `SelectStream` that `collect:`/`select:` on a stream answer |
| `Kernel-Processes` | `Process`, `ProcessorScheduler` (`Processor`: `activeProcess`, `yield`, `checkCancellation`), `Context`, `DynamicBinding`, `ProcessLocal` |
| `Kernel-Closures` | `BlockClosure`, `CompiledMethod` (selector, class, pragmas, protocol `category`, `sourceCode`, `primitiveName`), `CompiledBlock`, `CaptureManifest`, `CapturePlan`, `SafeCallable` |
| `Kernel-Exceptions` | `Exception`, `Error`, `Notification`, `Warning`, the kernel errors, the §4.11.4 categories, `ExceptionSet`, `ExceptionEscapeSchema`, `BlockClosure` handler extension |
| `Kernel-Ownership` | `OwnedRegion`, `RegionControl`, `RegionDescriptor`, `FootprintDescriptor`, `AllocationDomain` |
| `Kernel-Concurrency` | the M2 facilities (ADR-011 C, H.1): `Future` (`state`, `isPending`/`isCompleted`/`isFailed`/`isCancelled`, `value`/`join`/`result`), `Task` (`execute:`, `execute:snapshotting:`, `observation`, `cancel`), the `BlockClosure` extension `future`/`futureSnapshotting:` over `childCreate`; `CancellationCapability`, `Outcome`, `FailureDescription`, `CancellationDescription`, `IndependentFailure` as slice-0 skeletons whose protocol arrives with WS-C |
| `Kernel-Shared` | M2 slice-0 skeletons (ADR-011 E, H.2): `SharedStorage`, `SharedReference`, `SharedStorageControl` |
| `Kernel-Transfer` | M2 slice-0 skeletons (ADR-011 C, H.3): `TransferUnit`, `TransferResult` (read-only descriptors), `TransferReceiver` (the endpoint), `TransferAbandoned` |
| `System` | `SystemDictionary` (`Smalltalk`: globals, `allClasses`, `classNamed:`, the boot phase), `TranscriptStream` (`Transcript`), `Compiler`, `CompilationError`, `RuntimeDiagnostics` (`processes`, `ledgerCounts`, `checkpointTrace`); the stage-2 harness of ADR-011 A.1 and G: `Checkpoint` (`reach:`, `await:`), `ScheduleScript` (`named:`, `checkpoint:`, `checkpoint:in:`, `checkpoint:for:`, `order:before:`, `sequence:`, `thread:sequence:`, `install`, `uninstall`, `isComplete`, `remaining`), `RuntimeFaultInjection` (`failAt:class:nth:during:`, `failAt:class:operation:nth:during:`) |
| `SUnit` | `TestCase` (with `runSchedule:during:` for scripted interleavings), `TestResult`, `TestRunner`, `TestFailure` |
| `Kernel-Tests` | the kernel's own unit tests: `IterableContractTest` (the ADR-010 contract, parameterised by fixture hooks; concrete, its own fixture the literal `Array`) with one subclass per concrete iterable (`OrderedCollectionIterableTest`, `SetIterableTest`, `DictionaryIterableTest`, `IntervalIterableTest`, `StringIterableTest`, `SymbolIterableTest`, `ByteArrayIterableTest`, `ReadStreamIterableTest`, `ReadWriteStreamIterableTest`, `CollectStreamIterableTest`, `SelectStreamIterableTest`), `StreamTest` (lazy transformation streams, the shared read protocol, the `WriteStream` decision), and `SchedulerTest` (the reference executor: futures, scripted interleavings, role-bound checkpoints, cancellation at a park, the virtual clock, the diagnostics, the fault hook) |
| `Conformance-Values` | `ValueEqualityTest` (rows F-34.3-047..054) and its fixture value classes |
| `Conformance-Execution` | `ConformanceExecutionTest` (row F-34.3-001; `CannotReturn`, binding-block and reflective-store rejection) |
| `Conformance-Ownership` | `ConformanceOwnershipTest` (rows F-34.3-015, F-34.3-016; region creation, allocation-domain restoration) |
| `Conformance-ValueEvolution` | `ValueEvolutionTest` (rows F-34.3-119..123, F-34.3-125, F-34.3-126) and the fixtures `ConformanceVersioned`, `ConformanceAccount` |
| `Conformance-SafeCallables` | `SafeCallableTest` (rows F-34.3-144, F-34.3-145, F-34.3-148..153) and the fixture `ConformanceDynamicContext` |
| `Examples-ProgrammingModel` | the §33.6 programming-model examples as documented executable tests: `Example07ValueVersions` (E-33.6-07), `Example10InvocationPrivateCells` (E-33.6-10), fixtures `ExampleMoney`, `ExampleAccount`; narratives in `docs/programming-model/` |
| `Web-Server` | the in-image HTTP/1.1 and WebSocket server (work stream E, ADR-008): `NetListener`, `NetSocket`, `SystemClock`, `SystemEntropy`, `SystemFile` over the `mt-net` primitives (`Web-Server/PRIMITIVES.md`), `HttpServer` (the M1 single-process server loop), `WebSocketConnection`, `SessionToken`, `Json`, `Sha1`, `Base64`, their tests |
| `Web-Tools` | `WebTools` (what `manytalk serve` runs), `ToolSession` (the WebSocket protocol: `eval.evaluate`, `transcript.*`, `session.ping`, and the read-only browsing operations `code.packages`, `code.classes`, `code.class`, `code.protocols`, `code.source` of the system browser), `RecordingConnection` |
| `Web-Assets` | `WebAssets`, the page, scripts and styles of `web/` as `ByteArray` values, generated by `web/embed.py` |

## Conventions

- One package per directory with a `package.st` manifest: an optional package comment (a string in
  double quotes), then `Package { #name : #'Kernel-Values', #requires : [ #'Kernel-Objects' ] }`.
  `#requires` is load order (superclasses first); references between methods are late bound.
  `#globals : { #Processor : #ProcessorScheduler }` asks the image builder to bind a global to a
  new instance of the class.
- One class per file `<Name>.class.st`: the class comment first (a double-quoted string; `""` is
  an embedded quote), then the header dictionary, then the methods. Extensions live in
  `<Name>.extension.st` and start with `Extension { #name : #Name }`.
- Header keys: `#name`, `#superclass` (`nil` for `Object` only), `#category`; identity classes
  `#instVars : [ 'x' ]`, `#classVars : [ ... ]`, `#classInstVars : [ ... ]`, `#type : #variable |
  #variableByte` for indexed layouts; value classes `#kind : #value`, `#fields : [ #x, #y ]`,
  `#equalityKey : [ #x ]` (default: all fields), `#constraints : { #x : #number }` with the
  constraint vocabulary `#number #integer #text #value #identity`; abstract value classes
  `#kind : #abstract`; classes of a privileged exceptional domain (§1.8) `#domain : #numeric |
  #text | #symbol | #bytes | #character` (their descriptor comes from the runtime, `#fields` only
  names slots the compiler must know); exception classes `#escapeSchema : { #tag : #Name,
  #delivery : #typed | #descriptive, #fields : { #field : #kind }, #omitting : { #field : default },
  #causalLimit : 16 }`. A schema accounts for every stored instance variable of the class as a
  field or an explicit omission (§19.11.1; the image builder checks it, `BootErrorKind::Schema`),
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
  there, never in Rust.
