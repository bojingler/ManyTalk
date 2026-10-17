# ADR-014: Sealed class-side state, `var` class variables, and system services

Status: Accepted (owner approval 2026-10-17: "I confirm var for mutable class variables. Please
proceed with ADR-014 as suggested" — constants by default, `var` for mutable class variables,
rebinding through code modification; the treatment of `Smalltalk at:put:` as code modification
(§3) was added while recording, to keep the §28.6.2 workflow, and is overturnable until the
implementing stream lands)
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
| `Transcript` | an actor owning the buffer and the subscribers; the host device and the `transcriptTake` fan-out stay its I/O | M3 (planned in the roadmap) |
| `SystemChangeNotifier` | an actor publishing immutable change records (class, selector, kind, code-modification epoch) to subscribed actors and queues; the web class browser subscribes through its connection task's queue | M3 actor; M7 with the editing browser, earlier if run-time class definition needs notifications |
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

## Open questions

- Where the sealed state of class-side instance variables lives (header bit or metadata).
- A first-writer-wins once cell for lazily computed shared values.
- Whether some service protocols may join a transaction in M5 (deferred effects) or all stay
  refused.
