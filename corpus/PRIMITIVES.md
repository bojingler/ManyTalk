# Kernel primitives

This file is the contract between the corpus and the interpreter (the stage-1 kernel of M1c and
the concurrency, scheduling and facility primitives of M2, ADR-011): every `<primitive: #name>`
pragma in `corpus/` (outside the `Web-*` packages, which document their own) names a row here, and
every row is used. `crates/mt-syntax/tests/corpus_syntax.rs` checks both directions.

Conventions:

- Names are symbols, never numbers. A primitive that *fails* falls through to the Smalltalk body of
  its method, which either coerces, signals the documented exception or calls `primitiveFailed`.
  "Fails" below always means that fall-through; "signals" means the primitive itself raises the
  exception before any effect.
- Several methods may share one primitive. The primitive then dispatches on the sending method's
  selector (`integerArithmetic` performs `+`, `-`, `*`, `//`, ...) or arity (`blockValue` evaluates
  with as many arguments as the method has). The receiver and arguments are those of the method.
- A primitive that re-enters Smalltalk (`blockValue`, `performWithArguments`, `exceptionSignal`, the
  handler machinery, `compilerEvaluate`) pushes frames and returns to the interpreter loop; no
  native frame lives across a logical suspension point (`docs/development.md`).
- Access to object slots (`instVarAt`, `basicAt`, their `Put` variants, `shallowCopy`,
  `contextTempAt`) goes through the access barrier (ADR-002): a completed value or read-only object
  rejects writes with `ImmutableError`, a runtime-protected object (tag 0) rejects access with
  `OwnershipError`, another owner's region with `OwnershipError`.
- Effect categories are those of spec §30.1: *pure*, *immutable read*, *managed read*, *managed
  write* (includes allocation), *process state* (logical-process state), *authority*, *suspension*,
  *creation* (independent creation), *external*, *reflective modification*, *diagnostics*. A
  category in parentheses is the effect of the code the primitive runs, not of the primitive.
- `TransactionEffectError` is signalled before effect by every primitive marked "forbidden in a
  transaction" (§4.11.5), even when the operation would otherwise complete immediately.

## Objects and reflection

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `identityEqual` | `Object >> == anObject` | true iff same identity object; for a value receiver, value equality (§1.1); false across branches. | never | pure |
| `semanticEqual` | `Object >> = anObject` | Identity receiver: identity equality (a class may override `=` ordinarily). Value receiver: descriptor-driven equality (§1.7.3) or the privileged domain relation (§1.8), never dispatching to methods. | never | pure |
| `semanticHash` | `Object >> hash` | Identity receiver: the identity hash. Value receiver: the definitive semantic hash cached at completion (§1.7.5). | never | pure |
| `identityHash` | `Object >> identityHash` | The definitive identity hash (§2.2); equal to `hash` for values. | never | pure |
| `objectClass` | `Object >> class` | The receiver's class (metaclass for a class). | never | immutable read |
| `objectIsReadOnly` | `Object >> isReadOnly` | true for completed values, literal arrays and other immutable-content identity objects. | never | immutable read |
| `performWithArguments` | `Object >> perform: aSymbol withArguments: anArray` | Sends `aSymbol` to the receiver with the elements of `anArray`; ordinary lookup (including `doesNotUnderstand:`). | `anArray` size differs from the selector's arity, or not an Array / Symbol | (that of the method) |
| `instVarAt` | `Object >> instVarAt: index` | The `index`-th named slot through the barrier. | index out of 1..instSize; `OwnershipError` for protected receivers | managed read |
| `instVarAtPut` | `Object >> instVarAt: index put: anObject` | Stores into the `index`-th named slot through the barrier. Completed values, construction storage and read-only objects signal `ImmutableError`. | index out of range | managed write |
| `basicAt` | `Object >> basicAt: index` | The `index`-th indexed slot (pointer, byte or word format) through the barrier; bytes answer Integers. | index out of 1..basicSize, receiver not indexable | managed read |
| `basicAtPut` | `Object >> basicAt: index put: anObject` | Stores an indexed slot through the barrier; `ImmutableError` for read-only receivers (literal arrays, values). | index out of range, byte slot given a non-byte, pointer format given nothing admissible | managed write |
| `basicSize` | `Object >> basicSize` | Number of indexed slots; 0 without indexed part. | never | immutable read |
| `basicResize` | `Object >> basicResize: anInteger` | Changes the number of indexed slots of an owned, writable indexed identity object in place (a structural mutation, §4.13.4): slots up to the new size keep their contents, new slots are nil- or zero-filled, slots beyond it cease to exist; identity, identity hash, class and region membership are unchanged. The receiver's layout version advances: a registered range the operation cannot preserve (one reaching beyond the new size) is invalidated atomically, every other registration of the receiver is preserved or invalidated atomically (§4.13.4), and `isValid` reports the outcome. Signals `ImmutableError` for read-only receivers (literal arrays, values, construction storage), `OwnershipError` for protected receivers and non-owners, `BorrowConflict` while a borrow covers the receiver (stage 4), `RegionSealed` for a sealed region, `ResourceExhausted` when growth needs storage that is unavailable; forbidden in a transaction (a layout modification is a synchronisation boundary, §28.3). | not indexable, negative or non-Integer size, or a growth the implementation cannot perform in place (the body signals an Error) | managed write |
| `shallowCopy` | `Object >> shallowCopy` | A new instance of the receiver's class in the current allocation domain with the same slot contents; the copy is writable even if the receiver is read-only; a value answers itself. | protected receivers (`OwnershipError`) | managed write |
| `basicNew` | `Behavior >> basicNew` | Allocates an instance in the selected allocation domain (§4.12.2); for a concrete value class the result is construction storage. | abstract class, class with indexed part, `ResourceExhausted`, `RegionSealed` | managed write |
| `basicNewSize` | `Behavior >> basicNew: anInteger` | Allocates with `anInteger` indexed slots, nil- or zero-filled. | not an indexable class, negative or non-Integer size, exhaustion | managed write |
| `behaviorSuperclass` | `Behavior >> superclass` | The superclass, nil for Object. | never | immutable read |
| `behaviorName` | `Behavior >> name` | The class name as a String. | never | immutable read |
| `behaviorInstVarNames` | `Behavior >> instanceVariableNames` | Array of Strings: the slots declared by the receiver itself. | never | immutable read |
| `behaviorSubclasses` | `Behavior >> subclasses` | Array of the direct subclasses (fresh Array). | never | managed read |
| `behaviorMethodDictionary` | `Behavior >> methodDictionary` | A fresh IdentityDictionary selector -> CompiledMethod of the receiver's own methods (a snapshot). | never | managed read |
| `behaviorMethodAt` | `Behavior >> primMethodAt: aSymbol` | The receiver's own method for `aSymbol`, or nil. | `aSymbol` not a Symbol | managed read |
| `behaviorInstallMethod` | `Behavior >> addSelector: aSymbol withMethod: aCompiledMethod` | Installs the method, bumping the code-modification epoch (§28.3). Signals `ProtectedSemanticsError` when the receiver is a value class and `aSymbol` is `=`, `==`, `hash` or `identityHash`; forbidden in a transaction. | not a Symbol / CompiledMethod, arity mismatch | reflective modification |
| `behaviorRemoveSelector` | `Behavior >> removeSelector: aSymbol` | Removes the receiver's own method; epoch bump; forbidden in a transaction. | no such method | reflective modification |
| `behaviorIsAbstract` | `Behavior >> isAbstract` | true for Object, the branch roots, `#kind : #abstract` classes and every class `basicNew` refuses. | never | immutable read |
| `behaviorCategory` | `ClassDescription >> category` | The `#category` String of the class header. | never | immutable read |
| `behaviorComment` | `ClassDescription >> comment` | The class comment String ('' when none). | never | immutable read |
| `behaviorPackage` | `ClassDescription >> package` | The Symbol naming the package the class was loaded from (its source directory); nil for a class declared at run time, which belongs to no package. | never | immutable read |
| `classVariableNames` | `Class >> classVariableNames` | Array of Strings from `#classVars`. | never | immutable read |
| `metaclassSoleInstance` | `Metaclass >> soleInstance` | The class whose metaclass the receiver is. | never | immutable read |

## Values (§1.7–1.10)

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `valueComplete` | `ValueObject >> complete` | Completes construction storage (§1.9.1): validates every required field, key admissibility (components completed), direct value-to-value acyclicity, embedded references and declared constraints; sets COMPLETED, computes and caches the semantic hash, tags the object as a value; answers the receiver. A completed receiver answers itself. | validation failure → body signals `ValueConstructionError`; nothing becomes visible | managed write |
| `valueFromFields` | `ValueObject class >> fromFields: anArray` | Allocates construction storage, stores `anArray`'s elements into the declared fields in order, completes; one acceptance. | size or kind mismatch, completion failure (body signals `ValueConstructionError`) | managed write |
| `valueDescriptor` | `ValueObject class >> valueDescriptor` | The ValueDescriptor of the concrete value class (an immutable-content identity object created once per descriptor); nil for an abstract class. | never (abstract classes answer nil through the body) | immutable read |
| `valueIsCompleted` | `ValueObject >> isCompleted` | Whether the COMPLETED bit is set (immediates are always completed). | never | immutable read |
| `valueClassDeclare` | `ValueClass class >> named: aSymbol fields: fieldSymbols equalityKey: keySymbols constraints: aDictionaryOrNil` | Validates and establishes a descriptor (distinct fields, key entries name fields without repetition, constraints from `#number #integer #text #value #identity`), creates a fresh nominal domain and a concrete subclass of ValueObject with `#kind : #value`, sealed (ADR-014 §1: no class-side variables, no class-side `initialize`), and publishes it as a code modification (§28.3; ADR-015 H7): the larger `SUBCLASSES` arrays of the superclass and its metaclass and, when needed, a larger `CLASS_TABLE` are allocated first, then with the world stopped the current arrays are re-read, extended and published and the code-modification epoch advances (a preparation another definition made stale is made again), so concurrent definitions keep every entry; returns the class without binding its name. Forbidden in a transaction. | invalid declaration → body signals `InvalidDeclaration` | reflective modification |

## Numbers (privileged `#numeric` domain, §1.8)

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `integerArithmetic` | `Integer >> + - * // \\ quo: rem: bitAnd: bitOr: bitXor: bitShift:` with an Integer argument | Exact arithmetic on any two Integers (SmallInteger or LargeInteger either side), result normalised (SmallInteger whenever it fits). `//` and `\\` floor, `quo:`/`rem:` truncate; `bitShift:` is arithmetic. Division selectors signal `ZeroDivide` for a zero argument. | argument not an Integer (body coerces) | pure |
| `integerCompare` | `Integer >> < > <= >=` with an Integer argument | Exact ordering of two Integers. | argument not an Integer (body coerces) | pure |
| `integerAsFloat` | `Integer >> asFloat` | Nearest binary64, round to nearest even; ±infinity when out of range. | never | pure |
| `smallIntegerMaxVal` | `SmallInteger class >> maxVal` | The largest immediate Integer (at least 2^60 - 1). | never | pure |
| `floatArithmetic` | `Float >> + - * /` with a Float argument | IEEE 754 binary64 arithmetic, round to nearest even; `/` by zero answers an infinity or NaN. | argument not a Float (body coerces) | pure |
| `floatCompare` | `Float >> < > <= >= ieeeEquals:` with a Float argument | IEEE comparisons: any comparison with a NaN is false; `ieeeEquals:` is IEEE `==` (`0.0 ieeeEquals: -0.0` true, NaN never equal). | argument not a Float (body coerces) | pure |
| `floatFunction` | `Float >> sqrt exp ln sin cos arcTan` | The libm function named by the selector, correctly rounded where the platform provides it; NaN for domain errors. | never | pure |
| `floatTruncated` | `Float >> truncated` | The Integer part toward zero, a LargeInteger when needed. | NaN or infinity | pure |
| `floatPrintString` | `Float >> shortestPrintString` | Shortest decimal that round-trips (`1.0`, `0.1`, `1.0e100`, `-0.0`, `Infinity`, `-Infinity`, `NaN`), as a String. | never | pure |

Domain contract implemented by `semanticEqual`/`semanticHash` for numbers (Number class comment):
equality by exact mathematical value across SmallInteger, LargeInteger, Fraction and Float; a Float
denotes the dyadic rational it holds; `0.0 = -0.0`; every NaN equals every NaN; infinities equal
their own sign; hash derived from the canonical exact value (integer or reduced fraction), special
values from their kind.

## Text, symbols, bytes, characters

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `characterFromCodePoint` | `Character class >> value: anInteger` | The immediate Character for a code point 0..16r10FFFF. | not an Integer in range | pure |
| `characterCodePoint` | `Character >> codePoint` | The code point Integer. | never | pure |
| `stringAt` | `String >> at: index` (also Symbols) | The Character at `index`. | index out of 1..size | immutable read |
| `stringSize` | `String >> size` (also Symbols) | Number of Characters. | never | immutable read |
| `stringAsSymbol` | `String >> asSymbol` | The Symbol with the same characters (interning is an unobservable optimisation): looked up and, when absent, inserted under the heap's symbol lock, which the live compiler's interning shares (`compilerEvaluate`), so a name has one Symbol whichever path and worker interned it first; the lock is never held across an allocation. | never | pure |
| `symbolAsString` | `Symbol >> asString` | The String with the same characters. | never | pure |
| `stringEncodeUtf8` | `String >> asByteArray` (also Symbols) | The UTF-8 encoding as a completed ByteArray. | never | pure |
| `bytesDecodeUtf8` | `ByteArray >> decodeUtf8From: start to: stop`, `ByteBuffer >> decodeUtf8From: start to: stop` | The String decoded from bytes `start..stop` (UTF-8; invalid sequences become U+FFFD); `start = stop + 1` gives ''. | bounds not in 1..size (with the empty case allowed) | immutable read (ByteArray), managed read (ByteBuffer) |
| `byteBufferAsByteArray` | `ByteBuffer >> byteArrayFrom: start to: stop` | A completed ByteArray copy of bytes `start..stop`. | bounds | managed read |
| `stringBuilderNextPut` | `StringBuilder >> nextPut: aCharacter` | Appends the UTF-8 bytes of `aCharacter` to the `buffer` slot (slot 1, a ByteBuffer, replaced by a larger one in the same allocation domain when full), increments `byteCount` (slot 2) and `characterCount` (slot 3); answers `aCharacter`. The slot order is the `#instVars` order of the class header. | not a Character | managed write |
| `stringBuilderNextPutAll` | `StringBuilder >> nextPutAll: aString` | Appends every character of a String or Symbol as `stringBuilderNextPut` does; answers `aString`. | not a String/Symbol (body falls back to `do:`) | managed write |

## Processes, contexts, dynamic bindings, process-local state

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `activeProcess` | `ProcessorScheduler >> activeProcess` | The Process owning the current logical execution (§5.2); inside a safe callable, the invoker (§6.9.5). | never | process state |
| `processYield` | `ProcessorScheduler >> yield` | Scheduling safe point and cancellation point (§8.2); may run other processes before returning. | never | suspension |
| `processName` | `Process >> name` | The label String; identity-only observation, open to any holder (§8.11.7). | never | immutable read |
| `processSetName` | `Process >> name: aString` | Relabels the receiver; only the receiver itself (intrinsic authority). | not a String; another process → body signals `OwnershipError` | process state |
| `processPriority` | `Process >> priority` | Base priority Integer (§6.6), the band the scheduler holds for the process now (inherited from the creator, changed by its task's principal through `Task >> priority:`, §8.11.6); receiver must be the active process or the caller must hold an inspection capability (stage 2). | no authority → body signals `OwnershipError` before inspection | process state |
| `processIsTerminated` | `Process >> isTerminated` | Whether a terminal outcome is established (§8.5); same authority rule. | no authority → `OwnershipError` | process state |
| `contextSender` | `Context >> sender` | The logical sender activation, or nil at the bottom (§28.1); never a physical frame. | never | process state |
| `contextMethod` | `Context >> method` | The CompiledMethod or CompiledBlock executing. | never | process state |
| `contextReceiver` | `Context >> receiver` | The receiver of the activation. | never | process state |
| `contextPC` | `Context >> pc` | Bytecode offset of the next instruction. | never | process state |
| `contextHome` | `Context >> home` | The method activation of a block activation (itself for a method); descriptive, no return authority. | never | process state |
| `contextTempAt` | `Context >> tempAt: index` | Argument or temporary `index` (arguments first) through the barrier. | index out of range | managed read |
| `contextTempAtPut` | `Context >> tempAt: index put: anObject` | Stores a temporary; an argument slot signals `ImmutableError` (§6.8.4, ADR-004). | index out of range | managed write |
| `dynamicBindingIsBound` | `DynamicBinding >> isBound` | Whether the current process has a binding for the receiver. | never | process state |
| `dynamicBindingValue` | `DynamicBinding >> privateValue` | The current process's binding. | unbound | process state |
| `dynamicBindingBind` | `DynamicBinding >> privateBind: anObject` | Sets the current process's binding (tentative inside a transaction, §17.3). | never | process state |
| `dynamicBindingUnbind` | `DynamicBinding >> privateUnbind` | Removes the current process's binding. | never | process state |
| `processLocalIsBound` | `ProcessLocal >> isBound` | Whether the current process holds a value (stored, or inherited by the `#copied` rule at creation). | never | process state |
| `processLocalValue` | `ProcessLocal >> privateValue` | The current process's stored value. | unbound | process state |
| `processLocalSet` | `ProcessLocal >> value: anObject` | Stores the current process's value (tentative inside a transaction). | never | process state |

## Blocks, compiled code, safe callables

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `blockValue` | `BlockClosure >> value`, `value:`, ..., `value:value:value:value:` | Activates the block with the method's arguments, synchronously in the current process; a `^` in the block returns from its home if that home is live in this process, otherwise signals `CannotReturn` (§5.4). | arity mismatch (body signals an error) | (that of the block) |
| `blockValueWithArguments` | `BlockClosure >> valueWithArguments: anArray` | As `blockValue` with the elements of `anArray`. | arity mismatch, not an Array | (that of the block) |
| `blockNumArgs` | `BlockClosure >> numArgs` | The arity. | never | immutable read |
| `blockCompiledBlock` | `BlockClosure >> compiledBlock` | The CompiledBlock of the closure. | never | immutable read |
| `compiledBlockNumArgs` | `CompiledBlock >> numArgs` | The arity. | never | immutable read |
| `compiledBlockMethod` | `CompiledBlock >> method` | The enclosing CompiledMethod. | never | immutable read |
| `compiledBlockManifest` | `CompiledBlock >> captureManifest` | The CaptureManifest (an immutable-content identity object, one per CompiledBlock): immutable bindings, mutable cells, self use, home descriptor, nested manifests, non-local-return flag (§6.8.3). | never | immutable read |
| `methodSelector` | `CompiledMethod >> selector` | The selector Symbol. | never | immutable read |
| `methodClass` | `CompiledMethod >> methodClass` | The class or metaclass the method was compiled for. | never | immutable read |
| `methodNumArgs` | `CompiledMethod >> numArgs` | The arity. | never | immutable read |
| `methodCategory` | `CompiledMethod >> category` | The protocol Symbol of the method's `{ #category : ... }` line (the CATEGORY slot, ADR-005 bytecode version 2), or nil for a doit. | never | immutable read |
| `methodSource` | `CompiledMethod >> sourceCode` | The method source String (`pattern body`), or nil in an image built with `--no-sources`. | never | immutable read |
| `methodPrimitiveName` | `CompiledMethod >> primitiveName` | The name Symbol of the method's `primitive:` declaration, or nil for a method without one; `primitive:` is not among `pragmas`. | never | immutable read |
| `methodPragmas` | `CompiledMethod >> pragmas` | A fresh Array of Associations `selector -> Array of literal arguments`, in source order. | never | managed read |
| `safeCallableCreate` | `BlockClosure >> privateSafeCallableUnder: aCapturePlan` (the façade of `asSafeCallable` and `asSafeCallableUnder:`, ADR-013) | Constructs a SafeCallable (§6.9.9): resolves the plan (a `CapturePlan`, or the empty Array of `asSafeCallable`; ADR-011 D.1: an Array of Symbols, `nil` or a `CapturePlan` whose request facets are `nil` or empty) against the manifest, copies immutable bindings after admissibility validation, snapshots the named mutable cells, rejects other mutable cells, captured source closures, borrowed bindings, leases, capabilities, contexts and process-owned mutable storage, rejects a lexical non-local return, records arity; one acceptance, tentative inside a transaction (§6.9.10). | any rejection → body signals `InvalidCapture` | managed write |
| `safeCallableValue` | `SafeCallable >> value`, `value:`, `value:value:`, `value:value:value:` | Invokes the callable synchronously in the current process with a fresh private environment from the template (§6.9.4–6.9.5). | arity mismatch | (that of the body) |
| `safeCallableValueWithArguments` | `SafeCallable >> valueWithArguments: anArray` | As `safeCallableValue`. | arity mismatch, not an Array | (that of the body) |
| `safeCallableNumArgs` | `SafeCallable >> numArgs` | The arity. | never | immutable read |
| `safeCallableCaptureNames` | `SafeCallable >> captureNames` | Array of Symbols naming the template's captures (§6.9.7); never the contents of omitted bindings. | never | immutable read |

## Exceptions and unwinding

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `handlerMarker` | `BlockClosure >> on: exceptionSelector do: handlerBlock` | Never succeeds. Marks the method so that its activations are handler frames: `exceptionSignal` reads `exceptionSelector` (argument 1) and `handlerBlock` (argument 2) from the frame. | always | pure |
| `unwindMarker` | `BlockClosure >> ensure: aBlock`, `ifCurtailed: aBlock` | Never succeeds. Marks the method so that the unwinder, when discarding the frame before its normal completion, evaluates argument 1 once (and marks the frame done so a later normal completion cannot run it again); `ifCurtailed:` frames run it only on unwind. Unwinding happens for non-local return, `exceptionReturn`/`exceptionRetry`, cancellation and termination (§8.3). | always | pure |
| `exceptionSignal` | `Exception >> signal` | Records the signalling activation in `signalContext`, searches the current process's handler frames outward from it for one whose `exceptionSelector handles: self` (an ordinary send; ExceptionSet works), skipping frames already active for this exception, records the handler frame in protected per-exception state and runs `handlerBlock` (`cull:` semantics, 0 or 1 argument) above the signal context under a runtime continuation frame. Normal completion of the handler behaves as `exceptionReturn` with its value; `exceptionResume` makes the primitive answer the resumption value. | no handler accepts (the body then sends `defaultAction`) | (that of the handler) |
| `exceptionReturn` | `Exception >> return: anObject` | Unwinds from the current activation down to the active handler's `on:do:` frame, running marked frames, and returns `anObject` from that frame. | no active handler for the receiver | process state |
| `exceptionRetry` | `Exception >> retry` | Unwinds to the active handler's `on:do:` frame and re-evaluates its receiver block with the handler re-established. | no active handler | process state |
| `exceptionRetryUsing` | `Exception >> retryUsing: aBlock` | As `exceptionRetry`, evaluating `aBlock` in place of the protected block. | no active handler | process state |
| `exceptionResume` | `Exception >> primResume: anObject` | Discards the handler activation (and the frames above the signal context, running marked frames) and answers `anObject` from the `exceptionSignal` (or `exceptionOuter`) that is waiting. Resumability is checked by the Smalltalk caller. | no active handler | process state |
| `exceptionOuter` | `Exception >> outer` | Continues the handler search from the frame below the active handler's `on:do:`; an outer resumption is answered here, an outer return/retry unwinds through the inner handler. | no outer handler accepts (body sends `defaultAction`) | (that of the handler) |
| `unhandledException` | `Error >> defaultAction`, `TestFailure >> defaultAction` | Reports the exception (class, messageText, logical stack) through the diagnostics sink, then terminates the current logical process after running its marked frames (§8.3); under the development tools it opens the debugger instead. Never returns. | never | process state, external |
| `escapeSchemaFor` | `ExceptionEscapeSchema class >> for: anExceptionClass` | The ExceptionEscapeSchema description of exactly that class's established schema (§19.11.2), or nil. | not a class (body answers nil) | immutable read |

## Ownership (§4.12–4.13)

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `regionCreate` | `OwnedRegion class >> create` | Establishes a fresh empty region owned by the current process (or the actor domain of a turn), its RegionDescriptor and its owner-bound RegionControl atomically; answers an OwnedRegion holding both (§4.12.1). Forbidden in a transaction. | exhaustion → body signals `ResourceExhausted` | authority |
| `regionControlDescriptor` | `RegionControl >> descriptor` | The RegionDescriptor of the controlled region. | never | immutable read |
| `regionIsSealed` | `RegionDescriptor >> isSealed` | Whether a transfer unit currently seals the region (§4.17.1). | never | managed read |
| `regionRegisterSubregion` | `RegionControl >> registerSubregionContaining: members` | Checks the caller is the owner, every member is a distinct direct member of the current leaf subdivision, no incompatible borrow covers them and the region is unsealed; then atomically (under the quiescence handshake) reassigns them to a fresh child subregion and answers its FootprintDescriptor (§4.13.2). Signals `OwnershipError`, `InvalidFootprint`, `BorrowConflict`, `RegionSealed`; forbidden in a transaction. | `members` not an Array (body signals `InvalidFootprint`) | authority |
| `regionRegisterRange` | `RegionControl >> registerRangeOf: indexedObject from: first length: count` | Registers the logical slots `first..first+count-1` (count ≥ 0) of a member object as a range footprint recording the layout version (§4.13.3). Signals `OwnershipError`, `InvalidFootprint` (bounds, split unit, not a member), `RegionSealed`; forbidden in a transaction. | arguments of the wrong kind | authority |
| `regionRegisterDisjointRanges` | `RegionControl >> registerDisjointRanges: specifications` | Validates every `{object. first. count}` specification and their pairwise disjointness, then registers all atomically; answers an Array of FootprintDescriptors in order (§4.13.3). Nothing is registered on any failure. | as `regionRegisterRange`, plus overlap → `InvalidFootprint` | authority |
| `regionUnregister` | `RegionControl >> unregister: aFootprintDescriptor` | Invalidates the registration atomically (§4.13.5). Signals `OwnershipError`, `BorrowConflict` (a live lease depends on it), `InvalidFootprint` (already invalid); forbidden in a transaction. | not a FootprintDescriptor | authority |
| `regionRegisteredFootprints` | `RegionControl >> registeredFootprints` | A fresh Array of the currently valid FootprintDescriptors registered in the region (ranges and subregions), in registration order: an owner-only observation of the registration tree (§4.13.1) that grants nothing. | caller is not the owner (body signals `OwnershipError`) | managed read |
| `footprintIsValid` | `FootprintDescriptor >> isValid` | Whether the registration is still established (§4.13.4). | never | managed read |
| `footprintUnion` | `FootprintDescriptor class >> unionOf: footprints` | A union FootprintDescriptor over valid, pairwise disjoint footprints of one region (§4.13.1). | overlap, mixed regions, invalid part → body signals `InvalidFootprint` | managed write |
| `allocationDomainCurrent` | `AllocationDomain class >> current` | The current process's selected allocation authority (RegionControl or lease), or nil for its own region. | never | process state |
| `allocationDomainSelect` | `AllocationDomain class >> privateSelect: anAuthorityOrNil` | Makes the authority the default allocation domain of the current process (§4.12.2): requires the caller to be the authority's principal (`OwnershipError`), rejects a sealed destination (`RegionSealed`) before any allocation; nil restores the process's own region. The binding is transactional (retry restores the entry binding). | not an authority object | authority |

## System

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `globalAt` | `SystemDictionary >> primAt: aSymbol` | The value bound to the global `aSymbol`. | unbound | managed read |
| `globalAtPut` | `SystemDictionary >> at: aSymbol put: anObject` | Binds `aSymbol` (creating the binding) or rebinds it, sealed or not, through the synchronised binding-modification protocol (§1.10, §28.3): code modification (ADR-014 §3). Signals `TransactionEffectError` inside a transaction and `BoundaryViolation` for a value that may not be shared (ADR-011 E.3), both before any effect; then the binding holds the value and is sealed (read-only: an assignment to the global signals `ImmutableError`) and the code-modification epoch advances. Existing objects, descriptors and hashes are untouched. | not a Symbol | reflective modification |
| `globalIncludesKey` | `SystemDictionary >> includesKey: aSymbol` | Whether `aSymbol` is bound. | never | managed read |
| `globalKeys` | `SystemDictionary >> keys` | Fresh Array of the bound Symbols. | never | managed read |
| `bindingsSeal` | `Class >> privateSealClassSide`, `SystemDictionary >> privateSealGlobals` | Seals class-side state and global bindings (ADR-014 §1, §3; §4.9), answering the receiver; idempotent. A class: every class-variable binding not declared `var` becomes read-only (an ordinary or reflective store signals `ImmutableError`, a read is a plain load), and the class side's declarations record becomes read-only, after which a store into a class-side instance variable not declared `var` signals `ImmutableError` before the ADR-011 E.3 validation. `Smalltalk`: every global binding (the manifests' `#globals`, the class names) becomes read-only. Privileged: only the boot process (`Smalltalk bootstrapSeal`, ADR-009) may seal; the run-time code-modification paths (`globalAtPut`, `valueClassDeclare`) seal without it. | another process, inside a transaction, a receiver that is neither a class nor the system dictionary | reflective modification |
| `codeModificationState` | `RuntimeDiagnostics class >> codeModificationEpoch`, `isSealed: aClassOrSymbol` | The code-modification epoch of §28.3 as an Integer (it advances with every method installation and removal and every `Smalltalk at:put:`), or whether the class side of a class or the global binding a Symbol names is sealed (ADR-014). Implementation observations (§31). | an argument that is neither a class nor a bound Symbol (the body signals `KeyNotFound` or `InvalidArgument`) | diagnostics |
| `transcriptWrite` | `TranscriptStream >> primWrite: aString` | Hands the String to the hosting tool's transcript sink (terminal or browser). Inside a transaction signals `TransactionEffectError` (§6.7). | not a String | external |
| `transcriptFlush` | `TranscriptStream >> flush` | Makes everything written so far visible. | never | external |
| `transcriptTake` | `TranscriptStream >> privateTake` | Answers a fresh String with the text the hosting tool's transcript device accumulated since the last take, or `nil` when there is none (ADR-011 C.4, H.5): an external input, like reading a clock. The device is a single-taker mailbox — the in-image web server takes and fans the text out to its browser sessions over per-connection `SharedQueue`s; the CLI device retains at most 1 MiB of untaken text and drops the oldest beyond it. | never | external |
| `compilerEvaluate` | `Compiler class >> evaluate: aString`, `evaluate: aString for: anObject` | Compiles the String as a doit with the host compiler (mt-compiler; `self` is `anObject`, scope its class, or nil and the global scope), installs nothing, and evaluates it in the current process with the caller's authority and allocation domain; answers the value of the last statement. The Symbols the doit's literals name are interned under the heap's symbol lock, as `stringAsSymbol` interns. Forbidden in a transaction (code modification). | syntax, scope or policy error → body signals `CompilationError` | reflective modification, (that of the code) |

## Concurrency and scheduling (ADR-011 A.1, B, C.4, G; M2 slice 1)

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `checkpointReach` | `Checkpoint class >> reach: aSymbol` | Arrive-and-hold (ADR-011 A.1): the arrival is recorded at once; the process holds (a managed wait, a cancellation point when unmasked) while a declared predecessor is pending and is woken by the arrival that completes them. A name no installed script declares (or one bound to another process's role) is unconstrained: a no-op in parallel mode, a seeded yield-or-not decision in reference mode. A re-arrival by the holder passes through once released; a second process at a consumed name, or a frame-context mismatch against `checkpoint:in:`, signals `InvalidSchedule`. | not a Symbol or String | suspension |
| `checkpointAwait` | `Checkpoint class >> await: aSymbol` | Parks until `aSymbol` has been arrived at by any process since the script was installed (or the trace cleared); records nothing. | not a Symbol or String | suspension |
| `scheduleInstall` | `ScheduleScript >> primInstall: name checkpoints: anArray orders: anArray` | Builds the Rust script from `{ name. contextOrNil. roleOrNil }` triples and `{ first. then }` pairs, validates it (unknown, duplicate, self-ordered names, cycles) and installs it runtime-wide; signals `InvalidSchedule` with the validation message, or when a script is already installed. Clears the checkpoint trace. | malformed arrays | diagnostics |
| `scheduleUninstall` | `ScheduleScript >> uninstall` | Removes the installed script, waking every holder; answers whether every checkpoint was arrived at (`nil` without a script). A complete script is recorded for the host's `orders`. | never | diagnostics |
| `scheduleStatus` | `ScheduleScript class >> status` | `{ isComplete. remaining. trace }`: completeness (`true` without a script), the declared names not yet arrived at (topological order) and the names passed since the install, as read-only Arrays of Symbols. | never | diagnostics |
| `processCheckCancellation` | `ProcessorScheduler >> checkCancellation` | An explicit cancellation point (§8.2): delivers a pending request when unmasked (the `ensure:` cleanups run, the process terminates as cancelled); answers the receiver otherwise. | never | process state |
| `processesSnapshot` | `RuntimeDiagnostics class >> processes` | An Array of read-only records `{ pid. name. band. state. waitKind. steps. pool }` for every process the scheduler knows; `state` is `#runnable`, `#running`, `#waiting` or `#terminal`, `waitKind` the logical kind of the wait or `nil`, `pool` `#default` or `#secondary` (the logical association of §6.6). No worker identity, no record index (§31, ADR-006 hook 10). | never | diagnostics |
| `classTableIncludes` | `RuntimeDiagnostics class >> classTableIncludes: aClass` | Whether the runtime's `CLASS_TABLE` (the table the test runner and the image tools enumerate) holds `aClass` and its metaclass at their class indices (§31; a class declared at run time enters it by a code modification with the world stopped, ADR-015 H7). | not a class | diagnostics |
| `collectGarbage` | `RuntimeDiagnostics class >> collectGarbage` | A stop-the-world collection led by the calling worker (§29; ADR-011 A.2): under the parallel executor every other worker parks at a safepoint while the collector moves their objects (ADR-015 H2). Answers the number of collections so far. A GC point. | never | diagnostics |
| `ledgerCounts` | `RuntimeDiagnostics class >> ledgerCounts` | A read-only Array of ten Integers `{ children. childrenCapacity. endpoints. endpointsCapacity. pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits. regions. sharedStorages }` (harness requirement 10; X-27.6.10-01/02, C-6-004). | never | diagnostics |
| `faultInject` | `RuntimeFaultInjection class >> failAt: point class: class operation: op nth: n during: aBlock` | Installs a counting governor (fail the `n`-th allocation of `class` at `point` during `op`, `#any` for every operation) runtime-wide for the block's dynamic extent under a `FaultScope` cleanup frame, evaluates the block and answers whether the governor fired; `#notAvailable` in a build without the cargo feature `fault-injection`. Signals `InvalidArgument` for an unknown symbol, a non-positive `n`, or a governor already installed. | `aBlock` not a block of no arguments | diagnostics |
| `childCreate` | `BlockClosure >> privateSpawnUnder: aCapturePlan transferTo: receiverOrNil on: poolOrNil controlled: aBoolean` (the façade of `future`, `futureUnder:`, `futureTransferTo:[under:]` and `Task class >> execute:[transferTo:][under:]`, ADR-013) | Independent creation (§6.1; ADR-011 C.4): resolves the plan (a `CapturePlan`, or the empty Array of the plain forms; a borrow or allocation request is `InvalidCapture`, which the façades signal before the primitive, §4.21.2), validates the captures and `self` with the boundary engine (`Recipient::Child`; a process-owned object signals `BoundaryViolation`), builds the one-shot environment template with the capture engine (`InvalidCapture` for an unnamed mutable cell or an unknown name; a lexical `^` is admitted and meets `CannotReturn` in the child, §6.8.8), asks the fault hook and reserves a ledger record (`ResourceExhausted`), allocates the `Future` (and the `Task` when `aBoolean`, recording its scheduling permission: `PRIORITY_RANGE` the bands 0 to 2), accepts, creates the child region and `Process` eagerly and schedules it in its creator's band (§6.2: the child inherits the creator's base priority) and pool — `poolOrNil` `nil` keeps the creator's, `#default` and `#secondary` name one (§6.6; ADR-011 H.1) —; answers the `Future` or `Task`. With a `TransferReceiver` the result mode is transfer (§4.18.1, C.6): the receiver must be the current process's (`OwnershipError`) and pending and unbound (`TransferStateError`); its endpoint is bound to this child, whose `TransferResult` is published into escrow at settlement (C.3) while its `Future` completes with `nil`. A denied application allocation after acceptance settles the record with a minimal failure before the child runs (X-27.6.10-02). Signals `TransactionEffectError` inside a transaction, and `InvalidArgument` for a pool designator other than `#default` and `#secondary` or for a secondary pool the VM did not configure (`manytalk --secondary-pool N`; §27.4: a pool without workers is refused before anything is created). | not a block | independent creation |
| `taskObservation` | `Task >> observation` | The attenuated `Future` (§8.11.5). Principal only. | not the principal → body signals `OwnershipError` | process state |
| `taskCancel` | `Task >> cancel` | Records the cancellation request in the shared word and wakes the target (ADR-011 B.4): a waiting child's reissued send delivers it at its safepoint; a terminal target is a no-op. Principal only. The `Task` of a request to an actor whose turn has not started withdraws the message instead (§15.6; ADR-017 D.2): removed from the mailbox, settled `Cancelled` with a fresh `CancellationDescription`, its queue slot handed to a waiting sender; after turn start the request is cooperative as for a child. | not the principal → body signals `OwnershipError` | process state |
## Shared storage, transfer units and endpoints, futures, cancellation capabilities, boundary assessment, failure publication (M2, ADR-011 C.4; `mt-facilities`)

Implemented in `mt-facilities` (ADR-011 E, F) and registered after the kernel table in the
interpreter's primitive registry (`manytalk` assembles it, ADR-011 C.4). "Fails" is the fall-through of the conventions above; the method bodies derive the
documented exception from the observable state (read-only mode, bounds, admissibility), in that
order. Every write into shared storage is boundary validated before any cell is touched
(F-34.3-017), and region-0 stores (`storeGlobal`, `globalAtPut`, class-side slots, slots of
`#globals` instances) are validated by the access barrier itself: a process-owned object,
an ordinary block or an owner-bound capability stored into shared storage signals
`BoundaryViolation` before the store (ADR-011 E.3). A sealed binding (ADR-014: every global and
every class variable not declared `var`, after the boot phase) or a sealed class-side instance
variable refuses an ordinary store with `ImmutableError` first; only `globalAtPut` rebinds a
sealed global, as code modification.

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `sharedStorageCreate` | `SharedStorage class >> managedSize: count initial: initialValue` | Validates `initialValue` for repeated sharing, allocates a runtime-protected storage of `count` versioned cells each `Unlocked(0)` holding it, and answers the owner-bound `SharedStorageControl` (§4.14; ADR-011 E.1). Forbidden in a transaction. | bad count → body signals `InvalidArgument`; inadmissible value → `BoundaryViolation`; exhaustion → `ResourceExhausted` | managed write |
| `sharedAt` | `SharedReference >> at: index` | One linearizable versioned-cell read (1-based; ADR-011 E.2). | index outside `1..size` → body signals `SubscriptOutOfBounds` | managed read |
| `sharedAtPut` | `SharedReference >> at: index put: anObject` | A read-only reference fails first (`OwnershipError`), then the bounds, then `anObject` is validated for repeated sharing (`BoundaryViolation`, F-34.3-017); then the runtime-internal checkpoint `#sharedWriteBeforeAcceptance` (ADR-011 A.1; a hold leaves the cell unwritten and the reissued send re-validates) and only then the cell is written (CAS to `TxLocked`, store, release `Unlocked(max(GVC, old) + 1)` without ticking the clock). Answers `anObject`; the cell is unchanged after any failure. | as listed | managed write |
| `sharedReadOnly` | `SharedReference >> readOnly` | A read-only reference to the same storage; not reversible (§4.14.3). | never | managed write |
| `sharedSize` | `SharedReference >> size` | The cell count. | never | immutable read |
| `sharedMode` | `SharedReference >> mode` | `#readWrite` or `#readOnly` (`isReadOnly` derives from it). | never | immutable read |
| `sharedControlReference` | `SharedStorageControl >> readWrite`, `readOnly` | The references, for the principal only (dispatches on the selector). | not the principal → body signals `OwnershipError` | managed write |
| `transferUnitDefine` | `TransferUnit class >> define: anOwnedRegion` | Seals the region for a transfer unit (`tables.seal`, §4.17.1) and answers the read-only `TransferUnit` descriptor naming the region and the unit id. Forbidden in a transaction. | not an `OwnedRegion` → body signals `InvalidArgument`; sealed → `RegionSealed`; not the owner → `OwnershipError` | authority |
| `transferUnitUnseal` | `TransferUnit >> unseal` | Dissolves the unit while the region is neither in escrow nor being accepted (§4.17.3); owner only — after a completed transfer, the recipient. | dissolved → body signals `TransferStateError`; not the owner → `OwnershipError` | authority |
| `transferResultCreate` | `TransferResult class >> root: anObject unit: aTransferUnit` | The read-only transfer-result descriptor (§4.18.2, §33.5; `mt_core::layout::transfer_result`, tag VALUE): `anObject` must be storage in the unit or a value, shared or protocol object (signals `BoundaryViolation`); the unit's outgoing references are validated at publication (§4.17.2). Transfers nothing. Forbidden in a transaction. | not a `TransferUnit` → body signals `InvalidArgument`; dissolved → `TransferStateError`; not the owner of the whole region → `OwnershipError`; transaction → the body's `OwnershipError` (indistinguishable before M5) | managed write |
| `transferReceiverCreate` | `TransferReceiver class >> new` | A `Pending` endpoint record bound to the current process's domain (§4.18.1; ADR-011 C.4, C.6) and its runtime-protected handle; the fault hook (`FaultOperation::EndpointCreate`) and the ledger are asked before the handle is allocated, so a failure leaves nothing behind. Forbidden in a transaction. | admission → body signals `ResourceExhausted` | authority |
| `transferState` | `TransferReceiver >> state` | `#pending`, `#ready`, `#claimed`, `#abandoned`, `#failed` or `#cancelled` (§4.18.4); every transition writes it, so any holder reads it (harness requirement 3). | not a receiver | process state |
| `transferClaim` | `TransferReceiver >> privateClaim` (`claim` adds the `#claimAccepted` checkpoint) | Recipient only, checked before inspection (§8.11.8); forbidden in a transaction. `Pending` → parks (`WaitReason::Claim`; a cancellation point that cancels nothing else, §4.19.1); `Ready` → `#claimBeforeAcceptance`, then indivisibly the unit leaves escrow into the recipient's domain (`AuthorityTables::claim_escrow`, still sealed, §4.17.3), caches are flushed, record and handle become `Claimed` with the root as `RESULT`, and the root is answered (§4.19.2); `Claimed` → signals `AlreadyClaimed`; `Abandoned` → signals `TransferAbandoned`; `Failed` → delivers the producer's safe failure exactly as `futureValue` (F.3); `Cancelled` → delivers cancellation (§4.19.3). | not the recipient → body signals `OwnershipError`; transaction → `TransactionEffectError` | suspension |
| `transferAbandon` | `TransferReceiver >> abandon` | Recipient only; forbidden in a transaction. After `#abandonBeforeAcceptance`: `Ready` → `Abandoned` and managed discard of the unit (`AuthorityTables::discard`, `Domain::Discarded`, counted in `ledgerCounts`; §4.20.1–4.20.2); `Pending` → `Abandoned` and a cancellation request to the producer, whose later result goes straight to discard; `Abandoned`, `Failed`, `Cancelled` → no-op; `Claimed` → signals `TransferStateError` (§4.20.3). Answers the receiver. The record is freed once the producer has settled (§4.20.4). | not the recipient → body signals `OwnershipError`; transaction → `TransactionEffectError` | authority |
| `futureState` | `Future >> state` | `#pending`, `#completed`, `#failed` or `#cancelled` (a Level 0 observation barrier). | not a Future | process state |
| `futureValue` | `Future >> value` (`join`, `result` forward to it) | Parks while pending (`WaitReason::Future`; the runtime-internal checkpoint `#awaitOutcomeParked` precedes the park); completed → the result; failed → the failure as control (ADR-011 F.3): a `#typed` description is reconstructed (`failureReconstruct` rules: fresh, non-resumable, F-34.3-176/185) and signalled, a `#descriptive` or `#minimal` one is signalled as `IndependentFailure` carrying it (F-34.3-182); cancelled → delivers the cancellation to the observer (`Pending::Terminate(Cancelled)`, §8.8). A SmallInteger minimal record left by settlement (§27.6.4) is materialised into a `#minimal` `FailureDescription` once and written back. Repeated observation re-delivers (§9.3). | not a Future | suspension |
| `futureException` | `Future >> exception` | Parks while pending; completed → `nil`; failed → the failure without delivering it: the fresh typed reconstruction, or the `FailureDescription` for a descriptive or minimal one; cancelled → delivers cancellation. | not a Future | suspension |
| `futureAwaitOutcome` | `Future >> awaitOutcome` | Parks while pending; then a fresh read-only `Outcome` (`VARIANT` `#succeeded`, `#failed` or `#cancelled`; `PAYLOAD` the result, the `FailureDescription` or the `CancellationDescription`, the same identity on every observation, F-34.3-110). Never signals the producer's failure or delivers its cancellation (§9.8.2, F-34.3-107). | not a Future; transaction → body signals `TransactionEffectError` (§9.8.5) | suspension |
| `taskCancellation` | `Task >> cancellation` | A fresh bearer `CancellationCapability` for the task's child (§8.11.4–8.11.5): principal only, a lifecycle-authority operation, forbidden in a transaction; the capability holds the child's record index, the identity hash of the target `Process` and its status (`#active`/`#ended`). | not the principal or transaction → body signals `OwnershipError` | authority |
| `taskPriority` | `Task >> priority` | The child's base priority, a band (`0` low, `1` normal, `2` high): inherited from the creator, as the principal last set it, kept once the task is terminal (`task_object.PRIORITY`). Principal only. | not the principal → body signals `OwnershipError` | process state |
| `taskSetPriority` | `Task >> priority: aBand` | The task's one scheduling permission (§8.11.6; ADR-011 C.4): with `PERMISSIONS` holding the priority bit and `aBand` an Integer in `PRIORITY_RANGE`, the ledger record, the scheduler slot (`Scheduler::set_band`: a queued child moves into the band at once, a waiting one is queued there when woken, a running one when it next yields or parks) and the handle change together; once the task's outcome is observable it is a no-op for the principal, as cancelling a terminal target is (§8.11.4). Answers the task. Base priority affects latency only (§27.2). Signals `OwnershipError` (not the principal, or a handle without the permission), `TransactionEffectError` (inside a transaction) and `InvalidPriority` (anything but an Integer in the range) before any effect. | not a `Task` | process state |
| `cancellationCancel` | `CancellationCapability >> cancel` (`request` forwards) | Records the cancellation request against the target and wakes it (ADR-011 B.4), by possession alone; a terminal target is a no-op whose status becomes `#ended`. A capability of a request to an actor withdraws a message whose turn has not started, as `taskCancel` does. | transaction → body signals `TransactionEffectError` (§8.11.4) | process state |
| `cancellationIsActive` | `CancellationCapability >> isActive` | Whether the target is not yet terminal (its own status only, §8.11.2); writes `#ended` once it is. | never | process state |
| `cancellationIsRequested` | `CancellationCapability >> isRequested` | Whether a cancellation request is recorded against the still-live target; `false` once it is terminal. | never | process state |
| `boundaryAssess` | `Object >> boundaryAssessmentFor: recipient mode: mode` | `#admissible`, `#inadmissible` or `#requiresValidation` from the boundary engine in assessment mode (Companion §5; ADR-011 D.2): `recipient` is `#child`, `#shared` or a `Future`/`Task`; `mode` is `#repeatedSharing` or `#transfer`. No grant, no reservation. | unknown recipient or mode → body signals `InvalidArgument` | process state |
| `failureEncode` | `FailureDescription class >> of: anException` | The trusted encoder (ADR-011 F.2): the description for repeated observation through the exact class's escape schema, fields read by position, values and surviving references admitted, texts, sequences and the cause chain bounded; a SmallInteger-encoded minimal failure when the description cannot be allocated (§27.6.4). | not an Exception the caller may read → body signals `InvalidArgument` | managed write |
| `failureReconstruct` | `FailureDescription >> reconstruct` | A fresh, non-resumable exception of the schema's class with the decoded fields and omission defaults installed by position and `signalContext` nil (ADR-011 F.3); `nil` for a descriptive or minimal description. | never | managed write |

## Actors (M3, ADR-017 G; `mt-facilities`)

Implemented in `mt-facilities::actors` over the actor machinery of `mt_interp::actors` (turn
start and turn end belong to the executor) and registered after the kernel table, like the
facilities above. An actor is a record of the ledger's actor table with a home region in
`Domain::Actor`, a shareable `ActorReference` and an owner-bound `ActorControl`; every accepted
message is a child record whose turn process starts only when the previous turn ended (§13.1). The
runtime-internal checkpoints are `#actorSendBeforeAcceptance` (inside `actorSend`, before
acceptance: a hold accepts nothing and the reissued send revalidates), `#actorAccepted` (the
façades, one send after the primitive), `#actorTurnStarted` and `#actorTurnEnded` (the entry
method `ActorMessage >> runOn:` of every turn) and `#actorClosing` (inside `actorClose`, before the
transition). Slice A4.0 registered every row as a primitive that fails into its method body.
Since A4.1 `actorSpawn`, `actorSend` (one-way sends and requests; a mailbox full at acceptance
signals `MailboxFull`), `actorState`, `actorName`, `actorControlReference`, `actorCurrent`,
`actorCurrentControl` and `actorMessageRun` are implemented (in `mt_interp::actors`, registered
by `mt-facilities`); `actorClose` arrives with A4.3, the transfer form of `actorSend` with A4.4,
`actorsSnapshot` and `waitChainsSnapshot` with A4.5, and until then they fail into their bodies.
A one-way turn's failure goes to the actor's reporter as `actorFailure:` with an
`ActorFailureReport`; an actor without a reporter writes one line to the host's transcript device,
the stand-in for the `Transcript` service until WS-E4.

| Name | Receiver / arguments | Semantics | Failure | Effect |
|---|---|---|---|---|
| `actorSpawn` | `Actor class >> privateSpawn: aBehaviourClass spec: anActorSpecOrNil` (the façade of `spawn:` and `spawn:with:`) | Independent creation (ADR-017 E.1): validates the spec (an `ActorSpec` or `nil`: name a String or `nil`, capacity a positive Integer or `nil`, admission `#reject`/`#wait`, pool `#default`/`#secondary`, priority 0–2, reporter an `ActorReference` or `nil`, arguments admissible for the actor), asks the fault hook (`FaultOperation::ActorSpawn`) and reserves an actor record and one child record, allocates the reference, the control and the init message, accepts the actor, creates its home region (`Domain::Actor`), accepts the init message and starts its turn (`aBehaviourClass newActorBehaviour: arguments`; the result becomes the behaviour); answers the `ActorControl`. Signals `TransactionEffectError`, `InvalidArgument`, `BoundaryViolation` and `ResourceExhausted` before any effect. | not a class | creation |
| `actorSend` | `ActorReference >> privateSend: aSymbol arguments: anArray kind: aKind` (`#send` answers the receiver, `#request` a `Task`), `privateRequest: aSymbol arguments: anArray transferTo: aTransferReceiver` (a request in transfer-result mode) | The admission sequence of ADR-017 B.2: a live actor (`ActorUnavailable` unless `#accepting`), the arguments validated with `Recipient::Actor` (`BoundaryViolation`), capacity (`MailboxFull` for a rejecting mailbox; a waiting mailbox parks the sender with `WaitReason::Mailbox` until a slot is handed to it, B.5), the fault hook (`FaultOperation::ActorSend`) and one child record (`ResourceExhausted`), the message object with its runtime-protected argument Array — and for a request the `Future` and the `Task`, whose principal is the sender and whose priority cannot be changed (§13.3) — then `#actorSendBeforeAcceptance` and the acceptance under the actor's lock (§15.2). An idle actor's turn starts at once. Signals `TransactionEffectError` inside a transaction. | not a selector and an Array of its arity | creation |
| `actorClose` | `ActorControl >> close` | The authorized termination request of §15.7 (ADR-017 E.2): the principal of the control or a turn of the actor (`OwnershipError` otherwise); `#actorClosing`, then `#closing` is linearized under the actor's lock, pending senders are woken (`ActorUnavailable`), queued requests fail with `ActorTerminated`, queued one-way messages are reported `#discarded`, the active turn's cancellation is requested, and `#terminated` follows at the turn's end (at once without one). A terminated actor is left alone. Signals `TransactionEffectError` inside a transaction. | not a control | authority |
| `actorState` | `ActorReference >> state`, `ActorControl >> state` | `#accepting`, `#closing` or `#terminated` from the actor record. | not a reference or control | process state |
| `actorName` | `ActorReference >> name` | The spawn name (a String) or `nil`. | not a reference | immutable read |
| `actorControlReference` | `ActorControl >> reference` | The actor's `ActorReference`; the control's principal only. | not the principal → body signals `OwnershipError` | process state |
| `actorCurrent` | `Actor class >> current` | The reference of the actor whose turn the current process runs, or `nil` outside a turn. | never | process state |
| `actorCurrentControl` | `Actor class >> currentControl` | A fresh `ActorControl` of the running turn's actor whose principal is the turn (ADR-017 E.2). | outside a turn → body signals `OwnershipError` | authority |
| `actorMessageRun` | `ActorMessage >> privateRunOn: aTarget` | The entry send of a turn (ADR-017 C.5): a flat re-dispatch of the message's selector with its runtime-protected arguments to `aTarget` (the behaviour, or the behaviour class for the init message), like `performWithArguments`. | not an `ActorMessage` | (that of the method) |
| `actorsSnapshot` | `RuntimeDiagnostics class >> actors` | One read-only record per actor `{ name. state. activeTurn. queued. capacity. pendingSenders. turns. failures. referenceHash }` (§31.1; ADR-017 F.1): counts and pids, never contents. | never | diagnostics |
| `waitChainsSnapshot` | `RuntimeDiagnostics class >> waitChains` | The known wait chains `{ edges. cycle }`, each edge `{ pid. actor. waitKind. request. target. targetPid. known }` (§31.1; ADR-017 F.2); taken with the world stopped under the parallel executor. | never | diagnostics |
