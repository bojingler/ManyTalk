# 7. Syntax, sources, image, the in-image compiler

**Modules:** `crates/mt-syntax` · `crates/mt-compiler` · `crates/mt-bytecode` ·
`crates/mt-interp/src/capture.rs` · `crates/mt-interp/src/compiled_code.rs` ·
`crates/mt-boot/src/image.rs` · `crates/mt-boot/src/declared.rs` · `crates/mt-heap/src/image.rs` ·
`crates/mt-heap/src/method_dictionary.rs` ·
`crates/manytalk/src/packages.rs` · `crates/manytalk/src/convert.rs` ·
`crates/manytalk/src/lint.rs` · `crates/manytalk/src/fixpoint.rs` ·
`crates/manytalk/src/project.rs` · `crates/manytalk/src/new_project.rs` · `corpus/Kernel-Compiler` · `corpus/Kernel-Shared` ·
`corpus/System` · `corpus/System/PackageManager.class.st`

ManyTalk's syntax is standard Smalltalk-80/ANSI first (decision D6): every extension is a shortcut
defined by its desugaring to a standard form. Temporaries are immutable by default, every
boundary-crossing operation takes its capture and authority plan as a value, class-side state is
sealed after its class's initialisation, and every compound code modification of the tools goes
through one writer. The image carries its own compiler, which reproduces the Rust compiler's output
byte for byte. ADR-004 (syntax), ADR-005 (bytecode and image), ADR-012, ADR-013, ADR-014 and
ADR-021 B, C and F govern this part.

## Standard Smalltalk first

Method and block arguments are immutable bindings. The standard form of an immutable local is a binding block
`[:x | ...] value: expr`, a closure and a send as any other; `| x |` gives one without a closure.

The compiler inlines the control messages a classic Smalltalk compiler inlines, with literal
blocks: the `ifTrue:` family, `and:` and `or:`, the `while` forms and `repeat`, `to:do:`, `to:by:do:`
with a literal step and, since slice WS-K90, the `ifNil:` family — `ifNil:`, `ifNotNil:`,
`ifNil:ifNotNil:`, `ifNotNil:ifNil:` — as in Pharo and VisualWorks (ADR-004's amendment). An
inlined `ifNil:` form is an identity test with nil, `dup pushNil sendSpecial ==` and a jump, and
sends no message, so an override of these selectors is reached only by a send with a block held
in a variable or by `perform:`. So it is for every inlined message: the text alone decides whether it is
sent, never what is in the blocks. Each evaluation of a block has variables of its own, and inlining
does not change that: a block that a loop evaluates, and of which a closure keeps a parameter or a
temporary, stays a closure and is evaluated in its place by `value` or `value:`; every other block is
merged into the scope around it (`stays_a_closure`; ADR-004's amendments of slice WS-FL) and has no activation of its own. A literal block
that is sent `value` has one: it stands in the chain of senders, and `thisContext` in it is its own (§28.1). The not-nil arm's parameter binds the receiver as a binding block's
parameter does: `x ifNotNil: [:y | body]` is `(x == nil) ifTrue: [nil] ifFalse: [[:y | body] value:
x]`, `x` evaluated once. The form allocates nothing: before the slice each such site made a
closure and materialised its frame's context, a third of the suite's allocated words under the
reference executor and about two thirds of an idle MCP endpoint's polling. Since slice WS-K93
(the administrator's decision D190, ADR-004's amendment) identity is the VM's: the runtime answers
`==` and `~~` before any lookup for every receiver, no class may define either (next section), and
nil, true and false are the one instance of their class each, which take no subclass. So the special selector's fast path, in the interpreter
and in both JIT templates, answers the nil test of every immediate and reference without a send;
two different references, neither nil, ask `Interpreter::identical`.

## How deep a source nests

The parser and every walk over its tree descend once for each level, and a chain of messages is as high
as it is long. `mt_syntax::nesting` bounds the levels at 32,768, blocks in blocks at 4,096, and gives the
walks a stack for them (ADR-004's amendment on nesting):

- The parser counts. Up to 64 levels stay on the caller's stack. A higher source is read again on a
  thread with a stack of its own (`on_own_stack`), one source at a time.
- `MethodNode` and `DoItNode` keep their height in `levels`. Every public function of `mt-compiler` that
  takes a node goes by it (`for_levels`), and a high tree is taken apart in a loop when it is dropped.
- A walk that gets no stack answers `NoStack`, never an empty result. A tree has no copy: what is read from a
  file shares it.
- The parser in the image counts the same and refuses the same, though it needs no stack: what it lets a
  save keep, the next build must read.
- The entries of a method's manifests are bounded together, at 1,048,576 (`MAX_CAPTURES`): blocks one in
  another multiply them. So are the long names in them, at 32 MiB (`MAX_NAMES`): every block keeps the
  class's and the selector.
- That thread touches no heap. `Unit::compile` looks the names in the tree up in the caller's scope
  before.
- Compiled code nests by its blocks and literal arrays alone. The walks over it, some of which need the
  heap, are loops: the verifier, the disassembler, the lowering, `compiled_code`, the drop. A `MethodModel`
  that shares its parts too often is refused before they are written out (`check_shared`).
- Whether a send is compiled inline asks the same of the sends in its blocks. The code generators keep the
  answers (`inline_form`, `inlineFormOf:`): asked anew, they double the work with every level.

A new walk over a tree takes its place behind `for_levels`, and gets a line in
`crates/mt-compiler/tests/nesting.rs`; a new walk over compiled code is a loop.

## Protected selectors: equality and hashes

`==`, `~~`, `~=` and `identityHash` are operations of the runtime for every object, and so are `=` and
`hash` of a value (§1.7.4; ADR-004's last amendment). A send of one is answered before any lookup,
through `super` and `perform:` too, and no class defines one.

- **Who decides `a = b`.** The branches of the two objects, read from the header's branch bit
  (`Interpreter::equality_send`, `mt_interp::send`). A value receiver: value equality. An identity
  receiver and a value: false. Two identity objects of which one is a stand-in, which the header's
  `REMOTE` bit says: identity (§1.12). Any other two: the receiver's `=` method, found by an ordinary
  lookup. `IdentityObject` holds the default, identity.
- **`a ~= b`** is the negation of that answer. Between two identity objects a native frame below the
  send of `=` negates whatever answers it (`FaultCompletion::Negate`), and signals an `Error` in the
  sender when the answer is no Boolean.
- **`hash` and `identityHash`** are recognised on a miss of the method cache, whose entry then says so
  (`Resolved::ProtectedHash`).
- **Compiled code** has a fast path for two SmallIntegers and asks the send helper for every other
  pair. No inline cache holds an `=` method, since a hit would not look at the argument.
- **Definitions** are refused before effect: the four by both compilers, in every class, and by the
  install primitive; `=` and `hash` in `Object` and the value branch by the install primitive and the
  boot planner.
- **Reflection.** `canUnderstand:` and `respondsTo:` answer true for a protected selector.
  `includesSelector:`, `selectors`, `lookupSelector:` and `compiledMethodAt:` find nothing, since no
  method dictionary holds one. A tool recognises a protected selector by the two answers together, or
  asks `Behavior class >> protects:in:`.

## Immutable temporaries

Temporaries are immutable by default (ADR-012):

- `| x |` is an assign-once binding: one assignment statement at its declaring level, before any
  read or capture; it is `[:x | rest] value: expr` at that statement.
- `| x := expr |` is an initialised binding.
- Only `| var y |` is a mutable cell.

The compiler enforces the rule (`mt_compiler::bindings`). It records bindings as `#binding` slots
written only by `popBindTemporary` and imports them by copy (`#immutableBinding` in manifests), so
captures of bindings need no snapshot plan. A captured binding is never rebound: a re-executed
inlined block that would rebind one compiles as a real block.

**Classic code** loads under the package policy `#temporaries : #classic`, or is converted by
`manytalk convert`, whose result compiles to the classic bytecode up to the reclassification.
`manytalk lint` reports plan entries that name bindings, or names the block does not capture.

## Capture and authority plans

Capture and authority plans are values (ADR-013). Every boundary-crossing operation has a plain
form and one `under:` form: `futureUnder:`, `Task execute:under:`, `asSafeCallableUnder:`, and
from M4 `fork:under:` and the parallel collection operations. The corpus passes every plan with
`under:`; `manytalk lint` rewrites a keyword-per-facet selector.

- **Building a plan.** The argument is a `CapturePlan` composed with `,` from snapshot names,
  `BorrowRequest`s and `AllocationRequest`s, or built with a cascade (`CapturePlan build:`).
- **The snapshot shorthand.** An array literal of Symbols is resolved against the compiler's capture
  manifest at compile time. Both compilers compile such a literal in the `under:` position to a
  capture-plan literal (`mt_bytecode::Literal::CapturePlan`, pushed by `pushLiteral`; no
  bytecode, verifier or image format change): the completed plan that its standard form
  `CapturePlan snapshotting: #(…)` answers, built once by the lowering and taken by the façades
  as it is. No plan is built at the establishment (ADR-022 J row 3; WS-B8.1).
- **Properties.** A plan is inert, validated whole before acceptance, determines the ledger
  reservation, and is never read from a scope or a process.
- **Restart offers** (§19.12; ADR-041 G) add two facets: `answering`, the `AnswerPlan` that governs each
  child of the operation, and `supervised`, which no operation takes yet: `InvalidCapture`, before
  acceptance. The arguments of an answer plan are judged with the captures (`capture::build_template`).
  A safe callable and a generator take no answer plan (`InvalidCapture`).
- **Independent operations** take no requests (since M2): futures, tasks, generators and
  safe callables reject borrow and allocation requests with `InvalidCapture` before acceptance
  (§4.21.2). The runtime resolves the `CapturePlan` value itself
  (`mt_interp::capture::resolve_plan`).
- **Invocation environments** (ADR-011 D.1 and its amendment of slice WS-K91). A safe callable's
  read-only template records `(level, index, value)` per capture; an invocation runs in an
  environment of synthetic `VariableEnvironment`s, one per captured scope level. A template that snapshots a
  cell gets a fresh environment per invocation (§6.9.4's private cells), as a one-shot callable
  (a child's, a fork's) does. A template of immutable bindings only — the common case since
  temporaries are assign-once bindings (ADR-012) — gets one environment, built with the template
  (`safe_callable.ENVIRONMENT`), read-only and of no process, which every invocation shares,
  across processes and workers, allocating nothing: the verifier's manifest rule guarantees no
  code stores into it, and no reflection reaches it (§6.8.2, §6.9.7).
- **Clean blocks** (ADR-T01 F row H10, TESSERA's decision T18; ADR-005's
  amendment). A clean closure's captured values are read with the capture engine's own readers
  (`capture::manifest_entries`, `captured_value`), in its manifest's order of immutable bindings,
  and a closure rebuilt from them in another process or actor gets one synthetic `VariableEnvironment` per
  scope level, as a safe callable's activation builds its environment. Neither compiler records
  anything new ([part 9](bootstrap-and-corpus.md#the-primitive-table-and-the-versions)).

## Sealed class-side state

Class variables, class-side instance variables and the global bindings are bound during their
class's initialisation — the boot phase for the corpus — and sealed afterwards (`Smalltalk
bootstrapSeal`; ADR-014). Their reads are therefore plain loads and need no versioned-cell
protocol. A `var` class variable (`'var Armed'`) stays a shared versioned cell.

- **The sealed state is an H1 tag.** A sealed binding is tag 1, which the access barrier already
  refuses to write (`ImmutableError`).
- **A class side is sealed** when its metaclass's declarations record is, which the class-side
  store path checks before the ADR-011 E.3 validation.
- **The declarations record** holds `{ name. form }` pairs, the form `var`, `local`, `dynamic` or
  `once`; a constant has no entry, and a class-side variable is a cell exactly when a pair names
  it `var` (runtime layout version 8; M7.0; ADR-021 F.1; the forms WS-B7.1).

**Every rebinding is code modification** (§28.3). `Smalltalk at:put:` advances the
code-modification epoch and is refused inside a transaction. The class-definition primitives of
ADR-021 C.3 (WS-A11.1) define a class at run time in four steps:

1. the new class is answered unbound and unsealed;
2. its class-side `initialize` stores into its fresh bindings;
3. `classSeal` seals them;
4. `classBind` publishes the subclasses links and the name, last.

A class's `SUBCLASSES` Array holds its direct subclasses in link order, then nil spare room
(WS-K81; the size audit's F20). A publication stores the new class at the count under the world
stop, or, when the Array is full, moves the entries into one of twice the count allocated before
the stop. Nothing unlinks: a removal and a new version leave the old class linked. `subclasses`
answers a fresh exact copy of the counted entries, and a saved image holds exact Arrays
(`mt_boot::save_heap`), so the spare room never shows.

An existing class is never unsealed; a header change beyond comment, category, package and added
class variables is a new version.

**Lookups and walks that stay linear in the image** (WS-K76; the size audit's F7, F17):

- **The globals table** keeps its keys sorted by name in byte order. The builder writes them so,
  and `globalAtPut` and `classBind` insert at the sorted place. Each key is the interned Symbol
  of its name, one key a name. A completed Symbol made by `Symbol basicNew:` is bound as the
  interned Symbol it is `==` to, and an uncompleted, mutable one is refused. The interpreter's
  lookups are binary searches: `Smalltalk at:`, `includesKey:` and `bindingAt:`, `at:ifAbsent:`
  (one search where it made two), and `Interpreter::global`, which the runtime's own signals
  read. Since WS-K81 so are the live compiler's (F21): `mt_boot::ImageView::global_binding`, and
  the compiler's scope `mt_boot::ImageGlobals` asks the table for each name a compilation meets
  instead of a copy of every name. The insertion still shifts the later entries, one shift under
  the stop (F20).
- **`Smalltalk boundClasses`** answers the classes bound to their own names in one pass (the
  primitive `globalBoundClasses`). The tools' walks of `Smalltalk keys`, with a lookup per key,
  were quadratic in the globals.
- **`Smalltalk allClasses`** answers the runtime's list of the linked classes sorted by name
  (`mt_interp::class_order`; the primitive `linkedClassesByName`). It holds class indices, so it
  needs no root, in `World` under a lock never held across a safepoint. It is kept per
  code-modification epoch and class-table length. Every publication, new version and rebinding
  advances the epoch, and a class's name is written once, when its class object is made.
- **`classNamed:`** of a name no global binds searches the same list (`linkedClassNamed:`) where
  it walked every class.
- **An application's build** (WS-K94; F22, F23). `bootstrapExcept:` looks each class its walk
  visits up by name (`Behavior nameOf:`) in a dictionary of the application's classes, then
  compares by identity; it scanned them all at each visit. `mt_boot::ImageView::find_symbol` is a
  probe of the hashed symbol table (ADR-038 B; WS-S1), as the runtime's and the live compiler's
  lookups are; `method_at` probes a class's method dictionary (WS-M1). The live compiler's
  `code_classes` takes `ScaledDecimal` from the session's values, found when the image opened, where
  it walked the class table for each method. Interning a new Symbol moves no other entry (F8).

**Mutable system state** lives behind services, which are actors from M3, reached through sealed
class variables: `Transcript` and `SystemChangeNotifier` (WS-E4), `PackageManager` (WS-C8.1).

## The class-side forms

`local`, `dynamic` and `once` are shortcuts over facilities (ADR-021 F.1, §4.9.1; WS-B7.1). They are
markers before the name in `#classVars`, `#classInstVars` and the classic definition string, with an
optional `:= rule`: a block, a literal or a parenthesised expression (`'local Cache := [ Dictionary
new ]'`, `'dynamic Current := nil'`, `'once Default := [ self new ]'`; `mt_syntax::tonel`'s
grammar). A `once` rule is a block; without one (`'once Settings'`, `WriteOnce rule: nil`) the
program makes the first store. Each form is a constant binding holding a facility:

| Form | Facility |
|---|---|
| `local` | `ProcessLocal` |
| `dynamic` | `DynamicBinding` |
| `once` | `WriteOnce` (WS-C8.1) |

**Desugaring** (D6, standard Smalltalk first). The Rust compiler desugars the plain name to the
facility's protocol:

- a read is the binding followed by `value`;
- a store is the binding, the value and `value:`;
- a store into a `dynamic` is a compile error; `Current value: x during: [ ... ]` binds an extent
  and reaches the facility itself.

The shortcut and the standard form compile to the same bytecode
(`crates/mt-compiler/tests/forms.rs`, the golden cases).

**Binding the facilities.** A class-side method that the boot planner generates with its source
text from the header, `initializeDeclaredBindings` (category `class initialization`), binds them:
`Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable`, the block a safe callable
because the rule runs in the accessing process. `Smalltalk bootstrapClasses` runs it before the
class-side `initialize`. A subclass gets one for its own slot of an inherited class-side instance
variable. It is the one method compiled without the desugaring, so the fixpoint recompiles it from
its source to the same bytecode.

**Reflection** respects the forms: `classVarNamed:` and `classVarNamed:put:` compile in the
class's scope, whose forms the image's record supplies (`mt_boot::live::class_context`).
`classVarIsBound:` answers whether a class variable has a value and evaluates no rule.

## Initialization rules

A write-once binding's rule runs under two demands: a read of the binding by its own rule signals
`RecursiveInitialization` (§4.9.4), and the rule may do no more than a transaction may, whoever reads
first (§4.9.5). The rule of a process-local binding is held to the first alone (§6.4): each process
evaluates it for itself. Both follow from one frame (`mt_process::rules`, `mt_interp::rules`; ADR-021 F.1's
amendment for 0.10.0):

- **The extent.** `WriteOnce >> valueOfRule:` and `ProcessLocal >> valueOfRule:` push
  `NativeKind::RuleExtent` over their send and send `value` to the rule above it. The frame names the facility, so a nested read finds the evaluation in
  progress and its primitive fails into the body that signals. Whatever ends the evaluation drops the
  frame: the rule's answer, an exception, a retry, an abort, a cancellation.
- **The restriction.** For the extent of a write-once rule the process is of kind `ProcessKind::Rule`, and outside a
  transaction it runs in the mode `InRule` ([part 3](ownership-and-authority.md#attempt-modes)),
  whose send asks the effect gate's own table (`TxClass`) what an attempt asks it. A row that an
  attempt admits and refuses in part asks `Process::rule_restricts`.
- **What the rule does not hold.** A handler established outside the rule and the `handles:` test of
  one, and a block given to `Transaction afterCommit:`, which outside a transaction runs at once.
- **Structured children.** The binding snapshot a structured operation hands its members (ADR-018
  E.9) carries the evaluations in progress, and a member begins as part of them (`Process.rules`).
  An independent process is refused in a rule, and one that existed before evaluates the rule
  itself.

## Shared facilities

Beside the manager, `Kernel-Shared` holds the facilities of D19's forms (ADR-021 F.1, F.2):

- **`WriteOnce`**, the once form's cell. It is unbound until a first store, which wins by one
  `Transaction atomic:` of read-check-store; the rule is evaluated in the reading process, inside
  the attempt when there is one; a later store fails with `ImmutableError`. A private region-0
  marker makes `nil` bindable (ADR-019 K.1 realised in the facility; the untracked bound read
  deferred). A read of an unbound cell without a rule signals `UnboundBinding` (§4.9.4). The rule is
  evaluated by the primitive `writeOnceRuleValue` in an extent of its own
  ([Initialization rules](#initialization-rules)).
- **`SharedCache`**, a cache over buckets of immutable chains with any number of writers. A fill
  is one linearizable write that may be lost but never leaves a bucket inconsistent; inside a
  transaction it is deferred to the commit (K.2). With a limit (`new:keeping:`), which lies in one more
  cell, a fill leaves the end of a full chain out, the oldest fill.

## Packages, declarations and the image format

- **Package records** (ADR-021 C.1). `Smalltalk packages` is a read-only Array of `Package`
  values — name, requirements, the two policies, the comment — lowered from the manifests and
  sealed with `SystemDictionary`'s class side. `compilerCompile` compiles under the class's
  package's temporaries policy from them.
- **The boot planner's refusals.** It refuses a fourth direct subclass of `Object`,
  `RemoteObject` being the third root (ADR-T01 B.1, the decision T10)
  (`BootErrorKind::Branch`, F.7) and a second class without a superclass (WS-K10).
- **Inherited fields** (ADR-004's amendment of 2026-12-25). A header shows the fields its class
  declares, so neither reader fills in a default equality key or refuses a key's entry it does not
  know. The planner does, from the instance layout: the default key is every representation field,
  the inherited ones first; an entry that names none, and a constraint outside the vocabulary, is a
  `BootErrorKind::Value` at the header's place. An inherited field keeps its constraint.
  `mt_boot::live::define_class` follows the same rules in a running image. An abstract value class has
  no descriptor: the constraints of its fields are an Array in the class object's `DESCRIPTOR` slot,
  and `Behavior class >> fieldConstraintsOf:` reads those of any value class.
- **A method's package** is what its category names, for the image keeps nothing else: `*Package` or `*Package-protocol`, the
  longest name of a package that there is, and the class's package without a star. One function decides it in the builder
  (`mt_syntax::tonel::extension_package`) and one in the image (`Package class >> nameInCategory:known:`), with one table of tests.
  A method whose category names another package than its directory is `BootErrorKind::Category`, with the category to write.
  Taking a file into a running image follows the same rule (`Package class >> problemOfCategory:ofMethod:in:onClassOf:known:`).
- **Declarations** (value classes, escape schemas) are data in the Tonel class header, loaded
  through privileged primitives. An escape schema says two things for restart offers (§19.12; ADR-041):
  `#resumption`, the kind of the value that the exception is resumed with, and `#summary`, what an
  offer shows of a field that not everybody may have.

The image format carries:

- a header: format version, hash salt, corpus content hash;
- a protected-metadata segment: class table, region/subdivision tables, `IdTable` and generator
  state, value descriptors, equality domains, escape-schema descriptors, code-modification epoch;
- the heap, the symbol table among its objects: special object 5, `{ SYMBOLS. SIZE. TOMBSTONES }`,
  hashed ([part 4](processes-and-scheduler.md#hand-overs-shared-state-and-code-modification)).

**Image format 5** is format 4 with immediate Floats (runtime layout 17; ADR-005's note on it). In an image of format
4 a Float that fits is an object, and would not be `==` to the same number computed today.

**Image format 4** has two reasons. Since runtime layout 15 (ADR-005's note on it) it is format 3
with the stand-ins of remote objects, byte objects under a header bit that a binary of format 3 does
not know: it refuses such an image instead of taking a stand-in for an ordinary object.

Since runtime layout 16 (ADR-005's note on it) it has another use of two slots, too: the object of a
range's footprint and the members of a subregion's lie in a slot that the kernel of an older image
does not read, so an image of format 3 is refused. So is an image of the present format with another
runtime layout or bytecode version, by every command that would run it
(`mt_boot::open_image_bytes_with`). The kernel's sources name their runtime layout too, in
`corpus/Kernel-Objects/runtime-layout.st`, and a binary of another layout does not build them
(`session::check_kernel_layout`): they would compile, and read the wrong slots.

**Runtime layout 18** parts an activation's environment from the view of it ([part 4](processes-and-scheduler.md)): a well-known
class more, `VariableEnvironment`. An image holds neither object, so the format stays 5, and the kernel's code is the same. It is
a layout of its own because every binary reads these slots.

**Image format 3**, with runtime layout 14 (ADR-042 B), is format 2 with other literals: an array
literal, a capture plan's names and an array literal among a pragma's arguments are completed
`LiteralArray`s (§1.11), where format 2 has read-only Arrays. The same layout has the slots and the
three well-known classes of the restart offers (ADR-041 M).

**Image format 2** (ADR-038, ADR-039 G; the administrator's decision D201; WS-S1) is the hashed
symbol table and the hashed method dictionaries, with runtime layout 12. The builder places the
Symbols in their names' byte order by their hashes, a function of the image's salt and the names, so
two builds of one corpus are byte-identical. The loader refuses an image of any other format, naming
the remedy — rebuild it: until 1.0 no older format is read —, and it validates the symbol table
before anything is relocated (`mt_heap::symbols`): every entry a completed Symbol whose stored hash
is its name's, reachable from its home slot, once, the counts exact, the table and its array no
values; and every completed Symbol outside it, a program's own copy, holds its name's hash and UTF-8
too. An image without a table or with another root is refused. `run`, `test`, `serve` and
`mcp` refuse a default image of another format in the working directory with its path and the image
next to the executable it was taken over; none rebuilds it.

**Method dictionaries** (ADR-039 B, option 2; WS-M1; image format 2). A class's and a metaclass's
dictionary is `{ SELECTORS. METHODS. SIZE }`, two parallel Arrays of `2^k` slots, `k` at least 2,
hashed by the selectors:

- **Where an entry lies.** At the first slot that was free for it from its home slot on, the low
  bits of the selector's identity hash; a free slot is `nil` in both Arrays. A Symbol's hash is its
  spelling's and the image's salt's, final from its completion, so no collection, compaction,
  re-form or load ever rehashes a dictionary, and two builds of one plan are byte-identical. Only a
  completed Symbol is installed.
- **One module.** `mt_heap::method_dictionary` finds, installs, removes, moves and walks the
  entries for the interpreter, the boot's builder, the live compiler, `ImageView` and the tests'
  image builder.
- **The sizes.** At most two thirds of the slots are taken; a removal shifts the later entries of
  its cluster back, leaving no tombstone, and one that leaves fewer than a quarter taken moves them
  into smaller arrays. So a dictionary has at most four slots an entry past the smallest, and an
  installation or a removal costs O(1) amortised.
- **Under the world stop** (§28.3, ADR-015 H7) an installation, a removal and a class update's
  regenerated method store what they allocated before it; one that finds the dictionary changed
  meanwhile prepares again, and a removal whose smaller arrays the heap refuses keeps the old ones.
- **A walk is in slot order**, which is the order of the hashes' low bits: a hashed table filled from
  it is made at its full size, as `Behavior >> methodDictionary`'s `IdentityDictionary` is, since one
  that grows meanwhile clusters and costs the square of the entries. The corpus's own hashed
  collections are walked in lanes instead ([part 9](bootstrap-and-corpus.md#the-hashed-collections-one-walk)).
- **The loader checks each one** (E.1): the shape, two Arrays of its own, free in the same slots,
  every method a CompiledMethod, every selector a completed Symbol reachable from its home, `SIZE`
  the count. An image that fails is refused as corrupt.

For TESSERA (runtime layout version 15; ADR-005's notes, ADR-T01 D.1) the loader also
refuses H0's `REMOTE` on any object that is not a stand-in — an identity byte object of 24 bytes,
neither completed nor resized, of tag 1 —, as it refuses a mark its object does not support
([part 2](object-header.md#formats)). Under `manytalk run --project … --build-dir <dir>` a
project's image is built into `<dir>/<name>.mtimage` (`ResolvedProject::image_in`; ADR-T01 F row
H12, TESSERA's decision T28) instead of the project's `build/`, so that processes started
together on one project each build and load their own.

What a project runs, `#run` of its `project.st`, is compiled into the finished image as its entry point, the slot `ENTRY_POINT`
of the image's root (`crate::build::build_application`), and `manytalk run` starts that method as it starts the one of
`--eval`. The reader keeps where the expression stands (`mt_syntax::tonel::RunExpression`), and the plan checks it before there is
an image (`BootPlan::check_doit`), so that its errors have a line of `project.st` (ADR-035 B.2).

## Code under a changed class layout

An instruction that reaches an instance variable carries its slot number. Where a class gets other
variables while the program runs (§28.3), its code is **renumbered** and not compiled again
(`mt_bytecode::renumber`; ADR-005's amendment; WS-LY2): every installed method and block that was
compiled for the class or one below it, and the code that only running activations, blocks or a
program still hold.

- **Instructions stay where they are**, so an activation goes on at its `pc`, a block is the same
  block, and the result is what the compiler would write.
- **A variable without a number goes by an entry.** It is removed, or its number doesn't fit the
  instruction. Three opcodes, which only the session knows, have an entry of a list instead. It says
  which instances have the variable and where, and every change carries it along with the contents.
  Where the receiver has it no more, `FieldRemoved` is signalled before any effect.
- **A name is no variable.** One that is added or renamed later and has the name of a removed one is
  another: code from before the change never reaches it.
- **The verifier refuses these opcodes**, and the save of an image refuses a method that has one. A
  load doesn't look for them.

`mt_interp::renumbering` prepares the new bytecodes before the world stop and stores them in it, as a part of
the change of a class ([part 8](bootstrap-and-corpus.md#a-changed-class-layout)).

## The one writer

Every compound code modification the tools make is one request to the `PackageManager` actor
(ADR-021 C.1, C.2, C.6; WS-C8.1): `PackageManager apply: aCodeChange`. The manager is the third
system service, spawned in the boot phase, bound to its sealed class variable `Service` and idle in
the saved image.

- **The requests.** `CodeChange` is a value hierarchy: `MethodSave`, `MethodRemoval`,
  `PackageDefinition`, `PackageRemoval`, `ClassSave`, `ClassUpdate` and `ClassRemoval` (the class
  changes WS-C8.2's). A `ClassUpdate` that adds instance variables reaches the objects that exist, and
  brings methods along ([part 10](web-tools-and-mcp.md#classes-definition-the-classifier-and-new-versions)). Its `removed` is how
  many values somebody has agreed to lose; the event refuses more, and the refusal says how many there are. A program that
  says nothing isn't asked, but for an evaluation or a test run of a workspace, whose change takes no values, whatever it says
  (`applyForEvaluation:`, in the manager's turn, which knows the sender; ADR-035, K.4 item 6). A change that no tool asks for and that names
  no writer is its sender's (`writerOfChangeFor:throughTools:`): the one of an evaluation in a browser's tab is its user's. The record of a class's
  definition, new version or change names the methods that came with it (`SystemChange newMethods`), and its maker is their last writer; it stays one
  record, however many they are. A method that got a variable's new name by itself is marked there (`#rewritten`), and its last writer stays who it was.
- **Numbers.** `objectsOfPackages:` counts the objects of an application's classes, with the dry run of a layout change that never happens.
- **One writer.** The manager's turn is ADR-011's structured-op lock: one writer, non-reentrant
  turns in acceptance order, so two tools' changes never interleave.
- **Inside a transaction** the request is refused before effect (ADR-019 H.4).

A method save:

1. compiles through `Compiler compile:in:classified:`;
2. is refused as `stale` when the method changed after the epoch the requester read it at — the
   epoch of its last change, which `SystemChangeNotifier lastChangeEpochOf:side:selector:` answers
   for every announced writer;
3. installs through `Behavior >> addSelector:withMethod:`, the primitive refusing the protected
   selectors of a value class;
4. answers a `CodeChangeResult` (`kind`, `className`, `side`, `selector`, `category`, `epoch`,
   `warnings`).

**A refusal** is a `CodeChangeRefusal` value — `compileFailed`, `stale`, `refused` (with a
`reason` and the `properties` it concerns), `unavailable`, `notFound` — signalled as
`CodeChangeRefused` by `apply:` or handed to the block of `apply:ifRefused:`; the image is as it
was. The browser's `code.save` and `code.removeMethod` (`ToolSession`, WS-E8.1) are one `apply:`
each.

**A new package** whose name takes another one's methods, Shop-Core while Shop has some in `*Shop-Core-x`, is refused to the tools alone
(`ChangeJournal isThroughTools`), for who uses them can save the methods first. To a program the result names them in its `warnings`, which its
print string shows too, and the sources' writer moves them with the package's first `package.st`. The same definition again is
`#noChange` to a program, and `refused` to the tools. Refused to the tools alone is also a package, or a class in the same package, whose
name differs from another one's in capitals alone, since on a Mac and on Windows both would have one file.

**The primitives stay individually atomic** (§28.3), so a direct `addSelector:withMethod:` outside
the manager stays legal. Every change the manager applies is published to `SystemChangeNotifier`
as the direct path publishes it: the package operations as `#packageDefined` and
`#packageRemoved` (C.7), and a package's redefinition in place (its requirements and comment,
ADR-035 K.4 item 3) as `#packageChanged` (WS-K42). A record comes in through `notify:` alone, which an evaluation of a workspace can't get around
([part 10](web-tools-and-mcp.md)). A class comes in many steps, each an advance of the code-modification epoch, and with one
record at their end. So both paths first tell the notifier how many advances may come (`changing:during:`), and it
takes none of them for a change that nobody announces.

The class changes the manager applies — a class defined at run time, the classifier, new versions,
removal — and the browser that sends every change are described in
[part 10](web-tools-and-mcp.md).

## The in-image compiler

The image carries the compiler as kernel code mirroring the Rust crates class by class (ADR-021 B.1;
`corpus/Kernel-Compiler`; WS-B6, slices B6.1 to B6.3). `Compiler compile:in:classified:`, the
browser's save, compiles in the image on `MethodCompiler`. Its Rust twin
`primCompile:in:classified:` (`compilerCompile`) remains for the tests that compare the two, and
doits stay on the Rust path (D37, question 13).

### The front end

| Class | Role |
|---|---|
| `Scanner` | the token classes of `mt_syntax::lexer` over the UTF-8 bytes of the source |
| `NumberParts` | numeric literals exactly as the Rust lowering builds them (floats, decimals) |
| `Parser` | the permissive grammar of `mt_syntax::parser`, into a `ProgramNode` tree |
| `PolicyRules` | ADR-004's seven rejections with `mt_compiler`'s messages, as `PolicyError` |
| `ClassDefinitionReader` | a Tonel class header into a `ClassDefinition` value |

- **The tree's nodes** are `MethodNode`, `DoItNode`, `SequenceNode`, `ReturnNode`,
  `AssignmentNode`, `SendNode`, `CascadeNode`, `BlockNode`, `LiteralNode`, `LiteralArrayNode`,
  `BraceArrayNode`, `VariableNode`, `TemporaryNode` with its ADR-012 form, and `PragmaNode`. They
  carry Rust-style byte spans and are identity objects built once and only read.
- **The errors** are `PolicyError`, with `ParseError` and `CompileError` beside it.
- **The models** are the interface between the front end and the back end: `MethodModel`,
  `BlockModel`, `ManifestModel`, `TempDecl`, `PragmaModel`, `PrimitiveModel`, `BindingReference`.
  They are values mirroring `mt_bytecode::model` field by field, naming classes and bindings
  instead of holding heap objects, printed in the disassembler's format over the opcode table
  `Bytecodes`. Both printers indent by at most 40 levels; a deeper line names its own.
- **`ClassDefinitionReader`** reads a header, never a file (B.6), into a `ClassDefinition` with
  its `VariableDeclaration`s, `EscapeSchemaDefinition` and `ExportProjectionDefinition`. It reads
  the declaration grammar of `mt_syntax::tonel` with its refusals and positions. Its `equalityKey`
  is `nil` for a header that names none, as `ClassDef::equality_key` is `None`.

Every method of every class in the image parses and passes the policy in the image, and every
header the browser renders reads back (the headers leg of B.4).

### The back end

The back end mirrors `mt_compiler` and `mt_bytecode::verifier`:

- **`ScopeAnalyser`** is the class context of a class or metaclass as
  `mt_boot::live::class_context` builds it: the instance variables of the chain root first, behind
  the sixteen runtime slots of a class object for a class side or a class-like receiver; the class
  variables with their declaring classes; Smalltalk's globals; the primitive table's effects. It
  reads every class-side name's form from its declaring class's declarations record
  (`Class >> classSideDeclarations`, an immutable read of the metaclass's `{ name. form }` pairs).
  `for:changing:to:` is the context that a class will have once a class above it, or it itself, has
  other instance variables (§28.3): the methods of such a change are compiled before it is made.
  Its receiver kind is `mt_compiler::boundaries`' (`ReceiverKind::of_chain`): for TESSERA
  a method below the third root `RemoteObject` has an owned receiver, a resident of its
  home's region, and one below `RemoteStandIn` a shareable one, a stand-in, which crosses every
  boundary as an `ActorReference` does (ADR-T01 B.1, D.1).
- **`BindingRules`** decides ADR-012 §2's verdicts under `#immutable` and `#classic`.
- **`CodeGenerator`** (with `CodeScope` and `ManifestBuilder`) emits bytecode version 2 exactly as
  `mt_compiler::codegen` does: the special selectors, the inlined control forms (the `ifNil:`
  family since slice WS-K90) with their loop-capture exclusion, cascades,
  brace arrays, pragmas and primitives, `maxStack`, the capture manifests of §6.8.3. It enforces
  ADR-004's policy at the generator's points.
- **The class-side forms** are desugared in the image as `mt_compiler` desugars them:
  `CodeGenerator` reads and stores a `local`, `dynamic` or `once` name through its facility's
  `value` and `value:`, refuses a store into a `dynamic` one, lets `value:during:` reach a
  `dynamic` facility, and compiles the generated `initializeDeclaredBindings` plainly.
- **`BytecodeVerifier`** applies the Rust verifier's rules with its messages.
- **`BoundaryRules`** gives slice A13's warnings.

**Names in a source.** `VariableRenamer` gives the instance variables that a method uses their new names, by the spans of
the nodes that mean them: an argument or a temporary of the old name is not the variable, and every other byte stays. Where
the new name means something else in the method, it answers why (ADR-021's amendment "The tools say what happens").

**Assembly.** The façade `MethodCompiler` answers a `MethodModel` with no effect
(`modelFor:in:policy:`), or assembles it into a `CompiledMethod` installed nowhere through the
privileged primitive `compiledMethodAssemble`. That primitive re-verifies the model with
`mt_bytecode::verify_method`, the verifier of record, and lowers it through the boot's live
lowering, Symbols interned and bindings resolved to the image's own binding objects. Five
immutable reads reflect an installed method: `methodBytecodes`, `methodLiterals`, `methodHeader`,
`methodTemps`, `methodDisassemble`.

### The fixpoint

The bootstrap fixpoint is the proof of D2 that in-image recompilation yields byte-identical
bytecode (ADR-021 B.4, B.5):

- **Per package.** `Recompiler fixpointReportFor:` recompiles every method of a package in the
  image and compares each model with the installed method in B.4's order (`manytalk verify
  <corpus> <image> --fixpoint --package P`). `scripts/check.sh` runs it over `Kernel-Objects` with
  the debug binary.
- **One method, for its positions** (§28.1). `SourcePositions rangeIn:before:` has a method compiled again by `PositionedGenerator`, a `CodeGenerator` that
  records the expression of each instruction, compares the result as the fixpoint does, and answers a place in the source only if nothing differs.
  `Context >> sourceRange` asks it, and `lineOf:in:width:` makes the line for a person of it. For a whole stack
  `ofCharacters:` has each method compiled once, up to a number of characters. Compiled code has no table of positions.
- **The whole corpus.** `Recompiler fixpointReport` walks every package in load order and compiles
  its methods as the callbacks of one plain `parallelCollect:` over `{ class. selector. source }`
  triples, then compares them serially in B.4's order. The callbacks capture nothing owned, lend
  nothing and answer values: a `MethodModel` and its boundary warnings' texts (B.5).
- **The result.** Every method of the corpus, the generated ones included, reaches the fixpoint
  with no difference (`manytalk verify <corpus> <image> --fixpoint [--parallel]`, the release
  gate's step 2).
- **The headers leg** reads every class's header as the browser renders it — the forms and rules
  of its class-side declarations and its own export projection included — back into a
  `ClassDefinition` equal to what the class answers reflectively.
