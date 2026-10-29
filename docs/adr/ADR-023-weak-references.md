# ADR-023: Weak references — the corpus concept first (W1), the runtime that makes it weak (W2)

Status: Proposed (2026-10-29); its ten questions are the owner's, and defaults apply until they are
decided ("Open questions" at the end). Written in a design round during milestone M8's round 1,
beside its eight slices, none of which touches weak references, after the owner's decision D44
scheduled them for M8 (roadmap D44; ADR-022 L.5 as amended). It designs the corpus concept — weak
arrays, weak identity sets, ephemerons and ephemeron-keyed identity dictionaries — with contracts
final from the first step, the collector's weak policy, ephemerons as a heap format, the weak
symbol table and the reclamation of unreachable idle actors, and it proposes the slices and their
rounds.
Date: 2026-10-29
Spec: §28.4 (instance enumeration, weak references and finalization expose no provisional or
discarded allocation; a legal reference explanation), §29 and §29.1 (one tracing domain; the
roots), §32.6 (replay excludes weak-reference observations), §1.1–1.2 and §1.4 (`==` on values is
representation identity; a value has no observable allocation identity; embedded references),
§2.1–2.2 (IDs and hashes survive relocation), §3.3–3.4.1 (shared locations; instrumentation follows
authority), §4.14 and §4.15 (shared storage; borrows), §15.7–15.8 (actor lifecycle; ownership after
termination), §16.3 and §17 (opacity; rollback coverage), §20.13 (lent storage keeps its class),
§21.6 and §22–25 (diagnostics; Level 0's guards and barriers), §30.1 (effect categories), §31, §34
(the stages); Companion §1.1, §1.2 and §1.4 (termination's cleanup; no finalizer with revived
authority); ADR-001, -002, -005, -009, -010, -011, -015, -017, -018, -019, -020, -021 and -022 with
their amendments; roadmap decisions D1–D44.

## Context

**The owner's decision (D44, 2026-10-29).** Asked whether weak references exist and are in place
where needed, the integrator reported that they exist only inside the runtime and asked whether to
schedule them. The owner answered: "Yes, please schedule weak references still for M8 (not
necessarily in round 2 - I'll leave that to you). Weak refrences may also come in two steps (full
corpus concept, but still not weak in the first step) if useful. However, we should use this
concept for corpus work where necessary or useful right now to avoid major revisions of the
corpus." So weak references ship with M8's release (0.2.0 or 0.1.1; D40, question 3), possibly in
two steps — **W1**, the full corpus concept with its classes and contracts final even where the
runtime does not clear yet, and **W2**, the runtime that makes every part of it weak —, and the
corpus adopts the concept now wherever it is necessary or useful (section E). The round placement
is the integrator's to propose (G.5).

**What exists on main (ccc8cf1), verified in the code.**

- *The heap's weak format.* `mt_core::Format::Weak`, kind 4 (`crates/mt-core/src/header.rs`,
  `Format`): "every body word is an oop that does not keep its referent alive". The collector
  (`crates/mt-heap/src/gc.rs`) records each weak object it copies (`Copier::fwd`), skips its slots
  in `scan_all`, and in `process_weak`, after the scan, stores the new address of a referent that
  was copied and `nil` for every other — a dead one, or one in a discarded chunk (forwarding word
  0) —, counted in `GcStats.weak_refs_cleared`. Every body word is weak, from `body_offset` on, so
  a weak object's named slots would be weak too. A strong reference into a discarded chunk is
  cleared as well (`fwd`, `discarded_refs_cleared`). Every collection is a full semispace copy, so
  a referent nothing reaches is cleared by the next one. Tested by
  `roots_are_rewritten_in_place_and_weak_slots_are_cleared` (`crates/mt-heap/tests/properties.rs`).
- *What the format does not know.* It clears by allocation alone: a referent of the value branch is
  cleared as an identity object is; the weak object's own tag — region 0, a shared region, tag 1 —
  plays no part; and nothing tells a transaction's attempt that a slot it read has changed.
- *The runtime's own weak structures.* `IdTable`'s keys (`crates/mt-heap/src/ids.rs`: "Keys are
  weak: the collector rewrites the key of every moved object with HAS_ID and drops the entry of a
  dead one"); `World::non_resumable` and `World::boundary_non_resumable`
  (`crates/mt-interp/src/lib.rs`), two `WeakTable`s — runtime-protected objects (`Tag::RUNTIME`) of
  class `Array` and format `Weak`, allocated outside every attempt, traced as objects and not their
  slots, compacted before they grow (slice WS-F3.6 in M4, which cut a soak's resident peak;
  ADR-018's notes of WS-F3, ADR-011's amendment).
- *Images.* `Heap::save` collects in the round it writes in ("so the image holds only live objects
  and no discarded chunk", `crates/mt-heap/src/image.rs`), so a saved weak object holds no dead
  referent; the loader accepts kind 4, which is never reference-free.
- *The corpus.* A Tonel header's `#type : #weak` reads as `InstanceShape::Weak`
  (`crates/mt-syntax/src/tonel.rs`) and lowers to `Format::Weak` (`heap_format`,
  `crates/mt-boot/src/image.rs`); `#ephemeron` reads as `InstanceShape::Ephemeron`, for which
  `heap_format` answers `None` and the lowering fails (`LowerError::UnsupportedShape`,
  `crates/mt-boot/src/lower.rs`; ADR-005's note of M1b: "`#ephemeron` has no heap format and is
  rejected until a non-moving space exists"). The Tonel reader and `ClassDefinitionReader` refuse
  both for value classes. **No corpus class declares `#weak`**, and no Smalltalk test creates a
  weak object. The run-time definition refuses both: `parse_definition` (`classDefine`,
  `crates/mt-interp/src/primitives/system.rs`) answers with the error text
  "type: one of #pointers, #variable, #variableByte or #variableWord", reported by
  `PackageManager apply:` as an `InvalidDeclaration`; `DefinedShape` has no weak variant
  (`crates/mt-interp/src/traits.rs`), and the types `PackageManager class >> definableTypesOf:`
  lists are those four (ADR-021's notes of slice A11.1, for WS-C8.2). An instance takes the
  format its class record holds and the tag of the allocating domain (`new_instance`,
  `crates/mt-interp/src/primitives/objects.rs`), so a weak class's instances would be weak in any
  region, region 0 under the boot process included.
- *The symbol table.* Special object 5, `{ SYMBOLS. SIZE }`: a sorted `Array` of Symbol values,
  searched by binary search and grown by copying under the heap's symbol lock
  (`find_symbol_bytes`, `Interpreter::intern` and `grow_symbols` in
  `crates/mt-interp/src/runtime.rs`; `mt_core::layout::symbol_table`). It holds every Symbol ever
  interned, for the session and in the image. Interning is unobservable: Symbols are values, `==`
  on values is representation identity (§1.1; ADR-001's amendment of 2026-10-19),
  `corpus/PRIMITIVES.md` says so of `stringAsSymbol`, and no corpus method enumerates or searches
  the table. The method cache is dropped at every collection and the runtime's selectors are
  traced roots (`impl Roots for Interpreter`, `crates/mt-interp/src/lib.rs`).
- *The actor table.* An `ActorRecord` (`crates/mt-ledger/src/actors.rs`) traces its `reference`,
  `name`, `behaviour`, `reporter`, `environment` and its messages (`ActorRecord::trace`), so an idle
  accepting actor lives for the session: "unreachable idle actors wait for weak references"
  (ADR-017, open question 4 and the amendment "M4 slice 0, D17"). `manytalk test` closes the idle
  actors each test leaves (`Ledger::close_idle_actors_since`; the amendment's departure, kept by
  D18), a long `serve` keeps every idle actor an evaluation spawned, and `ActorReference`'s class
  comment tells applications to close actors: "that needs weak references, which the baseline
  lacks". Every way to an actor goes through its one `ActorReference` ("every holder holds the same
  object"): an `ActorControl` holds it too (`mt_core::layout::actor_control::REFERENCE`).
- *The specification.* §28.4: "Instance enumeration, weak references, and finalization must not
  expose provisional or discarded allocations. They may require materialization and barriers.
  Collection timing is not deterministic, but application-visible observations still require a
  legal reference explanation." §32.6 excludes "application-visible GC-timing, weak-reference, and
  finalization observations" from replay. §1.2: "A value object has no observable allocation
  identity." Companion §1.4: "The runtime must not invoke arbitrary application finalizers with
  revived ownership authority merely to reclaim terminated-process storage"; §4.20.1's managed
  discard runs no finalizer either. No other passage names weak references, ephemerons or
  finalization (`grep -n -i -E 'weak|ephemeron|finaliz' spec/*.md`).
- *The familiar names* (the owner's local oracles). Pharo 12 has `WeakArray`, `WeakSet`,
  `WeakIdentitySet`, `WeakKeyDictionary` and `WeakIdentityKeyDictionary` — whose keys it holds
  through ephemerons that its finalization process mourns —, `WeakValueDictionary` and
  `FinalizationRegistry`; VisualWorks 7 has `WeakArray`, `WeakDictionary`, `Ephemeron`,
  `EphemeronDictionary` and `WeakRegistry`. Both pair weakness with finalization; ManyTalk has
  none.

**Three findings beside the integrator's.** First, the heap's `Format::Weak` serves a weak array or
set only for identity referents in private storage outside transactions. As built it clears a
value's allocation (§1.2); it would clear a slot of a weak object in region 0 or a shared region
behind the versioned-cell protocol (§3.3; ADR-019 D); and it would let an attempt see a slot it
has read change under it (§16.3), or a borrower see lent storage change that is immutable while it
is lent (ADR-020 C.1). So no corpus class may use the format before the collector applies B.2's
policy. Second, every slot of a weak object is weak, named ones included. Third,
`docs/compatibility-plan.md` has no row for dependents or weak collections (E.3 adds them).

## Decision

### A. The corpus concept (W1)

**A.1 Standard Smalltalk, no syntax** (D6). Weak references are four classes of
`Kernel-Collections` under their familiar names (D9; ADR-009 P9–P10), used with ordinary messages:
no syntax, no pragma, no selector added to `Object`.

**A.2 The classes.**

| Class | Superclass; `#type` in W1 → W2 | Holds | Protocol |
|---|---|---|---|
| `WeakArray` | `ArrayedCollection`, beside `Array`; `#variable` → `#weak` | each slot's referent weakly | `new:`, `with:`…, `withAll:`, `at:`, `at:put:`, `size` (the slots), `do:` (every slot in order, `nil` included), `copy` (a `WeakArray`); `species` `Array` |
| `WeakIdentitySet` | `Collection`; a strong shell over a `WeakArray` | each element weakly | `new`, `new:`, `withAll:`, `add:`, `remove:ifAbsent:`, `includes:`, `do:`, `size`, `isEmpty`, `removeAll`, `copy`; `species` `IdentitySet` |
| `Ephemeron` | `IdentityObject`; named `key` and `value`; `#normal` → `#ephemeron` | `value` only while `key` is reached from elsewhere; both cleared together | `Ephemeron key:value:`, `key`, `value`, `value:`, `isCleared` |
| `WeakIdentityKeyDictionary` | `Collection`; a strong shell over an `Array` of `Ephemeron`s | each key weakly, its value while the key lives | `new`, `new:`, `at:`, `at:put:`, `at:ifAbsent:`, `at:ifAbsentPut:`, `at:ifPresent:`, `removeKey:`, `removeKey:ifAbsent:`, `includesKey:`, `keysAndValuesDo:`, `keysDo:`, `valuesDo:`, `do:` (the values), `keys`, `values`, `associations`, `size`, `isEmpty`, `copy`; `species` `IdentityDictionary` |

Names: `WeakArray` is both oracles'; `WeakIdentitySet` and `WeakIdentityKeyDictionary` are Pharo's,
whose dictionary is ephemeron-backed as this one is; `Ephemeron` is VisualWorks' and the
literature's (Hayes, OOPSLA 1997). Identity only: weakness is about an allocation's lifetime, which
only identity objects have (§1.2); a weak table keyed by `=` would hash identity objects by a
`hash` their class may compute from mutable state, and it would hold every value strongly anyway
(A.3). An `Ephemeron` is no `Association`, which is a value class (ADR-009 P2): an ephemeron is an
identity object the collector writes. A single weak cell gets no class: `WeakArray with: anObject`
and `first` are its standard form. The equality-keyed variants (`WeakSet`, `WeakKeyDictionary`),
the weak-valued ones (`WeakValueDictionary`, `WeakIdentityValueDictionary`),
`WeakOrderedCollection` and the finalization classes stay out of the kernel (E.3).

**A.3 Entries.**

- Compared by `==` and placed by `identityHash`, which is definitive from allocation and survives
  every relocation (§2.2; ADR-001), so no weak table rehashes after a collection.
- `nil` is never an element or a key: `add: nil`, `at: nil put:` and `Ephemeron key: nil value:`
  fail as `Set >> add:` does ("nil cannot be an element"), so an ephemeron `isCleared` exactly
  when its key is `nil`. A `WeakArray` slot may hold `nil`, and a cleared slot reads like one
  written `nil` (an array has positions, not a history).
- **Values are held strongly**, by every class and in both steps: an immediate, `nil`, `true`,
  `false`, a String, a Symbol, any completed value. A value has no allocation lifetime to end
  (§1.2), and because `==` on values is representation identity, clearing one allocation while an
  identical value lives would expose allocation identity — as would clearing a value the runtime
  copied (§1.2: "A value and any copy the runtime makes of it, for transfer, failure export, image
  save and restore, or physical coalescing, are `==`"). A value keeps the identity objects it
  embeds (§1.4): a weak structure is keyed by the identity object itself, not by a value naming
  it. An ephemeron whose key is a value is never cleared. (Refusing values instead: question 2.)
- Every identity object is held weakly, whatever its region or kind: a process's or an actor's
  object, a region-0 object, a protocol object such as an `ActorReference` or a `SharedReference`.

**A.4 The contract**, final from W1 on and stated by the class comments:

1. An entry whose object something else reaches is never lost: membership, a key's value and a
   slot's referent change only by the program's own stores while anything outside the weak
   structure reaches the object — a temporary, a field, a frame of any process, a message, a
   queue, an undo log.
2. An entry nothing else reaches may vanish at any collection, and any allocation may start one,
   without a message to the structure: the slot reads `nil`, the set no longer includes the
   element, the dictionary no longer includes the key and has released its value. A vanished entry
   never returns.
3. `do:` supplies each live entry once (a `WeakArray`: every slot), the block's argument holding it
   for that evaluation. `size` and `isEmpty` count the live entries when they are asked — for the
   set and the dictionary by a pass over the slots, O(capacity) —, and a later collection may lower
   them.
4. Derived collections are strong snapshots: `collect:`, `select:` and `reject:` answer the species
   (`Array`, `IdentitySet`, `IdentityDictionary`), and `keys`, `values`, `associations`, `asArray`
   and `asIdentitySet` are strong; only `copy` answers the receiver's class, weak like it.
5. Nothing is finalized: no message is sent to or about an object when it vanishes (Companion §1.4;
   §4.20.1). An object that owns an external resource is closed by its own lifecycle protocol
   (`ensure:`, an explicit `close`).
6. A weak structure holds strongly — in both steps — where a clear would be a write that a reader
   does not expect: in shared storage (C.2), in a region some borrow or grant lends, and while its
   owner is inside a transaction (C.3).
7. Effects (§30.1; ADR-009 P8): `at:`, `includes:`, `do:` and the dictionary's reads are managed
   reads of owned storage, never pure or immutable reads, so no restricted Level 0 attempt reads a
   weak structure (C.4).

**A.5 The Iterable tier.** ADR-010 Decision 2's table gains a row:

| Receiver | Effect of `do:` (§30.1) | Repeatable |
|---|---|---|
| weak collection (`WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary`) | immutable read of the receiver | for the entries something else holds; an entry nothing else holds may be gone at the next enumeration |

The three are `Collection`s (`isCollection` true); `IterableContractTest`'s fixtures for them hold
their elements, so they run as fixtures of the second tier (`fixtureKind` `#collection`).

**A.6 The two shapes.**

- `#weak`: an identity class with an indexed part and no named instance variable, its own or
  inherited. Every slot of a weak object is weak (`process_weak`), so a named one would be weak
  without saying so; the shells of A.2 keep their strong state in ordinary instance variables.
- `#ephemeron`: an identity class with named instance variables only, at least one; the first is
  the key and every other is the value part (`Ephemeron`'s `key` and `value`; a subclass may add
  value slots).
- Both are refused for value classes, as today. The boot planner, the Tonel reader,
  `ClassDefinitionReader` and the run-time definition — `classDefine`, with
  `PackageManager class >> definableTypesOf:` and `shapeOfType:` — admit them together with the
  collector's policy, in W2.1: a run-time `#weak` class before it would be cleared by today's
  rules. In W1, `WeakArray` declares `#variable` and `Ephemeron` the default normal shape.

**A.7 Representation** (the slice refines it). The set keeps open addressing over a `WeakArray`
whose empty slots hold a private marker, an object no element can be, and in which `nil` is a
tombstone — an element removed or cleared: a probe passes tombstones and stops at the marker, an
insertion reuses the first tombstone it passed, and `tally`, an upper bound (insertions less
removals), drives the growth, whose rehash drops the tombstones. The dictionary does the same over
a strong `Array` whose slots hold the marker, `nil` or an `Ephemeron`, a cleared `Ephemeron` being
a tombstone. W1's tests make tombstones of both kinds by simulated clears — `at:put: nil` on the
set's `WeakArray`, `instVarAt:put:` on an `Ephemeron`'s key and value — so that the paths W2
exercises are tested before W2 exists.

### B. The two steps

**B.1 W1 holds every entry strongly.** W1 builds A whole: the four classes with their final class
comments and protocols, their tests, the rule for corpus work (E.2), the compatibility rows (E.3)
and ADR-010's row, and no Rust. `WeakArray` is an ordinary pointer object and `Ephemeron` an
ordinary pair, so nothing is cleared yet — the owner's "still not weak in the first step". Code
written against W1 relies on A.4 alone and needs no change at W2, whose only edit to these classes
is their two `#type` lines. The array and the set are not weak in W1 through the existing format
because `Format::Weak` needs B.2's policy first, which is collector work of W2.1's size; making
them weak in W1 would move it into round 2's first slice (question 1).

**B.2 W2 makes every part weak**, in two slices (G):

- **The collector's weak policy** (W2.1). What a weak or ephemeron object's referents get is
  decided at each collection by that object's own H1 tag:

| The weak object's tag | Treatment |
|---|---|
| 0, runtime-protected | allocation-weak: every referent nothing else reaches is cleared, values included — the runtime's own tables, whose entries nothing application-visible compares (the non-resumable records; D.3's symbol table) |
| 1 | strong (it does not occur: no operation makes a weak object read-only — `asReadOnlyCopy` is `Array`'s and answers an `Array`) |
| 2 (region 0) or a shared region's | strong (C.2) |
| a private region's — a process's, an actor's, a lease's fresh storage | application-weak: an identity referent nothing else reaches is cleared, a value referent kept — unless, at the stop, the region's owning domain is inside a transaction attempt or a live borrow or grant lends the region, which makes it strong for that collection (C.3) |

- **Ephemerons** (W2.1): a heap format, the collector's fixpoint (D.1), runtime layout version 10
  (D.2).
- **The weak symbol table** (W2.2, D.3).
- **The reclamation of unreachable idle actors** (W2.2, D.4).
- Diagnostics and images (D.5, D.6), and the run-time definition of both shapes (A.6).

**B.3 What each step promises.** W1 promises A.4, whose item 2 ("may vanish") never happens. W2
adds the clearing: every collection is full, and each one clears an entry of an application-weak
structure whose object nothing else reaches, and an ephemeron whose key nothing reaches but its
own value part — or the value parts of other such ephemerons —, key and value together. After
`RuntimeDiagnostics collectGarbage` both are gone, which a test may assert (C.5).

**B.4 If W2 misses 0.2**, 0.2 ships W1, and its staged-conformance statement says that weak
collections hold their entries strongly (E.4; question 8).

### C. The rules

**C.1 Ownership and authority.** A weak or ephemeron object is an ordinary identity object of the
region it is allocated in. Its slots are read and written through the one barrier (ADR-002), which
tests the H1 tag and never the format, and a weak slot carries an identity reference, which grants
no access to its referent (§1.4). It lives where its creator allocates — a process's or an actor's
regions, a lease's fresh storage, region 0 under the boot process, a shared region under
`allocateDuring:` —, and it crosses a boundary as any process-owned object does: refused for
sharing, carried in a transfer unit, its slots visited as references by the boundary walk
(`Format::holds_oops`, `crates/mt-authority/src/boundary.rs`). A terminated process's weak objects
are as inaccessible as its other storage (Companion §1.2).

**C.2 Shared storage holds strongly.** A weak or ephemeron object in region 0 or in a shared region
is traced as a pointer object. A shared location's readers validate against its orec — the striped
table keyed by identity hash and slot, or a `var` binding's inline orec (ADR-019 D.1, D.3) —, and a
clear is a write no orec records: a transaction that read the slot would commit on a value the
location no longer holds. A weak shared structure would need the collector to bump the orecs of
the slots it clears at the stop, a later extension with a record of its own (question 4). A
`SharedStorage` cell never holds a process-owned weak object (boundary validation, ADR-011 E.3).

**C.3 Transactions and lent storage.**

- Owner-only storage has rollback coverage and no read validation inside an attempt (§3.4.1;
  ADR-019 C.2). A weak slot written in an attempt is undo-logged as any owned slot, and the log, a
  root (ADR-019 M), holds the old referent, so an abort or a retry restores it.
- Because owned reads are not recorded, a clear between two reads of one slot within an attempt
  would show the attempt a state that no serialization explains (§16.3); and a clear in lent
  storage would change what its borrowers read without validation, a read-only lend being
  immutable while it lasts (ADR-020 C.1; §20.13). The policy therefore holds strongly, for that
  collection, every weak structure of a region (a) whose owning domain is inside a transaction
  attempt at the stop, or (b) that a live borrow or grant lends (ADR-018 B; ADR-020 I's
  transaction-local grants). Case (a) covers a process inside an attempt and an actor whose turn's
  process is inside one — and with them the parent of a closed-child family, which waits in its
  operation's join inside its transaction, and each member's own allocations. Case (b) covers the
  footprints the parent lends its members, and a child that runs its own transaction over a
  read-only borrow. Both sets are computed once per collection, from the processes inside attempts
  and the authority tables' live grants; no access path changes. (Pinning what an attempt reads
  instead: question 5.)
- §28.4's first sentence holds by construction. A discarded allocation is never exposed: every
  reference into a discarded chunk is cleared, weak or strong (`fwd`, `process_weak`). A
  provisional one never reaches another execution through a weak slot: owned storage is its
  owner's, and an attempt's writes to shared storage wait in its redo buffer until the commit
  (ADR-019 C.3, D.4).

**C.4 Level 0** (ADR-022 B, C.4, E). No new guard. A weak or ephemeron object is never tag 1, so the
`Speculative` mode's guard (`AccessMode::GUARDED`, `ModeFault::Guard`) drops an attempt that
touches one it did not allocate, and the candidacy summary never takes such an access for pure or
immutable-read; the continuation needs no barrier for weak reads, a drop rewinding to the send
(ADR-022 C.7). A weak object the attempt allocated is its own, and a collection that clears one of
its slots during the attempt is one an inline execution of the send could have met. No Level 0
attempt runs inside a transaction (ADR-022 C.9), and borrowed storage is out (D40, question 11).

**C.5 The reference executor's determinism.** Under `--reference` a seed's collections fall at the
same allocations — one worker keeps the space-based rule alone, "so reference mode collects where
it always did" (`collect_world`'s comment) —, so weak observations replay with the seed. Tests
force a collection with `RuntimeDiagnostics collectGarbage` and assert only that what nothing holds
is gone after it and that what the test holds is never gone; the referent is made by a helper
method whose frame has returned, since a frame's temporaries hold their objects. `collectGarbage`
is `TxClass::Diagnostic` ("runs and is not rolled back"), so a test can force a collection inside
`Transaction atomic:`. Under the parallel executor the points vary, and `MANYTALK_GC_STRESS`
collects every N allocations (`docs/development.md`).

**C.6 Replay and diagnostics.** Weak observations are outside replay (§32.6); replay is M10's
(`R-21.1-02`), and its manifest will exclude them. D.5's counters are implementation diagnostics
(§21.6, §31).

**C.7 No finalization, in either step** (Companion §1.4; §4.20.1). The collector clears an
ephemeron itself, its key and value part set to `nil`, and the structure holding it notices lazily
(A.7): no mourning queue, no message, no process.

### D. The runtime (W2)

**D.1 Ephemerons** (W2.1).

- `mt_core::Format::Ephemeron = 5`, a sixth format kind in H0's bits 8–13 beside 0–4 and the ASCII
  kind 33: every body word an oop (`holds_oops`), the first the key and the rest the value part;
  never a value's (completion refuses it), never reference-free. No header bit; H0's bits 6–7 stay
  reserved (ADR-006 hook 2).
- The fixpoint (`crates/mt-heap/src/gc.rs`), under an application-weak or runtime policy: an
  ephemeron whose key is an identity object not yet copied is deferred, its slots unscanned; one
  whose key is in a discarded chunk is cleared at once; any other — its key an immediate, `nil` or
  a value, its key already copied, or its policy strong — is scanned at once. When the Cheney scan
  drains, every deferred ephemeron whose key has since been copied is scanned and the scan
  resumes, until a pass finds none. The ephemerons still deferred are cleared, key and value part
  to `nil`, and counted; then `process_weak` runs, so a weak slot keeps what a surviving
  ephemeron's value keeps. The runtime's ephemeron roots (D.4) join the same fixpoint.
- Cost: each pass is linear in the ephemerons still deferred, quadratic only for a chain in which
  each value reaches the next key (Hayes); measured by W2.1 (G.3).
- ADR-005's note of M1b ("rejected until a non-moving space exists") is superseded: the fixpoint
  runs inside the copy.

**D.2 Versions.** Kind 5 is one a binary of runtime layout 9 reads as a corrupt header while its
`verify`, which compares the versions only, would answer "ok": ADR-005's reason for the version,
for which kind 33 moved it from 8 to 9 (ADR-001's amendment of WS-A11.3). W2.1 therefore makes the
**runtime layout version 10**; image format 1 and bytecode 2 stay, and the version line reads
`manytalk 0.2.0 (image format 1, bytecode 2, runtime layout 10)`. ADR-022 M.2 fixed layout 9 for
M8 and made a change the owner's (question 3). Neither the policy (B.2) nor the symbol table's
treatment (D.3) changes an encoding, so a W2 without ephemerons would keep layout 9 — the
alternative of question 3.

**D.3 The weak symbol table** (W2.2). The collector treats the symbol table's array — special
object 5's `SYMBOLS`, which it reaches from the image root, the special-objects array, as
`mt-boot` lays it out — as weak on allocations. A Symbol nothing else reaches is dropped: no
method's literal or selector, no binding's key, no class's name, no field of any object, no traced
root such as `KnownSelectors`. The array is compacted in the same round after the weak pass, the
entries' order kept and `SIZE` lowered, so that no reader — `find_symbol`, `intern`, the live
compiler (`LiveHeap`'s `intern_symbol`, `crates/mt-boot/src/live.rs`), `inspect`, `verify`, a
saved image — ever meets a hole. The array keeps its pointer format in the image: the weakness is
the runtime's treatment of one well-known object, which an older binary reads as the strong table
it was, so no layout changes for it. It is unobservable: a Symbol interned after its predecessor
went is `==` to every Symbol of its spelling (§1.1) and hashes alike (`identityHash = hash`). The
symbol lock is never held across a safepoint, so the stop finds it free; `RuntimeTablesTest`
(concurrent interning) runs under `MANYTALK_GC_STRESS`. One duty comes with it: the 24 call sites
of the non-creating lookups (`find_symbol`, `symbol_named` and `find_symbol_bytes`, in 13 files of
`mt-interp`, `mt-facilities`, `mt-tx`, `mt-boot` and `manytalk`) may no longer find a Symbol only
the table held, so W2.2 audits each: it interns (`Interpreter::intern`), keeps its Symbol in a
traced root as `KnownSelectors` does, or treats absence as it does today.

**D.4 Unreachable idle actors** (W2.2; ADR-017's open question 4 and its D17 amendment).

- The ledger traces a record whose actor is accepting, past its init turn, idle
  (`ActorRecord::is_idle`: no active turn, an empty queue, no waiting or handed sender) and held by
  nothing (`holds == 0`) as an **ephemeron root**: its `reference` the key; its `behaviour`,
  `name`, `reporter` and `environment` the value part, traced only once the collector finds the
  reference reached from elsewhere. Every other record is traced as today.
- A reference not reached means that no `ActorReference`, and so no `ActorControl`, of the actor is
  reachable from anything but the actor's own state — a host's references are roots, as `serve`
  pins its listener's (`Interpreter::pinned_roots`) —: no message can ever arrive. The leader, the
  world still stopped, closes each such actor — §15.7 with nothing to drain, as
  `close_idle_actors_since` does — and reclaims its record as the D17 amendment reclaims a
  terminated one, its untraced oops dropped unread. A weak structure holding the reference is
  cleared in the same collection. Nothing else observes it: the actor's regions keep its id and
  deny every other principal as before (the amendment's domain rule), and only the diagnostics
  `RuntimeDiagnostics actors` and `actorCounts` count the change. Two idle actors that hold only
  each other's references go together; two actors deadlocked in a request cycle are busy, not
  idle, and stay, as `SECURITY.md`'s known limits say today.
- A spawn that finds the actor table full (`Ledger::reserve_actor`) collects once and tries again
  before it signals `ResourceExhausted`, so unreachable idle actors never count against
  `--ledger-actors`.
- `manytalk test`'s close stays (question 6): it is the runner's deterministic clean-up of each
  test's idle actors, reachable ones included, and D18's decision; W2.2 measures the stage-3 soak
  without it once, as data. `ActorReference`'s class comment states the new contract, and a long
  `serve` no longer keeps the idle actors its evaluations dropped.
- The interface, which W2.1 builds and W2.2 uses: a root holder may name ephemeron roots — per pair
  a key it does not trace and a value part traced only once the key is reached —, and after the
  fixpoint, the world still stopped, it is told which keys were not reached.

**D.5 Diagnostics** (§31). `RuntimeDiagnostics weakReferences`, a new primitive `weakStats`
(diagnostics; `TxClass::Diagnostic`, a guard under Level 0), answers a read-only record
`{ cleared. ephemeronsCleared. symbolsDropped. actorsCollected }` of session-wide counts: the weak
slots cleared (`GcStats.weak_refs_cleared`, the runtime's tables included), the ephemerons
cleared, the Symbols dropped from the table, and the idle actors a collection closed (also counted
among `actorCounts`' reclaimed). `RuntimeDiagnostics collections` keeps its five fields, which
`gc_costs` and `diag.collections` read. The field names are corpus choices.

**D.6 Images.** A weak or ephemeron object saved and restored keeps its format and its live
referents, since the save collects first; the loader validates kind 5 as it validates pointer
objects, and `manytalk inspect` lists the new kind; the symbol table is saved compacted; and the
save's collection closes the unreachable idle actors before the idle accepting ones are written
(ADR-017 H as amended). Two builds stay byte-identical, the boot phase and its collections being
deterministic.

### E. Corpus adoption now

**E.1 The survey** — `grep -rn -i -E 'registry|cache|subscri|dependent' corpus`, the structures the
brief names, and every `IdentityDictionary`, `IdentitySet` and class-side table of the kernel:

| Place | Verdict | Reason |
|---|---|---|
| `ServiceSubscribers` (`TranscriptService`, `SystemChangeNotifier`): actor subscribers | no | a subscriber actor is a participant whose turns may have effects (a logger writing a file); it is dropped when its actor terminates (`ActorUnavailable` at the next publication); held weakly, a live subscriber would stop receiving at a moment a collection chooses |
| the same: queue subscribers | no | the queue's cells may still be read through a reference other than the subscribed one (`readOnly` derives a new `SharedReference`), so dropping the subscription when the subscribed reference dies could lose output someone reads; a session unsubscribes in `ToolSession >> run`'s `ensure:`, which every termination runs (Companion §1.1) |
| `TranscriptStream`'s listener registry | no | an explicit `removeListener:`; region 0, where a weak structure holds strongly (C.2) |
| `SharedCache`, `SharedDictionary` | no | shared storage (C.2); keys compared by `=`, values held strongly anyway (A.3) |
| `ToolSession`'s inspected objects | no | handles the page names (ADR-021 D.3), bounded by `inspectedObjectsLimit` and released by `inspect.release`: strong by design; inspecting a weak object's fields keeps their referents while the page holds the handles, a diagnostic's effect (§21.6) |
| WS-E9.0's session table | no | explicit lifetimes (D42: the grace period, a running evaluation, the takeover) |
| `HttpServer`'s connection table | no | one entry per open connection, removed when its task finishes (`pruneFinished`) |
| `PackageManager`'s `versions`, an `IdentityDictionary` keyed by class | no; revisit with class unloading | classes are held by the class table, a root of every collection (`gc.rs`, `self.classes.trace`), so a weak key could never clear |
| `PackageManager`'s `packages`; `SystemDictionary` | no | keyed by names, which are values; explicit removal; sealed bindings (ADR-014) |
| WS-E9.1's selector index (round 2) | no | maintained exactly by the one writer at every installation and removal (ADR-022 J row 7); keyed by Symbols, which are values |
| the symbol table | W2 (W2.2, D.3) | interning is unobservable, and a long session interns without end |
| the actor table and `ActorReference`'s class comment | W2 (W2.2, D.4) | the wait ADR-017 recorded |
| `manytalk test`'s close of idle actors | kept (question 6) | the runner's deterministic clean-up (D18) |
| `World`'s two weak tables, `IdTable` | already weak | the runtime policy (B.2), unchanged |
| `docs/compatibility-plan.md` | W1 (E.3) | no row covers weak collections, dependents or finalization |
| `Examples-ProgrammingModel` | W2.1 | one example: a registry of identity objects that forgets them, its test forcing a collection |

So the corpus of 0.1 needs no weak structure today: its tables hold participants with explicit
lifetimes, or are keyed by values or by classes, which never die. What it lacked is the means to
write a registry that does not keep its objects alive; W1 provides it, and E.2's rule decides each
later case.

**E.2 The rule for corpus work.** W1 puts this paragraph into `corpus/README.md`'s conventions,
where corpus reviews read P8–P11:

> **Weak references (ADR-023).** A corpus structure holds an entry weakly — in a `WeakIdentitySet`,
> a `WeakIdentityKeyDictionary` or a `WeakArray` — when the entry is about an identity object whose
> lifetime its other holders decide (metadata attached to an object the structure does not own, a
> registry or index whose entries must go with their objects, a cache of derived data keyed by an
> object), and when losing the entry once nothing else holds the object is invisible through the
> structure's protocol, its size and enumeration aside. It holds an entry strongly when the entry
> is a participant its registration keeps alive (a subscriber, a listener, a session, a handle a
> tool hands out, pending work), when the protocol has an explicit removal, or when the entry must
> live until a declared lifecycle step (a `close`, the end of a grace period). Values are never
> held weakly, a weak structure in shared storage holds strongly, and nothing is finalized: an
> object that owns an external resource closes it through its own lifecycle protocol, never
> because it became unreachable.

**E.3 Compatibility rows.** W1 appends them to `docs/compatibility-plan.md`:

| # | Area | Classic behaviour | ManyTalk behaviour | Bridge idea (compatibility parcel) | Status |
|---|---|---|---|---|---|
| 36 | Weak collections | `WeakArray`, `WeakSet`, `WeakIdentitySet`, `WeakKeyDictionary`, `WeakIdentityKeyDictionary`, `WeakValueDictionary`, `WeakOrderedCollection`; strong and weak slots mixed in one object (Pharo's layouts) | `WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary` (ephemeron-keyed) and `Ephemeron` in the kernel; identity-compared only; values held strongly; a `#weak` class has no named slots; derived collections strong (ADR-023) | the equality-keyed and weak-valued variants built on the kernel's | kernel; the variants deferred |
| 37 | Finalization | `finalize`, `WeakRegistry`, `FinalizationRegistry`, `toFinalizeSend:to:with:`, executors: code runs when an object dies | no finalization (Companion §1.4); a resource is closed by its lifecycle protocol (`ensure:`, `close`) | none — intentional | none |
| 38 | Dependents | `addDependent:`, `changed:`, `update:`, a global weak table of dependents (`DependentsFields`) | no dependents mechanism in the kernel; services publish to explicit subscribers (`ServiceSubscribers`); a global table cannot hold process-owned models (region 0 is boundary validated, ADR-011 E.3) | a per-model dependents protocol (a `Model` keeping its own list) | deferred |
| 39 | Weak subscriptions | `WeakMessageSend`, an announcer's `weak` subscriptions | subscriptions are explicit and strong (`subscribe:`, `unsubscribe:`): a subscriber is a participant | none — a weak subscription would drop a live subscriber at a collection's moment | none |
| 40 | The symbol table | `Symbol allSymbols`, `Symbol lookup:`, `findInterned:`; Symbols interned for good | interning is unobservable (Symbols are values); no enumeration or lookup; a Symbol nothing uses is dropped (ADR-023 D.3) | `Symbol lookup:` answering an interned Symbol or `nil`, if ever needed | deferred |

**E.4 The staged-conformance statement.** The statement of 0.1 does not mention weak references,
and it need not list them: they are part of the reference language, not a facility left out. Its
text for 0.2 (WS-D8.2 and WS-H2.2 write it) gains one sentence among "Three things the statement
also says": weak references are ADR-023's; their structures hold strongly in shared storage, in
lent regions and while their owner is inside a transaction; and ManyTalk has no finalization and no
instance enumeration, which §28.4 names beside them. If W2 misses 0.2 (B.4), the sentence says
instead that weak collections hold every entry strongly. `StagedConformance current` gains no
field.

### F. Conformance and tests

**F.1 Three hand-chosen rows**, since §28.4 is prose and the matrix has none:

| Row | Text |
|---|---|
| `R-28.4-01` | A weak slot or an ephemeron never exposes a discarded allocation: after an attempt that stored its own allocation into one aborts or retries, it answers what it held before the attempt or `nil`, never the discarded object, before and after a collection |
| `R-28.4-02` | A weak reference never exposes a provisional allocation and never changes under a reader that does not validate: a weak structure in shared storage holds strongly, and one in a lent region or whose owner is inside a transaction holds strongly while that lasts, so an attempt's or a borrower's reads of a weak slot are explained by one state |
| `R-28.4-03` | Weak observations have a legal reference explanation: a weak slot or an ephemeron is cleared only when nothing outside it reaches its referent or key; a value is never cleared; a cleared slot stays `nil` until a store; an ephemeron's value is kept while its key is reached from elsewhere and cleared with it, a value that reaches its own key not keeping it |

They are **stage 1** rows, as `R-1-01` and `R-21.1-01` to `R-21.1-08` are: no stage-1 plan exists,
so no plan or vocabulary changes, and every `--stage N` gate requires them, the stage-6 gate inside
the release gate included; their transactional legs use stage-5 facilities, as the statement's
rows use later stages'. W2.1 seeds them in `tools/spec_matrix.py`'s `SEEDED` (group `reflection`,
located at §28.4's heading) — a small change to WS-D8's file, as slice C8.0 seeded `R-1-01` — with
their tests passing, never as rows a gate meets `missing` before W2 (WS-D8.2's rehearsal runs the
stage-6 gate). Their tests are `Conformance-Execution.WeakReferencesTest`, under both executors
and in the gates' soaks.

**F.2 Unit tests.**

- SUnit in `Kernel-Tests`: W1 adds `WeakArrayTest`, `WeakIdentitySetTest`, `EphemeronTest` and
  `WeakIdentityKeyDictionaryTest` (the protocol, identity, `nil`, values, the snapshots, simulated
  clears) and three `IterableContractTest` fixtures; W2.1 adds their clearing legs (after
  `collectGarbage` a helper's referent gone, held entries and values kept, region 0, a shared
  region and a lent region strong, strong inside `Transaction atomic:` across a forced collection,
  ephemeron cycles); W2.2 adds `ActorReclamationTest`'s legs (D.4) and `RuntimeTablesTest`'s
  (D.3).
- Rust: `mt-heap` (`tests/properties.rs`: the policy table under a policy function standing for the
  tables; the fixpoint — a chain, a value reaching its own key, a key reached only through another
  ephemeron's value, a value key, a key in a discarded chunk, ephemerons in an attempt's chunks;
  kind 5 through save and load), `mt-boot` (`tests/image_round_trip.rs`: kind 5, layout 10),
  `mt-ledger` (ephemeron roots: an unreached idle actor closed and reclaimed, a reached one kept, a
  busy one traced strongly, a stale id refused) and `mt-interp` (the symbol table: a Symbol dropped
  and interned again, a search across a collection, concurrent interning).
- `MANYTALK_GC_STRESS=1` over the weak suites, `Conformance-Execution` and the actor suites under
  the reference executor, and `=3` under the parallel one (seeds 1–3); in the fault-injection
  build, a weak set's or dictionary's growth refused by `RuntimeFaultInjection` leaves it
  unchanged.
- No `mt-conformance` row: the gates' soaks run `Conformance-Execution`.

### G. Slices, rounds and versions

**G.1 The stream letter is `WS-W`** (weak references), its slices named after the steps: WS-W1.1
for W1, WS-W2.1 and WS-W2.2 for W2 (question 9).

**G.2 WS-W1.1 — the corpus concept** (size M; corpus and documents, no Rust). Files: the four
classes in `corpus/Kernel-Collections` (`WeakArray.class.st`, `WeakIdentitySet.class.st`,
`Ephemeron.class.st`, `WeakIdentityKeyDictionary.class.st`) and the package's comment; F.2's tests
in `corpus/Kernel-Tests`; `corpus/README.md` (the package list and E.2's rule);
`docs/compatibility-plan.md` (E.3); ADR-010's row (A.5); the rows it sends to WS-H2 for
`docs/glossary.md` (*weak reference*, *ephemeron*) and for the CHANGELOG. It verifies both suites
(only the new tests added), `manytalk lint corpus` (the comments), the corpus and temporaries
tests of `mt-boot` (`cargo test -p mt-boot --test corpus`, `--test temporaries`), the fixpoint of
`manytalk verify corpus <image> --fixpoint` (0 differences) and the simulated clears.

**G.3 WS-W2.1 — the collector** (size L).

- Rust: `crates/mt-core/src/header.rs` (`Format::Ephemeron`) and `layout.rs`
  (`RUNTIME_LAYOUT_VERSION` 10, the class format's decoding); `crates/mt-heap/src/gc.rs` (the
  policy, the fixpoint, the ephemeron roots, the counters), `space.rs`, `image.rs` and `lib.rs`
  (`GcStats`, kind 5's words, the loader, `complete_value`'s refusal);
  `crates/mt-syntax/src/tonel.rs` and `mt-boot`'s `plan.rs`, `image.rs`, `lower.rs`, `inspect.rs`
  and `define_class` (the shapes, kind 5); in `crates/mt-interp/src/primitives`, `system.rs`
  (`parse_definition`, `weakStats`) and `objects.rs` (`behaviorInstanceShape`), and
  `crates/mt-interp/src/traits.rs` (`DefinedShape::Weak` and `Ephemeron`); the leader's policy
  function over the authority tables — the tags of region 0 and the shared regions, the regions
  lent and those of the domains inside attempts —, a small change sent to WS-L for
  `crates/mt-interp/src/lib.rs`.
- Corpus: `WeakArray`'s `#type : #weak` and `Ephemeron`'s `#type : #ephemeron`;
  `ClassDefinitionReader`'s rules; `PackageManager class >> definableTypesOf:` and `shapeOfType:`;
  `Behavior >> instanceShape`; `ToolSession >> typeOfShape:`; `RuntimeDiagnostics weakReferences`
  (a small change to WS-L's file); W1's tests' clearing legs; `Conformance-Execution`'s
  `WeakReferencesTest`; E.1's example; `corpus/PRIMITIVES.md`.
- Elsewhere: the three rows in `tools/spec_matrix.py` (WS-D8's file); the version's tests
  (`crates/manytalk/tests/cli.rs`, `crates/mt-boot/tests/image_round_trip.rs`,
  `tools/tests/test_package.py`); the notes in ADR-001, -005, -010, -015, -019, -021 and -022; the
  rows for `docs/architecture.md`, `docs/web-tools.md` (its list of `#type`s), `docs/development.md`
  (`version`, `inspect`) and the CHANGELOG.
- It verifies F.2's Rust and SUnit tests, `MANYTALK_GC_STRESS`, the transaction selection over 100
  parallel seeds, both suites' counts, the image round trip and two byte-identical builds; the
  collector's rows of `gc_costs` (`--only heap,roots`) before and after, within noise for a heap
  without weak objects, and a scratch measurement of the fixpoint at 10⁴ and 10⁶ ephemerons
  (reported in its notes); the fault-injection build's suite; and the stage-6 gate over 100 seeds
  as a rehearsal, the three rows passing.

**G.4 WS-W2.2 — the runtime's weak structures** (size M). Files: the symbol table's treatment and
compaction (`crates/mt-heap`'s round after the weak pass; `crates/mt-interp/src/runtime.rs`'s
`intern` and `grow_symbols`; `crates/mt-boot/src/live.rs`'s search) with D.3's audit of the
non-creating lookups, the actor table
(`crates/mt-ledger/src/actors.rs`: the trace's split, the close and the reclamation at the stop,
`reserve_actor`'s collection and retry, with the executor's small part in `mt-interp`),
`ActorReference`'s class comment, `RuntimeDiagnostics weakReferences`' last two fields, F.2's tests,
the notes in ADR-005 (the symbol table) and ADR-017 (D17's wait ended), and the rows for
`docs/architecture.md`, `docs/development.md` (the runner's close and its reason) and
`SECURITY.md`'s known limits ("an actor spawned from the workspace and never closed stays …":
an idle one is now reclaimed, a request cycle's actors still stay), which WS-H2.2 writes after the
slice's report (ADR-022's notes of slice H2.1). It verifies
`ActorReclamationTest`, `RuntimeTablesTest` and the actor suites under `MANYTALK_GC_STRESS`; the
stage-3 soak selection over 200 parallel seeds at the default `--ledger-actors`, with the runner's
close and once without it (as data); `manytalk inspect` of a fresh image (its actors and Symbols)
and two byte-identical builds; and `crates/manytalk/tests/serve.rs` (an evaluation's idle actors
reclaimed after a collection, by `diag.actors`' counts).

**G.5 Placement** (the integrator's question; question 8). **W1.1 opens round 2**: corpus only and
small, it merges first, so that round 2's corpus work can use the classes. **W2.1 and W2.2 run in
round 2 beside the others.** W2.1 works in `gc.rs`'s weak and ephemeron functions while WS-A12.3
builds the census in the copy's visit and in `collect_world` — disjoint functions, the second to
merge rebasing, as ADR-022 L.7 arranges `scheduler.rs` —, and W2.2 builds against D.4's interface
and merges after W2.1. Both merge before WS-D8.2's stage-7 gate rehearsal, whose first step runs
the stage-6 gate with the new rows, and before WS-P2.2's and WS-P2.3's measurements, which must see
the collector as it ships. If round 2 runs late, W2 moves to round 3 before P2.3; if W2 cannot make
the release, 0.2 ships W1 (B.4).

**G.6 Shared files with ADR-022's slices** (L.7):

| File | ADR-022's owner | ADR-023 |
|---|---|---|
| `crates/mt-heap/src/gc.rs` | WS-A12.3 (the census in the copy) | W2.1 (the policy, the fixpoint, `process_weak`, `copy`'s parameters): disjoint functions, the second to merge rebases |
| `crates/mt-heap/src/lib.rs`, `space.rs`, `image.rs` | WS-A12.3 (`collect`); L's `begin_level0_attempt` landed with M8.0 | W2.1 (`GcStats`, kind 5's words, the loader), W2.2 (the symbol table's round) |
| `crates/mt-core/src/header.rs`, `layout.rs` | — | W2.1 (kind 5, layout 10) |
| `crates/mt-ledger/src/actors.rs` | — (WS-A12.1's claims are in `scopes.rs`) | W2.2 |
| `crates/mt-interp/src/runtime.rs` | — | W2.2 (`intern`, `grow_symbols`) |
| `crates/mt-interp/src/lib.rs` | WS-L | W2.1 and W2.2: small changes sent to WS-L (the policy function, the ephemeron roots' callback) |
| `crates/mt-interp/src/primitives/system.rs` | — | W2.1 (`parse_definition`, `weakStats`) |
| `corpus/System/RuntimeDiagnostics.class.st` | WS-L | W2.1 and W2.2 send `weakReferences` |
| `tools/spec_matrix.py`, `conformance/matrix.toml` | WS-D8 | W2.1 sends the three rows |
| `corpus/Kernel-Collections/*`, `corpus/README.md`, `docs/compatibility-plan.md` | — | W1.1 |
| `docs/*` | WS-H2 | every W slice sends its rows |

**G.7 Versions** (ADR-022 M). Image format 1 and bytecode 2 are unchanged; the runtime layout
version becomes 10 with W2.1 (question 3), so the release prints
`manytalk 0.2.0 (image format 1, bytecode 2, runtime layout 10)` — and `0.1.1` likewise if the
flag goes —; images of layout 9 are refused by `verify` and rebuilt by `manytalk build`, as at
every layout change.

## Consequences

- A program can keep data about objects without keeping the objects: registries, property tables
  and caches keyed by identity, on `WeakIdentitySet` and `WeakIdentityKeyDictionary`. Idle actors
  nobody can reach are reclaimed, so a long `serve` no longer accumulates them, and a Symbol
  nothing uses goes.
- The corpus needs no revision between the steps: W2 changes two `#type` lines of the corpus, and
  code written against W1 keeps its meaning.
- Three places stay strong by design and say so — shared storage, lent regions, an owner inside a
  transaction —, so that no validating reader, no borrower and no attempt ever sees a clear
  (§16.3, §28.4).
- Every collection does a little more: a policy lookup per weak object, the fixpoint per deferred
  ephemeron, a pass over the symbol table. A heap without weak objects pays the symbol pass only;
  W2.1 and W2.2 measure it against `gc_costs`, and P2.3's baseline is taken after them.
- One layout change in M8 (question 3): images of layout 9 are rebuilt.
- No finalization: an application that needs disposal uses a lifecycle protocol, as the Companion
  requires.

## Alternatives

- *W1 truly weak for the array and the set* (question 1): the policy would come first, in round 2's
  opening slice, beside WS-A12.3 in `gc.rs`; the gain, round 2's code meeting clears a few days
  earlier, is small, since nothing in round 2 needs one.
- *Values refused* (question 2): `weakArray at: 1 put: 3` would fail, unlike in every Smalltalk,
  and a value embedding an identity object would still need a rule.
- *Pharo's mixed layout* (named slots strong, indexed slots weak): the collector would read each
  weak object's class for its count of named slots; A.2's shells give the same with no change to
  the copy.
- *Ephemerons over existing formats* (two weak arrays with a class marker, or a header bit): any
  marker that travels in an image is read by older binaries, so the layout changes either way, and
  a header bit would spend one of ADR-006's two reserved bits.
- *Mourning*, as Pharo and VisualWorks queue a dead key's ephemeron for a finalization process: that
  is finalization (Companion §1.4); clearing in the collector needs no process.
- *Weak objects refused in shared storage* (question 4): an error at an allocation that is harmless
  when the structure holds strongly. *Weak shared storage* by orec bumps at the stop: a later
  record.
- *Pinning an attempt's weak reads* (question 5): precise, but a format test on every owned read
  inside attempts, which `tx_costs` would bear, and lent regions would still need the rule.
- *Weak subscriptions in `ServiceSubscribers`, a weak inspector, weak sessions*: E.1's verdicts.
- *Soft references*, cleared under memory pressure: no requirement asks for them, and `SharedCache`
  and the services cover caches.

## Amendments to earlier ADRs

Notes in this commit, as pointers: ADR-001 (kind 5 and the policy proposed), ADR-010 (the weak tier
proposed) and ADR-017's D17 amendment (W2.2 proposed). With the slices, each amending what it
builds: ADR-001 and ADR-005 (kind 5; layout 10; the note of M1b superseded; the symbol table's
treatment — W2.1, W2.2), ADR-010 (the tier row — W1.1), ADR-011 (the world's weak tables under the
runtime policy — W2.1), ADR-015 (§1: a weak slot is a plain access of its region, and a clear is a
write inside the collection round, H2 — W2.1), ADR-017 (the D17 amendment's wait ended;
`ActorReference`'s contract — W2.2), ADR-019 (C.2: weak slots undo-logged as owned slots; the
policy's attempt rule — W2.1), ADR-021 (the run-time refusal of `#weak` and `#ephemeron`, slice
A11.1's notes for WS-C8.2, lifted — W2.1) and ADR-022 (C.4 needs no new guard; M.2's version line
— W2.1).

## Open questions (defaults apply until decided)

The owner's:

1. **The two steps' split** (B.1). Default: W1 holds every entry strongly and touches no Rust; W2
   makes every part weak at once. Alternative: W1 truly weak for `WeakArray` and
   `WeakIdentitySet`, B.2's policy moved into W1.
2. **Values in weak structures** (A.3). Default: held strongly. Alternative: refused at the store.
3. **Ephemerons at runtime layout version 10** (D.1, D.2). Default: yes, with W2.1. Alternative: no
   layout change in M8: W2 without a heap ephemeron — the actor table's hold, being the runtime's
   own, needs none —; `Ephemeron` keeps W1's strong hold until a later layout change, and
   `WeakIdentityKeyDictionary` either does too or holds its keys weakly and its values strongly,
   an entry whose value reaches its key then never cleared; the statement says which.
4. **Weak structures in shared storage** (C.2). Default: they hold strongly. Alternatives: refused
   at allocation in region 0 and in shared regions; weak shared storage by orec bumps, a later
   record.
5. **Transactions and lent regions** (C.3). Default: a weak structure holds strongly while its
   owner is inside an attempt or its region is lent, computed once per collection with no access
   path changed. Alternative: an attempt pins what it reads through a weak slot.
6. **The runner's close of idle actors** (D.4). Default: kept (D18). Alternative: removed once W2.2
   reclaims, the soak's actor records then bounded by collections.
7. **The weak symbol table** (D.3). Default: in W2.2. Alternative: Symbols kept for the session, a
   known limit of 0.2.
8. **Placement and the cut** (G.5, B.4). Default: WS-W1.1 opening round 2, WS-W2.1 and WS-W2.2 in
   round 2 beside WS-A12.3, before WS-D8.2's rehearsal and WS-P2's measurements; round 3 before
   P2.3 if late; 0.2 ships W1 if W2 cannot make it.
9. **The stream letter** (G.1). Default: `WS-W`. Alternative: W1.1 to `WS-C` and W2's slices to
   `WS-A`.
10. **The rows** (F.1). Default: three hand-chosen rows at stage 1. Alternative: unit tests only.

Corpus choices, open to the owner's taste without changing the design: the class names,
`isCleared`, `RuntimeDiagnostics weakReferences` with its fields and the primitive `weakStats`, the
test classes' names, and the rows' group `reflection`.
