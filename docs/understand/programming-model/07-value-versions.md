# Example 7 — A value-version workflow that constructs replacements without changing existing values

Spec: §33.6 item 7, §28.6. Executable form: `corpus/Examples-ProgrammingModel/Example07ValueVersions.class.st`
(matrix row E-33.6-07). Run it with `manytalk test --filter Example07`.

## The problem

`ExampleMoney` is a value class with the fields `amount` and `currency`. Values are completed and
immutable, and their descriptor (fields, equality key, domain, constraints) is protected: it cannot
be edited in place (§28.6.1). A reflective store into the descriptor fails with `ProtectedObjectError`
(§28.2), and one into a completed value with `ImmutableError`, both before any effect. So how does an application add a `scale` field to its money
values?

## The workflow (§28.6.2)

1. **Establish and validate the new descriptor** and
2. **establish the new concrete value class.** Both happen in one privileged operation:

   ```smalltalk
   version2 := ValueClass named: #ExampleMoney fields: #(amount currency scale) equalityKey: #(amount currency scale).
   ```

   The result is a fresh class with its own descriptor and its own nominal equality domain. It is
   answered, not bound: `Smalltalk at: #ExampleMoney` still answers the first version, whose
   descriptor is unchanged. A Tonel class header with `#kind : #value` is the declarative form of
   the same operation.
3. **Install its permitted ordinary behaviour.** The new class inherits the `ValueObject` protocol
   (`fromFields:`, descriptor reflection, `=` and `hash`); methods of its own go through the
   ordinary code-modification protocol (§28.3).
4. **Optionally rebind the name.** `Smalltalk at: #ExampleMoney put: version2` makes code
   compiled from now on mean the new version. Code and values holding the old class are unaffected.
   The rebinding is code modification (§28.3, ADR-014 §3): the name's binding is sealed — an
   assignment `ExampleMoney := version2` fails with `ImmutableError` — so `at:put:` is the one way
   to rebind it; it advances the code-modification epoch and is refused inside a transaction.
5. **Leave existing values with their original descriptors.** Establishing a version migrates
   nothing.

## The interactive form: the new-version workflow of `PackageManager` (ADR-021 C.4, C.5)

The steps above are what a program does by hand. A development tool takes the same steps as one
request to `PackageManager`, the image's one writer of code modification (slice WS-C8.2), starting
from the edited class header:

```smalltalk
header := 'Class { #name : #ExampleMoney, #superclass : #ValueObject, #kind : #value,
	#fields : [ #amount, #currency, #scale ],
	#constraints : { #amount : #number, #currency : #text },
	#category : ''Examples-ProgrammingModel'' }'.
(PackageManager classify: (ClassDefinitionReader read: header) against: ExampleMoney) kind.
	"#descriptorChanging, deciding #(#fields #equalityKey): never an edit of the existing class"
PackageManager apply: (ClassSave
	package: #'Examples-ProgrammingModel' definition: header comment: nil
	newVersion: true methods: #()).
```

The classifier (§28.6.1) names the protected property and refuses to apply the edit in place; the
workflow then establishes the new descriptor and class (steps 1–2) under the bound name, recompiles
every method of the old class from its source against the new definition and installs them (step
3 — refused before any effect, every failure listed, when a method no longer compiles), runs the
class-side `initialize`, seals the class side and rebinds the name (step 4), and publishes
`#classVersioned`. The old class is retired, not replaced (step 5): it stays reachable and linked,
with its descriptor, domain, methods and values, which keep their class and hash; `PackageManager
isRetired:` and `versionOf:` tell the versions apart. Migration stays the application's, as below.
The class browser offers this workflow with its **Create new version** button when a header save is
descriptor-changing. A class with subclasses gets no new version (the subclasses would stay under
the retired class).

## Constructing replacements (§28.6.3)

Migration is ordinary application computation. It reads old values through their accessors and
completes new values through the new descriptor, whose constraints are validated like any other
construction:

```smalltalk
replacement := version2 fromFields: { old amount. old currency. 2 }.
```

The migration acquires no authority to modify old values, bypass completion, mutate descriptors or
alter an existing value's hash. Values have no allocation identity to transfer, so there is no
`become:`.

## Installing replacements (§28.6.4, §28.6.5)

Replacing references is a separate step and obeys the ordinary rules: ownership, shared storage,
actors, transactions. In the example the holder is an identity object, an account record:

```smalltalk
account balance: replacement.
```

The account is still the same object with the same identity hash; only the contents of one field
changed. An ordinary migration may stop half way; a migration that must be all-or-none uses a
transaction, with the descriptors already established outside it.

## What did not change

- `old class == version1`, `old class valueDescriptor == oldDescriptor`, `old hash` is the hash it
  had, and `old = (version1 amount: 100 currency: 'CHF')`.
- `old = replacement` is false in both directions: the versions are distinct nominal domains, and
  the runtime never infers that equal-looking old and new values are interchangeable (§28.6.5).
- The old descriptor stays available for reflection and reconstruction while anything refers to it
  (§28.6.6): `version1 fromFields: #(100 'CHF')` still completes to a value equal to `old`.

## Containers

Migrating dictionary keys or set members is the application's business: hashes change, domains
change, keys may collide. `Conformance-ValueEvolution.ValueEvolutionTest>>testContainerMigrationHandlesKeyCollisionsAndChangedDomains`
(row F-34.3-125) shows a migration that decides what a collision means.
