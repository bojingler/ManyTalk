# ADR-014: Sealed class-side state, `var` class variables, and system services

Status: Accepted (the administrator's approval 2026-10-17: "I confirm var for mutable class
variables. Please proceed with ADR-014 as suggested" — constants by default, `var` for mutable class
variables, rebinding through code modification; the treatment of `Smalltalk at:put:` as code
modification (§3) was added while recording, to keep the §28.6.2 workflow, and is overturnable until
the implementing stream lands); §1–§4 and §6 implemented 2026-10-17 by WS-B4 (see "Implementation
notes (WS-B4)": where the sealed state lives, the sealing primitive, the converter); §5's services
are M3: `Transcript` and `SystemChangeNotifier` implemented as actors 2026-10-18 by WS-E4 (see
"Implementation notes (M3 services, WS-E4)")
Date: 2026-10-17
Spec: §3.3–3.4 (strong isolation and sequential consistency of shared accesses), §4.9 ("Global-
binding cells and class-side shared state are shared managed storage. A globally accessible
binding must not expose an exclusively owned reference without an admissible sharing or handle
protocol. … Reflection does not bypass these protections."), §13–15 (actors), §16.6 and §30
(effects inside transactions), §28.2 (runtime-protected metadata), §28.3 (code modification:
"Bindings, method dictionaries, layouts, and dispatch assumptions are validated resources …
Ordinary code modification is forbidden inside transactions"), §28.6.2 (value versions: new
version, fresh descriptor, rebound name), §33.6 example 7
Related: ADR-002 (barrier, tag 1), ADR-006 (decision 8: globals transactional), ADR-009 (boot
phase, ManyTalk-native corpus), ADR-011 E.3 (class-side and global stores boundary-validated),
ADR-012 (`var`, package policy, converter), plan A7 (quiescent image saves)

## Context

Classic Smalltalk keeps system state in class variables and class-side instance variables that
any process may rebind at any time, often through lazy initialisation
(`^ Default ifNil: [ Default := self new ]`). §4.9 makes that state shared managed storage, and
ADR-011 E.3 already refuses process-owned objects, blocks and owner-bound capabilities in global
and class-side stores. What stays possible is rebinding from any process; each access is
linearizable, a read-modify-write is not atomic before M5.

The ManyTalk corpus barely uses class-side state (2026-10-17): 4 class variables, all in test
fixtures, no class-side instance variables, no lazy initialisation. Three are bound once in the
boot phase (`ConformanceDynamicContext Current`, the two `Log`s of `Conformance-Schemas`); only
`TestRunnerFixture Armed` is rebound at run time. System objects (`Smalltalk`, `Processor`,
`Transcript`) are the `#globals` of the package manifests, initialised by `Smalltalk bootstrap`
(ADR-009). Three tests rebind class names at run time with `Smalltalk at:put:`: the §28.6.2
value-version workflow (`Example07ValueVersions`, E-33.6-07; `ValueEvolutionTest`;
`ConformanceSchemasTest`, F-34.3-186).

## Decision

### 1. Class-side bindings are constants by default

Class variables (`#classVars`, shared by a class and its subclasses) and class-side instance
variables (`#classInstVars`, per class) are bound by the class's class-side `initialize` and
**sealed** when that initialisation is complete:

- corpus classes: in the boot phase — `Smalltalk bootstrap` runs `bootstrapGlobals`,
  `bootstrapClasses`, then the new `bootstrapSeal`, which seals every class-side binding not
  declared `var` and the `#globals` bindings of the package manifests, then `bootstrapCheck`;
- classes defined at run time (a class definition through the compiler, `ValueClass
  named:fields:equalityKey:`): when their class-side initialisation returns, as part of the
  definition.

After sealing, an ordinary store — an assignment in a class-side or instance method, or a
reflective store such as `classVarNamed:put:` — fails before effect with `ImmutableError` (§4.9:
reflection does not bypass the protection). Sealing seals the binding, not the referent: a
sealed binding to a `SharedStorage`, a `DynamicBinding` or a service reference still reaches a
mutable object through that object's own protocol.

Mechanism: class variables are `global_binding` objects (`class_object::CLASS_VARIABLES`, region
0), so sealing retags them as read-only identity objects (tag 1); the existing barrier then
refuses stores with `ImmutableError` and a read is a plain load. Class-side instance variables
are slots of the runtime-protected class object reached through
`Interpreter::is_class_side_slot`; sealing sets a per-class sealed state that the class-side
store path checks before the ADR-011 E.3 validation. The implementing stream records where that
state lives (a reserved header bit of the class object under ADR-001 or the protected-metadata
segment under ADR-005) in the owning ADR; no bytecode change.

### 2. `var` declares a mutable class-side binding

The marker of ADR-012 applies to class headers: `#classVars : [ 'Count', 'var Armed' ]`,
`#classInstVars : [ 'var cache' ]`, and in the classic definition message the marker precedes
the name inside the name string (`classVariableNames: 'Count var Armed'`), exactly as in
`| var y |`. A `var` binding is never sealed. It stays a shared versioned cell (§4.9), its stores
are boundary-validated (ADR-011 E.3), its compound updates are atomic only under `atomic:` (M5),
and the class comment names its writer.

### 3. Code modification may rebind sealed bindings

§28.3 makes bindings validated resources that change behind a synchronization boundary. The
privileged code-modification path — installing or removing methods, redefining a class,
re-running a class's class-side `initialize` after a change, and rebinding a global name with
`Smalltalk at:put:` (the §28.6.2 "new version, fresh descriptor, rebound name" workflow) — may
rebind sealed bindings and re-seals them. It advances the code-modification epoch, invalidates
the assumptions that depend on the binding, applies the ADR-011 E.3 boundary check, and is
refused inside a transaction (§28.3; `TransactionEffectError` with M5). Ordinary execution never
rebinds a sealed binding.

Global bindings follow the same rule: the `#globals` of the manifests are sealed at the end of the
boot phase, a global created at run time by `Smalltalk at:put:` is sealed when bound, and every
rebinding of a global is code modification through `Smalltalk at:put:`. Mutable shared state at
system level is therefore a `var` class variable or lives behind a service (§5), never a mutable
global.

### 4. No lazy initialisation of class-side state

`^ Default ifNil: [ Default := self new ]` stores after sealing and fails; class-side defaults are
computed in class-side `initialize`, which runs in the boot phase (ADR-009 P1). Caches are
per-process (`ProcessLocal`) or owned by a service. A first-writer-wins once cell for a truly lazy
shared value is added only when real code needs it (open question).

### 5. System services

State with several writers or with effects is owned by one service; globals and class constants
hold only a sealed reference to the service — a constant handle to an owner of state, which is
§4.9's "admissible sharing or handle protocol".

- **From M3, services are actors** (§13–15: FIFO mailbox, non-reentrant turns, request and reply
  futures). An idle actor is its state and an empty mailbox, and turn processes exist only during
  turns, so an idle service is quiescent: it can be created in the boot phase and saved in the
  image (plan A7).
- **Before M3**, a service that needs a running process is started at session start by
  `SystemDictionary >> startUp`, which `manytalk run`, `test` and `serve` call before user work;
  the hook is added with the first such service (the web server's acceptor is started by `serve`
  today). A service process cannot be saved in an image.
- **Subscriptions** are actor references or `SharedQueue`s, never blocks (blocks cannot cross a
  boundary; compatibility row 8b). **Notifications** are immutable values.
- **Inside a transaction** a request to a service is an effect and is refused before effect
  (§16.6, §30) unless M5 declares a service protocol transactional.

The services named so far:

| Service | Home | Milestone |
|---|---|---|
| `Transcript` | an actor owning the buffer and the subscribers; the host device and the `transcriptTake` fan-out stay its I/O (*M3:* the device stays its output; the fan-out is its own subscribers, and `transcriptTake` is retired — notes below) | M3 (done, WS-E4) |
| `SystemChangeNotifier` | an actor publishing immutable change records (class, selector, kind, code-modification epoch) to subscribed actors and queues; the web class browser subscribes through its connection task's queue | M3 actor (done, WS-E4); M7 with the editing browser, earlier if run-time class definition needs notifications |
| `PackageManager` | an actor owning the package registry and applying loads and unloads through the §3 code-modification path, which serialises code modification with one writer | M7 (browser save), M10 (parcels) |

### 6. Classic code

The package manifest gains `#classVariables : #classic` beside ADR-012's `#temporaries : #classic`:
every class-side binding of such a package is treated as `var` and never sealed. `manytalk
convert` marks `var` on every class-side variable assigned outside its class's class-side
`initialize`, so a converted package seals the rest. Compatibility row 32 records the classic
behaviour and the bridge.

## Consequences

- A sealed binding is immutable, so its reads need no versioned-cell protocol (the strong-
  isolation cost the risk register named for global reads disappears for constants), it needs no
  transaction instrumentation in M5 (ADR-006: instrumentation follows authority; nothing to
  version), and its reads are pure for Level 0 (D9). Decision 8 of ADR-006 (globals fully
  transactional) stands for `var` bindings.
- The corpus migration is one marker: `TestRunnerFixture`'s `'var Armed'`. The other three class
  variables become constants; the value-version tests keep rebinding through `Smalltalk at:put:`
  as code modification.
- New conformance tests: a store into a sealed class variable and a sealed class-side instance
  variable fails with `ImmutableError` and leaves the value; a `var` class variable accepts
  shareable values and refuses owned ones (E.3); a run-time class definition seals after its
  initialisation; `Smalltalk at:put:` rebinds a sealed global and advances the code-modification
  epoch; the transaction leg follows in M5.

## Implementation sequence

1. **After the ADR-012 compiler stream merges** (it owns `mt-syntax`): the `var` marker in
   `#classVars`, `#classInstVars` and the classic definition string; `#classVariables : #classic`;
   `bootstrapSeal` and a privileged sealing primitive for the boot process and the definition path;
   the class-side store check; `Smalltalk at:put:` as code modification (epoch, re-seal); the
   converter extension; tests; docs (ADR-009, ADR-011 E.3, ADR-012 amendments are recorded with
   this record; the stream adds implementation notes).
2. **M3**: `Transcript` and `SystemChangeNotifier` as actors; `SystemDictionary >> startUp` only
   if a pre-M3 service process appears first.
3. **M7 and M10**: `PackageManager`.

## Implementation notes (WS-B4, 2026-10-17)

What the record left to the stream, the choices made and what the implementation found.

- **Declarations** (`mt-syntax`, `mt_syntax::tonel`). An entry of `#classVars` or
  `#classInstVars` is `name` or `var name` — a string or a symbol, any whitespace around and
  between the words; `'var'` alone declares a variable named `var`, `'var var'` a `var` one named
  `var`, as in a temporaries bar. `ClassDef::class_side` keeps every entry as a
  `ClassSideDeclaration` (list, name, marker, the entry's file span, its content and the name's
  span; the converter edits by them), `class_vars` and `class_inst_vars` keep the bare names. An
  entry that is not a variable name (`'a b'`, `'var a b'`, `'1x'`, `'self'`) is a read error that
  names this record; a name declared twice in a list stays one (`'X', 'var X'`); `var` in
  `#instVars` is refused (an instance variable is always mutable). The span-recording header
  reader (`ston_dictionary_spanned`) records the item spans of every array value of the header.
- **The classic definition message.** The corpus has no class-definition protocol (classes are
  Tonel headers; the chunk reader yields definitions as doits), so the form applies when one
  arrives: `mt_syntax::tonel::parse_variable_names` reads the name string of
  `classVariableNames:` / `instanceVariableNames:` (`'Count var Armed'` → `Count`, `var Armed`;
  `var` at the end of the string is a name) and is the contract for the in-image class definition
  of M7 and for chunk-format imports. It is tested; nothing calls it yet.
- **Package policy.** `#classVariables : #immutable | #classic` (`ClassVariablesPolicy`,
  `PackageHeader` and `TonelPackage::class_variables`, default `#immutable`, any other symbol a
  read error). The planner treats every class-side variable of a `#classic` package as declared
  `var` (`PlannedClass::var_declarations`), so sealing changes none of its bindings and the
  runtime needs no notion of the policy. `manytalk inspect <corpus-dir>` prints the policy per
  package and the `var` declarations of the corpus.
- **Where the sealed state lives** (open question 1, answered): neither a header bit nor the
  protected-metadata segment, and no new slot. The metaclass object's slot `CLASS_VARIABLES`,
  `nil` for every metaclass until now (class variables belong to the class), holds the class
  side's **declarations record** (`mt_core::layout::class_object::CLASS_SIDE_DECLARATIONS`, an
  alias of slot 5): an Array of the Symbols the class declares `var`, possibly empty, lowered for
  every class. The record's H1 tag *is* the class side's sealed state — runtime-protected (tag 0)
  as lowered, read-only (tag 1) once sealed. Only trusted reads of a runtime-protected metaclass
  reach the record, so its tag exposes nothing (§28.2). A class-variable binding carries its own
  state in its tag as §1 decided (`IMAGE_SHARED_TAG` → tag 1). H0 bits 6–7 stay reserved
  (ADR-001 note); `RUNTIME_LAYOUT_VERSION` stays 2 (ADR-005 note: no slot index, object size or
  header field changed, and an image without records reads as "no `var`, unsealed").
- **The sealing primitive** `bindingsSeal` (reflective modification; `Class >>
  privateSealClassSide`, `SystemDictionary >> privateSealGlobals`). Privileged: it fails into the
  method body unless the calling process's home region is the image-shared region — which only
  the boot process of `Smalltalk bootstrap` has (`Interpreter::new_shared_process`) — and outside
  transactions. On a class: every binding of the class's `CLASS_VARIABLES` whose KEY the record
  does not list becomes tag 1, then the record does (a metaclass without one gets an empty one).
  On `Smalltalk`: every binding of the globals table becomes tag 1 — the manifests' `#globals`
  and also the class names and any other boot-time global, so that every rebinding of a global is
  `at:put:` (§3). Idempotent; no quiescence handshake, since only the boot process runs and a tag-1
  object is dispatched before any authority-cache probe (ADR-002). The run-time code-modification
  paths seal without it (below).
- **`SystemDictionary >> bootstrapSeal`**: `Object withAllSubclasses do: [ :class | class
  privateSealClassSide ]. self privateSealGlobals`, run by `bootstrap` between
  `bootstrapClasses` and `bootstrapCheck`. On the corpus image `manytalk inspect` prints
  `sealed: 232 of 232 class sides, 4 of 6 class variables, 235 of 235 globals (ADR-014)`; the two
  unsealed class variables are the `var` ones, `TestRunnerFixture`'s `Armed` and the test
  fixture's `Hits`. Two builds stay byte-identical.
- **The class-side store path** (`mt-interp` `exec.rs`, `Interpreter::is_sealed_class_side_slot`).
  In the override of `storeReceiverVariable` for class-side slots, before the ADR-011 E.3
  validation: when the receiver's metaclass record is tag 1, the slot's variable is located by
  walking the metaclass chain (a metaclass's FORMAT counts the named slots of its instance, its
  INSTANCE_VARIABLE_NAMES are the last of them) and the store fails with `ImmutableError`, leaving
  the value, unless the declaring metaclass's record lists the name. A slot no metaclass of the
  chain names — an instance variable of `Class` itself, none in the corpus — is sealed with its
  class side. An unsealed class side (the boot phase, the hand-built classes of the interpreter's
  tests) answers at once; reads are unchanged.
- **Classes defined at run time.** `mt_boot::define_value_class` (behind `valueClassDeclare`,
  `ValueClass named:fields:equalityKey:` and `Host::define_value_class`) creates the metaclass's
  record empty and freezes it when the definition completes: a run-time value class declares no
  class-side variables and has no class-side `initialize`. No other run-time class definition
  exists yet.
- **`Smalltalk at:put:`** (`globalAtPut`): not a Symbol → failure into the body; inside a
  transaction → `TransactionEffectError` before any effect (the primitive failed into `self
  error:` before); a value that may not be shared → `BoundaryViolation` before any effect; then an
  existing binding is rebound by a physical store (`Heap::set_slot`) and left (or made) tag 1, and
  a new binding is created with the shared tag, filled and retagged 1 before it is inserted. Both
  advance the code-modification epoch through `Interpreter::bump_code_epoch`, which also empties
  the method cache (a rebinding did not advance it before). The physical store keeps the binding
  read-only to every other path throughout, so the parallel executor needs no unsealed window. The
  §28.6.2 tests (`Example07ValueVersions` E-33.6-07, `ValueEvolutionTest`, `ConformanceSchemasTest`
  F-34.3-186) pass unchanged.
- **Observables.** A second new primitive beside the privileged one, `codeModificationState`
  (diagnostics, §31): `RuntimeDiagnostics codeModificationEpoch` answers the epoch of §28.3 (the
  observable for "`at:put:` advances the epoch") and `RuntimeDiagnostics isSealed: aClassOrSymbol`
  whether a class side or a global binding is sealed (the observable for run-time classes, whose
  class side has nothing to store into). Both are implementation observations; the logical
  observable of sealing remains a store that fails.
- **Reflection.** The corpus had no reflective store into a class variable. `Class >>
  classVarNamed:` and `classVarNamed:put:` (an extension in `System`) check that the name is a
  declared class variable of the class or a superclass (`KeyNotFound` otherwise) and compile the
  read or the assignment in the class's scope with `Compiler evaluate:for:`, so a reflective store
  meets exactly the barrier an assignment meets (§4.9: reflection does not bypass it) —
  `ImmutableError` when sealed, the E.3 validation when `var` — and is refused inside a transaction
  like every compilation. A class object refuses `instVarAt:put:` altogether (`OwnershipError`,
  §28.2), so a class-side instance variable has no reflective write path.
- **Re-running a class-side `initialize` after a change** has no path today (no class
  redefinition exists; `addSelector:withMethod:` installs methods and `valueClassDeclare` makes a
  new class). It hooks in where M7 installs a changed class (the browser's save, then
  `PackageManager`): that code-modification path receives the boot process's privilege for the
  class — unseal its bindings for the duration of `initialize`, re-seal them through
  `bindingsSeal` — and advances the epoch as `at:put:` does. Until then a class-side `initialize`
  sent at run time by ordinary code fails at its first store into a constant, as §3 says it must.
- **The converter** (`mt_compiler::class_side`, behind `manytalk convert`): a class-side
  declaration without the marker is marked `var` when a method of its class, of a subclass or of
  an extension of either, among the converted packages, assigns it outside a class-side
  `initialize` (a class-side instance variable: class-side methods only; a name the method
  declares or an instance variable of the method's side shadows does not count). Any class-side
  `initialize` of the hierarchy counts as initialisation: the boot phase runs them all, superclass
  first, before it seals. `--to-classic` removes the markers; the converted text is read back and
  scanned again (a remaining mark is a converter defect); converting converted code changes
  nothing; the round trip is exact for string entries, and a marked unquoted symbol `#X` comes back
  as `'X'`. Run over the corpus in its `--to-classic` form it marks exactly `Armed` and the
  fixture's `Hits` and `visits`; over the migrated corpus it marks nothing and leaves 5 constants
  (`Current`, the two `Log`s, the fixture's `Limit` and `origin`).
- **Corpus.** `TestRunnerFixture` declares `'var Armed'` (its comment names the writers: the
  class-side `initialize`, `arm` and `disarm`, which `TestRunnerTest` sends);
  `ConformanceDynamicContext`'s `Current` and the two `Log`s of `Conformance-Schemas` are constants
  and their tests pass. No lazy initialisation exists: the four class variables above were the
  only class-side variables assigned anywhere, all in a class-side `initialize` except `Armed`.
  The tests are `Kernel-Tests` `ClassSideStateTest` (ten tests citing §4.9 and §28.3, with the
  fixtures `ClassSideStateFixture` and `ClassSideStateFixtureChild`) and
  `crates/mt-interp/tests/image.rs` `rebinding_a_global_is_code_modification` (the transaction leg
  of `at:put:`: no corpus code can open a transaction before M5, so the test sets
  `Process::txn` by hand). The suite: 517 tests, 510 passing, 7 skipped without fault injection.
- **Not done here**: the browser renders class definitions from `classVariableNames`, which
  answers names, so `var` markers do not show in `code.class` (a reflective query of the record
  would need a primitive); §5 (M3).

## Implementation notes (M3 services, WS-E4, 2026-10-18)

§5's first two services, as ADR-017 J specified them; where the implementation decided something
§5 left open:

- **Where the reference lives.** Each service's `ActorReference` is a class variable, `Service`,
  bound by the class-side `initialize` of its façade class — `TranscriptStream` (the class of the
  sealed `Transcript` global) and `SystemChangeNotifier` (façade on its class side, behaviour on
  its instance side) — which `bootstrapClasses` runs, and sealed by `bootstrapSeal` with every
  other constant (§1): a sealed reference to the owner of the state, §4.9's handle protocol. The
  inspect line of the corpus image reads `13 of 15 class variables` sealed (the two `var` ones of
  the fixtures stay cells), and `manytalk convert` marks nothing.
- **Spawned in the boot phase, saved idle.** Both are spawned with a bounded mailbox that admits
  by waiting (capacity 1024, Companion §3.2: a writer that outpaces the service waits instead of
  piling up accepted messages in the admission ledger); their init turns run when `manytalk build` drains the boot
  phase (ADR-017 H), so the image carries them idle (`manytalk inspect`: `actors: 3`, with the
  fixture `Kernel-Tests` spawns). After a restore an actor has no spawner, so neither can be
  closed through a control; neither needs to stop.
- **Transcript.** `TranscriptService` owns a bounded buffer of recent output (16 KiB beyond the
  latest piece; `Transcript contents`) and the subscribers (`ServiceSubscribers`: actor
  references, which receive `transcriptOutput:`, and the `SharedReference`s of `SharedQueue`s,
  which receive the pieces while they have room — a service never waits for a subscriber).
  Every `nextPutAll:` of the global — so `show:`, `cr`, `tab`, `print:` — is a one-way `write:`;
  output before the service exists (early boot, a pre-boot image) and from the service's own turns
  goes straight to the device. `Transcript flush` is a request answered after everything accepted
  before it. The in-image listener registry (`addListener:`, SafeCallables only, ADR-011 E.3)
  stays as it was, invoked in the writing process.
- **SystemChangeNotifier.** The change record is `SystemChange`, a value of Symbols and an
  Integer — `kind` (`#methodAdded`, `#methodChanged`, `#methodRemoved`, `#classDeclared`,
  `#globalBound`), `className`, `side`, `selector`, `epoch` (`RuntimeDiagnostics
  codeModificationEpoch` read just after the change) — so it is reference-free (ADR-016 §2) and
  crosses into every subscriber. The code-modification methods announce after their primitive
  succeeded: `SystemDictionary >> at:put:`, and System's extensions `Behavior >>
  addSelector:withMethod:`, `removeSelector:` and `ValueClass class >> named:fields:…` over the
  kernel's primitive methods (`primAddSelector:withMethod:`, `primRemoveSelector:`,
  `primNamed:…`), so that the kernel packages do not reach into System. A change that fails is
  not announced.
- **Subscriptions** are one-way messages ordered with the subscriber's own writes and changes;
  `flush` (a request) tells when they are in effect. Blocks are refused before a message is sent
  (`InvalidArgument`), as §5 requires.

## Open questions

- ~~Where the sealed state of class-side instance variables lives (header bit or metadata).~~
  Answered by the implementation (above): the H1 tag of the metaclass's declarations record.
- ~~A first-writer-wins once cell for lazily computed shared values.~~ Answered by the
  Foundation's §4.9.1 (write-once bindings, 2026-10-19); the implementation is planned in the
  amendment below.
- Whether some service protocols may join a transaction in M5 (deferred effects) or all stay
  refused.

## Amendment (the Foundation's §4.9.1–4.9.2, 2026-10-19): forms of class-side bindings — Accepted

Status of this amendment: Accepted as built (2026-10-28, D39): `local`, `dynamic` and `once` with
`WriteOnce` and `SharedCache` (ADR-021 F.1, F.2; WS-B7.1, WS-C8.1, WS-B6.3, WS-A11.1); shared
class-side allocation (§4.9.2) not built (ADR-021 F.4). Proposed from 2026-10-19 (the
administrator's approval of the Foundation text and of the plan, roadmap D19). The decisions above
stay accepted.

Classic Smalltalk keeps caches, registries and default instances in class-side bindings. Under
§4.9 a mutable binding is shared managed storage — every access a shared access, nothing
exclusively owned in it — so most of those idioms were illegal with no replacement named. The
administrator's revision of §4.9 names five forms of global and class-side bindings and a
constrained extension:

| Form (§4.9.1) | ManyTalk today | Planned |
|---|---|---|
| Constant | a sealed binding (decision 1): a plain load, no instrumentation | — |
| Write-once | — | `once` bindings (2 below) |
| Shared cell | a `var` binding (decision 2) | — |
| Process-local | a sealed binding holding a `ProcessLocal` (`Local := ProcessLocal default: #default`) | the `local` marker (1) |
| Dynamic | a sealed binding holding a `DynamicBinding` | the `dynamic` marker (1) |
| Shared allocation for class-side objects (§4.9.2, an extension) | — | after M5, measured (4) |

1. **Markers `local` and `dynamic`**, beside ADR-012's `var`: `#classVars : [ 'local Cache',
   'dynamic Current' ]`, and in the classic definition string. Standard Smalltalk first (D6):
   the standard form is a sealed binding holding the facility, initialised in class-side
   `initialize`; the marker is a shortcut that desugars to it:

   ```smalltalk
   "declared"                          "standard form"
   #classVars : [ 'local Cache' ]      #classVars : [ 'Cache' ]
                                       Cache := ProcessLocal fresh: [ Dictionary new ]  "in initialize"
   Cache at: key                       Cache value at: key
   Cache := aDictionary                Cache value: aDictionary
   ```

   The initialisation rule of a `local` binding is declared with it (`'local Cache := [
   Dictionary new ]'`, a fresh child-specific value, §6.4); without one the default is nil.
   `dynamic` desugars to `DynamicBinding default:` and `value`/`value:during:` in the same
   way. Nothing new in the runtime; a per-process slot index for `local` bindings is an
   optimisation for later.
2. **`once` bindings** (`'once Default := [ self new ]'`): unbound until the first store, which
   wins by one compare-and-swap; a read while unbound evaluates the declared rule in the reading
   process, publishes its result unless another first store won, and answers the published
   value; a later store fails before effect with `ImmutableError`; reads once bound are plain
   loads. Stored data is boundary-validated (ADR-011 E.3). Inside a transaction the first store
   publishes with the transaction (§4.9.1) — M5's design round fixes how.
3. **`SharedCache`** (`Kernel-Shared`): a cache of values over shared storage with any number
   of writers, where a fill may be lost under contention but never leaves a bucket inconsistent
   (one linearizable write per bucket, as `SharedDictionary` does). Whether its fills join a
   transaction's read and write sets — they are recomputable — is M5's design round's question.
4. **Shared allocation for class-side objects** (§4.9.2): ordinary objects allocated in a
   class's shared region, every access a shared access, compound updates under `atomic:`.
   Considered only after M5, with a measurement of the access cost against items 1–3.
   *Note (2026-10-19, roadmap D25):* the Foundation's tenth revision of that day makes this a
   use of the baseline's shared regions of ordinary objects (§4.14.5), built in M5; what stays
   after M5 is the corpus's choice of which class-side objects to allocate there, measured
   against items 1–3.
5. **Classic packages** (compatibility row 32): a `#classVariables : #classic` package's mutable
   class variables become process-local by default in the compatibility parcel, so
   single-process classic code runs unchanged and code that communicated between processes
   through class variables fails visibly; `manytalk convert` keeps marking `var` where a binding
   is meant to be shared.

Timing: M5's design round decides the transactional questions of items 2 and 3; items 1–3 are
built with the main corpus work (roadmap M7); item 4 follows M5 if its measurement pays; item 5
comes with the compatibility parcel (M10).

## Amendment (ADR-019: services, `var` bindings and the amendment's items inside transactions, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-20
as proposed) answers this record's open question on services and gives the amendment above its
transactional rules:

- **Services inside transactions** (ADR-019 H.4, its question 8): every service protocol stays
  refused inside a transaction except through one deferred-effect protocol, `Transaction
  afterCommit: aBlock`; `TranscriptStream` defers through it, so `Transcript` output appears
  exactly when and if the transaction commits.
- **Items 2 and 3** (ADR-019 K, its question 5): a `once` binding's first store publishes with the
  transaction through a transactional read of the unbound binding; a bound `once` binding is read
  with an acquire load, not item 2's plain load — the acquire makes the winner's earlier writes
  visible to a reader on another worker (K.1). `SharedCache` lookups inside an attempt are
  transactional reads of their bucket, and its fills are deferred to the commit through
  `afterCommit:` (K.2).
- **`var` bindings are fully transactional** (ADR-019 D.7): a `var` class variable is a shared
  location of region 0 under its binding's own orec, ordinary and transactional accesses alike;
  sealed bindings stay immutable and untracked, and rebinding one stays code modification, refused
  in attempts.

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):* every binding gains the
`OREC` slot of layout version 7, `Unlocked(0)` at creation — a sealed binding's is never read —,
and `Transaction afterCommit:` exists in the corpus over a primitive that fails into its body until
WS-T1.3. `var` bindings come under their orec with WS-T2.2.

## Amendment (ADR-021: the D19 forms built, the record's shape, `PackageManager`, the privilege read as the unsealed window, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: the D19 amendment above is built as ADR-021 F.1–F.2 — the
markers `local`, `dynamic` and `once` with their standard forms and the desugaring (`Cache :=
ProcessLocal fresh: [ ... ]`, `Current := DynamicBinding default: nil`, `Default := WriteOnce rule:
[ self new ]` in the class-side `initialize`; a read followed by `value`, a store by `value:`, a
`dynamic` store refused; WS-B7.1 the compiler side, WS-B6.3 the mirror), `once` as the
**`WriteOnce` facility** (`Kernel-Shared`, WS-C8.1) realising ADR-019 K.1's rules — one
`SharedStorage` cell, the rule evaluated in the reading process and inside the attempt when there
is one, one compare-and-swap, the first store published with the transaction; a bound read one
shared read rather than K.1's untracked load, the `writeOnceValue` optimisation deferred —,
`SharedCache` (F.2, ADR-019 K.2), and the synthesised class-side `initializeDeclaredBindings`
generated with its source text by the lowering and by `classDefine` alike. The **declarations
record** of the metaclass changes shape from the Array of `var` Symbols to an Array of `{ name.
form }` pairs (`form` ∈ `#var #local #dynamic #once`; the rules live in the facilities, not here),
still read-only after sealing and still carrying the sealed state in its H1 tag — **runtime layout
version 8** (ADR-005). `PackageManager` is built as §5's third service (C.1), one writer for every
compound code modification of the tools. The implementation note's "boot process's privilege" for
the code-modification path that installs a changed class is read as the **unsealed window before
`classSeal`** — a new class or version runs its class-side `initialize` while unbound and unsealed,
so no published binding is ever unsealed — and as the declaration path's allocation of the forms'
facilities into region 0 (C.8, alternative (a′); the administrator's decision D37, question 16),
**not as privileged execution of `initialize`**, which stays under ADR-011 E.3 (a run-time class
keeps only shareable data in its other class-side bindings, the asymmetry with boot stated in the
staged-conformance statement); an existing class is never unsealed (`classUnsealDuring:` is not a
primitive). This amendment's status becomes Accepted as built at M7's close.

*Built in slice M7.0 (2026-10-23; ADR-021 "Implementation notes (M7.0)"):* the record's new shape
— every entry `{ name. #var }`, a read-only pair, read by the interpreter's class-side store path
and by `bindingsSeal` as the `var` names (`runtime::declares_var`) and by
`ImageView::var_declarations`, so nothing behaves differently (ADR-005 "runtime layout version 8")
—; the placeholders `classDefine`, `classSeal`, `classBind`, `classUpdate`, `globalBinding` and
`globalRemove` (C.3) registered for WS-A11.1 with their rows in `corpus/PRIMITIVES.md`;
`SystemChange`'s six new kinds for §5's notifier (C.7).

*Built in part in slice WS-B7.1 (2026-10-24; ADR-021 F.1, F.7, C.1; "Implementation notes of
slice B7.1"), the compiler half of the D19 amendment:* the markers `local`, `dynamic` and `once`
beside `var` in the Tonel reader (ADR-004's note of the same day: the grammar, the conservative
refusals), the record's pairs with the real forms, the Rust compiler's desugaring of the plain
name to `value` and `value:` on the facility (a `dynamic` store refused with
`PolicyRule::StoreIntoDynamicBinding`; `value:during:` on a `dynamic` name reaches the facility),
the generated class-side `initializeDeclaredBindings` — `Cache := ProcessLocal fresh: [ Dictionary
new ] asSafeCallable`, `Current := DynamicBinding default: nil`, `Default := WriteOnce rule: [ self
new ] asSafeCallable`; the block rules are safe callables because they run in the accessing
process (a departure from F.1's table, found when the boot refused an ordinary block in the
facility with `BoundaryViolation`) —, which `Smalltalk bootstrapClasses` runs before the
class-side `initialize` (`bootstrapClass:`), and reflection respecting the forms through the
compile scope `classVarNamed:` and `classVarNamed:put:` use. Item 1 of the amendment is thereby
built for `local` and `dynamic` (`ClassSideStateTest`'s forms legs over `ClassSideFormsFixture`);
item 2's `once` compiles and generates but waits for WS-C8.1's `WriteOnce` (its legs skip); items
3 (`SharedCache`) and the in-image mirror of the desugaring are WS-C8.1's and WS-B6.3's. §5's
`PackageManager` starts from the package records this slice binds to `Smalltalk packages` (C.1).

*Built in slice WS-C8.1 (2026-10-24; ADR-021 "Implementation notes of slice C8.1"):* §5's third
service, `PackageManager` (ADR-021 C.1) — spawned in the boot phase, bound to its sealed class
variable `Service`, idle in the saved image, the one writer of compound code modification through
`apply: aCodeChange` over the `CodeChange` values, its turn ADR-011's structured-op lock, every
change it applies published through `SystemChangeNotifier` as the direct path publishes it — and
the D19 amendment's item 2 as the **`WriteOnce` facility** (`Kernel-Shared`; ADR-021 F.1; D37
question 4) with ADR-019 K.1's rules: one `SharedStorage` cell holding the private region-0 marker
`WriteOnce unbound` until the first store, the rule evaluated in the reading process inside the
attempt when there is one, one `Transaction atomic:` of read-check-store so the first store wins
and a first store inside a transaction publishes with it, `ImmutableError` before effect on a
later store, `nil` bindable; item 3 as **`SharedCache`** (ADR-021 F.2, ADR-019 K.2) with the
deferred fill. The standard form `Default := WriteOnce rule: [ ... ]` in a class-side `initialize`
is the fixture `WriteOnceFixture`'s; the `once` marker's desugaring to it is WS-B7.1's, and with
`WriteOnce` in the corpus `ClassSideStateTest`'s `once` legs run over four `once` bindings of
`ClassSideFormsFixture` declared with the shortcut. `PackageManager`'s registry starts from
`Smalltalk packages` (WS-B7.1's `Package` records).

*Built in slice WS-A11.1 (2026-10-24; ADR-021 "Implementation notes of slice A11.1"):* the six
primitives behind `Behavior class >> primDefine:`, `Class >> privateSealDefined`, `Class >>
primBind`, `Class >> primUpdate:`, `SystemDictionary >> bindingAt:` / `Class >>
classVariableBindingAt:` and `SystemDictionary >> primRemoveKey:`. The unsealed window is exactly
as read above: `classDefine` answers the class unbound and unsealed with fresh region-0 bindings
(`[KEY, nil, Unlocked(0)]`, `IMAGE_SHARED_TAG`), the class-side `initialize` may store into them
(the compiled store path reaches them: `LiveBindings` resolves a class variable along the compile
scope's superclass chain by object, since the class is not bound yet), `classSeal` seals them with
`bindingsSeal`'s `seal_class_side` and is refused for a published class, and `classBind` refuses an
unsealed class side (§1: every published class side is sealed) — no published binding is ever
unsealed, and there is no `classUnsealDuring:`. `classUpdate` creates an added binding sealed
(unless `var`) with its initial value, the optional re-initialisation, and extends the declarations
record keeping its sealed state. A run-time class's declarations record carries the real forms as
B7.1 lowers them for the corpus, and its class side gets the generated `initializeDeclaredBindings`
B7.1's planner would generate from the same header, character for character
(`mt_boot::plan::declared_bindings_source`; a subclass's for its inherited slots with forms too;
`classUpdate` regenerates it for an added `local`, `dynamic` or `once` class variable) —
installed and never run: the facilities it would bind are the declaration path's region-0
objects, built from the rules (a literal, or a block as the safe callable `asSafeCallable` makes,
a `WriteOnce` as `WriteOnce rule:` builds it; an expression rule refused), as the note above
reads the privilege.
`PackageManager`'s use of the sequence is WS-C8.2's; it does not send `initializeDeclaredBindings`
to a run-time class.

*Built in slice WS-C8.2 (2026-10-27; ADR-021 "Implementation notes of slice C8.2"):* §5's third
service is complete for 0.1 — `PackageManager` defines classes of every kind at run time, classifies
a proposed header (C.4), applies the ordinary header changes in place, makes new versions and
removes classes, beside the method and package changes of WS-C8.1 —, and §3's "re-running a class's
class-side `initialize` after a change" happens **only in a new version** (ADR-021 C.3, C.5): the
new class runs its class-side `initialize` while unbound and unsealed, `privateSealDefined` seals it
and `primBind` rebinds the name, the old class retired with its sealed bindings untouched; an
existing class is never unsealed and its `initialize` never re-runs, so a header change that needs
re-initialisation — a class variable whose value the `initialize` computes, a class-side instance
variable, a changed rule — is a new version, and a class variable a `ClassUpdate` adds is bound to
`nil` (or the value the update gives it) and sealed. A run-time class keeps only shareable data in
its hand-written class-side bindings (C.8 a′): the manager's refusal says so when ADR-011 E.3 fires.

## Amendment (ADR-022: constant reads pure for Level 0, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: its "constant reads are pure for Level 0"
(D9) is B.2's rule: sealed bindings are tag 1 and read plainly inside an attempt; a bound `once`
binding likewise, an unbound one a guard (its rule is an application callback).

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* the guarded dispatch
admits a tag-1 read (`mt_authority`'s `dispatch_guarded`); no mode is guarded before WS-L1.1, and
nothing changed here.

## Amendment (the runtime's own names: classes it knows by their global, 2026-12-26)

Point 3 lets code modification rebind a sealed binding, a global's too. The runtime itself asked the
globals for more than thirty classes that are not in the image's table of well-known classes, each time it
needed one. `Smalltalk removeKey: #TransactionEffectError` ended the run at the next refused effect,
with a fatal error, as the removal of `RegionSealed`, `ProducerCancelled` and `IdentityDictionary` did
and as `Smalltalk at: #RegionDescriptor put: Object` did at the next region. With `Warning` bound to
`Object` every exception was a Warning, and a transaction ran without end. The others gave wrong answers:
`BorrowConflict` became `MessageNotUnderstood` or `InvalidFootprint`, an exception left a transaction as
`TransactionFailure`, a region's older control was refused.

**The table.** `KERNEL_CLASSES` (`mt-interp/src/kernel_classes.rs`) has every name the runtime asks for.
`KernelClasses::resolve` finds the classes once, when the session begins: in the table of well-known
classes where that has the name, and otherwise as the first class of the name in the heap's class table.
What the global is bound to decides nothing. The kernel's classes are the first there: a build records them
before a program can make one, the table keeps every class that it has recorded, and an image
keeps its order. The workers' interpreters copy the result. `Interpreter::global_class` answers from it,
and so do `signal_named`, `signal_from_primitive` and `is_kind_of_global`, whose callers give a name as
before. It holds class indices, and a class changed in place keeps its index. The package manager makes no
new version of a kernel class. A program's own class that has taken the name is never asked for. The
two class tests that compared a class's `NAME` with `ValueObject` and `IdentityObject` ask the table as
well.

**Every name is in it.** A debug build ends at a name that isn't. One test reads the sources for the names
given to those functions, another counts the places that ask for the value of a global, so that a new
one is looked at. Typed constants in place of the names would let the compiler of Rust find it; that
rewrite touches every file that signals, and is left for later.

**The compiler at run time** made its literals, methods and blocks of classes it looked up by name at each
compilation: `Compiler evaluate: '1.5'` was a `CompilationError` once `Float` was removed.
`ImageView::kernel_class` finds a class by the same rule as the runtime's table, so that the two never hold
different ones. The seven of `mt_values::CompilerClasses` that are not well known (`CapturePlan`,
`ExceptionEscapeSchema`, the facilities of class-side bindings, and `Package` and `SystemDictionary`, by
which it reads the temporaries policy of a method's package) are found at the session's first
compilation. The known classes of `mt-values` come from the well-known table as well when an image is
opened: no session could open an image whose load step had removed `Float`. The classes of the
model that the compiler written in Smalltalk hands over (`MethodModel` and six more, `compiled_code.rs`) are in
the runtime's table.

**What an image brings** is therefore no matter: an application may remove `PackageManager` in its load step,
so that nobody changes the delivered code, and its image is saved, opens and runs. A first version of
this change refused such an image. It also would have refused the images of an earlier release of the same
layout as soon as the table got a name that they lack. A class that an image doesn't have at all is
`None`, as before. Whoever adds a name to the table thinks of the images of the same layout that lack
the class: where an application has a class of that name, the runtime would take it for the kernel's.

**What this does not cover.** The kernel's Smalltalk code reads the binding, as all code does. After
`Smalltalk at: #Interval put: Object` the runtime is whole and `1 to: 3` fails. So does new source text
that names the class: a brace array is a send to `Array`, and the generated initializer of a `local`,
`dynamic` or `once` binding names `ProcessLocal`, `DynamicBinding` or `WriteOnce`. And whoever puts a class
of their own under such a name, a subclass or one defined again after `removeKey:`, still gets the kernel's
exception from the runtime, which a handler for the new class misses.

**Tests.** `crates/manytalk/tests/kernel_names.rs` runs a program for each class with the name as it is,
bound to `Object` and removed, within a time limit; a class changed in place; a program's own class of
the same name; an image whose load step has removed fourteen names, and one with classes of its own under
three. `mt-interp`'s `kernel_classes` tests and
`an_image_in_which_a_name_of_the_runtimes_was_changed_has_the_kernels_class`.
