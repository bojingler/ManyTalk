# ADR-023: Weak references — the corpus concept first (W1), the runtime that makes it weak (W2)

Status: Accepted (2026-11-02) as built, with the departures in its implementation notes (D49, D53),
and closed with M8 on 2026-11-02 (ADR-022, "Verification at M8's close"); Proposed on 2026-10-29
(revised the same day after the independent review, its blocking and four major findings and every
minor one accepted — "Review and revision" at the end); its eleven questions decided by the
administrator on 2026-10-30 (D47), nine as proposed and two otherwise: values are refused at the
store, and the test runner's close of idle actors ends with W2.3 ("The administrator's decisions" at
the end). Written in a design round during milestone M8's round 1, beside its eight slices, none of
which touches weak references, after the administrator's decision D44 scheduled them for M8 (roadmap
D44; ADR-022 L.5 as amended). It designs the corpus concept — weak arrays, weak identity sets,
ephemerons and ephemeron-keyed identity dictionaries — with a contract final from the first step,
the collector's weak policy, ephemerons as a heap format, the weak symbol table and the reclamation
of unreachable idle actors, and it proposes the slices and their rounds. Date: 2026-10-29 Spec:
§28.4 (instance enumeration, weak references and finalization expose no provisional or discarded
allocation; a legal reference explanation), §29 and §29.1 (one tracing domain; the roots; pauses),
§32.6 (replay excludes weak-reference observations), §1.1–1.2 and §1.4 (`==` on values is
representation identity; a value has no observable allocation identity; embedded references),
§2.1–2.2 (IDs and hashes survive relocation), §3.3–3.4.1 (shared locations; instrumentation follows
authority), §4.1 (a reference grants no access), §4.14–4.15 (shared storage; borrows), §15.7–15.8
(actor lifecycle; ownership after termination), §16.2–16.3 (covered state; opacity), §20.13 (lent
storage keeps its class), §21.6 and §22–25 (diagnostics; Level 0's guards and barriers), §30.1
(effect categories), §31, §34 (the stages); Companion §1.1, §1.2 and §1.4 (termination's cleanup;
reclamation; no finalizer with revived authority); ADR-001, -002, -005, -009, -010, -011, -015,
-017, -018, -019, -020, -021 and -022 with their amendments; roadmap decisions D1–D45.

## Context

**The administrator's decision (D44, 2026-10-29).** Asked whether weak references exist and are in
place where needed, the integrator reported that they exist only inside the runtime and asked
whether to schedule them. The administrator answered: "Yes, please schedule weak references still
for M8 (not necessarily in round 2 - I'll leave that to you). Weak refrences may also come in two
steps (full corpus concept, but still not weak in the first step) if useful. However, we should use
this concept for corpus work where necessary or useful right now to avoid major revisions of the
corpus." So weak references ship with M8's release, whose number is the administrator's question 11,
possibly in two steps — **W1**, the full corpus concept with its classes and contract final even
where the runtime does not clear yet, and **W2**, the runtime that makes every part of it weak —,
and the corpus adopts the concept now wherever it is necessary or useful (section E). The round
placement is the integrator's to propose (G.6).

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
  referent; the loader accepts kind 4, which is never reference-free. `Heap::load` relocates the
  saved words through the same `copy` (`image.rs`), and it checks the image format version only:
  the runtime layout version is compared by `verify` alone (`crates/manytalk/src/cli.rs`), which
  `inspect` notes; `run`, `test` and `serve` load an image without comparing it.
- *The corpus.* A Tonel header's `#type : #weak` reads as `InstanceShape::Weak`
  (`crates/mt-syntax/src/tonel.rs`) and lowers to `Format::Weak` (`heap_format`,
  `crates/mt-boot/src/image.rs`); `#ephemeron` reads as `InstanceShape::Ephemeron`, for which
  `heap_format` answers `None` and the lowering fails (`LowerError::UnsupportedShape`,
  `crates/mt-boot/src/lower.rs`; ADR-005's note of M1b: "`#ephemeron` has no heap format and is
  rejected until a non-moving space exists"). `#type` is declared per class and nothing checks a
  subclass's shape against its superclass's. The Tonel reader and `ClassDefinitionReader` refuse
  both shapes for value classes. **No corpus class declares `#weak`**, and no Smalltalk test
  creates a weak object. The run-time definition refuses both: `parse_definition` (`classDefine`,
  `crates/mt-interp/src/primitives/system.rs`) answers with the error text
  "type: one of #pointers, #variable, #variableByte or #variableWord", reported by
  `PackageManager apply:` as an `InvalidDeclaration`; `DefinedShape` has no weak variant
  (`crates/mt-interp/src/traits.rs`), and the types `PackageManager class >> definableTypesOf:`
  lists are those four (ADR-021's notes of slice A11.1, for WS-C8.2). An instance takes the
  format its class record holds and the tag of the allocating domain (`new_instance`,
  `crates/mt-interp/src/primitives/objects.rs`), so a weak class's instances would be weak in any
  region, region 0 under the boot process included.
- *The symbol table.* Special object 5, `{ SYMBOLS. SIZE }`: a sorted `Array` of Symbol values,
  searched by binary search under the heap's symbol lock (`find_symbol_bytes`,
  `crates/mt-interp/src/runtime.rs`; `mt_core::layout::symbol_table`). When it is full,
  `Interpreter::intern` grows it by copying it into a larger array outside the lock, after an
  allocation that may collect (`grow_symbols`), and installs the copy if `SYMBOLS` and `SIZE` are
  unchanged — sound because a full table never changes in place —, while `LiveHeap`'s
  `intern_symbol` (`crates/mt-boot/src/live.rs`) copies under the lock. The table holds every
  Symbol ever interned, for the session and in the image. Interning is unobservable: Symbols are
  values, `==` on values is representation identity (§1.1; ADR-001's amendment of 2026-10-19),
  `corpus/PRIMITIVES.md` says so of `stringAsSymbol`, and no corpus method enumerates or searches
  the table. The method cache is dropped at every collection and the runtime's selectors are
  traced roots (`impl Roots for Interpreter`, `crates/mt-interp/src/lib.rs`).
- *The actor table.* An `ActorRecord` (`crates/mt-ledger/src/actors.rs`) traces its `reference`,
  `name`, `behaviour`, `reporter`, `environment` and its messages (`ActorRecord::trace`), so an idle
  accepting actor lives for the session: "unreachable idle actors wait for weak references"
  (ADR-017, open question 4 and the amendment "M4 slice 0, D17"). `manytalk test` closes the idle
  actors each test leaves (`Ledger::close_idle_actors_since`; the amendment's departure, kept by
  D18), a long `serve` keeps every idle actor an evaluation spawned (`SECURITY.md`'s known limits
  say so), and `ActorReference`'s class comment tells applications to close actors: "that needs
  weak references, which the baseline lacks". Every way to an actor goes through its one
  `ActorReference` ("every holder holds the same object"): an `ActorControl` holds it too
  (`mt_core::layout::actor_control::REFERENCE`).
- *The specification.* §28.4: "Instance enumeration, weak references, and finalization must not
  expose provisional or discarded allocations. They may require materialization and barriers.
  Collection timing is not deterministic, but application-visible observations still require a
  legal reference explanation." §32.6 excludes "application-visible GC-timing, weak-reference, and
  finalization observations" from replay. §1.2: "A value object has no observable allocation
  identity." Companion §1.4: "Inaccessible process-owned storage may be reclaimed when no
  application or runtime obligation requires its continued retention", and "The runtime must not
  invoke arbitrary application finalizers with revived ownership authority merely to reclaim
  terminated-process storage"; §4.20.1's managed discard runs no finalizer either. No other passage
  names weak references, ephemerons or finalization
  (`grep -n -i -E 'weak|ephemeron|finaliz' spec/*.md`).
- *The familiar names* (the administrator's local oracles). Pharo 12 has `WeakArray`, `WeakSet`,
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
`docs/use/compatibility-plan.md` has no row for dependents or weak collections (E.3 adds them).

## Decision

### A. The corpus concept (W1)

**A.1 Standard Smalltalk, no syntax** (D6). Weak references are four classes of
`Kernel-Collections` under their familiar names (D9; ADR-009 P9–P10), used with ordinary messages:
no syntax, no pragma, no selector added to `Object`.

**A.2 The classes.**

| Class | Superclass; `#type` in W1 → W2 | Holds | Protocol |
|---|---|---|---|
| `WeakArray` | `ArrayedCollection`, beside `Array`; `#variable` → `#weak`; no subclass in M8 (A.6) | each slot's referent weakly | `new:`, `with:`…, `withAll:`, `at:`, `at:put:`, `size` (the slots), `do:` (every slot in order, `nil` included), `copy` (a `WeakArray`); `species` `Array` |
| `WeakIdentitySet` | `Collection`; a strong shell over a `WeakArray` | each element weakly | `new`, `new:`, `withAll:`, `add:`, `remove:ifAbsent:`, `includes:`, `do:`, `size`, `isEmpty`, `removeAll`, `copy`; `species` `IdentitySet` |
| `Ephemeron` | `IdentityObject`; named `key` and `value`; the default normal shape → `#ephemeron`; no subclass in M8 (A.6) | `value` only while `key` is reached from elsewhere; both cleared together | `Ephemeron key:value:`, `key`, `value`, `value:`, `isCleared` |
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
- *Amended 2026-12-25 (TESSERA; ADR-T01 D.4):* a stand-in of a remote object is refused at the store as
  a value is, in a weak slot and as an ephemeron's key. Every stand-in of one object is `==` to every
  other, so the end of one says nothing about the object.
- *Decided otherwise on 2026-10-30 (D47, question 2): every class refuses a value at the store, for
  the reasons this bullet gives ("The administrator's decisions").* As proposed: **values are held
  strongly**, by every class and in both steps: an immediate, `nil`, `true`, `false`, a String, a
  Symbol, any completed value. A value has no allocation lifetime to end (§1.2), and because `==` on
  values is representation identity, clearing one allocation while an identical value lives would
  expose allocation identity — as would clearing a value the runtime copied (§1.2: "A value and any
  copy the runtime makes of it, for transfer, failure export, image save and restore, or physical
  coalescing, are `==`"). A value keeps the identity objects it embeds (§1.4): a weak structure is
  keyed by the identity object itself, not by a value naming it. An ephemeron whose key is a value
  is never cleared.
- Every identity object is held weakly, whatever its region or kind: a process's or an actor's
  object, a region-0 object, a protocol object such as an `ActorReference` or a `SharedReference`.

**A.4 The contract**, final from W1 on and stated by the class comments. It promises:

1. An entry whose object something else reaches is never lost: membership, a key's value and a
   slot's referent change only by the program's own stores while anything outside the weak
   structure reaches the object — a temporary, a field, a frame of any process, a message, a
   queue, an undo log.
2. An entry nothing else reaches may vanish at any collection, and any allocation may start one,
   without a message to the structure: the slot reads `nil`, the set no longer includes the
   element, the dictionary no longer includes the key and has released its value. A vanished entry
   never returns. When, and whether, a given collection clears it is not promised.
3. `do:` supplies each live entry once (a `WeakArray`: every slot), the block's argument holding it
   for that evaluation. `size` and `isEmpty` count the live entries when they are asked — for the
   set and the dictionary by a pass over the slots, O(capacity) —, and an entry counted may vanish
   at any later collection.
4. Derived collections are strong snapshots: `collect:`, `select:` and `reject:` answer the species
   (`Array`, `IdentitySet`, `IdentityDictionary`), and `keys`, `values`, `associations`, `asArray`
   and `asIdentitySet` are strong; only `copy` answers the receiver's class, weak like it.
5. Nothing is finalized: no message is sent to or about an object when it vanishes (Companion §1.4;
   §4.20.1). An object that owns an external resource is closed by its own lifecycle protocol
   (`ensure:`, an explicit `close`).
6. Effects (§30.1; ADR-009 P8): `at:`, `includes:`, `do:` and the dictionary's reads are managed
   reads of owned storage, never pure or immutable reads, so no restricted Level 0 attempt reads a
   weak structure (C.4).

Beyond the contract, **what M8's runtime does** — no promise, which code must not rely on: it holds
strongly in shared storage (C.2), in a lent region, a lease's fresh storage included, and while the
structure's owner is inside a transaction (C.3). A later record may clear there under validation
(questions 4 and 5); code written against the contract does not notice.

**A.5 The Iterable tier.** ADR-010 Decision 2's table gains a row:

| Receiver | Effect of `do:` (§30.1) | Repeatable |
|---|---|---|
| weak collection (`WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary`) | immutable read of the receiver, in ADR-010's sense: it reads the receiver without changing it (in §30.1's categories a managed read, A.4 item 6) | for the entries something else holds; an entry nothing else holds may be gone at the next enumeration |

The three are `Collection`s (`isCollection` true); `IterableContractTest`'s fixtures for them hold
their elements, so they run as fixtures of the second tier (`fixtureKind` `#collection`).

**A.6 The two shapes and subclasses.**

- `#weak`: an identity class with an indexed part and no named instance variable, its own or
  inherited. Every slot of a weak object is weak (`process_weak`), so a named one would be weak
  without saying so; the shells of A.2 keep their strong state in ordinary instance variables.
- `#ephemeron`: an identity class with named instance variables only, the first the key and the
  others the value part (`Ephemeron`'s `key` and `value`).
- Both are refused for value classes, as today. For identity classes the readers differ today: the
  boot planner, the Tonel reader and `ClassDefinitionReader` accept `#weak` — a corpus class
  declaring it would get today's `Format::Weak`, clearing by allocation —, the lowering refuses
  `#ephemeron` (`UnsupportedShape`), and `parse_definition` refuses both. **W1.1 makes every reader
  refuse `#weak` until W2.1 and `#ephemeron` until W2.2**, so that no class gets either shape
  before the collector handles it; W2.1 admits `#weak` and W2.2 `#ephemeron` in the boot planner,
  the Tonel reader, `ClassDefinitionReader` and the run-time definition — `classDefine`, with
  `PackageManager class >> definableTypesOf:` and `shapeOfType:` —, each together with the
  collector's handling of its shape.
- **`WeakArray` and `Ephemeron` take no subclass in M8**, from W1 on: the boot planner,
  `ClassDefinitionReader` and the run-time definition refuse a class whose superclass is one of
  them, recognising the two by their sealed global names — a new position among the well-known
  classes would be a layout change in W1 (ADR-005). Because `#type` is per class, a subclass
  declared in W1 would keep a strong shape when its superclass turns `#weak` or `#ephemeron` at W2,
  or carry named slots a weak object makes weak; the refusal keeps W2 from changing what such a
  class means. The shells, `WeakIdentitySet` and `WeakIdentityKeyDictionary`, are ordinary
  collections and may be subclassed. A later record may admit subclasses that inherit the shape,
  the readers refusing named instance variables under `#weak`.

**A.7 Representation** (the slice refines it). The set keeps open addressing over a `WeakArray`
whose empty slots hold a private marker and in which `nil` is a tombstone — an element removed or
cleared: a probe passes tombstones and stops at the marker, an insertion reuses the first tombstone
it passed, and `tally`, an upper bound (insertions less removals), drives the growth, whose rehash
drops the tombstones. **The marker is held strongly elsewhere** — a private identity object bound
to a sealed class-side constant at boot —, never by the `WeakArray` alone, which would clear it at
W2 and leave probes without an end; W1 cannot detect that mistake, so W2.1's clearing tests run
every probe path after a forced collection. The dictionary does the same over a strong `Array`
whose slots hold the marker, `nil` or an `Ephemeron`, a cleared `Ephemeron` being a tombstone.
W1's tests make tombstones of both kinds by simulated clears — `at:put: nil` on the set's
`WeakArray`, `instVarAt:put:` on an `Ephemeron`'s key and value — so that the paths W2 exercises
are tested before W2 exists; and they assert only what A.4 promises, never that an entry nothing
else holds survives.

### B. The two steps

**B.1 W1 holds every entry strongly.** W1 builds A whole: the four classes with their final class
comments and protocols, their tests, the readers' refusals of `#weak`, `#ephemeron` and subclasses
of `WeakArray` and `Ephemeron` (A.6; a small Rust change beside the corpus), the rule for corpus
work (E.2), the compatibility rows (E.3) and ADR-010's row. `WeakArray` is an ordinary pointer
object and `Ephemeron` an ordinary pair, so nothing is cleared yet — the administrator's "still not
weak in the first step". Code written against W1 relies on A.4 alone and needs no change at W2. W2
changes no protocol of the four classes: besides their two `#type` lines it changes the readers'
admission of the shapes (`ClassDefinitionReader`, `PackageManager`), the tools' rendering of them
(`Behavior >> instanceShape`, `ToolSession`), adds a diagnostic
(`RuntimeDiagnostics weakReferences` and its row in `corpus/PRIMITIVES.md`), and widens
`ActorReference`'s contract (D.4: an actor closed by W1's code is closed as before; one left idle
and unreachable is now reclaimed). The array and the set are not weak in W1 through the existing
format because `Format::Weak` needs B.2's policy first, which is collector work; making them weak
in W1 would move it into round 2's first slice (question 1).

**B.2 W2 makes every part weak**, in three slices (G):

- **The collector's weak policy** (W2.1), at runtime layout version 10 (D.2). What a weak or
  ephemeron object's referents get is decided at each collection by that object's own H1 tag:

| The weak object's tag | Treatment in M8 |
|---|---|
| 0, runtime-protected | allocation-weak: every referent nothing else reaches is cleared, values included — the runtime's own tables, whose entries nothing application-visible compares (the non-resumable records; the symbol table's own treatment is D.3's) |
| 1 | strong (it does not occur: no operation makes a weak object read-only — `asReadOnlyCopy` is `Array`'s and answers an `Array`) |
| 2 (region 0) or a shared region's | strong (C.2) |
| a lease's fresh storage | strong while the lease lives: a live grant lends it (C.3) |
| a private region's — a process's or an actor's | application-weak: an identity referent nothing else reaches is cleared, a value referent kept — unless, at the stop, the region's owning domain is inside a transaction attempt or a live borrow or grant lends the region, which makes it strong for that collection (C.3) |
| an escrowed, retired or discarded region's | application-weak: no execution reads it (Companion §1.2; §4.20.1; ADR-017's domain rule), so a clear is unobservable until a claim, which takes the slots as they are |

- **Ephemerons** (W2.2): a heap format and the collector's fixpoint (D.1).
- **The weak symbol table and unreachable idle actors** (W2.3; D.3, D.4).
- Diagnostics and images (D.5, D.6), and the run-time definition of both shapes (A.6).

**B.3 What each step does.** W1 keeps A.4, whose item 2 ("may vanish") does not happen yet. W2
adds the clearing: every collection is full, and each one clears an entry of an application-weak
structure whose object nothing else reaches, and an ephemeron whose key nothing reaches but its
own value part — or the value parts of other such ephemerons —, key and value together. So after
`RuntimeDiagnostics collectGarbage` both are gone, outside the strong cases of B.2's table (shared
storage, a lent region or a lease's storage, an owner inside a transaction) and of the load
(D.6); W2's tests assert that, never application code (A.4 item 2).

**B.4 The cuts, if W2 misses 0.2 in whole or in part** (question 8). Each slice of W2 leaves a
consistent release behind it, the statement saying what holds strongly (E.4):

- **W2 entirely**: 0.2 ships W1; every weak collection holds its entries strongly, and the layout
  stays 9.
- **W2.1 only**: `WeakArray` and `WeakIdentitySet` clear; `Ephemeron` and
  `WeakIdentityKeyDictionary` keep W1's strong hold, and `#ephemeron` stays refused; the symbol
  table and idle actors stay as in 0.1.
- **W2.1 and W2.2, without W2.3**: every weak collection clears; the symbol table keeps every
  Symbol, unreachable idle actors are not reclaimed — `SECURITY.md`'s known limit and
  `ActorReference`'s class comment stay as they are —, and the runner's close stays the only
  clean-up of a test's idle actors.

### C. The rules

**C.1 Ownership and authority.** A weak or ephemeron object is an ordinary identity object of the
region it is allocated in. Its slots are read and written through the one barrier (ADR-002), which
tests the H1 tag and never the format, and a weak slot carries a reference, whose possession grants
no access to its referent's protected state (§4.1). It lives where its creator allocates — a
process's or an actor's regions, a lease's fresh storage, region 0 under the boot process, a shared
region under `allocateDuring:` —, and it crosses a boundary as any process-owned object does:
refused for sharing, carried in a transfer unit, its slots visited as references by the boundary
walk (`Format::holds_oops`, `crates/mt-authority/src/boundary.rs`). A terminated process's weak
objects are as inaccessible as its other storage (Companion §1.2).

**C.2 Shared storage holds strongly in M8.** A weak or ephemeron object in region 0 or in a shared
region is traced as a pointer object. A shared location's readers validate against its orec — the
striped table keyed by identity hash and slot, or a `var` binding's inline orec (ADR-019 D.1,
D.3) —, and a clear is a write no orec records: a transaction that read the slot would commit on a
value the location no longer holds. A weak shared structure would need the collector to bump the
orecs of the slots it clears at the stop, a later extension with a record of its own (question 4),
which A.4 leaves open. A `SharedStorage` cell never holds a process-owned weak object (boundary
validation, ADR-011 E.3).

**C.3 Transactions and lent storage.**

- Owner-only storage has rollback coverage and no read validation inside an attempt (§3.4.1;
  §16.2; ADR-019 C.2). A weak slot written in an attempt is undo-logged as any owned slot, and the
  log, a root (ADR-019 M), holds the old referent, so an abort or a retry restores it.
- Because owned reads are not recorded, a clear between two reads of one slot within an attempt
  would show the attempt a state that no serialization explains (§16.3); and a clear in lent
  storage would change what its borrowers read without validation, a read-only lend being
  immutable while it lasts (ADR-020 C.1; §20.13). In M8 the policy therefore holds strongly, for
  that collection, every weak structure of a region (a) whose owning domain is inside a
  transaction attempt at the stop, or (b) that a live borrow or grant lends (ADR-018 B; ADR-020
  I's transaction-local grants; an allocation lease, whose fresh storage stays strong while the
  lease lives). Case (a) covers a process inside an attempt and an actor whose turn's process is
  inside one — and with them the parent of a closed-child family, which waits in its operation's
  join inside its transaction, and each member's own allocations. Case (b) covers the footprints
  the parent lends its members, and a child that runs its own transaction over a read-only borrow.
- Both sets are computed once per collection by the leader: the domains inside attempts from the
  scheduler's parked processes and from the running ones their workers lend at the handshake
  (`mt-sched`, `crates/mt-heap/src/handshake.rs`), the lent regions from the authority tables'
  live grants (`crates/mt-authority/src/grants.rs`, `tables.rs`); no access path changes.
  (Pinning what an attempt reads instead: question 5.)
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
it always did" (`collect_world`'s comment) —, so weak observations replay with the seed. W2's tests
force a collection with `RuntimeDiagnostics collectGarbage` and assert only that what nothing holds
is gone after it, outside B.2's strong cases, and that what the test holds is never gone; the
referent is made by a helper method whose frame has returned, since a frame's temporaries hold
their objects. `collectGarbage` is `TxClass::Diagnostic` ("runs and is not rolled back"), so a test
can force a collection inside `Transaction atomic:`. Under the parallel executor the points vary,
and `MANYTALK_GC_STRESS` collects every N allocations (`docs/maintain/development.md`).

**C.6 Replay and diagnostics.** Weak observations are outside replay (§32.6); replay is M10's
(`R-21.1-02`), and its manifest will exclude them. D.5's counters are implementation diagnostics
(§21.6, §31).

**C.7 No finalization, in either step** (Companion §1.4; §4.20.1). The collector clears an
ephemeron itself, its key and value part set to `nil`, and the structure holding it notices lazily
(A.7): no mourning queue, no message, no process.

### D. The runtime (W2)

**D.1 Ephemerons** (W2.2).

- `mt_core::Format::Ephemeron = 5`, a sixth format kind in H0's bits 8–13 beside 0–4 and the ASCII
  kind 33, decoded from the low five bits as the others are: every body word an oop (`holds_oops`),
  the first the key and the rest the value part; never a value's (completion refuses it), never
  reference-free. No header bit; H0's bits 6–7 stay reserved (ADR-006 hook 2).
- The fixpoint (`crates/mt-heap/src/gc.rs`), under an application-weak or runtime policy: an
  ephemeron whose key is an identity object not yet copied is deferred, its slots unscanned, and
  **indexed by its key** (the key's from-space index); one whose key is in a discarded chunk is
  cleared at once; any other — its key an immediate, `nil` or a value, its key already copied, or
  its policy strong — is scanned at once. While any ephemeron is deferred, `fwd` looks up every
  object it copies in the index and hands the ephemerons waiting on it to the scan. So each
  ephemeron is deferred and released at most once, and the fixpoint is linear in the ephemerons —
  a chain in which each value reaches the next key costs what independent keys cost —; a heap
  without deferred ephemerons pays one test of an empty index per copied object. When the scan
  drains, the ephemerons still indexed are cleared, key and value part to `nil`, and counted; then
  `process_weak` runs, so a weak slot keeps what a surviving ephemeron's value keeps. The runtime's
  ephemeron roots (D.4) join the same index.
- The criterion (W2.2's measurement, G.4): at 10⁴ and 10⁵ ephemerons, in a chain and in a fan of
  independent keys, a collection's pause stays within twice the same heap's pause with the pairs
  held strongly, and a heap without ephemerons stays within noise of the release's
  (`gc_costs --only heap`, run unchanged) — the bound §29.1 and ADR-021's pause rows ask of every
  root source. The harness is W2.2's own: an ignored release test on a bare heap,
  `crates/mt-heap/tests/ephemeron_costs.rs`
  (`cargo test --release -p mt-heap --test ephemeron_costs -- --ignored --nocapture`), which builds
  the chain, the fan and their strongly held twins, prints each collection's pause and leaves the
  judgement to the slice's notes, a timing being no assertion; no file of
  `crates/mt-conformance/benches`, WS-P2's, changes.
- ADR-005's note of M1b ("rejected until a non-moving space exists") is superseded: the fixpoint
  runs inside the copy.

**D.2 Versions.** W2 makes the **runtime layout version 10**, for two reasons. The policy (B.2)
changes what kind 4 means in an image: a W2 image keeps its weak objects' values and the slots of
its shared ones, which a binary of layout 9 would clear — and such a binary would load the image,
since loading checks the image format version only and the layout version is compared by `verify`
alone (Context). And kind 5 is one a binary of layout 9 reads as a corrupt header while its
`verify` would answer "ok", ADR-005's reason for the version, for which kind 33 moved it from 8 to
9 (ADR-001's amendment of WS-A11.3). So W2.1 moves the version with the policy, and W2.2's kind 5
shares it **only if W2.2 merges before the release**: between the two merges a binary of layout 10
without kind 5 would read a W2.2 image as corrupt while `verify` answers "ok", which is tolerable
only while no binary of layout 10 has been released — images are rebuilt with `manytalk build`
across that window, as at every layout change in a milestone —; should W2.2 come after a release
that ships W2.1, kind 5 takes **layout 11**. Image format 1 and bytecode 2 stay. ADR-022 M.2 fixed
layout 9 for M8 and made a change the administrator's (question 3); the release's number is
question 11.

**D.3 The weak symbol table** (W2.3).

- The collector treats the symbol table's array — special object 5's `SYMBOLS`, which it reaches
  from the image root, the special-objects array, as `mt-boot` lays it out — as weak on
  allocations. A Symbol nothing else reaches is dropped: no method's literal or selector, no
  binding's key, no class's name, no field of any object, no traced root such as
  `KnownSelectors`. The array is compacted in the same round after the weak pass, the entries'
  order kept and `SIZE` lowered, so that no reader — `find_symbol`, `intern`, the live compiler,
  `inspect`, `verify`, a saved image — ever meets a hole. The array keeps its pointer format in
  the image: the weakness is the runtime's treatment of one well-known object. *Amended by ADR-038
  (slice WS-S1; image format 2)*: the table is hashed, so a dropped Symbol leaves a tombstone in its
  slot instead of being compacted away, no entry moves, and every reader skips the tombstones; the
  weakness, the lock and the grower's rule below stand.
- **The grower changes with it.** `Interpreter::intern`'s copy outside the lock is sound only while
  a full table never changes in place; once a collection compacts it, other workers insert in
  place and `SIZE` can return to the grower's value, so a stale copy would be installed, losing
  entries and letting one spelling be interned twice (against `corpus/PRIMITIVES.md`'s
  `stringAsSymbol`). W2.3 makes the grower copy under the lock and install in the same critical
  section, as `LiveHeap`'s `intern_symbol` does, the allocation alone outside the lock; a
  GC-stress test grows the table from several processes at once (`RuntimeTablesTest`,
  `MANYTALK_GC_STRESS=1`).
- It is unobservable: a Symbol interned after its predecessor went is `==` to every Symbol of its
  spelling (§1.1) and hashes alike (`identityHash = hash`). The symbol lock is never held across a
  safepoint, so the stop finds it free.
- One audit comes with it: the non-creating lookups — 12 call sites in 11 files of `mt-interp`,
  `mt-facilities`, `mt-tx` and `manytalk` (the selectors of `KnownSelectors`, the actors' and the
  outcomes' Symbols, the plans', the export's, the executor's and the session's lookups;
  `ownership.rs`'s byte-comparing `symbol_named`, `runtime.rs`'s three wrappers and `inspect`'s
  offline lookup are none) — may no longer find a Symbol only the table held, so W2.3 makes each
  intern (`Interpreter::intern`), keep its Symbol in a traced root as `KnownSelectors` does, or
  treat absence as it does today.

**D.4 Unreachable idle actors** (W2.3; ADR-017's open question 4 and its D17 amendment).

- The ledger traces a record whose actor is accepting, past its init turn, idle
  (`ActorRecord::is_idle`: no active turn, an empty queue, no waiting or handed sender) and held by
  nothing (`holds == 0`) as an **ephemeron root**: its `reference` the key; its `behaviour`,
  `name`, `reporter` and `environment` the value part, traced only once the collector finds the
  reference reached from elsewhere. Every other record is traced as today.
- A reference not reached means that no `ActorReference`, and so no `ActorControl`, of the actor is
  reachable from anything but the actor's own state — a host's references are roots, as `serve`
  pins its listener's (`Interpreter::pinned_roots`) —: no message can ever arrive. **The runtime's
  authority here is reclamation, not a termination request**: Companion §1.4 lets inaccessible
  storage be reclaimed when no obligation requires it, and §15.8 lets an actor's regions remain
  "until reclaimed"; no principal asked for §15.7's termination. The leader, the world still
  stopped, passes the record to `Terminated` with nothing to drain, wake, report or cancel, as
  `close_idle_actors_since` does, and reclaims it as the D17 amendment reclaims a terminated one,
  its untraced oops dropped unread. A weak structure holding the reference is cleared in the same
  collection. Nothing else observes it: the actor's regions keep its id and deny every other
  principal as before (the amendment's domain rule), and only the diagnostics
  `RuntimeDiagnostics actors` and `actorCounts` count the change. Two idle actors that hold only
  each other's references go together; two actors deadlocked in a request cycle are busy, not
  idle, and stay, as `SECURITY.md`'s known limits say today.
- A spawn that finds the actor table full (`Ledger::reserve_actor`) collects once and tries again
  before it signals `ResourceExhausted` — only when the table holds idle, unheld records, a count
  the ledger keeps, so a table full of busy actors refuses at once as today.
- *Decided otherwise on 2026-10-30 (D47, question 6): the runner relies on weak references, and W2.3
  ends the close ("The administrator's decisions").* As proposed: `manytalk test`'s close stays
  (question 6): it is the runner's deterministic clean-up of each test's idle actors, reachable ones
  included, and D18's decision; W2.3 measures the stage-3 soak without it once, as data.
  `ActorReference`'s class comment states the new contract, and a long `serve` no longer keeps the
  idle actors its evaluations dropped.
- The interface, which W2.2 builds and W2.3 uses: a root holder may name ephemeron roots — per pair
  a key it does not trace and a value part traced only once the key is reached —, and after the
  fixpoint, the world still stopped, it is told which keys were not reached.

**D.5 Diagnostics** (§31). `RuntimeDiagnostics weakReferences`, a new primitive `weakStats`
(diagnostics; `TxClass::Diagnostic`, a guard under Level 0), answers a read-only record
`{ cleared. ephemeronsCleared. symbolsDropped. actorsCollected }` of session-wide counts: the weak
slots cleared (`GcStats.weak_refs_cleared`, the runtime's tables included; W2.1), the ephemerons
cleared (W2.2), the Symbols dropped from the table and the idle actors a collection closed, also
counted among `actorCounts`' reclaimed (W2.3). `RuntimeDiagnostics collections` keeps its five
fields, which `gc_costs` and `diag.collections` read. The field names are corpus choices.

**D.6 Images.** A weak or ephemeron object saved and restored keeps its format and its live
referents, since the save collects first; the loader validates kind 5 as it validates pointer
objects, and `manytalk inspect` lists the new kind; the symbol table is saved compacted; and the
save's collection reclaims the unreachable idle actors before the idle accepting ones are written
(ADR-017 H as amended). `Heap::load` relocates through `copy`, so the policy and the fixpoint run
at load too: there the leader holds every application weak object and every ephemeron strongly —
the save cleared what nothing reached, and no attempt or lend exists yet —, applies the runtime's
treatment to its own tables, the symbol table's compaction included, and the persisted roots keep
the restored idle actors until the first collection of the run. Two builds stay byte-identical, the
boot phase and its collections being deterministic.

### E. Corpus adoption now

**E.1 The survey** — `grep -rn -i -E 'registry|cache|subscri|dependent' corpus`, the structures the
brief names, and every `IdentityDictionary`, `IdentitySet` and class-side or service table of the
kernel:

| Place | Verdict | Reason |
|---|---|---|
| `ServiceSubscribers` (`TranscriptService`, `SystemChangeNotifier`): actor subscribers | no | a subscriber actor is a participant whose turns may have effects (a logger writing a file); it is dropped when its actor terminates (`ActorUnavailable` at the next publication); held weakly, a live subscriber would stop receiving at a moment a collection chooses |
| the same: queue subscribers | no | the queue's cells may still be read through a reference other than the subscribed one (`readOnly` derives a new `SharedReference`), so dropping the subscription when the subscribed reference dies could lose output someone reads; a session unsubscribes in its `ensure:`, which every termination runs (Companion §1.1) |
| `SystemChangeNotifier`'s `methodChanges` | no | keyed by names (`{ className. side. selector }`), which are values |
| `TranscriptStream`'s listener registry | no | an explicit `removeListener:`; region 0, where a weak structure holds strongly (C.2) |
| `SharedCache`, `SharedDictionary` | no | shared storage (C.2); keys compared by `=`, values held strongly anyway (A.3) |
| `ToolSession`'s inspected objects | no | handles the page names (ADR-021 D.3), bounded by `inspectedObjectsLimit` and released by `inspect.release`: strong by design; inspecting a weak object's fields keeps their referents while the page holds the handles, a diagnostic's effect (§21.6) |
| WS-E9.0's session table | no | explicit lifetimes (D42: the grace period, a running evaluation, the takeover) |
| `HttpServer`'s connection table | no | one entry per open connection, removed when its task finishes (`pruneFinished`) |
| `PackageManager`'s `versions`, an `IdentityDictionary` keyed by class | no; revisit with class unloading | classes are held by the class table, a root of every collection (`gc.rs`, `self.classes.trace`), so a weak key could never clear |
| `PackageManager`'s `packages`; `SystemDictionary` | no | keyed by names, which are values; explicit removal; sealed bindings (ADR-014) |
| WS-E9.1's selector index (round 2) | no | maintained exactly by the one writer at every installation and removal (ADR-022 J row 7); keyed by Symbols, which are values |
| the symbol table | W2 (W2.3, D.3) | interning is unobservable, and a long session interns without end |
| the actor table and `ActorReference`'s class comment | W2 (W2.3, D.4) | the wait ADR-017 recorded |
| `manytalk test`'s close of idle actors | W2 (W2.3; question 6 as decided, D47) | the runner relies on weak references: W2.3's reclamation ends the close, D18's clean-up, which stays until then |
| `World`'s two weak tables, `IdTable` | already weak | the runtime policy (B.2), unchanged |
| `docs/use/compatibility-plan.md` | W1 (E.3) | no row covers weak collections, dependents or finalization |
| `Examples-ProgrammingModel` | W2.1 | one example: a registry of identity objects that forgets them, its test forcing a collection |

So the corpus of 0.1 needs no weak structure today: its tables hold participants with explicit
lifetimes, or are keyed by values or by classes, which never die. What it lacked is the means to
write a registry that does not keep its objects alive; W1 provides it, and E.2's rule decides each
later case.

**E.2 The rule for corpus work.** W1 sends this paragraph for `corpus/README.md`'s conventions,
where corpus reviews read P8–P11:

> **Weak references (ADR-023).** A corpus structure holds an entry weakly — in a `WeakIdentitySet`,
> a `WeakIdentityKeyDictionary` or a `WeakArray` — when the entry is about an identity object whose
> lifetime its other holders decide (metadata attached to an object the structure does not own, a
> registry or index whose entries must go with their objects, a cache of derived data keyed by an
> object), and when losing the entry once nothing else holds the object is invisible through the
> structure's protocol, its size and enumeration aside. Weakness works where the structure is
> private: in a process's or an actor's state, or in a `local` binding's value; one bound in
> class-side state or a global lives in region 0 and, in M8, holds strongly (ADR-023 A.4: not
> promised), as one in a shared region or in lent storage does. A structure holds an entry strongly
> when the entry is a participant its registration keeps alive (a subscriber, a listener, a
> session, a handle a tool hands out, pending work), when the protocol has an explicit removal, or
> when the entry must live until a declared lifecycle step (a `close`, the end of a grace period).
> A weak structure refuses values, which have no lifetime to end (ADR-023 A.3, D47), and nothing
> is finalized: an object that owns an external resource closes it through its own lifecycle
> protocol, never because it became unreachable.

**E.3 Compatibility rows** (numbered 37 to 41 since 2026-10-30, when D47's note on values took row
36). W1 sends them for `docs/use/compatibility-plan.md` (ADR-022 L.7: `docs/*` is WS-H2's, every stream
sending its rows):

| # | Area | Classic behaviour | ManyTalk behaviour | Bridge idea (compatibility parcel) | Status |
|---|---|---|---|---|---|
| 37 | Weak collections | `WeakArray`, `WeakSet`, `WeakIdentitySet`, `WeakKeyDictionary`, `WeakIdentityKeyDictionary`, `WeakValueDictionary`, `WeakOrderedCollection`; strong and weak slots mixed in one object (Pharo's layouts); weak classes subclassed freely | `WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary` (ephemeron-keyed) and `Ephemeron` in the kernel; identity-compared only; values refused at the store (D47); a `#weak` class has no named slots; `WeakArray` and `Ephemeron` take no subclass in M8; derived collections strong (ADR-023) | the equality-keyed and weak-valued variants built on the kernel's | kernel; the variants deferred |
| 38 | Finalization | `finalize`, `WeakRegistry`, `FinalizationRegistry`, `toFinalizeSend:to:with:`, executors: code runs when an object dies | no finalization (Companion §1.4); a resource is closed by its lifecycle protocol (`ensure:`, `close`) | none — intentional | none |
| 39 | Dependents | `addDependent:`, `changed:`, `update:`, a global weak table of dependents (`DependentsFields`) | no dependents mechanism in the kernel; services publish to explicit subscribers (`ServiceSubscribers`); a global table cannot hold process-owned models (region 0 is boundary validated, ADR-011 E.3) | a per-model dependents protocol (a `Model` keeping its own list) | deferred |
| 40 | Weak subscriptions | `WeakMessageSend`, an announcer's `weak` subscriptions | subscriptions are explicit and strong (`subscribe:`, `unsubscribe:`): a subscriber is a participant | none — a weak subscription would drop a live subscriber at a collection's moment | none |
| 41 | The symbol table | `Symbol allSymbols`, `Symbol lookup:`, `findInterned:`; Symbols interned for good | interning is unobservable (Symbols are values); no enumeration or lookup; a Symbol nothing uses is dropped (ADR-023 D.3) | `Symbol lookup:` answering an interned Symbol or `nil`, if ever needed | deferred |

**E.4 The staged-conformance statement.** The statement of 0.1 does not mention weak references,
and it need not list them: they are part of the reference language, not a facility left out. Its
change for 0.2 was WS-D8.1's (ADR-022 A.3); its final text, WS-H2.2's (L.5), gains one sentence
among "Three things the statement also says": weak references are ADR-023's; in 0.2 their
structures hold strongly in shared storage, in lent regions and while their owner is inside a
transaction; and ManyTalk has no finalization and no instance enumeration, which §28.4 names beside
them. Under B.4's cuts the sentence says what the cut leaves strong: with W2 missing entirely, that
weak collections hold every entry strongly; with W2.1 alone, that `WeakIdentityKeyDictionary` and
`Ephemeron` hold their entries strongly; without W2.3, that the symbol table keeps every Symbol and
an idle actor nothing reaches is not reclaimed. `StagedConformance current` gains no field.

### F. Conformance and tests

**F.1 Four hand-chosen rows**, since §28.4 is prose and the matrix has none — three on weak slots,
which W2.1 seeds, and one on ephemerons, which W2.2 seeds, so that each slice's clearing ships with
its row whatever B.4's cuts leave:

| Row | Text | Seeded by |
|---|---|---|
| `R-28.4-01` | A weak slot never exposes a discarded allocation: after an attempt that stored its own allocation into one aborts or retries, the slot answers what it held before the attempt or `nil`, never the discarded object, before and after a collection | W2.1 |
| `R-28.4-02` | A weak reference never exposes a provisional allocation, and no execution observes a clear its own view cannot explain: an attempt's reads of a weak slot, and a borrower's reads of lent storage, are explained by one state, and a slot that a validating reader may read is never cleared without that reader's validation seeing it | W2.1 |
| `R-28.4-03` | Weak-slot observations have a legal reference explanation: a weak slot is cleared only when nothing outside it reaches its referent; a value is never cleared; a cleared slot stays `nil` until a store | W2.1 |
| `R-28.4-04` | Ephemerons have a legal reference explanation and expose no discarded allocation: an ephemeron's value is kept while its key is reached from elsewhere and cleared with it, a value that reaches its own key not keeping it; an ephemeron whose key is a value is never cleared; after an attempt that stored its own allocation into one aborts or retries, it holds what it held before the attempt or is cleared, never the discarded object | W2.2 |

They are **stage 1** rows, as `R-1-01` and `R-21.1-01` to `R-21.1-08` are: no stage-1 plan exists,
so no plan or vocabulary changes, and every `--stage N` gate requires them, the stage-6 gate inside
the release gate included; their transactional legs use stage-5 facilities, as the statement's
rows use later stages'. Each slice seeds its rows in `tools/spec_matrix.py`'s `SEEDED` (group
`reflection`, located at §28.4's heading) — a small change to WS-D8's file, as slice C8.0 seeded
`R-1-01` — with their tests passing, never as rows a gate meets `missing`. Their tests are
`Conformance-Execution.WeakReferencesTest`, under both executors and in the gates' soaks.

**F.2 Unit tests.**

- SUnit in `Kernel-Tests`: W1 adds `WeakArrayTest`, `WeakIdentitySetTest`, `EphemeronTest` and
  `WeakIdentityKeyDictionaryTest` (the protocol, identity, `nil`, values, the snapshots, simulated
  clears, the refused subclasses) and three `IterableContractTest` fixtures, none asserting that an
  entry nothing else holds survives; W2.1 adds the array's and the set's clearing legs (after
  `collectGarbage` a helper's referent gone, held entries and values kept, every probe path after a
  clear; region 0, a shared region, a lent region and a lease's storage strong; strong inside
  `Transaction atomic:` across a forced collection), W2.2 the dictionary's and the ephemeron's
  (cycles, chains), and W2.3 `ActorReclamationTest`'s legs (D.4) and `RuntimeTablesTest`'s (D.3).
- Rust: `mt-heap` (`tests/properties.rs`: the policy table under a policy function standing for the
  tables; the fixpoint — a chain, a value reaching its own key, a key reached only through another
  ephemeron's value, a value key, a key in a discarded chunk, ephemerons in an attempt's chunks;
  the load's strong treatment; kinds 4 and 5 through save and load), `mt-boot`
  (`tests/image_round_trip.rs`: kind 5, layout 10), `mt-ledger` (ephemeron roots: an unreached idle
  actor reclaimed, a reached one kept, a busy one traced strongly, a stale id refused, the full
  table collecting only with idle unheld records) and `mt-interp` (the symbol table: a Symbol
  dropped and interned again, a search across a collection, the grower under concurrent interning).
- `MANYTALK_GC_STRESS=1` over the weak suites, `Conformance-Execution` and the actor suites under
  the reference executor, `=3` under the parallel one (seeds 1–3); the weak suites with `--level0`
  under both executors; in the fault-injection build, a weak set's or dictionary's growth refused
  by `RuntimeFaultInjection` leaves it unchanged.
- No `mt-conformance` row: the gates' soaks run `Conformance-Execution`.

### G. Slices, rounds and versions

**G.1 The stream letter is `WS-W`** (weak references), its slices named after the steps: WS-W1.1
for W1; WS-W2.1, WS-W2.2 and WS-W2.3 for W2 (question 9).

**G.2 WS-W1.1 — the corpus concept** (size M; corpus, documents and A.6's refusals). Files: the
four classes in `corpus/Kernel-Collections` (`WeakArray.class.st`, `WeakIdentitySet.class.st`,
`Ephemeron.class.st`, `WeakIdentityKeyDictionary.class.st`) and the package's comment; F.2's tests
in `corpus/Kernel-Tests`; A.6's refusals — of `#weak` and `#ephemeron` until their slices, and of
subclasses of `WeakArray` and `Ephemeron`, recognised by their sealed global names — in the boot
planner (`crates/mt-boot/src/plan.rs`), the Tonel reader (`crates/mt-syntax/src/tonel.rs`),
`ClassDefinitionReader` (a small change sent to WS-B8) and the run-time definition
(`parse_definition`); ADR-010's row (A.5); the rows it sends to WS-H2 — E.2's paragraph
for `corpus/README.md` with the package list, E.3's rows for `docs/use/compatibility-plan.md`, the
glossary's *weak reference* and *ephemeron*, the CHANGELOG. It verifies both suites (only the new
tests added), `manytalk lint corpus` (the comments), the corpus and temporaries tests of `mt-boot`
(`cargo test -p mt-boot --test corpus`, `--test temporaries`), the fixpoint of
`manytalk verify corpus <image> --fixpoint` (0 differences), the refusals and the simulated
clears.

**G.3 WS-W2.1 — the weak policy** (size M), at runtime layout version 10.

- Rust: `crates/mt-core/src/layout.rs` (`RUNTIME_LAYOUT_VERSION` 10); `crates/mt-heap/src/gc.rs`
  (the policy in the scan and in `process_weak`, `copy`'s policy parameter, the load's strong
  treatment); the leader's policy function — the tags of region 0 and the shared regions, the lent
  regions and those of the domains inside attempts (C.3) —, a small change sent to WS-L for
  `crates/mt-interp/src/lib.rs`, with accessors in the authority tables and for the running
  processes' attempts; W1.1's refusal of `#weak` lifted (`crates/mt-syntax/src/tonel.rs`,
  `mt-boot`'s planner and `define_class`, `parse_definition` with `DefinedShape::Weak`).
- Corpus: `WeakArray`'s `#type : #weak`; `ClassDefinitionReader`'s rule (a small change sent to
  WS-B8); `PackageManager class >> definableTypesOf:` and `shapeOfType:`;
  `RuntimeDiagnostics weakReferences`' first field and its `corpus/PRIMITIVES.md` row (small
  changes to WS-L's files); W1's tests' clearing legs for the array and the set;
  `Conformance-Execution.WeakReferencesTest` for `R-28.4-01` to `-03`; E.1's example.
- Elsewhere: the three rows in `tools/spec_matrix.py`; the version's tests
  (`crates/manytalk/tests/cli.rs`, `crates/mt-boot/tests/image_round_trip.rs`,
  `tools/tests/test_package.py`); the notes in ADR-001, -005, -010, -015, -019, -021 and -022; the
  rows for `docs/understand/architecture.md`, `docs/maintain/development.md` (`version`, `inspect`) and the CHANGELOG.
- It verifies F.2's tests for the policy, `MANYTALK_GC_STRESS`, the transaction selection over 100
  parallel seeds, both suites' counts, the image round trip and two byte-identical builds, the
  weak suites under `--level0`, `gc_costs --only heap,roots` within noise for a heap without weak
  objects, the fault-injection build's suite, and the stage-6 gate over 100 seeds as a rehearsal,
  its three rows passing.

**G.4 WS-W2.2 — ephemerons** (size M). Rust: `crates/mt-core/src/header.rs` (`Format::Ephemeron`);
`crates/mt-heap/src/gc.rs` (the indexed fixpoint, the ephemeron roots' interface, the counter),
`space.rs`, `image.rs` (the loader) and `lib.rs` (`complete_value`'s refusal); D.1's harness,
`crates/mt-heap/tests/ephemeron_costs.rs`; the shape, W1.1's refusal of `#ephemeron` lifted, in
`mt-syntax`, `mt-boot` (`heap_format`, the lowering, `inspect`) and `parse_definition`. Corpus:
`Ephemeron`'s `#type : #ephemeron`, `ClassDefinitionReader`'s rule (sent to WS-B8),
`Behavior >> instanceShape` (`behaviorInstanceShape` answers `#ephemeron`),
`ToolSession >> typeOfShape:`, `PackageManager class >> shapeOfType:`, `weakReferences`' second
field, the dictionary's and the ephemeron's clearing legs, and `R-28.4-04` with its row.
It verifies D.1's criterion (a chain and a fan at 10⁴ and 10⁵ ephemerons), C.1's `Plain` loop
within noise (`tx_costs --only plain`) since a new format kind once cost it 3.3 % (ADR-001's
amendment of WS-A11.3), the weak suites under `--level0`, `MANYTALK_GC_STRESS`, the image round
trip, and the rows for `docs/use/web-tools.md` (its list of `#type`s) and `docs/understand/architecture.md`.

**G.5 WS-W2.3 — the runtime's weak structures** (size M). Files: the symbol table's treatment and
compaction (`crates/mt-heap`'s round after the weak pass; `crates/mt-interp/src/runtime.rs`'s
`intern` and `grow_symbols` with D.3's grower under the lock; `crates/mt-boot/src/live.rs`'s
search) with D.3's audit of the 12 lookups; the actor table (`crates/mt-ledger/src/actors.rs`: the
trace's split, the reclamation at the stop, the count of idle unheld records, `reserve_actor`'s
collection and retry, with the executor's small part in `mt-interp`); `ActorReference`'s class
comment; `weakReferences`' last two fields; F.2's tests; the notes in ADR-005 (the symbol table)
and ADR-017 (D17's wait ended); and the rows for `docs/understand/architecture.md`, `docs/maintain/development.md`
(the runner's close and its reason) and `SECURITY.md`'s known limits ("an actor spawned from the
workspace and never closed stays …": an idle one is now reclaimed, a request cycle's actors still
stay), which WS-H2.2 writes after the slice's report (ADR-022's notes of slice H2.1). It verifies
`ActorReclamationTest`, `RuntimeTablesTest` and the actor suites under `MANYTALK_GC_STRESS`; the
stage-3 soak selection over 200 parallel seeds at the default `--ledger-actors`, with the runner's
close and once without it (as data); `manytalk inspect` of a fresh image (its actors and Symbols)
and two byte-identical builds; and `crates/manytalk/tests/serve.rs` (an evaluation's idle actors
reclaimed after a collection, by `diag.actors`' counts).

**G.6 Placement** (the integrator's question; question 8).

- **W1.1 opens round 2**: small and almost all corpus, it merges first, so that round 2's corpus
  work can use the classes.
- **W2.1, W2.2 and W2.3 follow in round 2, in that order.** W2.1 starts after WS-A12.3 has merged:
  A12.3's census and the policy change the same parts of the copy (`fwd`, `Copier`, `copy`'s
  signature, `Collected`, `collect_world`), so W2.1 builds on the census rather than beside it.
  W2.2 needs W2.1's policy; W2.3's actor table needs W2.2's ephemeron roots, while its symbol table
  may start beside W2.2.
- **W2 gates only WS-P2.3's baseline on the candidate and the release gate.** WS-D8.2's stage-7
  gate rehearsal and WS-P2.2's go/no-go do not wait for it: the new rows are seeded only with their
  tests passing, and the go/no-go compares the flag on and off on one collector, whichever it is;
  the baseline P2.3 takes, and the release, must see the collector as it ships. If round 2 runs
  late, W2's remaining slices move to round 3 before P2.3; if W2 cannot make the release, 0.2 ships
  W1 (B.4).

**G.7 Shared files with ADR-022's slices** (L.7):

| File | ADR-022's owner | ADR-023 |
|---|---|---|
| `crates/mt-heap/src/gc.rs` | WS-A12.3 (the census in the copy) | W2.1 (the policy, `copy`'s parameters), W2.2 (the fixpoint), W2.3 (the symbol table's round): after A12.3, rebasing on its census |
| `crates/mt-heap/src/lib.rs`, `space.rs`, `image.rs`, `handshake.rs` | WS-A12.3 (`collect`); L's `begin_level0_attempt` landed with M8.0 | W2.1 (the load, the running processes' attempts), W2.2 (kind 5's words, the loader), W2.3 (the symbol table's round) |
| `crates/mt-core/src/header.rs`, `layout.rs` | — | W2.1 (layout 10), W2.2 (kind 5) |
| `crates/mt-authority/src/grants.rs`, `tables.rs` | WS-A12.2 (the range index), WS-A12.3 (the reissue) | W2.1: accessors for the lent regions and a tag's domain, after them |
| `crates/mt-sched` | WS-A12.1 (the drivers), L (the helper entry) | W2.1: an accessor for the attempts of running processes |
| `crates/mt-ledger/src/actors.rs` | — (WS-A12.1's claims are in `scopes.rs`) | W2.3 |
| `crates/mt-interp/src/runtime.rs` | — | W2.3 (`intern`, `grow_symbols`) |
| `crates/mt-interp/src/lib.rs` | WS-L | W2.1 and W2.3: small changes sent to WS-L (the policy function, the ephemeron roots' callback) |
| `crates/mt-interp/src/primitives/system.rs` | — | W1.1 (the subclass refusal; `parse_definition` already refuses both shapes), W2.1 and W2.2 (the shapes admitted, `weakStats`) |
| `corpus/System/RuntimeDiagnostics.class.st`, `corpus/PRIMITIVES.md` | WS-L (L1.2's rows in round 2) | W2.1 to W2.3 send `weakReferences` and `weakStats`' row |
| `corpus/System/PackageManager.class.st` | WS-E9.1 (the selector index, round 2) | W2.1 and W2.2: `definableTypesOf:` and `shapeOfType:`, small changes beside E9.1's |
| `corpus/Web-Tools/ToolSession.class.st` | WS-E9.1, WS-E9.2 (round 2) | W2.2: `typeOfShape:`, a small change |
| `tools/spec_matrix.py`, `conformance/matrix.toml` | WS-D8 | W2.1 sends three rows, W2.2 the fourth |
| `corpus/Kernel-Compiler/ClassDefinitionReader.class.st` | WS-B8 (`corpus/Kernel-Compiler`) | W1.1 (the refusals of A.6), W2.1 (`#weak` admitted), W2.2 (`#ephemeron` admitted): small changes sent to WS-B8 |
| `crates/mt-syntax/src/tonel.rs`, `crates/mt-boot/src/plan.rs` | stream B (`mt-syntax`, `mt-boot`), WS-B8 in M8 | W1.1 (the refusals), W2.1 and W2.2 (the shapes admitted): small changes sent to WS-B8 |
| `crates/mt-heap/tests/ephemeron_costs.rs` | — (new) | W2.2: D.1's harness, beside WS-P2's benches, which no W slice changes |
| `corpus/Kernel-Collections/*`, `corpus/Kernel-Tests/*` | — | W1.1, with W2's clearing legs |
| `docs/*` (`compatibility-plan.md` and `corpus/README.md` included) | WS-H2 | every W slice sends its rows |

**G.8 Versions** (ADR-022 M). Image format 1 and bytecode 2 are unchanged; the runtime layout
version becomes 10 with W2.1 (question 3), so the release prints
`manytalk <version> (image format 1, bytecode 2, runtime layout 10)`, its version question 11's.
Images of layout 9 are refused by `verify` and rebuilt by `manytalk build`, as at every layout
change — and since `run`, `test` and `serve` load an image without comparing the layout version, a
binary of layout 10 needs a fresh image: swapping a long-running server's binary means building its
image again, and an older binary must not be given a newer image.

*Amended on 2026-12-27 (ADR-005's note on runtime layout 16):* `run`, `test`, `serve` and `mcp`
compare the layout version now, and the bytecode version with it, and refuse an image of another
one, older or newer, with the remedy, as they refuse another image format (D201 (1)). That they did
not was a statement of what the loader did, here, in the Context and in D.2, and left the care to
whoever swaps a binary. It was not enough: the format moves only when somebody sees that an image
would be misread, and two lines of development had format 4 at the same time with layouts 15 and 16,
and a binary of the second would have opened an image of the first and answered `nil` from it. The
layout version is the finer number and was in the image all along. A server's binary still needs a
fresh image; without one it does not start. `inspect` reads an image of another layout and notes the
difference, and `verify` reports the mismatch, as before.

## Consequences

- A program can keep data about objects without keeping the objects: registries, property tables
  and caches keyed by identity, on `WeakIdentitySet` and `WeakIdentityKeyDictionary`. Idle actors
  nobody can reach are reclaimed, so a long `serve` no longer accumulates them, and a Symbol
  nothing uses goes.
- The corpus needs no revision between the steps: W2 changes no protocol of the four classes, only
  their two `#type` lines and the readers', the tools' and the diagnostics' handling of the shapes
  (B.1); code written against W1 keeps its meaning, and no subclass of `WeakArray` or `Ephemeron`
  exists for W2 to reinterpret.
- In M8 the runtime holds strongly in shared storage, in lent regions and leases' storage, and
  while an owner is inside a transaction, so that no validating reader, no borrower and no attempt
  sees a clear (§16.3, §28.4); the contract leaves those places open for a later record.
- Every collection does a little more: a policy lookup per weak object, the indexed fixpoint per
  deferred ephemeron, a pass over the symbol table. A heap without weak objects pays the symbol
  pass and an empty index's test only; W2.1 to W2.3 measure them against `gc_costs`, and P2.3's
  baseline is taken after them.
- One layout change in M8 (question 3): images of layout 9 are rebuilt, and a server's binary is
  swapped only with a fresh image.
- No finalization: an application that needs disposal uses a lifecycle protocol, as the Companion
  requires.

## Alternatives

- *W1 truly weak for the array and the set* (question 1): the policy would come first, in round 2's
  opening slice, after WS-A12.3 in `gc.rs`; the gain, round 2's code meeting clears a few days
  earlier, is small, since nothing in round 2 needs one.
- *Values refused* (question 2): `weakArray at: 1 put: 3` would fail, unlike in every Smalltalk,
  and a value embedding an identity object would still need a rule.
- *Pharo's mixed layout* (named slots strong, indexed slots weak): the collector would read each
  weak object's class for its count of named slots; A.2's shells give the same with no change to
  the copy.
- *Subclasses that inherit `#weak` or `#ephemeron`* instead of none in M8: the readers would compute
  a class's shape from its superclass chain and refuse named instance variables under `#weak`; a
  later record's, when an application needs a subclass.
- *Ephemerons over existing formats* (two weak arrays with a class marker, or a header bit): any
  marker that travels in an image is read by older binaries, so the layout changes either way, and
  a header bit would spend one of ADR-006's two reserved bits.
- *An unindexed fixpoint*, rescanning the deferred ephemerons after each drained scan: quadratic for
  a chain, seconds of pause at 10⁵ entries (§29.1).
- *The symbol table's grower checking the collection count* instead of copying under the lock: as
  sound, but a second rule for one structure where `LiveHeap` already shows the simple one.
- *Mourning*, as Pharo and VisualWorks queue a dead key's ephemeron for a finalization process: that
  is finalization (Companion §1.4); clearing in the collector needs no process.
- *Weak objects refused in shared storage* (question 4): an error at an allocation that is harmless
  when the structure holds strongly. *Weak shared storage* by orec bumps at the stop: a later
  record, which A.4 permits.
- *Pinning an attempt's weak reads* (question 5): precise, but a format test on every owned read
  inside attempts, which `tx_costs` would bear, and lent regions would still need the rule.
- *W2 at layout 9* (question 3): a binary of layout 9 would load a W2 image and clear its weak
  objects' values and shared slots, which only `verify` would report.
- *Weak subscriptions in `ServiceSubscribers`, a weak inspector, weak sessions*: E.1's verdicts.
- *Soft references*, cleared under memory pressure: no requirement asks for them, and `SharedCache`
  and the services cover caches.

## Amendments to earlier ADRs

Notes in this record's commits, as pointers: ADR-001 (the policy and kind 5 proposed), ADR-005 (the
M1b note on `#ephemeron` superseded, layout 10 proposed), ADR-010 (the weak tier proposed) and
ADR-017's D17 amendment (W2.3 proposed). With the slices, each amending what it builds: ADR-001 and
ADR-005 (the policy and layout 10 — W2.1; kind 5 — W2.2; the symbol table's treatment — W2.3),
ADR-010 (the tier row — W1.1), ADR-011 (the world's weak tables under the runtime policy — W2.1),
ADR-015 (§1: a weak slot is a plain access of its region, and a clear is a write inside the
collection round, H2 — W2.1), ADR-017 (the D17 amendment's wait ended; `ActorReference`'s contract
— W2.3), ADR-019 (C.2: weak slots undo-logged as owned slots; the policy's attempt rule — W2.1),
ADR-021 (the run-time refusal of `#weak` and `#ephemeron`, slice A11.1's notes for WS-C8.2, lifted
— W2.1, W2.2) and ADR-022 (C.4 needs no new guard; M.2's version line — W2.1).

## Open questions (defaults apply until decided)

The administrator's:

1. **The two steps' split** (B.1). Default: W1 holds every entry strongly and adds only A.6's
   refusals in Rust; W2 makes every part weak. Alternative: W1 truly weak for `WeakArray` and
   `WeakIdentitySet`, B.2's policy moved into W1 — and with it runtime layout version 10 (D.2),
   which W1 would then bring into round 2's first slice.
2. **Values in weak structures** (A.3). Default: held strongly. Alternative: refused at the store.
3. **Runtime layout version 10 in M8, and ephemerons** (D.1, D.2). Default: layout 10 with W2.1's
   policy, ephemerons with W2.2. Alternatives: no heap ephemeron in M8 — `Ephemeron` keeps W1's
   strong hold until a later layout change, and `WeakIdentityKeyDictionary` either does too or
   holds its keys weakly and its values strongly, an entry whose value reaches its key then never
   cleared —, still at layout 10; or W2 at layout 9, which would let a binary of layout 9 load a W2
   image and clear its weak objects' values and shared slots, only `verify` reporting it (not
   recommended).
4. **Weak structures in shared storage** (C.2). Default: in M8 they hold strongly, which A.4 does
   not promise. Alternatives: refused at allocation in region 0 and in shared regions; weak shared
   storage by orec bumps, a later record.
5. **Transactions and lent regions** (C.3). Default: in M8 a weak structure holds strongly while
   its owner is inside an attempt or its region is lent, computed once per collection with no
   access path changed. Alternative: an attempt pins what it reads through a weak slot.
6. **The runner's close of idle actors** (D.4). Default: kept (D18). Alternative: removed once W2.3
   reclaims, the soak's actor records then bounded by collections.
7. **The weak symbol table** (D.3). Default: in W2.3, with the grower copying under the lock.
   Alternative: Symbols kept for the session, a known limit of 0.2.
8. **Placement and the cut** (G.6, B.4). Default: WS-W1.1 opening round 2; WS-W2.1 after WS-A12.3,
   then WS-W2.2 and WS-W2.3, in round 2; W2 gating only WS-P2.3 and the release gate, moving to
   round 3 before P2.3 if late; a slice that cannot make the release cut as B.4 names it — W2
   entirely, W2.2 and W2.3, or W2.3 alone —, the statement saying what stays strong.
9. **The stream letter** (G.1). Default: `WS-W`. Alternative: W1.1 to `WS-C` and W2's slices to
   `WS-A`.
10. **The rows** (F.1). Default: four hand-chosen rows at stage 1, three seeded by W2.1 and one by
    W2.2. Alternative: unit tests only.
11. **The release's number** (G.8; ADR-022 M.1, D40 question 3, D45). Weak references are a new
    facility — four kernel classes, a collector policy, runtime layout 10 —, which by ADR-022 M.1's
    own reason ("a new facility behind a flag is a minor version") makes a minor release; D40's
    question 3 (0.1.1 if the Level 0 flag goes) predates D44. Recommendation: **0.2.0 whether or
    not the flag is kept**. Decided so, it changes ADR-022 M.1 (0.1.1 when the flag goes) and L.6's
    branch for a removed flag (L1.3, P2.3, the gate, `0.1.1`), which would end in 0.2.0; D45's
    conditional, whose "0.1.x stays current if M8 ends with 0.1.1" no longer arises, so that 0.2.x
    alone is supported; and WS-D8.2's step of the release gate that reads the release's version
    (ADR-022 K, step 8), which expects 0.2.0 in both cases. Alternatives: 0.1.1 if the flag goes,
    shipping a new facility and a layout change in a patch release; or weak references held back
    from a 0.1.1 to the next minor release.

Corpus choices, open to the administrator's taste without changing the design: the class names,
`isCleared`, `RuntimeDiagnostics weakReferences` with its fields and the primitive `weakStats`, the
test classes' names, and the rows' group `reflection`.

## Review and revision (2026-10-29)

The independent review of ef0f8a1 (against main 6bc9e11) judged the record mergeable as Proposed
after its blocking and four major findings were fixed; every finding was accepted and is resolved
here.

- **B1, the W1 contract was not final.** A.4 now promises items 1–6 only, "may vanish at any
  collection" throughout, and states the strong holds as what M8's runtime does, not a promise;
  `R-28.4-02` states the requirement, not the mechanism (F.1); `WeakArray` and `Ephemeron` take no
  subclass in M8, refused by every reader from W1 on (A.6, G.2); the set's marker is held by a
  sealed class-side constant (A.7); B.1 lists everything W2 changes besides the two `#type` lines;
  no W1 test asserts that an unheld entry survives (A.7, F.2).
- **M1, the symbol table's grower.** D.3 makes W2.3 copy under the lock, as `LiveHeap` does, with a
  GC-stress test of concurrent growth.
- **M2, the quadratic fixpoint.** D.1 indexes the deferred ephemerons by key, consulted in `fwd`,
  and states a criterion for chains and fans at 10⁴ and 10⁵ entries.
- **M3, versions.** The release's number is question 11, recommended 0.2.0 whatever the flag; D.2
  moves the layout with the policy itself, since the loader does not compare it, and question 3's
  alternatives say what layout 9 would cost; G.8 says a server's binary needs a fresh image.
- **M4, placement and shared files.** W2 gates only P2.3 and the release gate; W2.1 is split into
  the policy (W2.1) and ephemerons (W2.2), the old W2.2 becoming W2.3; W2.1 follows A12.3, whose
  census changes the same parts of the copy; G.7 adds the round-2 overlaps and gives the documents
  to WS-H2.
- **Minors.** B.3 and C.5 name the strong cases; A.5 and ADR-010's note name ADR-010's sense of an
  immutable read; D.3's audit is 12 sites in 11 files; ADR-005 gets a pointer; E.4 names D8.1 and
  H2.2; B.2's table gives a lease's storage, escrow, retired and discarded regions their rows; E.2
  says where weakness works; D.6 covers the load's copy; G.4 adds the `Plain` loop and a
  `--level0` leg; D.4 rests on reclamation (Companion §1.4, §15.8) and collects on a full table only
  with idle unheld records. Nits: ADR-017's note reads "that nothing holds"; §16.2 for covered
  state; C.1 cites §4.1; E.1 lists `SystemChangeNotifier`'s `methodChanges`.

**The re-check** (of 0254dd5): every finding resolved, the record mergeable as Proposed, with six
minor items folded in here. (1) F.1 has four rows: W2.1 seeds the three on weak slots, W2.2 the
fourth on ephemerons, so each slice's clearing ships with its row. (2) B.4 and E.4 name the partial
cuts — W2.1 alone, W2.1 and W2.2 without W2.3 —, and D.2 says kind 5 shares layout 10 only if W2.2
merges before the release, images being rebuilt across the window, layout 11 otherwise. (3) A.6:
W1.1 refuses `#weak` and `#ephemeron` in every reader until their slices, since the boot planner,
the Tonel reader and `ClassDefinitionReader` accept `#weak` today, and the readers recognise
`WeakArray` and `Ephemeron` by their sealed global names; G.2 and G.7 add the readers' files,
WS-B8's `ClassDefinitionReader` among them. (4) D.1 and G.4 name the criterion's harness,
`crates/mt-heap/tests/ephemeron_costs.rs`, WS-P2's benches unchanged. (5) Question 11 names what it
changes: ADR-022 M.1 and L.6's 0.1.1 branch, D45's conditional and WS-D8.2's version step. (6) The
cross-references renumbered with the split, question 1's alternative bringing layout 10 into W1,
and E.2's strong hold marked as M8's, not promised.

## The administrator's decisions (D47, 2026-10-30)

The administrator decided the eleven questions on 2026-10-30 (D47), after this record was merged as
Proposed (main b6ca973) and M8's round 1 had closed (main c75a80c): nine as the record proposed or
recommended, questions 2 and 6 otherwise, in their words below; the corpus choices stand as written.
The sections named read with these decisions: each slice amends the text it builds (G), and the
integrator applies the decisions to the slices' briefs.

1. **The two steps' split** (B.1). *Decided*: as proposed — W1 holds every entry strongly and adds
   only A.6's refusals in Rust; W2 makes every part weak.
2. **Values in weak structures** (A.3). *Decided otherwise: refused at the store.* The
   administrator: "there is no use in having weak references to values in ManyTalk. We should refuse
   them and take a note for the compatibility package." No weak position ever holds a value. A store
   that would make a value the referent of one fails before any change, as `add: nil` does (A.3;
   W1.1 words the message): `WeakArray >> at:put:`, `with:`… and `withAll:` refuse every value but
   `nil`, a slot written `nil` being empty as a cleared one reads; `WeakIdentitySet >> add:` and
   `withAll:` refuse a value; `Ephemeron key:value:` refuses a value key, and
   `WeakIdentityKeyDictionary >> at:put:` and `at:ifAbsentPut:` a value key. A value that embeds an
   identity object is refused like any other: the structure holds the identity object itself. Those
   positions alone are weak: an ephemeron's value part and a dictionary's values take any object, a
   value included, held while the key lives. A lookup takes any object and answers as for one never
   stored (`includes: 3` is false, `at: #a ifAbsent:` evaluates the block). In W1, where `WeakArray`
   and `Ephemeron` have ordinary shapes, the classes' methods refuse; from W2.1 the store primitives
   on a `#weak` object, and from W2.2 a store into an `Ephemeron`'s key, refuse a value as well, so
   that reflection (`basicAt:put:`, `instVarAt:put:`) cannot place one either. B.2's "a value
   referent kept" and D.1's key that is "an immediate, `nil` or a value" stay as the collector's
   defence and the runtime tables' case, never reached through the corpus. Read with it: A.3's third
   bullet, refused for the reasons it gives (a value has no allocation lifetime, and clearing one
   would expose allocation identity, §1.2); A.2's protocols with the refusals; F.1's rows,
   `R-28.4-03` stating that a store into a weak slot refuses a value and `R-28.4-04` that an
   ephemeron's key is never a value; F.2's tests (each store and constructor refusing a value,
   `nil`'s two cases, an ephemeron's value part and a dictionary's value of every kind accepted, the
   lookups); E.2's paragraph, as amended; E.3's row 37. The note for the compatibility package is
   `docs/use/compatibility-plan.md`'s row 36, written with this decision, so E.3's rows are numbered 37
   to 41. The Alternatives' *Values refused* is the choice, holding values strongly the alternative
   not taken.
3. **Runtime layout version 10 in M8, and ephemerons** (D.1, D.2). *Decided*: as proposed — layout
   10 with W2.1's policy, ephemerons, kind 5, with W2.2.
4. **Weak structures in shared storage** (C.2). *Decided*: as proposed — in M8 they hold strongly,
   which A.4 does not promise.
5. **Transactions and lent regions** (C.3). *Decided*: as proposed — a weak structure holds strongly
   while its owner is inside an attempt or its region is lent, computed once per collection, no
   access path changed.
6. **The runner's close of idle actors** (D.4). *Decided otherwise: the runner relies on weak
   references.* The administrator: "the test runner should use weak references here so that actors
   will be collected once the weak feature is fully implemented." `manytalk test`'s close
   (`Ledger::close_idle_actors_since` after each test, `crates/manytalk/src/test.rs`) stands in for
   what its own comment says "needs weak references", and W2.3 ends it. From W2.3 on, a finished
   test's idle actors that nothing reaches are reclaimed by collections (D.4), the soak's actor
   records bounded by them, a spawn that finds the table full collecting once; an actor that
   something still reaches lives on, as it would outside the runner. What the runner keeps about a
   test's actors, J row 8's leftover-turn report of ADR-022 included, it keeps by serial or in a
   weak structure, never as a strong reference. Until W2.3 merges the close stays: W1 holds
   strongly, and without the close a soak would fill the actor table. W2.3 makes the change,
   measures the stage-3 soak and the suite with it (where D.4 measured once without the close, as
   data), amends ADR-017's runner departure and records the end of D18's clean-up; should the
   collections cost a soak more than its budget, W2.3 reports it rather than restoring the close.
   Read with it: D.4's fourth bullet; E.1's row for the close; G's slice W2.3.
7. **The weak symbol table** (D.3). *Decided*: as proposed — in W2.3, the grower copying under the
   lock.
8. **Placement and the cut** (G.6, B.4). *Decided*: as proposed — WS-W1.1 opens round 2; WS-W2.1
   follows WS-A12.3, then WS-W2.2 and WS-W2.3, in round 2; W2 gates only WS-P2.3 and the release
   gate and moves to round 3 before P2.3 if late; a slice that cannot make the release cut leaves
   the cut B.4 names, the statement saying what stays strong.
9. **The stream letter** (G.1). *Decided*: `WS-W`.
10. **The rows** (F.1). *Decided*: four hand-chosen rows at stage 1, three seeded by W2.1 and one by
    W2.2.
11. **The release's number** (G.8). *Decided*: **0.2.0 whether or not the Level 0 flag is kept**.
    ADR-022 M.1 and L.6's branch for a removed flag end in 0.2.0, not 0.1.1; D45's case of a 0.1.1
    no longer arises, so 0.2.x alone is supported after the cut; WS-D8.2's version step of the
    release gate (ADR-022 K, step 8) expects 0.2.0 in both cases. ADR-022 carries the notes (its
    "The administrator's decisions", K, L.6, M.1 and M.4).

*Consequence*: round 2 starts with WS-W1.1 beside ADR-022's round-2 slices (its L.5); WS-W2.1
follows WS-A12.3's merge.

## Implementation notes of slice W1.1 (WS-W, round 2)

Slice WS-W1.1 (G.2; A, E, F.2 with D47's question 2) on main cfc388f, 2026-10-30. Runtime layout
9, image format 1 and bytecode 2 unchanged: W1 changes no layout.

**What landed.**

- *The four classes* (`corpus/Kernel-Collections`), A.2's protocols, A.3's entries and A.4's
  contract — items 1 to 6, final from W1 on, and what M8's runtime does stated as no promise — in
  their class comments, with the package's comment. `WeakArray` (`ArrayedCollection`, `#type :
  #variable`; `at:`, `at:put:`, `indexOf:ifAbsent:` by `==`, through which `includes:` and
  `indexOf:` answer, `species` `Array`; inherited: `new:`, `with:`…, `withAll:`, `size`, `do:`,
  `copy`). `Ephemeron` (`IdentityObject`, the default normal shape, `#instVars : [ 'key', 'value'
  ]`; `key:value:`, `key`, `value`, `value:`, `isCleared`; `new` refused with
  `shouldNotImplement`). `WeakIdentitySet` and `WeakIdentityKeyDictionary` (`Collection`, A.2's
  protocols, `species` `IdentitySet` and `IdentityDictionary`; the dictionary also `add:` of an
  Association, as `Dictionary`'s, and `remove:ifAbsent:` refused, as `Dictionary`'s is).
- *A.6's refusals in every reader*: `#weak` until WS-W2.1, `#ephemeron` until WS-W2.2, and a class
  whose superclass is `WeakArray` or `Ephemeron` throughout M8. `mt_syntax::tonel`: the public
  `UNSUBCLASSABLE_CLASSES`, `unsubclassable_message` and `unhandled_shape_message`; the superclass
  checked right after `#superclass` is read, the shape in the identity arm (a value class keeps the
  older "a value class cannot have the #type weak"). The boot planner: `BootErrorKind::Shape` from
  `Planner::refuse_unhandled_shape`, the reader's texts prefixed with the class name, so that a
  `ClassDef` built otherwise still fails the plan, the class planned as `Branch`'s is.
  `ClassDefinitionReader`: `unhandledShapeMessageFor:` and `unsubclassableMessageFor:`, at the
  points `tonel.rs` checks (a separate commit, WS-B8's file, with `ClassDefinitionReaderTest`). The
  run-time definition, `parse_definition`: `#type -> #weak` and `#ephemeron` answered with the
  reader's texts (no `type: ` prefix, the texts naming the key) and `superclass: ` before the
  subclass text, the superclass recognised by the Symbol in its NAME slot — so a retired version of
  either class, which keeps the name, is refused too, and no well-known index is spent —, the names
  and texts `system.rs`'s own copies, `mt-interp` not depending on `mt-syntax`. `PackageManager
  class >> definableTypesOf:` already lists neither shape; its comment says why (a separate commit,
  WS-E9's file). The texts, identical in the four readers: "#type #weak is refused until slice
  WS-W2.1 gives the collector its weak policy (ADR-023 A.6): hold objects weakly in a WeakArray, a
  WeakIdentitySet or a WeakIdentityKeyDictionary"; "#type #ephemeron is refused until slice
  WS-W2.2 gives the heap its ephemeron format (ADR-023 A.6): use an Ephemeron or a
  WeakIdentityKeyDictionary"; "WeakArray takes no subclass in M8 (ADR-023 A.6): its shape turns
  #weak with slice WS-W2.1, which a subclass would not follow; keep a WeakArray in an instance
  variable, as WeakIdentitySet does", and `Ephemeron`'s the same with `#ephemeron`, WS-W2.2,
  "Ephemerons" and `WeakIdentityKeyDictionary`.
- *The store refusals* (D47, question 2), each before any change: `WeakArray >> at:put:` (and
  through it `with:`… and `withAll:`) refuses every value but `nil`; `WeakIdentitySet >> add:` (and
  `with:`, `withAll:`) refuses `nil` and every value; `Ephemeron key:value:` refuses both as the key
  in `setKey:value:`, the one store of the key; `WeakIdentityKeyDictionary >> at:put:`,
  `at:ifAbsentPut:` (before it evaluates its block) and `add:` refuse both as the key. Every
  refusal is `InvalidArgument` — an `Error`, as `Set >> add: nil`'s is, and the kernel's class for
  an argument outside a vocabulary —; its text is "WeakIdentitySet refuses a value (an instance of
  String): a value has no lifetime to end (ADR-023 A.3, D47)", "… refuses a value as a key (…)" for
  the dictionary and "… as its key (…)" for the ephemeron, the receiver's class name first (a
  subclass's included), and for `nil` "nil cannot be an element of a WeakIdentitySet", "nil cannot
  be a key of a WeakIdentityKeyDictionary" and "nil cannot be the key of an Ephemeron". A value is
  what `isValue` answers true for: `nil`, the immediates, `true`, `false`, Strings, Symbols, every
  completed value and construction storage. A lookup with a value answers at once as for one never
  stored (`includes:`, `remove:ifAbsent:`, `at:ifAbsent:`, `at:ifPresent:`, `includesKey:`,
  `removeKey:ifAbsent:`, and `KeyNotFound` from `at:` and `removeKey:`).
- *A.7's representation, as refined here.* Both shells probe linearly from `identityHash \\
  capacity + 1`. The empty marker is each shell's class variable `Empty`, bound by its class-side
  `initialize` at boot to `self basicNew setCapacity: 0` — an instance of the shell without slots,
  in region 0, sealed (`inspect`: 34 of 46 class variables sealed, the two `Empty`s among them),
  never answered; `WriteOnce`'s precedent for its unbound marker —; `new:` fails loudly should it
  run before the marker exists, as `WriteOnce rule:` does. The set's slots are a `WeakArray`, the
  dictionary's a strong `Array` of `Ephemeron`s; `nil` is a tombstone in both, and in the
  dictionary a cleared `Ephemeron` is one too; an insertion takes the first tombstone its probe
  passed, else the empty slot it stopped at, the dictionary putting a new `Ephemeron` there (an
  existing key's value changes in place, by `value:`). **A departure from A.7's parenthesis**:
  `tally` counts the slots that are not empty — elements or entries, and tombstones —, not
  "insertions less removals": a removal leaves a tombstone, so insertions less removals would not
  bound the non-empty slots, and after enough churn a probe could meet no empty slot. It is still an
  upper bound on the live entries that neither a removal nor a clear lowers, and it drives the
  growth: past three quarters of the capacity a rehash into a fresh table drops the tombstones, of
  twice the capacity when more than half of the slots held live entries and of the same capacity
  otherwise. So at least a quarter of the slots stay empty, every probe ends, and adding and
  removing over and over keeps the capacity bounded by the live entries (the churn tests: 200 live
  entries and a thousand transient ones, the capacity 512).
- *W2-safe code now* (B.1: W2 changes no protocol). `size` is `Collection`'s pass through `do:`,
  `isEmpty` a pass that stops at the first live entry; the set's `asArray` and the dictionary's
  `keys`, `values` (its `asArray`) and `associations` gather in one enumeration, so that an entry
  vanishing between a count and a copy leaves no hole, where `Collection >> asArray` sizes first;
  every enumeration hands its block the element, or the key held in a temporary with its value;
  `Ephemeron >> value` and `value:` hold the key in a temporary while they read or write the value
  part, and `value:` stores nothing into a cleared ephemeron (A.4 item 2); the dictionary's `copy`
  gives the copy ephemerons of its own, so that a store into the copy never changes the original,
  a cleared one becoming a tombstone; its `collect:` and `select:` answer `IdentityDictionary`s
  from each live key, as A.4 item 4 says — unlike `Dictionary >> collect:`, which answers an
  `OrderedCollection`.
- *The tests* (F.2): 88 SUnit tests — `WeakArrayTest` (9), `WeakIdentitySetTest` (11),
  `EphemeronTest` (6), `WeakIdentityKeyDictionaryTest` (13), the `IterableContractTest` fixtures
  `WeakArrayIterableTest`, `WeakIdentitySetIterableTest` and
  `WeakIdentityKeyDictionaryIterableTest` (16 each; their elements, or keys, `WeakElementFixture`s
  each fixture makes in `setUp` and keeps), and `ClassDefinitionReaderTest >>
  testTheWeakShapesAndSubclassesOfTheWeakClassesAreRefused` —, with the fixture
  `WeakElementFixture` (an identity object with a number, sortable; on its class side
  `valuesOfEveryKind` — 3, -7, `$a`, `true`, `false`, a String, a Symbol, a Fraction, a Float, a
  large Integer, an Association, an Association embedding an `OrderedCollection` —,
  `identityObjectsOfEveryKind` — a fixture, an `OrderedCollection`, a class, `Transcript`, a
  `SharedReference`, a literal Array —, `collidingElements:modulo:` and `freshClassName:`). The
  simulated clears run every probe path: on one probe chain of four elements or keys whose identity
  hashes collide modulo 16 — a lookup passing a cleared slot and a removed one, an insertion reusing
  the first tombstone, a rehash dropping them, asserted slot by slot — and over a whole table (the
  enumerations, `size`, `isEmpty`, the snapshots, `copy`, a removal and insertions after clears,
  every entry cleared). No test asserts that an entry nothing else holds survives: every element,
  key and referent is held by its test, the cleared ones included. Rust: `tonel.rs`'s and
  `plan.rs`'s `the_weak_shapes_and_subclasses_of_the_weak_classes_are_refused` (the planner's over
  `ClassDef`s edited after reading: four Shape errors, each class still planned), the shapes loop
  of `reads_an_identity_class_with_variables_and_shape` without `#weak` and `#ephemeron`, and
  `image_round_trip.rs`'s lowering test, whose `UnsupportedShape` guard for `#ephemeron` is now
  reached by a planned class edited after planning. The run-time definition's refusals are tested
  in the image (`WeakArrayTest`, `EphemeronTest`), as `ClassDefinitionTest` tests
  `parse_definition`'s others.
- *E.1's survey* stands: no corpus structure becomes weak. One table it did not name:
  `ToolSession`'s kept regions (`regions`, the regions the session's evaluations answered, for
  `lifecycle.regions`) — no: handles a tool hands out, bounded by `keptRegionsLimit` and ending
  with the session, strong by E.2's rule as the session's inspected objects are. The kernel's and
  the tools' other tables are made and dropped within one operation (the compiler's scopes, a
  reply's dictionaries, a walk's seen-sets) or keyed by values.

**Counts** (`manytalk test` on a fresh image): 1750 tests under each executor, 1663 passing and 87
skipped (cfc388f: 1662, 1575 and 87; the 88 new tests pass); the fault-injection build 1707
passing and 43 skipped (1619 and 43); the new tests under `--level0` on both executors as well
(C.4). `manytalk inspect`: runtime layout version 9, 572 classes (560, the four kernel classes and
eight test classes), 6715 methods (6573), `speculable methods: 5732 of 6715`. `manytalk lint
corpus`: 6715 methods, no finding. `verify corpus --fixpoint --parallel`: 6715 methods, 7511
blocks, 0 differences.

**What W2.1 to W2.3 must know.**

- *W2.1*: `WeakArray`'s header turns `#type : #weak`; lift `#weak`'s refusal in
  `unhandled_shape_message` (the Tonel reader and the planner follow it), `ClassDefinitionReader
  class >> unhandledShapeMessageFor:`, `parse_definition`'s `Some("weak")` arm
  (`WEAK_SHAPE_REFUSED`; to `DefinedShape::Weak`) and `PackageManager class >>
  definableTypesOf:` and `shapeOfType:`; the tests to turn are the two
  `the_weak_shapes_and_subclasses_of_the_weak_classes_are_refused`, the shapes loop of
  `reads_an_identity_class_with_variables_and_shape`, `ClassDefinitionReaderTest`'s two shape
  tests and the shape half of `WeakArrayTest >> testNoSubclassAndNoWeakShapeAreDefined`. The
  subclass refusal stays in all four readers. The store primitives' refusal of a value on a `#weak`
  object should decide by the referent's branch in its header, not by `isValue`, which any class
  may redefine: W1's methods ask `isValue`, so a value class that redefines it would pass them. The
  clearing legs belong to `WeakArrayTest` and `WeakIdentitySetTest`: after `collectGarbage` a
  helper's referent gone and the held ones kept, the two simulated-clear tests as the templates for
  the probe paths after a real clear, and B.2's strong cases (region 0, a shared region, a lent
  region, a lease's storage, inside `Transaction atomic:`).
- *Where the strong holds sit*: each shell's table — the set's `WeakArray`, the dictionary's strong
  `Array` — is allocated by `setCapacity:` in the allocating domain of the process that makes or
  grows the shell; the markers live in region 0, held by the sealed class variables; a shell made by
  a class-side `initialize` would live in region 0 and hold strongly (no corpus class makes one).
- *W2.2*: `Ephemeron`'s header turns `#type : #ephemeron` (its two named slots, the key first,
  A.6); lift `#ephemeron`'s refusal as W2.1 lifts `#weak`'s; the store refusal of a value into an
  `Ephemeron`'s key must admit `nil`, which the simulated clears write through `instVarAt:put:` and
  the collector writes; `EphemeronTest` and `WeakIdentityKeyDictionaryTest` gain the clearing legs
  (a value reaching its own key, chains, a key reached only through another ephemeron's value).
- *W2.3*: nothing of W1.1's; `ActorReference`'s comment and the runner's close are untouched.

## Implementation notes of slice W2.1 (WS-W, round 2)

Slice WS-W2.1 (G.3; B.2, C, D.2, D.5, D.6 with D47) on main 4af8938 (WS-A12.3, WS-E9.1 and WS-L1.2
merged), 2026-10-30. **Runtime layout version 10**; image format 1 and bytecode 2 unchanged.
`WeakArray` and the `WeakIdentitySet` over it clear; `Ephemeron` and `WeakIdentityKeyDictionary`
keep W1's strong hold until W2.2 (B.4's cut "W2.1 only").

**What landed, crate by crate.**

- *`mt-heap`* (`weak.rs`, new; `gc.rs`, `census.rs`, `image.rs`, `lib.rs`). The policy's vocabulary:
  `WeakTreatment` — `Allocation` (every unreached referent cleared, a value included), `Application`
  (an unreached identity referent cleared, a value referent kept with what it embeds), `Strong` —,
  the trait `WeakPolicy` (`treatment(tag)`, a closure is one), `reserved_treatment` (tag 0
  allocation-weak, tags 1 and 2 strong, `None` for a subdivision's tag), `DefaultWeakPolicy` (B.2's
  table without the tables: the reserved tags, every other application-weak — a heap without hooks),
  `LoadPolicy` (D.6: tag 0 allocation-weak, every other strong) and `AttemptOwner { pid, actor }`
  with `note_inside_attempt`, the report a traced process makes. `CollectionHooks` gains the default
  method `weak_policy(&self, inside_attempts) -> Box<dyn WeakPolicy + '_>` (`DefaultWeakPolicy`), so
  A12.3's `TagReissue` kept compiling unchanged before it overrode it. The copier records every weak
  object it moves as before and still skips its slots in the scan; once the roots are traced and the
  scan has drained, a copy that met a weak object asks the policy — once per run of objects of one
  tag (`settle_weak`) — and forwards a strong object's slots as a pointer object's and an
  application-weak object's uncopied value referents, scans what that copied, decides the weak
  objects it met, and repeats until none is left undecided; the weak pass (`process_weak`) then runs
  over the allocation- and application-weak objects only, following what survived and clearing the
  rest — a referent in a discarded chunk included, weak or strong (`fwd`). The survivors are the
  closure of the strong edges whatever the order, so a strong weak object's referents live exactly
  as a pointer object's would. `copy` takes `WeakPolicySource` (`Collection(Option<&dyn
  CollectionHooks>)` or `Load`) beside A12.3's census; `Heap::load` passes `Load`. `GcStats` gains
  `weak_held_strongly` and `weak_values_kept` (the latter 0 in every run of the corpus: D47 refuses
  values at the store), and `weak_refs_cleared` counts both kinds of clears. A heap without weak
  objects asks nothing and pays one empty-list test per collection.
- *`mt-core`*: `RUNTIME_LAYOUT_VERSION` 10, its paragraph and test; `Format::Weak`'s documentation.
- *`mt-process`* (WS-L's `lib.rs`, a commit of its own): `Process`'s `Roots::trace` reports the
  process to the collection tracing it when its attempt id is set —
  `note_inside_attempt(AttemptOwner { pid, actor })`, the actor its turn's —, three lines.
- *`mt-authority`* (`tables.rs`, `shared_tables.rs`, `lib.rs`; after A12.2's index and A12.3's
  census): `AuthorityTables::weak_treatment(tag, inside_attempt)` beside `census_limit` — the
  reserved tags; a subdivision's region by its record (a worker's batch's included); `Shared`
  (region 0's subregions and every shared region) strong; `Process` and `Actor` strong while
  `region_has_grants` (A12.2's query over the region's list, its ranges-only count and its default
  allocation leases: every borrow, an allocation lease's fresh storage, a transaction-local grant,
  a structured child's default lease) or `inside_attempt(domain)` holds, application-weak otherwise;
  `Escrow`, `Discarded`, retired, free and never-issued tags application-weak; `Runtime`, which no
  region has, strong. `TagReissue` overrides `weak_policy` with `SessionWeakPolicy`: the treatment
  of each tag under the tables' read lock, taken at the first tag that needs the tables and held
  until the copy drops the policy, before `census_taken` takes the write lock; the owners looked
  through as reported while there are at most 16, through a set built at the first lookup beyond. No
  change to `grants.rs`: its existing query is the lent regions' accessor.
- *`mt-interp`*: `install_tag_census` documents the eager installation (`retirement.rs`, A12.3's);
  `basicAt:put:` on a weak object refuses a value (`objects.rs`'s `weak_store_refusal`, below);
  `parse_definition` admits `#type : #weak` (`DefinedShape::Weak`, `traits.rs`) and refuses named
  instance variables under it, the class's own or its superclass's instance size; the primitive
  `weakStats` (`system.rs`) with its row in the table (`primitives/mod.rs`, WS-L's file, a commit of
  its own).
- *`manytalk`*: `Session::over_with` calls `install_tag_census` once the scheduler and the ledger
  are the session's, before anything runs; the host maps `DefinedShape::Weak` to
  `InstanceShape::Weak`; `tests/cli.rs` the version line and `verify` of a layout-9 image (below).
- *`mt-syntax`* (`tonel.rs`) and *`mt-boot`* (`plan.rs`, `live.rs`; WS-B8's in M8, a commit of their
  own): `unhandled_shape_message` answers for `#ephemeron` alone; `WEAK_INSTANCE_VARIABLES_REFUSED`
  — "#type #weak takes no named instance variable, its own or inherited (ADR-023 A.6): every slot of
  a weak object is weak; keep strong state in a class that holds a WeakArray in an instance
  variable, as WeakIdentitySet does" —, which the reader gives for a `#weak` header with
  `#instVars`, the planner for a `#weak` class whose layout names a slot (`refuse_named_weak_slots`,
  the chain included) and `define_class` for a run-time one; `define_class` lowers `#weak` to
  `Format::Weak`.
- *The corpus*: `WeakArray`'s `#type : #weak` and the class comments of `WeakArray`,
  `WeakIdentitySet` and the package; `ClassDefinitionReader class >> unhandledShapeMessageFor:`
  (`#ephemeron` alone) and `weakInstanceVariablesMessage`, read at the reader's check (WS-B8's
  files, with `ClassDefinitionReaderTest`); `PackageManager class >> definableTypesOf:` lists
  `#weak` for an identity class and `shapeOfType:`'s comment (WS-E9's file); `RuntimeDiagnostics
  class >> weakReferences` and its class comment's paragraph, `corpus/PRIMITIVES.md`'s `weakStats`
  row and the `basicAtPut`, `instVarAtPut` and `classDefine` rows (WS-L's files, a commit of their
  own).
- *The rows* (F.1): `R-28.4-01` to `R-28.4-03` in `tools/spec_matrix.py`'s `SEEDED` (group
  `reflection`, at §28.4's heading; WS-D8's file, a commit of its own), stage 1, their tests
  `Conformance-Execution.WeakReferencesTest`'s six, passing under both executors.

**The policy as built** — B.2's table, every row decided at each collection by the weak object's own
H1 tag: tag 0, the runtime's tables (`World::non_resumable` and `boundary_non_resumable`),
allocation-weak; tag 1 strong; region 0's tag 2 and every subdivision of a `Shared` region strong
(C.2); a process's or an actor's region strong while a live grant names it or a structured
operation's default allocation lease has it as destination (C.3 b), and while its domain — a
process's own, the actor of a turn — is inside a transaction attempt at the stop (C.3 a), else
application-weak; an escrowed, discarded or retired region's application-weak. The owners inside
attempts are **the processes the collection traces that report themselves** — a process whose
attempt id is set, parked in the scheduler's slots, running on a worker that lends it at the
handshake, held by a host or a family: every root set is traced on the leader's thread, so a
thread-local report, opened by `copy` before the roots and closed after them, collects them all;
outside a collection's root tracing a report does nothing. A family's members are processes inside
attempts of their own, and its parent waits in its join inside its transaction, so both are covered;
a member's allocations under its default lease are lent storage besides. Computed afresh at every
collection; no access path, barrier or cache changed. `WeakIdentitySet`'s two markers' `WeakArray`
lives in region 0 and holds strongly (its zero slots); the markers themselves are held by sealed
class variables, so no probe loses its end.

**The refusal's decision by branch** (D47 in the runtime). `basicAt:put:` on an object of the weak
format refuses every value but `nil` before any change — an immediate, `true`, `false`, a String, a
Symbol, construction storage, every completed value, one embedding identity objects included —,
decided by the referent's header branch (an immediate or a deferred reference is refused too; inside
a speculative attempt the signal drops it and the inline send decides on the resolved value): it
signals `InvalidArgument` itself with `WeakArray >> at:put:`'s text, "<class> refuses a value (an
instance of <class>): a value has no lifetime to end (ADR-023 A.3, D47)", so a value whose class
redefines `isValue` (the fixture `WeakDisguisedValue`) is refused through `at:put:` and through
reflection alike. The test is one comparison of the format the primitive reads anyway; an ordinary
store pays nothing for it. `instVarAt:put:` needs no test: a weak object has no named slot (A.6, now
every reader's rule), so every index of one is out of range. `shallowCopy` copies slots that already
hold no value, and `basicResize:` fills with `nil`; nothing else writes a weak slot.

**The strong cases, tested.** `WeakArrayTest` and `WeakIdentitySetTest` gain twelve clearing legs
— after `RuntimeDiagnostics collectGarbage` a referent only a returned helper made is gone from a
private array, its copy and a set, every held one kept, every probe path of the set run after real
clears on one chain and through a whole table, the store primitives' refusals by branch, `#weak`
admitted for a class without named slots — and the strong holds: region 0 (`WeakElementFixture`'s
class-side `RegionZero`, a boot-time array whose referent nothing else reaches, kept through the
image's save and load and every collection), a shared region, a region a read-only borrow lends,
a lease's fresh storage while the lease lives (observed by the child that holds it), and an owner
inside `Transaction atomic:` across a forced collection — each private again, and cleared, once the
lend, the lease or the transaction has ended. `WeakReferencesTest` holds the rows' six:
`R-28.4-01` an aborted attempt's and a retried attempt's allocations never exposed (the retried
task's attempts note the slots through checkpoints, which no rollback touches), `R-28.4-02` an
attempt's and a borrower's two reads around a collection agreeing, `R-28.4-03` a slot cleared only
when nothing else reaches its referent, of one array or two, staying `nil` until a store, and every
store refusing a value. `Examples-ProgrammingModel` gains E.1's example, `ExampleForgettingRegistry`
with `ExampleOpenDocuments` and `ExampleDocument`. Rust: `mt-heap`'s `tests/properties.rs` (the
policy table under a policy function standing for the tables — tags 0, 2, a lent 6, a process's 7
reported inside an attempt and private again at the next collection, private 5 and 8, each weak
object holding an unreached identity object, a value embedding one and an inner weak object —; a
heap without hooks clearing a discarded allocation from a strong and a weak slot; kind 4 through
save and load, the save's policy keeping a lent object's referent and the load keeping it where
B.2's table without the tables would clear it), `weak.rs`'s unit tests, `mt-authority`'s
`the_weak_policy_follows_the_tables` and a test of `SessionWeakPolicy` over a real heap and a
reporting holder, the readers' tests turned (`tonel.rs`, `plan.rs`,
`ClassDefinitionReaderTest`), `image_round_trip.rs` (a `#weak` class lowered to the weak format,
layout 10), `tests/cli.rs` (the version line; an image whose flags say layout 9 refused by `verify`
— "layout version:   image 9, this build 10", "mismatch: runtime layout version" — and read by
`inspect` with its note).

**Wherever a collection falls.** Under the parallel executor and `MANYTALK_GC_STRESS` a collection
may fall at any allocation, so every test holds what it asserts kept — from before the referent
exists until after the assertion — and asserts a clear only after a forced collection: a lent
region's referent stays in a holder of the test's own until the borrow is in place (a read-only
lend admits no store, so it cannot be stored later), the twenty elements that make a set grow are
held while they are added and let go of after the growth (`addTransientsNumbered:to:heldBy:`), and
the clear counter is read before the referent exists. The slice's first stress runs found the three
windows (and departure 10's).

**Counts** (`manytalk test` on a fresh image of the slice's tree): 1779 tests under each executor,
1692 passing and 87 skipped (main 4af8938: 1760, 1673 and 87; the 19 new tests pass); with
`--level0` 1732 passing and 47 skipped under each executor (main 1713 and 47).

**Verification before the merge** (the slice's tree on main 4af8938). The weak suites with the
iterable contract's weak fixtures, 123 tests, over seeds 1..50 under each executor, and the weak
suites under `--level0` over seeds 1..50 under each executor (107 tests): every test passing.
`MANYTALK_GC_STRESS=1` under the reference executor over the weak suites, `Conformance-Execution`
and the actor suites: 185 tests, 184 passing, one skipped (a fault-injection test).
`MANYTALK_GC_STRESS=3` under the parallel executor over seeds 1..3, the same selection: 180
passing, one skipped, and four tests stopped by the runner's 10 s limit — two of
`Conformance-Execution.ObjectBranchesTest`, one each of `ActorMailboxTest` and `ActorTest`, none
of them weak —, which pass with `--timeout 120` (29 to 110 s over the three seeds); main
4af8938's build over the same selection stops the same four and a fifth (`ActorMailboxTest >>
testAcceptanceBeforeCancellationKeepsTheAcceptedMessage`) at 10 s, so the limit, not the slice,
stops them under stress.

**Verification on the tree merged with main c4cf6df** (slices WS-E9.2, WS-D8.2 and WS-L1.3; the
merge c97d591, 2026-10-30 19:44 to 20:48). `manytalk --version` prints `manytalk 0.1.0 (image
format 1, bytecode 2, runtime layout 10)`, `inspect` reads `layout version:   10`, 579 classes
and 6907 methods (main's 574 and 6847 and the slice's five classes), 254 primitives used by the
image and 252 implemented; `verify` green; two builds of the image byte-identical, and identical to
the suites' image. The SUnit suite 1791 tests, 1700 passing and 91 skipped under each executor
(main's 1772, 1681 and 91 and the slice's 19); under `--level0` 1747 passing and 44 skipped under
each executor (main's 1728 and 44); the fault-injection build's 1744 passing and 47 skipped under
each executor (main's 1725 and 47). The weak suites with the iterable contract's weak fixtures under
`--level0` over seeds 1..20, 123 of 123 under each executor; the transaction selection (`--filter
Transaction`, `Conformance-ClosedChildren`, `Conformance-TransactionLocal`, examples 24 and 25,
the family classes and the weak suites) over parallel seeds 1..100, 331 tests, 316 passing and 15
skipped; `MANYTALK_GC_STRESS=1` under the reference executor and `=3` under the parallel one over
seeds 1..3 (`--timeout 120`), the selection above, 184 passing and one skipped each. **The stage-7
gate over 100 seeds** (`scripts/stage7-gate.sh --seeds 100 --dry-run --no-build`, 20:24 to 20:48,
the lock free throughout) passed every step, the stage-6 gate inside it in 854 s: stage gate 5,
stage gate 6 with all 289 rows passing — `R-28.4-01` to `R-28.4-03` among them —, its reference
run 1791 tests, 1700 passing, its soak's 987 tests over parallel seeds 1..100, 896 passing and 91
skipped (D8.2's 980 and the slice's seven), the fault-injection soak's 234; the suite under
`--reference --level0` 1747 passing and 44 skipped, the flagged soak's 987 tests over parallel
seeds 1..100, 943 passing and 44 skipped, the differential check and the workloads passing, and
stage gate 7 with all 291 rows passing. Nothing was written: a dry run below 1000 seeds.

**The numbers.** One hold, 2026-10-30 21:56:02 to 22:16:32 (20.5 minutes): main 4af8938's build
against the slice's commit 5eb085c (before the merge), two trees at paths of equal length, the
builds alternating run by run (base, mine, mine, base, …), every run bracketed by CPU readings. The
first quiet reading came at 22:03:09 (4.0 %), once another slice's GC-stress run that had begun
before the lock ended. Base's first `gc_costs` run read 8.3 % before (and its repeat 7.2 % after),
the first `tx_costs` run 7.8 % after (its repeat clean, which the table uses); every other
`gc_costs` run read under 5 %. Medians of five runs per build; the runtime's pause per collection
in ms.

| `gc_costs --only heap`: graph, workers | base (range) | mine (range) | mine/base |
|---|---:|---:|---:|
| 10 MB, 1 worker | 6.99 (6.94–7.08) | 7.07 (6.88–7.10) | 1.011 |
| 10 MB, 4 workers | 6.98 (6.96–7.01) | 7.06 (6.98–7.20) | 1.011 |
| 10 MB, 15 workers | 7.21 (7.20–7.23) | 7.23 (7.19–7.29) | 1.003 |
| 100 MB, 1 worker | 38.96 (38.75–39.95) | 39.36 (39.05–39.61) | 1.010 |
| 100 MB, 4 workers | 40.00 (39.73–40.31) | 39.36 (38.68–40.45) | 0.984 |
| 100 MB, 15 workers | 40.43 (39.69–40.71) | 39.82 (39.57–40.46) | 0.985 |
| 1 GB, 1 worker | 354.75 (353.88–356.20) | 354.93 (351.82–359.76) | 1.001 |
| 1 GB, 4 workers | 363.23 (361.12–364.99) | 365.41 (362.31–366.33) | 1.006 |
| 1 GB, 15 workers | 368.65 (365.37–370.86) | 369.24 (365.78–369.40) | 1.002 |

| `gc_costs --only roots`: root kind | base: at the base, peak, after | mine | mine/base |
|---|---:|---:|---:|
| live children (10 000 futures) | 3.50, 5.34, 3.65 | 3.53, 5.43, 3.67 | 1.009, 1.017, 1.005 |
| endpoints (10 000 receivers) | 3.40, 3.70, 3.40 | 3.45, 3.74, 3.43 | 1.015, 1.011, 1.009 |
| leases and grants (10 000 forks) | 3.39, 5.86, 3.40 | 3.44, 5.97, 3.46 | 1.015, 1.019, 1.018 |
| actors (4 000) | 3.40, 3.63, 3.41 | 3.43, 3.63, 3.42 | 1.009, 1.000, 1.003 |
| regions | 3.39, 3.97, 3.40 | 3.42, 4.01, 3.44 | 1.009, 1.010, 1.012 |

`tx_costs --only plain` (C.1's dispatch-bound loop, `at:put:` among its sends; ms per million
iterations): base 3043 (3022–3052), mine 3039 (3025–3055); the marked first run 3049 against 3013.

What they say. The heap section's doit makes no weak object, so its collections settle only the
image's few (the runtime's two tables and region 0's `WeakArray`s): its rows stay within 1.6 % both
ways, three medians outside base's five-run range — 10 MB and 1 GB on 4 workers above (+1.1 and
+0.6 %), 100 MB on 4 workers below (−1.6 %) —, no direction across the rows. **The roots section
reads slower on mine in 14 of its 15 rows**, by 0.3 to 1.9 % (0.01 to 0.11 ms of 3.4 to 6.0 ms per
collection), and eight of the medians lie above base's range: a small cost the slice adds to every
collection of that in-process bench, which the hold did not take apart. Per collection the slice
adds the reports' opening and closing, the settlement of the image's weak objects (the
`WeakArray`s among them, pointer objects on base), one test of the attempt id per traced process
and, once a retirement batch has installed the hooks, the policy's box; the bench's binary also
places the collector anew. Stated, not removed. The store refusal costs the dispatch-bound loop
nothing measurable. **The weak heap was not measured**: the doit (100 000 four-slot `WeakArray`s
held live, twenty forced collections) failed to compile in all ten runs — two temporaries declared
and never assigned, ADR-012's assign-once rule —; it is fixed, and its ten runs need about three
minutes in a window of their own, which WS-P2.2's next hold took before they could run.

*The weak heap, measured in slice WS-W2.2's hold* (2026-10-31 02:33:45 to 02:34:33, inside that
slice's lock; W2.1's builds of 4af8938 and 5eb085c and its doit verbatim, alternating run by run,
every run read under 5 %): a heap of 100 000 four-slot `WeakArray`s, every referent held live, costs
10.035 ms per collection (9.900–10.246) on main 4af8938, where `WeakArray` is `#pointers`, and
10.223 ms (10.058–10.596) on the slice, where it is `#weak` and every collection settles its
400 000 slots under the policy — 1.019, about 0.19 ms per collection for the 100 000 weak objects
(the slice's live words 3 907 876 against 3 842 340).

**Departures**, each decided conservatively:

1. **The owners inside attempts come from the traced processes**, not from an accessor in `mt-sched`
   and the handshake's lent roots (C.3's sketch, G.3, the brief): the scheduler holds only the
   processes no worker runs, and a running one is reachable only through the roots its worker lends,
   which are `dyn Roots`; every process a collection must keep is traced on the leader's thread, so
   the report rides on the tracing itself — no accessor, no new handshake word, no change to WS-L's
   `mt-interp/src/lib.rs` — and the policy is asked inside the copy, once the roots are traced, not
   "before the copy" as A12.3's interface note had it; the policy may take the tables' read lock
   then. A process traced by no root holder would be a collector bug of its own (its stack's oops
   would dangle), so the report cannot miss one.
2. **The lent regions are A12.2's `region_has_grants`** — no new accessor in `grants.rs` — and a
   whole region is strong while any grant or default allocation lease names any part of it (C.3 b's
   "a region that a live borrow or grant lends"), including a structured operation's default
   allocation leases, whose fresh storage is the destination's.
3. **The leader's policy function is the tables'** (`AuthorityTables::weak_treatment`,
   `SessionWeakPolicy` beside `TagReissue` in `mt-authority`), not a function in WS-L's `lib.rs`:
   everything it reads is the tables' or the reports', and `mt-interp` only installs the hooks.
4. **The eager installation is the session's** (`manytalk`'s `Session::over_with`, after
   `set_scheduler`): `TagReissue` captures the scheduler for the census's flush, so installing in
   `Interpreter::with_services` would flush a scheduler the session replaces; an embedder that wires
   no session keeps A12.3's lazy call at its first retirement batch and B.2's table without the
   tables until then (no shared region, lend or attempt is known to the heap alone).
5. **`Collected` and `GcStats` gain counters** (`weak_strong`, `weak_values`; `weak_held_strongly`,
   `weak_values_kept`), beside A12.3's note that `Collected` would stay unchanged.
6. **A.6's rule for `#weak` binds every reader now**: no named instance variable, the class's own or
   inherited — the Tonel reader sees a header's own, the planner, `define_class` and
   `parse_definition` the chain —, since the shape is admitted with this slice and every slot of a
   weak object is weak.
7. **Under `--level0` a resolved attempt outlives its issuing frame** until its owner's next
   candidate send after the frame returned (ADR-022 D.5's lazy sweep, `Interpreter::level0_sweep`),
   and with it its result and its snapshot of the frame's temporaries (C.7), roots like any other:
   a referent that only they reach survives a forced collection — the contract allows it (A.4 item
   2 promises no moment) —, so the clearing legs make the objects whose clear they assert in
   helpers run with candidacy off (`RuntimeDiagnostics withoutLevelZeroDo:`, through `WeakArrayTest
   class >> withoutSpeculation:` and its twin in `WeakReferencesTest`), never keep one in a test's
   temporary, and the example's test runs the example with candidacy off as a whole
   (`forgetTheDocumentsNothingHolds`): it holds the draft in a temporary until it lets go of it,
   and once the predictor has seen its sends — from a session's second run of it on, the seeds' and
   the soak's case — a candidate send's snapshot kept the draft past the collection. A note for
   WS-L: a sweep at a collection, or at `collectGarbage`, would end it; no Level 0 file changed.
8. **`RuntimeDiagnostics weakReferences`' last three fields answer 0** until W2.2 and W2.3 count
   them; the record has its four fields from this slice on, so `diag`-readers need no change later.
9. **`inspect` is unchanged**: its counts name no format (the `layout version:` line reads 10).
10. **W1.1's `testSimulatedClearsOnOneProbeChain` holds the twenty elements that make its set
   grow**: a real clear, which a collection under `MANYTALK_GC_STRESS` or the parallel executor
   may make between two additions, took them and the rehash never came (the slice's stress runs);
   no assertion of it changed, and one more checks that the twenty are elements after the rehash.

**What W2.2 and W2.3 must know.**

- *W2.2*: ephemerons join `settle_weak` (`mt_heap::gc`): record them as weak objects are recorded,
  ask `treatment(tag)` for them too, scan a strong one at once and defer an application- or
  allocation-weak one by its key (D.1's index, consulted in `fwd`), and clear the ones still indexed
  before `process_weak`; `LoadPolicy` already answers `Strong` for every tag but 0, which D.6 asks
  of ephemerons at load. `weak_store_refusal` (`mt-interp/src/primitives/objects.rs`) is the place
  for the key's refusal of a value, but an `Ephemeron` has named slots, so `instVarAt:put:` needs it
  there too (index 1, admitting `nil`), where W2.1 needed none. `DefinedShape` gains `Ephemeron`,
  `parse_definition` still refuses it (`EPHEMERON_SHAPE_REFUSED`), `unhandled_shape_message` answers
  for it alone, `ClassDefinitionReader class >> unhandledShapeMessageFor:` likewise, and
  `PackageManager class >> definableTypesOf:` lists `#weak` already. `weakStats`' second field is
  `small(0)` in `system.rs`'s `weak_stats`. Layout 10 is shared while no binary of it is released.
  The Level 0 note (departure 7) applies to every clearing leg.
- *W2.3*: the symbol table's treatment fits the same pass — a well-known object handled after
  `settle_weak` and before `process_weak` —, and the actors' ephemeron roots arrive through W2.2's
  interface; `weakStats`' last two fields; `GcStats` is where their counts go. The policy's
  reports (`note_inside_attempt`) are per process; an actor's turn reports its actor, so a turn
  inside an attempt keeps its actor's weak objects.

## Implementation notes of slice W2.2 (WS-W, round 2)

Slice WS-W2.2 (G.4; D.1, D.2, D.4's interface, D.5, D.6, F with D47) on main 20314f9 (WS-W2.1
merged), 2026-10-31. **Runtime layout version 10**, shared with W2.1 (D.2: no binary of layout 10
has been released); image format 1 and bytecode 2 unchanged. `Ephemeron` and the
`WeakIdentityKeyDictionary` over it clear (B.4's cut "W2.1 and W2.2, without W2.3").

**The ephemeron roots' interface** (D.4's last bullet), built first for WS-W2.3 and named here
before the rest of the notes: `crates/mt-heap/src/ephemeron.rs`, re-exported at `mt_heap::`.

- `pub trait EphemeronRootHolder: Send + Sync { fn settle(&self, pairs:
  &[SettledEphemeronRoot<'_>]); }` — the holder, shared (`Arc`), since the collection's leader
  may be any worker.
- `EphemeronRoots::open(holder: &Arc<dyn EphemeronRootHolder>) -> Option<EphemeronRoots>`, called
  inside the holder's `Roots::trace`: `Some` only while a collection's leader traces its roots on
  this thread (a thread-local the copy opens before the roots and closes after them, as W2.1's
  `note_inside_attempt` reports are collected), `None` at any other time — an image save's
  enumeration of its persisted roots, a test's trace —, when the holder traces each pair strongly
  through the visitor as before. `EphemeronRoots::name(&mut self, tag: u64, key: Oop, value_part:
  &[Oop])` names one pair, copied by value; the holder visits none of the pair's locations with
  the visitor. The guard holds no borrow, so the holder traces its other roots through the visitor
  while it is open; it hands the pairs to the collection when dropped, which must happen before
  `trace` returns (a naming dropped after the root tracing closed panics: its pairs would be left
  untraced).
- `pub struct SettledEphemeronRoot<'a> { pub tag: u64, pub key: Option<Oop>, pub value_part:
  &'a [Oop] }` (and `reached()`): after the fixpoint and the weak pass, the world still stopped,
  the new space installed and before the tag census's hooks, `settle` is called once per naming
  with its pairs in naming order — a reached pair with its key and value part relocated, which the
  holder writes back; an unreached one with `key: None` and an empty value part, its oops untraced
  and never to be read again. It may read the relocated objects; it must not allocate in the heap.
- In the collector the named pairs join the fixpoint once the strong roots' closure is copied, so
  a pair whose key the strong roots reach is not deferred at all: a reached key (an immediate,
  `nil`, a value, a key already copied) has its value part forwarded at once; an identity key not
  yet copied is deferred in the index the heap's ephemerons use and released when the copy reaches
  the key — through a heap ephemeron's value part, another pair's, anything —; a key in a
  discarded chunk leaves the pair unreached. The pairs are the runtime's: no tag decides them.
  `Heap::load`'s relocation settles too (its persisted roots name none).
- Every root set is traced on the leader's thread, the lent ones included, so the naming rides on
  `trace` itself: the `Roots` trait is unchanged, and the wrappers that present several holders as
  one (`Several`, `Both`, `BothRoots`) need no change.
- *For WS-W2.3's ledger*: `mt-ledger` does not depend on `mt-heap`, so the bridge lives where the
  interpreter traces the ledger (`Interpreter::trace` under `traces_shared`, WS-L's `lib.rs`): an
  `Arc<dyn EphemeronRootHolder>` kept beside the ledger (an adapter over `Arc<Ledger>`), opened in
  the trace, the ledger's tracing told to name each idle, unheld record — its `reference` the key,
  `behaviour`, `name`, `reporter` and `environment` the value part, the `ActorId`'s raw bits a
  natural tag — and to trace every other record as today; `settle` writes the reached records'
  oops back and reclaims the unreached ones (D.4). `GcStats::ephemerons_cleared` counts the heap's
  ephemerons only; the unreached pairs are the holder's to count (`actorsCollected`), and
  `ephemerons_deferred` counts the deferred pairs with the heap's.
- Tested by `mt-heap`'s `a_root_holder_names_ephemeron_roots_and_learns_which_keys_were_not_reached`
  (`tests/properties.rs`): a stand-in holder's seven pairs — a key a root reaches, a key only its
  own value part reaches, a key reached through a heap ephemeron's value part, through another
  pair's value part, through an unreached pair's only, an immediate key, a key in a discarded
  chunk —, written back and dropped as told, a weak slot of an unreached key cleared in the same
  collection, a second collection dropping nothing more, and an image save whose collection names
  the pairs while its enumeration of the persisted roots traces them strongly.

**What landed, crate by crate.**

- *`mt-core`*: `Format::Ephemeron = 5` (`ALL` six formats, `from_u8`, `holds_oops`), its
  documentation and tests; `RUNTIME_LAYOUT_VERSION` stays 10, its paragraph naming the kind
  (ADR-001's and ADR-005's notes).
- *`mt-heap`* (`ephemeron.rs`, new; `gc.rs`, `lib.rs`, `image.rs`): the roots' interface above; the
  fixpoint in the copier (`settle_weak`, `fwd`, `scan_all`, `decide_ephemeron`, `take_roots`,
  `finish_ephemerons`); `GcStats::ephemerons_cleared` and `ephemerons_deferred`, and
  `weak_held_strongly` counting the strong ephemerons too; `complete_value` refusing an ephemeron
  (`CompletionError::Ephemeron`, mapped in `mt-values`); the oop accessors' format test made one
  `holds_oops` test (`oop_body`), whatever the number of oop formats; the loader refusing an
  ephemeron of the value branch and a header carrying the GC mark, the relocation holding every
  ephemeron strongly (D.6) and settling the roots it took (none).
- *`mt-interp`*: `behaviorInstanceShape` answers `#ephemeron`; `instVarAt: 1 put:` on an ephemeron
  refuses a value by its branch (`weak_store_refusal`, now with the key's text); `parse_definition`
  admits `#ephemeron` (`DefinedShape::Ephemeron`); `weakStats`' second field. *`manytalk`*: the
  host maps the shape (`host.rs`).
- *`mt-syntax`*, *`mt-boot`* (WS-B8's, commits of their own): the Tonel reader reads `#ephemeron`
  for an identity class, the planner plans it, `define_class` and the lowering give it kind 5 and
  its named slots; `unhandled_shape_message` and the lowering's `UnsupportedShape` went with the
  last shape they refused, and `heap_format` answers a `Format`; `inspect` counts kinds 4 and 5.
- *The corpus*: `Ephemeron`'s `#type : #ephemeron`, its key stored through `instVarAt: 1 put:`, the
  class comments of `Ephemeron`, `WeakIdentityKeyDictionary` and the package, `Behavior >>
  instanceShape`'s comment; `ClassDefinitionReader` (WS-B8's), `PackageManager class >>
  definableTypesOf:` and `shapeOfType:` and `ToolSession >> typeOfShape:` (WS-E9's),
  `RuntimeDiagnostics weakReferences` and `corpus/PRIMITIVES.md`'s rows (WS-L's), each in a commit
  of its own; the tests below.
- *The row* `R-28.4-04` in `tools/spec_matrix.py`'s `SEEDED` (WS-D8's, a commit of its own), stage
  1, its four tests in `Conformance-Execution.WeakReferencesTest`.

**The fixpoint as built** (D.1). The copier records every ephemeron it moves in the list of weak
objects and leaves its slots to `settle_weak`, which asks the policy for its tag as for a weak
object — every ephemeron strong while an image is relocated (D.6) — and forwards a strong one's
slots at once. Any other is decided by its key, read from the from-space header: an immediate,
`nil` (copied first), a value (copied with the slots: the collector's defence, D47 refusing a value
key at the store) or a key already copied scan it at once; a key in a discarded chunk clears it at
once; an identity key not yet copied defers it. **The index** is the key itself: the first deferral
on a key sets the GC mark bit of its from-space H0 and saves its from-space H1, which then holds
the key's number and the head of a list of waiters threaded through one vector; `fwd`, copying an
object, tests the mark on the H0 it has loaded anyway and, set, copies the saved H1 and pushes the
waiters to the scan's released list, which `scan_all` drains beside the Cheney scan. Each
ephemeron — and each named root pair — is deferred at most once and released at most once, with no
hashing; a heap without deferred ephemerons pays the one bit test per copied object. When the scan
drains with every weak object decided, the ephemerons still waiting are cleared, key and value part
to `nil`, and counted, the root pairs still waiting stay unreached; then the weak pass runs, so a
weak slot keeps what a surviving ephemeron's value part keeps. The named root pairs join after the
strong roots' closure is copied, so that a pair whose key the strong roots reach is never deferred.
`mt-heap`'s `tests/properties.rs` checks the cases (a reached key, a value part reaching its own
key, a key reached through another ephemeron's surviving or cleared value part, an immediate and a
value key, region 0 strong, a key in a discarded chunk, a weak slot kept by a value part and lost
with a cleared one), a chain of 1 000 defined last link first — 999 deferrals, each released once,
and 1 000 deferrals and clears without its first key —, the fixpoint against a model of
reachability (the least fixpoint of the strong edges) over 40 random graphs of plain objects,
ephemerons and weak objects, private and region 0's, read through an allocation-weak registry
that keeps nothing, and kind 5 through save and load.

**The corpus's tests** (F.2). `EphemeronTest` gains seven legs: after `collectGarbage` an
ephemeron whose key only its own value part reaches is cleared, key and value part together, and
stays cleared, its `value:` storing nothing; a chain of six lives as long as its first key; a key
reached only through another ephemeron's value part lives with it; the key's store refuses a value
by its branch — `WeakDisguisedValue` through `key:value:`, `instVarAt: 1 put:` and the dictionary
—, the value part taking any object; `#ephemeron` admitted for an identity class at run time and by
`ClassDefinitionReader`, refused for a value class; region 0 (`WeakElementFixture`'s boot-time
ephemeron, whose key only its value part reaches) strong; an owner inside `Transaction atomic:` and
a shared region strong. `WeakIdentityKeyDictionaryTest` gains seven: the entries whose keys only the
dictionary reached cleared into tombstones, every held one kept; every probe path after real clears
on one chain and through a whole table, as the simulated clears' tests run them; a chain of entries
living as long as its first key; a disguised value refused as a key, the dictionary unchanged; and
the strong holds. `WeakReferencesTest` gains `R-28.4-04`'s four: an ephemeron's value part kept
exactly while its key is reached from elsewhere; a value refused as its key by every store; an
aborted and a retried attempt's own allocations, stored as an ephemeron's key and value part, never
exposed. Every object whose clear a test asserts is made in a helper whose frame has returned, with
candidacy off (`WeakArrayTest class >> withoutSpeculation:`, W2.1's departure 7), and every object
asserted kept is held from before it exists until after the assertion.

**Departures**, each decided conservatively:

1. **The index is threaded through the keys' own from-space headers**, not a table keyed by the
   from-space index (D.1's "indexed by its key (the key's from-space index)", the brief's "one
   test of an empty index per copied object"): a hash table cost two lookups per deferred
   ephemeron, which D.1's chain criterion could not afford — a debug run of the harness put a chain
   at 2.2 times its twin with one, 1.4 without —, where marking the key's H0 with the GC mark bit,
   which nothing used, and saving its H1 costs a few loads and stores, and `fwd` tests the bit of a
   header it has loaded anyway, which is the empty index's test. Since the copy that relocates an
   image reads a marked key's H1 as its waiters, **the loader refuses a header carrying the mark**,
   as it refuses a forwarded one (the corruption sweep of `properties.rs` found the gap).
2. **The roots' interface rides on `Roots::trace`** — a thread-local naming the copy opens, a shared
   `EphemeronRootHolder` told after the copy —, not a method of the `Roots` trait, which every
   wrapper presenting several holders as one would have had to forward; the holder is settled once
   the new space is installed, before the census's hooks, so that it may read the relocated objects.
3. **An `#ephemeron` class needs no named instance variable**: A.6 names the shape's layout, and an
   ephemeron without slots has no key, so the collector never clears it (`decide_ephemeron`); no
   reader refuses it. `basicAt:put:` writes an indexed slot after the named ones — which only
   `basicNew:` gives an ephemeron —, never the key.
4. **The bytecode store of `key` in a method compiled into `Ephemeron` is not checked**: a format
   test in every instance-variable store would cost the dispatch-bound path, so the key's refusal
   is the store primitives' (`instVarAt:put:`), through which `Ephemeron`'s own methods store the
   key; a method a tool adds to `Ephemeron` could still place a value there, which the collector
   then keeps (a value key is never cleared).
5. **The load holds every ephemeron strongly, tag 0 included** (D.6's "every ephemeron"), where the
   load's policy keeps the runtime's treatment of tag 0 for weak objects; no tag-0 ephemeron exists.
6. **`WeakElementFixture` keeps a boot-time region-0 `Ephemeron`** beside W2.1's `WeakArray`, for
   the region-0 leg and so that a fresh image carries one (`inspect`: 2 of kind 4, 1 of kind 5).
7. **`inspect` counts kinds 4 and 5** (`weak objects:`), D.6's "`inspect` lists the new kind";
   W2.1's departure 9 had left `inspect` unchanged.
8. **`define_class` and the lowering of a global's instance sized named slots for the pointers
   format alone**: an `#ephemeron` class defined at run time got no key (found by `EphemeronTest`);
   both size an ephemeron by its layout now.
9. **W1.1's `WeakIdentityKeyDictionaryTest >> testSimulatedClearsOnOneProbeChain` holds the twenty
   keys that make its dictionary grow**, as W2.1's departure 10 made its set's twin hold its
   elements: under `MANYTALK_GC_STRESS` a collection between two stores cleared some of them after
   the rehash, two or three tombstones where the test counts none (the slice's stress runs); no
   assertion changed, and one more checks that the twenty are keys after the rehash.

**Counts** (`manytalk test` on a fresh image of the slice's tree, main 20314f9 as its base): 1807
tests under each executor, 1716 passing and 91 skipped (main: 1791, 1700 and 91; the 16 new tests
pass — `EphemeronTest`'s six, `WeakIdentityKeyDictionaryTest`'s six, `WeakReferencesTest`'s four
—); with `--level0` 1763 passing and 44 skipped under each executor (main 1747 and 44); the
fault-injection build 1760 passing and 47 skipped under each executor (main 1744 and 47).
`manytalk inspect`: runtime layout version 10, 579 classes, 6936 methods (main's 6907, less
`ClassDefinitionReader class >> unhandledShapeMessageFor:`, and the slice's 30), `weak objects:
2 of kind 4 (weak), 1 of kind 5 (ephemerons; ADR-023 B.2, D.1)`, `speculable methods: 5931 of
6936`. The conformance matrix: 290 of 311 requirements passing, `R-28.4-04` among them.

**Verification before the merge** (the slice's tree on main 20314f9, 2026-10-31). `scripts/check.sh`
green (01:45 to 02:03, after WS-P2.2's Hold 5). Two builds of the image byte-identical; `manytalk
verify` ok; `verify corpus <image> --fixpoint --parallel`: 6936 methods, 7816 blocks, 0 differences
(17.5 s on 15 workers); on the head, after departure 9's fix, 7818 blocks, 0 differences, two builds
byte-identical again. The suite under each executor, with and without `--level0`, and the
fault-injection build's under each executor, as counted above — the weak suites, under `--level0`
too (C.4), among them. `MANYTALK_GC_STRESS=1` under the reference executor and `=3` under the
parallel one over seeds 1..3 (`--timeout 120`), over the weak suites with
`ExampleForgettingRegistry` and `Conformance-Execution`: 131 tests each, 130 passing at first —
W1.1's `testSimulatedClearsOnOneProbeChain` of the dictionary failing under both, departure 9 —, and
on the head, after the fix, 131 of 131 under each (383 s and 397 s).

**The numbers.** One hold, 2026-10-31 02:24:06 to 02:34:33 (10.5 minutes): the first reading quiet
(3.0 %), every run bracketed under 5 % (1.2 to 4.0 %), none repeated. Main 20314f9's build against
the slice's (aa9489b3, the head's code), two trees at paths of equal length, the builds alternating
run by run, medians of five. D.1's criterion with the harness (`cargo test --release -p mt-heap
--test ephemeron_costs -- --ignored --nocapture`), the runtime's pause per collection in ms, the
ephemerons and their strongly held twins alternating round by round, five rounds each:

| shape, pairs | ephemerons (range) | twin (range) | ratio | deferred |
|---|---:|---:|---:|---:|
| chain, 10 000 | 0.299 (0.291–0.314) | 0.195 (0.180–0.203) | 1.53 | 9 999 |
| fan, keys held, 10 000 | 0.334 (0.331–0.358) | 0.287 (0.284–0.313) | 1.16 | 0 |
| fan through a hub, 10 000 | 0.384 (0.370–0.413) | 0.340 (0.317–0.368) | 1.13 | 10 000 |
| fan, keys dropped, 10 000 | 0.207 (0.191–0.221) | 0.285 (0.277–0.292) | 0.73 | 10 000 |
| chain, 100 000 | 2.940 (2.856–3.181) | 1.983 (1.865–2.059) | 1.48 | 99 999 |
| fan, keys held, 100 000 | 3.388 (3.343–3.408) | 3.003 (2.990–3.013) | 1.13 | 0 |
| fan through a hub, 100 000 | 3.966 (3.921–3.991) | 3.221 (3.158–3.289) | 1.23 | 100 000 |
| fan, keys dropped, 100 000 | 2.076 (2.061–2.258) | 2.946 (2.893–3.105) | 0.70 | 100 000 |

| `gc_costs --only heap`: graph, workers | base (range) | mine (range) | mine/base |
|---|---:|---:|---:|
| 10 MB, 1 worker | 7.09 (7.04–7.16) | 6.99 (6.90–7.03) | 0.986 |
| 10 MB, 4 workers | 7.12 (7.09–7.22) | 7.03 (7.00–7.09) | 0.987 |
| 10 MB, 15 workers | 7.28 (7.26–7.42) | 7.42 (7.26–7.60) | 1.019 |
| 100 MB, 1 worker | 39.42 (39.17–39.57) | 38.63 (38.28–38.76) | 0.980 |
| 100 MB, 4 workers | 39.97 (39.62–40.54) | 39.33 (38.49–39.37) | 0.984 |
| 100 MB, 15 workers | 40.04 (39.90–40.18) | 39.75 (39.62–39.89) | 0.993 |
| 1 GB, 1 worker | 352.69 (351.58–355.40) | 350.87 (350.45–351.37) | 0.995 |
| 1 GB, 4 workers | 363.04 (361.24–363.73) | 359.84 (357.39–360.68) | 0.991 |
| 1 GB, 15 workers | 366.05 (364.52–368.32) | 363.10 (362.48–364.00) | 0.992 |

`tx_costs --only plain` (C.1's dispatch-bound loop; ms per million iterations): base 3008
(2991–3076), mine 3026 (3010–3059), 1.006.

What they say. **D.1's criterion holds**: every shape stays within twice its twin's pause, the chain
the dearest at 1.53 and 1.48 — each link deferred and released once —, the hub at 1.13 and 1.23, a
fan of held keys at 1.16 and 1.13 (no deferral: recording and deciding each ephemeron), and a fan of
dropped keys cheaper than its twin (0.73, 0.70), its cleared keys and value parts not copied; the
pause is linear in the pairs (the chain 0.299 to 2.940 ms for ten times the pairs). **A heap without
ephemerons is no slower than main's**: the heap section's medians lie at 0.980 to 1.019 of main's —
below main's whole range in eight rows, by 0.5 to 2 %, and above only at 10 MB on 15 workers, where
the two ranges overlap. The one bit test per copied object does not show; the slice's collector is a
little faster, perhaps because the scan now tests for the two scanned formats in one match, perhaps
by the code's layout — stated, not taken apart. **C.1's `Plain` loop is unchanged** (1.006, each
median inside the other's range): kind 5's decode is the bounds test of the five formats one higher,
where A11.3's 3.3 % came from mapping a kind onto `Bytes`.

**Rows for WS-H2** (`docs/*`): `docs/use/web-tools.md`'s list of the `#type`s `definition` renders
(`code.class`, "since slice WS-E8.4 with `#type` as `Behavior >> instanceShape` answers it") gains
`#ephemeron` after `#weak`; `docs/maintain/development.md`'s row of `manytalk inspect` gains "the weak
objects and ephemerons the image carries (`weak objects: N of kind 4 (weak), M of kind 5
(ephemerons; ADR-023 B.2, D.1)`; slice WS-W2.2)" after the byte values; `docs/understand/architecture.md`'s
header table, row "H0 8–15 FORMAT", gains "ephemeron (kind 5, ADR-023 D.1)" after "weak", its row of
bit 0 (GC mark) "set during a copy on a from-space key deferred ephemerons wait on, whose H1 then
threads their list (ADR-023 D.1)", and its `mt-heap` line "the weak policy, the ephemeron fixpoint
and the ephemeron roots' interface".

**What W2.3 must know.**

- *The interface* is the section above: `mt_heap::{EphemeronRoots, EphemeronRootHolder,
  SettledEphemeronRoot}`, opened inside the holder's `Roots::trace`, settled once per naming after
  the copy. A pair the holder names must not also be visited with the visitor in the same trace;
  `open` answering `None` (no collection on this thread) means trace the pair strongly. The
  stand-in holder of `mt-heap`'s `tests/properties.rs` is the model of a holder's two sides.
- *An image save* names the pairs in its own collection — the holder may reclaim the unreached ones
  when it is settled, before the image is written — and its enumeration of the persisted roots,
  outside that collection, traces the remaining pairs strongly, so the idle actors a save writes
  travel with their records (D.6); `Heap::load`'s relocation settles a table no holder fills.
- *Counts*: `GcStats::ephemerons_cleared` counts the heap's ephemerons only, so `weakStats`'
  `actorsCollected` (its fourth field, `system.rs`'s `weak_stats`) is the holder's own count;
  `ephemerons_deferred` counts the named pairs it deferred too. The third field, `symbolsDropped`,
  is still 0.
- *The symbol table's round* fits where W2.1 said, after `settle_weak` — now after
  `finish_ephemerons`, so that a Symbol a surviving ephemeron's value part reaches is kept — and
  before `process_weak`.
- W2.1's Level 0 note (its departure 7) applies to every clearing leg of the actors' tests.

## Implementation notes of slice W2.3 (WS-W, round 2)

Slice WS-W2.3 (G.5; D.3, D.4, D.5, D.6, F with D47's question 6) on main 20314f9 and, from the
bridge on, main 3b7b0b5 (WS-W2.2 merged), 2026-10-31: the runtime's own weak structures, W2's last
part. Runtime layout 10 (W2.1's), image format 1 and
bytecode 2 unchanged: the symbol table keeps its pointer format and an actor record lives in the
ledger, so no word of an image changes its meaning.

**What landed, crate by crate.**

- *`mt-heap`* (`gc.rs`): the **weak symbol table** (D.3). `SymbolTable::find` reads special
  object 5 of the image root before anything moves, by the layout `mt-boot` gives an image — a
  special-objects array of exactly `special_objects::COUNT` slots whose slot 5 is a two-slot pointer
  object over a pointer array, `SIZE` within it —, so a heap without an image (a test's, the
  builder's before it installs the root) has none. The copy moves the array first, as its chunk's
  first object, and sets that chunk's scan past it (`Copier::copy_unscanned`), so its slots are
  never traced whatever else reaches the array — a grower's root included — and no copied object
  pays a test. Once the strong edges are closed — after `settle_weak` and W2.2's
  `finish_ephemerons`, before `process_weak`, so that a Symbol a surviving ephemeron's value part
  reaches is kept — `Copier::settle_symbols` keeps each of the first `SIZE` entries whose Symbol
  something else copied (a literal or a selector, a binding's key, a class's name, a field, a
  traced root), moves
  the survivors down in their byte order, writes `nil` into every slot after them and the count
  into the table's `SIZE`; the array keeps its capacity. Every copy does it, a collection's and
  the load's alike (D.6): the save compacts, and the load, whose roots reach what the save's did,
  drops nothing more. `GcStats::symbols_dropped` counts the drops; a debug build asserts that the
  symbol lock is free when the copy starts (D.3: never held across a safepoint).
- *`mt-interp`*: **the grower** (`runtime.rs`): `Interpreter::intern` allocates a larger array
  outside the lock when the table is full and, in the next round under the lock, copies the full
  table into it and installs it in the same critical section, as `LiveHeap::intern_symbol` does —
  the allocation alone outside the lock —; `grow_symbols` is gone. A failed allocation leaves the
  scratch holder as it found it. **The audit's one change** (`runtime.rs`, `plans.rs`; below):
  `KnownSelectors` keeps the five Symbols lease handles carry (`HANDLE_SYMBOLS`, the field
  `handle_symbols`), which `intern_handle_symbols` interns into it at an operation's admission and
  `fill_child_authority` reads at each materialisation. **The bridge to W2.2's ephemeron roots**
  (`actors.rs`; D.4): `trace_ledger`, which the interpreter that traces the shared state calls
  in place of `Ledger::trace_roots` (WS-L's `lib.rs`, a commit of its own, one line), opens
  `mt_heap::EphemeronRoots` over a holder made afresh over the ledger the interpreter holds now
  (`Interpreter::set_ledger` may replace it) and has the ledger name its collectable records
  through `NamedActors`, the record's `ActorId` the tag (slot high, generation low); outside a
  collection's root tracing it traces every record strongly. `ActorRoots`, the
  `EphemeronRootHolder`, hands each pair's fate to `Ledger::settle_actor_ephemerons` after the
  fixpoint. **The actor table's executor part** (`actors.rs`): `actorSpawn` that finds the table
  full collects once and asks again when the ledger counts a collectable record (D.4).
  `weakStats` (`primitives/system.rs`) answers `symbolsDropped` from `GcStats` and
  `actorsCollected` from the ledger, which counts its collections apart, since
  `GcStats::ephemerons_cleared` counts the heap's ephemerons alone.
- *`mt-ledger`* (`actors.rs`, `lib.rs`): **the actor table's split** (D.4).
  `ActorRecord::is_collectable` — accepting, initialised, idle, `holds == 0` —; the trait
  `ActorEphemerons`, through which `Ledger::trace_roots_with` names each collectable record — its
  reference the key, `[behaviour, name, reporter, environment]` the value part
  (`ACTOR_VALUE_PART`) — instead of visiting it, `trace_roots` tracing every record strongly as
  before; `Ledger::settle_actor_ephemerons` over `ActorEphemeron::Reached { key, value_part }` and
  `Unreached`: a reached record takes its relocated oops, an unreached one passes to `Terminated`,
  its oops set to `Oop::NULL`, and is reclaimed under the next generation, counted by
  `collected_actors` beside `reclaimed_actors`; `collectable_actors`, the count a full table asks.
  `close_idle_actors_since` is gone. The crate still depends on `mt-core` alone.
- *`manytalk`* (`test.rs`, `session.rs`): **the runner's close ended** (D47, question 6): no
  call of `close_idle_actors_since` after a test. Once the tests since its last collection have
  left sixteen idle, unheld actors (`retirement::ACTOR_BATCH`, counted by spawn serial,
  `Ledger::collectable_actors_since`), the runner collects between two tests
  (`Session::collect`) and forces the retirement batch (`retire_settled(true)`, ADR-018 G.3)
  (departure 10); the leftover-turn report keeps a turn's pid and its actor's name as text, the
  module documentation says what the runner keeps and why.
  `build.rs` (D.6): `manytalk build` collects over the session's roots before
  `persist_actors`, since the save's own collection keeps the persisted roots alone and never
  traces the ledger, so the idle actors nothing reaches are reclaimed before the idle accepting
  ones are written.
- *The corpus*: `ActorReference`'s class comment (the new contract: an idle actor nothing reaches
  is reclaimed, busy ones and a request cycle's stay, no message is sent); `RuntimeDiagnostics`'
  comments of `weakReferences`, `actors` and `actorCounts` and `corpus/PRIMITIVES.md`'s rows of
  `weakStats`, `actorCounts`, `stringAsSymbol` and `actorSpawn` (WS-L's files, a commit of their
  own); `RuntimeTablesTest`'s two legs; `ActorReclamationTest`'s six legs with the fixture
  `ActorReclamationFixture`.

**The audit** (D.3): the 12 non-creating lookups in 11 files, each with its verdict — *interns*,
*traced root*, or *absence as before*, where absence now also means that nothing uses the
Symbol, which the lookup's caller already read as "nothing has it":

| Site | Symbols | Verdict |
|---|---|---|
| `mt-interp/src/runtime.rs`, `KnownSelectors::resolve` (at `Interpreter::new`) | `doesNotUnderstand:`, `handles:`, `mustBeBoolean`, `signal`, `value`, `value:`, `new`, `at:put:`, `var` | traced root (`selectors`); each a kernel method's selector, `var` a declarations record's form; absence as before (`MissingSelector`, `declares_var`'s bytes) |
| `mt-interp/src/lib.rs`, `resolve_outcome_symbols` | the outcome Symbols | traced root (`outcome_symbols`); `ensure_outcome_symbols` interns a missing one before an acceptance |
| `mt-interp/src/actors.rs`, `ActorSymbols::resolve` | the actor Symbols | traced root (`actor_symbols`); `ensure_actor_symbols` interns a missing one before a spawn or a send |
| `mt-interp/src/transactions.rs`, `abort_exhausted` | `ResourceExhausted`, `error` | absence as before (`nil`, allocation-free by design): a class record's name, a root of every collection, and a literal of `TransactionFailure class >> origins` |
| `mt-interp/src/invocations.rs`, `callback_entry_selector` | `privateCallback:` and its two siblings | absence as before (`None`): `SafeCallable`'s selectors; its cache is dropped at every collection and read afresh, never stale |
| `mt-interp/src/executor.rs`, `send_to_actor` | the host's selector (`serve`'s `#stop`) | absence as before (`MissingSelector`): `HttpServer >> stop`'s selector |
| `mt-interp/src/plans.rs`, `fill_child_authority` | `exclusive`, `readOnly`, `active`, `explicit`, `nondelegable` | **traced root, changed**: interned at the admission into `KnownSelectors::handle_symbols`, read from there at each materialisation (the table as the fallback of another worker's interpreter, which the admitting one keeps interned); before the change `#explicit`, no literal of the corpus, would have been dropped by a collection between the admission and a materialisation and an allocation lease's `kind` read `nil` |
| `mt-interp/src/primitives/system.rs`, `parse_definition` | the new class's name | absence as before: a name bound in `Smalltalk` is a key of the globals table, so absence means unbound |
| `mt-facilities/src/projection.rs`, `named_slot` | an instance variable's name | absence as before: every instance variable name is a Symbol of its class's `INSTANCE_VARIABLE_NAMES` |
| `mt-tx/src/export.rs`, `find` (the fill under exhaustion) | `error`, a reason's Symbol | absence as before (`nil`): `TransactionFailure class >> reasons` and `origins` and `StructuredFailure`'s literals name them; a reason no literal names (`cleanupFailureNoDetail`, `vmFault`) reads `nil` as before, now also when an earlier export interned it and nothing kept it — the packed minimal record carries the reason |
| `mt-tx/src/export.rs`, `symbol` | an origin, a reason | interns (found or interned, outside any attempt's chunks) |
| `manytalk/src/session.rs`, `Session::symbol` | `bootstrap`, `flush`, `selector:`, `runCase`, `printString`, a test's selector | absence as before (an error): each a method's selector in the image |

`ownership.rs`' byte-comparing `symbol_named`, `runtime.rs`' wrappers (`find_symbol`,
`find_symbol_bytes`, `symbol_named`) and `inspect`'s offline `ImageView::find_symbol` are no
sites, as D.3 says.

**Counts** (`manytalk test` on a fresh image of the slice's tree merged with main 3b7b0b5): 1815
tests, 1724 passing and 91 skipped under each executor (main's 1807, 1716 and 91 and the slice's
eight: `RuntimeTablesTest`'s two, `ActorReclamationTest`'s six); with `--level0` 1771 passing and
44 skipped under each executor (main's 1763 and 44); the fault-injection build 1768 passing and 47
skipped under each executor (main's 1760 and 47). `manytalk inspect`: 580 classes (main's 579 and
`ActorReclamationFixture`), 6959 methods (6936 and 23), 9847 Symbols and the image's four actors,
all reached. Every Symbol the build of the slice's corpus interned is used by something; main's
corpus built by the slice's binary keeps 9819 Symbols where main's binary keeps 9820, so the
build's save drops one, and a session drops what it interns and lets go of (a probe of 100 fresh
spellings: exactly 100 dropped at the next collection).

**Verification** (the slice's tree merged with main 3b7b0b5, 2026-10-31, between WS-P2.2's holds):
`scripts/check.sh` passed (05:13 to 05:33; its `cargo test` of the workspace 1186 tests, the
slice's eight among them — two of `mt-heap`'s properties, three of `mt-ledger`, two of
`mt-interp`'s executor tests, one of `serve.rs` — and `mt-boot`'s image round trip);
`ActorReclamationTest` and `RuntimeTablesTest` over parallel seeds 1..20, 16 of 16;
`MANYTALK_GC_STRESS=1` under the reference executor with the final binary (no per-test limit, the
reference executor's default) — `ActorReclamationTest` at `--ledger-actors 32`, 11 of 11, and the
actor suites (`ActorTest`, `Conformance-Actors`, `Example06`, `HandOverTest`) with
`RuntimeTablesTest`, 83 tests, 82 passing and one skipped (a fault-injection test), in 270 s —
and `=3` under the parallel executor over seeds 1..3 (`--timeout 120`), 11 of 11 and 82 passing,
one skipped. (Under `=1` `ActorMailboxTest >> testAMailboxWithoutADeclarationIsBoundedByTheDefault`
takes 131 s on main's build and 134 s on the slice's, alone; a `--timeout 120` stops it on both.)
The stage-3 soak selection over 200 parallel seeds at the default `--ledger-actors` without the
close: 637 tests, 561 passing and 76 skipped, at most 22 actor records at once (departure 10). Two
builds byte-identical, and identical to the suites' image; `verify` ok, and the bootstrap fixpoint
under the parallel executor (`verify --fixpoint --parallel`, the release gate's step) 6959 methods
and 7842 blocks without a difference.

**Verification on the tree merged with main 8b5a8ef** (slices WS-P2.2 and WS-L1.4, after the
hold): the suite on a fresh image, 1815 tests, 1724 passing and 91 skipped under each executor and
with `--level0` 1771 passing and 44 skipped under each, the counts above, since main's corpus did
not change; `scripts/check.sh` passed (07:10 to 07:30; its `cargo test` 1187 tests, WS-L1.4's one
among them).

**The numbers.** One hold, 2026-10-31 06:12:05 to 07:03:59 (51.9 minutes): main 3b7b0b5's build —
the slice's merge base, with the runner's close, and a measurement-only line printing the slice's
`ledger watch` line — against the slice's head (ef51bb6b, the code of 73ae81ac), two trees at
paths of equal length, the builds alternating run by run, every run bracketed by CPU readings.
The first reading was quiet (3.7 %); of the 34 runs eight were repeated once for a reading of 5 %
or more, and 32 of the 34 kept read 1.5 to 4.6 % on both sides; two suite runs of the slice's read
above 5 % in both tries, and the table keeps their first (each within 0.06 s of its build's other
runs).

*The stage-3 soak selection* (`docs/maintain/conformance.md`'s filters, `--coverage`) over 200 parallel
seeds at the default `--ledger-actors`, two runs per build:

| build | wall, s | tests | actor records at most, at the end | peak RSS, MiB | user + sys, s |
|---|---:|---|---:|---:|---:|
| main 3b7b0b5, the close | 258.7, 258.9 | 635: 559 passing, 76 skipped | 7, 4 | 151.2, 151.6 | 537, 536 |
| the slice, collections | 272.4, 273.6 | 637: 561 passing, 76 skipped | 22, 12 | 153.9, 153.6 | 625, 626 |

The slice's soak takes 5.5 % longer (273.0 s against 258.8, the means). Its own two
`RuntimeTablesTest` legs take about 10 s of the 14.2 (7.5 and 2.4 s over their 200 seeds); the 635
tests both builds run take 262.1 and 263.2 s against 258.4 and 258.6, 1.6 % (about 4 s) more: the
runner's collections between tests and the retirement batches they force, which the tests that
leave idle actors pay (`ActorTest`'s legs 0.1 to 0.14 s more over their 200 seeds), and whose stops
of fifteen workers show in the CPU time, the system's share most of it. No test comes near its
budget (`--test-budget`, twenty times the per-test limit of 10 s): the longest,
`ObjectBranchesTest >> testObjectHasExactlyTheTwoRoots`, takes 43.2 to 43.5 s over its 200 seeds
on both builds. So the collections cost the soak within its budget, and the close stays ended.

*The suite* (medians of five, the seconds `manytalk test` prints; and the same over the 1807 tests
both builds run):

| executor | main (range) | slice (range) | slice/main | the tests both run | peak RSS, MiB |
|---|---:|---:|---:|---:|---:|
| reference | 29.51 (29.41–29.73) | 29.65 (29.56–29.79) | 1.005 | 28.96, 28.91: 0.998 | 150.3, 164.7 |
| parallel | 29.64 (29.53–29.75) | 29.96 (29.87–30.17) | 1.011 | 28.96, 29.08: 1.004 | 153.8, 170.1 |

The suite's higher peak RSS is the slice's new legs': main's corpus run by the slice's binary peaks
at 152.5 MiB, 2.2 MiB above main's binary, and the two test classes alone at 83.6 MiB against 50.6
for main's legs of the same classes (both outside the hold; RSS, not time).

*`gc_costs --only heap,roots`* (five runs per build, base, mine, mine, base, …; the runtime's
pause per collection in ms, medians and ranges):

| `gc_costs --only heap`: graph, workers | base (range) | mine (range) | mine/base |
|---|---:|---:|---:|
| 10 MB, 1 worker | 6.99 (6.97–7.05) | 7.11 (6.96–7.34) | 1.017 |
| 10 MB, 4 workers | 7.07 (7.01–7.09) | 7.11 (7.03–7.54) | 1.006 |
| 10 MB, 15 workers | 7.26 (7.25–7.27) | 7.54 (7.31–7.87) | 1.039 |
| 100 MB, 1 worker | 38.64 (38.52–38.75) | 38.60 (38.32–39.31) | 0.999 |
| 100 MB, 4 workers | 39.36 (38.56–39.44) | 39.39 (39.15–39.44) | 1.001 |
| 100 MB, 15 workers | 39.55 (39.45–40.97) | 39.75 (39.49–39.92) | 1.005 |
| 1 GB, 1 worker | 351.39 (351.21–352.29) | 351.77 (350.74–353.56) | 1.001 |
| 1 GB, 4 workers | 359.84 (359.06–359.89) | 360.66 (356.66–361.90) | 1.002 |
| 1 GB, 15 workers | 363.91 (362.26–364.86) | 364.54 (363.50–366.16) | 1.002 |

| `gc_costs --only roots`: root kind | base: at the base, peak, after | mine | mine/base |
|---|---:|---:|---:|
| live children (10 000 futures) | 3.57, 5.58, 3.79 | 3.63, 5.67, 3.83 | 1.017, 1.016, 1.011 |
| endpoints (10 000 receivers) | 3.59, 3.83, 3.53 | 3.67, 3.89, 3.63 | 1.022, 1.016, 1.028 |
| leases and grants (10 000 forks) | 3.57, 6.11, 3.58 | 3.67, 6.11, 3.61 | 1.028, 1.000, 1.008 |
| actors (4 000) | 3.57, 3.79, 3.56 | 3.60, 3.91, 3.62 | 1.008, 1.032, 1.017 |
| regions | 3.56, 4.14, 3.56 | 3.61, 4.20, 3.63 | 1.014, 1.014, 1.020 |

What they say. From 100 MB of live heap up the heap section's medians lie within 0.5 % of main's,
inside main's range but for 1 GB on 4 workers (0.2 % above it). Below, the slice pays a fixed cost:
0.04 to 0.28 ms of a 7 ms pause at 10 MB (0.6 to 3.9 %; the 15-worker row, with the widest range,
the most) and 0.03 to 0.10 ms of 3.5 to 6.1 ms in the in-process roots section, slower in 14 of its
15 rows — the symbol table's pass, which every collection makes (D.3), reading the header of each
of its 9 847 entries' Symbols, scattered over the from-space, and closing the table up, so a table
without a droppable Symbol pays it too: not within noise for small heaps; stated, not removed. At
the actors' peak, where a holder keeps 4 000 idle actors reachable, each record is named as an
ephemeron root and settled after the fixpoint: 0.12 ms more (1.032), about 30 ns a record.

**Departures**, each decided conservatively:

1. **The count of idle unheld records is counted when asked** (D.4: "a count the ledger keeps"):
   `Ledger::collectable_actors` passes over the table under its read lock on the full-table path
   alone, exact and costing no transition anything; a counter kept up to date would have to follow
   every acceptance, turn end, hold, sender and init turn.
2. **The symbol table is recognised by its structure**: no flag tells the heap that it holds an
   image, so `SymbolTable::find` requires the layout `mt-boot` gives every image (above); a test's
   heap or the builder's before it installs the root treats nothing so.
3. **The array is copied first, as its chunk's first object**, its chunk's scan set past it,
   instead of a test per copied or scanned object; the to-space order of the Symbols changes (they
   are copied where something first reaches them, no longer together behind the table).
4. **`close_idle_actors_since` is removed**, not kept unused; `next_actor_serial` stays, still
   public.
5. **The audit's traced root is `KnownSelectors`** (`handle_symbols`, beside `var_form`, which is
   no selector either), rather than a new root in WS-L's `lib.rs`.
6. **The holder is made afresh at every trace** of the ledger, one small allocation per
   collection, rather than kept beside the ledger: `Interpreter::set_ledger` may replace the
   ledger after the interpreter was made.
7. **`manytalk build` collects before `persist_actors`** (D.6's "the save's collection reclaims
   the unreachable idle actors before the idle accepting ones are written"): the save's own
   collection traces the persisted roots alone, never the ledger, so a collection over the
   session's roots comes first. Of the boot's actors the image keeps its four, all of them reached
   (`PackageManager`, `SystemChangeNotifier`, `Transcript`, `persisted`).
8. **`RuntimeTablesTest` cannot see the table's capacity** (no diagnostic answers it, and
   compatibility row 41 keeps it so), so its concurrent leg grows the table only where a session's
   room runs out; the growth itself is certain in `mt-interp`'s
   `the_symbol_table_grows_under_concurrent_interning_and_collector_stress`, which trims the
   table to its `SIZE` first.
9. **A table full of busy actors refuses after one collection in a real session**: the image's
   idle services are collectable records that something reaches, so `actorSpawn` collects once,
   reclaims nothing and refuses; "at once" holds where no collectable record exists, which
   `mt-ledger`'s `a_full_table_counts_the_records_a_collection_could_reclaim` checks.
10. **The runner collects between two tests once sixteen idle actors have accumulated** since
    its last collection (`retirement::ACTOR_BATCH`; D47's "reclaimed by collections" given a
    place): without it a collection inside a later test reclaimed them there, and the retirement
    batch that followed changed `RuntimeDiagnostics ledgerCounts`' regions under that test's
    before-and-after check — the first soak over 200 seeds failed so, `ActorMailboxTest >>
    testFullRejectingMailboxRefusesAnEnvelopeWithoutTransfer` at seed 164, the regions 261
    before and 8 after (the corpus makes 95 such checks), with at most 3026 actor records at once.
    Fewer than sixteen leftovers cannot start a batch inside a test by themselves, the isolation
    the close's reclaims between tests gave; collecting after every test that left one cost the
    soak a quarter more time (359 s against main's 285, data outside a hold). The collection
    reclaims only what nothing reaches; an actor something reaches lives on.
11. **`MANYTALK_LEDGER_WATCH` reports the actor table's slots** at the end of a run, the most
    records that existed at once (a freed slot is reused before a new one is made), so that the
    soak's peak of actor records is read off a run (`crates/manytalk/src/test.rs`, WS-D8's file).

**Rows for WS-H2** (`docs/*`, sent as rows):

- `docs/maintain/development.md`, the `manytalk test` row: "after each test the `Transcript` service is
  drained and the actors the test spawned that are still accepting and idle are closed (their
  records reclaimed, ADR-017 amendment "M4 slice 0")" becomes "after each test the `Transcript`
  service is drained; the runner closes no actor — a collection reclaims a finished test's idle
  actors that nothing reaches, as outside the runner, the runner collecting between two tests
  once the tests since its last collection have left sixteen of them (ADR-023 D.4; the owner's
  decision D47, question 6; slice WS-W2.3)"; in "Debugging and fault injection", "`manytalk
  test` closes the actors a test leaves idle when it ends, so their records are reclaimed too"
  becomes "an idle
  actor nothing reaches is reclaimed by the next collection, and a spawn that finds the table full
  collects once first (ADR-023 D.4), so `--ledger-actors` bounds the actors alive at once"; and in
  the parallel paragraph "since M4 slice 0 it runs at the default `--ledger-actors`, the records
  of terminated actors being reclaimed" gains ", and since slice WS-W2.3 those of idle actors
  nothing reaches"; the "Ledger watch" bullet gains "and, at the end of the run, `ledger watch: at
  most N actor record(s) at once over the run (the actor table's slots), M exist now` (slice
  WS-W2.3)".
- `docs/understand/architecture.md`: the shared-state bullet's "The symbol table is read and changed under
  the heap's symbol lock" gains "and is weak on allocations: every collection drops a Symbol
  nothing else reaches and compacts the table in its order (ADR-023 D.3)"; the actors paragraph's
  "Idle actors nobody can reach are not reclaimed (that needs weak references); `manytalk test`
  closes the idle actors a finished test leaves behind" becomes "An idle actor nobody can reach is
  reclaimed by the collection that finds it so — its record traced as an ephemeron root, its
  reference the key (ADR-023 D.4) —, which ended the test runner's close of idle actors (D47)";
  and `mt-heap`'s line gains "the weak symbol table".
- `docs/maintain/conformance.md`: the leftover-turn paragraph's "once it has drained the `Transcript`
  service and closed the idle actors" loses "and closed the idle actors"; the stage-3 gate's
  comment "since M4 slice 0 the runner closes the actors a test leaves idle and terminated actors'
  records are reclaimed" becomes "terminated actors' records are reclaimed, and since slice
  WS-W2.3 a collection reclaims an idle actor nothing reaches"; and the paragraphs "Freeing actor
  records" and `PrimitiveBarrierTest`'s keeper actors, which say the runner closes them, say that
  the collections reclaim them.

**What H2.2 must know** (`SECURITY.md`'s known limits, ADR-022's notes of slice H2.1): "an actor
spawned from the workspace and never closed stays for the server's lifetime even when nothing can
reach it any more (reclaiming those needs weak references)" no longer holds: since slice WS-W2.3
an idle actor nothing reaches is reclaimed by the next collection, and a spawn that finds the table
full collects once before it refuses. What stays: an actor something still reaches — a reference
kept in a session's evaluation results or inspected objects, a subscription — lives on; a busy
actor stays, and two actors left in a request cycle stay deadlocked, busy, never reclaimed; the
table's capacity (`--ledger-actors`, 4096) still bounds the actors alive at once, a self-inflicted
exhaustion as before. Symbols an evaluation interns no longer accumulate either: the symbol table
drops those nothing uses.

## Amendment (ADR-028: C.3 (a) covers a process with an open chain, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) amends this record: C.3 (a) covers a process
with an open chain under `--level0=broad` (ADR-028 I.5) — a weak slot a segment writes is
undo-logged as any owned slot, the log a root holding the old referent, and the collector's report
`mt_heap::note_inside_attempt`, made today when `txn` is set, is extended by slice WS-L2.1 to a
`Level0Chain` record, so that the process's weak structures hold strongly for each collection during
the chain —; C.4 is unchanged.

*Slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* nothing changed here; no chain
exists before WS-L2.1.

## Amendment (ADR-034 slice WS-RC1: D.1, D.3 and D.4 in a sliding compaction, 2026-11-18)

A sliding compaction (ADR-034 A.2, A.5, A.6; `--gc-compact always`) runs D.1, D.3 and D.4 in place,
"copied" read as "marked":

- *D.1.* The index is the copy's (`EphemeronIndex`, by word index; nothing moves while marking), a
  key's state read from its bit in the bitmap of live words. The index's marks are undone at the
  claim: the thread that claims an object whose H0 carries the GC mark releases its waiters under
  the index's mutex, writes the key's true H1 back in place and clears the mark before anything
  scans the object or reads its tag. What is still deferred when the fixpoint ends is taken by the
  keys whose bit is clear (`EphemeronIndex::drain_unmarked`), never by the H0 mark; an unreached
  key keeps its mark and threaded H1 among the dead words the slide overwrites or leaves above
  the top.
- *D.3.* The symbol table's array is marked with its slots untraced and settled in place after the
  fixpoint: a Symbol survives when its bit is set, the survivors move down the array in byte order,
  the slots after them `nil` and `SIZE` lowered; the slide then rewrites their addresses.
- *D.4.* The roots are visited twice in a compacting stop, and the naming of ephemeron roots is open
  in both visits: the first visit's pairs join the fixpoint, the second's are dropped, and the named
  pairs' oops are mapped after the summary and settled with their holders after the slide.

Nothing changes for the copy; the weak policy (B.2) and the weak pass decide and clear as before,
over the marked weak objects in place.

## Amendment (ADR-033 slice WS-FC1: D.1 and D.3 with the frozen code region, 2026-11-22)

Under `--gc-frozen-code on` (ADR-033 stage C, G.3) the image's code, Symbols and completed values
lie in a region no collection copies or traces. Its objects count as reached: **D.1**, an
ephemeron's key in the region is reached (`KeyState::Reached`), so the pair is kept and its value
part traced, in the copy and in a sliding compaction alike; a weak object's referent in the region
is never cleared, the weak pass leaving it as it is; **D.3**, a Symbol in the region is kept by the
symbol table's settlement where it lies, in the array's order with the semispace's survivors, and
never counted among `symbolsDropped`. The weak policy (B.2) is unchanged; the region holds tags 0
and 1 only and no ephemeron (format kind 5 is never a completed value's, D.1). At `off`, the
default until slice WS-FC4, nothing changes.

*In a re-form* (ADR-033 G.7, H.9; slice WS-FC3, the batch review's n1), the one collection that
traces the region, the code does otherwise: its mark traces every weak object and ephemeron
strongly, so that **D.1**'s keys and a weak object's referents in the region are kept — mapped to
their new addresses by the weak pass and the ephemerons' forwarding —, and **D.3**'s settlement
drops a region Symbol only the table holds, as it drops a semispace one, counting it among
`symbolsDropped`; a region Symbol something else reaches is kept at its new address.

## Amendment (slice WS-K93: A.6's list gains nil's, true's and false's classes, 2026-12-15)

The administrator's decision D190 (4), about 09:59: "Yes, we should not allow subclasses of
UndefinedObject, True and False and we should state why. One can still clone that to another
tree." A.6's list of classes that take no subclass gains `UndefinedObject`, `True` and `False`.
Unlike `WeakArray` and `Ephemeron`, whose refusal is M8's, theirs holds for good: nil, true and
false are the one instance of their class each (D190 (2)). A subclass's instance would inherit
`isNil` or `ifTrue:` answering as nil or a Boolean, while every inlined site and the identity test
take it for another object. A class that wants their protocol copies it into a hierarchy of its
own.

The three twins name the five classes in one order, each refusal with one text, which states why:

- `mt_syntax::tonel::UNSUBCLASSABLE_CLASSES` with `unsubclassable_message`, which the Tonel reader
  and the boot planner give;
- `mt-interp`'s `primitives/system.rs` `UNSUBCLASSABLE_CLASSES`, which `classDefine` gives after
  `superclass: `;
- `ClassDefinitionReader class >> unsubclassableMessageFor:`.

The text, for `True`: "True takes no subclass (D190): nil, true and false are the one instance of
their class each, by definition; a subclass's instance would inherit isNil or ifTrue: answering as
nil or a Boolean, while every inlined site and the identity test take it for another object; a
class that wants their protocol copies it into a hierarchy of its own". The classes are recognised
by name, as A.6 recognises the two, so the class object or its Symbol is refused alike. So is a
new version of an existing class re-parented under one of them, and so are `PackageManager`'s and
MCP's `define_class` and a load from disk, which reach `classDefine`. No primitive changes an
existing class's superclass. `classDefine` also refuses the three names, so no new version of
the three classes is made (the slice's review; ADR-004's amendment). `Boolean` stays open. A unit test in `system.rs` holds the run-time
twin to the Tonel reader's names and texts. ADR-004's amendment of the slice lists the tests of
every path.

## Note (slice WS-PF6 and its review RV-PF6, 2026-12-22: `basicResize:` on a weak object; D205)

"`basicResize:` fills with `nil`" (C.4's notes above) holds for every dropped slot but one: the last
physical slot of a shrunk weak object holds its logical length as a SmallInteger (H0's RESIZED;
ADR-001's amendment of slice WS-PF6). The slot lies beyond the logical size, which every reader
bounds, and the weak pass skips an immediate as it skips `nil`, so the policy table (B.2) is
unchanged; a growth back over it writes `nil` again. The runtime's own weak tables are tag 0, which
`basicResize:` refuses.

## Amendment (the Foundation revision of 2026-12-26: D.4 has its text in the specification)

D.4 rested on the latitude of reclamation (Companion §1.4, §15.8), and the revision of 2026-12-24 had an
idle actor kept for ever, so that ManyTalk deviated on the administrator's decision (D47, D222). The
revision of 2026-12-26 gives the rule: an actor that something can still reach always counts, and one
that nothing can reach may stop counting (§4.12.4, "Collection of actors"; §15.7, §29). The code does not
change. What the text and D.4 say of the same thing:

| §4.12.4 | D.4 |
|---|---|
| `Accepting`, no turn, an empty accepted sequence | `ActorRecord::is_collectable`: accepting, past its init turn, idle, no sender waiting, and no message still being done with |
| No root but the states of those actors leads to a reference or a control handle | The reference is the key of an ephemeron root. An `ActorControl` holds the reference, so one key stands for both |
| A set is collected in one event | The world is stopped, and the fixpoint finds every member of a set unreached together |
| The decision covers every allocation that holds such a reference | Their weak references are cleared in the same collection |
| No termination, and nothing reported | `settle_actor_ephemerons` runs no code. Its record passes through `Terminated` on the way to the free slot, which is bookkeeping: nothing is left that could ask |

**Which of §29's two ways.** The section names a record of the references held outside a domain, which finds
single actors, and a trace across the storage of the group. ManyTalk has the second: it keeps no such
record, and the one trace of a full collection covers every domain. It therefore takes groups as well,
pairs, chains and rings of any size. A collection of a process's young space (ADR-037) takes no actor.

**An actor is a root until then.** What only the state of an idle actor reaches stays, and a transfer
acceptance (§4.17.4) never asks whether an actor can be reached.

Tests: `ActorCollectionTest` (F-34.3-327, F-34.3-845 to F-34.3-847, F-34.3-860, F-34.3-861 and the
arrangements that the statement names), beside `ActorReclamationTest`. With a runtime altered so that
it also takes actors that can be reached, F-34.3-845, F-34.3-847, F-34.3-861 and example 61 fail.

## Amendment (the Foundation revision of 2026-12-26: finalizers are an optional capability)

A.4 item 5 and C.7 promised that nothing is finalized, and the revision of 2026-12-24 asked every
implementation for finalizers, so that they were a known deviation. The revision of 2026-12-26 makes them
an optional capability (§28.4, "Finalizer execution"; Conformance) and keeps weak references in the
baseline. ManyTalk leaves finalizers out, for C.7's reasons. An implementation that does so rejects every
registration before effect with `CapabilityUnavailable`, whatever its arguments are, so the corpus has an
operation to reject: `Object >> whenUnreachableDo:`, the specification's conceptual selector. It is a
method like `Object >> become:`, without a primitive. It reads neither its receiver nor its argument,
and it takes an ordinary block as well, which would be a `BoundaryViolation` where finalizers are
provided. Inside a transaction it is no `TransactionEffectError`, since a registration would be
transactional. A value and `nil` understand it too. Row `R-21.1-11` of the statement, in
`StagedConformanceTest`.

## Amendment (a transfer clears weak references, 2027-01-01)

Until now a collection alone cleared a weak slot or an ephemeron (B.2, D.1). The acceptance of a transfer does as well, to those
that designate an object of the unit which nobody holds, and which therefore stays behind (§4.17.4 "Left out and carried",
§4.12.4 "Decided allocations"; ADR-011's amendment "a transfer is judged by its whole unit"). The effect is the one a
collection at that moment could have had: `nil` in the slot, and an ephemeron cleared whole. They lie in the unit itself or in
the storage of its former owner. A weak array in shared storage can designate no object of an owned region.
