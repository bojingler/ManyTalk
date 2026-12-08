# ManyTalk — Foundation Specification and Semantic Contract

## Status and purpose

ManyTalk is a parallel Smalltalk built around synchronous message sends, explicit object identity, immutable values, reflective logical execution, ownership-controlled storage, and shared scheduling infrastructure.

This specification defines the language’s semantic foundation. It does not prescribe a particular transactional-memory algorithm, compiler organization, object layout, garbage collector, or worker implementation.

ManyTalk provides four levels of parallelism:

| Level | Mechanism | Application-visible semantics |
|---|---|---|
| **0 — Implicit** | Ordered speculative execution | Refinement of ordinary reference execution |
| **1 — Fine** | Explicit futures | Independent computations with explicit result observation |
| **2 — Structured** | Task scopes and parallel collections | Bounded child lifetimes, settlement, and declared ordering |
| **3 — Coarse** | Tasks and actors | Independent activities and serialized actor turns |

The defining rule is:

> **Implicit parallelism is an optimization of reference semantics. Explicit parallelism is a language facility with its own concurrency semantics.**

A useful ManyTalk implementation does not depend on Level 0 producing parallel execution. Explicit concurrency, structured execution, ownership, and transactions remain useful when Level 0 is disabled.

### Normative terminology

- **Must** and **must not** state conformance requirements.
- **May** identifies implementation freedom.
- **Should** identifies an implementation-quality recommendation.
- **Baseline** identifies the semantics defined by this document.
- **Extension** identifies a separately declared facility whose additional semantics must be published.

Code examples illustrate protocols. A library specification may select different selectors without changing the required semantics.

### Conformance

A full implementation provides the baseline facilities defined here.

A staged implementation may expose a declared subset. It must:

1. Identify unavailable facilities and protocols.
2. Reject unsupported operations before performing their effects.
3. Preserve all semantic prerequisites of the facilities it exposes.
4. Not describe a restricted subset as full baseline conformance.

Replay, unrestricted native integration, public `become:`, and graph-promotion facilities are optional extensions unless explicitly identified otherwise.

Full baseline conformance includes:

- the minimum ownership protocols in §§4.11–4.22 and their boundary rules in §7.5;
- closure boundary invocation under §6.8;
- safe callables under §6.9;
- transfer-result collection operations under §11.9;
- declarative exception escape schemas under §19.11;
- the associated corpus facilities and interaction tests.

An implementation may provide additional protocols, but those protocols do not replace the required minimum.

A structured child allocates by default under an allocation lease in the allocation domain selected by the execution that accepted it (§4.3, §4.21). Allocation authority passes further only to structured descendants within the enclosing structured lifetime, and not at all through a lease restricted as nondelegable (§4.22). An independent activity never receives allocation authority over another execution’s storage.

---

# Part I — Objects, Storage, and Authority

## 1. Object model

The root hierarchy is:

```smalltalk
Object
    ValueObject
        Magnitude
        ...
    IdentityObject
        ...
    RemoteObject
        ...
```

`Object` is abstract. Its only direct subclasses are `ValueObject`, `IdentityObject` and `RemoteObject`. Every application-visible object belongs to exactly one of the three. An instance of a subclass of `RemoteObject` has identity, as an identity object has (§1.1, §2), whose object ID is its home's (TESSERA §1.1.1) rather than the image's; outside its home it is represented by a stand-in.

Ordinary subclass creation and reflective modification must preserve this division.

### 1.1 Identity and equality

For identity objects:

```smalltalk
a == b
```

is true exactly when both references denote the same identity object.

For value objects, `==` is **representation identity**:

```smalltalk
a == b
```

is true exactly when `a` and `b` are instances of the same class with identical completed representations (§1.2).

Representation identity implies value equality: when `a == b`, also `a = b`. The converse does not hold. Equal values may differ in class or representation: `1 = 1.0` and `0.0 = -0.0` are true, while `1 == 1.0` and `0.0 == -0.0` are false (§1.8.4).

For a value object:

```smalltalk
a identityHash = a hash
```

is always true.

Both `==` and `=` return false when exactly one operand is a value object and the other is an identity object.

These are enforced language rules. Ordinary method replacement cannot redefine them inconsistently.

Identity classes may define additional equality semantics within the identity branch. Such equality does not change allocation identity.

### 1.2 Value objects

A value object has no observable allocation identity.

Its declared value equality must be:

- reflexive;
- symmetric;
- transitive;
- stable after construction;
- consistent with hashing.

Equal values have equal hashes.

Each concrete value class has a runtime-established **value descriptor** defining:

- its immutable representation;
- its equality domain;
- its equality-key fields;
- its construction-validation rules;
- its hashing and failure-export treatment.

Ordinary application classes establish these properties through the declarative mechanism in §1.7. Exceptional domains use the privileged mechanism in §1.8.

An application assertion that comparison or hashing code obeys the value laws is not sufficient. Ordinary method replacement cannot install the semantic equality, hashing, or completion operations of a value class.

Equality may cross class or representation boundaries only through a protected equality domain. For example, an integer and an exactly equivalent fraction may belong to the same protected numeric domain.

Consequently:

> Value equality does not imply equal classes or interchangeable reflective representations.

Representation identity (§1.1) observes these differences. Two values have identical representations when they are instances of the same class and:

- each representation field of one holds either a value whose representation is identical to that of the corresponding field of the other, or the same identity object;
- the elements of a non-pointer representation, such as the bits of a number, the characters of a string, or the bytes of a byte sequence, are equal element for element, signs and special encodings included.

The direct value-to-value acyclicity rule in §1.4 makes this comparison well-founded.

Representation identity is defined by representations, never by allocations. Values constructed separately with identical representations are `==`. A value and any copy the runtime makes of it, for transfer, failure export, image save and restore, or physical coalescing, are `==`. Representation identity therefore exposes no allocation identity.

An optimizer must not substitute one equal value for another where class, reflective fields, protocol behavior, or representation identity would change.

Physical coalescing is permitted only when all application-visible observations are preserved, and therefore only between values with identical representations.

### 1.3 Value construction

The baseline distinguishes construction storage from a completed value.

During construction:

- internal storage may be initialized;
- the object is not yet an application-visible completed value;
- ordinary value equality, hashing, reflection, and publication are unavailable;
- construction references must not escape into application state.

Completion validates:

1. The declared representation.
2. The equality key.
3. The absence of direct value-to-value cycles.
4. Embedded-reference validity.
5. Any required construction invariants.

After completion, the application-visible representation is immutable.

A separate mutable builder may be an ordinary identity object. Completing a builder creates a value; it does not change the builder’s identity branch.

Reflective writes cannot modify a completed value. Reflective class changes cannot alter the equality or hashing contract of existing values.

### 1.4 Embedded references

A value may contain identity-object references.

If such a reference contributes to equality or hashing, it contributes the referent’s identity, not its mutable contents.

Embedding a reference does not:

- transfer ownership;
- make its referent immutable;
- grant access authority;
- extend a borrow;
- prevent revocation.

The graph formed by direct value-to-value references is acyclic. Identity references terminate this construction check.

### 1.5 Floating-point and Fraction values

Floating-point values obey the value-equality contract through the baseline numeric domain (§1.8.4).

In particular, NaN representation and equality must not make `=` non-reflexive: every NaN is `=` to every NaN.

Operations requiring IEEE numerical-comparison behavior use a separate protocol, which does not affect `=`, `hash`, or the ordering of §1.8.4:

- `ieeeEquals:`, `ieeeLessThan:`, and `ieeeLessOrEqual:` compare as IEEE 754 does: a comparison involving a NaN is false, and `-0.0` compares equal to `0.0`;
- `isNaN`, `isInfinite`, and `isNegativeZero` classify a value.

`Magnitude` provides ordering only for values whose domains support it. The baseline numeric domain orders all its values (§1.8.4).

`Integer>>/` answers an `Integer` when division is exact; `Fraction numerator:denominator:` constructs a lowest-terms fraction and permits denominator 1 as a representation. The Foundation's `(1/1)` is realized as `Fraction numerator: 1 denominator: 1`. Class-sensitive operations (`class`, `isInteger`, `printString`) are unaffected by cross-representation equality.

### 1.6 Immutable representation and shareability

ManyTalk distinguishes:

| Property | Meaning |
|---|---|
| **Immutable representation** | The value’s own representation cannot change. |
| **Boundary-shareable data** | Its passage is permitted by a particular boundary protocol. |
| **Deeply shareable value** | Every reference reached through its value representation terminates at a protocol permitting the relevant passage. |
| **Immutable handle** | A value or controlled reference-bearing object whose protocol restricts access to its referent. |

Deep shareability does not require every referent to be immutable. Actor references, shared references, and controlled handles may be admissible.

An immutable handle must use trusted or runtime-enforced access rules. Subclassing a handle class does not establish authority.

Reflection must not extract an unrestricted reference from a handle. Extracted references either remain restricted or extraction is rejected.

### 1.7 Declarative user-defined values

#### 1.7.1 Value declarations

The baseline provides a declarative mechanism equivalent to:

```smalltalk
ValueClass
    named: #Point
    fields: #(x y)
    equalityKey: #(x y).
```

This is illustrative declaration syntax, not an ordinary message-send protocol capable of redefining the underlying semantics.

A declaration establishes a runtime-protected value descriptor containing:

- the concrete class;
- a finite, ordered list of representation fields;
- an ordered selection of equality-key fields;
- a fresh nominal equality domain;
- supported declarative construction constraints.

The default equality key contains every representation field in declaration order. Explicitly excluding a field is permitted: equal values may have different non-key fields, subject to §1.2’s prohibition on substituting observably different representations. Such values are equal but not `==` (§1.1).

Field names must be distinct. Key entries must identify declared fields and must not be repeated.

A declaration is accepted only after the runtime validates its complete descriptor. Rejection establishes no partially usable value class.

#### 1.7.2 Nominal domains

Each ordinary concrete value declaration receives a fresh equality domain.

The domain is not identified by a mutable class name, source spelling, or application-defined object equality.

Two values from different ordinary domains are unequal, even when their key fields contain equal data.

Subclassing does not confer membership in the superclass’s domain. A concrete subclass requires its own complete value descriptor and receives a fresh domain under the ordinary mechanism.

An abstract value superclass may provide ordinary behavior without defining an instantiable representation.

#### 1.7.3 Runtime-derived keys

For ordinary declarative values, semantic equality is determined by:

1. Equality-domain identity.
2. Componentwise equality of the declared key fields.

A key field contributes:

- for a completed value, that value’s protected semantic equality key;
- for an identity object, the referent’s allocation identity.

The runtime reads declared fields directly. It does not obtain keys by sending application getters, invoking comparison blocks, or following mutable referent contents.

The declaration cannot supply executable key-extraction code.

The direct value-to-value acyclicity rule in §1.4 makes recursive structural comparison well-founded. Identity references terminate structural comparison.

Unfinished values and construction references cannot be key components of a completed value.

#### 1.7.4 Enforced equality

For value receivers, semantic `=`, `==`, `hash`, and `identityHash` are protected operations.

For ordinary declarative values, equality uses only the established descriptor and the rules above. It does not dispatch to replaceable application comparison methods, including comparison methods on embedded identity objects.

These rules establish reflexivity, symmetry, transitivity, and stability without trusting an application promise about arbitrary code.

An application may define other comparison protocols. Those protocols do not redefine semantic value equality and need not obey its laws unless their own contracts require it.

#### 1.7.5 Derived hashing

The runtime derives a value’s semantic hash from:

- its protected equality domain; and
- the protected contributions of its equality-key components.

Equal keys in the same domain must produce equal hashes.

An identity component uses the stable identity contribution required by §2.4, not the referent’s ordinary application-defined `hash`.

The runtime may compute or cache hashes lazily. A cache is protected metadata, not a mutable application field.

A value’s semantic hash remains unchanged after completion, including across relocation, transaction acceptance, image save and restore, and ordinary code replacement.

The baseline does not prescribe a particular hash algorithm or promise equal hashes in independently created images.

Application-defined alternative hashes may use separate selectors. They do not replace `hash` or `identityHash` for values.

### 1.8 Protected exceptional equality domains

#### 1.8.1 Purpose

A protected equality domain may admit multiple classes or representations, including cross-representation numeric equality.

Ordinary application declarations cannot:

- join an existing exceptional domain;
- register pairwise equality bridges;
- replace a domain’s comparison or hashing implementation;
- change the interpretation of existing domain members.

Possession of a domain descriptor grants no registration authority.

#### 1.8.2 Domain contract

Each exceptional domain has an immutable, versioned semantic descriptor specifying:

- admissible representations;
- membership and completion validation;
- one domain-wide equality relation;
- compatible stable hashing;
- treatment of special representations;
- protected encoding and reconstruction rules.

The domain must provide either:

1. A canonical-key construction whose runtime comparison establishes the value laws; or
2. A trusted or verified implementation of equality and hashing establishing those laws across **all** admitted representations.

Registering independently supplied pairwise comparisons is insufficient. Agreement must hold across the whole domain, including transitivity through a third representation.

Numeric domain rules must explicitly address signed zero, NaNs, exactness, and any other representation distinctions relevant to equality or hashing. The baseline numeric domain does so in §1.8.4.

#### 1.8.3 Privileged installation

Exceptional-domain installation is a privileged semantic operation, not ordinary application method replacement.

A privileged implementation must establish the declared laws through its trusted implementation, accepted verification mechanism, or canonical-key construction. Finite testing alone is not a general proof of those laws.

The installed implementation forms part of the runtime’s trusted semantic core unless its relevant properties are mechanically verified.

Admission of a new representation requires the same privileged validation. It must preserve the equality and hashes of existing values and establish compatibility with every representation already admitted.

An incompatible revision requires a new domain. Existing values retain their original domain and descriptor.

An implementation need not expose exceptional-domain installation to applications.

#### 1.8.4 The baseline numeric domain

The baseline provides one exceptional domain for numbers. It admits integers, fractions, scaled decimals, and IEEE 754 binary64 floating-point values, and it treats signed zero, NaNs, and exactness as follows.

**Representations.** Each number has at most one representation of each admitted kind, except that a scaled decimal has one for each scale. An integer has one integer representation, whatever its magnitude. A fraction is in lowest terms with a positive denominator. Integer division answers an integer when the division is exact, while `Fraction numerator:denominator:` may construct a fraction with denominator 1, a representation of its own (§1.5). A scaled decimal is an exact rational in lowest terms with a positive denominator together with its scale, an integer from 0 to an implementation-defined bound of at least 1000, counting the fraction digits it prints: `1.50s2` has the value `3/2` and the scale 2, and `3/2` has one scaled-decimal representation for each scale. The scale belongs to the representation, not to the value. A floating-point value is its binary64 datum, and every NaN has one canonical NaN representation.

**Equality.**

| Values | Rule |
|---|---|
| Finite numbers | `=` when their exact rational values are equal: `1 = 1.0`, `(1/2) = 0.5`, and `1 = (Fraction numerator: 1 denominator: 1)` are true; `(1/3) = 0.3333333333333333` is false |
| Scaled decimals | `=` by exact rational value, whatever the scale: `0s2 = 0`, `1.5s1 = (3/2)`, `1.5s1 = 1.5`, and `1.5s1 = 1.50s2` are true |
| Zero | `-0.0 = 0.0` and `0.0 = 0` |
| Infinities | each infinity is `=` to itself and to no other number |
| NaN | every NaN is `=` to every NaN and to no other number |

These rules make `=` reflexive, symmetric, and transitive across all admitted representations.

**Hashing.** `hash` is derived from the exact rational value of a finite number, and from the kind of a special value (positive infinity, negative infinity, or NaN), so that `=` numbers have equal hashes: `1 hash = 1.0 hash`, `(1/2) hash = 0.5 hash`, `0 hash = -0.0 hash`, and `1.5s1 hash = (3/2) hash`. A scaled decimal's scale does not contribute.

**Representation identity** (§1.1) keeps apart what equality identifies across kinds, scales, and signs: `1 == 1.0`, `1 == (Fraction numerator: 1 denominator: 1)`, `1.5s1 == (3/2)`, `1.5s1 == 1.50s2`, and `0.0 == -0.0` are false; `1 == 1`, `(1/2) == (1/2)`, `1.5s1 == 1.5s1`, and `Float nan == Float nan` are true. A scaled decimal keeps its class and scale under the class-sensitive operations of §1.5: `1.5s1 printString` is `'1.5s1'`.

**Ordering.** `<`, `<=`, `>`, `>=`, `max:`, and `min:` follow one total order of the domain that is consistent with `=`:

- finite numbers are ordered by their exact rational values, so `(1/3) > 0.3333333333333333` and `1.5s1 < 2`;
- negative infinity is below every finite number, and positive infinity above every finite number;
- every NaN is above every other number and equal to every NaN.

For any two numbers, exactly one of `a < b`, `a = b`, and `b < a` holds. `-0.0 < 0.0` is false because the two are equal.

IEEE 754 comparison remains available through the protocol of §1.5.

The admission of scaled decimals is a compatible revision of the domain (§1.8.3): integers, fractions, and floating-point values keep the equality, hashes, and order they had, and a scaled decimal compares with each of them by the rules above.

### 1.9 Construction and completion

#### 1.9.1 Ordinary construction

Application factories may perform ordinary computation to obtain field contents and initialize construction storage.

The runtime alone performs completion.

For a declarative value, completion validates at least:

- every required field is initialized;
- the representation matches its descriptor;
- all key components are admissible;
- direct value references are acyclic;
- embedded references satisfy the applicable storage and authority rules;
- all declared construction constraints hold.

The descriptor is fixed before completion and cannot depend on mutable application state.

No partially completed value becomes application-visible on failure.

#### 1.9.2 Declarative constraints

The baseline may provide a small fixed vocabulary of constraints, such as representation-kind checks, membership in a declared value domain, and bounds on supported scalar representations.

Such checks use protected operations, not replaceable application predicates.

Unsupported constraints are rejected when the descriptor is established.

Application factories may perform additional validation. Such validation is ordinary application behavior: it is not a runtime-enforced invariant unless represented by a supported descriptor constraint or a protected exceptional-domain validator.

Consequently, changing or bypassing a factory must not compromise value equality, hashing, representation immutability, or the structural completion rules.

#### 1.9.3 Completion safety

Completion must not invoke arbitrary application equality, hashing, printing, serialization, or validation callbacks.

Factory failure follows ordinary exception or transaction semantics. It does not implicitly roll back earlier ordinary effects.

Completing a value grants no new authority over embedded references and does not make them boundary-shareable.

### 1.10 Value evolution and the protected semantic core

A value descriptor is immutable after establishment.

Ordinary reflective modification cannot change:

- an existing class’s value representation;
- its equality domain or key selection;
- its construction constraints;
- semantic equality or hashing;
- its protected encoding rules;
- the descriptor associated with an existing value.

The baseline rejects such modifications before effect. A changed representation or equality declaration requires a new concrete value class and descriptor.

An extension may provide explicit migration, but it must create valid new values and define reference replacement separately. It must not silently alter the equality or hash of existing values.

Ordinary methods remain dynamically replaceable, including:

- factories and convenience constructors;
- accessors;
- arithmetic and other domain operations;
- printing;
- application serialization;
- alternative comparison protocols.

Replacement remains subject to ordinary synchronization, ownership, and transaction rules.

Changing an accessor does not change which stored field contributes to semantic equality. Changing a factory does not change completion validation. Changing an application serializer does not change trusted failure export.

Reflection may inspect permitted descriptor information and completed representations, but cannot mutate protected descriptors, unfinished construction storage, or completed value fields through an unrestricted path.

Interactive development must distinguish ordinary behavior replacement from descriptor evolution.

Changing factories, accessors, printing, or other replaceable methods remains an ordinary code-modification operation.

Changing representation fields, equality-key selection, domain membership, construction constraints, or protected encoding requires a new descriptor and, for an ordinary declarative value, a new concrete value class.

A source-level name may be rebound to the new class through the ordinary synchronized binding-modification protocol. That rebinding does not alter existing values, their classes, their descriptors, their equality, or their hashes.

A new ordinary declaration receives a fresh nominal equality domain even when presented by development tools as a new version of an earlier class.

Version labels, matching source names, and migration relationships do not establish cross-version equality.

---

## 2. Identity objects and hashing

### 2.1 Stable object IDs

Every published identity object has a stable 64-bit object ID.

An ID:

- is unique within an image’s identity domain;
- remains unchanged;
- is never assigned to another object in that domain;
- does not encode allocation order, address, ownership, or scheduling order.

Exhaustion signals allocation failure rather than wrapping or reusing IDs.

Saving and restoring an image preserves its identity domain and IDs. Merging independently created identity domains is outside the baseline.

### 2.2 Definitive identity hashes

An identity hash must be definitive before application execution receives or uses it.

This includes tentative application computation inside:

- an explicit transaction;
- a closed child transaction;
- a Level 0 attempt.

A definitive identity hash:

- remains unchanged for that object;
- survives relocation, acceptance, merge, and publication;
- is consistent across executions permitted to access the object;
- need not be unique;
- need not reveal or encode the object ID.

An implementation must not return a temporary hash and repair its consequences at publication.

### 2.3 Hash finalization is not publication

Establishing a hash does not:

- publish an object;
- expose tentative fields;
- transfer authority;
- make an allocation survive rollback;
- authorize a boundary crossing.

Internal hash metadata may survive physical rollback only when the same surviving object retains the same semantics.

A replacement allocation in a new attempt is a different object and may receive a different hash.

### 2.4 Identity-bearing values

When a value’s hash depends on an identity reference, that contribution must use a stable identity contribution.

It must not use:

- an address;
- a provisional identity token;
- mutable referent contents;
- a hash that changes at publication;
- an ordinary user-defined `hash` without the required stability guarantee.

This requirement applies recursively through nested values.

Before the value’s hash is returned, definitively cached, or used by application computation, all required identity contributions must be definitive.

Publication must preserve every accepted hash-dependent calculation, including:

- bucket selection;
- branch decisions;
- partitioning;
- ordering decisions;
- cached derived values.

Repairing a known hash table is not sufficient.

### 2.5 Numeric ID observation and reservation

An interface exposing numeric IDs must return definitive IDs.

The baseline treats first-time numeric-ID assignment as a validated operation:

- an unresolved Level 0 attempt must settle to the relevant logical point before irreversibly reserving a nonreusable ID;
- inside a transaction, reservation may occur at a valid transaction-local frontier;
- abort does not make a reserved ID reusable.

A runtime deriving an identity hash from an ID must obey the same reservation rule before exposing that hash.

A runtime may avoid this restriction for hashing by establishing stable hashes independently of IDs.

Unvalidated Level 0 work must not permanently consume the identity domain through abandoned reservations.

### 2.6 Resource behavior

Allocation and reservation may fail under their declared resource semantics.

Speculative resource consumption does not authorize arbitrary new application-visible outcomes. Level 0 must not manufacture persistent resource unavailability merely to evade progress requirements.

Resource-query interfaces must declare whether they are:

- ordinary application interfaces with reference semantics; or
- implementation diagnostics.

---

## 3. Storage and the memory model

### 3.1 Logical storage locations

A logical storage location is the smallest independently accessible unit defined by its storage protocol.

Examples include:

- an instance-variable slot;
- an indexed reference or immediate-value element;
- a global-binding cell;
- a captured mutable lexical cell;
- a defined unit or overlapping range of byte or native storage.

Different fields of an object are distinct locations.

Object identity, ownership, physical adjacency, and cache-line placement do not by themselves establish a data dependency.

### 3.2 Atomic access units

At minimum:

- reference reads and writes are atomic;
- supported immediate-value accesses are atomic;
- compound updates require synchronization or a transaction;
- byte and native storage declare their atomicity and overlap rules.

Reflective access has the same memory semantics as equivalent ordinary access.

Managed native interfaces must not bypass these rules.

### 3.3 Sequential consistency

The baseline managed-memory model is sequentially consistent:

> Observable managed-memory operations admit a total order consistent with each logical process’s program order and the synchronization rules.

Ordinary writes are individually observable:

```smalltalk
shared x: 1.
shared y: 2.
```

They are not an atomic pair.

An explicit transaction publishes its managed-memory changes as one indivisible event.

### 3.4 Strong transaction isolation

Ordinary accesses participate in the protocol required to prevent observation of partial transaction publication.

Transactions are serializable with respect to:

- other transactions;
- ordinary managed-memory operations at their defined access units.

#### 3.4.1 Instrumentation follows authority

The ownership model of §4 is the baseline’s mechanism for confining transactional instrumentation. Conflict detection, read validation, and the participation of ordinary accesses in the isolation protocol are required only for locations over which more than one execution can hold access authority at once. Every location written inside a transaction remains covered by rollback (§16.2).

| Storage | Executions that can hold access authority (§4) | Inside a transaction | Ordinary access |
|---|---|---|---|
| Deeply immutable values (§1); constant bindings and bound write-once bindings (§4.9.1) | None writes | No tracking | No isolation protocol |
| Process-owned storage; dynamic and process-local bindings (§§6.3–6.4); lexical cells (§6.8.5); allocations of the attempt | Its owner, or one exclusive borrower or allocation-lease holder while the owner’s access is suspended (§§4.15–4.16, §4.21) | Rollback coverage only: prior contents are recorded, for example in an undo log; no read validation and no conflict detection | No isolation protocol |
| Actor-owned storage (§14) | The actor’s active turn | Rollback coverage only | No isolation protocol |
| Shared storage (§4.14); objects of shared regions (§4.14.5); mutable global and class-side bindings and unbound write-once bindings (§4.9.1); live shared lexical cells where an extension provides them (§6.8.5) | Any execution | Rollback coverage, conflict detection, and validation (§16.3, §16.7) | Each access participates in the isolation protocol: one linearizable event that never observes a partial publication (§3.3) |

The class of an access follows from the authority under which it is made, not from the code that makes it. It is fixed for the duration of an attempt: region creation, conversion, and transfer are forbidden inside a transaction (§16.6), and grants established inside it are transaction-local (§4.16.5).

Within a transaction family (§20), storage of the rollback-only classes that an authority plan lends to closed children stays in its class: the plan lends each footprint exclusively to one child or read-only to several, and sequential lending follows established order (§4.16.5). Validation across the family concerns shared storage.

Static ownership, effect, and construction analysis (§4.10) may decide the class of an access before it is made only where it proves the same class. An implementation may instrument more than this section requires. It should not impose conflict detection or read validation on storage that only one execution can access (§34.4).

This section governs transactions and their isolation from ordinary accesses. Level 0 speculation (Part VI) runs a continuation ahead of predecessors that act under the same authority, so it tracks private storage as well (§23).

### 3.5 Native storage

Each managed native-storage protocol must define:

- accessible ranges;
- atomic access units;
- overlap detection;
- ownership;
- transaction compatibility;
- memory ordering;
- relocation and lifetime rules.

Unmanaged access is outside the managed-memory guarantee and is forbidden inside transactions unless a separately specified interface provides compatible semantics.

---

## 4. Ownership and access authority

### 4.1 Governing rule

Possession of a reference and authority to access its protected state are separate.

Every protected access must be justified by the current logical execution’s authority.

This applies to ordinary access, reflection, closures, contexts, handles, and managed native interfaces.

Unauthorized reads and writes are rejected before accessing protected contents.

Identity comparison and other explicitly permitted identity-only operations need not grant access to contents.

### 4.2 Baseline ownership domains

Mutable storage belongs to one declared domain:

| Domain | Baseline authority |
|---|---|
| **Process-owned region** | Its owning logical process |
| **Actor-owned region** | The active turn under actor authority rules |
| **Shared region** | Executions authorized by its sharing protocol |
| **Transfer escrow** | No application access except through the transfer protocol |
| **Runtime-protected region** | Only declared runtime protocols |

A region may contain registered subregions or ranges supporting narrower grants.

Storage ownership persists independently of whether an execution currently has access.

### 4.3 Default allocation

Unless an operation selects another authorized allocation domain:

- a root process allocates mutable objects in its process-owned region;
- an independent child allocates in its own process-owned region;
- a structured child allocates under its **default allocation lease**;
- an actor turn allocates in its actor-owned region.

A structured child’s default allocation lease is established together with the child’s acceptance, in the allocation domain its invoking execution has selected at that moment: a region of the invoking execution’s ownership domain, or an allocation lease the invoking execution holds, beneath which the child’s lease is then a descendant (§4.22).

The child’s mutable allocations belong to that lease’s destination region and ownership domain from allocation onward. Only the child may access them until it settles. After settlement, the invoking execution accesses the surviving allocations under its own authority (§4.21.9).

Such allocation does not first create child-owned storage and subsequently adopt or transfer it.

A structured operation may instead select **private allocation** for its children (§4.21.2). A child with private allocation allocates in its own process-owned region, as an independent child does. Its allocations do not become accessible to the invoking execution; they leave the child only through the transfer protocols of §§4.17–4.20 and §11.9.

Transaction allocation remains tentative within its allocation and transaction domains.

Completed values have no mutable ownership domain of their own, but their embedded references retain their restrictions.

Structured borrowing does not change a child’s default allocation domain.

A structured child may additionally receive explicit allocation leases under §4.21. While such a lease is selected through its allocation-domain protocol, fresh mutable allocations belong to that lease’s destination region and ownership domain from allocation onward.

Outside that explicit allocation-domain binding, the child continues to allocate under its default allocation lease, or privately when private allocation was selected.

### 4.4 Outgoing references

A region may reference storage in another region only under a declared reference protocol.

Following a reference requires authority for the destination.

Authority over an object does not imply authority over everything reachable from it.

The runtime may use region metadata, checked construction, or verified analysis to enforce this rule.


### 4.5 Shared regions

Creating or converting storage to shared access requires an explicit protocol.

That protocol establishes:

- eligible readers and writers;
- synchronization requirements;
- transaction compatibility;
- outgoing-reference restrictions;
- revocation behavior;
- treatment of existing aliases.

Conversion is synchronized with outstanding accesses and borrows.

It must not silently turn an actor-exclusive or borrowed reference into unrestricted shared state.

The minimum protocol creates shared regions empty and admits new objects into them only by allocation (§4.14.5). Converting existing storage to shared access is not part of the minimum protocol.

### 4.6 Ownership transfer

A transfer moves a declared region or transfer unit between owners.

A valid transfer requires:

1. Transfer authority over the complete unit.
2. Valid outgoing references.
3. Settlement of incompatible accesses and borrows.
4. Atomic revocation of the sender’s incompatible authority.
5. Atomic establishment of destination responsibility.

Existing aliases may remain physically present. They do not retain revoked authority.

A transfer does not clone mutable storage.

### 4.7 Structured borrowing

Borrowing delegates bounded authority without changing ownership.

The baseline supports:

- exclusive mutable borrows;
- shared read-only borrows;
- disjoint partitions;
- sequential lending.

A borrow declares:

- protected footprint;
- permitted operations;
- authorized borrower;
- lifetime;
- descendant delegation;
- return and revocation rules.

An exclusive borrow suspends overlapping parent and sibling access.

Read-only borrows prohibit mutation of the footprint by all executions while active.

Physical serialization does not justify overlapping simultaneous exclusive grants. Sequential lending must return one grant before issuing the next.

### 4.8 Borrow establishment and return

Before granting authority, the runtime validates compatibility and coordinates in-flight ordinary and speculative accesses.

Authority returns only when the borrower and authorized descendants can no longer use it.

Cancellation requests, suspension, and callback-body completion alone do not establish that condition.

Structured settlement precedes expiration or reclamation of borrowed authority.

### 4.9 Globals and runtime metadata

Global-binding cells and class-side shared state are shared managed storage.

A globally accessible binding must not expose an exclusively owned reference without an admissible sharing or handle protocol.

Class, method, scheduler, and process metadata are runtime-protected. Their public protocols define permitted inspection and modification.

Reflection does not bypass these protections.

#### 4.9.1 Forms of global and class-side bindings

Smalltalk programs keep defaults, caches, registries, and settings in global and class-side bindings. Such a binding is reachable from every process, so a mutable binding is shared managed storage under §3.3–3.4 and may hold only data admissible for repeated sharing. The following forms give each use a binding whose sharing and access cost match it.

Every global binding, class variable, and class-side instance variable has exactly one form. A binding declared without a form is a constant.

**Constant.** Bound when its class is initialized, or when the global is defined, and immutable afterwards. Ordinary execution never stores into it; code modification may rebind it (§28.3). Because it does not change during execution, reading it requires neither the shared-access protocol nor transactional tracking.

**Write-once.** Unbound until its first store. The first store wins; every later store fails before effect, as a store into a completed value does (§1.3). A write-once binding may declare an initialization rule that computes its value when the binding is read while unbound. The reading process evaluates the rule; if another first store is accepted meanwhile, the process discards its own result and answers the accepted value. The rule is an application callback with the effect and failure contract of §6.4: if it fails, the binding stays unbound and the reading process receives the failure. While unbound, the binding is shared managed storage, so a first store inside a transaction is published with the transaction. Once bound, the binding is read as a constant.

**Shared cell.** A mutable binding. Each read and each store is one shared access (§3.3–3.4) with the semantics of §4.14.2: linearizable outside a transaction and part of the transaction's coherent view inside one. Compound updates are atomic only inside a transaction or through another specified synchronization protocol.

**Process-local.** One value per logical process, established by an initialization rule of §6.4. A store affects only the storing process. A process-local binding is per-process state, not shared managed storage: it may hold anything its process may hold, and its accesses need no shared-access protocol. Inside a transaction its stores obey §17.3.

**Dynamic.** A dynamic binding (§6.3). A read answers the innermost binding in the reading process's dynamic extent, otherwise the declared default.

Constant, write-once, and shared-cell bindings hold only data admissible for repeated sharing (§7, §7.5): deeply shareable values, shared and read-only references, actor references, and handles whose protocols admit sharing. A store of anything else fails with `BoundaryViolation` before effect.

What a child process inherits from process-local and dynamic bindings follows §6.2–6.4.

A constant binding that holds a process-local facility, a dynamic binding, or a handle to a service realizes the corresponding form. A declaration of the form is a convenience for that arrangement, not a separate mechanism.

Typical uses are:

- values computed once, such as defaults: constants, or write-once bindings when they are computed lazily;
- per-process caches and settings: process-local bindings;
- context passed to children: dynamic bindings;
- caches shared across processes: shared cells holding values, or a service;
- registries with several writers: a service, that is, an actor (§13) owning the registry, reached through a constant binding to its reference.

#### 4.9.2 Shared allocation for class-side objects

A class may allocate the objects of its class-side state in a shared region (§4.14.5) and keep references to them in constant or write-once bindings. Every access to such an object is then a shared access (§3.3–3.4), only data admissible for repeated sharing may be stored into it, and compound updates are atomic only inside a transaction or through another specified synchronization protocol.

The minimum protocol does not convert ordinary objects that already exist into shared managed storage (§4.5).

### 4.10 Runtime enforcement and optimization

The baseline semantics are dynamically enforceable.

Static ownership analysis, effect analysis, and verified construction may remove checks.

Annotations alone do not grant authority. Unverified declarations must be checked dynamically or rejected.


## 4.11 Minimum protocol vocabulary and common rules

### 4.11.1 Required facilities

The baseline provides:

- explicit process-owned regions;
- allocation into an authorized region;
- fixed-size shared storage;
- registered subregions and storage ranges;
- exclusive mutable and shared read-only borrowing;
- atomic disjoint-borrow plans;
- sequential lending;
- explicitly defined transfer units;
- single-recipient transfer-result endpoints;
- deterministic disposition of unclaimed transfers.
- default and explicitly requested allocation delegation for structured children;
- fresh-storage access and settlement for delegated allocations.
- protected temporary footprints over allocation-lease fresh storage;
- structured borrowing of those footprints without permanent registration;
- mandatory invalidation and settlement of temporary-footprint lifetimes.
- redelegation of allocation authority to structured descendants within the enclosing structured lifetime;
- settlement of allocation-lease trees without changing destination ownership.

These facilities need not support every object layout or native-storage representation. Unsupported representations must be identified and rejected before effect.

The baseline must support ordinary managed reference slots and indexed reference storage.

### 4.11.2 Descriptors and capabilities

The protocol distinguishes:

| Object | Meaning |
|---|---|
| **Region descriptor** | Identifies a region; grants no protected access by itself |
| **Region control capability** | Authorizes specified structural operations for the current owner |
| **Footprint descriptor** | Identifies registered storage; grants no access by itself |
| **Borrow request** | Describes proposed delegation; grants no access |
| **Borrow lease** | Records an accepted, bounded grant |
| **Transfer-unit descriptor** | Identifies a sealed ownership-transfer unit |
| **Shared reference** | Grants the shared operations explicitly supported by that reference |
| **Transfer receiver** | Authorizes the single claim of a transfer result |
| **Allocation request** | Describes proposed structured allocation delegation; grants no authority |
| **Allocation lease** | Authorizes its designated execution to allocate fresh storage in a specified owned region and access that storage during a bounded structured lifetime |


Descriptors may be retained after authority changes. Retention does not preserve revoked authority.

Capabilities are runtime-enforced. Copying a reference to a capability does not change its authorized principal, lifetime, or operations.

Region control capabilities in this minimum protocol are owner-bound. They do not cross an independent boundary as ordinary shared data.

An allocation lease is not a region control capability.

It does not authorize access to existing region members, permanent registration changes, transfer-unit definition, ownership transfer, or independent delegation.

Copying a reference to an allocation lease does not change its designated execution, destination ownership domain, or lifetime.

An allocation lease delegates only through structured redelegation under §4.22, and not at all when its accepted policy restricts it as nondelegable.

Redelegation creates a distinct lease for a designated structured child. It does not make the source lease usable by another execution.

A delegable allocation lease remains distinct from a region control capability. It grants no permanent registration, ownership-transfer, sealing, or unrestricted structural authority.

### 4.11.3 Acceptance and continuation

Each effectful operation below has one specified acceptance or linearization point.

Unless otherwise stated:

- cancellation delivered before acceptance leaves the operation unaccepted;
- validation failure or resource exhaustion before acceptance leaves application storage and authority unchanged;
- after acceptance, the operation is not reported as an ordinary pre-acceptance failure;
- the runtime establishes the accepted operation’s result or mandatory cleanup continuation before delivering pending cancellation;
- resources needed to complete accepted bookkeeping, return authority, or dispose of escrowed storage are secured before acceptance.

An implementation may suspend before acceptance to coordinate in-flight accesses or obtain runtime resources. Such suspension is a cancellation point.

Suspension does not confer authority.

An operation must not wait for an incompatible **ordinary grant** to expire unless it is explicitly a settlement or return operation, or an explicitly waiting shared-storage access (§4.14.2). Conflicting establishment attempts against such grants fail with `BorrowConflict`.

A conflict caused solely by a transaction-local grant is governed by §4.16.6. An external establishment operation may transparently suspend or cause internal transaction recovery instead of reporting `BorrowConflict`.

This exception does not permit partial establishment. After coordination, the operation must validate its complete requirements before its original all-or-none acceptance point.

### 4.11.4 Error categories

The minimum protocol distinguishes at least:

- `OwnershipError` — missing or revoked authority;
- `AccessSuspended` — a refinement of `OwnershipError`: authority that is present but suspended by a live ordinary grant (§4.15.6), which a handler of `OwnershipError` also receives;
- `InvalidFootprint` — unsupported, malformed, stale, or overlapping registration;
- `BorrowConflict` — incompatible live grant;
- `RegionSealed` — attempted structural change to a sealed unit;
- `BoundaryViolation` — inadmissible crossing or stored reference;
- `TransferStateError` — operation invalid for the endpoint’s state;
- `AlreadyClaimed` — a second claim;
- `TransactionEffectError` — operation unavailable in the current transaction;
- resource failure under the implementation’s declared resource protocol.

These conditions must be distinguishable by programmatic inspection. Exact exception class names are a corpus choice.

Failures themselves obey boundary and transaction failure-export rules.

### 4.11.5 Transaction classification

The minimum protocol uses three transaction classifications:

1. **Transactional**  
   Its application-state effects are tentative and covered by rollback.

2. **Structured transaction-compatible**  
   It is available only through the transaction’s structured collection machinery. Its grants cannot survive that machinery’s settlement or rollback.

3. **Forbidden in a transaction**  
   It signals `TransactionEffectError` before effect, including when the operation would otherwise complete immediately.

A transaction-local lease return is mandatory settlement, not a forbidden external authority operation.

### 4.11.6 Ordinary and transaction-local grants

The runtime distinguishes two classes of accepted borrow grant.

| Grant class | Meaning |
|---|---|
| **Ordinary grant** | A borrow established outside a transaction through an ordinary structured borrowing protocol |
| **Transaction-local grant** | A borrow established through the structured transaction-compatible machinery of §4.16.5 |

Both classes enforce the declared footprint, permissions, designated execution, delegation restrictions, and lifetime.

Acceptance of a transaction-local grant establishes real access exclusion for its lifetime. It does not make that grant an independently published application authority operation.

In particular:

- conflicting accesses must not proceed while the grant remains active;
- grant bookkeeping is not ordinary transactional storage;
- rollback cannot restore authority until affected executions have settled;
- external conflict handling follows §4.16.6 rather than the ordinary suspended-authority error rule.

A transaction-local grant remains transaction-local after child acceptance or merge. Neither event converts it into an ordinary grant.

Every such grant must end before the enclosing outer transaction publishes successfully or delivers an outcome across its abort boundary.

An **external execution**, relative to a transaction-local grant, is an execution outside the outer transaction attempt containing that grant. This includes an ordinary process and an execution belonging to another outer transaction.


---

## 4.12 Explicit owned regions and allocation

### 4.12.1 Region creation

Conceptually:

```smalltalk
region := OwnedRegion create.
```

Creation produces:

- a fresh, empty region descriptor;
- an owner-bound control capability;
- a region owned by the invoking logical process.

An actor turn may instead create a region in its actor ownership domain. Such creation requires turn authority.

The region remains owned by that domain after the creating activation returns.

**Acceptance:** The region and its control capability become established together.

**Suspension:** Permitted before acceptance.

**Cancellation and failure:** Before acceptance, no region is established. After acceptance, the region exists even if cancellation prevents ordinary use of the result. Ordinary reachability and reclamation rules apply.

**Transactions:** Explicit region creation is forbidden inside a transaction in this minimum protocol. Transactional allocation into an existing authorized region remains supported.

A descriptor does not keep an otherwise unreachable application graph semantically alive merely by describing its region. Physical reclamation remains an implementation matter.

### 4.12.2 Allocation domain

Conceptually:

```smalltalk
region allocateDuring: [
    object := SomeClass new.
    ...
].
```

This establishes a dynamic default allocation domain in the current logical process.

It does not:

- create a child;
- transfer ownership;
- grant authority over another owner’s region;
- extend into an independently created child;
- override value-construction rules.

**Acceptance:** The allocation-domain binding becomes active immediately before the body begins.

**Authority:** The caller must hold the region’s allocation authority. A borrow does not include allocation authority. Allocation authority may instead be supplied by the current owner’s region capability or by a live allocation lease under §4.21. An allocation lease is selected through its restricted allocation-domain protocol. Possession of that lease does not authorize unrestricted use of the destination region’s control protocol.

**Suspension:** Establishing the binding may coordinate in-flight runtime work. The body may suspend according to its ordinary execution domain.

**Exit:** Normal return, exception, cancellation, and non-local return restore the previous allocation domain through mandatory cleanup.

Restoring the allocation domain does not undo completed allocations or ordinary mutations.

**Transactions:** The binding and allocations are transactional. Retry restores the transaction’s entry binding and discards its allocations. Successful commit retains surviving allocations in the selected region.

Allocation into a sealed region is rejected before allocation.

### 4.12.3 Allocation acceptance

Each allocation establishes its region membership as part of that allocation’s ordinary or transactional acceptance.

A failed allocation adds no application-visible member.

A constructor that fails after an ordinary allocation does not implicitly roll back that allocation or preceding mutations. Transaction rollback remains separate.

---

## 4.13 Registered subregions and ranges

### 4.13.1 Structural model

Every allocation belongs to one region and one leaf subdivision of that region.

A region may have a registration tree of subregions. A registered range identifies storage within an allocated object without creating a new object identity.

A footprint is one of:

- a whole registered subregion;
- a registered range;
- a finite union of registered, nonoverlapping footprints.

Footprints denote storage, not arbitrary transitive object graphs.

Following a reference outside a footprint requires separate authority.

### 4.13.2 Registering a subregion

Conceptually:

```smalltalk
part := region
    registerSubregionContaining: members.
```

The operation assigns the listed direct members of the region’s current leaf subdivision to a fresh child subregion.

Requirements:

- the caller holds structural authority;
- every member belongs to the specified subdivision;
- members are distinct;
- no incompatible borrow covers affected storage;
- the region is not sealed.

Registration does not transfer ownership or change object identity.

**Acceptance:** The membership reassignment and publication of the subregion descriptor occur atomically.

**Suspension:** Permitted before acceptance for quiescence.

**Failure or pre-acceptance cancellation:** Membership is unchanged.

**Transactions:** Forbidden.

### 4.13.3 Registering ranges

Conceptually:

```smalltalk
range := region
    registerRangeOf: indexedObject
    from: first
    length: count.
```

The operation requires structural authority over the containing storage.

The range:

- uses the storage protocol’s logical access units;
- lies entirely within existing storage;
- does not split an indivisible access unit;
- records the layout or structural version required for validity.

Zero-length ranges are permitted and contain no locations.

A batch operation must be provided:

```smalltalk
ranges := region registerDisjointRanges: specifications.
```

It either establishes all registrations or none.

**Acceptance:** Successful registration becomes visible atomically after bounds, layout, and disjointness validation.

**Suspension:** Permitted before acceptance.

**Failure or pre-acceptance cancellation:** No registration in the batch takes effect.

**Transactions:** Forbidden.

### 4.13.4 Disjointness and stability

Two footprints are disjoint exactly when they contain no common logical storage location.

Distinct object references or distinct input positions are not evidence of disjointness.

Whole-object footprints overlap every registered range within that object. Ancestor subregions overlap their descendants.

While a footprint is borrowed:

- its membership and relevant layout are stable;
- conflicting resize, relocation of logical membership, or layout modification is rejected;
- physical relocation that preserves logical locations remains permitted.

An unborrowed registration does not itself prohibit structural mutation. A structural operation must either preserve the registration or atomically invalidate it.

Using an invalidated descriptor fails with `InvalidFootprint`.

Delegated fresh allocation follows §4.21’s separate fresh-storage authority plan.

It must not move existing allocations between subdivisions, resize existing objects, invalidate registered ranges, or silently enlarge an existing borrower’s authority.

A footprint restricted to existing slots, ranges, or members remains restricted to those locations.

Whole-region and ancestor-subregion grants must also be checked for compatibility with the proposed allocation plan. A plan cannot evade an incompatible grant by describing new storage as fresh.

The runtime may maintain protected allocation subdivisions for delegated growth. This bookkeeping is not an application registration operation and grants no structural authority to the borrower.

### 4.13.5 Unregistration

Unregistration removes a registration without changing ownership or stored contents.

It requires structural authority and no live lease dependent on the registration.

**Acceptance:** The descriptor becomes invalid atomically.

**Suspension:** Permitted before acceptance.

**Transactions:** Forbidden.

Unregistration does not revoke an accepted borrow. Such a request fails with `BorrowConflict`.

---

## 4.14 Minimum shared-storage protocol

### 4.14.1 Creation

Conceptually:

```smalltalk
shared := SharedStorage
    size: count
    initial: initialValue.
```

This creates a fixed-size indexed region of managed reference slots.

Every slot initially contains `initialValue`.

The operation returns:

- a read-write shared reference;
- an attenuated read-only shared reference, obtainable without further authority;
- an owner-bound management capability for registration and borrowing.

The storage has no unrestricted application-visible backing reference.

`initialValue` must be admissible for repeated sharing with every holder of the shared reference.

**Acceptance:** The initialized storage and its initial capabilities become visible together.

**Suspension:** Permitted before acceptance.

**Cancellation or failure before acceptance:** No shared storage is published.

**After acceptance:** The storage remains shared. Cancellation does not convert it back to exclusive ownership.

**Transactions:** Creation is forbidden in this minimum protocol.

General conversion of arbitrary owned object graphs into shared storage is not required by this protocol. Shared regions of ordinary objects are created empty and filled by allocation (§4.14.5).

### 4.14.2 Shared access

The required interface includes:

```smalltalk
shared at: index
shared at: index put: value
shared awaitAt: index
shared awaitAt: index put: value
shared readOnly
```

A read-only reference rejects writes before accessing protected contents.

Stored values must satisfy the repeated-sharing boundary contract. A write validates its value before changing the slot.

**Linearization outside a transaction:** Each read or write is one managed-memory operation under §3.

**Inside a transaction:** Reads and writes participate in the transaction’s coherent view and atomic publication.

**Suspension:** Access may suspend for transaction or authority coordination. Outside a transaction, cancellation accepted before the access leaves that access unperformed. After the access, cancellation does not undo it.

**Failure:** Invalid bounds, insufficient capability, or invalid stored data leave the slot unchanged.

**Suspended access:** An access whose authority is suspended by a live ordinary grant (§§4.15.4–4.15.6) signals `AccessSuspended` before accessing protected contents.

The waiting forms `awaitAt:` and `awaitAt:put:` instead wait until no ordinary grant suspends the access:

- the wait is a managed wait and a cancellation point; cancellation accepted before the access leaves it unperformed;
- waiting accesses to the same storage proceed in the order in which they began waiting;
- before its linearization point, the access revalidates its capability, its bounds, the admissibility of a stored value, and the grants then live, as §4.16.6 requires after suspension;
- an access whose suspending grant is held by the waiting execution or by one of its structured ancestors signals `AccessSuspended` at once, because that grant cannot return before the waiting execution settles.

The wait ends when the ordinary grants that suspend the access have returned. It promises no progress against ordinary grants that keep the storage borrowed: unlike a transaction-local exclusion (§4.16.6), an ordinary grant returns only when its holder settles, and the runtime does not preempt it.

A conflict caused solely by a transaction-local grant is coordinated under §4.16.6 for both forms. Inside a transaction, a waiting access follows the transaction’s coordination and recovery rules.

Compound operations are not atomic unless performed in a transaction or through another specified synchronization protocol.

### 4.14.3 Sharing and revocation

The read-only and read-write shared references are boundary-shareable bearer capabilities.

Their ordinary passage does not transfer the storage’s ownership domain.

In the minimum protocol:

- these capabilities do not expire or support discretionary revocation;
- read-only attenuation cannot be reversed using the attenuated reference alone;
- accepted borrows may temporarily suspend conflicting operations through all existing aliases;
- management authority does not grant an uninstrumented access path.

A shared read-only capability restricts its holder. It does **not** freeze the storage against other writers. Only an accepted read-only borrow provides that stronger guarantee.

### 4.14.4 Management and reclamation

The creating process or actor domain owns the management capability.

Loss or termination of that manager does not invalidate outstanding shared references.

The storage remains usable through those references and is reclaimable when no longer reachable.

The minimum protocol has no explicit shared-storage destruction operation.

### 4.14.5 Shared regions of ordinary objects

Conceptually:

```smalltalk
shared := SharedRegion create.
counter := shared allocateDuring: [ Counter new ].
```

This creates an empty shared region and returns:

- the region, a boundary-shareable capability to allocate into it;
- an owner-bound management capability for registration and borrowing.

**Allocation:** While a shared region is selected with `allocateDuring:`, the selecting execution’s allocations belong to it from allocation onward, as under §4.12.2, including the objects a constructor creates. Existing objects are not converted (§4.5).

**Access:** Every execution may read and write the slots of the region’s objects unless an accepted borrow suspends that access (§§4.15.4–4.15.6). Each read and each write of a slot — by a method, by reflection, or by a primitive — is one shared access with the semantics of §4.14.2: linearizable outside a transaction and part of the transaction’s coherent view inside one. The objects’ classes mediate access through their methods. The minimum protocol provides no read-only attenuation of an individual object; read-only shared references to indexed slots remain available through §4.14.1.

**Stored references:** A slot holds only data admissible for repeated sharing (§7.5). References to objects of shared regions are admissible. A store of anything else fails with `BoundaryViolation` before changing the slot.

**Compound operations** are not atomic unless performed in a transaction or through another specified synchronization protocol.

**Sharing:** References to the region’s objects are boundary-shareable. Their passage transfers no ownership and confers only the access described here. Values completed from construction storage in the region are deeply immutable and leave it (§1.3).

**Management:** The management capability registers subregions and ranges and lends them, or the whole region, through structured borrowing (§4.15). The creating process or actor domain owns it. Its loss does not invalidate the region’s objects. The region and its objects cannot become a transfer unit (§4.17) or owned storage.

**Transactions:** Creating a shared region is forbidden inside a transaction. Allocation into an existing shared region inside a transaction is tentative under §17 and §29. Accesses participate in the transaction like every shared access.

**Lifetime:** The region and its objects remain usable while reachable and are reclaimable when no longer reachable.

---

## 4.15 Borrow establishment

### 4.15.1 Borrow requests

Conceptually:

```smalltalk
BorrowRequest
    exclusive: footprint
    delegation: #none

BorrowRequest
    readOnly: footprint
    delegation: #readOnly
```

Creating a request creates no grant and suspends no existing authority.

A request specifies:

- the footprint;
- exclusive mutable or shared read-only mode;
- the structured receiving child;
- permitted descendant delegation;
- the enclosing structured lifetime.

Requests cannot authorize independent futures, independent tasks, or detached activities.

### 4.15.2 Authority to issue a borrow

The issuer must possess:

- ownership and the relevant delegation authority; or
- a live lease permitting the requested descendant delegation; or
- the management capability for shared storage.

Possession of an ordinary shared read-write reference alone does not authorize globally excluding other holders.

Delegation cannot enlarge a footprint, permission set, or lifetime.

A read-only lease can delegate only read-only access.

An exclusive lease may delegate a disjoint exclusive partition or read-only access, subject to suspension of its own conflicting authority.

### 4.15.3 Structured establishment

A task scope provides an operation equivalent to:

```smalltalk
child := scope
    fork: [ :leases | ... ]
    borrowing: requests.
```

Borrow establishment and child acceptance are one compound operation.

Before acceptance, the runtime:

1. Validates issuer authority and every footprint.
2. Checks compatibility with existing grants.
3. Validates captures and other child inputs.
4. Establishes the child context.
5. Coordinates incompatible in-flight accesses.
6. Reserves mandatory lease-return and settlement resources.

**Acceptance:** The child is accepted and all requested grants take effect atomically.

There is no interval in which an accepted child can run without its accepted grants, or in which grants exist for a child that was not accepted.

**Suspension:** Permitted before acceptance.

**Cancellation or failure before acceptance:** No child and no lease are established; issuer authority is unchanged.

**After acceptance:** Cancellation is handled through child cancellation and structured settlement. The issuer does not regain suspended authority merely because cancellation was requested.

General task-scope borrowing remains forbidden inside transactions because general task scopes are forbidden there.

### 4.15.4 Exclusive mutable borrow

An exclusive lease authorizes reads and writes within its footprint.

While active:

- overlapping issuer authority is suspended;
- overlapping sibling authority is prohibited;
- conflicting shared-reference operations are suspended;
- all accesses continue to require the lease’s authorized logical execution.

Existing references remain physically present but do not bypass these restrictions.

### 4.15.5 Shared read-only borrow

A read-only lease authorizes reads within its footprint.

While any such lease is active:

- mutation of the footprint by every execution is prohibited;
- compatible read-only leases may coexist;
- existing authorized readers may continue;
- writable shared references cannot mutate the footprint.

The implementation must not implement this guarantee merely by checking whether the borrower writes.

### 4.15.6 Conflicting access while borrowed

An ordinary grant suspends conflicting authority under the rules of §§4.15.4–4.15.5.

An attempted ordinary access whose authority is suspended by an ordinary grant fails with `AccessSuspended`, a refinement of `OwnershipError`, before accessing protected contents. An explicitly waiting shared-storage access waits instead (§4.14.2).

Transaction-local grants require a further distinction:

- **Within the granting transaction attempt**, the runtime enforces the accepted authority plan. A parent, child, or descendant attempting an access prohibited by that plan may receive `OwnershipError` in its valid transactional execution.
- **Outside the granting transaction attempt**, an otherwise authorized operation encountering only a transaction-local exclusion uses transparent coordination under §4.16.6. It must not receive an ownership error solely because of that exclusion.

These rules do not suppress genuine authority errors.

An operation lacking the required capability, exceeding its footprint, violating its permitted mode, or using authority revoked by an independently effective operation remains unauthorized.

A transaction or provisional attempt using invalidated authority must recover or fail through its valid execution domain. It must not publish a write using authority that ceased to be valid.

Borrow establishment may stop, validate, or discard speculative work. Such work must not publish conflicting effects after a grant takes effect.


---

## 4.16 Returning borrows, disjoint plans, and sequential lending

### 4.16.1 Explicit lease return

The authorized borrower may execute:

```smalltalk
lease return.
```

The return operation:

1. Prevents new delegation under the lease.
2. Settles authorized descendants still using delegated authority.
3. Settles or discards affected speculative accesses.
4. Ends the borrower’s grant.
5. Restores the issuer’s compatible authority.

**Linearization:** Revocation of the returned grant and restoration of issuer authority occur atomically after quiescence.

**Suspension:** Permitted for mandatory settlement.

**Cancellation:** Once return begins, cancellation cannot abandon it. Requests remain pending until required return and settlement finish.

**Failure and exhaustion:** A valid return cannot fail for lack of bookkeeping resources. Those resources were secured at establishment.

An application failure arising during descendant cleanup is reported only after the required authority return. It does not leave the lease active.

Returning an already returned lease is an idempotent no-op for the same authorized participant. An unrelated process cannot use this rule to operate on another process’s lease.

### 4.16.2 Automatic return

Every accepted lease has mandatory runtime return on termination of its borrowing lifetime.

Normal completion, exception, cancellation, and transaction abort all invoke this obligation.

A callback’s body returning is not sufficient when authorized descendants remain active.

An unused lease granted to a child that is cancelled before application execution is still returned through the same protocol.

### 4.16.3 Disjoint-borrow plans

Parallel collections and task scopes provide an operation accepting a complete partition plan.

The plan identifies each child’s footprint and permissions.

Before any callback begins, the runtime validates:

- every registration;
- issuer authority;
- all pairwise overlap restrictions;
- the complete association between grants and logical children.

For mutable partitions, duplicate or overlapping footprints fail with `InvalidFootprint`.

**Acceptance:** The operation, its logical children, and the initial disjoint grants are established atomically.

**Failure or pre-acceptance cancellation:** No callback executes and no grant takes effect.

**Suspension:** Permitted before acceptance; afterward the operation may suspend for execution and settlement.

**After acceptance:** Child outcomes follow the owning scope or collection contract. Every grant is returned before the operation exits.

An implementation may represent children and leases lazily, but their logical identities and authority assignments are fixed at acceptance.

### 4.16.4 Sequential lending

A sequential-lending plan declares:

- one footprint;
- an ordered list of borrowing invocations;
- the permission and descendant-delegation policy.

At most one exclusive lease for that footprint is active at a time.

For each invocation:

1. Its predecessor’s lease is fully returned.
2. The next invocation is checked for cancellation and eligibility.
3. A fresh lease is granted.
4. The invocation executes and settles.
5. Its lease is returned.

The grant to each invocation has its own acceptance point.

The plan does not establish simultaneous grants merely because physical execution is intended to be serial.

Cancellation or failure prevents further lending according to the owning operation’s cancellation rules. Already active leases still settle and return.

### 4.16.5 Transaction-compatible borrowing

Parallel collections inside a transaction support the preceding borrow kinds through their declared authority plan.

The following additional rules apply:

- registration and plan descriptions must already be available or be transaction-local immutable descriptions of existing registrations;
- the transaction cannot create permanent registrations through this facility;
- grants belong to the current transaction attempt and structured operation;
- grant establishment does not publish tentative application writes;
- child failure or cancellation returns its grants after discarding its contribution;
- sequential lending to a later child occurs only after the predecessor has settled and its accepted outcome is established;
- parent retry first stops affected children and returns their grants;
- rollback restores authority only after discarded executions can no longer use it.

Runtime lease bookkeeping is not restored by copying old application memory.

A candidate failure cannot cause externally effective lease revocation or sibling cancellation before the validation required by §20.5.

### 4.16.6 External conflicts with transaction-local grants

#### Governing distinction

A transaction-local exclusion is a coordination condition, not an externally published revocation of the affected execution’s underlying authority.

For conflict classification, an operation is **otherwise authorized** when its authority requirements would be satisfied with the transaction-local exclusions removed.

This classification does not authorize access through an active exclusion.

An operation can therefore possess sufficient underlying authority while temporarily being unable to exercise it.

#### Required external behavior

When an external operation is otherwise authorized but conflicts with a transaction-local grant, the runtime must coordinate transparently.

It may:

1. Suspend the conflicting operation until the exclusion ends.
2. Internally invalidate and recover the granting transaction attempt, settling its descendants and returning its grants before allowing the operation to proceed.
3. Recover a conflicting transactional attempt through ordinary internal conflict handling.
4. Use another mechanism preserving the same access, settlement, and observability requirements.

The runtime must not, solely because of that transaction-local conflict:

- signal `OwnershipError` or `BorrowConflict` into the external execution;
- return a “busy,” “unavailable,” or equivalent application-visible result;
- publish a failed task, request, or synchronization outcome;
- invoke an application conflict callback;
- convert internal conflict recovery into an application cancellation or exception.

After coordination, the operation is checked against the authority and storage state then applicable. It may succeed, or fail for an independently valid reason.

A delayed write does not become authorized merely because the exclusion ended.

#### Covered operations

This rule applies to external operations whose admission depends on the conflicting footprint, including:

- ordinary managed reads and writes;
- accesses through shared references;
- reflective and managed native accesses;
- establishment of another borrow;
- registration, unregistration, or structural modification;
- transfer, conversion, or other authority operations.

It does not require an operation to wait when an independent reason already requires rejection.

For example:

- a read-only shared reference still cannot write;
- a stale footprint remains invalid;
- an ordinary incompatible lease still causes `BorrowConflict`;
- a transaction-forbidden operation still signals `TransactionEffectError`.

The runtime must not misclassify a temporary transaction-local exclusion as one of these independent reasons.

#### Preservation of the grant

Transparent coordination must not weaken the accepted grant.

While a transaction-local read-only lease remains active, no execution may mutate its footprint.

While a transaction-local exclusive lease remains active, no conflicting external access may proceed.

If the runtime resolves a conflict by abandoning the granting attempt, it must first stop affected execution, settle descendants, and return the relevant authority. Only then may the conflicting operation access the footprint.

Requesting retry, cancellation, or grant return is not sufficient.

#### Waiting and cancellation

Transparent suspension releases the physical worker according to the managed-wait protocol.

For an external ordinary operation:

- suspension is a cancellation point;
- cancellation accepted before the operation’s acceptance or linearization leaves that operation unperformed;
- cancellation does not itself cancel the transaction holding the grant;
- cancellation after the operation has taken effect does not undo it.

An external transactional operation uses its transaction’s recovery and cancellation rules.

A pending operation must not hold runtime resources in a manner that prevents the grant’s mandatory settlement or return.

#### Revalidation after suspension

No operation may use pre-suspension validation as a permanent authorization.

Before proceeding, it must revalidate any condition that may have changed, including:

- authority and capability validity;
- footprint registration and layout;
- outstanding ordinary grants;
- endpoint or lifecycle state;
- admissibility of stored or transferred references.

Its original acceptance and failure-atomicity requirements remain unchanged.

#### Progress

Repeated transaction-local grant establishment must not permanently starve an otherwise continuously eligible external operation.

The runtime must eventually provide service by allowing a conflicting attempt to settle, constraining reacquisition, arranging internal recovery, or using another progress-capable policy.

This requirement does not promise application deadlock freedom or successful transaction commit under indefinite contention.

Internal coordination must not introduce permanent obstruction solely through lock ordering, worker retention, or failure to schedule mandatory settlement.


### 4.16.7 Observation limits

Transaction-local grants do not create ordinary externally inspectable borrow lifecycle events.

An application-facing operation outside the granting attempt must not directly reveal:

- establishment or return of a transaction-local lease;
- whether a conflicting grant belongs to an attempt that later aborts;
- a transient authority-status change caused solely by that grant.

A protected inspection operation must instead coordinate, report the underlying ordinary authority state without claiming immediate access availability, or be classified as implementation diagnostics.

An ordinary inspection protocol must specify which of these treatments it uses.

This restriction does not conceal independently valid ownership changes, ordinary grants, or lifecycle events.

### Scheduling effects are not erased

Transparent coordination does not promise that a discarded attempt is undetectable through timing.

A transaction-local grant may:

- delay another execution;
- affect which permitted concurrent operation proceeds first;
- change when an already pending cancellation is delivered.

The baseline promises neither schedule equivalence nor timing equivalence between executions with different transaction attempts.

These scheduling consequences do not authorize new application error categories, bypass atomic publication, or expose tentative contents.

Implementation diagnostics may report transaction-local grants under the diagnostic contract.


---

## 4.17 Defining a transfer unit

### 4.17.1 Unit definition

Conceptually:

```smalltalk
unit := TransferUnit define: region.
```

The minimum transfer unit is an entire explicitly created owned region, including its registered subregions.

It is not an arbitrary graph selected by reachability.

The operation requires:

- current ownership and structural authority;
- no incompatible active borrow;
- no overlapping existing transfer unit;
- no inclusion of shared or runtime-protected storage.

**Acceptance:** The unit descriptor is established and its region membership is sealed atomically.

Sealing prevents allocation into the unit and structural changes that would alter its membership. It does not freeze application fields.

**Suspension:** Permitted before acceptance.

**Failure or pre-acceptance cancellation:** The region remains unsealed and ownership is unchanged.

**Transactions:** Forbidden.

### 4.17.2 Contents and aliases

All mutable allocations in the unit move together.

References within the unit remain references to the same objects.

References from the unit to storage outside it must satisfy the eventual recipient’s boundary rules at transfer acceptance.

Unit definition alone does not certify future outgoing references. The owner may mutate fields after definition, so transfer acceptance validates the current outgoing references.

Incoming aliases do not prevent transfer. They lose incompatible authority when transfer takes effect.

### 4.17.3 Unsealing

The current owner may dissolve an untransferred unit descriptor when:

- the unit is not in escrow;
- no transfer acceptance is in progress;
- no incompatible borrow is active.

**Acceptance:** The descriptor becomes invalid and structural allocation authority is restored atomically.

**Suspension:** Permitted before acceptance.

**Transactions:** Forbidden.

After a completed transfer, only the new owner may perform this operation.

---

## 4.18 Transfer-result endpoints and publication

### 4.18.1 Creation mode

An independent future, task, or actor request may be created in transfer-result mode:

```smalltalk
receiver := [
    ...
    TransferResult root: result unit: unit
] futureTransferTo: receivingEndpoint.
```

The operation must select before child or request acceptance:

- one authorized receiving ownership domain;
- one receiving endpoint;
- the baseline unclaimed-result disposition.

The receiver is not an ordinary repeatedly observable future result.

Ordinary `value` or `join` must not implicitly claim the transfer.

The minimum receiving endpoint is bound to one process or actor ownership domain. Transferring the endpoint itself is not required by this minimum protocol.

### 4.18.2 Transfer-result descriptor

A transfer result specifies:

- one sealed unit;
- a root reference or value;
- the intended receiver.

The root must identify storage in the unit or be a value whose embedded references are valid for the recipient after transfer.

The producer must own the entire unit.

Creating this descriptor does not transfer ownership.

### 4.18.3 Escrow publication

After application cleanup and required structured settlement, successful producer completion attempts escrow publication.

The runtime validates:

- complete transfer authority;
- absence of incompatible borrows and accesses;
- current outgoing references;
- root validity;
- receiver state;
- resources needed for escrow and disposition.

**Acceptance:** In one indivisible event:

1. Producer authority over the unit is revoked.
2. The unit enters transfer escrow.
3. The result becomes `Ready`.
4. The receiver’s one-shot claim obligation is established.

No application execution may access escrowed contents through retained producer aliases.

**Suspension:** Permitted before acceptance.

**Cancellation before acceptance:** The producer’s cancellation and outcome rules apply. No transfer occurs.

**Failure before acceptance:** The future or task establishes a safe failure after cleanup. The unit remains in the producer’s ownership domain unless the unclaimed-disposition rule below applies.

**After acceptance:** Producer cancellation does not undo escrow publication.

**Transactions:** Escrow publication is forbidden inside a transaction.

### 4.18.4 Endpoint states

The required endpoint states are:

- `Pending`
- `Ready`
- `Claimed`
- `Abandoned`
- `Failed`
- `Cancelled`

`Claimed`, `Abandoned`, `Failed`, and `Cancelled` are terminal endpoint states.

A producer may continue settling after the receiver has abandoned a pending endpoint. Receiver abandonment and producer termination are distinct events.

Endpoint state inspection is an ordinary logical lifecycle observation and a Level 0 barrier.

---

## 4.19 Claiming a transfer result

Conceptually:

```smalltalk
result := receiver claim.
```

Only the designated receiving domain may claim.

### 4.19.1 Waiting

If the endpoint is `Pending`, `claim` waits.

Waiting suspends the logical continuation and is a cancellation point.

Cancellation of this wait does not by itself:

- cancel the producer;
- abandon the endpoint;
- dispose of a ready result;
- transfer ownership.

A receiving domain that remains alive may claim later.

### 4.19.2 Claim acceptance

For a `Ready` endpoint, the runtime establishes destination authority and any required destination region-control capabilities.

**Acceptance:** In one indivisible event:

1. The unit leaves escrow.
2. Ownership becomes the designated receiving domain’s ownership.
3. The endpoint becomes `Claimed`.
4. The result is installed in the receiving continuation.

**Suspension:** Permitted before acceptance for runtime coordination.

**Cancellation before acceptance:** No ownership change occurs.

**Cancellation after acceptance:** Ownership remains with the recipient. The claim result is established before cancellation delivery; cancellation does not return the unit to escrow.

**Resource failure before acceptance:** The endpoint remains `Ready`, with the unit still in escrow. The claim may be retried.

**Transactions:** Claiming is forbidden, including when the endpoint is already ready.

### 4.19.3 Other states

- `Claimed`: signal `AlreadyClaimed`.
- `Abandoned`: signal the defined abandoned-result condition.
- `Failed`: deliver the safe producer failure.
- `Cancelled`: signal the defined cancelled-producer condition (§9.3).

These observations do not change ownership.

Claimed storage may subsequently be transferred through another valid protocol. This does not make the original endpoint claimable again.

---

## 4.20 Abandonment and unclaimed-result disposition

### 4.20.1 Required baseline disposition

The minimum disposition is **managed discard**.

Managed discard:

- permanently revokes application authority over the unit;
- prevents later claim;
- retains no reference-resolution capability for discarded objects;
- permits physical reclamation after all runtime access has ceased.

It does not:

- transfer ownership back to retained producer aliases;
- invoke arbitrary application disposal callbacks;
- run an application finalizer with authority over the discarded unit;
- promise an immediate reduction in physical memory usage.

Units containing resources that require externally effectful disposal are rejected by this minimum transfer protocol unless a separately declared compatible resource-disposition protocol applies.

### 4.20.2 Explicit abandonment

Conceptually:

```smalltalk
receiver abandon.
```

Only the authorized receiving domain may abandon.

For a `Ready` endpoint:

**Acceptance:** The endpoint becomes `Abandoned` and its escrowed unit becomes inaccessible under managed discard, atomically.

For a `Pending` endpoint:

**Acceptance:** The endpoint becomes `Abandoned`, future claim is prohibited, and cancellation of the producer is requested.

The producer may still require time to settle.

If a valid transfer result subsequently reaches publication, the runtime atomically revokes producer authority and sends the unit directly to managed discard. It never becomes claimable.

If the producer instead fails or is cancelled before offering a transfer result, no unaccepted unit is silently taken from it.

### 4.20.3 Cancellation and failure

Abandonment may suspend before acceptance for runtime coordination.

Before acceptance, cancellation leaves the endpoint unchanged.

After acceptance, mandatory disposition is not interrupted by cancellation.

A valid abandonment requires no new fallible allocation after acceptance.

Abandoning an already abandoned endpoint is idempotent.

Abandoning a claimed endpoint signals `TransferStateError` and does not affect the recipient’s ownership.

Abandoning a failed or cancelled endpoint is a no-op.

Abandonment is forbidden inside a transaction.

### 4.20.4 Recipient termination

Termination of the designated receiving process, or termination of the designated receiving actor, automatically abandons every unclaimed endpoint assigned to that domain.

This abandonment is mandatory lifecycle bookkeeping.

It does not wait for a noncooperating producer to terminate before establishing that the endpoint can never be claimed.

The producer remains subject to its own cleanup, settlement, and service guarantees.

The runtime retains sufficient endpoint bookkeeping to dispose of any subsequently offered transfer result.

### 4.20.5 Claim–abandonment races

Claim and abandonment are ordered against the same endpoint state.

- If claim accepts first, ownership belongs to the recipient and abandonment cannot discard it.
- If abandonment accepts first, claim fails and no recipient authority is established.

No outcome may both deliver the unit and discard it.

## 4.21 Ordinary borrowing

### 4.21.1 Purpose

Ordinary borrowing authorizes access to existing storage. It does not by itself authorize allocating storage owned by the lender.

The baseline additionally supports **structured allocation delegation** for graph growth: every structured child allocates by default under an allocation lease in its invoking execution’s selected allocation domain (§4.3), and an authority plan may request further leases explicitly.

This supports operations such as:

```smalltalk
borrowedNode child: Node new
```

when:

- the child has write authority over the receiving slot;
- `Node new` executes under an accepted allocation lease — by default, the child’s default allocation lease;
- the new node belongs to an ownership domain admissible for that slot;
- the stored reference satisfies all applicable reference and lifetime rules.

Without those conditions — for example, for a child with private allocation — ordinary allocation and boundary rules continue to apply.

### 4.21.2 Allocation requests

Every structured operation carries, for each child it accepts, an implicit **default allocation request**. It identifies:

- the invoking execution’s selected allocation domain at acceptance as its destination;
- the designated structured child;
- the enclosing structured lifetime.

Accepting the child establishes the corresponding default allocation lease. The child holds it as its default allocation domain throughout its execution; no allocation-domain selection is needed.

An authority plan may replace the default by **private allocation**:

```smalltalk
AllocationRequest private
```

Each child accepted under such a plan receives no default allocation lease and allocates in its own process-owned region.

An authority plan may additionally carry **explicit allocation requests**. An explicit allocation request identifies:

- an existing process-owned or actor-owned destination region;
- the designated structured child;
- the enclosing structured lifetime;
- any supported resource limit or restriction;
- its association with the operation’s authority plan.

Conceptually:

```smalltalk
AllocationRequest
    into: region
    named: #growth
```

Creating a request grants no authority and changes no allocation domain.

The destination region must be unsealed. Shared regions, transfer escrow, and runtime-protected regions are not eligible under this protocol.

The issuer must possess allocation and delegation authority for the destination region. A borrow lease or ordinary shared reference does not supply that authority. An execution holds that authority over its selected allocation domain unless that domain is a nondelegable lease (§4.22.2).

An owner-issued allocation request, default or explicit, may designate only a structured child of the issuing process or active actor turn.

When the invoking execution’s selected allocation domain is a nondelegable allocation lease, its children receive private allocation instead of a default allocation lease.

When that selected domain is otherwise not an eligible destination — for example, because a conflicting grant covers it (§4.21.6) — the structured operation fails before acceptance, as it would for the equivalent explicit request.

Further structured delegation follows §4.22.

No form authorizes allocation by an independent future, independent task, detached activity, or later actor turn.

Structured allocation delegation is bounded by authority and structured lifetime. It does not imply a fixed memory quota unless a request explicitly selects a supported quota protocol.

### 4.21.3 Compound acceptance

Task-scope forks and parallel collection authority plans support explicit allocation requests alongside borrow requests. Every such operation also establishes its children’s default allocation leases unless its plan selects private allocation.

Before acceptance, the runtime validates together:

1. Destination-region eligibility and issuer authority.
2. Compatibility with existing grants and structural restrictions.
3. The association between allocation leases and logical children.
4. Captures, arguments, and borrowed footprints.
5. Required cleanup and authority-return resources.

**Acceptance:** Child or operation acceptance, borrow establishment, and allocation-lease establishment are one all-or-none event.

Failure or cancellation before acceptance establishes no child, borrow, or allocation lease.

After acceptance, cancellation follows structured settlement. It does not immediately return delegated authority.

General task-scope use remains forbidden inside transactions. Transaction-compatible collection use follows §4.21.10.

### 4.21.4 Selecting delegated allocation

A structured child’s default allocation lease is selected for the child’s entire execution without an explicit binding.

An explicit allocation lease provides an operation equivalent to:

```smalltalk
allocationLease allocateDuring: [
    ...
]
```

This invokes its body synchronously in the current logical process while selecting the lease’s destination as the default mutable allocation domain.

It does not create another process.

The binding:

- applies to ordinary synchronous calls made during the body;
- does not extend into independently created children;
- does not override an explicitly selected alternative allocation domain;
- does not change value-construction semantics;
- is restored on normal return, exception, cancellation, and valid non-local return.

The lease must remain live and authorize the invoking execution.

A nondelegable allocation lease permits no descendant lease. A delegable lease permits only the creation of distinct descendant leases under §4.22. Retaining or copying the ancestor’s lease never permits a descendant to select it directly.

A child obtains its default allocation lease through its allocation-domain protocol, for example to establish temporary footprints under §4.23. Conceptually:

```smalltalk
AllocationDomain defaultLease
```

### 4.21.5 Ownership and fresh-storage access

Every delegated mutable allocation:

- is fresh;
- belongs to the destination region from allocation onward;
- has ordinary identity-object semantics;
- is initially accessible through the designated child’s fresh-storage grant.

The destination ownership domain owns the allocation throughout. Its ownership does not imply immediate permission to access storage currently excluded by the fresh-storage grant.

The runtime maintains a separate fresh-storage footprint for each allocation lease. Successful allocations extend that lease’s footprint as part of allocation acceptance.

This footprint may grow only by adding fresh allocations. It cannot absorb existing objects or convert a raw reference into authority.

Until the grant returns:

- the designated child may access its fresh storage;
- conflicting access through other aliases is excluded;
- another child does not gain access merely because its allocations have the same destination owner;
- the issuer does not gain access merely because it owns the destination region.

After return, the destination owner may access the surviving allocations under ordinary ownership rules.

Under a default allocation lease, delegated allocation includes the ordinary blocks, exceptions, and other objects the runtime creates for the child’s execution. Activation records, process identities, and other execution state that is not ordinary storage remain runtime-protected.

Such objects stay bound to the child’s execution. An ordinary block grants another process no authority over its environment (§6.8.11). An exception’s handler and resumption state end with the child.

Within the fresh storage of its default allocation lease the child stores references as it does within storage it owns. A reference it stores there keeps its own restrictions: once the child terminates, storage it owned privately — regions it created or claimed — is inaccessible (Companion §1.2), and capabilities bound to it are unusable, through such references as through any other.

### 4.21.6 Compatibility with existing footprints

An allocation lease grants no access to pre-existing region members.

In particular, selecting a parent-owned allocation region does not authorize reading or mutating the parent’s existing graph.

Existing-node access and fresh-node access remain separately justified.

The runtime must validate allocation plans against enclosing footprints:

- a compatible exclusive grant to the same child may cover existing storage while that child separately receives fresh-storage authority;
- a grant to another execution that would conflict with fresh allocation or access must be rejected or coordinated under the applicable grant rules;
- a read-only grant whose protected structural contract prohibits membership growth cannot coexist with that growth.

Default allocation leases are validated in the same way.

For disjoint plans, each child’s fresh allocations are distinct by construction. This does not prove that their borrowed existing footprints are disjoint.

An implementation may maintain fresh allocations in protected subdivisions of the destination region. Such subdivisions do not permit application-visible structural changes beyond those expressly authorized here.

### 4.21.7 Installing references into an existing graph

The baseline admits references from an exclusively owned region to delegated allocations in the same ownership domain, including allocations in another region of that domain, provided that:

- the writer has authority over the receiving location;
- the reference satisfies the destination storage’s restrictions;
- any active fresh-storage exclusion remains enforceable through all aliases;
- no shorter-lived authority is concealed in the stored representation.

Installing the reference does not return the fresh-storage grant.

An execution permitted to read an installed reference may therefore still lack authority to access its referent until settlement.

This rule does not admit:

- references to storage the child owns privately, including every allocation of a child with private allocation;
- borrowed references whose lifetime would escape;
- owner-bound capabilities disguised as ordinary data;
- unrestricted source closures or contexts;
- references into another ownership domain without an applicable protocol.

Constructors executed under an explicit allocation lease remain subject to these rules. Such a constructor cannot silently retain child-private storage in a parent-owned result. Under a default allocation lease, §4.21.5 governs the child’s own stores.

### 4.21.8 Ordinary failure and cancellation

Allocation delegation does not introduce rollback into ordinary execution.

If a child:

1. allocates a node through an allocation lease;
2. installs it into an authorized parent-owned slot;
3. later fails or accepts cancellation;

then the allocation and installed reference remain, unless an explicit transaction governs them.

Required cleanup and settlement still run. Fresh-storage authority returns before the structured operation delivers its outcome.

The resulting graph may reflect the ordinary partial progress of the failed computation. This is the same distinction between ordinary exceptions and transaction rollback required elsewhere in the Foundation.

Unreachable allocations remain subject to ordinary reclamation.

There is no implicit adoption decision, success-only publication rule, or automatic removal of inserted nodes.

### 4.21.9 Return and settlement

An allocation lease follows the mandatory-return principles of §4.16.

Return:

1. Prevents further allocation through the lease.
2. Waits for relevant synchronous execution and mandatory settlement.
3. Stops or discards affected speculative access.
4. Ends the fresh-storage grant.
5. Restores compatible access to the destination owner, or consolidates fresh-storage authority into the live issuing allocation lease under §4.22.

A valid return cannot fail for lack of bookkeeping resources.

Return does not change object identity, region membership, or ownership. It ends temporary access exclusion.

A structured operation cannot become settled while one of its allocation leases remains usable.

References to surviving destination-owned allocations may be delivered to the invoking execution after settlement under the ordinary structured-result rules, when it may then access them: as the destination owner, or as the holder of the live allocation lease into which they consolidate under §4.22. They do not require transfer-result publication merely because a child allocated them.

This is a structured result passage under an accepted authority plan, not independent sharing or ownership transfer.

### 4.21.10 Transactions

Transaction-compatible parallel collections establish their callbacks’ default allocation leases and may establish explicit allocation leases through their declared authority plans.

The destination region must already exist and be eligible. This facility does not permit explicit region creation, permanent application registration, or ownership transfer inside the transaction.

Delegated allocation is tentative:

- successful child acceptance merges its surviving allocations and mutations into the parent transaction;
- child failure or cancellation discards that child’s allocations and mutations;
- parent retry or abort discards the corresponding enclosing tentative state;
- successful outer publication preserves surviving allocations in the selected destination region.

Fresh-storage grants must return before child outcome establishment and before outer transaction publication or abort-boundary delivery.

A failed child cannot export a reference to one of its discarded delegated allocations. Ownership by the destination domain does not make a tentative allocation survive rollback.

Transaction-local allocation exclusions follow §§4.16.6–4.16.7. An otherwise authorized external operation must not receive an authority failure solely because of an allocation exclusion belonging to a discarded transaction attempt.

Runtime allocation-lease bookkeeping is not restored by copying application memory.

### 4.21.11 Illustrative use

The corpus supplies a combined capture, borrowing, and allocation-plan interface. Under the default allocation lease, growing a borrowed graph needs only the borrow:

```smalltalk
TaskScope run: [ :scope |
    scope
        fork: [
            borrowedNode child: Node new
        ]
        snapshotting: #(borrowedNode)
        borrowing: {
            BorrowRequest exclusive: childSlotFootprint
        }.
    scope join
]
```

Here:

- snapshot capture copies the binding’s reference, not ownership;
- the borrow authorizes mutation of the existing receiving slot;
- the default allocation lease makes the new node owned by the scope owner’s selected allocation domain;
- settlement ends temporary exclusions.

When the new node must belong to another region of the owner, or a quota or restriction applies, the plan carries an explicit request, which the child selects:

```smalltalk
TaskScope run: [ :scope |
    scope
        fork: [ :authority |
            (authority allocationNamed: #growth) allocateDuring: [
                borrowedNode child: Node new
            ]
        ]
        snapshotting: #(borrowedNode)
        borrowing: {
            BorrowRequest exclusive: childSlotFootprint
        }
        allocating: {
            AllocationRequest into: ownerRegion named: #growth
        }.
    scope join
]
```

Selecting private allocation instead — `allocating: { AllocationRequest private }` — causes `Node new` to allocate in the child’s own process-owned region. The resulting store is not thereby admissible.


## 4.22 — Allocation redelegation

### 4.22.1 Purpose and default restriction

Allocation redelegation supports recursive structured graph construction:

```text
destination owner
    → child with an allocation lease
        → structured grandchildren with distinct descendant leases
```

Destination ownership is unchanged throughout.

A lease holder redelegates in two ways:

- a structured child it accepts while the lease is selected receives its default allocation lease beneath it (§4.3);
- an explicit descendant request gives a structured child a further named lease beneath it (§4.22.3).

Redelegation is bounded by the enclosing structured lifetimes: every descendant lease returns before its issuing lease (§4.22.6), and no lease outlives its structured operation. It is not bounded by a depth.

An owner may restrict a lease as nondelegable (§4.22.2).

### 4.22.2 Owner authorization

An owner-issued explicit allocation request may restrict its lease as nondelegable.

Conceptually:

```smalltalk
(AllocationRequest
    into: region
    named: #growth) nondelegable
```

A nondelegable lease authorizes no descendant lease. Its holder’s structured children accepted while it is selected receive private allocation (§4.21.2), and an explicit descendant request through it fails before acceptance with `OwnershipError`.

The owner’s authorization fixes:

- the destination region and ownership domain;
- whether the lease is delegable;
- the enclosing structured lifetime;
- applicable resource limits;
- any additional supported restrictions.

Descendants cannot enlarge these permissions.

Resource limits, when selected, apply according to their declared aggregate accounting protocol. Redelegation must not multiply an ancestor’s quota by copying it to each descendant.

### 4.22.3 Descendant requests

An explicit descendant request identifies:

- one live, delegable issuing allocation lease;
- one direct structured child of that lease’s designated execution;
- a name in the receiving authority plan.

Conceptually:

```smalltalk
AllocationRequest
    fromLease: growthLease
    named: #growth
```

A default allocation lease established while the issuing lease is selected is a descendant lease in the same sense; it needs no request.

Only the issuing lease’s designated execution may request redelegation through it.

The destination region is inherited and cannot be replaced by the descendant request.

A descendant request grants no authority until accepted.

The receiving child must remain within both:

- its immediate structured operation;
- the enclosing lifetime of every ancestor allocation lease.

### 4.22.4 Compound acceptance

Descendant leases use the same compound acceptance rules as other collection and task-scope authority plans.

Before acceptance, the runtime validates:

1. The issuing lease is live and authorizes the issuer.
2. It is delegable.
3. The receiving execution is an eligible structured child.
4. The destination remains eligible.
5. The complete plan is compatible with existing grants.
6. Captures and arguments are admissible.
7. Required settlement and consolidation resources are secured.

**Acceptance:** Child or operation acceptance and descendant-lease establishment occur atomically with all other grants in the plan.

Failure or cancellation before acceptance establishes no descendant lease and no child under that acceptance.

Establishing a descendant lease does not publish tentative application writes.

### 4.22.5 Separate fresh-storage grants

Each descendant lease has its own fresh-storage footprint.

Allocations through it:

- belong to the inherited destination region from allocation onward;
- are initially accessible only under the descendant’s fresh-storage grant;
- do not become accessible to siblings merely because they share an owner or ancestor lease.

Redelegation does not grant the descendant access to:

- pre-existing region members;
- the issuing execution’s existing fresh allocations;
- another descendant’s fresh allocations;
- existing borrowed storage.

Such access requires a separate valid borrow or other authority protocol.

The issuing execution may continue using its own permitted fresh storage and may continue allocating through its own lease, subject to the complete authority plan.

### 4.22.6 Return and authority consolidation

A descendant lease cannot return until all leases issued beneath it have returned.

Return:

1. Prevents further allocation and redelegation through that lease.
2. Settles affected execution and descendants.
3. Stops or discards affected speculative access.
4. Revokes the returning execution’s fresh-storage grant.
5. Consolidates authority over surviving fresh allocations into the live issuing lease’s fresh-storage grant.

The final revocation and consolidation are one authority transition after quiescence.

Consolidation does not:

- change ownership;
- change region membership;
- change object identity;
- publish transactional allocations;
- make the storage independently shareable.

The destination owner remains excluded wherever the surviving ancestor grant still excludes it.

Only return of the outermost allocation lease restores the destination owner’s compatible access to the complete surviving footprint.

Return order therefore follows the lease tree from descendants toward the owner.

### 4.22.7 Structured results

After descendant settlement and required outcome establishment, a structured result may contain references to allocations whose authority has consolidated into the receiving execution’s live allocation lease.

This permits a parent builder to receive completed subgraphs, inspect them under its consolidated grant, and connect them to storage it is authorized to mutate.

Result delivery must not precede the required authority transition.

An independently running activity cannot receive such a reference merely because a future ancestor return will make it accessible to the destination owner.

Result handles do not extend the allocation-lease lifetime.

### 4.22.8 Failure and cancellation

Ordinary failure does not roll back descendant allocations or valid mutations.

A failed descendant’s surviving destination-owned allocations still undergo mandatory authority consolidation, whether or not they are returned as a result.

Unreachable allocations remain subject to ordinary reclamation.

Cancellation does not immediately restore ancestor or owner access. Settlement and authority return remain mandatory.

An ancestor cannot finish returning its lease while a descendant remains capable of allocation, redelegation, or protected access.

A valid return or consolidation cannot fail for lack of bookkeeping resources.

### 4.22.9 Transactions

Redelegation is structured transaction-compatible only through transaction-compatible parallel collections.

General task scopes remain forbidden inside transactions.

Each callback still has its own closed child transaction. Allocation-lease ancestry does not replace or reorder transaction ancestry.

For each child:

- successful allocations survive only through validated child acceptance;
- failure or cancellation discards that child’s allocations and mutations;
- descendant successes merged into a subsequently aborted child are also discarded;
- authority return does not make discarded allocations survive;
- parent retry discards the corresponding tentative allocation graph.

Consolidation preserves access restrictions but does not establish an application-visible result from an unvalidated candidate.

Before parent execution consumes a descendant result, both the required authority transition and ordered child-outcome establishment must have completed.

Transaction-local exclusions and external conflicts follow §§4.16.6–4.16.7.

### 4.22.10 Structural restrictions

Redelegation grants no additional structural authority.

In particular, it cannot:

- move existing allocations between regions or subdivisions;
- register permanent application footprints;
- resize existing objects without separate authority;
- define or dissolve transfer units;
- allocate into a sealed region;
- convert owned storage into shared storage;
- evade an incompatible whole-region or ancestor-subregion grant.

Protected fresh-storage bookkeeping remains runtime bookkeeping rather than application registration.

### 4.22.11 Required recursive corpus pattern

The corpus must provide an executable recursive graph-construction example using descendant leases.

Conceptually, a builder performs:

```smalltalk
TreeBuilder class >> build: plan
    | node |

    node := Node new.
    node payload: plan payload.
    node children: (plan children
        parallelCollect: [ :childPlan |
            TreeBuilder build: childPlan
        ]).
    ^ node
```

Invoked by the destination owner, every callback allocates under a default allocation lease in the owner’s selected allocation domain; invoked by a callback, under a default allocation lease beneath that callback’s own. No allocation plan is written.

The example assumes:

- `plan` and its payloads satisfy callback input boundaries;
- result assembly uses the invoking execution’s selected allocation domain;
- descendant grants return before their results become usable by the parent builder.

The parent builder does not pass its own lease as ordinary callback data.

The resulting nodes and result collections belong to the destination region throughout construction.

The corpus must also demonstrate:

- the same construction into another region of the owner, through an explicit root lease and explicit descendant requests;
- ordinary partial progress after failure;
- the corresponding transactional rollback behavior.

## 4.23 — Lease-scoped fresh-storage footprints

### 4.23.1 Purpose and required facility

The baseline supports partitioned initialization of storage allocated through an allocation lease.

It does so through **protected temporary footprints**, not through permanent application registration or unrestricted structural authority.

For example, a builder may:

1. Allocate an indexed object through its allocation lease.
2. Establish temporary disjoint ranges within that object.
3. Lend those ranges to structured descendants.
4. Settle those descendants and regain access.
5. Continue using or return the completed object.

Destination ownership remains unchanged throughout.

### 4.23.2 Authority

A live allocation lease grants its designated execution narrow authority to:

- describe supported locations in its current fresh-storage footprint;
- establish temporary footprints over those locations;
- issue structured borrow requests for those footprints.

This authority is part of the minimum allocation-lease protocol.

It does not authorize:

- describing pre-existing destination-region storage as fresh storage;
- moving allocations between subdivisions;
- creating permanent registrations;
- resizing an object without separate authority;
- defining transfer units;
- granting access outside the lease’s current authority;
- independent borrowing or independent activity creation.

An accepted restriction may further limit temporary borrowing. It cannot enlarge the lease’s footprint, permissions, or lifetime.

A structured child’s default allocation lease provides this authority as an explicit lease does.

### 4.23.3 Eligible storage

A temporary footprint may cover only storage currently within the issuing allocation lease’s fresh-storage grant.

This includes surviving allocations consolidated into that lease by returned descendant allocation leases.

It excludes:

- allocations still exclusively controlled by a live descendant lease;
- sibling fresh storage;
- ordinary child-private allocations;
- destination-region members not covered by the issuing lease;
- discarded transactional allocations.

The minimum facility supports ordinary managed reference slots and indexed reference ranges.

### 4.23.4 Establishment

Conceptually:

```smalltalk
ranges := growthLease
    temporaryDisjointRangesOf: buffer
    specifications: rangeSpecifications.
```

A corresponding operation supports selected ordinary reference slots.

Establishment validates:

- the lease is live and authorizes the caller;
- the object is within its current fresh-storage footprint;
- every location exists and uses supported access units;
- bounds and layout are valid;
- requested ranges are pairwise disjoint;
- no incompatible live grant covers the affected storage;
- mandatory descriptor invalidation and settlement resources are secured.

**Acceptance:** All requested temporary descriptors become established together, or none do.

Creating descriptors does not itself delegate access or suspend the issuer’s access.

The descriptors grant no authority by possession.

### 4.23.5 Borrowing

Temporary footprints may be used by the ordinary structured borrow-plan machinery.

Borrow establishment remains compound with child or collection acceptance.

While an exclusive temporary-footprint borrow is active:

- the issuing builder’s overlapping access is suspended;
- overlapping sibling access is prohibited;
- accesses through retained aliases remain checked;
- the borrower receives only its designated footprint.

A read-only temporary borrow enforces the same all-alias mutation prohibition as other read-only borrows.

Borrowing a temporary range does not grant allocation authority.

Allocation redelegation is not required merely to initialize an ancestor-created range. If a descendant also needs destination-owned allocations, it must separately receive an allocation lease.

### 4.23.6 Lifetime and invalidation

A temporary descriptor is bound to:

- its issuing allocation lease;
- the relevant fresh-storage allocation and layout;
- the accepted structured lifetime.

It becomes invalid no later than return of the issuing allocation lease.

A temporary descriptor does not migrate to an ancestor when fresh-storage authority consolidates. The ancestor may establish new descriptors under its own live grant.

Returning an allocation lease must:

1. Prevent new temporary-footprint establishment and borrowing.
2. Settle all borrowers and authorized descendants using its temporary footprints.
3. Return their grants.
4. Invalidate its temporary descriptors.
5. Complete the allocation lease’s ordinary return or consolidation.

Retaining a descriptor does not extend its lifetime.

An explicit descriptor-release operation may invalidate an unused descriptor. It cannot revoke an active borrow; such an attempt fails with `BorrowConflict`.

### 4.23.7 Structural stability

Temporary footprints record the layout information needed to identify their locations.

While borrowed, relevant layout and membership remain stable.

An unborrowed structural change must either preserve a temporary descriptor or invalidate it atomically. Later use of an invalid descriptor fails with `InvalidFootprint`.

Physical relocation preserving logical storage locations remains permitted.

### 4.23.8 Transactions

Temporary-footprint establishment inside a transaction is available only as part of transaction-compatible collection authority setup.

It creates attempt-local runtime bookkeeping, not permanent application registration.

The following rules apply:

- the described allocation must be valid in the current tentative domain;
- grants use transaction-local exclusion semantics;
- external conflicts follow §§4.16.6–4.16.7;
- child or parent rollback invalidates affected temporary descriptors;
- rollback restores authority only after borrowers have settled;
- authority return does not preserve discarded allocations.

A temporary descriptor referring to a discarded allocation cannot survive through failure export.

General task scopes remain forbidden inside transactions.

### 4.23.9 Required partitioned-initialization example

The corpus must provide an executable example equivalent to:

```smalltalk
growth allocateDuring: [
    | buffer ranges |

    buffer := Array new: input size.

    ranges := growth
        temporaryDisjointRangesOf: buffer
        specifications: partitionSpecifications.

    partitionSpecifications
        parallelDo: [ :partition :authority |
            partition first to: partition last do: [ :index |
                buffer at: index put: (input at: index)
            ]
        ]
        snapshotting: #(buffer input)
        borrowingDisjoint: ranges.

    buffer
]
```

For this convenience protocol:

- each input partition corresponds to one supplied range;
- every callback receives its own logical process;
- the complete plan is validated before callbacks begin;
- snapshotting `buffer` copies only its reference;
- the accepted borrow authorizes the callback’s range accesses;
- `input` must independently satisfy its boundary and access rules;
- all range borrows return before the builder resumes access to the complete buffer.

The corpus must also demonstrate rejection of an out-of-range access by one callback.


---

# Part II — Logical Execution

## 5. Sequential execution and logical processes

### 5.1 Sequential reference semantics

Within a logical process:

- message sends are synchronous;
- expressions follow the specified evaluation order;
- assignments occur in that order;
- signals occur at their logical signal points;
- handlers, resumptions, unwinding, and `ensure:` follow ordinary control-flow rules.

A language exception does not undo preceding ordinary mutations.

Explicit transaction rollback is a separate, requested behavior.

### 5.2 Logical process

A logical process has:

- stable process identity;
- a logical stack;
- lexical execution state;
- dynamic bindings;
- handler state;
- process-local storage;
- cancellation state;
- pool association and priority;
- tracing context;
- access authority.

Each process has a stable application-visible `Process`, an identity object.

```smalltalk
Processor activeProcess
```

returns the process owning the current logical execution.

A `Process` is a managed schedulable continuation, not an operating-system thread.

### 5.3 Physical workers

Workers execute logical work.

Processes may migrate. Workers may help suspended operations or execute batched callbacks.

Such changes do not change:

- process identity;
- dynamic context;
- handlers;
- authority;
- transaction ownership;
- cancellation relationships.

### 5.4 Non-local returns

A block non-local return is legal only when its home activation belongs to the executing logical process and satisfies ordinary return rules.

An attempted cross-process return signals `CannotReturn` in the executing process.

It does not:

- return from another process;
- cancel a scope implicitly;
- choose a collection result;
- implement structured early exit.

Physical inlining does not change this rule.

---

## 6. Child creation and context inheritance

### 6.1 Creation is a semantic boundary

Creating a child establishes a new execution context.

Lexical capture does not copy the parent’s dynamic execution context or delegate its authority.

Independent creation has one acceptance point after:

1. Preceding execution is settled.
2. Captures, arguments, options, and dispatch dependencies are resolved.
3. Boundary checks succeed.
4. Context and cancellation relationships are established.
5. Required ownership operations are ready.
6. The child is accepted.

No child application code executes before acceptance.

Failure before acceptance creates no child and grants no authority.

### 6.2 Inheritance policy

| Component | Independent child | Structured child |
|---|---|---|
| Dynamic bindings | Snapshot of inheritable bindings at creation | Snapshot established by the structured scope |
| Handlers | Fresh application handler stack | Fresh application handler stack |
| Cancellation | Independent domain by default | Linked to structured scope |
| Pool | Creator’s association unless authorized override | Scope association unless compatible override |
| Base priority | Creator’s base priority unless authorized override | Scope base priority unless authorized override |
| Tracing | New context with causal creation link | New context with scope and invocation links |
| Exclusive authority | Not inherited | Only explicit scoped delegation |
| Other process-local state | Facility defaults unless specified | Facility defaults unless specified |

Inheritance initializes state. It does not establish a live link.

### 6.3 Dynamic bindings

Inherited associations and their values form an independent child environment.

Rebinding in one process does not rebind another.

Referenced objects are not deep-copied and remain subject to boundary and authority rules.

A child’s association may outlive the parent’s dynamic scope. This does not extend a resource lifetime, borrow, or revoked capability.

### 6.4 Process-local initialization

Each facility declares one initialization rule:

- default state;
- copied creation-time value;
- fresh child-specific value;
- another defined protocol.

Worker-local state and preceding callback state are not valid sources of application-visible initialization.

Initialization inside transactions obeys transaction rollback rules.

Application-defined initialization callbacks require an explicit effect and failure contract. They must not execute against partially established runtime state.

### 6.5 Handler boundaries

Parent handlers are not inherited.

Unhandled child failures become outcomes of the owning facility.

They are not asynchronously signaled into the creator.

Parent-side handler selection occurs only when the facility delivers an outcome in the parent’s valid execution context.

### 6.6 Pool and priority

Pool association constrains eligible physical execution.

Helping or inlining is permitted only on an eligible worker.

Children inherit base priority, not temporary boosts, donation, or worker urgency.

Priority does not override mandatory settlement or progress.

### 6.7 Tracing context

Application-visible tracing follows logical invocation and creation relationships.

Discarded speculative attempts are not additional logical invocations.

Physical attempts, retries, batching, and migration may be reported as diagnostics.

Tracing metadata must obey boundary rules and must not carry unrestricted contexts, continuations, handlers, or ownership authority.

Tracing output inside transactions requires a transaction-compatible interface.

## 6.8 Closures and execution boundaries

### 6.8.1 Ordinary closures

An ordinary block is an identity object representing:

- executable code;
- its lexical capture environment;
- a non-local-return home;
- the metadata needed for logical invocation and reflection.

Within one logical process, ordinary block invocation preserves lexical binding semantics.

In particular, two local closures capturing the same mutable lexical binding refer to the same logical cell. Creating or invoking a block does not implicitly copy that cell.

A closure’s representation does not grant authority over its captured objects, captured cells, or home activation.

### 6.8.2 Boundary invocation

A **boundary invocation** occurs when a facility uses a block as executable input for another logical process, including:

- an independent future or task;
- a structured child;
- a parallel collection callback;
- a reduction callback;
- any actor facility that accepts executable blocks rather than ordinary message data.

The receiving process executes through a **fresh logical closure environment established for that invocation**.

It does not execute through an unrestricted reference to the source closure’s environment.

The runtime may share code, immutable metadata, and other representation components. Such sharing must preserve the semantics of separate logical environments.

Each collection or reduction callback invocation receives its own environment, even when callbacks are physically inlined or executed sequentially.

If an invocation’s closure object becomes application-visible through reflection, it has an identity distinct from the source closure and from the closure objects of other boundary invocations. Physical materialization may be lazy.

### 6.8.3 Capture manifests

Every block used for boundary invocation has a logical **capture manifest** identifying the lexical dependencies required by its code.

The manifest distinguishes:

- immutable lexical bindings;
- mutable lexical cells;
- lexical `self`, when required;
- explicitly imported capabilities or restricted references;
- the non-authorizing home descriptor defined below.

The manifest must include dependencies used by nested code that executes as part of the invocation. An implementation must not omit a dependency merely because its use is indirect.

Global-binding access is not capture of the source process’s local environment. It remains shared managed-memory access under §§3 and 4.9.

An unused source receiver or unrelated local variable is not implicitly captured merely because it existed in the source activation.

Reflective operations must respect this restricted environment. They must not recover omitted source bindings, an omitted source receiver, or unrestricted source-activation state.

A method or block being described as computational, pure, or read-only does not itself make its captures admissible.

### 6.8.4 Immutable bindings and immutable values

An **immutable binding** cannot be rebound after initialization, including through reflection.

An **immutable value** has immutable representation under §1. These properties are different.

For example:

- an immutable binding may refer to a process-owned mutable object;
- a mutable lexical cell may currently contain an immutable integer;
- an immutable value may contain restricted identity references.

An immutable binding is imported by copying its bound reference or immediate value into the receiving environment.

That import does not copy the referent, change its ownership, or grant authority over it.

The imported value must satisfy the receiving invocation’s boundary rules.

Consequently:

- an immutable binding to a deeply shareable value is normally admissible;
- an immutable binding to a shared reference retains that reference’s restrictions;
- an immutable binding to process-owned mutable storage requires an applicable borrow or transfer protocol;
- an immutable binding to an actor reference grants no access to actor-owned storage.

Lexical `self` is treated as an immutable binding to the receiver. It receives no special boundary exemption.

The corpus must provide an enforced immutable-binding form. Ordinary assignable Smalltalk temporaries remain mutable cells unless such a form or an equivalent enforced rule applies.

### 6.8.5 Mutable lexical cells

A mutable lexical binding denotes a logical managed-storage cell.

Its value being immutable does not make the cell immutable or boundary-shareable.

A boundary invocation must not silently choose between:

- retaining the original cell;
- copying its current contents;
- making the cell shared;
- transferring the cell.

The baseline default is:

> A captured mutable lexical cell without an explicit admissible capture policy causes boundary validation to fail before invocation acceptance.

The policies are:

| Policy | Receiving environment | Minimum protocol |
|---|---|---|
| **Snapshot** | A new invocation-private binding initialized from a valid read of the source cell | Required |
| **Live shared binding** | The same logical cell, accessible through an explicit shared-cell protocol | Extension |
| **Borrowed binding** | The same logical cell, accessible only under an accepted scoped lease covering it | Extension |

The minimum protocol requires snapshot capture only. Live shared binding and borrowed binding are extensions. A facility that does not provide one rejects a request for it before acceptance. A facility that provides one need not support every live-cell representation, and rejects an unsupported representation before acceptance.

The minimum model does not implicitly relocate a lexical cell out of a live source activation. Moving mutable data referenced by a cell uses the applicable ownership-transfer protocol; it is not transfer of the lexical binding itself.

#### Snapshot capture

Snapshot capture is explicit.

It:

1. Reads the source binding under the creator’s valid authority.
2. Records the resulting reference or immediate value.
3. Validates that value for the receiving invocation.
4. Initializes a fresh invocation-private binding.

If the source binding is mutable, the receiving binding is mutable unless the capture policy explicitly requests an immutable binding.

Subsequent assignment in the child does not update the source binding. Subsequent source assignment does not update the child binding.

Snapshot capture is shallow. Snapshotting a reference to a process-owned object does not copy or share that object.

For example, snapshotting `self` would not make a process-owned receiver admissible.

#### Live shared binding

A live shared binding requires a protocol authorizing access to the exact logical cell.

Possession of a reference to a source closure does not establish that protocol.

The baseline ergonomic alternative is to capture an admissible `SharedStorage` reference and access its slots explicitly. Such use does not convert an ordinary lexical variable into a shared binding.

#### Borrowed binding

A borrowed binding requires:

- a valid registered footprint covering the cell;
- an accepted lease authorizing the receiving execution;
- the corresponding restrictions on source and sibling access;
- settlement and return before the borrowing lifetime ends.

In the minimum protocol a lexical cell is not registrable storage: registration (§4.13) describes objects and ranges of their slots, not activation state. An extension that provides borrowed bindings must also define:

- the region and subdivision that hold a lendable cell, and when a cell becomes lendable;
- how the source activation’s own accesses to the cell are suspended while the lease is live (§4.15.6);
- how the cell’s lifetime relates to its activation’s, including non-local return and termination;
- how the cell takes part in rollback (§17.2, §6.8.10).

Borrowing an object referenced by a cell does not also borrow the cell. Borrowing the cell does not also borrow the referenced object.

To lend mutable state to a structured child, the minimum protocol holds that state in an object allocated in registrable storage and borrows the object’s footprint; the child reaches the object through an immutable binding or a snapshot of the cell that refers to it:

```smalltalk
region := OwnedRegion create.
tally := region allocateDuring: [ Array with: 0 ].
tallyFootprint := region registerSubregionContaining: { tally }.

TaskScope run: [ :scope |
    scope
        fork: [ tally at: 1 put: (tally at: 1) + 1 ]
        snapshotting: #(tally)
        borrowing: {
            BorrowRequest exclusive: tallyFootprint
        }.
    scope join
]
```

### 6.8.6 Capture plans

The corpus provides a **capture plan** for specifying nondefault capture treatment.

A plan identifies logical bindings, not arbitrary object-field names.

A convenience interface may identify bindings by source names when resolution is unambiguous. Ambiguous or unknown names are rejected rather than guessed.

Conceptually:

```smalltalk
input := self computeInputValue.

future := [ Compute evaluate: input ]
    futureSnapshotting: #(input).

answer := future value.
```

This requests snapshot capture of the lexical binding `input`. It does not request copying of the object referenced by `input`.

The same capture-plan facility must be available to tasks, structured forks, and parallel collection operations.

A capture plan is descriptive. It does not itself:

- read protected contents;
- grant a borrow;
- transfer ownership;
- create a child;
- make a closure repeatedly shareable.

Snapshot reads occur during the owning facility’s boundary setup, after the required preceding execution has settled and before acceptance.

Snapshot reads have ordinary managed-memory semantics. Multiple snapshot reads do not constitute an atomic snapshot unless performed under a protocol that provides one.

For a parallel collection operation, common captured snapshots are established once during operation setup. Each callback receives a distinct private binding initialized from those captured contents.

Callback arguments, such as `item`, are established separately for each invocation.

If multiple manifest entries identify the same source lexical cell, a compatible snapshot policy creates one corresponding private cell per receiving invocation. Conflicting policies for the same cell are rejected.

### 6.8.7 Captured references and authority plans

Capture treatment and referent authority are separate decisions.

The receiving environment may contain a reference to protected storage only when the owning facility’s boundary contract permits it.

| Referent | Required treatment |
|---|---|
| Deeply shareable value | Ordinary validated import |
| Actor reference | Actor-reference protocol |
| Shared reference | Shared-reference capability protocol |
| Object of a shared region | Validated import as data admissible for repeated sharing (§4.14.5) |
| Process-owned or actor-owned storage | Explicit scoped borrowing or an applicable transfer protocol |
| Borrow lease | Designated-execution and lifetime restrictions |
| Owner-bound control capability | No ordinary independent passage |
| Ordinary source closure | No unrestricted import of its environment |
| Safe callable | Validated import under §6.9; no source environment or constructing-process authority is imported |


For structured invocation, an accepted authority plan may authorize captures of storage within its borrowed footprints.

For independent invocation, a planned future `join` does not authorize borrowing. Ownership must instead be shared or transferred through a facility that explicitly supports that input transfer.

Where a facility supports input transfer, capture validation, transfer acceptance, and invocation acceptance must form the facility’s specified all-or-none acceptance operation.

A facility without such a transfer contract rejects the requested crossing. A capture annotation cannot invent one.

### 6.8.8 Home activation and non-local return

A boundary environment contains a **non-authorizing home descriptor**, not an unrestricted reference to the source activation.

The descriptor provides only the information required to:

- identify the lexical non-local-return home;
- determine whether an attempted return is legal;
- represent permitted causal and source information.

It grants no access to:

- the source activation’s receiver or locals;
- its operand stack;
- its handlers or dynamic bindings;
- its continuation;
- its ownership authority.

Retaining the descriptor does not extend the home activation’s lifetime or make an exited activation resumable.

Boundary invocation does not rehome a block’s non-local returns.

An attempted return to a home activation belonging to another logical process signals `CannotReturn`, even if:

- that activation remains active;
- the receiving process is physically executing on the same worker;
- the callback was inlined;
- the source closure’s captures were copied successfully.

Reflection on the receiving invocation exposes its logical frame and imported environment. An attempt to obtain unavailable source-activation contents is rejected before those contents are accessed.

### 6.8.9 Acceptance, failure, and cancellation

Closure-environment establishment is part of the owning facility’s boundary acceptance.

Before application execution begins, the runtime must have:

1. Resolved the capture manifest and applicable code dependencies.
2. Established the requested snapshots.
3. Validated imported values and restricted references.
4. Established required authority and lifetime relationships.
5. Prepared the receiving environment and mandatory cleanup.

Environment construction must not expose a partially initialized closure to application code.

Failure before acceptance establishes no receiving invocation and no grant.

Any associated borrowing or transfer follows the owning facility’s all-or-none acceptance rules.

After acceptance, cancellation follows the receiving facility’s cancellation and settlement contract. It does not restore source bindings, undo accepted transfers, or return borrowed authority before settlement.

### 6.8.10 Transactions

For transaction-compatible structured invocation:

- snapshot reads belong to the parent transaction’s valid setup execution;
- invocation-private mutable cells belong to the child’s transactional execution state;
- child rollback discards their tentative mutations;
- parent retry discards environments and snapshots from the discarded attempt;
- live shared and borrowed cells, where an extension provides them (§6.8.5), remain subject to transaction tracking and authority validation.

Internal retry must not leave an application-visible closure capable of accessing discarded bindings or activations.

Failure export cannot preserve a discarded closure merely because its code or some captures remain valid.

### 6.8.11 — Closures passed as data

Boundary invocation is not a general permission to pass ordinary blocks as data.

An ordinary block contained in an argument, result, collection, or captured variable remains subject to boundary validation.

It is not recursively cloned merely because its representation is closure-like.

An ordinary block remains bound to the logical process that created it. Another process holding a reference to it — for example, an invoking execution that received a structured child’s surviving allocations (§4.21.5) — gains no authority over its environment. Evaluated there, a block whose environment includes a mutable lexical cell signals `OwnershipError` before its body begins; a block whose captures are immutable bindings runs with the evaluating process’s own authority, and a non-local return from it signals `CannotReturn`.

The baseline provides the restricted safe-callable protocol in §6.9. Conversion to a safe callable is explicit and validates a new protected callable representation.

An ordinary block does not acquire that protocol merely because:

- its binding is immutable;
- its current captures appear immutable;
- its code is described as pure;
- it has previously executed without mutation;
- an application wraps it in a value or ordinary handle.

Additional callable-handle protocols may be provided. Each must define:

- environment ownership;
- permitted invokers;
- mutable capture behavior;
- invocation-process identity;
- authority;
- non-local-return behavior;
- reflection;
- transaction compatibility.

Wrapping a block without runtime-enforced restrictions does not establish such a protocol.

## 6.9 — Safe callables

### 6.9.1 Purpose and required facility

A **safe callable** is a runtime-protected, repeatedly shareable handle to executable code and an admissible capture template.

It permits higher-order behavior to cross execution boundaries as data without exporting an ordinary source closure or its environment.

Conceptually:

```smalltalk
transformation := [ :item |
    item scaledBy: factor
] asSafeCallableSnapshotting: #(factor).

answers := items
    parallelCollect: [ :item |
        transformation value: item
    ]
    snapshotting: #(transformation).
```

The first operation constructs a safe callable. The collection operation then imports that handle through ordinary snapshot capture.

These are distinct operations:

- snapshotting `factor` establishes the callable’s capture template;
- snapshotting `transformation` imports the resulting handle;
- neither operation shares an ordinary mutable lexical cell.

A safe callable does not establish purity, deterministic behavior, transaction compatibility of arbitrary effects, or shareability of its eventual results.

### 6.9.2 Protected representation

A safe callable is an identity object with a runtime-enforced boundary protocol.

Its protected representation contains:

- executable code;
- a validated capture manifest;
- an immutable capture template;
- invocation arity;
- permitted source and causal metadata.

It contains no unrestricted source closure, source activation, handler stack, operand stack, or continuation.

The runtime may retain implementation references needed for code management or diagnostics. Those references must not become application-accessible or confer authority through the callable.

A safe callable’s identity remains stable. Construction creates a new handle rather than changing the source block’s identity or ownership.

Ordinary subclassing, method installation, reflection, or wrapper construction cannot manufacture this protocol or alter its protected invocation semantics.

### 6.9.3 Construction and capture treatment

The baseline provides explicit construction from a block whose code and capture environment the constructing execution is authorized to inspect.

Construction uses the capture-manifest rules of §6.8, with the following restricted policies:

| Source dependency | Safe-callable treatment |
|---|---|
| Immutable lexical binding | Copy its bound reference or immediate value after validation |
| Mutable lexical cell | Require explicit snapshot capture |
| Lexical `self` | Treat as an immutable binding; require an admissible referent |
| Shared reference | Retain only its enforced shared-reference protocol |
| Object of a shared region | Retain it; every access to it remains a shared access (§4.14.5) |
| Actor reference | Retain only its actor-reference protocol |
| Another safe callable | Retain its safe-callable handle |
| Ordinary source closure passed as captured data | Reject |
| Borrowed binding or borrow lease | Reject |
| Allocation lease or owner-bound control capability | Reject |
| Unrestricted context or continuation | Reject |

Every imported capture value must be admissible for repeated sharing through the safe callable.

In particular, the baseline rejects captures of raw process-owned or actor-owned mutable storage, even when the constructing execution currently has authority over that storage.

A scoped borrow is insufficient because the safe callable may outlive the borrowing scope.

Snapshot capture is shallow. It does not recursively convert captured blocks, copy mutable graphs, or create shared storage.

A mutable source binding without an explicit snapshot policy causes construction to fail before the handle is established.

The minimum safe-callable protocol does not support live capture of ordinary lexical cells. Programs requiring shared mutable capture state use an explicit shared-storage or other admissible capability protocol.

### 6.9.4 Capture templates and invocation environments

Construction records the validated capture contents in an immutable template.

Each invocation establishes a fresh logical environment from that template.

For a snapshotted mutable binding:

- each invocation receives its own mutable binding;
- its initial contents are those recorded at callable construction;
- assignment does not update the source binding;
- assignment does not update another invocation;
- assignment does not update the template used by later invocations.

An explicitly immutable captured binding remains immutable in each invocation.

If multiple manifest entries identify the same source cell, construction preserves that alias relationship within each invocation’s private environment. Different invocations nevertheless receive different private cells.

The template is not a live connection to the constructing process.

Mutable state intentionally shared across invocations must be reached through an explicit admissible shared capability.

### 6.9.5 Invocation-process identity and authority

Safe-callable invocation is synchronous in the invoking logical process.

It does not create:

- a child process;
- a task scope;
- a transaction;
- an actor turn;
- a new cancellation domain.

During invocation:

```smalltalk
Processor activeProcess
```

returns the invoking process.

Invocation uses the caller’s:

- dynamic bindings;
- application handler stack;
- process-local state;
- cancellation state;
- transaction domain;
- selected allocation domain;
- current access authority.

The callable does not restore the constructing process’s context or authority.

For example, invoking a safe callable under an allocation lease makes ordinary synchronous allocations follow the caller’s selected allocation domain. Capturing the callable does not capture that lease.

Arguments are ordinary synchronous-call arguments. They need not themselves be repeatedly shareable merely because the receiver is a safe callable.

Likewise, the callable’s result need not be repeatedly shareable merely because the callable is shareable. Any later result publication or boundary crossing performs its own validation.

Possession of an argument reference still does not grant access to its protected contents.

### 6.9.6 Non-local returns

The minimum safe-callable construction protocol rejects code containing a lexical non-local return in the supplied block or its lexically nested block bodies.

Rejection occurs during construction, before a safe callable is established.

This restriction applies even when the return appears unreachable.

The callable therefore retains no return authority to the source block’s home activation. Construction does not rehome a source non-local return to the future invoker.

Ordinary completion returns the callable body’s result to its synchronous invoker.

Methods called by the callable retain their ordinary method and local-block return semantics. A separately obtained ordinary block remains subject to its own return rules; invoking it through a safe callable does not make an otherwise illegal return legal.

An extension may support additional return forms, but must specify them separately.

### 6.9.7 Reflection

Reflection on a safe callable may expose:

- its protected callable kind;
- arity;
- permitted code and source information;
- capture names and declared policies;
- capture contents only where their existing protocols permit such inspection.

Reflection must not expose:

- the original source closure;
- source mutable cells;
- omitted source bindings;
- the source receiver unless independently present as an admissible capture;
- a resumable source activation;
- unrestricted backing references from captured handles.

Reflection during invocation observes the current synchronous activation and its invocation-private bindings.

Reflective writes to invocation-private mutable bindings have ordinary execution-state semantics. They do not modify the callable’s template.

The runtime may represent invocation environments lazily, but reflection must preserve their logical separation.

### 6.9.8 Effects and code dependencies

A safe callable is safe to pass, not necessarily safe to execute in every domain.

Its body may perform managed mutation, invoke other behavior, allocate, signal exceptions, or suspend where those operations are otherwise permitted.

Effect classification and runtime guards remain applicable.

In particular:

> Shareability of executable input does not establish purity of execution.

The callable’s protected code and capture manifest remain associated with the established handle. Ordinary method replacement does not silently reinterpret an existing capture template under a different manifest.

Ordinary message sends performed by the callable retain dynamic dispatch semantics and the normal code-dependency validation rules.

Global access remains shared managed-memory access. A callable cannot use global bindings to bypass boundary or authority restrictions.

### 6.9.9 Construction acceptance

Construction performs:

1. Authorized inspection of the source block’s required code and captures.
2. Capture-policy validation.
3. Snapshot reads.
4. Repeated-sharing validation of all template contents.
5. Validation of arity and the restricted return rules.
6. Preparation of the protected representation.

**Acceptance:** The complete safe callable becomes established as one operation.

No partially initialized callable becomes application-visible.

Construction may suspend before acceptance for runtime coordination. Cancellation accepted before acceptance establishes no callable.

Snapshot reads have ordinary managed-memory semantics. Multiple reads do not form an atomic snapshot unless an applicable protocol provides one.

Construction invokes no application serializer or callback to certify capture admissibility.

Invalid capture policy, unsupported code, inadmissible captured data, or a prohibited return form produces a distinguishable construction failure.

### 6.9.10 Transactions

Safe-callable construction is transactional.

Inside a transaction:

- snapshot reads participate in the transaction’s valid view;
- the newly created handle is a tentative identity allocation;
- retry discards the handle and its template;
- successful publication retains surviving handles;
- an aborted handle cannot survive through failure export merely because its template would otherwise be shareable.

Invocation executes within the caller’s existing transaction domain.

It does not create an independent abort boundary.

Invocation-private cells, ordinary allocations, and other covered execution state obey transaction rollback.

An operation forbidden in a transaction remains forbidden when reached through a safe callable.

A safe callable created before transaction entry may be preserved across an abort only when it satisfies the surviving-reference and recipient-boundary rules. Its immutable template does not preserve tentative mutations performed during invocation.

### 6.9.11 Corpus integration

The corpus must provide safe-callable invocation for supported arities through protocols equivalent to:

```smalltalk
callable value
callable value: argument
callable value: first value: second
```

Higher-order corpus operations must document whether executable input is:

- boundary-invoked block input under §6.8;
- safe-callable data under this section;
- ordinary local block input;
- another explicitly specified callable protocol.

A library may use a safe callable inside a boundary-invoked callback without requiring source-level expansion of the callable’s body.

The corpus must not implicitly convert an ordinary block encountered inside an argument or collection into a safe callable.

---

## 7. Boundary validation

### 7.1 Covered data

Boundary rules apply to all crossing data, including:

- captures;
- arguments;
- dynamic bindings;
- tracing metadata;
- results;
- exceptions;
- aggregate failures;
- cancellation capabilities;
- process references.
- closure capture manifests and imported environments;
- snapshot capture contents;
- callable handles and their environments.

Containers and value wrappers do not exempt embedded references.

### 7.2 Validation

Validation follows value representations until reaching a defined boundary protocol, such as:

- actor reference;
- shared reference;
- immutable handle;
- ownership-transfer envelope;
- scoped borrow.

The protocol determines permitted passage and operations. It does not authorize unrestricted traversal.

Validation is recipient-relative.

### 7.3 Failure

Input violations are rejected before child acceptance or message acceptance.

Invalid results and failures are not published. The facility produces a safe ownership-boundary failure.

Preventing a result’s publication does not undo effects already validly published.

### 7.4 Continued enforcement

A successful check is not permanent authority.

Transfer, borrow expiration, and revocation must remain effective for references already held.

Boundary validation and authority changes must be synchronized to prevent races that grant unauthorized access.

## 7.5 Boundary rules for the minimum ownership protocol

The following rules apply to the protocols in §4.11–§4.20:

| Crossing data | Required treatment |
|---|---|
| Region or footprint descriptor | May identify storage but grants no protected access |
| Owner-bound region control capability | Cannot cross as ordinary shared data |
| Shared reference | May cross according to its read-only or read-write capability |
| Object of a shared region | May cross; access remains shared access under §4.14.5 |
| Shared-region allocation capability | May cross; it authorizes allocation into the region only |
| Borrow request | Does not grant authority; passage alone has no access effect |
| Borrow lease | Usable only by its designated execution and authorized descendants |
| Transfer-unit descriptor | Does not itself transfer or share the unit |
| Transfer-result descriptor | Accepted only by the designated transfer publication operation |
| Transfer receiver | Usable only by its designated receiving domain in the minimum protocol |
| Allocation request | Descriptive only; grants no allocation or access authority |
| Allocation lease | Usable only by its designated structured execution and within its accepted lifetime |
| Safe callable | Repeated passage under its protected protocol; invocation uses the caller’s process and authority |
| Delegable allocation lease | No ordinary independent passage; only its designated execution may issue eligible descendant requests |
| Delegated allocation of a structured child | May return to the invoking execution through structured result passage after settlement and required authority consolidation |
| Temporary fresh-storage footprint | Descriptive only; usable solely through its live issuing lease and accepted structured borrow plan |

A safe callable’s admissibility does not make its invocation arguments or results independently shareable.

Allocation redelegation creates distinct execution-bound leases. It does not make the source lease a bearer capability.

Validation of a transfer unit examines all outgoing references from its storage, following embedded value representations as required by §7.2.

An internal reference to another allocation in the same unit is valid because the allocations move together.

A reference outside the unit must be independently admissible for the recipient. In particular:

- a raw reference into producer-owned storage outside the unit is not made valid by the transfer;
- a borrowed reference cannot acquire a longer lifetime through transfer;
- an actor reference does not grant actor-storage access;
- a shared reference retains its restrictions;
- a retained incoming alias does not preserve the sender’s revoked authority.

Validation and transfer acceptance must be synchronized so that intervening mutation cannot invalidate the accepted outgoing-reference check.

A closure capture plan grants no authority by itself. Snapshotting copies a binding’s contents, not ownership of its referent. A boundary invocation imports only the environment established under §6.8.

A reference to delegated fresh storage retains its temporary access restrictions until grant return.

Destination ownership does not make the reference independently shareable.

Allocation delegation does not authorize passage of a lease or fresh-storage reference into an independent activity.


---

## 8. Cancellation and terminal outcomes

### 8.1 Common cancellation model

Cancellation has distinct stages:

1. **Request recorded**
2. **Delivery pending**
3. **Delivery accepted at a cancellation point**
4. **Unwinding and settlement**
5. **Terminal outcome established**

Recording a request does not itself establish cancellation.

Requests are persistent runtime control state. Transaction retry does not erase them.

### 8.2 Cancellation points

Facilities declare cancellation points. The baseline includes:

- defined waits;
- structured joins;
- explicit cancellation checks;
- VM scheduling safe points where delivery is permitted.

Cancellation is cooperative. Native or application code that does not reach a permitted point may delay settlement.

### 8.3 Delivery

Accepted cancellation initiates a non-resumable cancellation control transfer.

Required `ensure:` cleanup executes.

Ordinary exception handlers cannot resume or suppress this transfer. A facility may provide a separate, explicitly defined cancellation-handling protocol.

Cleanup may establish ordinary exception handlers for exceptions raised during cleanup.

### 8.4 Masking

The runtime may defer delivery while:

- establishing an accepted operation’s continuation;
- completing atomic publication;
- returning authority;
- performing mandatory settlement.

Masking defers delivery, not the request.

Repeated requests must not interrupt mandatory settlement indefinitely.

### 8.5 Failure and cancellation precedence

A terminal outcome is established only after required cleanup and settlement.

- A normal computation may complete before cancellation delivery wins.
- Once cancellation delivery is accepted, ordinary successful return does not override it.
- An unhandled exception escaping cancellation cleanup produces failure, not a successful cancellation outcome.
- A cancellation request does not erase an already established failure.
- Exactly one terminal outcome is published.

These rules determine arbitration; request timing alone does not.

### 8.6 Scope propagation

Independent activities have independent cancellation domains unless explicitly attached at creation.

Structured scopes propagate enclosing cancellation to unfinished children.

Membership grants observation of cancellation state, not authority to cancel parents or siblings.

Cancellation capabilities are separately controlled.

### 8.7 Transactions

Cancellation delivery inside a transaction uses a transaction-compatible abort path.

It:

- performs required valid cleanup;
- settles descendants;
- discards tentative contributions;
- restores the receiving domain;
- delivers cancellation there.

An exception escaping cancellation cleanup follows the transaction failure-export protocol.

Invalidation and internal retry are not cancellation and do not run application cancellation cleanup.


### 8.8 Outcome-mediated cancellation

Cancellation may be delivered through either:

1. Acceptance of a cancellation request at a cancellation point; or
2. Observation of a structured facility outcome whose contract delivers cancellation.

The second form is **outcome-mediated cancellation**.

Examples include:

- joining a task scope whose child settlement outcome is cancelled;
- observing cancellation-only settlement of a parallel collection, reduction, or transfer collection.

Outcome-mediated cancellation does not require a previously recorded cancellation request against the observing process. It does not grant the producer authority to cancel that process through any other interface.

The cancellation it delivers belongs to the observing execution’s own cancellation domain. In the baseline, structured cancellation-only settlement arises from cancellation accepted for the enclosing operation or propagated by the owning facility (§8.6, §8.10); observing the cancellation of an independent producer is not among its sources.

Observing the cancellation of an independent producer — a future, an independent task, an actor-request future, or a transfer-result endpoint — is not outcome-mediated cancellation. The observer’s cancellation domain is independent of the producer’s (§8.6), so the observation signals the defined cancelled-producer condition of §9.3, an ordinary failure in the observer.

Once delivered, it initiates the same non-resumable cancellation control transfer specified in §8.3. Required cleanup and structured settlement occur before the receiving activity establishes its terminal outcome.

A cancellation condition is not an ordinary resumable exception.

Outcome-mediated cancellation occurs only through an observation protocol that specifies control delivery.

A terminal-outcome-as-data operation under §9.8 does not deliver producer cancellation. It returns a cancellation description as ordinary data.

Cancellation directed at the observing execution remains a separate control event and is not converted into data by that operation.

### 8.9 Structured outcome arbitration

The structured facilities in §§10–12 use the following common arbitration rule.

Let:

- **F** mean that at least one reportable failure has been established;
- **C** mean that cancellation has been accepted for the enclosing operation, or that a required child has established a cancelled outcome.

A reportable failure includes an established child failure, an applicable body or operation-level failure, or an exception escaping required cleanup. A provisional signal, discarded candidate outcome, or cancellation request alone is not a reportable failure.

| Established conditions after required settlement | Facility outcome |
|---|---|
| F, with or without C | Failure |
| No F, but C | Cancellation |
| Neither F nor C | Success, provided every required result and completion condition is satisfied |

The table is evaluated only after mandatory cleanup, child settlement, and authority return. It does not authorize early delivery while children remain capable of execution or protected access.

#### Failure precedence

An established failure takes precedence over cancellation accepted during the same structured operation.

If cancellation has already initiated unwinding, an established failure discovered during required settlement replaces the outgoing cancellation outcome with the facility’s failure outcome. This is facility-defined outcome arbitration, not suppression of cancellation by an ordinary exception handler.

The failure representation retains applicable cancellation information.

A cancellation delivery incorporated into this arbitration is not delivered a second time merely because the resulting failure is handled. A distinct pending cancellation request remains subject to the ordinary cancellation protocol.

A request that has merely been recorded does not, by itself, defeat an otherwise valid successful completion.

#### Cancellation-only settlement

If cancellation is selected, the facility delivers outcome-mediated cancellation to its invoker.

It must not:

- return a partial result as an ordinary successful result;
- fabricate a result for a cancelled invocation;
- silently omit a required invocation;
- convert cancellation into an ordinary child failure;
- require an additional cancellation request against the invoker.

If an exception escapes cleanup caused by that delivery, the common failure-over-cancellation rule applies.

### 8.10 Established child cancellation

For the structured facilities in §§10–12, an established cancellation of a required child makes successful completion unavailable.

The owning facility requests cancellation of unfinished children and then settles all children.

This propagation is a runtime obligation of the owning facility. It does not give the cancelled child a general capability to cancel its parent or siblings.

Already established successful outcomes are not retroactively converted into cancellation. Their effects and ownership consequences remain governed by the facility’s ordinary or transactional contract.

Candidate cancellation is provisional. In transactional or speculative execution, it cannot trigger externally effective cancellation or authority changes before the validation required for outcome establishment.

8.11 — Observation and lifecycle-control authority

### 8.11.1 Governing distinction

Possession of a lifecycle observation handle does not imply authority to control the observed activity.

The baseline distinguishes:

- observation authority;
- result-observation authority;
- cancellation authority;
- scheduling-control authority;
- ownership-transfer authority;
- identity-only references.

These permissions are enforced by protected handle protocols. Ordinary subclassing, wrapping, method installation, or reflection cannot manufacture them.

Sharing an observation handle must not silently share cancellation or scheduling authority.

### 8.11.2 Minimum handle table

| Handle | Observe lifecycle | Obtain result | Request cancellation or termination | Change scheduling | Passage |
|---|---|---|---|---|---|
| **Future observation handle** | Defined future state | Ordinary `value`, `exception`, and `awaitOutcome` protocols | No | No | Repeatedly shareable under its protected protocol |
| **Task observation handle** | Defined task state | Ordinary task result and outcome protocols | No | No | Repeatedly shareable under its protected protocol |
| **Cancellation capability** | Its target identity and its own declared capability status only | No | Its fixed target or fixed cancellation domain only | No | Explicitly shareable bearer capability |
| **Task control handle** | Defined task state | Defined task result protocols | Its task | Only its accepted scheduling permissions | Owner-bound; not ordinary shared data |
| **Process identity reference** | Identity-only operations by default | No | No | No | May cross as a non-authorizing protected reference |
| **Actor reference** | Only lifecycle information admitted by the actor-reference protocol | Through separately established request handles | No actor termination authority | No | Shareable under the actor-reference protocol |
| **Actor control handle** | Its declared actor lifecycle information | No implicit access to request results | Its actor, under its accepted termination permissions | Only declared permissions | Owner-bound; not ordinary shared data |
| **Scoped result handle** | Its scope-defined outcome information | Under §10.3 | No | No | Scope and result-boundary restrictions |
| **Task scope handle** | Owner-authorized scope inspection | Through scoped result handles | Only scope-owner operations | Only declared owner operations | Owner-bound under §10.9 |
| **Transfer receiver** | Its defined endpoint state | One-shot `claim` only | `abandon` under §4.20, not general producer control | No | Bound to its receiving ownership domain |

“Owner-bound” means that the handle’s protected descriptor identifies the authorized process or actor ownership domain. Possessing an alias does not change that principal.

A handle may provide more than one permission only when its protected descriptor explicitly establishes that combination.

### 8.11.3 Default creation results

The baseline corpus uses the following defaults:

- Ordinary future creation returns a future observation handle.
- Ordinary task creation returns an owner-bound task control handle to the creator.
- A task control handle provides an attenuated task observation handle.
- Actor creation returns an actor reference and an owner-bound actor control handle through a declared creation result.
- An actor request returns an observation handle for its outcome.
- Transfer-result creation returns the designated transfer receiver rather than an ordinary result-observation handle.

A controlled future-creation operation may additionally return a cancellation capability.

A cancellable actor-request operation may likewise return a cancellation capability for that request. That capability does not authorize terminating the actor.

The requested handle set, authorized principal, target, and permissions must be fixed before creation acceptance. Failure to prepare the required handles leaves creation unaccepted.

### 8.11.4 Cancellation capabilities

A cancellation capability is a runtime-protected handle identifying:

- one target activity or cancellation domain;
- permitted cancellation operations;
- any permitted reason-payload protocol.

The minimum cancellation capability is a bearer capability. Explicitly passing it delegates its stated cancellation permission.

It is therefore distinct from a future observation handle.

The minimum protocol provides no discretionary revocation or retargeting. Its authority ends with the target’s lifecycle, although the handle may remain reachable.

An authorized cancellation request against an already terminal target is a no-op under the target’s cancellation protocol. It does not restart the target or replace its outcome.

Capability possession grants no access to:

- target-owned storage;
- a live target context;
- target results;
- scheduling controls;
- cancellation authority over unrelated activities.

Cancellation requests remain forbidden inside transactions, including requests that would be no-ops because the target is already terminal.

### 8.11.5 Attenuation and delegation

Obtaining an observation handle from a control handle is attenuation. It does not delegate control.

Only a protocol already authorizing cancellation delegation may issue a cancellation capability. An observation handle cannot be upgraded into one.

The minimum task control handle may issue a cancellation capability for its task through an explicit operation. The issuance operation:

- requires the handle’s authorized principal;
- is a lifecycle-authority operation;
- is a Level 0 barrier;
- is forbidden inside transactions;
- establishes no partially initialized capability on failure.

Independent passage of owner-bound task or actor control handles is rejected. An extension may support control-handle transfer, but must separately specify principal replacement, retained aliases, revocation, acceptance, and termination races.

### 8.11.6 Scheduling permissions

A task control handle records exactly which scheduling operations it authorizes.

The minimum supported permission may allow changing the task’s base priority within an accepted range. It does not implicitly authorize:

- changing pool eligibility;
- changing worker bounds;
- altering another process’s priority;
- bypassing scheduler service guarantees;
- delaying mandatory settlement indefinitely.

Unsupported scheduling operations are rejected before effect.

Scheduling changes are synchronized runtime-control operations, Level 0 barriers, and forbidden inside transactions.

### 8.11.7 Process references and intrinsic authority

The application-visible `Process` object remains the stable identity object specified in §5.2.

Its ordinary cross-boundary reference is non-authorizing.

Identity-only operations do not grant access to process state, lifecycle inspection, cancellation, suspension, resumption, priority changes, or context inspection.

An executing process may have intrinsic authority to perform defined operations on itself. That authority comes from the current logical execution, not from possession of its `Process` reference.

Additional process-control or inspection facilities require separately declared capabilities.

### 8.11.8 Enforcement

Unauthorized control operations fail with `OwnershipError` before protected target-state inspection or effect.

This includes attempted operations against already completed, cancelled, or terminated targets. A terminal-state no-op is available only to an authorized caller.

Reflection must not recover a stronger handle, a cancellation capability, or an owner-bound control capability from an observation handle.

Cancellation membership under §8.6 permits observation of the applicable cancellation state. It does not grant a cancellation capability.


---

# Part III — Explicit Concurrency

## 9. Futures and independent tasks

### 9.1 Independent activities

A future or independent task creates a new logical process.

Its lifetime is not automatically bounded by its creator.

Creator termination or cancellation does not cancel it unless a declared attachment protocol establishes that relationship.

### 9.2 Future protocol

A future is an identity object representing a one-shot computation.

```smalltalk
future := [ self compute ] future.
answer := future value.
```

Its protocol includes:

```smalltalk
state
isPending
isCompleted
isFailed
isCancelled
value
exception
awaitOutcome
```

Terminal outcomes are:

- completed;
- failed;
- cancelled.

The future retains its identity. It never becomes its result.

Cancellation is requested through a separately granted cancellation capability. A convenience selector exposed on a combined controlled handle is permitted only when that handle explicitly carries cancellation authority under §8.11.

### 9.3 Explicit observation

`value` waits for a terminal outcome and then:

- returns a permitted result;
- signals the defined failure condition;
- or signals the defined cancelled-producer condition.

Failure is delivered at observation, not as though the computation executed synchronously at creation.

The baseline does not automatically forward arbitrary messages to a future’s result.

A forwarding extension must declare implicit waiting, selector collisions, and transaction behavior.

The following table applies to ordinary future `value`, independent-task `join`, and observation of an ordinary actor-request future:

| Established producer outcome | Observation |
|---|---|
| Completed with a boundary-valid result | Return that result |
| Failed | Signal the facility’s defined safe failure |
| Cancelled | Signal the defined cancelled-producer condition |

The **cancelled-producer condition** is an ordinary, non-resumable failure of the observing execution. It carries a safe description of the producer’s cancellation, as `awaitOutcome` would return it (§9.8.2), and grants no cancellation authority. Ordinary exception handlers may handle it. Left unhandled, it ends the observer with a failure, not with cancellation.

An observation that answers the producer’s failure without signaling it answers the cancelled-producer condition for a cancelled producer, likewise without signaling it.

The observation wait is a cancellation point for the observer. If cancellation directed at the observer is pending when it observes a cancelled producer, that cancellation is delivered under §8.3 instead of the condition.

Repeated observations do not restart the producer or change its terminal outcome. Each observation delivers the established outcome again.

Cancellation of a pending observation wait does not by itself cancel the producer unless an explicit attachment or cancellation protocol requires it.

These independent-task joins are distinct from scope joins: they neither close a task scope nor acknowledge its child settlement outcome.

Transfer-result endpoints continue to use the one-shot claim and abandonment rules of §§4.19–4.20.

### 9.4 Repeatedly observable results

Ordinary futures support repeated result observation.

Their result-publication protocol therefore requires data admissible for repeated sharing through the future.

Typical results include:

- deeply shareable values;
- actor references;
- permitted shared references;
- controlled handles.

A newly allocated exclusively owned mutable object is not silently converted into a shared result.

If the body returns an inadmissible result, the future fails with a safe boundary failure.

### 9.5 Exclusive result transfer

Exclusive mutable results use a distinct **transfer-result protocol**.

The baseline protocol has:

- a result mode selected at creation;
- one authorized receiving endpoint;
- an exclusive transfer envelope;
- an atomic claim operation;
- explicit unclaimed-result disposition.

Completion places the result in transfer escrow after revoking the producer’s incompatible authority.

Claiming transfers ownership to the authorized recipient exactly once.

Ordinary `value` cannot claim such a result. Repeated claims fail with a defined already-claimed condition.

The receiving endpoint may itself be transferred only through its capability protocol.

If the recipient disappears or never claims the result, the declared disposition protocol reclaims or disposes of escrowed storage. It does not silently return authority to arbitrary retained aliases.

### 9.6 Tasks

A task emphasizes lifecycle control:

```smalltalk
task := Task
    execute: [ self compute ]
    on: ComputePool.

answer := task join.
```

Its protocol includes:

```smalltalk
taskControl observation
taskControl cancel
taskControl priority
taskControl priority: newPriority
```

And:

```smalltalk
taskObservation state
taskObservation join
taskObservation result
taskObservation exception
taskObservation awaitOutcome
```
The corpus may select equivalent selectors, but must preserve the authority distinction.

Task results use the same sharing or transfer-result rules as futures.

Pausing, if provided, is cooperative and is not a synchronization mechanism.

### 9.7 Failures

Independent failure publication uses safe boundary-admissible failure information.

Causal information may describe the child but must not expose unrestricted live child contexts.

A failure payload that cannot cross is replaced with a safe boundary failure.


### 9.8.1 Required protocol

Ordinary futures, independent tasks, and ordinary actor-request futures provide an operation equivalent to:

```smalltalk
outcome := future awaitOutcome.
```

It waits for a terminal producer outcome and returns a boundary-safe description.

It does not signal the producer’s failure or the cancelled-producer condition.

This operation complements:

- future `value`;
- independent-task `join`;
- other protocols explicitly defined to deliver an outcome as control flow.

Those protocols retain their existing semantics.

### 9.8.2 Outcome variants

The returned outcome has exactly one of these variants:

| Variant | Data |
|---|---|
| **Succeeded** | The boundary-valid producer result |
| **Failed** | A safe failure description |
| **Cancelled** | A safe cancellation description |

Outcome descriptions have immutable representation and a runtime-enforced boundary protocol.

A success description preserves the published result under that result’s sharing protocol. It does not clone mutable contents or weaken a handle.

A failure description does not expose an unrestricted producer exception, live context, continuation, or protected payload graph.

A cancellation description may contain supported reason and causal information, but must not expose cancellation authority merely by describing cancellation.

Ordinary variant tests and payload accessors do not initiate control transfer because of the described outcome.

### 9.8.3 Waiting and observation

If the producer is pending, `awaitOutcome` suspends the observing logical continuation.

The wait is a cancellation point for the observer.

**Observation linearization:** The runtime observes the established terminal record and installs its data result in the observing continuation.

Producer completion and observer cancellation are distinct:

- a cancelled producer supplies a `Cancelled` description;
- cancellation accepted against the observer before observation initiates ordinary cancellation in the observer;
- cancellation of the observer’s wait does not by itself cancel the producer;
- cancellation delivered after observation does not change the producer’s terminal record.

The operation does not promise to return data despite an accepted cancellation of its own execution.

### 9.8.4 Repeated observation

Repeated calls:

- do not restart the producer;
- observe the same established terminal outcome;
- preserve the published result’s identity relationships;
- do not repeat producer cleanup or reconstruct producer execution.

An implementation may lazily materialize safe description wrappers. Wrapper materialization must not change the recorded outcome or invoke producer application code.

Resources and fallback descriptions required for safe terminal reporting follow the facility’s declared reporting protocol.

### 9.8.5 Restricted domains

`awaitOutcome` is:

- a Level 0 observation barrier;
- forbidden inside a transaction, including when the producer is already terminal.

It is not a scoped-result-handle join and does not acknowledge or suppress a task scope’s settlement outcome.

The minimum protocol does not apply it to transfer-result endpoints. It cannot claim storage, expose escrowed contents, or discharge an unclaimed-result obligation.

### 9.8.6 Supervisory use

Conceptually:

```smalltalk
outcome := dependency awaitOutcome.

outcome isCancelled
    ifTrue: [ self recordCancelledDependency. self useFallback ]
    ifFalse: [
        outcome isFailed
            ifTrue: [ self recordFailure: outcome failureDescription ]
            ifFalse: [ self useResult: outcome result ]
    ].
```

The observer may continue after inspecting producer failure or cancellation.

An independent cancellation of the observer still follows §8.

## 10. Structured task scopes

### 10.1 Purpose

A task scope provides bounded-lifetime concurrency for irregular work.

Conceptually:

```smalltalk
TaskScope run: [ :scope |
    first := scope fork: [ self computeFirst ].
    second := scope fork: [ self computeSecond ].
    scope join.
    self combine: first value with: second value
].
```

Each fork creates a distinct logical child process.

### 10.2 Scope ownership and lifecycle

`TaskScope run:` invokes its body locally in the invoking logical process. That process is the **scope owner**.

A scope has the following lifecycle:

- **Open** — may accept children, and its owner may observe the results of children that have settled (§10.3);
- **Settling** — closed to further forks; children are being settled;
- **Settled** — every accepted child has a terminal outcome and all required authority has returned;
- **Exited** — the enclosing scope invocation has completed its exit protocol.

The scope owns its children until settlement.

The scope cannot return, unwind past its lifetime, or release borrowed authority while owned children can still execute or access that authority.

The first explicit `join`, or implicit scope exit, closes the scope to further forks and begins settlement. A fork attempted after closure fails before child acceptance.

### 10.3 Result handles

A scoped result handle is not an independent future.

In the baseline:

- it identifies one child;
- it cannot detach that child;
- a successful result is observed once that child has settled, before or after the scope settles;
- failed and cancelled child outcomes participate in scope arbitration;
- use after scope exit requires a completed, boundary-valid result.

A child has settled when it has a terminal outcome and its required authority has returned (§4.16.2, §4.22.6). A child settles when it ends, whether or not the scope has begun settling.

A result request for a child that has not settled waits for that child’s settlement. The wait is a cancellation point. It neither closes the scope nor begins scope settlement, and the scope remains open to further forks.

The scope owner may also inspect whether a child has settled without waiting.

A result request for a failed or cancelled child signals a defined no-result condition. It does not independently re-deliver the scope aggregate or initiate cancellation.

The no-result condition identifies whether the child failed or was cancelled and may provide safe outcome information. It is an observation error, not a newly established child failure.

A successful child’s result may be observed after a caught scope-join failure, subject to the result’s authority and boundary rules.

Observing a child’s result before the scope has settled does not change scope arbitration. The scope still records one child settlement outcome after all accepted children settle (§10.5), a later failure of another child still fails the scope, and effects performed with an observed result are not undone.

A result observed before the scope has settled may refer to storage still borrowed by another child. The owner reaches that storage once the borrowing child’s authority has returned (§4.15.6).

Borrowed authority must not escape through a result handle.

### 10.4 Context and borrowing

The scope establishes one context snapshot before starting children.

Children receive independent contexts derived from it.

Scoped borrowing and partitioning may delegate authority. A fork does not infer authority from captures.

Every accepted borrow is returned before the scope becomes settled.

### 10.5 Child settlement outcome

The scope records one immutable **child settlement outcome** after all accepted children settle.

| Child outcomes and settlement conditions | Recorded outcome |
|---|---|
| One or more established child failures, or a failure of required settlement | Failed |
| No failure, but at least one cancelled child or cancellation accepted while joining | Cancelled |
| Every child completed successfully, with no accepted cancellation or settlement failure | Successful |
| No children, with no accepted cancellation or settlement failure | Successful |

A failed outcome contains:

- child failures ordered by fork position;
- applicable child and enclosing cancellation information;
- separately identified settlement or reporting failures.

A reporting failure does not become another child failure.

The scope requests cancellation of unfinished children when either a child failure or a child cancellation becomes established.

### 10.6 Transaction restriction

The baseline does not permit general task scopes inside `atomic:`.

Transactional structured parallelism is provided by parallel collections with declared child order.

An extension supporting arbitrary transactional task scopes must define parent-child ordering, joins, dependency cycles, rollback scopes, and result visibility. Ordinary task-scope semantics do not imply that extension.

### 10.7 Explicit join and repeated observation

Only the scope owner may invoke `join`.

The first join closes the scope and settles every accepted child. Waiting during join is a cancellation point.

Cancellation accepted while joining does not abandon the join. The scope first completes mandatory settlement, then applies §8.9.

Once settled, an explicit join observes the recorded child settlement outcome:

| Recorded outcome | Explicit `join` observation |
|---|---|
| Successful | Returns the scope |
| Failed | Signals the recorded non-resumable scope failure |
| Cancelled | Delivers outcome-mediated cancellation |

Repeated explicit joins are permitted while the scope’s dynamic extent remains active.

They:

- do not restart children;
- do not repeat cleanup or authority return;
- do not recompute aggregation;
- observe the same recorded child outcomes and failure ordering.

The recorded failure information is stable. The corpus must specify whether repeated observations use the same exception identity or fresh delivery wrappers; exception identity must not affect the recorded outcome.

A repeated join remains a cancellation point for newly pending enclosing cancellation. Such cancellation does not rewrite an already recorded child settlement outcome. Arbitration for that observation follows §8.9.

An explicit join marks its recorded outcome as **delivered** when it returns, signals failure, or delivers cancellation. Merely beginning a join, waiting, or inspecting scope state does not mark the outcome delivered.

### 10.8 Scope-body exit and implicit join

Normal return, a valid non-local return, body failure, and accepted body cancellation all initiate scope exit.

If the scope has not settled, exit closes it and settles its children.

A body failure or accepted body cancellation requests cancellation of unfinished children.

Implicit scope exit observes the child settlement outcome only if that outcome has not already been delivered by an explicit join.

Consequently, catching a failure from an explicit join does not cause the same child failures to be signaled again automatically at scope exit.

An explicit repeated join may nevertheless re-observe them under §10.7.

For scope exit, let:

- **B** be a new failure escaping the scope body or its cleanup;
- **U** be an undelivered child settlement outcome.

| Body exit | Undelivered child outcome | Scope-exit outcome |
|---|---|---|
| Normal return or valid non-local return | Successful, or none because already delivered | Complete that return |
| Normal return or valid non-local return | Failed | Signal scope failure |
| Normal return or valid non-local return | Cancelled | Deliver cancellation |
| Failure B | Any | Signal scope failure containing B and any undelivered child failures |
| Accepted cancellation | Failed | Signal scope failure, retaining cancellation information |
| Accepted cancellation | Successful, cancelled, or already delivered | Deliver cancellation |

Any additional failure established during required exit cleanup participates in failure arbitration.

If the failure escaping the body is the failure just delivered by that scope’s join, exit must not duplicate it as both a body failure and a second copy of the same child aggregate.

If the body catches a join failure and subsequently raises a different failure, that new failure is reportable. Previously delivered child failures are not automatically added again as new failure entries.

A valid non-local return takes effect only after successful scope-exit settlement. Failure or cancellation selected during settlement replaces the pending return.

### 10.9 Authority to operate on a scope

Only the scope owner may invoke application-facing scope control operations, including:

- fork;
- borrow-plan establishment;
- join;
- scope cancellation, if exposed;
- scope lifecycle and child-outcome inspection.

A descendant does not acquire these permissions by being a scope member or by retaining the scope reference.

An unauthorized operation signals `OwnershipError` before inspecting protected scope state or performing effects.

After scope exit:

- fork, join, and other control operations signal a defined scope-state error;
- owner-authorized inspection may observe the immutable settled record;
- completed result handles remain usable only under §10.3.

Identity-only operations remain subject to the ordinary identity rules.

Runtime cancellation propagation and mandatory settlement do not constitute application calls requiring owner execution.


---

## 11. Parallel collections

### 11.1 Logical invocation structure

Each mapping or iteration input position establishes one logical callback invocation and one distinct logical process.

This remains true when execution is:

- sequential;
- inlined;
- batched;
- stolen;
- migrated.

Two positions containing the same object still create distinct invocations.

A physical chunk is only a scheduling batch. It is not a process, transaction, dynamic-binding domain, or rollback scope.

### 11.2 Enumeration

Before callbacks begin, the operation establishes:

- its input positions;
- captured callback inputs;
- a scope context;
- required structural stability;
- a declared authority plan.

For unordered collections, the chosen enumeration order need not be reproducible.

The baseline collection protocol establishes structural stability for the operation. Structural mutation conflicting with that protection is rejected or delayed according to the collection protocol.

Capturing input values does not imply an atomic snapshot of all mutable referent contents.

Inputs are ordinary references whose later accesses remain governed by the memory model and authority rules.

### 11.3 Callback context

Every callback has:

- stable process identity;
- fresh handler state;
- independent process-local state;
- dynamic bindings derived from the common scope snapshot;
- scope cancellation linkage;
- explicitly delegated authority.

A callback must not inherit state from a preceding callback or physical worker.

### 11.4 Mapping and iteration

For ordered collections:

- `parallelCollect:` places results in input-position order;
- callback execution order is unspecified;
- `parallelDo:` provides no ordinary effect-order guarantee.

Distinct positions do not prove disjoint mutable footprints.

Result assembly uses a declared boundary protocol:

- shareable results may be retained directly;
- references valid for the invoking execution may return after settlement, including references to the callback’s default or descendant-lease allocations;
- mutable results a callback allocated privately require an explicit transfer-result collection protocol.

Ordinary collection completion does not silently share child-owned storage.

The ordinary result collection is allocated in the invoking execution’s authorized selected allocation domain.

If that domain is selected through an allocation lease, result-collection allocation participates in that lease’s fresh-storage grant.

References to a callback’s delegated allocations are admissible only after the required settlement, authority consolidation, and outcome establishment. They are not newly child-owned results requiring transfer, because destination ownership existed from allocation onward.


### 11.5 Non-local returns

A callback attempting to return from the invoking process’s activation signals `CannotReturn`.

If unhandled, this is a child failure.

It is not early success and has no special precedence over other failures.


### 11.6 Completion, failure, cancellation, and settlement

Every accepted mapping or iteration invocation is required for successful completion.

For `parallelCollect:`, success requires one valid result for every established input position.

For `parallelDo:`, success requires successful completion of every established invocation, even though callback result values are discarded.

An established child failure or child cancellation requests cancellation of unfinished siblings.

Before returning, signaling failure, or delivering cancellation, the operation settles every accepted child.

Settlement requires:

- execution ended;
- required cleanup completed;
- relevant authority returned;
- terminal outcome established.

#### Outcome table

| Conditions after settlement | `parallelCollect:` | `parallelDo:` |
|---|---|---|
| One or more child failures | Signal non-resumable collection failure | Signal non-resumable collection failure |
| Operation-level failure, with or without child failures | Signal non-resumable collection failure | Signal non-resumable collection failure |
| No failures; enclosing cancellation accepted | Deliver cancellation | Deliver cancellation |
| No failures or accepted enclosing cancellation; at least one cancelled child | Deliver cancellation | Deliver cancellation |
| Every child successful; required completion succeeds | Return complete result collection | Return the corpus-defined successful completion value |
| Empty input; no failure or accepted cancellation | Return empty result collection | Return the corpus-defined successful completion value |

Failure rows take precedence over cancellation rows.

The collection failure representation distinguishes:

- child failures, ordered by input position where positions exist;
- operation-level failures, including result-assembly failure;
- cleanup or reporting failures;
- cancellation information.

An operation-level failure is not an additional child failure.

Cancellation alone is recorded separately from failure. An exception escaping cancellation cleanup is a failure.

The operation never returns a partial successful collection under this protocol. Partial-result operations require a separately declared contract.

Already published ordinary effects are not undone by failure or cancellation.

Collection invocation is a one-shot operation, not a repeatedly observable join handle. Invoking the collection operation again creates a new operation and new logical callbacks.

### 11.7 Lazy representations

Processes and stacks may be represented lazily.

Materialization must preserve the context established at logical creation, not inherit from the materializing worker.

Observed process identity remains stable and cannot be reused for a later invocation.

Allocation-sensitive reflection must provide the specified logical view even when physical objects have not yet been materialized.

### 11.8 Scheduling hints

Chunk size and granularity hints affect physical scheduling only.

They do not change:

- invocation count;
- process identity;
- context initialization;
- child transaction boundaries;
- failure aggregation;
- authority;
- non-local-return legality.

An API intentionally exposing semantic batches must be a separately specified operation.

## 11.9 Transfer-result collection operations

### 11.9.1 Purpose and required operation

The baseline provides a distinct collection operation for returning newly child-owned mutable results — the allocations of callbacks with private allocation, or results that must become separately owned units:

```smalltalk
widgets := items parallelCollectTransfer: [ :item |
    TransferResult build: [
        Widget new initializeFrom: item
    ]
].
```

This is not an alternative spelling of ordinary `parallelCollect:`.

Each callback produces one transfer-result descriptor under §§4.17–4.20.

The operation selects, before callback acceptance:

- the invoking ownership domain as recipient;
- one private transfer-result endpoint per logical callback;
- managed discard as the unclaimed-result disposition;
- input-position result ordering where positions exist.

When invoked by an actor turn, the receiving ownership domain is the actor domain.

The operation does not grant callbacks authority over the invoking domain. Input captures and callback arguments still require their own boundary and authority plans.

### 11.9.2 Callback publication

Each callback:

1. Computes its result.
2. Completes application cleanup.
3. Settles its structured descendants and returns required leases.
4. Offers its transfer-result descriptor for validated escrow publication.

Successful publication revokes the producer’s incompatible authority and places the unit in escrow.

The callback’s successful outcome records the escrowed result. It does not yet grant the invoking process access to that result.

Different callback results must describe distinct, nonoverlapping transfer units.

Ordinary shareable results are not silently wrapped in transfer units. A callback using this operation must satisfy its declared transfer-result contract.

### 11.9.3 Successful collection handoff

After every callback has settled successfully, the runtime prepares:

- the result collection;
- required destination control capabilities;
- all bookkeeping needed to complete the handoff.

The result collection is allocated in the invoking execution’s authorized allocation domain.

**Acceptance:** In one indivisible handoff:

1. All result units leave escrow.
2. Their ownership becomes the designated receiving domain’s ownership.
3. Their private endpoints become `Claimed`.
4. The ordered result collection is installed in the invoking continuation.

Before this handoff, no result unit is accessible to the invoking application through the operation.

After this handoff, cancellation does not return units to escrow or discard them. The result is established before pending cancellation is delivered, under the common acceptance rules.

An implementation may represent the handoff lazily, but it must preserve this all-or-none ownership result.

### 11.9.4 Failure and cancellation before handoff

If any callback fails or becomes cancelled, an operation-level failure prevents handoff, or enclosing cancellation is accepted before successful handoff, the operation performs the following settlement and disposition protocol.

- unfinished callbacks are cancelled under the collection contract;
- every callback is settled;
- all unclaimed private endpoints are abandoned;
- every escrowed result unit undergoes managed discard;
- any subsequently offered valid transfer result follows the abandoned-endpoint disposition rule.

The operation delivers no partial result collection.

A callback that fails or is cancelled before offering a transfer result does not thereby surrender an arbitrary unaccepted unit from its ownership domain.

Discarding successful transfer results does not undo other ordinary effects already validly published by callbacks.

Child failures retain the aggregation and ordering rules of §11.6. A failure in result assembly or handoff preparation is an operation-level failure, not an additional child failure.

### 11.9.5 Resources and empty input

Resources required to complete an accepted handoff or mandatory disposition must be secured before the relevant acceptance.

A resource failure before collection handoff causes settlement and managed discard of unclaimed results before the operation reports failure.

Empty input invokes no callback and returns an empty result collection.

### 11.9.6 Transactions

`parallelCollectTransfer:` is forbidden inside a transaction in the baseline, including for empty input.

Its region construction, escrow publication, and ownership handoff are not closed-child transaction merges.

A transactional mutable-result facility would require a separately specified allocation, merge, authority, and rollback contract.


### 11.9.7 Transfer-result collection outcome table

`parallelCollectTransfer:` uses §8.9, with successful completion requiring the all-or-none ownership handoff in §11.9.3.

| Conditions | Required disposition before exit | Outcome |
|---|---|---|
| One or more child failures | Settle children; abandon all unclaimed endpoints; discard escrowed units | Signal collection failure |
| Operation-level failure before handoff | Same disposition | Signal collection failure |
| No failure; enclosing cancellation accepted before handoff | Same disposition | Deliver cancellation |
| No failure or accepted enclosing cancellation; at least one cancelled child | Same disposition | Deliver cancellation |
| Every child successful; handoff preparation succeeds | Atomically claim all result units and install the result collection | Return complete result collection |
| Empty input; no failure or accepted cancellation | No transfer units to dispose of | Return empty result collection |
| Cancellation delivered after successful handoff | Do not abandon, discard, or reverse the accepted handoff | Deliver cancellation from the established receiving continuation |

Failure takes precedence over cancellation discovered during settlement or disposition.

The final row concerns cancellation after the collection has established its successful result. It does not retroactively change the ownership handoff into an unsuccessful operation.

A callback cancelled before offering a result does not surrender an arbitrary unaccepted unit from its ownership domain.

---

## 12. Reduction contracts

### 12.1 Common rules

A reduction operation declares:

- input enumeration;
- initial or identity value;
- operand order;
- logical combining structure;
- callback identity;
- intermediate-result boundary rules;
- failure and cancellation behavior.

Each combining node is one callback invocation.

Changing physical chunks does not change the selected logical structure.

The baseline never duplicates or drops an application callback merely because an algebraic identity appears applicable. Such elimination requires observational equivalence.

### 12.2 Sequential folds

The baseline provides no parallel operation for a fold whose every step depends on its predecessor’s result. Such a recurrence has no available parallelism. It is an ordinary sequential fold, such as `inject:into:`, evaluated in the invoking logical process; Level 0 may speculate on it (Part VI).

The reductions of §§12.3–12.4 combine independent operands.

### 12.3 Fixed-tree reduction

For:

```smalltalk
collection parallelReduceFixed: block initial: initial
```

the leaves are:

```text
initial, input₀, input₁, ..., inputₙ₋₁
```

At each level:

- adjacent leaves or intermediate results are paired left-to-right;
- each pair creates one combining invocation;
- an unpaired final element is promoted unchanged.

The process repeats to one result.

The initial value occurs exactly once.

Empty input returns `initial`.

The tree is independent of worker count and chunk size.

### 12.4 Algebraically parallel reduction

An algebraically parallel operation may select a tree permitted by its declared contract.

- Associativity permits regrouping while preserving leaf order.
- Associativity and commutativity permit reordering.

The initial identity occurs once in the baseline logical structure.

The contract covers effects and process-sensitive observations, not merely a mathematical operator name.

The runtime need not prove arbitrary user assertions. Violating an asserted algebraic contract forfeits that operation’s stated result guarantee, but does not suspend memory safety or ownership enforcement.

### 12.5 Transactional order

Inside a transaction:

- a tree reduction uses left-to-right postorder of its selected logical tree;
- an algebraic reduction first selects a permitted logical tree, then uses that tree’s declared order.

This order governs child acceptance, not physical execution.

### 12.6 Intermediate ownership

Intermediate values must satisfy the next invocation’s boundary rules.

Mutable accumulators require an explicit sequential-lending or transfer protocol.

The runtime must not infer shared mutable access merely because the same accumulator participates in several combining steps.

### 12.7 Reduction outcomes and cancellation

Every combining invocation in the operation’s selected logical structure is required for successful completion.

A cancelled combining invocation does not supply:

- the initial value;
- an identity element;
- its left or right operand;
- an omitted-node result.

A dependent node that cannot execute because a required predecessor did not succeed cannot justify successful reduction completion.

An established combining failure or cancellation requests cancellation of unfinished invocations. All accepted invocations settle before the reduction delivers its outcome.

| Conditions after settlement | Fixed-tree contract | Algebraically parallel contract |
|---|---|---|
| One or more combining failures | Signal reduction failure | Signal reduction failure |
| Operation-level failure | Signal reduction failure | Signal reduction failure |
| No failure; enclosing cancellation accepted | Deliver cancellation | Deliver cancellation |
| No failure or accepted enclosing cancellation; required invocation cancelled | Deliver cancellation | Deliver cancellation |
| All required invocations succeed | Return root result | Return selected tree’s root result |
| Empty input; no failure or accepted cancellation | Return `initial` | Return the contract’s empty-input result |

Failure rows take precedence over cancellation rows.

Failure aggregation uses:

- left-to-right postorder for fixed-tree reductions;
- the selected logical tree’s declared order for algebraically parallel reductions.

Operation-level and reporting failures are identified separately from combining failures.

Cancellation and failure do not authorize selection of a different algebraic tree merely to omit an unsuccessful logical invocation.

Intermediate ownership and authority must be settled under §12.6 before any outcome is delivered.


---

# Part IV — Actors

## 13. Actor identity and turns

An actor is an identity-bearing entity with:

- a mailbox;
- actor-owned regions;
- lifecycle state;
- scheduling policy;
- a sequence of turns.

An asynchronous send accepts a message for later execution. A request additionally establishes a future for the turn outcome.

### 13.1 Non-reentrant isolation

An actor has at most one active turn.

The turn remains active while:

- waiting;
- running cleanup;
- settling structured descendants;
- returning borrowed authority;
- establishing its outcome.

Waiting releases the worker, not actor exclusion.

Logical deadlock remains possible.

Waiting within a turn and ending a turn are different operations.

Waiting retains turn exclusion. No scheduler optimization, helping policy, future observation, or physical worker release may start a later turn on that actor while the current turn remains active.

A continuation represented by a later message starts a new turn. It does not resume the earlier turn’s stack or retain its authority.

### 13.2 Turn process

Each started turn has a fresh logical process.

Successive turns do not reuse observed process identity or process-local state.

Actor identity and turn-process identity are distinct.

### 13.3 Turn initialization

A turn receives:

- fresh handlers;
- facility-default process-local state;
- dynamic bindings from the actor’s declared initialization environment;
- actor-selected pool and base priority;
- tracing linked to the accepted message;
- cancellation state from the actor protocol;
- turn authority.

It does not inherit the sender’s handlers, bindings, ownership, or cancellation domain implicitly.

---

## 14. Actor authority and structured work

### 14.1 Turn authority

Starting a turn establishes authority over actor-owned storage.

That authority:

- belongs to the turn scope;
- is not an ordinary transferable object;
- is not granted by possession of an actor reference;
- persists until settlement and authority return;
- is used by the turn’s Level 0 work without creating independent grants.

### 14.2 Structured delegation

Structured children may borrow actor storage through explicit:

- disjoint mutable partitions;
- read-only borrows;
- sequential lending;
- shared-region protocols.

Lexical nesting alone grants nothing.

For a planned disjoint-borrow collection operation, the baseline validates the delegation plan before callbacks start.

Duplicate or overlapping mutable footprints cause rejection before callback execution.

### 14.3 Independent activities

Independent futures and tasks cannot retain actor-exclusive turn authority.

This remains true even when the turn plans to join them.

They may receive:

- deeply shareable values;
- actor references;
- permitted handles;
- shared references;
- transferred storage.

Transfer out of the actor revokes its incompatible authority.

### 14.4 Transactions

Transaction-compatible borrowing must:

- remain inside the structured transaction lifetime;
- stop affected accesses before rollback restores authority;
- leave no discarded application-visible grant;
- preserve parent and child rollback rules.

Transaction ordering does not authorize overlapping mutable borrows.

---

## 15. Mailboxes, requests, and termination

### 15.1 Acceptance

A send succeeds only after acceptance.

Before acceptance, the runtime establishes:

- recipient eligibility;
- valid arguments and captures;
- valid transfer envelopes;
- sender transfer authority;
- quiescence of incompatible accesses;
- mailbox capacity (§15.10);
- mailbox and reply bookkeeping.

Acceptance runs no recipient application code.

### 15.2 Acceptance linearization

At one indivisible point:

1. The message enters the accepted sequence.
2. All associated transfers take effect.
3. The sender loses transferred authority.
4. The actor assumes responsibility.
5. A request is associated with its reply future.

Multiple transfers are all-or-none.

Failure before acceptance leaves the sender’s authority unchanged and creates no accepted request.

An accepted send must not later be reported as an ordinary pre-acceptance failure.

### 15.3 Ordering

The baseline mailbox is FIFO in acceptance order.

Turns start in that order except messages settled without execution by cancellation or termination.

Sends from one process to one actor therefore preserve program order.

Concurrent senders have no additional ordering guarantee.

### 15.4 Turn failure

Unhandled turn failure ends the turn after cleanup and structured settlement.

Ordinary published effects survive.

The actor remains available after ordinary turn failure unless an explicitly configured supervision policy closes it.

One-way failures go to the declared reporting facility, not the sender’s handler stack.

Failure payloads must not export actor-owned mutable graphs or live turn contexts.

### 15.5 Request outcomes

A request future settles after turn cleanup and structured settlement.

Its outcome is:

- a boundary-valid reply;
- a safe failure;
- cancellation;
- an actor-termination failure if execution was prevented by termination.

Ordinary replies use the repeated-observation future protocol.

Ownership transfer in a reply requires the distinct transfer-result protocol.

### 15.6 Request cancellation

Request cancellation does not terminate the actor.

Before turn start, cancellation may withdraw the message.

After turn start, delivery is cooperative.

Cancellation does not undo:

- accepted input transfers;
- published turn effects;
- unrelated turns.

Transferred inputs remain actor-owned unless another protocol transfers them.

### 15.7 Lifecycle

Actor lifecycle states are:

- **Accepting**
- **Closing**
- **Terminated**

An authorized termination request linearizes the transition to closing.

Acceptance racing with closing is ordered against that point.

Termination:

1. Rejects new messages.
2. Prevents unstarted queued turns from starting.
3. Requests cancellation of the active turn.
4. Settles queued requests with defined outcomes.
5. Reports discarded one-way messages through the disposition protocol.
6. Settles the active turn, descendants, and borrows.
7. Establishes termination.

A noncooperating turn may delay completion.

### 15.8 Ownership after termination

Termination does not return accepted transfers.

Regions remain in the actor’s ownership domain until reclaimed or handled by a declared recovery, disposal, or transfer protocol.

A supervisor does not acquire protected access merely because the actor terminated.

Actor identity remains stable. Later sends fail before acceptance.

## 15.9 — Request composition and turn boundaries

### 15.9.1 Dependency hazards

Actor request waiting may create application dependency cycles.

For example:

```text
A's active turn waits for a request to B.
B's active turn waits for a later request to A.
A cannot start that later request until its active turn ends.
```

The runtime is not required to resolve this cycle.

In particular, it must not resolve it by silently:

- permitting a reentrant turn;
- releasing actor authority while preserving an apparently active turn;
- executing the queued request under the waiting turn’s process identity;
- exposing partially completed turn invariants.

A timeout or cancellation may affect the cycle only through its declared protocol.

### 15.9.2 Safe asynchronous composition

The corpus documentation must provide examples of composition that do not retain an actor turn across a dependency requiring that actor.

One supported pattern is:

```text
A handles Start:
    record a correlation identifier and required actor-local state
    send B a work message containing shareable data and A's actor reference
    return

B handles the work:
    if necessary, request information from A
    obtain that information
    send A a completion message carrying the correlation identifier
    return

A handles the completion:
    validate the correlation identifier and current actor-local state
    apply the result
    return
```

This pattern is safe with respect to the illustrated cycle only when the information-serving turn on A does not itself wait for the unfinished work on B.

The completion turn may observe actor state changed by intervening turns. It must not assume that actor-local invariants or versions remain as they were when the work began.

### 15.9.3 Independent coordination

Another supported pattern uses an independent coordinator:

1. A turn supplies boundary-admissible inputs and actor references.
2. The coordinator performs requests and observes their outcomes.
3. The originating turn ends without waiting for work that requires a later turn on that actor.
4. The coordinator sends a result or failure description back as a later message.

The coordinator receives no actor-exclusive authority.

It must not capture an unrestricted turn receiver, actor-owned graph, live turn context, or borrowed reference merely because it was created by the turn.

`awaitOutcome` permits the coordinator to treat dependency failure and cancellation as data. Cancellation of the coordinator itself remains governed by its own cancellation domain.

Independent coordinators are not automatically cancelled by the originating turn’s completion.

### 15.9.4 Later-message continuations

A later-message continuation consists of message data and ordinary actor protocol state.

It is not a suspended activation.

The receiving turn has:

- a fresh logical process;
- fresh handler state;
- ordinary actor initialization and cancellation state;
- newly established turn authority.

The earlier turn’s `ensure:` blocks and structured descendants must already have settled before that turn ends.

A continuation message does not inherit the earlier turn’s handlers, dynamic extent, borrows, or allocation leases.

### 15.9.5 Request completion remains explicit

Ending a request turn establishes that request’s outcome under the ordinary request protocol.

Sending later work does not silently defer the original request’s reply.

An API offering “reply when the later computation completes” requires a separately declared completion-endpoint or deferred-reply protocol. It must define authority, lifetime, cancellation, failure, and termination behavior.

The baseline examples must distinguish:

- acknowledgment that work was started;
- the result of the initiating turn;
- a later computation’s completion notification.

## 15.10 — Mailbox capacity and admission outcomes

Every mailbox has a finite admission capacity: its declared capacity (Companion §3.1), or, for a mailbox declared unbounded, the runtime’s admission resources for accepted messages (§27.6.2).

A mailbox created without a capacity declaration is bounded by a default capacity that the implementation publishes, and admits by rejecting. Unbounded capacity and waiting admission must be declared.

A send ends before acceptance, in the sending execution, in exactly one of these outcomes:

| Outcome | Condition |
|---|---|
| Accepted | Every admission condition holds at the acceptance point (§§15.1–15.2) |
| Mailbox full | The mailbox is bounded, admits by rejecting, and has no available capacity (Companion §3.2) |
| Waiting | The mailbox is bounded, admits by waiting, and has no available capacity; the send ends later in another outcome (Companion §§3.3–3.7) |
| Actor unavailable | The actor is closing or terminated (§15.7, Companion §3.7) |
| Resource failure | The runtime cannot secure the admission resources the message requires (§27.6.2) |
| Validation failure | Recipient, argument, transfer, or authority validation fails (§15.1) |

Runtime admission resources are never waited for. Their exhaustion is a resource failure under both admission behaviors, never a mailbox-full condition, and a waiting send that meets it releases its admission reservations.

After acceptance, nothing about the message is reported to the sender of a one-way send as a send failure: its turn’s failure goes to the declared reporting facility (§15.4), and a request’s outcome to its reply future (§15.5).

A default bound keeps one flooded mailbox from consuming the admission capacity that other work needs. Rejecting admission adds no wait to a sending turn. Waiting admission inside a turn is a wait dependency subject to §15.9.1.

---

# Part V — Transactions

## 16. Transaction semantics and tentative consistency

### 16.1 Explicit transactions

```smalltalk
atomic: [
    sharedCounter increment.
    sharedCollection add: item
].
```

A successful outer transaction:

- publishes shared managed-memory changes atomically;
- retains its valid execution-state changes;
- returns its result or completes its valid control transfer.

A discarded attempt contributes no application-state changes except the explicitly specified reporting and irreversible identity-reservation effects of this document.

Runtime coordination performed for an attempt may affect scheduling and delay external operations. In particular, transaction-local borrowing follows §§4.16.6–4.16.7.

Such coordination must not publish tentative contents or turn a transaction-local exclusion into an external application-visible authority failure. It is not commitment of the attempt’s application state.


### 16.2 Covered state

Transaction rollback covers:

- object fields;
- indexed storage;
- globals;
- lexical variables;
- captured mutable cells;
- dynamic bindings;
- process-local storage;
- supported reflective execution state;
- allocations;
- accepted closed-child contributions.

Coverage is independent of physical representation.

### 16.3 Transactional consistency

Accepted transactional execution must have a consistent serialization placement among other transactions and ordinary managed-memory operations.

For each live or aborted transaction attempt, the runtime must maintain a coherent tentative view:

- external reads must be explainable by one consistent serialization view for the observed prefix;
- reads observe the attempt’s logically preceding tentative writes;
- a new read must not create a contradictory view of earlier reads;
- atomic publications must not be observed partially;
- ordinary nontransactional writes remain individually ordered operations.

An implementation may advance its read view only if the accumulated observations remain jointly valid.

An attempt that can no longer maintain this condition must stop using that invalid execution as application execution and recover.

Memory safety alone is insufficient.

“One consistent serialization view” means a jointly valid external base view and ordered tentative overlays under §16.7. It does not permit independently selected per-read versions. Changes of view must preserve or revalidate accumulated execution and retained outcome evidence.

### 16.4 Provisional internal candidates

Level 0 segments and out-of-order closed-child attempts may execute as internal candidates under unresolved predecessor assumptions.

Such candidates are not yet accepted transactional execution.

They obey the conditional-view rules in §24. Their failures, cancellations, traces, and control outcomes remain provisional.

Before a candidate contributes to a transaction’s valid execution, its assumptions must be discharged and its accepted prefix must satisfy §16.3.

This distinction permits provisional execution without treating an inconsistent candidate as an established transaction outcome.

### 16.5 Retry

Internal conflict recovery:

1. Stops affected descendants.
2. Discards the attempt’s contributions.
3. Restores the appropriate entry continuation.
4. Begins a new attempt against a valid view.

It is not an application exception and does not itself run application `ensure:` blocks.

Ordinary cleanup executed during an attempt remains tentative and is discarded if the attempt is discarded.

### 16.6 Transaction effects

Ordinary operations without transaction semantics are rejected before effect.

These include:

- external I/O;
- independent spawning;
- actor publication;
- ownership transfer through ordinary mailboxes;
- waits on independent futures or tasks;
- cancellation of external activities;
- reflective code modification;
- unmanaged native effects;
- unsupported process-control operations.

External waits remain forbidden even when the target has already completed.

Transactional variants require separately defined protocols.

The minimum ownership protocol’s transaction classifications are normative. Allocation into an existing authorized unsealed region and access through shared storage are transactional. Borrow establishment and return are permitted through the structured transaction-compatible collection protocol. Explicit region creation, permanent registration changes, transfer-unit definition or dissolution, shared-storage creation, transfer publication, claiming, and abandonment are forbidden inside a transaction.

A transaction-compatible borrow is not an external ownership transfer. Its runtime bookkeeping must nevertheless be settled before rollback restores authority.

Structured allocation delegation, default or explicit, is structured transaction-compatible only through the collection machinery of §4.21.10.

It does not permit region creation, ownership adoption, transfer publication, or descriptor-changing code modification inside a transaction.

## 16.7 Transaction and speculation witness model

### 16.7.1 Purpose and scope

This section defines the minimum semantic evidence required for:

- tentative transactional reads;
- execution under hypothetical predecessor summaries;
- acceptance of closed-child outcomes;
- preservation of failure dependencies after child rollback;
- recovery when an accepted dependency ceases to be justified.

The model is abstract. An implementation need not store histories, replay traces, or materialize the maps described here. It must nevertheless preserve behavior for which the required witnesses exist.

A version check, dependency graph, verified analysis, or another mechanism may establish a witness. An implementation may conservatively invalidate execution when a witness might still exist.

The governing distinction is:

> A prediction permits a candidate attempt. Only actual history, actual predecessor contributions, and validated execution can justify acceptance.

### 16.7.2 Committed history and base views

Let \(H\) be a permitted committed managed-memory history under §§3 and 21.

Its state-changing events include:

- individual ordinary managed writes;
- indivisible outer-transaction publications;
- other managed state transitions under their declared protocols.

Reads and synchronization events retain their ordering constraints even when they do not change stored contents.

A **cut** \(k\) identifies a prefix of \(H\). Let:

\[
S_k
\]

denote the committed managed state after that prefix.

A transaction’s **external base view** is a state \(S_k\) at a serialization position permitted for that transaction by the reference history. It is not an independently selected version for each location.

Consequently, an external base view cannot combine:

- one field from before an atomic publication;
- another field from after that publication;
- unless the resulting observations also have a permitted explanation in one base view.

A transaction may replace its selected base view with another permitted view only after validating all accumulated observations and retained outcome evidence against the replacement.

Previously observed data must not be silently rewritten to fit a new view.

Runtime authority, cancellation requests, and lifecycle bookkeeping are not ordinary snapshot data. Their protocols remain effective independently of the selected memory view. A historical view cannot restore revoked authority or erase a cancellation request.

### 16.7.3 Actual transactional entry state

For a closed child \(C_i\), define its **actual logical entry state** as:

\[
E_i =
S_k
\oplus P
\oplus A_0
\oplus A_1
\oplus \cdots
\oplus A_{i-1}
\]

where:

- \(S_k\) is the parent transaction’s selected external base view;
- \(P\) is the parent’s tentative state preceding the structured operation;
- \(A_j\) is the accepted application-state contribution of earlier child \(C_j\);
- \(\oplus\) applies later tentative state over earlier state.

For an earlier child:

- success contributes its accepted tentative changes;
- failure contributes no application-state changes;
- cancellation contributes no application-state changes.

Failure and cancellation may nevertheless contribute outcome evidence and control consequences, as specified below.

The state includes transactional execution state as well as object storage. The notation does not imply that all state is implemented as a flat write map.

Within \(C_i\), a read observes its actual entry state overlaid with that child’s own logically preceding tentative writes.

A child cannot justify a read using:

- a later child’s contribution;
- an aborted earlier child’s writes;
- a hypothetical predecessor contribution that has not been discharged;
- an independently selected external version inconsistent with the selected base view.

### 16.7.4 Candidate configurations

A candidate is represented abstractly by:

\[
Q = (K,\ k,\ P,\ \Sigma,\ L,\ \tau,\ D)
\]

where:

| Component | Meaning |
|---|---|
| \(K\) | Logical entry continuation and execution context |
| \(k\) | Selected external base-view cut |
| \(P\) | Known actual preceding tentative state |
| \(\Sigma\) | Recorded assumptions about unresolved predecessors |
| \(L\) | Candidate-local tentative storage and execution state |
| \(\tau\) | Candidate execution evidence |
| \(D\) | Dependencies required to justify that evidence |

The candidate’s readable state is derived from:

1. One external base view.
2. Known actual predecessor contributions.
3. Recorded hypothetical contributions in logical predecessor order.
4. Its own preceding tentative writes.

It is not assembled retrospectively from whichever versions make individual reads convenient.

A read records enough evidence to establish:

- the logical location or protected operation observed;
- the returned datum;
- the relevant point in the candidate’s execution;
- the base-view, predecessor, or local-write dependencies supporting it.

Implementations may compress or derive this information.

Candidate reads and writes remain subject to bounds, representation, authority, and memory-safety checks. A prediction does not grant access authority.

### 16.7.5 Hypothetical predecessor summaries

A **hypothetical predecessor summary** predicts a predecessor’s relevant contribution. It is not a statement that the predecessor has actually executed.

For the minimum model, a summary contains:

- the predecessor it describes;
- a predicted terminal-outcome category where relevant;
- a finite predicted state delta;
- an explicit frame rule that locations outside that delta are unchanged;
- predicted result or control facts actually consumed by the candidate.

A summary predicting failure or cancellation predicts no surviving application-state contribution from that predecessor.

A more expressive summary representation is permitted only if it defines an equally precise conditional state and an equally strong discharge obligation.

#### Prior recording

A summary, or an extension to a partial summary, must be fixed before an observation that depends on it is performed.

An implementation must not:

1. Perform an unexplained read.
2. Observe its result.
3. Invent a predecessor summary whose only purpose is to justify that result.

An implementation may select predictions dynamically. Once a prediction has supported an observation, changing it requires dependent validation or invalidation.

#### Stable interpretation

A recorded summary has a stable interpretation for the candidate execution that consumes it.

Two reads cannot use incompatible interpretations of the same summary unless an intervening represented operation explains the difference.

A summary must not supply a separate hypothetical predecessor history for each read.

#### Reference safety

Predictions must not fabricate usable references from arbitrary bits or confer authority over a predicted referent.

An unresolved reference may remain an internal deferred reference. It cannot be dereferenced as an application object until the runtime has a memory-safe representation and the required authority.

#### No self-justification

A summary is not discharged because:

- it is internally consistent;
- its prediction was plausible;
- the candidate completed successfully;
- the candidate’s final result happens to match an expected result;
- another candidate made the same prediction.

Discharge requires actual predecessor evidence.

### 16.7.6 Execution witnesses

A candidate’s execution evidence must support a **reference-execution witness**.

A witness establishes that, from the claimed entry state and logical context, the recorded execution is a permitted execution of the relevant code.

It covers at least:

- reads and their returned data;
- tentative writes and allocations;
- branch and control decisions;
- dispatch and relevant metadata;
- identity-sensitive observations;
- exception signaling and in-domain handling;
- cleanup that affects the outcome;
- result or failure-description construction;
- authority and boundary checks.

The required agreement is observational agreement, not merely application-defined `=`.

For example, equal values with different observable classes or non-key fields cannot be exchanged in a witness when those distinctions affect execution.

A witness must account for reads satisfied by the candidate’s own preceding writes. Validation must not incorrectly compare every read directly with the entry state.

An implementation need not retain irrelevant computation. It must not omit evidence whose absence would permit an unjustified control path, result, failure, or cancellation decision.

### 16.7.7 Discharging predecessor assumptions

Before a candidate outcome is accepted, every predecessor assumption relevant to that outcome must be discharged.

For child \(C_i\), discharge proceeds against the actual logical entry state \(E_i\), constructed from the accepted outcomes of earlier children.

There are two permitted proof styles.

#### Full-summary agreement

The runtime establishes that the actual predecessor contribution agrees with the recorded summary, including its relevant outcome and frame assertions.

#### Relevant-execution validation

The runtime substitutes actual predecessor contributions for hypothetical contributions and establishes that the candidate’s recorded execution remains a permitted execution from the resulting actual entry state.

Under this second style, an incorrect prediction about an unobserved location need not invalidate the candidate.

However, the runtime must validate the complete relevant execution—not merely the returned result or the predicate immediately preceding a signal.

In either style:

- a read returning the wrong datum invalidates dependent execution;
- an invalid dispatch assumption invalidates dependent execution;
- a missing required result or authority invalidates dependent execution;
- an impossible control path invalidates its outcome.

A changed assumption may be repaired only through a verified equivalence transformation or re-execution from a valid checkpoint. The runtime must not edit the explanation while retaining unjustified downstream behavior.

### 16.7.8 Candidate, established, and published outcomes

The model distinguishes three states.

| State | Meaning |
|---|---|
| **Candidate outcome** | An internal proposed result, failure, or cancellation under unresolved assumptions |
| **Established child outcome** | An outcome accepted at its logical position in the current parent attempt |
| **Published outcome** | An outcome made visible outside the enclosing tentative domain through a permitted boundary |

A candidate outcome is not an application-visible child outcome.

A child outcome becomes established only after:

1. Earlier required child outcomes have been established in logical order.
2. Relevant predecessor assumptions have been discharged.
3. The child’s execution witness is valid against its actual entry state.
4. Required cleanup and descendant settlement have completed.
5. Required authority return has completed.
6. Result validation or failure reconstruction has completed in the correct domain.
7. The parent has retained the evidence needed to justify the outcome and its consequences.

Establishment is one parent-local semantic event.

It does not commit the parent transaction.

An established outcome may cease to be usable if the enclosing attempt is invalidated. In that case, it and its dependent parent execution are discarded or revalidated under the rules below.

### 16.7.9 Failure evidence survives child rollback

A failed child contributes no application-state changes to its parent.

It does contribute a **failure witness** sufficient to justify:

- occurrence of the failure;
- its position in the ordered child execution;
- exported descriptive values;
- any cleanup-dependent change to the failure;
- the resulting aggregation, cancellation, or parent recovery decisions.

The failure witness retains dependencies on:

- external reads used by the failed execution;
- accepted predecessor contributions used by that execution;
- relevant dispatch and metadata;
- relevant authority and lifetime conditions;
- any other observation needed to establish the reported outcome.

The failed child’s tentative writes may appear in the witness as explanatory steps. They are not merged into parent storage.

For example:

```text
read limit -> 7
write local transactional scratch := 8
read scratch -> 8
signal Failure(payload: 8)
```

The failure witness must justify the read of `limit` and the derivation of the payload.

It must also explain the read of `scratch` through the child’s own preceding write. It must not require the parent’s restored `scratch` to contain `8`.

After child rollback:

- the write to `scratch` is absent;
- the descriptive payload may survive through trusted failure export;
- the dependencies justifying that payload remain.

A witness is protected runtime evidence. It is not an application capability to access discarded storage, resolve discarded identities, or resume discarded execution.

Its physical representation remains subject to GC and rollback safety. Retaining evidence does not publish discarded allocations.

### 16.7.10 Dependency closure in the parent

Let:

\[
X \leadsto Y
\]

mean that execution or evidence \(Y\) depends on \(X\).

Dependencies include more than ordinary read-from edges. They include:

- state dependencies;
- control dependencies;
- dispatch dependencies;
- outcome-observation dependencies;
- failure-description dependencies;
- decisions to cancel, omit execution, aggregate, or recover.

If a failure witness supports a parent handler decision, then the handler and its dependent effects depend on that witness.

If an established child failure causes sibling cancellation, then the cancellation decision and its attempt-local consequences depend on that failure witness.

If a successful earlier child supplies state read by a later failure witness, the later failure depends on the earlier contribution.

The parent must retain the transitive dependency closure needed to justify its surviving execution.

Discarding a failed child’s writes must not discard this closure.

### 16.7.11 Invalidation after outcome establishment

A retained dependency fails when the runtime can no longer justify it at the serialization placement or logical predecessor state required for continued acceptance or publication.

A change in current storage does not necessarily invalidate an observation supported by a still-permitted historical view. An implementation may nevertheless use conservative conflict detection.

When a dependency fails, the runtime must stop using its dependent execution as valid application execution.

Recovery must invalidate or revalidate:

1. The affected child outcome.
2. Later child outcomes depending on it or on its predecessor assumptions.
3. Aggregation and cancellation decisions depending on it.
4. Parent handlers and recovery code depending on it.
5. Tentative writes, allocations, execution-state changes, and results produced by those dependents.
6. Any descendants whose continued execution relies on invalidated state or authority.

It is insufficient to delete a failure entry while retaining the parent recovery effects that the failure caused.

It is insufficient to rerun the failed child while retaining later child outcomes justified by the old outcome.

The runtime restores a valid checkpoint and re-executes the affected dependency closure. Retaining an unaffected portion requires evidence that it remains valid.

Retrying the entire parent transaction is always a permitted conservative recovery strategy.

Internal invalidation is not a new application exception and does not itself execute application `ensure:` blocks. Required runtime settlement and authority restoration still occur.

### 16.7.12 Cancellation derived from tentative outcomes

Cancellation originating outside a transaction attempt remains persistent under §8.

Cancellation generated because of an established child outcome is distinct: it is an **attempt-local derived control decision** until its enclosing domain permits publication.

Such a decision:

- may cancel unfinished children of the current structured operation after outcome establishment;
- must retain its causal dependency on that outcome;
- must not become an independent persistent cancellation request against a later retry;
- must not cancel unrelated external activities.

If its supporting outcome is invalidated, recovery discards the derived decision and its dependent tentative consequences.

Children stopped under that decision may need to be recreated or re-executed when the operation is retried.

An independently recorded external cancellation request remains effective regardless of whether a derived decision is discarded.

A candidate failure or candidate cancellation cannot initiate outcome-derived sibling cancellation before establishment.

### 16.7.13 Parent publication and outer failure export

Before an outer transaction publishes successfully, its surviving execution must have one joint witness consistent with its indivisible publication event.

The witness includes:

- successful child contributions;
- retained failed-child and cancelled-child evidence;
- parent recovery decisions;
- subsequent parent execution.

Separate witnesses that require incompatible serialization placements are insufficient.

In particular, the runtime must not justify:

- a retained child failure using one external view;
- the parent’s recovery writes using an incompatible view;
- and the final commit using a third view without validating the accumulated execution jointly.

Validation against the committed state immediately preceding publication is one sufficient conservative strategy. Other strategies must establish the same legal-history obligation.

If failure escapes the outer transaction, the exported description must likewise be justified by a valid execution and a permitted serialization placement before crossing the abort boundary.

Once an outer failure has validly crossed that boundary, later ordinary memory changes do not retroactively invalidate the delivered failure. It is then an established reference-language observation, not a retained tentative child outcome.

### 16.7.14 Application to Level 0

The same distinction applies to Level 0:

- assumptions authorize attempts;
- actual predecessor execution discharges assumptions;
- validated witnesses authorize acceptance;
- only permitted publication makes effects externally visible.

Inside a transaction, accepted Level 0 work advances only the transaction-local frontier.

Outside a transaction, validation of a segment does not make the segment an atomic publication unit. Ordinary accesses retain their individual reference-language events and ordering under §§3 and 21.

A “legal reference prefix” therefore means a prefix for which a reference-execution witness exists against actual accepted predecessors—not a prefix explainable only by undisclosed or retrospectively invented hypothetical state.


---

## 17. Transactional execution state

### 17.1 Entry checkpoint

Each independently retryable or abortable transaction scope has a logical entry checkpoint sufficient to restore its execution and preserve its owner’s state.

A checkpoint need not physically copy a stack.

### 17.2 Lexical state

Assignments inside a transaction are transactional even when the variable was declared outside:

```smalltalk
attempts := 0.

atomic: [
    attempts := attempts + 1.
    sharedCounter increment
].
```

Assuming no other writer:

- each internal retry starts from `0`;
- success leaves `1`;
- final abort leaves `0`.

A captured cell shared across processes — possible only where an extension provides live shared bindings (§6.8.5) — remains shared managed storage. Rollback discards tentative writes; it must not overwrite another process’s valid changes by restoring an old physical snapshot.

### 17.3 Dynamic and process-local state

Binding changes and process-local mutations are tentative.

Successful commit preserves them only to the extent permitted by their ordinary lifetime protocols.

Retry does not erase independently delivered cancellation or other external control events.

Worker-local state is not process-local application state.

### 17.4 Reflection

Reflective reads and writes obey equivalent transaction semantics.

Reified contexts must not:

- expose partial transactional state;
- preserve access to discarded activations;
- resume an aborted continuation;
- bypass rollback through materialized locals.

Unsupported reflective operations are rejected. Disabling Level 0 alone is not sufficient.

### 17.5 Final abort

Final abort establishes the receiving continuation, not the retry continuation.

Ordinary in-scope unwinding occurs first. Rollback then removes the scope’s contributions.

Outside handlers and `ensure:` blocks execute only after the receiving domain’s valid state has been established.

The runtime must not resurrect activations already exited by ordinary unwinding.

---

## 18. Exceptions and abort boundaries

### 18.1 In-scope handling

A handler within a transaction may handle or resume an exception according to ordinary semantics.

Handling does not automatically abort the transaction.

A `Warning` or `Notification` that no handler within the transaction accepts does not cross the abort boundary: its handler search ends there and its default action runs at the signal point within the transaction (§16.6).

A handler within the transaction may forward the exception it handles with `pass`, `outer`, or `signal`. A forwarded exception that no further handler within the transaction accepts crosses under §18.2.

Every other exception that no handler within the transaction accepts crosses under §18.2.

Synchronous nested `atomic:` blocks are flattened and do not create separate abort boundaries. A handler inside the outer transaction that handles an exception escaping a flattened inner block therefore keeps that block’s preceding writes, which the outer transaction commits.

A synchronous `atomicNested:` block creates a separate abort boundary: a synchronous closed child transaction (§20.14).

### 18.2 Crossing a boundary

When propagation would cross an abort boundary, the runtime must intercept it before invoking receiving-domain application code.

This includes handler-selection predicates and filters.

The transition is:

1. Intercept propagation.
2. Complete valid in-scope unwinding.
3. Settle children and stop speculative descendants.
4. Extract restricted failure information.
5. Discard tentative storage, allocations, and execution-state changes.
6. Establish the receiving continuation.
7. Reconstruct an external failure.
8. Perform receiving-domain handler selection.

An outside handler must never execute against the aborting scope’s tentative state.

### 18.3 Non-resumability

A reconstructed transaction outcome cannot resume the aborted signal point.

Attempted resumption signals `TransactionBoundaryError`.

Causal snapshots are descriptions, not executable contexts.

### 18.4 Normal exit and returns

Normal exit, including a valid non-local return, commits before the transfer becomes visible.

Retry may occur before commit.

An invalid cross-process return instead signals `CannotReturn`; it does not force commit or select a structured result.

---

## 19. Failure export

### 19.1 Governing rule

> Rollback may export a defined description of failure, but not the aborted scope’s arbitrary object graph or execution authority.

The baseline does not promote discarded identity objects.

### 19.2 Failure descriptions

A trusted internal description may contain:

- a supported exception-type tag;
- immutable descriptive data;
- registered payload fields;
- permitted surviving references;
- bounded causal descriptions;
- non-resumable stack snapshots.

Descriptive values may report valid tentative computations. This is an explicit reporting channel, not commitment of the storage from which they came.

Invalid speculative attempts and internal conflict retries do not export application failure descriptions.

### 19.3 Value encoding

Values are reconstructed by a trusted encoding preserving their declared representation and behavior, unless a schema explicitly declares a descriptive conversion.

Encoding must not invoke arbitrary application:

- equality;
- hashing;
- printing;
- serialization.

Embedded references require independent validation.

For an ordinary declarative value, the runtime derives a protected failure-export encoding from its value descriptor.

This encoding describes the **complete representation**, not merely the equality key. Non-key fields remain relevant to class, reflection, and protocol behavior.

Encoding and reconstruction:

- use the exact established class and descriptor;
- access representation fields through trusted runtime operations;
- recursively encode value fields;
- independently validate every identity reference under §§19.4–19.5;
- invoke no application constructor, accessor, equality, hash, printer, or serializer;
- apply protected completion validation before exposing the reconstructed value.

The derived encoding does not authorize export of otherwise forbidden references. In particular, an identity reference to a discarded allocation remains forbidden even when embedded in an immutable value or used only as an equality-key component.

If faithful reconstruction is unavailable, the enclosing failure export follows §19.8. It must not silently omit representation fields and present the result as the original value.

A schema may instead request an explicitly identified descriptive conversion. Such a conversion is not faithful reconstruction of the original value.

Exceptional equality domains provide their encodings through their protected domain descriptors. Registration of an arbitrary application serializer does not establish a trusted failure-export encoding.

### 19.4 Surviving references

A preserved reference must:

1. Exist outside the scope being aborted.
2. Remain valid in the receiving domain.
3. Satisfy ownership and lifetime rules.
4. Grant no access to discarded execution state.

A parent allocation may survive a child abort but not a later parent abort.

Tentative modifications by the aborted scope are discarded.

The preserved reference is not a snapshot of prior contents.

### 19.5 Discarded allocations

Identity objects allocated in the aborted scope cannot be preserved.

This includes:

- original exceptions;
- mutable payload records;
- collections;
- immutable-content identity objects;
- identity references embedded in values.

A schema may extract approved descriptions but cannot preserve arbitrary identity or aliasing relationships.

No application-visible reference may forward from a discarded object to its reconstructed description.

### 19.6 Definitive hashes

A schema may export a definitive hash or a scalar derived from it.

That scalar does not:

- preserve the discarded object;
- provide a reference-resolution capability;
- authorize access;
- make the allocation survive.

Reference-bearing values still require valid embedded references.

### 19.7 Schemas

Each supported exception type has a protected escape schema defining:

- a stable type tag;
- its reconstruction or descriptive-delivery mode;
- admissible payload fields;
- representation constraints;
- explicit omissions and supported descriptive conversions;
- bounded causal information.

The baseline supports ordinary application declarations under §19.11.

A declaration is descriptive, not executable extraction or reconstruction code.

Ordinary method replacement cannot install or replace arbitrary schema callbacks.

A schema does not authorize export of otherwise forbidden references, preserve a discarded exception’s identity, or make a reconstructed failure resumable.


### 19.8 Unsupported data and resource limits

If required information is unsupported, reconstruction produces a standardized non-resumable `TransactionFailure`.

It may contain a safe type name, text, reason, and admissible causal snapshot.

It must not retain hidden references to rejected payloads.

Reporting has declared resource limits.

Resource exhaustion still causes rollback and uses the receiving domain’s minimal safe resource-failure protocol.


### 19.9 Reconstruction domain

Reconstruction occurs after rollback.

- After an outer abort, reconstructed identity objects are fresh allocations outside the aborted transaction.
- After a child abort, they belong to the parent transaction.

The reconstructed exception is fresh even if the original exception predated transaction entry.

Only explicitly preserved payload references retain identity.

### 19.10 Causal snapshots

Snapshots may describe selectors, methods, source positions, and logical causal relationships.

They must not contain unrestricted receivers, locals, operand stacks, live continuations, or resumable contexts.

Selected variable descriptions use the same export rules as other payloads.

## 19.11 — Declarative exception escape schemas

### 19.11.1 Purpose and required mechanism

The baseline provides a declarative escape-schema mechanism for application-defined exception classes.

It permits domain-specific failure distinctions and supported payloads to survive restricted boundaries without exporting the original exception graph.

Conceptually:

```smalltalk
ExceptionEscapeSchema
    for: ValidationFailure
    tag: #ValidationFailure
    fields: {
        #code       -> #completedValue.
        #fieldName  -> #immutableText.
        #details    -> #completedValue
    }
    omitting: {
        #workingObject -> #nil
    }
    causalLimit: 16.
```

This is illustrative declaration syntax. It is not an ordinary message protocol capable of replacing the trusted encoder.

A declaration must account for the concrete exception’s application-visible stored fields through either:

- declared payload encoding; or
- explicit omission with a supported reconstruction default.

Runtime exception-control fields are handled only by the runtime.

### 19.11.2 Protected descriptor

A validated declaration establishes an immutable schema descriptor containing:

- the exact supported concrete exception class;
- a fresh nominal type-tag identity;
- an optional human-readable tag name;
- a schema version;
- supported source representation information;
- payload fields and their representation constraints;
- explicit omission defaults;
- supported descriptive conversions;
- delivery mode;
- causal-data limits;
- protected reconstruction rules.

The tag is not identified solely by a mutable class name or application-defined equality.

Two independently established schemas do not acquire the same tag merely because their declared names match.

The runtime preserves established tag identity and schema interpretation across supported image save and restore.

Subclassing an exception class does not implicitly make instances of the subclass encodable through the superclass’s schema. A concrete subclass requires its own complete schema.

### 19.11.3 Declaration validation

The runtime accepts a declaration only after validating the complete descriptor.

Validation includes:

- the concrete class is an eligible exception representation;
- field names resolve unambiguously;
- fields are not duplicated;
- required fields are accounted for;
- representation kinds and defaults are supported;
- conversions belong to the fixed trusted vocabulary;
- resource bounds are valid;
- reconstruction can establish a valid non-resumable exception or description without application callbacks.

Rejection establishes no partially usable schema.

Application classes may declare supported schemas without supplying privileged executable code.

The runtime’s declarative validator and encoder remain part of the protected semantic core.

### 19.11.4 Minimum representation vocabulary

The minimum vocabulary supports:

| Representation kind | Treatment |
|---|---|
| Supported scalar | Encode and reconstruct through protected scalar rules |
| Immutable text or byte value | Encode through its protected value representation |
| Completed value | Use §19.3’s complete protected value encoding |
| Surviving reference | Preserve only after independent lifetime, ownership, and boundary validation |
| Optional supported payload | Encode absence or an instance of its declared supported kind |
| Bounded immutable value sequence | Recursively encode elements under the declared element rule and bound |

A declaration cannot use a broad representation kind to bypass embedded-reference validation.

In particular:

- `completedValue` does not admit embedded discarded identities;
- `survivingReference` does not authorize traversal or copying of a mutable graph;
- immutable-content identity objects are still identity objects;
- an ordinary block or context does not become admissible payload through a schema.

Unsupported representation kinds are rejected at schema establishment.

A runtime payload that violates its declared kind causes safe export failure under §19.8.

### 19.11.5 Trusted extraction and recursive encoding

Extraction reads the declared stored fields directly through trusted runtime operations.

It does not send application getters or invoke:

- constructors;
- equality or hashing methods;
- printers;
- serializers;
- validation blocks;
- conversion callbacks.

Extraction must respect the source execution’s valid access and the applicable boundary protocol. A schema is not authority to inspect arbitrary protected objects.

Recursive encoding follows only:

- supported value representations;
- supported bounded immutable sequences;
- other explicitly declared protected encoding rules.

Identity references terminate recursive value encoding and require independent validation. The encoder does not recursively promote arbitrary identity-object graphs.

In a transaction, extracted payloads and their dependencies remain subject to the execution-witness and failure-validation rules of §§16.7 and 20.

### 19.11.6 Omissions

An omitted field has an explicit supported reconstruction default, such as:

- `nil`;
- a declared scalar;
- a declared completed value satisfying the receiving boundary.

Omission is part of the published schema contract.

The runtime does not inspect or retain an omitted field’s contents merely to preserve them for later diagnostics.

Omission therefore permits an exception to describe a failure without exporting an associated working object, closure, or mutable diagnostic graph.

It does not authorize a hidden reference to the omitted data.

A required payload that fails validation must not be silently treated as omitted. Export follows §19.8 unless the descriptor already specifies a supported alternative.

### 19.11.7 Descriptive conversions

The baseline may provide a small fixed vocabulary of trusted descriptive conversions.

Examples include:

- a protected type tag;
- a bounded prefix of an immutable text value;
- a supported scalar representation;
- a non-resolving definitive identity scalar, where that observation is otherwise permitted.

A conversion cannot invoke application printing or serialization.

Truncation, omission, or conversion must be represented explicitly in the resulting description. The result must not claim faithful preservation of converted data.

The minimum protocol distinguishes:

1. **Typed reconstruction**  
   Reconstruct the declared exception class with its encoded fields and declared omission defaults.

2. **Descriptive delivery**  
   Produce a standard safe failure description retaining the declared type tag and explicitly converted payloads.

Descriptive delivery does not masquerade as an instance of the original application exception class.

An application can distinguish descriptive failures by their protected type tag without receiving the original exception graph.

### 19.11.8 Typed reconstruction

Typed reconstruction allocates a fresh exception in the receiving domain.

The runtime:

1. Allocates the declared concrete exception representation.
2. Installs decoded payloads.
3. Installs declared omission defaults.
4. Initializes runtime exception-control state.
5. Applies protected representation validation.
6. Exposes the completed reconstructed exception.

No application constructor or initialization method runs.

The reconstructed exception:

- has fresh identity;
- carries the established schema tag;
- is non-resumable across the crossed boundary;
- has no continuation back to the original signal;
- does not preserve omitted fields or arbitrary aliasing with the original exception.

Ordinary class-based handler selection may recognize a successfully typed reconstruction.

The schema defines which state is preserved. Typed reconstruction is not a promise to preserve every observation of the original exception object.

Application exception methods remain ordinary behavior. Their replacement does not change stored payload extraction or reconstruction rules.

### 19.11.9 Bounded causal information

A schema may select supported causal information within declared limits.

Permitted information includes:

- selectors and source positions;
- protected exception type tags;
- logical creation and invocation relationships;
- non-resumable stack descriptions;
- recursively supported safe cause descriptions.

Limits must bound supported dimensions such as:

- frame count;
- cause depth;
- aggregate entries;
- text or encoded payload size.

Truncation must be explicitly marked.

Causal descriptions must not contain unrestricted receivers, locals, operand stacks, contexts, or continuations.

Cycles in cause relationships must be represented by a safe bounded notation or rejected under the reporting protocol. They must not cause unbounded traversal.

### 19.11.10 Boundary-relative validity

Schema registration does not establish universal payload admissibility.

The same payload reference may be:

- valid after a child abort because it survives in the parent;
- invalid after an outer abort because it was allocated in that transaction;
- invalid in an independent future’s repeatedly observable failure because it is exclusively owned;
- valid through an applicable shared or controlled-handle protocol.

Every export applies the actual receiving boundary’s rules.

A safe failure description published by an independent activity must be admissible for repeated observation.

`awaitOutcome` returns that safe description as data. It does not expose the producer exception or invoke its methods.

A control-delivering observation may reconstruct a supported typed exception according to the facility’s failure-delivery contract. Reconstruction identity follows that facility’s declared observation policy.

### 19.11.11 Failure and resource behavior

If required extraction, validation, or reconstruction cannot be completed, the runtime produces the applicable standardized safe boundary failure.

Transaction abort uses §19.8’s `TransactionFailure` fallback.

Other facilities use their declared safe boundary-failure protocol.

Fallback must not retain hidden references to:

- the original exception;
- rejected payloads;
- discarded allocations;
- source execution state.

A safe tag or type description may be retained when independently supported.

Schema installation does not eliminate reporting limits. Mandatory rollback, settlement, and authority return must complete even when detailed reporting resources are exhausted.

### 19.11.12 Schema evolution and transactions

An established schema descriptor is immutable.

Ordinary method replacement cannot change:

- its tag identity;
- field selection;
- representation constraints;
- omission defaults;
- conversions;
- reconstruction mode;
- interpretation of existing encoded descriptions.

The minimum protocol rejects class-layout changes incompatible with an established schema.

Changing the escape contract requires a new concrete exception class and schema. A source-level class name may be rebound without altering existing exceptions, tags, or descriptions.

Schema establishment and schema-changing code operations are forbidden inside transactions.

Constructing and signaling instances of an already registered exception class remain ordinary operations subject to the current execution domain.

The runtime retains schema descriptors while required by reachable exceptions, supported failure descriptions, reconstruction records, or saved-image state.

---

## 20. Closed child transactions

### 20.1 Nesting

Synchronous nested `atomic:` blocks are flattened. A synchronous `atomicNested:` block is a closed child transaction of the enclosing attempt (§20.14).

Parallel collections inside a transaction use closed child transactions.

Each logical callback invocation has its own child transaction.

Children:

- cannot publish globally;
- see parent-prefix state;
- merge validated success into the parent;
- abort independently on failure or cancellation;
- cannot outlive the parent.

### 20.2 Logical order

Mapping and iteration children use established enumeration order.

Reduction children use §12.5.

Each accepted child outcome is justified against:

- the parent’s preceding tentative state;
- accepted contributions of earlier successful children;
- no aborted mutations from earlier failed or cancelled children.

Physical execution may be out of order. Acceptance must respect logical order.

### 20.3 Outcomes

| Outcome | Parent contribution |
|---|---|
| Success | Validated changes and result |
| Failure | Reconstructed failure; no child mutations |
| Cancellation | Cancellation outcome; no child mutations |

Outcome publication is parent-local, not global.

Parent retry discards child outcomes from that attempt.

### 20.4 Failure rollback

An escaping child exception discards the entire child contribution, including:

- preceding writes;
- handler and cleanup changes;
- execution-state mutations;
- child allocations;
- accepted descendant contributions.

No validated prefix of the failed child is retained merely because it preceded the signal.

### 20.5 Candidate failures

A signal in an unvalidated candidate is not an established child failure.

Before establishment, the runtime validates:

- the child’s logical position;
- reads and control decisions;
- dispatch dependencies;
- cleanup;
- settlement;
- abort and reconstruction.

An invalidated candidate failure cannot:

- enter an aggregate;
- invoke parent handlers;
- trigger application cancellation;
- omit a callback on failure grounds;
- appear as an application-visible logical event.

Candidate failure establishment requires the actual-predecessor discharge and execution-witness obligations of §16.7. A physically executed signal is not evidence that its control path is valid at the child’s logical position.

### 20.6 — Failure dependencies

A failed child contributes no application-state mutations. Its parent retains the failure witness and transitive dependency closure defined in §§16.7.9–16.7.11.

These dependencies justify the failure, descriptive payloads, aggregation, derived cancellation, parent recovery, and subsequent dependent execution.

If they fail validation, recovery invalidates or revalidates the affected outcome and its dependent execution. Removing the failure record alone is insufficient. Retrying the entire parent is permitted.

### 20.7 Cancellation

established child failure or cancellation triggers cancellation of unfinished siblings, after the validation required for that outcome’s establishment.

Already accepted successful children are not retroactively cancelled.

A cancelled child aborts its changes, including cancellation-cleanup changes.

An exception escaping cancellation cleanup is a failure subject to the same ordered validation and export rules.

Outcome-derived sibling cancellation is attempt-local control state under §16.7.12. It must not survive invalidation as an independent request against a later attempt. Independently recorded external cancellation requests remain persistent.


### 20.8 Aggregation and parent recovery

All children settle before aggregation.

The aggregate belongs to the parent transaction and is non-resumable.

A parent handler may recover and commit:

- successful child contributions;
- valid recovery changes;
- subsequent parent changes.

Failed and cancelled child mutations remain absent.

If failure escapes the parent, the parent aborts all its tentative contributions and exports failure again.

### 20.9 Not an ordinary sequential loop

Ordered children do not give the operation ordinary loop exception semantics.

Even a physically serialized implementation must preserve:

- child rollback;
- sibling cancellation;
- settlement;
- aggregation;
- parent-side recovery.

### 20.10 Transactional structured outcome delivery

The outcome tables in §§11–12 also apply to transaction-compatible collection and reduction operations, subject to ordered child-outcome validation.

| Established structured outcome | Parent-transaction behavior |
|---|---|
| Success | Merge accepted successful child contributions and return the complete result |
| Failure | Deliver the non-resumable aggregate in the parent’s valid transactional execution; parent recovery remains permitted under §20.8 |
| Cancellation only | Deliver cancellation in the parent transaction through §8.7 |
| Failure and cancellation | Deliver failure under §8.9, retaining cancellation information |

Cancellation-only settlement does not return normally with successful child contributions and missing results.

When cancellation propagates out of the parent transaction, its tentative contributions are discarded through the transaction cancellation path.

A candidate cancellation, like a candidate failure, cannot determine the operation’s outcome or trigger externally effective sibling cancellation before its logical position and dependencies have been validated.

Parent retry discards attempt-local settlement records and observation bookkeeping. It does not erase independently recorded cancellation requests.

## 20.11 Required stale-failure example

The following example is normative with respect to outcome establishment.

Assume an ordered transactional collection with children \(C_0\), \(C_1\), and \(C_2\).

Its selected external base view contains:

```text
shared.condition = false
```

The relevant child behavior is:

```text
C0:
    shared.condition := true
    succeed

C1:
    if shared.condition = false:
        signal ConditionFailure
    succeed

C2:
    perform other transaction-compatible work
```

The operation permits out-of-order physical execution but accepts child outcomes in order.

### 20.11.1 Provisional execution

Before \(C_0\) finishes, the runtime executes a candidate for \(C_1\).

Suppose it first records this hypothetical summary for \(C_0\):

```text
predicted outcome: success
predicted delta: empty
frame: all locations unchanged
```

Under that explicitly recorded assumption, the candidate reads:

```text
shared.condition -> false
```

and signals `ConditionFailure`.

This is a candidate failure only.

It must not:

- enter the collection’s failure aggregate;
- invoke a parent handler;
- trigger outcome-derived cancellation of \(C_2\);
- justify omitting a required invocation;
- cause outcome-derived externally effective authority changes;
- appear as an established application failure in logical tracing.

Candidate-local execution of applicable cleanup remains provisional.

### 20.11.2 Actual predecessor acceptance

The actual execution of \(C_0\) succeeds with:

```text
shared.condition := true
```

After accepting \(C_0\), the actual entry state for \(C_1\) therefore contains:

```text
shared.condition = true
```

The candidate witness for \(C_1\) contains a read returning `false`, with no intervening child-local write explaining that result.

The witness fails validation.

The runtime must not:

- replace the original summary after the fact;
- select an old version for this read while ignoring the accepted predecessor write;
- establish the failure because the signal physically occurred;
- retain cancellation or aggregation consequences of that candidate signal.

### 20.11.3 Recovery

The runtime discards the invalid candidate and its dependent tentative state.

A new execution of \(C_1\), justified against the actual entry state, reads `true` and does not take the failure branch.

Absent another failure or cancellation:

- \(C_1\) establishes success;
- \(C_2\) remains required;
- no `ConditionFailure` appears in the aggregate;
- no sibling cancellation is attributed to the discarded signal.

Discarding the candidate is internal recovery, not child failure followed by recovery.

### 20.11.4 Contrasting valid failure

If \(C_0\) instead establishes success without changing the condition, the same candidate execution may validate.

Only after full validation, cleanup, rollback, reconstruction, and settlement may \(C_1\)’s failure become established.

The operation may then request cancellation of unfinished siblings.

The parent must retain the dependency that justified the observed `false` condition, together with the rest of the failure witness. If that evidence later becomes incompatible with the parent’s required serialization placement, the failure and its dependent consequences must be invalidated.

## 20.12 — Failure detection, establishment, and response latency

### 20.12.1 Three distinct events

The corpus and diagnostic interfaces must distinguish:

1. **Provisional detection** — an internal candidate reaches a signal or cancellation path.
2. **Outcome establishment** — the outcome is validated at its logical child position.
3. **Structured response** — the owning operation requests sibling cancellation and performs settlement.

Provisional detection is not outcome establishment.

### 20.12.2 Ordinary and transactional structured operations

In an ordinary structured operation, an established child failure may trigger sibling cancellation without waiting for earlier input positions merely to determine failure-report ordering.

Its execution must still be valid under applicable Level 0 rules.

In a transaction-compatible collection, a later child’s failure cannot become established until its required predecessor outcomes and dependencies have been justified under §§16.7 and 20.

Consequently:

```text
C0: long-running computation
C1: immediately reaches a candidate failure
```

may require C1’s failure to remain provisional while C0 continues.

C1’s physical detection of a signal does not authorize failure-derived cancellation of C0 or other siblings.

The implementation may prioritize predecessor validation, constrain speculation, or use other scheduling policies to reduce this delay. It must not publish an unjustified failure to obtain earlier cancellation.

### 20.12.3 No bounded fail-fast guarantee

Neither ordinary nor transactional structured execution promises a fixed failure-response latency.

Transactional ordering introduces an additional dependency: failure establishment may wait for logically earlier outcomes even when the later failure has already been physically detected.

Application documentation must identify this consequence when recommending transaction-compatible collections for long-running or irregular workloads.

### 20.12.4 Ordered reports are not deterministic failure sets

Failure aggregation order determines how established failures are presented.

It does not determine which failures will exist.

Different permitted schedules and cancellation-delivery timings may cause another child to:

- establish failure;
- establish success;
- accept cancellation before reaching its failure;
- produce a candidate failure that is later discarded.

Therefore, sorted aggregation does not imply a deterministic set or count of failures.

Bounded reporting may additionally truncate the representation under §27.6. Truncation must remain distinguishable from the absence of additional established failures.

20.13 — Ordered state and accepted authority plans

### 20.13.1 Governing rule

> Transaction order determines which tentative state may contribute. It does not override the accepted authority plan.

An earlier child has no implicit authority over a later child’s exclusively borrowed footprint.

This remains true when:

- children are physically executed sequentially;
- the earlier child must establish its outcome first;
- both children belong to the same parent transaction;
- both use references to the same shared storage.

In an all-at-once disjoint plan, the later child’s grant may already be active before the earlier child begins.

### 20.13.2 Required executable counterexample

The reference corpus must provide a test fixture establishing:

- two shared reference slots;
- a read-write shared reference named `storage`;
- registered singleton footprints for slots 1 and 2;
- a complete disjoint plan granting slot 1 exclusively to C0 and slot 2 exclusively to C1.

The fixture is created outside the transaction.

The test uses the reference executor with:

- Level 0 disabled;
- physical callback execution in enumeration order;
- all initial grants accepted before either callback begins.

Its executable body is equivalent to:

```smalltalk
answers := atomic: [
    #(1 2)
        parallelCollect: [ :position :authority |
            position = 1
                ifTrue: [
                    [ storage at: 2.
                      #unexpectedAccess ]
                        on: OwnershipError
                        do: [ :failure | #denied ]
                ]
                ifFalse: [
                    storage at: 2 put: 99.
                    #updated
                ]
        ]
        snapshotting: #(storage)
        borrowing: disjointPlan
].

self assert: answers = #(#denied #updated).
self assert: (storage at: 2) = 99.
```

The corpus must provide concrete selectors for the fixture and complete plan.

C0’s access is rejected because C1’s exclusive grant is active, not because C0 follows C1 in transaction order.

C0 handles the authority error within its child transaction and therefore may establish success with `#denied`.

The test must not implement the plan by withholding C1’s grant until C1 begins. Doing so would fail to test the specified all-at-once authority plan.

### 20.13.3 Scheduling qualification

Under a different permitted execution, a grant might already have returned before an otherwise authorized access is attempted. Such an access is checked against the authority then applicable.

The counterexample establishes that earlier transaction position is not sufficient authority. It does not require an authority error after the conflicting grant has validly ended.

Programs requiring unrestricted sequential access must use an appropriate authority plan, such as explicit sequential lending, rather than relying on child transaction order.

### 20.14 Synchronous closed child transactions

Conceptually:

```smalltalk
atomic: [
    ledger debit: amount.
    [ atomicNested: [
        audit record: amount.
        audit validate ] ]
        on: AuditFailure
        do: [ :failure | ledger noteUnaudited: amount ]
].
```

`atomicNested:` evaluates its block as a closed child transaction of the enclosing attempt.

The child runs synchronously in the invoking logical process. It does not create a logical process, and it keeps the invoking execution’s dynamic bindings, process-local state, and handlers. Handlers established inside the block are in scope under §18.1; handlers outside it are across the child’s abort boundary.

**Success:** Normal completion of the block, including a valid non-local return out of it, merges the child’s shared-memory changes, execution-state changes (§§17.2–17.3), and allocations into the enclosing attempt before the result or the transfer becomes visible. Nothing the child did is published before the outer transaction commits.

**Failure:** An exception escaping the block is intercepted under §18.2. In-scope unwinding completes, the child’s entire contribution is discarded as for a failed child (§20.4), and the failure is exported and reconstructed in the enclosing attempt, where its handlers may recover and commit (§20.8). The reconstructed failure is non-resumable; attempted resumption across the boundary signals `TransactionBoundaryError` (§18.3).

**Cancellation:** Cancellation delivered within the block aborts the child’s changes (§20.7) and continues through the enclosing transaction under §8.7. The child boundary does not stop it.

**Invalidation:** An invalidated read of the child is recovered at least by retrying the entire outer attempt (§20.6). An implementation may instead retry only the child when the child’s reads alone are invalid and the retry is indistinguishable from it.

**Effects:** The child is subject to the enclosing transaction’s effect restrictions (§16.6).

**Outside a transaction:** `atomicNested:` behaves as `atomic:`.

The child has no logical predecessors other than the enclosing attempt’s preceding tentative state. Its establishment therefore needs no hypothetical predecessor summary (§16.7.5).

Flattened nesting under `atomic:` remains the default. Exceptions crossing a flattened block keep their identity and resumability, while exceptions crossing a closed child boundary are reconstructed.


---

# Part VI — Level 0: Ordered Speculation

## 21. Reference execution and refinement

### 21.1 Reference language

The reference language is ManyTalk with Level 0 disabled.

It retains:

- explicit concurrency;
- transactions;
- ownership;
- cancellation;
- logical reflection;
- external-effect semantics.

### 21.2 Reference traces

Traces record language-level events, including:

- managed-memory accesses;
- transaction publication;
- explicit activity creation and observation;
- actor acceptance and delivery;
- ownership operations;
- external observations and effects;
- exceptions and control transfers;
- identity observations;
- termination.

Ordinary accesses are individual events. Transaction publication is atomic.

Implementation segment boundaries do not create application atomic regions.

### 21.3 Committed projection

The committed projection removes:

- discarded provisional events;
- internal validation and rollback events;
- worker migration and deferred-reference maintenance;
- out-of-band diagnostic events.

It retains every effect and observation that becomes application-visible.

Accepted effects inside a transaction enter the global projection through transaction publication, except separately defined boundary outcomes.

### 21.4 Safety requirement

For every covered implementation execution from a permitted initial state:

> Its committed projection must be a permitted reference trace from that state.

Correspondence preserves:

- values;
- identity relationships;
- observed numeric IDs and hashes;
- effects;
- control outcomes.

Terminated execution must correspond to a terminal reference outcome, not merely a nonterminal prefix.

An infinite committed trace must correspond to one legal reference execution, not incompatible explanations of separate portions.

A reference explanation must jointly satisfy the witness obligations of §16.7. Hypothetical summaries are not reference events and cannot supply missing evidence in the committed projection.

### 21.5 Schedule freedom

Level 0 need not preserve:

- a particular physical schedule;
- the result of a particular execution with speculation disabled;
- every permitted interleaving;
- equality of realized trace sets.

It must not introduce forbidden committed traces.

### 21.6 Diagnostic qualification

The whole-execution refinement guarantee applies to application executions that do not depend on implementation-diagnostic observations.

Merely deleting a diagnostic read does not erase its downstream effects.

Therefore:

- an application invoking implementation diagnostics is outside the baseline whole-execution refinement guarantee unless the diagnostic use is confined by a declared observational protocol;
- diagnostic access does not suspend memory safety, ownership, transaction isolation, or explicit-facility semantics;
- an out-of-band diagnostic observer may inspect implementation activity under its own protocol.

Ordinary clocks, resource interfaces, and external APIs are not diagnostics merely because their results vary.

---

## 22. Execution domains and boundaries

### 22.1 Independent relationships

Each computation has:

- a logical process;
- optionally an enclosing transaction;
- optionally a Level 0 attempt.

These relationships are distinct.

A speculative attempt belongs to one process and at most one transaction. It cannot cross transaction boundaries.

### 22.2 Publication events

| Event | Meaning |
|---|---|
| **Speculative acceptance** | Candidate execution is validated against required predecessors |
| **Transaction merge** | Accepted child state becomes tentative parent state |
| **Global publication** | Effects become visible outside the transaction or process-local provisional domain |

Validation is not permission to commit an enclosing transaction.

### 22.3 Independent spawning

Independent creation is a barrier.

Before acceptance, the runtime:

1. Settles the preceding prefix.
2. Resolves creation inputs.
3. Establishes context and authority.
4. Discards or rebases incompatible successors.
5. Creates the activity once.
6. Establishes a post-creation checkpoint.

Subsequent caller rollback cannot cross that checkpoint or retract the child.

### 22.4 Observation and control

The baseline treats the following as barriers:

- future observation;
- task joins;
- lifecycle observations;
- cancellation requests;
- actor publication;
- synchronization;
- ownership transfer;
- unsupported reflective control.

A wait suspends the logical continuation rather than retaining an executing speculative attempt.

Identity-only operations on a future or task do not inherently observe its computation.

### 22.5 Transaction entry and exit

Outer transaction entry is a hard boundary.

Preceding ordinary execution is settled before the transaction begins.

A provisionally reached transaction cannot commit.

After commit, a checkpoint prevents caller rollback from re-executing it.

Transaction-local Level 0 work accepts only into the transaction-local frontier.

### 22.6 Irrevocable effects

An irrevocable operation cannot be discarded or safely repeated.

Examples include external I/O, uncontracted foreign calls, external resource acquisition, and external entropy.

The baseline:

1. Settles preceding execution.
2. Stops incompatible successors.
3. Performs the operation once at its logical position.
4. Establishes a continuation checkpoint.

No generic buffering of arbitrary sends is implied.

---

## 23. Ordered segments and recovery

### 23.1 Segment state

A segment records sufficient information for validation or discard:

- predecessor relationships;
- continuation checkpoint;
- read dependencies;
- tentative writes;
- allocations;
- results;
- dispatch and metadata dependencies;
- exceptional and non-local outcomes.

Segments may execute out of order but accept only consistently with logical execution.

### 23.2 Continuation speculation

For:

```smalltalk
result := receiver compute.
self independentWork
```

both callee and continuation are provisional.

If the continuation depends on an invalid assumption about the callee, the continuation must be discarded or repaired.

Discarding only the callee is insufficient.

### 23.3 Logical state

Physical dispatch-time heap state is not automatically the state required by logical predecessors.

The runtime may use:

- waiting;
- predecessor forwarding;
- versioned views;
- predictions;
- dependency validation;
- re-execution.

### 23.4 Tracking granularity

Tracking may group logical locations, but must not miss dependencies.

Coarse grouping may introduce conservative conflicts.

Implementations should support adaptive precision for:

- fields;
- indexed elements or ranges;
- globals;
- metadata.

Whole-object copies must preserve unrelated committed writes.

A predecessor changing one field does not inherently invalidate a successor writing another.

### 23.5 Validation frequency

Tracking granularity and validation frequency are independent.

Repeated accesses may be deduplicated and checks combined.

Publication-time validation alone is insufficient unless another mechanism maintains the required tentative-view and memory-safety conditions.

### 23.6 Recovery

Invalid execution causes:

1. Selection of a valid checkpoint.
2. Discard of invalid tentative state.
3. Invalidation of affected dependents.
4. Restoration of the logical continuation.
5. Re-execution.

A conservative implementation may discard the entire suffix.

Language exceptions are not speculation failures.

23.7 — Ordinary publication and the irrevocable prefix

### 23.7.1 Validation is not publication

Whole-candidate validation establishes that a candidate execution is justified against its required predecessor state and dependencies at the validation point.

It does not, by itself:

- publish the candidate’s ordinary writes;
- linearize all of its ordinary reads;
- reserve a serialization interval for the candidate;
- protect dependencies against subsequent interference;
- authorize publication of a suffix whose justification has ceased to hold.

An implementation may combine validation with synchronization that preserves the candidate’s justification. Without such protection, it must maintain or re-establish the justification required for each subsequent reference-language event.

A nontransactional segment is not an application atomic region merely because the implementation validates it as a unit.

### 23.7.2 Transaction placement and ordinary operation order

An outer transaction requires one joint serialization placement for its accepted execution and indivisible publication under §§16.7 and 21.

Nontransactional execution instead contributes a sequence of individually ordered reference-language operations.

Those operations may have external operations between them:

```text
A: read input
A: write x
B: write anotherInput
A: read anotherInput
A: write y
```

There need not be one committed-memory state against which every read in A’s entire nontransactional computation is explained.

There must be one legal ordered history explaining:

- each read at its justified position;
- each write at its publication position;
- the process’s program order;
- applicable synchronization;
- all resulting control and data dependencies.

Applying the transaction base-view model to a nontransactional segment must not accidentally require segment-wide atomicity or permit segment-wide stale publication.

### 23.7.3 The irrevocable prefix

A process’s **irrevocable ordinary prefix** consists of reference-language events that the implementation has established and can no longer discard.

It includes:

- externally visible writes;
- irrevocable external effects;
- reads or other observations whose results have been irrevocably incorporated into the established execution;
- accepted boundary operations and control events.

The prefix is semantic. It need not correspond to one physical stack checkpoint or implementation segment boundary.

Before an ordinary effect becomes irreversible, the runtime must have secured a continuation representation sufficient to preserve that effect and recover any still-provisional suffix.

Once an event belongs to this prefix, recovery must not:

- retract it;
- execute it again as a replacement for the original event;
- change its established result;
- restore a continuation that treats it as unperformed.

Re-executing pure internal computation to reconstruct a continuation is permitted when it introduces no additional reference-language observations or effects and preserves established identity and control relationships.

### 23.7.4 Advancing publication

The runtime may advance the irrevocable prefix only when the next events remain justified.

It may establish that justification through:

- validation immediately before release;
- maintained exclusion or other synchronization;
- retained versions together with a legal placement for the relevant observation;
- dependency tracking;
- verified analysis;
- another mechanism establishing the same reference-history obligation.

A previously validated read may be reused only if its datum and logical placement remain justified.

A historical version does not, by itself, justify placing a read after an intervening operation that requires a different result.

Conversely, a subsequent write does not invalidate a read that has already been validly placed earlier in the reference history. Recovery must distinguish invalidated provisional observations from established earlier observations.

### 23.7.5 Normative transition example

Consider process A:

```text
r := read input
write x := r
s := read anotherInput
write y := combine(r, s)
```

Initially:

```text
input = 4
anotherInput = 10
```

Suppose an internal candidate computes:

```text
r = 4
x := 4
s = 10
y := combine(4, 10)
```

The following transition sequence is permitted and defines the required recovery behavior.

| Step | Runtime transition | Established application state |
|---|---|---|
| 1 | Validate the whole candidate against its current dependencies. | No candidate write is published merely by this validation. |
| 2 | Establish A’s first read and publish `x := 4`; retain a valid continuation after that write. | `x := 4` belongs to A’s irrevocable prefix. |
| 3 | Process B writes `anotherInput := 20`. The implementation orders this write before A’s still-unestablished second read. | B’s write is an ordinary established event. |
| 4 | Revalidate A’s remaining suffix. Its proposed second read returning `10` is not justified at the selected position. | The candidate suffix is invalid; `x := 4` remains published. |
| 5 | Discard the second read and all dependent provisional computation. Resume from the valid remaining continuation with `r = 4`. | Neither A’s first read nor its first write is repeated. |
| 6 | Perform or validly establish the second read, obtaining `20`, and later publish the corresponding write to `y`. | The final trace contains one write of `x` and the justified write of `y`. |

The resulting reference order is:

```text
A: read input -> 4
A: write x := 4
B: write anotherInput := 20
A: read anotherInput -> 20
A: write y := combine(4, 20)
```

The runtime must not restart the whole candidate in a manner that repeats `x := 4`.

It must not retain `combine(4, 10)` merely because the entire candidate validated before B’s write.

This example assumes that A’s second read had not already been validly established before B’s write. If it had been established earlier, retaining its result could be legal. The implementation must justify one complete history rather than changing the read’s placement retrospectively to rescue an invalid suffix.

### 23.7.6 Segment-wide coordination

An implementation may coordinate external activity so that the candidate’s entire ordinary sequence remains justified.

For example, it may temporarily exclude conflicting managed accesses while releasing that sequence.

Such coordination may select fewer interleavings than another implementation. It is not prohibited merely because the reference language permits intervening operations.

It must nevertheless preserve:

- the individual semantics of ordinary operations;
- exception and cancellation behavior;
- authority enforcement;
- mandatory progress and service;
- the distinction between ordinary execution and explicit transaction rollback.

An ordinary exception after the first published write does not undo that write, even when segment-wide coordination was used.

### 23.7.7 Recovery and resources

Publication-frontier bookkeeping and the continuation needed to preserve an accepted ordinary effect are mandatory runtime resources under §27.6.

If the runtime cannot secure them, it must constrain speculation, use a progress-capable non-speculative path, or report an applicable resource failure before publishing an effect whose continuation it cannot preserve.

Resource exhaustion does not authorize replaying or retracting an already published prefix.


---

## 24. Conditional provisional views

### 24.1 Purpose

A future logical portion may execute before its actual predecessor state is known.

Such execution requires an explicit distinction between:

- a valid accepted prefix;
- a conditional candidate based on unresolved assumptions.

The runtime must not treat candidate state as established application state.

### 24.2 Candidate view requirements

A candidate executes against:

1. A coherent base view of externally supplied managed state.
2. Its known predecessor contributions.
3. Its own tentative writes.
4. Explicitly tracked assumptions for unresolved inputs or predecessor effects.

The accumulated candidate observations must be explainable by one such conditional view.

The runtime must not combine incompatible transaction versions or unrelated field observations without a valid ordering explanation.

A changed assumption requires dependent invalidation unless the runtime proves the execution remains equivalent.

### 24.3 Hypothetical predecessors

An unresolved predecessor may be represented by a hypothetical summary.

That summary is an implementation assumption, not evidence that the predecessor actually performs those operations.

Before acceptance, hypothetical summaries must be discharged against actual predecessor contributions under §16.7.7.

Relevant-execution validation may tolerate irrelevant prediction errors. It must not tolerate an unjustified read, control path, result, failure, or cancellation decision.

No summary may be invented or revised retrospectively solely to explain observations already performed.

A candidate whose assumptions are impossible under the actual predecessor is discarded.

This permits, for example, a later child provisionally reading a value that an earlier child will eventually replace. It does not permit that candidate’s failure to become established before predecessor validation.

### 24.4 Safety of candidate execution

Candidate execution must remain memory-safe even if assumptions are wrong.

It must not:

- fabricate accessible references from arbitrary bits;
- violate object-layout or bounds safety;
- bypass ownership;
- perform irrevocable effects;
- expose live invalid contexts;
- publish exceptions or cancellation;
- invoke receiving-domain handlers.

Runtime checks and scheduling safe points must remain effective.

Application invariants are not guaranteed merely because a hypothetical predecessor view is coherent. A resulting signal or divergent path remains provisional.

A coherent base view and conditional candidate state have the meanings given in §§16.7.2–16.7.5. Assumptions must precede the observations they support and retain a stable interpretation.

### 24.5 Acceptance

Acceptance requires:

- predecessor assumptions discharged;
- all relevant dependencies valid;
- a legal reference prefix;
- transaction consistency where applicable;
- valid control and authority state.

Only then may the candidate’s logical events become accepted.

### 24.6 Conservative implementation freedom

An implementation may avoid hypothetical execution entirely.

It may wait for predecessor state, use immutable inputs only, or disable Level 0.

The conditional-view rules permit aggressive implementations; they do not require prediction.

---

## 25. Deferred references and control flow

### 25.1 Deferred references

An internal deferred reference denotes a logically earlier result not yet available or validated.

It has no application-visible:

- class;
- object ID;
- allocation identity;
- control protocol.

It is not a public future.

### 25.2 Observation

Any operation requiring the result must obtain a valid result or remain provisional.

This applies to receivers, arguments, identity comparisons, primitive operands, collection elements, and reflection.

Receiver interception alone is insufficient.

### 25.3 Resolution

Resolution forwards to the result reference.

It does not:

- create replacement identity;
- exchange identities;
- copy into a placeholder;
- publish the result;
- require heap-wide rewriting.

Value results acquire no allocation identity.

Unresolved deferred references do not cross process boundaries in the baseline.

### 25.4 Exceptions and difficult control

A signal or control transfer must occur at its valid logical position.

The runtime may treat resumable signals, non-local returns, unwinding, process control, and context operations as barriers.

It may discard and replay inside the correct execution domain.

Ordinary exceptions must not merely be stored in a deferred reference and raised later at an unrelated observation point.

---

## 26. Level 0 progress

### 26.1 Advancement requirement

Speculation, invalidation, and retry must not indefinitely prevent an otherwise runnable prefix from advancing.

A prefix is otherwise runnable when:

- its next finite reference portion can proceed;
- it is not waiting for an unresolved language dependency or external event;
- it is not application-suspended or terminated;
- required resources remain available.

For a continuously runnable process receiving service, the runtime eventually advances a nonempty finite validated prefix or reaches a reference-defined wait, outcome, or resource failure.

Outside a transaction, this advances publication.

Inside a transaction, it may advance the transaction-local frontier without guaranteeing eventual transaction commit.

### 26.2 Insufficient behavior

The runtime does not satisfy progress merely by:

- issuing replacement attempts;
- repeatedly advancing discarded program counters;
- executing successors while starving predecessors;
- moving the same retry loop onto one worker.

### 26.3 Fallback

If speculation prevents advancement, the runtime eventually suppresses or constrains it and supplies a progress-capable path.

That path may coordinate conflicting access and execute the earliest unresolved prefix without Level 0.

New speculative work must not repeatedly displace fallback.

Fallback preserves ordinary nontransactional semantics.

### 26.4 Limits

This does not promise:

- application deadlock freedom;
- termination of infinite computation;
- resolution of an absent external event;
- successful transaction commit under indefinite transaction contention.

The runtime must not manufacture these conditions solely through Level 0 policy to evade advancement.

---

# Part VII — Runtime, Reflection, and External Interfaces

## 27. Scheduling

### 27.1 Unified machinery

The scheduler manages:

- process continuations;
- Level 0 segments;
- future and task work;
- structured callbacks;
- actor turns.

Runnable logical work need not correspond to separate queue entries.

Worker counts are bounded by policy. Blocking native service may use a separately bounded facility.

### 27.2 General service guarantee

Subject to declared pool eligibility and available resources, continuously runnable accepted work must eventually receive execution service.

Base priority may affect latency but does not permit permanent starvation in the baseline scheduler.

A scheduler extension permitting starvation must declare that departure and cannot claim the baseline service guarantee.

### 27.3 Waiting and helping

Waiting normally suspends the logical continuation.

Workers may execute other eligible work while it waits.

Helping preserves the helped process’s context and authority.

Pool constraints remain effective.

### 27.4 Runtime-created dependency obstruction

The runtime must not introduce permanent obstruction solely through:

- queue placement;
- worker retention during managed waits;
- speculative successors monopolizing resources;
- failure to schedule mandatory settlement;
- acceptance-order bookkeeping that never services the required predecessor.

This does not require solving application-created dependency cycles.

Unsatisfiable pool or resource configurations must be rejected or reported through their declared failure protocol rather than silently accepted with an impossible service promise.

### 27.5 Adaptive scheduling

The runtime may adapt chunk sizes, inline work, limit speculative depth, steal work, and disable unsuccessful speculation.

These choices must preserve logical structure and authority.

27.6 — Admission resources, mandatory settlement, and bounded reporting

### 27.6.1 Purpose

Acceptance creates runtime obligations that must remain representable even when subsequent application allocation fails.

The runtime must distinguish:

- resources required to admit an operation;
- ordinary application execution resources;
- resources required for mandatory settlement and disposition;
- optional detailed reporting resources.

Reserving cleanup resources is not a promise that application cleanup code can allocate successfully.

It is a promise that the runtime can represent and complete its own obligations despite such failure.

### 27.6.2 Admission accounting

Before compound acceptance, the runtime must secure sufficient capacity for the accepted logical obligations, including as applicable:

| Obligation | Required retained capacity |
|---|---|
| Accepted logical children | Child identity or derivation record, lifecycle state, terminal-outcome slot, cancellation linkage, settlement linkage |
| Accepted actor messages | Message record and mailbox position, reply-future association of a request, turn-start and settlement linkage, disposition on closing or termination (§15.7–15.8) |
| Borrow leases | Footprint and principal association, grant state, mandatory-return linkage |
| Allocation leases | Destination, principal, delegation and quota association, fresh-storage bookkeeping, parent/child return linkage |
| Temporary footprints | Location and layout description, lifetime linkage, invalidation state |
| Transfer endpoints | Target domain, endpoint state, escrow/disposition linkage, terminal reporting state |
| Cancellation | Persistent request state and delivery/settlement continuation |
| Failure reporting | Minimal safe failure record and required delivery state |
| Structured aggregation | Failure-presence state, cancellation state, bounded retained entries, explicit truncation state |
| Ordinary Level 0 publication | A continuation preserving the irrevocable prefix |
| Transaction boundaries | Mandatory abort, authority restoration, and minimal receiving-domain failure delivery |

An implementation publishes the capacities it secures for these obligations, including the admission capacity of accepted actor messages and the default mailbox capacity (§15.10).

An implementation may compress these records or represent them lazily.

Lazy representation does not defer the admission obligation. It must not accept more logical obligations than its secured capacity can represent.

### 27.6.3 Finite plans and lease trees

An all-at-once plan must establish a finite child count and finite initial authority plan before acceptance.

A dynamic scope may accept children incrementally. Each fork has its own admission check.

Lease trees are bounded by structured lifetimes, not in width or depth. Each descendant-lease acceptance — every default allocation lease included — must therefore secure its own node and settlement capacity.

Fresh allocations that extend a lease footprint must secure required membership and reclamation bookkeeping as part of allocation acceptance.

When a quota protocol is selected, it must account for the declared classes of application and runtime resources. It must not multiply an ancestor’s quota by copying it into descendant leases.

### 27.6.4 Minimum failure representation

Every accepted activity and restricted failure boundary must have access to a minimal safe reporting path requiring no new general-purpose allocation.

The minimum representation contains:

- a protected failure category;
- a protected reason code;
- an origin identifier or bounded logical position where applicable;
- whether cancellation was incorporated;
- whether detail was omitted or truncated;
- whether additional failures existed beyond retained detail.

Useful reason codes include at least:

- application resource exhaustion;
- admission resource exhaustion;
- failure-encoding exhaustion;
- failure-reconstruction exhaustion;
- result-assembly exhaustion;
- cleanup failure with unavailable detail.

The minimal representation must not retain:

- rejected exception payloads;
- discarded allocations;
- live contexts;
- unrestricted target references;
- omitted causal graphs.

Optional text, stack descriptions, schema tags, and detailed payloads may be absent.

The absence must be explicit rather than presented as faithful reconstruction.

### 27.6.5 Control delivery under exhaustion

A control-delivering observation must remain able to deliver the facility’s defined non-resumable safe failure when detailed reconstruction is unavailable.

The runtime may use:

- reserved delivery records;
- protected tagged representations;
- preallocated receiving-domain exception capacity;
- another nonallocating representation with equivalent semantics.

It must not reuse one mutable application-visible exception object across incompatible concurrent deliveries.

Where exception identity is observable, the implementation must preserve the facility’s declared identity policy. Representation may remain lazy until application observation requires materialization.

### 27.6.6 Bounded aggregates

A structured operation must retain enough information to distinguish:

- no established failure;
- one or more established failures;
- cancellation without failure;
- failure with cancellation.

Detailed aggregation may have a declared finite limit.

The minimum bounded aggregate retains:

- at least one reportable failure entry when failures exist;
- failure ordering among retained entries;
- an explicit truncation indicator;
- an exact omitted count when representable, or an explicitly saturated count;
- separately identified operation-level and reporting failures.

The corpus must specify the retention rule. A conforming minimum rule retains the earliest entries in the facility’s declared aggregation order.

A truncated aggregate must not claim that retained entries are the complete failure set.

Reporting limits do not permit dropping dependencies required to justify transactional outcomes. If witness resources are insufficient, the runtime must recover, constrain execution, or establish a valid resource failure through the appropriate execution domain. It must not retain an unjustified failure or recovery effect.

### 27.6.7 Failure after acceptance but before execution

If an accepted child cannot begin application execution because ordinary execution resources are unavailable:

- it remains an accepted child;
- its reserved record establishes a safe resource-failure outcome;
- it performs required runtime settlement;
- all accepted leases return;
- the owning facility includes the outcome under its ordinary arbitration rules.

The runtime must not retrospectively report that the child was never accepted.

For a transactional child, establishment remains subject to logical ordering and valid outcome evidence. Physical inability to execute is not permission to publish an out-of-order candidate outcome.

### 27.6.8 Mandatory return and disposition

Once mandatory return, abort, escrow disposition, or structured settlement begins, general-purpose allocation failure must not prevent the runtime from representing and progressing that obligation.

In particular:

- returning a nested allocation lease requires no newly allocated traversal stack;
- abandoning an accepted endpoint requires no newly allocated disposition node;
- recording cancellation requires no newly allocated cancellation chain;
- recording loss of detailed failure information requires no newly allocated explanatory exception.

Application cleanup may itself fail or fail to cooperate. Those cases follow the existing failure and service rules. They do not excuse loss of runtime authority-return or disposition bookkeeping.

### 27.6.9 Reference implementation representation

The reference implementation must demonstrate the obligation using an explicit admission ledger or an equivalent inspectable mechanism.

A sufficient design uses pre-reserved or capacity-accounted records containing:

```text
child:
    lifecycle state
    outcome slot
    cancellation bits
    parent linkage
    settlement linkage

lease:
    principal and footprint
    return state
    parent linkage
    child/sibling linkage

endpoint:
    lifecycle state
    recipient
    escrow/disposition linkage

aggregate:
    failure-present bit
    cancellation information
    fixed-capacity ordered entry area
    omitted-count and truncation state
```

Lease return may traverse existing parent/child links. Ready settlement work may use links embedded in accepted records rather than allocating new queue entries.

The implementation may use a different representation, but its tests must demonstrate which already-secured state represents each obligation after allocator failure.

### 27.6.10 Required exhaustion tests

The conformance suite must inject resource failure at least at these points:

| Injection point | Required result |
|---|---|
| Immediately before compound acceptance | No child, lease, endpoint, or partial authority change is established |
| After child acceptance but before application execution | Accepted child records a safe failure, settles, and returns its authority |
| During failure encoding or reconstruction | Correct rollback and settlement; minimal safe failure without rejected references |
| During transfer-result collection assembly | No partial claim; all unclaimed escrowed units undergo required abandonment and managed discard |
| During nested lease return | Complete descendant-first return and consolidation without new bookkeeping allocation |
| After an ordinary Level 0 effect is published | Preserve the irrevocable prefix; do not repeat or retract the effect |
| During aggregate construction | Deliver a bounded, explicitly truncated aggregate preserving failure-over-cancellation arbitration |
| Immediately before message acceptance, rejecting or waiting | The sender receives a resource failure without waiting; no message is accepted, no transfer takes effect, and a waiting send’s reservations are released |

Tests must distinguish application allocation failure from failure of admission bookkeeping.

A test passes only when no accepted obligation is lost, no revoked authority revives, and no successful ownership handoff is partially undone.

---

## 28. Reflection and metadata

### 28.1 Logical reflection

Application reflection observes logical execution.

```smalltalk
object class
object instVarAt: index
thisContext
Processor activeProcess
```

It must not expose an arbitrary physical worker stack.

If a valid logical view cannot be synthesized provisionally, the runtime settles or abandons speculation first.

Reflection on a boundary-invoked closure observes the receiving invocation and its imported bindings. It does not reconstruct unrestricted access to the source closure’s activation or environment.

### 28.2 Protected runtime objects

Process, actor, future, task, region, and handle internals are protected by their protocols.

Reflective field access does not bypass their authority rules.

A process reference does not grant unrestricted suspension, context inspection, or mutation.

### 28.3 Code modification

Bindings, method dictionaries, layouts, and dispatch assumptions are validated resources.

Code and layout modification establish synchronization boundaries and invalidate affected assumptions.

The runtime must preserve:

- root hierarchy restrictions;
- existing value equality contracts;
- active storage safety;
- effect-classification validity;
- ownership invariants.

Ordinary code modification is forbidden inside transactions.

Dynamically replaceable behavior and protected semantic operations are distinct.

For values, ordinary method dictionaries do not control semantic equality, semantic hashing, descriptor interpretation, completion, or trusted failure-export reconstruction.

Attempts to replace, shadow, or redirect those operations through ordinary method installation, subclassing, reflective dispatch modification, or class reassignment are rejected before effect.

Privileged semantic registration is governed by §1.8. It is not made safe merely by establishing a code-modification barrier.


### 28.4 Allocation-sensitive reflection

Instance enumeration, weak references, and finalization must not expose provisional or discarded allocations.

They may require materialization and barriers.

Collection timing is not deterministic, but application-visible observations still require a legal reference explanation.

### 28.5 Public `become:`

A public `become:` facility is optional.

It must separately define reference substitution, identity, hashing, ownership, native handles, and container behavior.

It is not used for deferred-reference resolution and cannot execute as an ordinary speculative mutation.

### 28.6 — Interactive value evolution

### 28.6.1 Edit classification

Development tools must classify a proposed value-class edit as either:

1. **Ordinary behavior modification**, permitted under existing code-modification rules; or
2. **Descriptor-changing evolution**, requiring a new concrete class and descriptor.

A descriptor-changing edit must not be presented or applied as an ordinary method replacement.

The tools must identify the protected property requiring evolution and either:

- reject the edit without effect; or
- offer an explicit new-version workflow.

An unsuccessful edit must not leave a partially changed descriptor or an existing value interpreted under new representation rules.

### 28.6.2 Version establishment

A new-version workflow:

1. Establishes and validates a new descriptor.
2. Establishes the new concrete value class.
3. Installs its permitted ordinary behavior.
4. Optionally rebinds selected source-level names.
5. Leaves existing values associated with their original descriptors.

Descriptor establishment remains a privileged runtime-controlled operation under the ordinary declarative mechanism or the exceptional-domain mechanism, as applicable.

Establishing a new version does not migrate application state.

Code already holding an old class reference may continue to use it unless an independently specified code or lifecycle protocol prevents that use.

### 28.6.3 Constructing replacements

Migration constructs valid new values.

It may inspect old representations only through authorized reflection or ordinary access protocols. It must complete new values through the new descriptor’s protected completion rules.

A migration function is ordinary application computation unless separately verified or trusted.

It does not acquire authority to:

- modify completed old values;
- bypass new completion validation;
- mutate protected descriptors;
- preserve forbidden embedded references;
- alter an existing value’s semantic hash.

Values have no allocation identity to transfer. Replacement does not use `become:` as an implicit implementation mechanism.

### 28.6.4 Installing replacements

Replacing references in application state is a separate operation from constructing replacement values.

It obeys the ordinary rules for:

- ownership;
- shared storage;
- actors;
- transactions;
- synchronization;
- reference admissibility.

An ordinary migration may make partial progress before failure.

A migration requiring all-or-none managed-state replacement must use an applicable transaction or another explicitly specified atomic protocol. Descriptor creation and code modification remain outside ordinary transactions; the new descriptors must already be established.

Global graph migration, unrestricted heap rewriting, and automatic reference replacement are not required baseline facilities.

### 28.6.5 Identity and containers

Replacing a value stored in an identity object does not replace that identity object.

For example, migrating a value in an account record may preserve the account’s identity while changing one of its fields.

Migration of dictionary keys, set members, indexes, or cached derived data must explicitly preserve the receiving container’s invariants.

The migration protocol must define handling of:

- changed hashes;
- changed equality domains;
- newly colliding keys;
- duplicate entries;
- representation-sensitive cached results.

The runtime must not infer that equal old and new values are interchangeable. Ordinary versioned declarations are generally in distinct nominal domains.

### 28.6.6 Descriptor retention and reflection

The runtime retains an established descriptor for as long as it is needed to interpret:

- reachable values;
- retained class or descriptor references;
- supported reconstruction records;
- active code or execution dependencies;
- supported saved-image state.

Rebinding a class name does not make the old descriptor unavailable.

Reflection must permit authorized tools to distinguish old and new concrete classes and inspect their permitted descriptor information.

Tools should display explicit version or origin information rather than presenting distinct descriptors as one mutable representation.

Physical reclamation of obsolete descriptors is permitted only when no supported operation can require them.

### 28.6.7 Exceptional equality domains

A new representation may join an existing exceptional equality domain only through §1.8’s privileged validation.

An interactive versioning workflow is not an exemption.

An incompatible equality or hashing revision requires a new domain. Existing values retain the old domain and its semantics.


---

## 29. Garbage collection

Committed and provisional objects belong to one tracing domain.

Publication state does not determine liveness.

Roots include state needed for:

- execution;
- validation;
- rollback;
- deferred results;
- transaction checkpoints;
- pending ownership operations.

All retained references participate in relocation.

Published application state must not expose provisional objects. Tentative references remain in domain-controlled representations.

Abort permits reclamation only after affected execution has stopped accessing discarded state.

Collection must not force a deferred computation or bypass validation.

A stop-the-world moving collector is sufficient for baseline conformance.

### 29.1 Collection cost under parallel execution

A stop-the-world collection stops every worker. Its pause grows with the live heap and with the root set, not with the number of workers, while collections become more frequent as the aggregate allocation rate grows with the workers. Collection therefore acts as a serial fraction that bounds parallel speedup. Conformance requires no concurrent, parallel, or incremental collector; a parallel implementation should nevertheless measure and account for this cost (§34.4).

Runtime structures are roots, and their retention lengthens every pause:

- records of accepted obligations (§27.6.2), including accepted actor messages (§15.10);
- grant, lease, footprint, and endpoint state (§§4.15–4.23);
- transaction logs, checkpoints, read records, and witnesses (§§16.7, 17);
- deferred references and speculative state (Part VI).

An implementation should keep their contribution proportional to live obligations rather than to declared capacities or past peaks: a released record, a settled lease, a discarded attempt’s log, or evidence no longer required should not be traced.

Witness retention follows the obligations it justifies. An outer transaction family retains its children’s evidence until its publication or abort (§16.7.13), so a long transaction with many children keeps that evidence reachable for its whole duration.

Bounded admission capacities (§27.6.2, §15.10) bound these roots as well as the obligations they record.

---

## 30. External effects and effect declarations

### 30.1 Effect categories

The runtime distinguishes at least:

- pure computation;
- immutable reads;
- managed reads and writes;
- logical-process state;
- authority operations;
- suspension;
- independent creation;
- external effects;
- reflective modification;
- diagnostics.

A method may have a checked effect summary.

Summaries may be established by trusted primitives, verified analysis, or runtime guards.

Unverified annotations do not authorize unsafe execution.

### 30.2 Uncertainty

Unknown effects require a safe choice:

- tracking;
- a barrier;
- sequential execution;
- or rejection in a restricted domain.

### 30.3 Specialized interfaces

Transactional buffering, external randomness, resource acquisition, and native calls require explicit contracts defining:

- visibility;
- return values;
- failure;
- repetition;
- cancellation;
- transaction compatibility;
- replay compatibility where offered.

Placing an operation inside a future does not make it transactional or replayable.

### 30.4 Randomness

A process-local pseudorandom generator may be ordinary transactional state.

External entropy is an external-effect interface.

These are distinct protocols.

---

## 31. Diagnostics and debugging

Implementation diagnostics may expose:

- physical workers;
- attempts and retries;
- conflict metadata;
- queue state;
- speculative depth;
- validation costs.

They are not ordinary logical lifecycle APIs.

The diagnostic interface must identify its observations as outside the baseline whole-execution Level 0 refinement guarantee when used by application computation.

A debugger distinguishes:

- logical stacks;
- asynchronous causal descriptions;
- physical stacks;
- provisional attempts.

Editing first establishes a valid logical debugging state and invalidates affected speculation.

Debugger mutation requires its own authority and synchronization protocol.

A conforming diagnostic facility must be able to present known actor wait dependencies, including:

- the actor and active turn;
- the logical operation on which the turn waits;
- an associated request and destination actor where known;
- whether that request is queued or active;
- the fact that the waiting actor retains turn exclusion.

It must likewise present a waiting shared-storage access (§4.14.2) as a known dependency on the holders of the ordinary grants that suspend it.

Where known dependencies form a cycle, the diagnostic presentation must identify the cycle.

The runtime need not infer dependencies hidden in application logic, external services, or unsupported native operations. A diagnostic report must distinguish known edges from inferred or unknown dependencies.

Wait-chain inspection:

- is implementation diagnostics;
- does not grant access to actor-owned contents;
- does not expose resumable turn contexts;
- does not authorize a debugger to break isolation without a separate control protocol;
- does not make automatic deadlock resolution part of baseline semantics.

---

# Part VIII — Optional Replay

## 32. Replay contract

Replay is an optional capability with a versioned manifest.

A replay-capable implementation reproduces supported application-visible behavior from a compatible checkpoint.

It need not reproduce workers, timing, retries, or diagnostics.

### 32.1 Supported behavior

A baseline replay profile supports:

- transaction publication and outcomes;
- nested and closed-child relationships;
- future and task creation and observation;
- structured settlement;
- supported cancellation decisions;
- actor acceptance, ordering, transfer, and lifecycle outcomes;
- ownership synchronization;
- registered external observations.

Level 0 may be disabled during replay.

### 32.2 Shared-memory eligibility

Every conflicting cross-process managed access must be either:

1. Ordered by a supported synchronization relationship; or
2. Covered by explicit transactions whose relevant order is reproduced.

Unordered ordinary races require an additional race-recording extension.

Sequential consistency alone does not make those races baseline-replayable.

### 32.3 Cancellation

Replay reproduces cancellation observation points sufficiently to preserve effects, cleanup, and terminal outcomes.

Recording only a final cancelled flag is insufficient.

### 32.4 External adapters

A replay adapter declares:

- invocation matching;
- recorded observations;
- ordering;
- effect suppression, simulation, verification, or reissue;
- mismatch handling.

Baseline replay suppresses externally mutating effects.

### 32.5 Identity

Replay preserves observed identity relationships and observed numeric IDs and hashes.

The checkpoint includes compatible heap, code, logical state, identity domain, and adapter state.

### 32.6 Exclusions

Without additional extensions, replay excludes:

- unordered ordinary races;
- unmanaged shared memory;
- unsupported external effects;
- diagnostics;
- debugger mutation;
- reflective code changes;
- application-visible GC-timing, weak-reference, and finalization observations.

### 32.7 Failure

Known unsupported operations stop recording or mark the trace outside guarantee.

Replay divergence signals an error. The runtime must not silently substitute live nondeterministic execution.

---

# Part IX — Corpus and Implementation Requirements

## 33. Standard corpus

The standard corpus is designed for these semantics rather than inherited unchanged from another Smalltalk.

### 33.1 Required distinctions

The corpus must distinguish:

- immutable strings and byte sequences from mutable builders;
- immutable collections from owned and shared mutable collections;
- ordinary futures from exclusive result transfer;
- independent tasks from structured tasks;
- external entropy from transactional generators;
- ordinary exceptions from safe boundary descriptions;
- actor references from actor-storage access;
- logical lifecycle APIs from diagnostics.
- immutable bindings versus immutable values;
- ordinary captured cells versus explicit snapshot captures;
- closure invocation versus closure passage as data;
- ordinary collection results versus transfer-result collection handoff.
- borrowing existing storage versus authority to allocate destination-owned storage;
- child-private allocation versus delegated allocation;
- control-delivering observation versus terminal-outcome-as-data observation;
- waiting within an actor turn versus ending a turn and sending a later continuation message;
- ordinary value-method editing versus descriptor-changing evolution.
- ordinary blocks versus safe-callable handles;
- immutable callable templates versus invocation-private mutable capture cells;
- callable shareability versus execution purity;
- default allocation leases versus explicit allocation requests, private allocation, and nondelegable leases;
- destination ownership versus temporary descendant access authority;
- typed reconstructed exceptions versus descriptive failure records;
- exception behavior replacement versus escape-schema evolution.


### 33.2 Collection contracts

Each collection operation declares:

- enumeration and ordering;
- mutation restrictions;
- callback invocation structure;
- ownership requirements;
- result ownership;
- failure and cancellation;
- transaction behavior.

### 33.3 Exceptions

Built-in exceptions should provide trusted escape schemas.

The baseline corpus provides the declarative application exception-schema mechanism in §19.11.

A custom exception lacking a supported schema remains usable within its domain, but may be converted to a safe boundary failure when it crosses a restricted boundary.

The corpus must document:

- supported payload kinds;
- typed and descriptive delivery;
- explicit omission defaults;
- boundary-relative surviving references;
- reporting bounds;
- schema evolution;
- non-resumability after reconstruction.

No corpus convenience may install arbitrary application serialization callbacks as trusted escape behavior.

### 33.4 Native and resource APIs

The corpus must not conceal unmanaged effects behind apparently pure protocols.

Resource ownership, closure, cancellation, transaction compatibility, and replay behavior must be explicit.

## 33.5 Transfer-result construction

The corpus provides an ergonomic helper equivalent to:

```smalltalk
TransferResult build: [
    Widget new initializeFrom: item
]
```

The helper:

1. Creates a fresh explicit owned region.
2. Executes the construction block locally, under that region’s allocation domain.
3. Restores the preceding allocation domain on every exit.
4. On successful construction, defines a sealed transfer unit over the region.
5. Returns a transfer-result descriptor whose root is the construction result.

The construction block is an ordinary local invocation, not a new logical process.

The helper does not publish or transfer ownership. The enclosing future, task, actor request, or collection performs publication through its transfer-result contract.

All allocations made under the selected allocation domain belong to the unit, not merely objects reachable from the returned root.

Construction failure does not roll back ordinary mutations or silently transfer the partially constructed region.

The helper is forbidden inside transactions in the minimum protocol.

### 33.6 — Required programming-model documentation

The corpus must document, with executable examples:

1. Why storing a child-private allocation into a borrowed parent structure may fail.
2. How an explicit allocation lease permits ordinary graph growth.
3. Why ordinary child failure does not undo an inserted node.
4. How the corresponding transactional operation rolls back.
5. How `awaitOutcome` handles producer cancellation as data while preserving observer cancellation.
6. An actor wait cycle and at least one non-reentrant asynchronous composition avoiding it.
7. A value-version workflow that constructs replacements without changing existing values.

These examples must use the same capture, ownership, cancellation, and reflection rules as application code.

The corpus must additionally document, with executable examples:

8. Passing a safe callable as captured data to a parallel collection callback.
9. Rejection of an ordinary captured block despite snapshot capture of its binding.
10. Independent invocation-private cells initialized from one safe-callable template.
11. Shared callable state expressed through an explicit shared capability.
12. Recursive graph construction through descendant allocation leases.
13. *Withdrawn (revision of 2026-10-19): allocation redelegation has no depth bound.*
14. Ordinary recursive-construction failure preserving partial progress.
15. Transactional recursive-construction failure discarding the corresponding allocation graph.
16. A domain-specific exception retaining its class and supported payload through typed reconstruction.
17. Explicit omission of a working object without retaining a hidden reference.
18. Rejection of a discarded identity embedded inside an otherwise valid value payload.
19. Descriptive conversion retaining a domain tag without pretending to preserve the original exception.
20. Nontransactional Level 0 suffix recovery after an ordinary effect has become irreversible.  
21. Observation-handle sharing without delegation of cancellation authority.  
22. Explicit cancellation-capability delegation.  
23. Partitioned initialization of an ancestor-created indexed object through temporary fresh-storage footprints.  
24. A later transactional candidate failure delayed by predecessor validation.  
25. Ordered aggregation with schedule-dependent failure membership.  
26. The transaction-order/access-authority counterexample in §20.13.  
27. *Withdrawn (revision of 2026-10-19): allocation redelegation has no depth bound.*  
28. *Withdrawn (revision of 2026-10-19): allocation redelegation has no depth bound.*  
29. Minimal safe failure delivery and authority return under allocator exhaustion.  
30. Graph growth under a structured child’s default allocation lease, without an allocation plan.

## 34. Implementation sequence

A practical sequence is:

1. **Executable reference core**  
   Objects, values, processes, exceptions, contexts, and checked authority.

2. **Explicit independent concurrency**  
   Futures, tasks, result sharing and transfer, cancellation, and scheduler service.

3. **Actors**  
   Protected actor regions, acceptance, ordering, requests, and lifecycle.

4. **Structured execution**  
   Task scopes, collections, borrowing, settlement, and reduction contracts.

5. **Transactions**  
   Strong isolation, tentative consistency, execution-state rollback, and failure export.

6. **Closed parallel transactions**  
   Ordered child acceptance, failure dependencies, and parent recovery.

7. **Restricted Level 0**  
   Pure or otherwise readily validated computations and deferred references.

8. **Broader Level 0**  
   Mutable continuations, conditional predecessor views, adaptive tracking, and effective fallback.

9. **Optional extensions**  
   Replay, broader native integration, advanced reflection, and additional transactional protocols.

Each stage is usable without later optimizations.

Ownership enforcement is a prerequisite, not a late optimization.

### 34.1 Restricted actor stages

A restricted actor implementation may initially admit only deeply shareable values and actor references.

It must still enforce actor-private isolation through retained aliases, captures, reflection, and native interfaces.

Restricting message payloads alone is insufficient.

### 34.2 Reference interpreter

An implementation effort should maintain a simple reference executor with:

- Level 0 disabled;
- explicit logical contexts;
- checked authority;
- exact boundary behavior;
- transaction serialization where useful.

This executor is an implementation-validation aid, not an alternative semantic contract.

### 34.3 Required interaction tests

Conformance testing must cover combinations, including:

- ordinary mutation followed by exception;
- transactional lexical mutation followed by abort;
- stale candidate child failure;
- parent recovery after mixed child outcomes;
- inline callbacks with distinct process identity;
- owned mutable future results;
- actor waits with active-turn exclusion;
- hashes observed before publication;
- cancellation during retry;
- reflection across rollback;
- transfer races with acceptance and termination;
- mandatory settlement under cancellation.
- region creation cancelled before and after acceptance;
- allocation-domain restoration on exception, cancellation, and transaction retry;
- all-or-none registration of disjoint ranges;
- stale range descriptors after structural mutation;
- shared writes rejecting owned references before mutation;
- read-only shared capabilities distinguished from read-only borrows;
- exclusive borrowing revoking access through retained aliases;
- read-only borrowing preventing mutation through every shared alias;
- borrow establishment failing without partially accepting a child;
- lease return under cancellation and cleanup failure;
- disjoint-plan rejection before any callback executes;
- sequential lending with no overlap between grants;
- transaction retry settling children before restoring borrowed authority;
- transfer validation after mutation of a previously defined unit;
- resource failure before escrow publication;
- cancellation before and after claim acceptance;
- repeated claim rejection;
- claim racing with abandonment;
- recipient termination while a producer is pending;
- late producer completion after endpoint abandonment;
- managed discard without authority revival through retained aliases.
- process-owned `self` rejected at independent closure acceptance;
- unused source receivers not implicitly imported;
- mutable capture rejected without an explicit policy;
- snapshot assignment isolated from the source cell;
- snapshotting an owned reference not granting referent authority;
- common collection snapshots with distinct callback-private cells;
- borrowed lexical cells distinguished from borrowed referents;
- reflection unable to recover omitted source bindings;
- cross-process non-local return after successful capture import;
- transactional retry discarding imported environments;
- transfer-result collection success with ordered ownership handoff;
- mixed callback outcomes discarding unclaimed successful units;
- cancellation immediately before and after collection handoff.
- independently declared value classes with identical fields remaining unequal;
- equal declarative values producing equal hashes without invoking application methods;
- mutable identity contents not changing an enclosing value’s equality or hash;
- replacement of accessors, factories, or printers leaving semantic keys unchanged;
- rejection of attempts to replace protected value equality or hashing;
- rejection of descriptor or representation changes affecting existing values;
- construction rejecting unfinished components, direct value cycles, and invalid declared constraints;
- privileged numeric representations agreeing across three or more representations;
- failure export preserving non-key representation fields;
- failure export rejecting an embedded discarded identity despite valid value equality;
- reconstruction invoking no application constructor or serializer.
- a summary recorded before a dependent read, then contradicted by the actual predecessor;
- rejection of mixed-version observations lacking one coherent base view;
- validation of reads satisfied by a failed child’s own discarded writes;
- retention of failure-payload dependencies after child rollback;
- invalidation of parent recovery writes when their supporting child failure becomes invalid;
- invalidation of later child outcomes dependent on an invalidated earlier outcome;
- disappearance of stale candidate failure without aggregation or sibling cancellation;
- removal of attempt-local derived cancellation on retry while preserving external cancellation requests;
- joint validation of successful contributions, retained failures, and parent recovery at outer publication;
- an exception escaping `atomicNested:` discarding the child’s writes, execution-state changes, and allocations while a parent handler recovers and the outer transaction commits;
- the same scenario with a flattened inner `atomic:` committing the handled inner block’s preceding writes;
- a successful `atomicNested:` child remaining unpublished until the outer commit, and discarded by the outer attempt’s abort;
- resumption of a reconstructed failure across an `atomicNested:` boundary signaling `TransactionBoundaryError`;
- `atomicNested:` outside a transaction behaving as `atomic:`.
- cross-class value equality (`1 = 1/1`) with class-sensitive and reflective operations (non-substitution);
- NaN reflexivity of `=` and hash consistency for `-0.0`/`0.0`;
- representation identity of values: `1 == 1.0` and `0.0 == -0.0` false, separately constructed values with identical representations `==`, and a value `==` to its transferred or reconstructed copy;
- the total numeric order: exact comparison of fractions and floating-point values, infinities against integers beyond the floating-point range, NaN above every number, and `max:` and `min:` consistent with it;
- scaled decimals equal to the integers, fractions, and floating-point values of the same exact value whatever their scale (`0s2 = 0`, `1.5s1 = (3/2)`, `1.5s1 = 1.5`, `1.5s1 = 1.50s2`), while `1.5s1 == (3/2)` is false and `1.5s1 printString` is `'1.5s1'`;
- equal numbers of all four kinds hashing alike, so that a hashed collection given `0`, `0s2`, and `0.0` holds one member;
- scaled decimals in the total numeric order against integers, fractions, floating-point values, the infinities, and NaN, exactly one of `a < b`, `a = b`, and `b < a` holding across kinds;
- identity hash observed inside a speculative attempt, then validated at acceptance;
- borrow revocation racing an in-flight speculative access;
- observing a cancelled future; observing a scope handle before `join`;
- nested parallel collections inside a transaction (once §3.1 item 3 is resolved);
- cancellation delivered during transaction retry, with `ensure:` blocks (pinning the §16.5 asymmetry);
- `ensure:` signaling during final-abort unwinding;
- a `Warning` or `Notification` that no handler within a transaction accepts running its default action within the transaction, which continues, without reaching a handler outside it;
- a `Warning` forwarded by a handler within a transaction aborting the transaction and reaching an outside handler as a non-resumable reconstruction;
- actor termination with pending transfers and children holding borrows of actor storage;
- transactional captured cell written by another process between snapshot and abort (§17.2's no-physical-snapshot rule);
- replay divergence handling and cancellation-observation-point fidelity

Full baseline conformance should explicitly include §6.8, §11.9, and the required corpus helper.

Required interaction tests additionally include:

- a collection callback observing an already-cancelled future, with no enclosing cancellation request;
- cancellation-only `parallelCollect:` delivering cancellation without returning a partial collection;
- cancellation-only `parallelDo:` not reporting success;
- cancellation of a required reduction node without substituting an identity or operand;
- established child failure taking precedence over enclosing cancellation;
- failure arising during cancellation settlement taking precedence over cancellation-only completion;
- caught explicit scope-join failure not being reported again at implicit exit;
- repeated explicit joins re-observing the cached settlement outcome;
- a new body failure after a caught join failure without duplicate child-failure entries;
- unauthorized scope operations by a child failing before observation or effect;
- cancellation-only transfer collection settlement discarding unclaimed successful units;
- provisional transactional cancellation producing no established sibling-cancellation effect;
- empty structured operations distinguishing pending requests from accepted cancellation;
- a child’s result observed before `join` once that child has settled, while its siblings still run, with the scope remaining open to further forks;
- a result request waiting for an unsettled child, with owner cancellation accepted during the wait settling the scope before delivery;
- a later sibling failure failing the scope after an earlier child’s result was observed, without undoing what the owner did with that result.

Conformance testing must additionally cover:

- a transaction-local read-only borrow delaying an ordinary shared write without producing `OwnershipError`;
- the same scenario followed by transaction retry;
- the same scenario followed by final transaction abort;
- a delayed write proceeding only after borrowers and authorized descendants can no longer access the returned grant;
- an external borrow-establishment operation coordinating rather than receiving `BorrowConflict` solely because of a transaction-local grant;
- an independent ordinary grant still producing the specified authority or borrow-conflict error;
- a write through a read-only shared reference still failing despite concurrent transaction-local borrowing;
- cancellation of an operation suspended by a transaction-local grant leaving that operation unperformed;
- revalidation detecting an independent authority change after transparent suspension;
- repeated transaction-local reacquisition not permanently starving an eligible external access;
- internal conflict recovery producing no application exception, cancellation, or conflict callback in another execution;
- diagnostic grant observations remaining distinct from ordinary authority inspection;
- an ordinary access suspended by an ordinary grant signaling `AccessSuspended`, distinguishable from missing authority and received by an `OwnershipError` handler;
- a waiting shared-storage write suspended by an ordinary read-only borrow proceeding, revalidated, once the borrow returns, waiting writes proceeding in the order they began waiting;
- a waiting access whose suspending grant is held by the waiting execution or one of its structured ancestors signaling `AccessSuspended` at once;
- cancellation of a waiting access leaving the slot unchanged and the suspending grant unaffected;
- an ordinary object allocated in a shared region read and written through its methods by several processes, each slot access linearizable;
- a store of an exclusively owned reference into an object of a shared region failing with `BoundaryViolation` before changing the slot;
- a read-only borrow of a shared region suspending writes to its objects through every alias while reads proceed;
- a compound update of objects of a shared region atomic inside a transaction and never partially observed by ordinary readers;
- allocation into a shared region by a process holding only the region capability, without conversion of any existing object.

### Delegated allocation

- borrowing a slot without allocation delegation rejecting insertion of a child-private object;
- delegated allocation preserving destination ownership and stable object identity;
- synchronous constructor calls inheriting the selected allocation domain;
- allocations outside an explicit lease binding following the child’s default allocation lease;
- constructor attempts to retain child-private references being rejected before the invalid store;
- allocation-lease establishment failing without partially accepting children or borrows;
- fresh-storage exclusions remaining effective through retained aliases;
- disjoint children receiving distinct fresh-storage footprints;
- whole-region and read-only grants correctly constraining growth;
- ordinary failure preserving already completed graph mutations;
- child transaction failure discarding delegated allocations and installed references;
- failure export rejecting references to discarded delegated allocations;
- cancellation returning allocation authority only after settlement;
- transaction-local allocation conflicts receiving transparent external coordination;
- a structured child’s default allocations belonging to the invoking execution’s selected allocation domain from allocation onward;
- the invoking execution reaching a child’s surviving default allocations, as results or through installed references, only after the child’s settlement;
- private allocation keeping a child’s allocations in its own process-owned region;
- children accepted while a nondelegable lease is selected receiving private allocation;
- a block created under a default allocation lease giving another process no authority over its mutable cells.

### Outcome observation

- `awaitOutcome` returning cancellation data without cancelling the observer;
- producer failure returning a safe description without invoking observer failure handlers;
- observer cancellation interrupting a pending outcome wait;
- cancelling an outcome wait not cancelling the producer;
- repeated observations preserving result identity relationships;
- transactional rejection even for an already-terminal producer;
- no implicit claim of transfer-result storage;
- `value`, `join`, and a transfer claim on a cancelled independent producer signaling the cancelled-producer condition, which a handler may handle and which otherwise fails the observer without cancelling it or its own observers;
- cancellation directed at an observer, pending when it observes a cancelled producer, being delivered as the observer’s own cancellation.

### Actors

- a waiting turn continuing to exclude later turns;
- helping and inlining not introducing reentrancy;
- later-message continuations receiving fresh process and handler state;
- independent coordinators receiving no actor-exclusive authority;
- known actor wait cycles being presented by diagnostics;
- completion-message handling revalidating actor state after intervening turns.

### Value evolution

- descriptor-changing edits being rejected or routed to explicit new-version creation;
- old values retaining their original class, equality domain, representation, and hash;
- class-name rebinding not rewriting existing values;
- migration preserving enclosing identity objects;
- ordinary migration failure allowing ordinary partial progress;
- transactional replacement rolling back managed-state changes;
- container migration explicitly handling key collisions and changed domains;
- old descriptors remaining available while required for reflection or reconstruction.

### Required illustrative outcome

For the scenario:

```text
A:
    starts a transaction
    establishes a transaction-local read-only borrow of shared storage
    later retries or aborts

B:
    attempts an otherwise authorized ordinary write to that storage
```

the required behavior is:

1. B’s write does not access the borrowed storage while the grant remains active.
2. B does not receive `OwnershipError` solely because of A’s transaction-local grant.
3. The runtime coordinates by waiting, internal recovery, or an equivalent mechanism.
4. A’s retry or abort settles affected borrowers before restoring access.
5. B subsequently performs its write, accepts cancellation, or encounters an independently justified failure.

B may observe elapsed time or a different permitted interleaving. It cannot record an ordinary ownership failure whose sole cause was A’s discarded transaction-local grant.

Required interaction tests additionally include further:

- whole-candidate validation followed by interference before suffix publication;
- recovery preserving an already published ordinary prefix;
- an already established read remaining valid despite a later write;
- segment-wide coordination preserving ordinary exception semantics;
- observation handles unable to cancel or change scheduling;
- copied owner-bound control handles remaining unusable by unauthorized executions;
- process identity references granting no lifecycle or context authority;
- temporary-footprint batch rejection without partial establishment;
- temporary footprints invalidated on lease return and transaction retry;
- temporary range borrows excluding the allocating builder through retained aliases;
- allocation-lease consolidation not preserving descendant temporary descriptors;
- transactional candidate failure not causing early sibling cancellation;
- aggregation order remaining stable while failure membership varies;
- every exhaustion scenario in §27.6.10.

### Safe callables

- ordinary captured blocks remaining inadmissible without explicit conversion;
- immutable bindings not bypassing callable environment validation;
- mutable captures requiring explicit snapshots;
- owned, borrowed, and actor-exclusive captures being rejected;
- safe-callable captures of shared references retaining their restrictions;
- each invocation receiving distinct private mutable capture cells;
- repeated invocation starting from the established template;
- synchronous invocation preserving the caller’s process identity;
- invocation using the caller’s dynamic bindings, handlers, and allocation domain;
- prohibited lexical non-local returns being rejected before construction acceptance;
- reflection unable to recover source cells or omitted activation contents;
- callable shareability not bypassing transaction-effect restrictions;
- transactional construction being discarded on retry or abort;
- failure export rejecting a callable handle allocated in the aborted scope;
- invocation results undergoing their own later boundary validation.

### Recursive allocation delegation

- nondelegable leases rejecting descendant requests before acceptance;
- children accepted while a lease is selected receiving default allocation leases beneath it;
- copied source leases remaining unusable by descendants;
- compound acceptance failure establishing no partial descendant authority;
- descendants receiving no access to ancestor fresh storage without a separate grant;
- siblings remaining excluded from one another’s fresh footprints;
- descendant return consolidating authority without changing ownership or identity;
- the destination owner remaining excluded until outermost return;
- parent result consumption waiting for settlement and outcome establishment;
- ordinary descendant failure preserving valid partial mutations;
- transactional descendant failure discarding its allocations and accepted descendant contributions;
- parent retry discarding the tentative recursive graph;
- cancellation settling the entire lease tree before restoring owner access;
- quota accounting not being multiplied by redelegation;
- whole-region grants and sealing restrictions remaining effective.

### Declarative exception schemas

- independently declared tags remaining distinct despite matching names;
- subclass instances not implicitly using a superclass schema;
- extraction invoking no application accessor, printer, serializer, equality, or hash method;
- typed reconstruction invoking no application constructor;
- class-based handling recognizing a valid typed reconstruction;
- omission defaults being explicit and omitted references not being retained;
- complete value representations, including non-key fields, surviving supported encoding;
- embedded discarded identities causing safe export failure;
- surviving references being validated relative to each receiving boundary;
- descriptive conversions being marked and not presented as original exception instances;
- bounded causal encoding handling truncation and cycles safely;
- reporting exhaustion preserving rollback and settlement;
- reconstructed exceptions having fresh identity and no resumption authority;
- schema-changing edits being rejected or routed to a new class and descriptor;
- transaction-forbidden schema establishment being rejected before effect;
- repeated outcome observations exposing safe records rather than producer exceptions.

### 34.4 Performance validation

Implementations should measure separately:

- explicit scheduling overhead;
- context establishment;
- ownership checks;
- transaction tracking, separately for rollback coverage of owner-only storage and for conflict detection on shared storage (§3.4.1);
- speculative bookkeeping;
- conflict recovery;
- fallback progress;
- result and failure publication;
- garbage collection: pause length against live heap, root set, and worker count, and collection frequency against the aggregate allocation rate (§29.1).

No conformance requirement promises that Level 0 improves performance.

---

# Part X — Guarantees and Limits

## 35. Required guarantees

A full baseline implementation provides:

1. Stable identity for identity objects.
2. Immutable, stable value equality and hashing.
3. Defined value construction and embedded-reference behavior.
4. Sequentially consistent managed storage.
5. Strong transaction isolation and coherent tentative execution.
6. Logical processes independent of workers and chunks.
7. Explicit child-context initialization.
8. Runtime-enforced ownership and authority.
9. Defined transfer, borrowing, and shared-region protocols.
10. Explicit independent and structured concurrency.
11. Settlement before structured lifetime ends.
12. Defined cancellation and terminal-outcome arbitration.
13. Non-reentrant actor turns.
14. Atomic mailbox acceptance and ownership transfer.
15. Transaction rollback covering execution state.
16. Safe exception export across abort boundaries.
17. Ordered closed-child acceptance and justified failures.
18. Level 0 reference refinement for covered executions.
19. Safe conditional provisional execution.
20. Eventual Level 0 advancement and baseline scheduler service.
21. Logical reflection without access to discarded execution authority.
22. Structured allocation delegation by default, with destination ownership from allocation onward.
23. Boundary-safe terminal-outcome observation without mandatory producer-outcome control delivery.
24. Non-reentrant actor composition rules distinguishing waits from later turns.
25. Reflective distinction between value behavior editing and descriptor evolution.
26. A runtime-protected safe-callable facility with validated capture templates and synchronous caller-process invocation.
27. Allocation redelegation within structured lifetimes, with mandatory descendant settlement and unchanged destination ownership.
28. Declarative application exception escape schemas with trusted encoding, explicit omissions, bounded causal data, and safe reconstruction.
29. An irrevocable ordinary-publication prefix with valid suffix recovery and no repetition or retraction of published effects.  
30. Explicit separation of lifecycle observation, cancellation, scheduling, and identity-only authority.  
31. Lease-scoped temporary footprints for structured initialization of delegated fresh storage.  
32. Private allocation and nondelegable leases confining structured allocation authority.  
33. Capacity-accounted acceptance, mandatory settlement, and minimal safe reporting under resource exhaustion.


## 36. Non-guarantees

ManyTalk does not promise:

- parallel execution of every eligible operation;
- speedup for every program;
- deterministic explicit concurrency;
- application deadlock freedom;
- automatic proof of arbitrary algebraic assertions;
- rollback of ordinary external effects;
- automatic sharing of mutable results;
- implicit inheritance of exclusive authority;
- identical scheduling or GC timing with Level 0 enabled;
- full substitutability of futures and results;
- automatic replay of native effects or racing accesses;
- preservation of every reference-permitted interleaving;
- equality of realized trace sets across implementations;
- successful transaction commit under indefinite contention;
- immediate cancellation of noncooperating computation.
- allocation authority implied by borrowing;
- rollback of ordinary graph growth after child failure;
- implicit adoption of child-private allocations;
- automatic actor reentrancy to resolve dependency cycles;
- preservation of a turn’s dynamic context across later-message continuations;
- automatic migration of existing values after a descriptor-changing edit;
- cross-version equality merely because classes share a source-level name.
- automatic conversion or recursive cloning of ordinary closures passed as data;
- purity or deterministic behavior merely because a callable is shareable;
- preservation of mutable capture assignments between safe-callable invocations;
- allocation delegation to independent activities or beyond the enclosing structured lifetime;
- access to ancestor or sibling storage merely because allocation leases share a destination;
- preservation of an original exception’s identity, arbitrary graph, or resumable signal point across a restricted boundary;
- successful export of every runtime payload merely because its exception class has a registered schema.

ManyTalk additionally does not promise:

- that whole-candidate validation protects an ordinary suffix from later interference;
- that sharing a lifecycle observation handle shares control authority;
- that transactional outcome ordering overrides an accepted borrow plan;
- bounded fail-fast latency for ordered transactional collections;
- a deterministic failure set merely because aggregation order is defined;
- that structured allocation delegation bounds memory consumption without an explicit quota;
- that physical sequential scheduling removes required logical child processes;
- successful application cleanup allocation after runtime settlement resources have been reserved;
- complete diagnostic detail when bounded failure reporting is exhausted.
---

# Foundational Principle

> **ManyTalk executes ordinary code as logical sequential execution, exposes concurrency through explicit facilities, and permits provisional parallel work only when its accepted behavior remains justified by the reference language.**

Ownership determines who may access storage. Transactions determine which tentative changes may become visible. Structured execution determines which work must settle together. Scheduling determines where work runs. Level 0 determines which computations may be attempted early.

> **None of these mechanisms substitutes for the others.**