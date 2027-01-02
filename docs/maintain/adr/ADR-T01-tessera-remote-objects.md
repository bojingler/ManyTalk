# ADR-T01: TESSERA on ManyTalk — remote objects: a home as an actor, a request as one turn that evaluates in a transaction it abandons and hands its change to every replica, a third root `RemoteObject`, a reference value that forwards, and TESSERA's canonical encoding with data types for ManyTalk's values

Status: Accepted (2026-11-24 22:39, the administrator); merged into `main` after 0.10.0 (D256). Its
notes are dated and stay as they were written on the branch `TESSERA`, where the extension was
developed until then. Its questions were decided
by the administrator the same day (T10 to T12, section "Decided"): the third root directly under
`Object` with its form outside the home a stand-in marked by a header bit, the write-set primitive,
the float type as CBOR's binary64 item. Written for milestone TM0 of the extension's plan; documents
and the spikes of `tessera/src/Tessera-Spikes` only. The record keeps its number, T01, and the
extension's decisions keep theirs, T1, T2, …, in [decisions.md](../decisions.md).
Date: 2026-11-24
Spec: TESSERA v1.6, its fourteenth draft since 2026-12-26 19:07 (its thirteenth from 15:34 that day, its
twelfth from 2026-12-25 03:15, its eleventh from an hour before, its tenth from 2026-12-24, its ninth from 2026-12-23 12:42, its eighth from that noon,
its seventh from that morning, its sixth from 2026-12-18 13:19, its fifth from that noon, its fourth from
that morning, its third from 2026-12-17, its second from 2026-12-15; v1.5's fourteenth draft until
2026-12-05)
([`spec/TESSERA_foundation_specification.md`](../../../spec/TESSERA_foundation_specification.md))
§0 to §2, §6.1 to §6.5, §7.1, §8, Appendix A; its reproducibility part, edition 18
([`spec/TESSERA-A1-edition-18.md`](../../../spec/TESSERA-A1-edition-18.md); edition 17 from the tenth to
the twelfth draft, edition 16 before), R1 to R9; the Foundation
§1, §2.1, §3.4.1, §4.1, §13 to §15, §16.6, §18, §19.11, §28.3, §30. ADR-001, -002, -006, -007,
-008, -011, -014, -016, -017, -019, -021, -023, -035. TESSERA's decisions T1 to T9.
**A bare § in this record is the TESSERA specification's**, L with a number a line of it. A section of
ManyTalk's Foundation Specification is written "Foundation §".

## Context

**The administrator's words** (2026-11-24, the task of the branch, verbatim in its parts):

- "TESSERA was specified as an independent distributes Smalltalk system. Your task will be to
  incorporate its intended functionality as an extension to ManyTalk. The basic idea is to have it
  as a "RemoteObject" thing, a third hierarchy under "Object"."
- "Keep the changes "under the shared hood" small to make RemoteObjects work with the rest of the
  Corpus as well. RemoteObjects may as well contain "ordinary" Objects and should behave seamless
  in an image."
- "Try to implement as much as possible in ManyTalk. Make use of its Parallel Extensions."
- "To facilitate development and testing, the security layer shall be implemented late. Wherever
  the security layer is design relevant, implement stubs from the beginning on. Weight in early
  what will go to the VM and what can still efficiently be handled in the image."
- On the outcome, the same day: "the "third root" and other necessary primitives will anyway
  require a pre-existing part of TESSERA. So the final outcome shall be the merge with main.
  TESSERA shall be maintained there afterwards" (T5); on the encoding: "I prefer introducting a
  float data type than encoding it as integer. We may want to introduce even more data types as
  necessary" (T6).
- On the third root, after the record's first draft: "I understand that RemoteObject can well be
  an IdentityObject. However, we do not yet know what [IdentityObject] still implements that
  RemoteObject should not inherit. The native UID header still has some bits reserved that might
  be used to distinguish remote objects in the VM for some fast dispatching. Think about it." —
  with the correction "Sorry, I meant what IdentityObject still implements" (T10).

**What TESSERA promises.** Persistent objects belong to *homes*, the units of strict atomicity.
For each home there is one legal serial history, real-time ordered, of its mutations, its recorded
rejections, its strict reads and its status lookups (§0.1). A request has one stable key and runs
at most once whatever its transport does (§0.2, §1.4); a caller learns its fate from typed,
ordered responses, or is told honestly that it cannot (`OutcomeUnknown`, `NotAdmitted`). A turn
mutates only its own home; it reads another home's objects only as deeply immutable values its
request declared and staged before admission (§1.1.4, §1.2). Replicas apply the recorded
transition and never run the method again (§1.3, §2.1). TESSERA defines its own instruction set,
`TIS-1`, and canonical encoding, `TCE-1` (edition 16).

**What ManyTalk has that decides the mapping** (each verified on branch `TESSERA` at main
78c41bb6):

- Objects belong to exactly one of two branches; `Object` has two direct subclasses, enforced by
  the Foundation §1, the boot planner, `Behavior primDefine:` and row R-1-01. A class's branch and
  kind come from its header's `#kind`, not from its ancestry (`mt_syntax::tonel`, `mt_boot`).
- Authority follows the process, never the reference (Foundation §4.1; ADR-002): a send to another process's
  object runs in the sender and fails at the first slot it touches. Routing to a home therefore
  has to happen before the send reaches a slot, at the reference.
- An actor has one turn at a time, a bounded mailbox and a region of its own (Foundation §13 to §15;
  ADR-017); a turn that waits keeps the actor's exclusion.
- `Transaction atomic:` covers actor-owned storage for rollback (Foundation §3.4.1; ADR-019 C.2), refuses
  every effect before effect — clocks, entropy, files, sockets, sleeps, spawns, actor sends
  (Foundation §16.6) — and hands an exception that crosses its boundary to the outside as a typed
  reconstruction of the fields its escape schema declares (Foundation §18.2, §19.11; ADR-016).
- Values cross every boundary; a value whose fields are immediates or reference-free values is
  admitted without a walk (ADR-016). A value class may define `doesNotUnderstand:`.
- Shared state crosses as a `SharedReference`, each side building its own facade over it
  (`SharedQueue on:`, `SharedDictionary on:`; Kernel-Shared).
- Networking is listen-only on the loopback address; files are read and replaced whole under a
  grant; there is no image save at run time, no timed wait, no cryptography beyond one SHA-1, no
  object serializer (ADR-008, `corpus/Web-Server/PRIMITIVES.md`).

## Decision

### A. What maps onto what

| TESSERA | ManyTalk |
|---|---|
| A home | An actor per replica of the home: its turn exclusion is the slot of serialized admission (§1.2), its region holds the home's objects |
| A strict turn | One turn of that actor, evaluating the request inside `Transaction atomic:` (C) |
| The recorded transition; replicas apply it | The change the evaluation encodes and hands out of the transaction it abandons; every replica, the leader too, applies it (C) |
| The attempt queue, coalescing by key, staging places | A second actor per home in front of the first, which hands it one ready attempt at a time (C.4) |
| A persistent object | An instance of a subclass of `RemoteObject` resident in its home (B) |
| A reference outside the home; a stored reference | A stand-in: an object of the remote object's own class, marked by header bit H0.6, which the VM dispatches into a small explicit protocol and otherwise forwards (D) |
| The identity authority, the directory, the journal | Actors, in their Phase 0 forms: a single-instance authority, a static directory, a test journal and recipient |
| A Raft group | Replica actors behind a transport seam (in memory first, loopback sockets later) and a storage seam (memory first, files later) |
| The trust suite and its statements | A seam used everywhere from the start, with an open stub suite (H) |
| `TIS-1` | Not adopted: turns run ManyTalk bytecode over the kernel's corpus (T1; G) |
| `TCE-1` and the records | Adopted byte for byte, with data types of the port's own for what edition 16 cannot express (E) |

### B. The object model: `RemoteObject`, a third root

1. **`RemoteObject` is a kernel class, a third direct subclass of `Object`**, abstract, and not a
   subclass of `IdentityObject` (T10). `IdentityObject` implements `objectId` (the image's 64-bit
   ID, Foundation §2.1, which differs on every replica, where a remote object's identity is its OID), `copy`
   (`shallowCopy postCopy`, wrong for the form outside the home, whose copy only its home can
   make) and `isValue`; both compilers classify a receiver below it as owned (the boundary-capture
   warning; `ScopeAnalyser`, `mt_compiler::boundaries`); and kernel code to come will be written
   for identity objects as one region and one image know them. Under `Object` directly,
   `RemoteObject` inherits `Object`'s protocol alone and defines its own `isValue`, `copy` and
   identity (`oid`, `home`); *amended 2026-12-08 (D174 (3)):* and its own `deepCopy`, so that a
   resident is deep-copied inside its home as an identity object is (`deepCopyIn:`,
   `deepCopyInto:` and `deepCopySlotsIn:` repeat `IdentityObject`'s; a stand-in answers itself,
   D.3); *amended again 2026-12-08 (the decisions T53 to T57, slice tessera-hood-copy):* a
   stand-in's copies go to the class side's `remoteCopyOf:mode:in:` (D.11), and a resident's
   `level1Copy` is its `deepCopy` keeping the stand-ins it meets. Its residents are physically identity objects: the class has no
   `#kind`, so its subclasses are of kind identity, and the header's branch bit says identity.
   What the third root changes is what the hierarchy says: a remote object is neither a value nor
   an ordinary identity object. The Foundation's §1 says so since the administrator's revision of
   2026-11-25 (section "Decided"); the hood change is item H1 of F, which also brings the stand-in
   of D.
2. **A remote object is resident in exactly one home**, the home of the turn that published it,
   for ever (TESSERA §1.1.2). In its home it is an ordinary object of the home actor's region:
   its methods run on its fields, which may hold any object of the corpus — numbers, strings,
   collections, other residents —, so a `RemoteObject` contains ordinary objects as the
   administrator asked.
3. **Only remote objects leave their home, and only as stand-ins.** An ordinary identity object
   inside a home is home-private: the home's reply path converts each resident to its stand-in and
   answers everything else as it is, so a home-private object is refused at the boundary
   (`BoundaryViolation`; spike (b)). Values leave by value.
4. **Identity.** A resident has a 128-bit OID from its home's reservation (§1.1.1): the home's
   key in its first bytes, so that an OID names its home without a lookup. Its identity hash is
   derived from the OID when it is allocated, so that it is the same on every replica and the same
   as its stand-ins'. `==` between two residents is ManyTalk's identity, between two stand-ins the
   equality of their OIDs (D.4); a resident and a stand-in of it do not meet inside one evaluation
   (D.4). A leader allocates OIDs and effect IDs only from allocation blocks it committed in its
   own term (§1.1.1; since TM2's first slice, its notes at the end), and an OID under which nothing
   is published is spent when it lies in a block of an earlier term: a function of the prefix.
   (*As built since 2026-12-28.* Until then a resident had the hash that its allocation drew,
   another in every image and none of them its stand-ins'. The primitive `residentNew`,
   `RemoteObject class >> privateNewWithOid:`, writes the OID's hash into the header before it
   answers the object; the codec passes the OID of the version that it decodes. A turn's new
   object needs its OID at once, so `TesseraObject class >> basicNew` asks the turn
   (`TesseraNewObject`, C.8), the home takes the next one, and the commit publishes the object
   under it. What a turn makes and drops is burned. The serial up to which its code has come
   outlives every rollback, that of a child transaction and that of the end at the work bound
   (`Transaction privateKeep:key:`, ADR-019 B.12), so that none is given out twice. Every end of
   an evaluation asks for that serial before it tells the counters, a refusal's too, and so does the
   end at the bound on a turn's memory. A turn for which the heap itself has no room tells nothing: the kernel ends its process (D199), and no code of the
   home's runs in it any more. The home notes before each request's evaluation that one runs;
   where the note still stands at the next request, it burns what is left of the leader's blocks
   and commits a further one. At most 10,000 a turn, Appendix A's private allocation. A home's
   collections, which never leave it, keep a drawn hash, and so does an object that is made
   outside a turn or in a query. The primitive is private to a home: `privateNewWithOid:` gives a
   hash and no identity. The table alone says which object an OID names, one for each. The object
   that a turn makes is discarded with the turn, and the one that the applied entry makes takes
   its place under the same OID; a staged copy of another home's object has that object's hash
   and lives in one evaluation.)
5. **Publication and immutability** (§1.1.1, §1.1.3). An object becomes persistent when the turn
   that made it commits with it reachable from a published object; `publishDeeplyImmutable`,
   `deeplyImmutableCopy` and `isDeeplyImmutable` are methods of the extension; a deeply immutable
   object is materialized read-only. (As built in TM1, C.9: the kernel cannot make an object
   read-only in place, so the flag is kept by the home and enforced at the commit.)

### C. A request is one turn

1. **The turn evaluates inside `Transaction atomic:`**, on the home's objects as they stand.
   Inside the transaction no effect can happen: no clock, no entropy, no I/O, no actor send, no
   spawn, each refused before effect (spike (a)). At its end, still inside the transaction, the
   evaluation encodes its change — the new versions of the objects it wrote and of the objects it
   published (§2.1) — and its result, and **leaves the transaction by an exception** whose escape
   schema declares both as `#immutableBytes`. The attempt is rolled back; the reconstruction
   outside carries the bytes (spike (a): a change of 1 MiB crossed).
2. **The turn then proposes the change to the home's log and waits for it**, keeping the actor's
   exclusion, so that the home has at most one unresolved state-dependent entry (§1.2). Once the
   entry is committed, **every replica applies the change, the leader too**, inside a transaction
   of its own, so that an application that fails leaves nothing half installed (§2.2). The answer
   is built from the recorded result.
3. **Why abandon and apply, rather than commit the evaluation.** There is one way state changes,
   the application of a committed entry, the same at the leader and at every follower, so a
   leader's state is always its applied prefix (§2.2's prefix invariant), a deposed leader has
   nothing to undo, and the history a checker replays is the history that ran. An evaluation that
   ends in a recorded rejection, a refusal or a bound exceeded has changed nothing to begin with.
4. **The attempt queue is a second actor per home.** It holds the positions, coalesces deliveries
   by key (§6.2), keeps the staging places (§1.2 rule 8) and hands the state actor one ready
   attempt at a time. Since an actor's reply comes from the turn that ran the request, a caller's
   answer travels on a queue the caller provides (a `SharedQueue`'s reference crosses, each side
   builds its facade; spike (b)). **As built in TM1** (2026-11-26) there is no second actor yet:
   the home's one serial actor holds the slot across its entry's commit, so a delivery queued
   behind an attempt in progress is served after it, a retry from the completion and another
   binding as `RequestIdConflict`, with no entry of its own; each status lookup is its own logged
   observation. §7.2's one-home coalescing cases that this covers are tested (a burst of retries
   while the completion is in flight, another binding beside the attempt, an attempt after a
   lookup, two deliveries side by side). Left for TM2, where a turn stops holding the slot while
   its entry resolves: the waiting groups of §6.2 (members kept by their binding's digest,
   `BindingNotRetained`, the group bound of 64, queue positions), lookups coalesced to one
   observation per commit round, and a retry of a recorded key answered by a logged observation
   of the key's group of lookups rather than from the applied state, as one replica without
   elections can afford.
5. **Queries.** A send from outside any turn is a strict query at the receiver's home (§1.1.4):
   the same turn, whose evaluation must have written no published object (checked from the
   attempt's write set, H2), logged as a `StrictObservation` (§2.3), and answered by value or by
   stand-in. `MutationRequiresRequest` stops one that writes.
6. **Where TESSERA's parallelism comes from in ManyTalk.** Homes are actors, so the homes of one
   image evaluate side by side on the workers; staging forks its fetches in a task scope that its
   deadline cancels (§1.2 rule 6); encoding and checking a change's objects are pure operations
   over values, parallel collections where they pay; verified immutable closures and the routing
   tables are shared without copies.

7. **As built in TM1** (`Tessera-Homes`; decision T17 of the TESSERA session within C,
   2026-11-24). One actor per home, without C.4's queue actor yet: its turn holds the slot across
   the commit, so a retry queued behind its key's first attempt finds the completion. The port's
   entry records, type codes from 64 up, which edition 16 does not use (it leaves an entry's
   framing to the implementation, R5.5, R8): TRN `[64, KEY, BIND, outcome, versions, effects,
   nextSerial, nextEffect, expected]` (`expected` since TM2: `[oid, C(TCE(OBJ))]` of the applied
   version of each changed object published before the turn, §2.1's expected versions, checked by
   every replica before it installs; a TRN of eight elements expects nothing; since slice 5q, of
   each object of the turn's dependency set, TESSERA v1.6 L582 and L923, a rejection's too), GEN
   `[65, homeId, rootOid, versions, nextSerial]` (the root's publication), OBV `[66, OBS]` (a status
   lookup or a strict read), and since TM2 BLK `[68, homeId, term, lowSerial, highSerial, lowEffect,
   highEffect]` (an allocation block, log type `allocationBlock`, the port's 19th) and NOP `[69]` (a
   failed strict query's place, log type `noOp`); every applied entry advances the home revision.
   Since 2026-12-26 `versions` and the OBS of an OBV are canonical bytes (the last notes below).
   The expected versions are not charged: R5.5's charge counts the versions themselves,
   and the dependency charge counted the dependencies the binding declared; since slice 5q it
   counts the dependency set, 32 bytes an object.
   An application failure is REJ reason 1 with the detail `[#doesNotUnderstand, selector]` (R5.3)
   or `[#signal, className, messageText]`; a result that is no value or live reference,
   `[#resultNotAValue, className]`; a field that cannot be persisted, `[#notPersistable, text]`.
   An effect inside the evaluation is `NotAdmitted(LimitExceeded(instructionSet))`, as R5.7 says
   of an instruction outside the set. Changes are found by comparing versions with the ones
   applied, for the objects the evaluation wrote or publishes alone (`TesseraHome >>
   writtenPublished`, 2026-12-01, in place of 2026-11-25's `candidateObjects`, which compared
   every home-private object at each turn): the published objects in `Transaction
   writtenObjects` (H2) — H2 lists a collection's internal storage, which has no OID, not the
   collection, so the home's object table records what holds each kernel collection's elements
   (`TesseraObjectCodec >> storageOf:`, recorded anew after every install, since applying fills a
   collection into an array of its own) and a store into it counts as a store into its
   collection —, and every object published by this evaluation, traced from those, the result,
   the instructions and the frozen temporaries alone: an object outside the table becomes
   reachable from the home's objects only through a store into one of them. A block operation and
   preconditions are D.10's. Not yet: `NotAdmitted(UnstagedDependency)` for a declared object of
   another home (staging, TM5).

8. **Effects as built in TM1** (decision T20 of the TESSERA session within C, 2026-11-25).
   `Tessera outbox enqueue: anInstruction` signals a resumable notification (`TesseraEnqueue`)
   that the turn's evaluation handles around the operation, inside its transaction: a
   notification is dynamically scoped, so the outbox needs no class-side state, and an evaluation
   rolled back takes its instructions with it; outside a turn nobody handles it and `enqueue:`
   refuses; inside a strict query it refuses the query, as a store does (R5.6). An instruction is
   a value of kinds nil to 5 or a live reference (R8), a resident named by its own; at most
   `effectsPerRequest`; each gets an effect ID of the home's reservation (`reserveEffectIdsFor:`,
   the home in the upper 64 bits as for OIDs), counted as `nextEffect` in TRN so that none is
   given out twice. (*Amended 2026-12-28:* the instruction is no signal any more; D.9.) A rejected turn has none. The charge counts them (R5.5's fifth term). On
   application the receipt lists `[ordinal, effectId]` and each effect becomes a self-contained
   outbox item, the canonical bytes of its OBX (R8) with the transition `[group, term, index,
   home, revision]` of its entry, `Pending` (§1.5, §6.4.1); the outbox is in the state digest.
   Not yet: the outbox quota (`OutboxBacklogExceeded`), registration with the journal (JREG),
   dispatch to the recipient and the `OutboxControl` transitions (Phase 0c, TM6).
9. **Deep immutability as built in TM1** (decision T23 of the TESSERA session within B.5 and C,
   2026-11-26). §1.1.3's three primitives are extensions of `Object` (`*Tessera-Requests`) that
   signal a resumable notification (`TesseraImmutability`), answered by the turn as the outbox's
   is; outside a turn the publishing two are `MutationRequiresRequest` and the flag test answers
   whether the receiver is a value, and in a strict query the flag test is answered and the
   other two refuse the query (R5.6). A stand-in forwards them like any message. The flag is
   kept in the home's table (`TesseraHomeTable` 2) and written as R3's `flags` bit 0, so the log
   holds it and a replica or a recovered home sets it again on apply. `publishDeeplyImmutable`
   answers a value or a deeply immutable receiver unchanged, refuses a published mutable one
   (no in-place conversion), and freezes a temporary with the unpublished objects it reaches,
   each of which may hold only values, frozen temporaries and flagged objects of the home;
   `deeplyImmutableCopy` copies a graph into new objects (`TesseraObjectCodec >>
   copyGraphOf:sharing:`), sharing values and deeply immutable parts, and freezes the copies;
   the frozen objects are published with the turn, flagged, whether or not anything else reaches
   them. **No hood item**: the kernel cannot make an existing identity object read-only, so
   freezing is enforced at the commit rather than at the store — a frozen temporary whose
   children are no longer the same objects (`==`), or whose bytes changed, is
   `Rejected(ImmutabilityViolation)` with `null`, and a published deeply immutable object whose
   version changed is rejected naming it; a store of an equal value is not seen, since it changes
   nothing that is published (G item 10). (*Amended 2026-12-28:* what the commit compares is a copy
   of an Array's elements; until then it held the Array itself, so that no store into a frozen Array,
   or into a staged object's Array, was ever found. The three primitives are no signals any more;
   D.9. And a value counts as deeply immutable only if every identity object that it holds, itself or
   in a value it holds, is; until then every value did (`TesseraHeldObjects`; Foundation §1.4).) The turn records its first violation in its
   `TesseraTurn` before it signals `TesseraImmutabilityViolation`, so a handler of the
   application that swallows the signal does not keep the turn from aborting. In TM1 a referent
   or receiver of another home is `Rejected(UndeclaredRead)`, as an undeclared send is; the
   cross-home rules of §1.1.3 (staged facts, `CrossHomeTransaction`) come with staging (TM5;
   from slice 5b4 the flag of a declared referent or receiver is taken from what was staged).

### D. Stand-ins and routing

1. **A stand-in is the form of a remote object outside its home** (T10): an object whose header
   names the remote object's own class (`CLASS_INDEX`) and has bit H0.6, `REMOTE`, set, and whose
   body is its own, the OID (16 bytes) and the timeline, described by its own header's format and
   size (the collector and the image read every object's shape from its header, `live_format`,
   and copy bits 6 and 7 with it). A primitive alone makes one, from a class, an OID and a
   timeline; `basicNew` never does. It is immutable, and the boundary engine admits it by its bit
   wherever it admits an `ActorReference`, so it crosses actors, futures and shared cells. Held in
   a field it is TESSERA's stored reference, a bare OID (§1.1.1). (*Amended 2026-12-28:* that is its
   encoding. The field holds a stand-in once the entry is applied too, of the class `TesseraObject`,
   since the OID names no class; until then it held a `TesseraStoredReference`, a value that was `==`
   to no stand-in of its object, although the turn that stored it had found the two identical.)
   Anyone may make one: an OID is
   not a capability (TESSERA §6.3), and authority is decided at the home.
2. **The send path.** A send reads its receiver's H0 already, for the class (`send_at`,
   `class_of`). When `REMOTE` is set, the selector is looked up not in the class but in the method
   dictionary of one kernel behaviour, the **stand-ins' protocol** (working name `RemoteStandIn`),
   with no walk to any superclass; the method cache keys it by that behaviour's class index as any
   class (the lookup-class argument that super sends use). A hit runs the method with the stand-in
   as its receiver; a miss sends `remoteForward: aSelector arguments: anArray to: aStandIn` to the
   stand-in's own class, an ordinary send of the class object, which `RemoteObject`'s class side
   refuses by default (`RemoteRouteMissing`) and a remote class overrides with its route: no
   `Message` built for `doesNotUnderstand:`, no exception. A receiver without the bit costs one bit
   test on a word already loaded. (Amended 2026-11-24 as built by slice tessera-hood-standin; the
   proposal named a protocol method `forward:arguments:`.) *Amended 2026-12-03 (the merge of main
   a7221c79, WS-J1b's compiled sends):* the check lives in `send_prelude`, the one function the
   interpreter's send and the JIT's send helper both go through (ADR-036's notes of slice WS-J1b),
   which answers the protocol as the class and `remote` beside it, so that a miss forwards on
   either path. A compiled inline cache keys a reference by its header's class index, which a
   stand-in shares with its remote object's residents; so `Header0::SEND_PRELUDE_MASK` is
   `REMOTE` on this branch: every compiled hit tests the receiver's H0 against it and sends a
   stand-in through the helper, and the helper fills no cache for one (`mt-interp`'s
   `a_stand_in_never_takes_a_compiled_inline_cache_hit`).
3. **What a stand-in answers itself** is that protocol's, declared explicitly and kept small:
   `==` and `~~`, `hash` and `identityHash` (from the OID), `class` (the real class, from its
   header, so that `isKindOf: Stock` and `respondsTo: #reserve` answer truthfully), `isNil` and
   its kin, `printOn:`, `printString` and `displayString` (local, so that tools and the transcript
   need no round trip and work while the home cannot be reached), `isValue` and what the
   inspector asks, `oid`, `timeline`, `home`, `isRemote`. **Everything else is forwarded**, whatever
   `Object` or `RemoteObject` define or come to define: a stand-in inherits nothing. Inlined
   control (`ifTrue:` and kin with literal blocks) never sends, so a remote Boolean is resolved
   first. *Amended 2026-12-15 (the merge of main's batch AX, D189's slice WS-K90):* `ifNil:`,
   `ifNotNil:` and their two-argument forms with literal blocks are inlined too, an identity test
   with nil; the protocol's own three answer as that test does, a stand-in never being nil, and
   run only for a block held in a variable or under `perform:`. *Amended 2026-12-08 (the merge of
   main 8fba2299, WS-L1a's `deepCopy`; D174 (3), which
   names `RemoteStandIn` among the protocol objects a deep copy answers as themselves):* the
   protocol also answers `deepCopy` and `deepCopyIn:` with the stand-in itself, so that a deep copy
   shares a stand-in, as the receiver and as a referent, and sends nothing to the home (an unrouted
   one would signal `RemoteRouteMissing`); `copy` stays forwarded, since only the home can copy a
   remote object (B.1). *Amended again 2026-12-08 (the decisions T53 to T57, slice
   tessera-hood-copy):* `deepCopy`, `level1Copy`, `deepCopyIn:` and `deepCopyIfRefused:` are the
   protocol's own and no longer answer the stand-in itself: they go to the class side's
   `remoteCopyOf:mode:in:` (D.11), as a forward goes to `remoteForward:arguments:to:`.
   *Amended 2026-12-15 (the administrator's agreement; the question left for TM8 on 2026-12-09):*
   `Object`'s header queries `basicIsInRegion` and `basicIsShared` (D178, D180) are the
   protocol's own, with `Object`'s primitives `objectIsInRegion` and `objectIsShared`, so that
   they describe the stand-in, as `class` and `identityHash` do, from its own header: false, a
   stand-in being immutable (tag 1), wherever it was made. Forwarded, they had answered for the
   resident at its home, an object of the home's region, at the cost of a round trip, and no
   answer at all while the home could not be reached. No kernel path sends them to a stand-in
   (`IdentityObject`'s `copy` and the deep copy ask their own receiver, and a stand-in copies
   through its class's route); a tool or an application's own copy may. The slot accessors
   `basicAt:`, `basicAt:put:`, `basicSize` and `basicResize:` stay forwarded, as `instVarAt:`
   is: they read and change the remote object's fields, which only its home holds.
   *Amended 2027-01-02:* `acceptsActorMessage:`, which the runtime asks the receiver before each turn of an actor
   (ADR-017), is the protocol's own. A stand-in may be a receiver, being data that all may share (§15.12.3). Forwarded, the question
   was a message of its own to the home, besides the one that the program had written: a second round trip, a strict query and
   an entry in the home's log. The stand-in answers true where the real class has `Object`'s method, and forwards the question
   where the class has its own. That refusal protects nothing: whoever holds the stand-in can send the same message
   directly, and the home, whose behaviour is the home and not the object, performs it without asking. Authority is decided at the
   home (TESSERA §6.3). So where the class in the caller's image lacks the override that the home's has, the refusal is lost, and
   nothing else.
   *Amended 2026-12-15 (the merge of main's batch AY: the administrator's decision D190, slice
   WS-K93; ADR-004's note for TESSERA's merge):* identity is the virtual machine's. The runtime
   answers every send of `==` and `~~` before the prelude and any lookup, for every receiver
   (`Interpreter::identity_send`, ahead of the stand-in branch of `send_at` and the JIT's helper),
   and the policy refuses either selector defined outside `Object`, so the protocol drops its
   `==` and `~~`: a stand-in's identity is D.4's, computed inside `representation_identical`.
   The protocol gains `Object`'s five `perform:` forms instead, `perform:withArguments:` by the
   primitive `performWithArguments` and the other four delegating to it, as `Object`'s do.
   Forwarded, a `perform:` of `#==` had reached the home as `perform:with:` and never the
   runtime's answer (the review's finding 2 of WS-K93); now a `perform:` sends its selector
   again through `send_at`, after the barrier's read of the arguments, so `#==` and `#~~` are
   answered as for every receiver, the protocol answers what it defines and any other selector
   is forwarded as itself. A wrong argument count is refused by the stand-in
   (`InvalidArgument`), not forwarded. No stand-in method is about identity, and no Rust case
   reads an arguments array outside the barrier (`RemoteStandInTest >>
   testPerformSendsTheSelectorAgain`, `mt-interp`'s
   `a_send_to_a_stand_in_hits_the_protocol_or_forwards_in_every_mode`).
   *Amended 2026-12-28 (§1.1):* the selector may be a completed Symbol that the program has built,
   which is `==` to the literal but not the object that the lookup knows. So the runtime asks for the
   interned one before it forwards, and sends that if it is another object. A forward costs one look at
   the symbol table for this; a send that the protocol answers costs nothing more
   (`RemoteStandInTest >> testAPerformedSelectorGoesByItsCharacters`).
   *Amended 2026-12-25 (the merge of main's changes to the Foundation, §1.7.4):* `=` with a value on
   either side is the runtime's: `false`, and `~=` `true`, before any lookup, so nothing goes to the
   home. Between a stand-in and an identity object, another stand-in among them, `=` is forwarded as
   before; `~=` is no message of its own any more, but sends that `=` and negates its answer here.
   `identityHash` is the runtime's for every receiver, from the header, so the protocol no longer
   defines it; its `hash` stays, since a lookup that found none would be forwarded. `RemoteObject`
   defines the defaults of `=` and `hash` for residents, as `IdentityObject` does, since `Object` has
   neither.
   *Amended 2026-12-28 (the administrator's decision; Foundation §1.12):* where `a` or `b` is a stand-in,
   `a = b` is `a == b` and `~=` its negation. The runtime answers both before any lookup, however they are
   sent (`Interpreter::equality_answer`): nothing goes to a home, and no `=` method of a class is
   activated, the other object's neither, so that `=` is symmetric. `hash` was the OID's already, which
   `identityHash` answers. Forwarded, `=` ran the class's method at the home while `hash` did not, so two
   stand-ins of objects that their class makes equal by content were `=` with different hashes, and a
   `Set` held both. Inside a transaction `=` was an undeclared read, inside a turn it had the request
   rejected, and where no home could be reached `s = s` failed too. Now the `=` and `hash` of a class
   decide within the home alone, so two objects can be `=` there while their stand-ins are not. A class
   whose objects are to be compared by content from outside offers a selector of its own. A program
   without stand-ins pays, at each `=` between two identity objects, a test of one bit in each of the two
   headers, which that `=` had read before.
4. **Identity.** Two stand-ins of one OID are `==` (the runtime compares their
   OIDs when both have the bit; equal words stay true on the fast path; since D190 the runtime
   answers every send of `==` and `~~` with that computation, D.3), and their identity hash
   is the OID's, as their resident's is (B.4). A stand-in of the home's own resident that arrives
   in a request's binding is resolved to the resident at admission, one in a tuple too since
   2026-12-28, and so is one that the code of a turn makes itself since then: the maker asks the
   object's class (`RemoteObject class >> objectOfStandIn:`), and TESSERA's asks the turn, which
   answers its home's object (`TesseraNamedObject`); the reply path converts
   residents to stand-ins; so a resident and a stand-in of it never meet inside one evaluation.
   Two stand-ins of equal bodies, OID and timeline, are `==` whatever the class their headers
   name: TESSERA's identity is the pair (timeline, OID), and a remote object's class never changes
   under `P0-default-22`, so a stand-in whose class differs from its object's is malformed — its
   home answers by the OID, and no route trusts a stand-in's class (the TESSERA session's answer
   to question 2 of slice tessera-hood-standin, 2026-11-24).
5. **Where a forwarded message goes.** Outside any turn: to the router, which turns it into a
   strict query of the receiver's home (C.5) and answers what the home answered. Inside a turn of
   another home: to what the request staged — a read of a declared deeply immutable object, or the
   recorded rejection TESSERA names (`UndeclaredRead`, `CrossHomeTransaction`, …; §1.1.4). A turn
   never sends to an actor (C.1), so no request cycle between homes can arise.
6. **The router keeps the homes of the image** in a `SharedDictionary` behind a sealed class-side
   constant, holding its `SharedReference` (ADR-014's pattern; spike (b): it is bound by the
   class-side `initialize` in the project's load step, and an actor spawned there survives the
   build). *Amended 2026-12-28:* a home does not survive one. Two systems started from one image went
   on with the home in it, and gave out the same OIDs (TESSERA §1.1.1, §2.1, §6.4.3; Foundation
   §28.7.4). The home, its log, the identity authority and the simulated world, which owns its
   voters' stores and the journals, each hold a region that an image cannot carry
   (`TesseraImageGuard`; ADR-017 H), so `manytalk build`, which alone saves an image, ends with an
   error that names the actor. A session issued while an image is built names an authority that the
   image does not carry.
7. **Bit H0.7 was left reserved** for a later use on evidence — marking residents, so that the
   boundary engine itself substitutes a resident by its stand-in on the way out of its home — and
   is main's `RESIZED` since the merge of its 0.9.0 (D205): no bit of H0 is left, so such a mark
   would need another place (H1's tag, or the class record the engine reads anyway). A
   hidden twin class per remote class, in place of the bit, was weighed: free per send, but a
   second class for every class, with `class`, reflection and the tools mapping twins to classes.
8. **Until H1 is built** the value reference of spike (b) (`SpikeReference`: OID and timeline,
   forwarding through `doesNotUnderstand:`) stands in for the stand-in; code that sends to remote
   objects does not change when the stand-in replaces it, while `class` and the selectors `Object`
   defines answer truthfully only from then on.

9. **As built in TM1** (`Tessera-Requests`; decision T19 of the TESSERA session within D,
   2026-11-25). `TesseraObject` is a subclass of the kernel's `RemoteObject`; its class side's
   `remoteForward:arguments:to:` (an extension of `Tessera-Requests`) sends a stand-in's
   forwarded messages to `TesseraRouter`. (*Amended 2026-12-28:* the router answers no home's actor
   to anybody; it carries out the operations of the request contract itself, since a home has no
   mailbox that an application can send to, TESSERA §1.1.5.) The router's registry is D.6's, keyed by the route
   timeline × 2^64 + home ID, so that deployments sharing an image keep their routes apart. D.5's
   "inside a turn" is `Transaction isActive`: a turn's evaluation runs inside `Transaction
   atomic:`, and inside any transaction no query can be sent (C.1), so a forward there signals
   `TesseraUndeclaredRead`, which the turn records as REJ reason 9 (a DynamicBinding of the turn
   was weighed: a class defined at run time may hold only shareable data in its class-side
   bindings). From TM5's slice 5b4 the forward signals `TesseraStagedRead`, which the turn
   answers from what was staged for it, its default action that error (TM5's notes). *Amended
   2026-12-28:* the code of a turn signals nothing to reach its turn. `enqueue:`, §1.1.3's three
   primitives and a send to another home's object ask it by messages (`TesseraTurn class >> ask:`),
   through a dynamic binding that holds the home's answer while the application's code runs: a
   declared one, which a class defined at run time may have too since ADR-002's C.8 (a′). As a signal
   the question met the nearest handler first. A handler of `Exception` or of `Notification` in the
   application's code, or a `^` in a cleanup block, took it, and the turn never learned of it: a turn
   committed after an undeclared read, or without its instruction, or with a graph that it had not
   frozen, and a query answered so (TESSERA §1.1.2: "no handler in a turn catches the rejection").
   Now the violation is recorded before its error is signalled, whatever is around it, and a refusal
   of the turn's own is noted in the same way, so that a query that would enqueue or freeze stops
   (§1.1.4).
   The questions reach the turn from inside a `Transaction atomicNested:` too. And a violation or a
   refusal ends the turn where it is found (`TesseraHome >> deciding:in:`): the home makes the record
   of the outcome, has the transaction keep it, and ends the attempt by the path of the step limit
   (`Transaction privateKeep:key:`, `chargeSteps:key:`; ADR-019 B.12), so that no handler and no cleanup
   block of the application runs any more. Recorded in the turn alone, a violation was discarded with
   the changes of a child transaction that an error left, and a handler outside let the turn go on.
   A response names the class of every live reference of its result and an attempt
   that of every stand-in among its arguments (`references`, `{ oid. className }`), since R2's
   live reference carries none; the home trusts a named class only to make a stand-in of another
   home's object, which that home answers by OID. A stand-in held in a field is a stored
   reference `[6, oid]` (D.1). The façade's requests name a selector (edition 16's send form) or,
   since H10, ship a block (D.10).

10. **The block form as built in TM1** (`Tessera-Homes`, `Tessera-Requests`; decision T22 of the
   TESSERA session within D and G, 2026-11-25, after the administrator's T18). `Tessera atomicOn:
   stock requestId: id do: [ … ]` (§1.2) describes a clean block by H10's `cleanParts`: its code
   identity is `H(TCE([67, className, isMeta, selector, disassembly, blockIndex]))`, the port's
   record 67 (`TesseraCode`; the instance side's name of the home method's class, the method's
   side and selector, its `disassembly` text and the block's index from 1, the strings as UTF-8),
   and its inputs are its copied values in manifest order as values of R2, a stand-in `[7, t,
   oid]`; the binding's operation is `[2, [9, identity, inputs]]` (R6). A block that is not clean
   signals `CleanBlockError`, a captured value that is no value `TesseraEncodingError`, before
   anything is sent; a doit's blocks cannot ship. An attempt carries a locator per block, `{
   identity. className. isMeta. selector. blockIndex }`, beside the binding as `references` are
   (D.9); the home finds the method it names, checks that the block is clean and takes as many
   inputs, and runs it only when the identity it computes is the one the binding carries, so a
   locator finds code and names none. A block the home cannot so find makes the request
   malformed: no record, and no retry would help, since the code identity is fixed for a
   manifest (G item 9). At the home the inputs are decoded as arguments are (a reference of the
   home → the resident, another's → a stand-in of the class `references` names) and, inside the
   turn's transaction, the block is rebuilt with `cleanBlockAt:copying:` and valued with the
   arguments. Preconditions (`atomicOn:requestId:provided:do:`, the port's selector; the
   Foundation's façade names none) are clean blocks of no argument, evaluated in order before the
   operation: one that answers anything but `true` ends the turn as REJ reason 2 with its index
   from 0 (R7), one that fails as reason 1; what they write or enqueue is the turn's. A query
   keeps the send form: a send from outside a turn is a query by itself (§1.1.4). The identity
   costs one SHA-384 of the method's disassembly at the caller and one at the home (about 3 KB
   a method, up to 13 KB in the project), about 23 µs for 13 KB since H6: `TesseraSha384
   digestOf:` answers the kernel's `Sha384 digest:` (slice tessera-hood-sha384), and its
   computation in Smalltalk stays as `computedDigestOf:`, the tests' second opinion.
11. **Copies of a remote object** (the decisions T53 to T57 of the TESSERA session, 2026-12-08,
   the administrator's; D174 (3) as amended). A stand-in's copies are its protocol's and go to its
   class side's `remoteCopyOf: aStandIn mode: aSymbol in: copies` (`RemoteObject class`; by
   default `RemoteRouteMissing`), as its forwards go to `remoteForward:arguments:to:`. The kernel's
   part is slice tessera-hood-copy; TESSERA's route is `TesseraObject class >>
   remoteCopyOf:mode:in:`, which hands the copy to `TesseraCopier` (`Tessera-Requests`).
   - **`deepCopy`, mode `#deep`** (T53): a local, mutable copy with nothing remote left in it,
     taken from one snapshot. A strict query of the port's operation `tesseraSnapshot` (R6's send
     form with that selector; `TesseraHome >> portOutcomeOf:arguments:` answers it, so no method
     of the object's class runs) reads the graph from the versions the replica applied, at its
     revision: every object of the home the root reaches through stored references, and the OIDs
     of other homes they refer to, listed and not followed. Its result is the port's record SNAP
     (record 90, edition MT-2: revision, root, each class with its instance-variable names, the
     versions — their canonical bytes since edition MT-4 —, the outside OIDs), logged as any strict read; nothing is published, keyed or
     stored. Each outside OID is then fetched from its home as a closure bundle
     (`TesseraHome >> answerFetch:`, any replica, unlogged): a deeply immutable object's members
     are checked against the bundle's digests and immutable flags, and so are the objects of
     further homes the bundle omits. They never change, so the copy stays the state of one
     revision. A mutable object of another home (the bundle's fact `[2, oid, publishedAt]`) is
     refused, `mutableRemoteOfOtherHome`. A snapshot whose result passes the result bound
     (64 KiB) is the application failure `[#snapshotTooLarge, size]`, refused as `tooLarge`, as
     are fetches past the staged-byte bound (1 MiB a copy); an application that needs more
     publishes a snapshot in a keyed request and copies that. Everything is decoded into new
     objects by `TesseraSnapshotDecoder`, keyed by OID only while it decodes.
   - **`level1Copy`, mode `#level1`** (T54): the same snapshot, with every object outside the home
     kept as a stand-in that names it at its own home; never refused for a reference out of the
     home. A stand-in needs its object's class, which only its home knows: one strict query per
     home of the port's operation `tesseraClassesOf:` (at most 256 OIDs, `classesPerQuery`)
     answers the class names. A resident's `level1Copy` is its `deepCopy` keeping the stand-ins
     it meets.
   - **A local deep copy that meets a stand-in, mode `#inGraph`** (T57). The kernel's one pass
     meets the stand-ins of a local graph one by one, so each would be read at its own revision,
     and the copy could combine states that never held together: TESSERA has no consistent read
     across homes (§1.1.2 item 3, "Nothing joins the steps"). So a stand-in of a deeply immutable
     object is copied in, and a stand-in of a mutable object is refused
     (`mutableRemoteInLocalGraph`), whatever its home: the fetch's answer tells the two apart.
     The route records each copy in `copies`, and one `TesseraCopier` serves the whole deep copy,
     kept in `copies` under `copies` itself, so that two stand-ins reaching one object share its
     copy. Inside a turn — a request's evaluation or a strict query's — a stand-in reaches only
     what was staged (§1.2 rule 7): the turn answers the staged copy of a declared deeply
     immutable object, which is deep-copied as a local object, and any other is the turn's
     rejection, `UndeclaredRead` or `CrossHomeTransaction`, as a send to it is. The copier asks
     by `TesseraCopyRead`, which a turn handles as any staged read; where none does, the
     transaction is an application's around the copy, in which no home can be asked (sends to
     actors are refused before effect), and the copy is refused, `insideTransaction`. A deep copy
     is one walk (D180, main's slice WS-K75): outside any transaction while the graph holds only
     objects no other execution writes, inside one transaction once it reaches an object another
     execution may write. No route may be asked inside that transaction, so the hood's walker
     `RemoteDeepCopies` (Kernel-Objects; the map every deep copy walks with, a `DeepCopies`)
     defers each stand-in the walk meets (`defersCopyOf:`, K75's hook, which asks a referent's
     class `describesRemoteObjects` and a remote object `isRemote`): the stand-in stays as itself
     in a slot or as a dictionary's value, and a `RemoteCopyPlaceholder`, equal to nothing but
     itself, stands for it as a member of a rebuilt `Set`, `IdentitySet`, `WeakIdentitySet` or
     `Bag` and as a dictionary's key, so that the rebuild sends the stand-in neither `hash` nor
     `=`, which it forwarded until 2026-12-28. `afterWalk`, run once the walk is complete — after the walk's
     own transaction has returned, or inside the caller's —, asks each deferred stand-in's route
     once and puts its copy in every place the walk kept the stand-in or its placeholder. A member
     or a key that holds a stand-in, itself or in its parts, may hash by it, so its copy waits for its
     place too, behind a placeholder of its own (amended 2026-12-26): the walk notes which copies are
     `unfinished`. Slots and values are filled first; then the members and keys of a collection are
     placed after those of every collection that they hold (`finish:`). So the
     deep copy of a shared graph resolves and refuses its stand-ins as any local graph does: a
     deeply immutable object copied in outside any transaction, a mutable one refused
     (`mutableRemoteInLocalGraph`), the staged copy inside a turn, `insideTransaction` inside an
     application's transaction. A level1 copy walks with `RemoteLevel1Copies`, which defers
     nothing and keeps each stand-in as itself. The maps are dictionaries in every other respect,
     so the copier's entry under `copies` is kept in them too. The copies, the map and the copier
     are allocated where the caller allocates (D180): while `allocateDuring:` selects a shared
     region, all three are the region's, and an object of a shared region may hold no ordinary
     block (Foundation §4.14.5, `BoundaryViolation`). So the copier holds none: its decoders, one per
     timeline, hold the copier and the timeline and ask it by message for an object of another
     home they do not hold (`outsideObjectOf:timeline:`; amended 2026-12-15, when the decoders'
     block was found to refuse every copy under a shared region's allocation). The walker's cost
     (main's copy-timing hold, 2026-12-15, under the measuring lock: five runs per arm of a
     Dictionary, a Set and a tree graph under the reference executor and the JIT off and on, on
     the branch's binary): `RemoteDeepCopies` takes 0.7 % to 4.7 % more per copied object than
     `DeepCopies`, most under the JIT and on the Dictionary graph. One build was timed, so a code
     layout's swing is not ruled out for the smallest differences.
   - **Classes** are matched strictly when a snapshot is decoded (T55): by name, with the
     instance-variable names in order; a class missing or of another shape refuses the copy. A
     fetched closure carries no names: its classes are found by class OID (T14) and checked by
     their field count, as staging decodes. The manifest, computed from the code, is to be
     compared later instead.
   - **Refusals** (T56): `DeepCopyRefused` (Kernel-Exceptions, a typed escape schema) carries its
     `reason`, its `subject` (a value: a qualified reference, a class name, a size) and
     `isTransient` (a retry may succeed: the home unreachable, the attempt not admitted).
     `deepCopyIfRefused: [:refusal | …]`, `Object`'s and repeated in the stand-ins' protocol,
     answers the block's value instead of the copy. There is no `isDeepCopyable`: its answer could
     change before the copy is made.
   - **What an application does instead** (T57; the administrator: applications "can still
     implement a specific deepCopy on their own"). Several mutable objects of one home that must
     agree: deep-copy one remote object of that home that holds them, one snapshot at one
     revision. Across homes: keep a version counter of the application's own in the objects,
     increased by every turn that changes what is copied; deep-copy each, read the counters again,
     and retry when one moved. The copies then held together at the moment of the last copy,
     since each home's logged reads are ordered with its writes. Possible later, not built:
     several roots at one home in one query (a pre-pass hook in the kernel's `deepCopy`), and the
     port's own check by per-object write revisions the home would keep. Neither the home's
     revision, which every logged read moves, nor an object's version checksum, which repeats
     when the object changes back, can serve as that check.

### E. The encoding

1. **Edition 16's `TCE-1` and records are adopted byte for byte**: the values of R2, the records
   `KEY`, `BIND`, `QUERY`, `SKEY`, `RES`, `REJ`, `RCPT`, `CMP`, `OBS`, `OBX`, `JREG`, the checksum
   `C` and the digest `H` (SHA-384). Spike (c) reproduces TCE-01 to TCE-14, VAL-01 to VAL-08 and
   KEY-01 in ManyTalk and refuses TCE-BAD-01 to TCE-BAD-10, each for its own reason.
2. **ManyTalk's values that edition 16 cannot express get data types of their own** (T6), in an
   edition of the port's reproducibility part with its vectors; nothing edition 16 expresses
   changes a byte. First the float type (T12): CBOR's own binary64 item (major type 7, additional
   information 27, eight bytes) and no other floating-point item — never half or single precision,
   one NaN (`0x7ff8000000000000`), +0.0 and -0.0 kept apart —, a `Float` a value of R2 as an
   Integer is, the decoder strict about every other item of major type 7; H9 reads and builds a
   `Float`'s eight bytes. Then `Fraction`, the declared value classes (by class and fields), and the
   kernel's collections, more as they are needed. The port's edition also carries what edition 16
   cannot say: a status observation's answers 8 and 9, `RetiredRequest` with the disposition
   `WasCommitted` or `WasRejected` (T40, as R8 added answers 6 and 7 for `SessionRetired`'s), with
   the vectors OBS-MT-01 and OBS-MT-02.
3. **Objects are encoded as R3's `OBJ`**: an application class's instances by their fields under
   stable field identifiers that the extension keeps per class version (the image offers names and
   a local count only); the kernel's collections by their contents, not their slots.
4. **Hashes are per image in ManyTalk** (identity hashes drawn, but a remote object's its OID's, B.4;
   value hashes salted), where TESSERA derives them from the OID. So a hashed collection is encoded by its contents and rebuilt on each
   replica, and its iteration order is not part of a home's state: code whose result depends on it
   may answer differently under another leader, while the replicas' states still agree, since they
   apply recorded changes.

5. **As built in TM1** (`Tessera-Objects`; decisions of the TESSERA session within E.3 and B.3,
   2026-11-24). *T14:* a class's identity in an object version (R3's `classOid`) is `C` of the
   canonical encoding of `[4, the class's name in UTF-8]`, the same in every image; `TIS-1`'s class
   records are not reproduced (T1). *T15:* a field's stable identifier is the 1-based index of the
   instance variable, under shape version 1: the profile `P0-default-22` lets no `CodeControl`
   change a shape, so the indices cannot move; a profile that allows shape changes brings
   identifiers kept per version, as E.3 says. *T16:* every persistent object reachable from a
   home's published objects has an OID of the home — the instances of `RemoteObject`'s subclasses
   and the kernel's collections they hold (`OrderedCollection`, `Array`, `Set`, `Dictionary`,
   `ByteBuffer`) —, so that one stored reference `[6, oid]` names each; only the first may leave the
   home (B.3). A `Set` is encoded by its elements and a `Dictionary` by its keys and values, in the
   order of their encodings' bytes (E.4). Versions are installed in two passes, every object made
   or found and then every field filled, so that a change's versions may refer to each other in any
   order. OBJ-01 to OBJ-03 are reproduced with their checksums.

### F. Under the hood

Everything not listed is written in ManyTalk in the extension's packages. Each item is a slice of
its own with its ADR amendment, kept as a separate commit on `TESSERA` until the branch merges
(T4).

| # | Change | First needed | Size |
|---|---|---|---|
| H1 | The third root and the stand-in (B.1, D.1 to D.4; T10). `RemoteObject` under `Object`: the Foundation §1 and the glossary, the boot planner's name test, `isAbstract` and the refusal's text, the receiver kind of both compilers, `PackageManager`'s text, row R-1-01 with its test and documents. The stand-in: H0.6 named `REMOTE` (ADR-001 amended), the test and the protocol's lookup with the forward in `send_at`, a primitive that makes a stand-in, `identityEqual` and `identityHash` by OID (and a resident's identity hash from its OID at allocation), the boundary engine's admission by the bit, runtime layout version 15 (11 and then 13 before the merges of main) | early in TM1, after a spike in a hood worktree | M |
| H2 | `Transaction class >> writtenObjects`: the distinct objects of the current attempt's undo log and redo targets, kept already for rollback (ADR-006) | TM1 | S |
| H3 | A work budget on an attempt that ends it at the boundary with a typed failure: `Transaction class >> stepLimit: aCount during: aBlock` in Kernel-Transactions over the row `transactionStepLimit` (process state, transactional), `aBlock` run with at most `aCount` further interpreter steps of the attempt's process; at the limit the whole attempt ends on ADR-020 F.6's path — its frames dropped without their cleanups, rolled back, no retry — and the reserved `TransactionFailure` is delivered at the `atomic:` send with the reason `#stepLimit` (`mt_ledger::Reason::StepLimit`, code 7), the tag `#StepLimitExceeded`; an inner limit only lowers an outer one; a cancellation already unwinding wins; inside the limit `parallelCollect:` and its kin are refused (`TransactionEffectError`), and so is the message outside a transaction and inside a member (ADR-019 B.12 as amended); built by slice tessera-hood-steplimit. Its second part (T47; ADR-019 B.12 as amended again; slice tessera-hood-stepcharge): `stepLimit: aCount key: aKey during: aBlock` opens a limit only the holder of `aKey` can pause, `uncounted: aBlock key: aKey` running `aBlock` without the limits of the key counting its steps (rows `transactionStepPause`, `transactionStepResume`), or charge, `chargeSteps: aCount key: aKey` counting further steps against them (row `transactionStepCharge`), which ends the attempt at the charge when it reaches a limit | TM4 | S–M |
| H4 | `netConnect`, an outgoing connection, loopback only: `NetSocket class >> connectToPort:timeoutMillis:` in Web-Server over the row `netConnect` (external effect, submitted to the blocking pool as `netAccept` is), to `127.0.0.1` at a port of 1 to 65535 and nowhere else (ADR-008 amended), the connection held and served as an accepted one, `nil` when refused or not made in time; built by slice tessera-hood-connect. Since TESSERA's decision T32 only to a granted port — one the process's own open listeners are bound to, or one `manytalk run --connect <port>` names —, every other refused with `NetError` before any attempt; built by slice tessera-hood-grant. Since T70 also to an address beyond loopback that `manytalk run --connect <address>:<port>` names, `connectToAddress:port:timeoutMillis:`, and by `beginConnectToAddress:port:timeoutMillis:` over the row `netConnectBegin`, which answers at once and lets `netReady` say when the connection is made; built by slice tessera-network | TM3 | S |
| H5 | A data directory for a process: `manytalk run --data-dir <dir>` — at most once, made when it is missing, opened at the start and held (slice tessera-hood-nofollow), locked for the process so that one process holds it (T48, slice tessera-hood-datalock) — and under `manytalk test` a scratch directory of each run's own, removed at its end; every other command grants none. `SystemData`'s class side in Web-Server over seven rows, external effects submitted to the blocking pool as `fileRead` is: `append:bytes:sync:` (`dataAppend`, `sync_data` when asked), `read:from:count:` (`dataRead`, at most 16 MiB a call), `sizeOf:`, `list:`, `delete:`, `replace:bytes:` (`dataReplace`: a temporary file beside it, `sync_all`, a rename, the directory synced) and `truncate:to:` (`dataTruncate`, synced; never lengthens). Paths relative, at most four names of `[A-Za-z0-9._-]`, never `.` or `..`, refused with `SystemDataError` before any I/O; no symbolic link followed. Beside main's journal primitives, which it does not touch; built by slice tessera-hood-data | TM3 | M |
| H6 | SHA-384 as a primitive (std only): `Sha384 class >> digest:` and `hexDigest:` in Kernel-Text over the pure kernel row `sha384Digest`, transactional, admitted in Level 0's speculative attempts; built by slice tessera-hood-sha384 | TM2–TM3; built in TM1 at the administrator's go-ahead (2026-11-26), since the block form hashes code twice a request | S |
| H7 | Waiting on many long-lived links without one pool thread each: `NetSocket class >> readyAmong:timeoutMillis:` in Web-Server over the row `netReady` (external effect, submitted), one pool thread for up to 1,200 connections and listeners, over `mt_platform::SocketSet` (`poll`, `WSAPoll`; ADR-007 amended). With it the bound on connections that have not opened (§6.5.4, L1982 to L1987): `NetListener >> pendingPlaces:deadlineMillis:` over `netPending`, a place from the acceptance until `NetSocket >> opened` (`netOpened`) or a close, none accepted while none is free, closed by the pool at the deadline (ADR-008 amended); built by slice tessera-carrier | TM7 (slice 7c) | M |
| H8 | The trust suite `TS-1`, TLS 1.3 and addresses beyond loopback: crates under ADR-007, ADR-008 and SECURITY.md. Built by slice tessera-hood-trust (T67 to T69): the crate `mt-trust` with every algorithm, the key directories and the carrier without its socket; `manytalk run --keys-dir <dir>` and `--secrets-dir <dir>`, scratch ones under `manytalk test`; `SystemTrust`'s class side in Web-Server over ten rows, nine external effects on keys and secrets by name, on the blocking pool, and the pure `trustVerify`. Slice tessera-carrier put the carrier on a connection: `NetSocket >> secureAs:`, `isSecured`, `exporterFor:` and `rekey` over the rows `netSecure`, `netCarrier`, `netExporter` and `netRekey`, `mt-net` moving the bytes through a trait of its own that `mt-trust` implements. Slice tessera-network built the addresses beyond loopback (T70): `manytalk run --listen <address>:<port>` and `--connect <address>:<port>`, and `mt-net`'s rule that no plain byte passes on a connection that leaves loopback | TM7 | L |
| H9 | A `Float` read as, and built from, its eight IEEE 754 bytes, for the float type (E.2) | TM1 | S |
| H10 | A clean block described as its home method, its index and its captured values, and a closure rebuilt from them, for the block form of a request (TESSERA §1.2; edition 16 R2's block value, R6); TESSERA's decision T18 | TM1 | S–M |
| H11 | Bulk byte copies as kernel primitives, so that the encoding (E) copies a byte string in one primitive instead of an image loop: `ByteBuffer >> replaceFrom:to:with:startingAt:` over the row `byteBufferReplaceFrom`, a managed write through the access mode whose range an attempt undo-logs once per 64-bit unit, the inherited loop's result for every input, overlapping ranges of one buffer included; `ByteArray >> copyFrom:to:` over the pure row `byteArrayCopyFrom`; both transactional and in Level 0's third column; built by slice tessera-hood-bytes | TM1, at the administrator's go-ahead (2026-11-26): a transition at the profile's bound took about 6 s to commit, most of it copying bytes | S |
| H12 | A node process (TESSERA's decision T28): `manytalk run --no-step-limit`, the evaluation without the step budget of 200 million steps of its own, until it answers or the process is stopped by `SIGTERM` or `SIGINT` (their default action), its Transcript not kept in the host's memory; and `run --project … --build-dir <dir>`, the project's image built into `<dir>/<name>.mtimage`, so that the nodes started together on one project each write and load their own and nothing lands in the project's `build/`; built by slice tessera-hood-run | TM3 | S |
| H13 | A clock that keeps counting while the machine sleeps, for a lease holder's timer (TESSERA's Appendix A L3366: "on a timer that keeps counting while its machine is suspended"; §6.4.3; TESSERA's decisions T43 and T46): `SystemClock class >> continuousMicros` in Web-Server over the row `clockContinuousMicros` (an external effect, as `clockMonotonicMillis` is), microseconds since the machine's boot, never decreasing, the same clock for every process of the machine; `mt_platform::continuous_micros` — `clock_gettime` with `CLOCK_MONOTONIC` on macOS and with `CLOCK_BOOTTIME` on 64-bit Linux, `QueryInterruptTime` on Windows (ADR-007 amended) —, `mt-net` depending on `mt-platform` on every platform; where there is none the primitive fails and no lease is granted; built by slice tessera-hood-clock | TM4 (slice 4f: fencing mechanism 3's lease) | S |
| H14 | The read set of an attempt, for a turn's dependency set (TESSERA v1.6 §1.3 L582: "each published object of the turn's own home that it read, tested, or stored into, counted once"; the administrator's decision of 2026-12-05, the v1.6 port impact's item 2: a read set of the own home's objects only): `Transaction class >> recordReads` and `readObjects` in Kernel-Transactions over the rows `transactionRecordReads` and `transactionReadObjects` (process state, transactional). From `recordReads` until the attempt ends the attempt records the distinct objects whose contents its code reads as owned storage — slots, bytes and words, by bytecode and by primitives, told to the mode by the barrier (`AccessMode::read_owned`, empty for `Plain`) —, never its own allocations, completed values and read-only objects (tag 1), runtime-protected objects (tag 0), shared storage or an object's header; `readObjects` answers them once each, in the order of their first read. A retry or an abort drops the record, an `atomicNested:` layer's end keeps its reads; a recording attempt runs interpreted, and `parallelCollect:` and its kin are refused while it records, as is `recordReads` inside a member (ADR-019 B.3 and C.12 as amended); built by slice tessera-hood-readset; the home maps the answer to its published objects as it maps `writtenObjects` (H2) | TM5 (v1.6 L582) | M |
| H15 | A reference that the code of a turn makes to an object of its own home is that object (D.4): `RemoteStandIn class >> for:oid:timeline:` hands the stand-in it has made to `RemoteObject class >> objectOfStandIn:`, which answers it unchanged; TESSERA's override asks the turn. The row `standInNew` serves the private `privateFor:oid:timeline:`. In Smalltalk alone | after the merge (2026-12-28) | S |
| H16 | A value that outlives a transaction's end at a step limit, for the outcome of a turn that its home ends at a rejection (C.8) and for the serial up to which its OIDs have come (B.4): `Transaction class >> privateKeep: aValue key: aKey` and `privateKeptKey: aKey` over the rows `transactionKeep` and `transactionKept` (process state, transactional), a SmallInteger or the bytes of a completed `ByteArray`, at most 2 MiB, copied out of the heap, one an attempt; ADR-019 B.12, "What outlives the limit". Private to a home | after the merge (2026-12-28) | S |
| H17 | A resident with its OID's identity hash from its allocation on (B.4): `RemoteObject class >> privateNewWithOid: aByteArray` over the row `residentNew`, which writes the hash into the header before anybody has the object (ADR-001). Private to a home: it gives a hash and no identity | after the merge (2026-12-28) | S |
| H18 | The process's limit on open descriptors, for how many callers a node takes: `NetSocket class >> descriptorLimit` over the row `netDescriptorLimit`, an Integer or `nil` (`mt_platform::descriptor_limit`), kept once it was read; an external effect, as a clock's reading is. Without it callers took a node's last descriptor, and its process ended when it could not open its own log | 2027-01-02 | S |

Optional, only on evidence: a strict gate refusing diagnostics in a turn's transaction; a mark
on residents, so that the boundary engine substitutes their stand-ins (D.7; H0.7, once meant for
it, is main's `RESIZED`). (The callable
built from compiled code and captured values that this list named first became H10 by the
administrator's decision T18, 2026-11-25: "Hood item now, in TM1".)

### G. The port's execution profile

The port publishes a profile of its own, working name `MT-P0-1` (§1.3): the sizing of
`P0-default-22`, edition 16's encodings and the port's edition, and every difference:

1. Turns run ManyTalk bytecode over the kernel's corpus, handlers allowed; an unhandled exception
   is the application-signalled failure; code identity is `H` of a canonical description of the
   compiled code, the port's record 67 (D.10, T22). The vectors of `TIS-1` (`CODE`, `CLASS`,
   `MAN`, `EXE`) are not reproduced (T1).
2. The data types of E.2.
3. The work bound counts ManyTalk's interpreter steps (H3: `Transaction stepLimit:during:`,
   ADR-019 B.12 as amended), not a number edition 16 names: steps as the scheduler's quantum
   counts them, so a primitive is one step whatever its length (callers bound its input instead)
   and a wait costs none; the members of a transaction-compatible collection run in processes of
   their own and are not counted — such an operation is refused inside the bound, a gap for TM4 —;
   the activation depth stays the global 4,096. The abort comes at the limit under the
   interpreter, which runs every step of a transaction, and would come at the first poll past it
   under compiled code (ADR-036 D.3). The home counts its own work by R5.5's column through the
   pause and the charge (`Transaction uncounted:key:`, `chargeSteps:key:`; T47), the limit opened
   under a key of its own. A recorded gap until the security layer (H): the turn runs in the
   home's process, where reflection on the home's activations and objects (`thisContext`,
   `signalContext`, `instVarAt:`) can find the key and lift the turn's own limit (ADR-019 B.12's
   known limit).
4. An entry records the objects it wrote with their expected versions and what its binding names;
   the runtime keeps no read set for actor-owned storage. Since slice 5q (profile version 3) the
   entry records the dependency set, from the kernel's read set (H14) and write set (H2); an
   object's header and a read-only object of the home are not seen as reads (profile.md,
   difference 4).
5. Determinism is bounded, not enforced: inside the transaction every effect is refused, while
   diagnostics and shared mutable state stay readable.
6. Loopback only until H8: a deployment of three nodes is three processes on one machine.
7. One code base per image: the homes of one image run one manifest.
8. Hashes per image (E.4).
9. A request whose block names code that the home does not hold is malformed (D.10); edition 16
   names no answer for it.
10. A store into a frozen temporary or a published deeply immutable object is found at the commit
   from what the turn publishes, not refused at the store (C.9): a store of an equal value goes
   unseen, and the turn runs on to its end before it is recorded as rejected.
11. Of the private-allocation bound (4 MiB and 10,000 objects per turn) the 10,000 are counted for
   remote objects alone, since 2026-12-28 (item 11 of the profile). The 4 MiB, which R5.5 counts by encoded sizes, are counted for deeply immutable copies alone.
   Since 2027-01-02 a turn may allocate 256 MiB in the heap in their place (the notes on a turn's memory, at the end).
12. "Effects: 64 KiB in total" is read as the sum of a request's encoded instructions (R8), and
   passing it is `NotAdmitted(…, LimitExceeded(effectBytes))`, the port's name, as
   `effectsPerRequest`, `resultBytes` and `entryBytes` are (edition 16 names `transitionBytes`).
13. TM2's group is simulated in one image (`Tessera-Simulation`): three voters, their failure
   domains simulated; Raft's timing values are the port's, in simulated ticks (elections after
   150 to 300, heartbeats every 50, messages taking 1 to 10, 64 entries a message; Appendix A
   gives none, L1118); and a commit is plain Raft's, a current-term entry on a majority, until
   fencing mechanism 3 comes in TM4 (TESSERA's decision T26).
14. Coalescing (§6.2): Appendix A's "at most 64 waiting attempts per key or query key" is read as
   64 members per waiting group (a request key has at most two); a delivery past it is shed with
   `NotAdmitted(…, QueueFull)` as §6.2 sheds it (L1495), although L1095 lets `QueueFull` conform
   only while the queue is full (a finding for the administrator). Both bounds and the queue's
   1,024 positions are the configuration's, so a gate run may scale them and report it.
15. A query key is the digest of the query's canonical form: strict queries carry no caller's
   identity yet, so the queries of all callers of a home share it (Appendix A.1 adds the caller).
16. In the simulated group a leader receives a delivery when the world hands it over, between the
   home's turns: those that arrive while a turn waits for its commit are received together after
   it, which is when §6.2's "received before the entry was evaluated" is decided.
17. One recovery lineage until restoration (TM4): a stale read names lineage 1.

### H. The security layer: late, with its seam from the start

`TrustSuite` (the digest, the checksum, sign, verify, open a channel), `Credential`, `Floor`,
`SignedStatement` and `VerificationRecord` exist from TM1. Every place TESSERA §6.5 touches a flow
calls the seam: the caller's identity on a request, the statement of a session's issuance, a
supplier's statement in staging, a lease, a code publisher's statement, the confinement of
messages by role. The open suite `TS-0` checks structure and identities and signs nothing, and can
be told to refuse a signer, so that every path on which a floor refuses a credential runs long
before real keys exist. TM7 replaces the suite, not its callers.

The work bound's key (G item 3; ADR-019 B.12 as amended again for H3, T47) is the layer's to
close too: a turn runs in its home's process, so reflection — `thisContext` and its senders'
receivers and temporaries, an exception's `signalContext`, `instVarAt:` on an object it reaches —
can find the key of the home's limit and pause or charge it. Closing it needs a rule of reflection
across a limited block (Foundation §28.1), recorded until then.

### I. The order of the work

TM0, this record and its spikes; **TM1, the first outcome: one home in one image** — the object
model and the request contract of TESSERA §1 with the log behind a seam and one replica in memory
(T7); TM2, three replicas in one image, simulated, and TESSERA's decisive test (§8); TM3, three
processes on one machine; TM4 to TM6, Phase 0 in its steps 0a to 0c; TM7, the security layer;
TM8, the merge into `main`. Each milestone ends ready to merge.

## Consequences

- The extension is ManyTalk code over the kernel, with eleven changes under the hood, ten of
  them small, four of them (H1, H2, H9, H10) needed for the first outcome (H10 since T18) and two
  more, H6 and H11, built with it for speed.
- A remote object is used like any object: outside its home its stand-in is of its class and
  answers `class`, `isKindOf:` and `respondsTo:` truthfully, and every message it does not answer
  itself goes to its home; inside its home it is the object. What `Object` gains in later releases
  does not change what a stand-in answers.
- A send to a stand-in is cheaper than a forward through `doesNotUnderstand:`: no `Message`, no
  failed lookup through the class chain, no exception; a send to any other object pays one bit
  test.
- What a send outside a turn costs is a logged strict read, TESSERA's own Phase 0 trade (§7.9):
  correct before fast. Stale reads come with Phase 0a, log-free reads only as a later gated
  feature.
- Byte-level conformance to TESSERA is claimed for the encodings and records, not for the
  instruction set; the profile says so.
- The failure export becomes a data channel. Its limits are known (`crates/mt-facilities/src/
  failure.rs`, `Limits::default`): text is cut at 4,096 bytes and sequences at 1,024 elements, so
  only byte fields carry the change; exhaustion while encoding delivers a `TransactionFailure`
  without payload, which the home answers as an attempt not admitted; the block of `atomic:` may
  run more than once, which an evaluation without effects tolerates.

## Evidence

The spikes of TM0, in `tessera/src/Tessera-Spikes`, written in the running image through the MCP
endpoint, 16 tests, passing in the live image and from the files under the reference executor and
the parallel one (seeds 1 to 20, 15 workers):

- **(a) A turn in an abandoned transaction** (`SpikeHome`, `SpikeLog`, `SpikeTurnLeft`,
  `SpikeTurnTest`): the state is restored after the abort while the change and the result come out
  as bytes, a change of 1,048,580 bytes among them; an actor send inside the turn's transaction is
  refused before effect; three requests in flight at once are served one turn at a time, each
  seeing the change the one before applied. A first reading on the release machine, reference
  executor, one worker: about 0.1 ms for a small request's whole cycle (evaluate, leave, propose,
  wait, apply) and 2.6 ms with a 1 MiB change.
- **(b) A reference that forwards** (`SpikeReference`, `SpikeRouter`, `SpikeRefHome`, `SpikeItem`,
  `SpikeReferenceTest`): references with equal fields are `==`; one crosses a request and a shared
  cell; `class`, `isNil`, `yourself` and `printString` answer locally; a send is forwarded and
  answered by the home, a resident in the answer converted to its reference; a home-private object
  is refused with `BoundaryViolation`; an answer travels on the caller's queue; an actor of the
  load step survives the build, and a class defined at run time has its class-side `initialize`
  run.
- **(c) `TCE-1`** (`SpikeTce`, `SpikeTceTest`): edition 16's vectors as stated in E.1.
- **The stand-in's ground in the VM** (read, not yet built; `crates/mt-core/src/header.rs`,
  `crates/mt-heap`, `crates/mt-interp/src/send.rs`): H0 bits 6 and 7 were reserved by ADR-006's
  hook 2 for barrier bits and no code reads or writes them, Level 0 having taken an oop tag for
  its deferred references instead; the collector clears only the mark and forwarded bits of a
  header it copies; every reader of an object's shape takes it from the object's own header; and
  `send_at` reads the receiver's H0 for its class before it probes the method cache, with a
  lookup-class argument already there for super sends. The object ID's reserved bits (48 to 63)
  live in a side table and serve no dispatch. The spike that builds the stand-in opens TM1 (H1).

## Decided

The record's questions, decided by the administrator on 2026-11-24 (the branch's decisions;
D-numbers at the merge):

- **T10, the third root:** `RemoteObject` directly under `Object`, its residents identity objects,
  its form outside the home a stand-in marked by H0.6 (B.1, D; H1). For the Foundation's §1 this
  record proposes, for the administrator's revision: "`Object` is abstract. Its only direct
  subclasses are `ValueObject`, `IdentityObject` and `RemoteObject`. Every application-visible
  object belongs to exactly one of the three. An instance of a subclass of `RemoteObject` has
  identity, as an identity object has (Foundation §1.1, §2), whose object ID is its home's (TESSERA §1.1.1)
  rather than the image's; outside its home it is represented by a stand-in." Foundation §1.1's rules
  unchanged, a remote object counting as an identity object for them. The administrator revised
  the Foundation's §1 so on 2026-11-25, keeping "Ordinary subclass creation and reflective modification must
  preserve this division."; since then code and the Foundation's §1 agree.
  *Amended 2026-12-28* (the administrator): §1 says it with the OID. Once the home has published the object, its
  object ID is its OID, two references to it are `==` exactly when the OIDs are the same, and a stand-in is no
  object of its own. The Foundation cites TESSERA under "Status and purpose". Its §1.12 has the rules of stand-ins,
  as D.3 to D.5 have them, and §28.7.4 what an image holds of one.
  *Decided 2026-12-28* (the administrator), built the same day: a stand-in that a turn stores in a field is `==` to a
  new one for the same object in later turns too, and a turn's reference to its own object is `==` to `self` (§1).
  No application code gets the actor reference of a home (§15.7; D.6). In the turn of a home no handler of the
  turn's own code takes a rejection, an instruction for the outbox or a freezing (§15.13; C.8, C.9, D.9). The hash
  of a remote object is its OID's from the first question on (§2.2; B.4). An `Array` that a turn has frozen and
  changes is found, and so is one in the staged copy of another home's object (§1.13; C.9, D.11). An image does not
  continue a home, nor a caller's session (§28.7.4; D.6).
- **T11, the write set:** `Transaction class >> writtenObjects` in TM1 (H2).
- **T12, the float type:** CBOR's binary64 item (E.2).
- **T18, blocks (2026-11-25):** "Hood item now, in TM1": H10 (F), the block form D.10.

Working names, settled before the merge: `RemoteObject`, the stand-ins' protocol `RemoteStandIn`,
the façade `Tessera` as TESSERA's text writes it (`Tessera atomicOn: stock requestId: orderId do:
[…]`, `Tessera outbox enqueue:`), the packages `Tessera-*`.

## Implementation notes of slice tessera-hood-tx-float (H2 and H9, 2026-11-24)

Begun 2026-11-24 22:45; H2 written 22:59 and H9 23:05, each as its own commit on the slice's
branch (T4).

**H2, `Transaction class >> writtenObjects`** (T11; C.1, C.5). The primitive
`transactionWrittenObjects` (`mt_interp::transactions::prim_transaction_written_objects`,
registered by `mt_tx::PRIMITIVES` after `speculationWindow`) answers a fresh `Array` of the
distinct objects the running attempt has written, read by `mt_process::Attempt::written_objects`
from what the record keeps for its rollback (ADR-006, ADR-019 C.2, D.4): the undo log's targets in
logging order — owned writes, the actor's storage in a turn among them —, then the redo buffer's in
buffering order — shared writes: a region-0 object's slots, a shared region's objects —, each object
once whatever its count of writes, the first entry naming it deciding its place. Left out:

- every runtime-protected object (tag 0): an older frame's `Context`, so that a store into an outer
  temporary is no object write (ADR-019 C.3; Foundation §17.2); a `SharedStorage`'s storage object, which has
  no application-visible backing reference (Foundation §4.14.1) — **a shared cell's write is therefore never
  listed**, buffered (redo) or in place under an exclusive grant (undo) —; a class object whose
  class-side `var` slot was written;
- a `var` binding (`Location::Binding`), a runtime table no primitive answers;
- every object the attempt or one of its open `atomicNested:` layers allocated (`Attempt::owns`),
  which a layer's store into the attempt's own object would otherwise bring in (ADR-020 B.2): the
  caller traces such objects from what it wrote.

The record is read only while `Process.txn` is set and its kind is `AttemptKind::Transaction`;
outside a transaction — and for a process whose `Process.attempt` holds broader Level 0's chain
(`--level0=broad`, `Process.txn` `None`; ADR-028 B.2) — the answer is an empty Array, and inside a
speculative attempt the row is a guard (process state, no third function), so the primitive never
reads a speculative record. A retry drops the record with its logs (ADR-019 B.6), so only the live
attempt's writes are listed. **Inside a closed child:** an `atomicNested:` layer lives in the
attempt's own record (ADR-020 B.2), so the answer there is the whole of what the child sees — the
outer attempt's writes and every open layer's —, a discarded layer's writes gone with its truncated
segment; a member of a transaction-compatible operation is another process whose record holds
**the member's own writes only** — its parent's writes are in the parent's record and its
established predecessors' in the family's delta, neither simply reachable from the member's
process, so they are not listed. The Array is made in the process's home region whatever
allocation domain is selected (`new_runtime_array`), so an `allocateDuring:` shared region never
receives references to owned objects, and tentatively, with the attempt; the objects are rooted in
the interpreter's scratch holder across its allocation. Process state (Foundation §30.1), transactional, a
guard inside a speculative attempt. No barrier, mode or hot path changed; ADR-019 has a note.

Tests: `mt-process`'s `the_written_objects_are_the_logs_targets_each_once_without_runtime_storage`
(the order, the exclusions, a collection between, a layer's store into the attempt's own object);
`mt-interp`'s `written_objects_answers_the_logs_targets_each_once_and_no_runtime_storage` over the
kernel image, with and without collector stress; `Kernel-Tests`' `TransactionWrittenObjectsTest`
with its actor fixture: outside a transaction and in `afterCommit:` blocks (empty), owned objects
once in the order of their first write with a fresh object and an outer temporary absent, a shared
region's object listed and a shared cell not, an actor turn's transaction, `atomicNested:`'s merge
and discard, and a retry forced by a script (only the live attempt's write).

**H9, a `Float`'s eight IEEE 754 bytes** (T12; E.2). Two pure rows of the kernel table,
`floatIeeeBytes` (`Float >> ieeeBytes`) and `floatFromIeeeBytes` (`Float class >> fromIeeeBytes:`),
in `mt_interp::primitives::numbers` over `mt_values::float_ieee_bytes` and
`mt_values::float_from_ieee_bytes`: the binary64 most significant byte first — sign, exponent,
fraction, as CBOR's binary64 item (major type 7, additional information 27) carries it —, a fresh
completed `ByteArray` one way and a completed `Float` the other. The corpus's rule that every NaN is
the one canonical NaN (Float's class comment, Foundation §1.8.4) holds both ways: a Float holds the canonical
NaN, so a NaN's bytes are `7ff8000000000000`, which is T12's NaN, and the bytes of every NaN —
either sign, quiet or signalling, any payload — build it; every other bit pattern builds its own
datum, `-0.0` apart from `0.0`, so `(Float fromIeeeBytes: f ieeeBytes) == f` for every Float `f`.
`fromIeeeBytes:` takes a completed `ByteArray` of exactly eight bytes, read with plain loads as the
immutable storage a value is (ADR-019 C.9), and fails into its method body, which signals
`InvalidArgument`, for anything else. Both rows are admitted in a speculative attempt as they are
(Level 0's *shared* column: storage-free, reading a completed value and a Float's word), so the
kernel table's third column has 72 rows. Tests: `mt-values`' round trips and NaNs over the cases and
20,000 random patterns; `mt-interp`'s `a_floats_ieee_bytes_round_trip_through_the_kernel_image`;
`Kernel-Tests`' `FloatIeeeBytesTest` (0.0, -0.0, 1.5, the largest and the smallest normal, the
smallest subnormal, both infinities, the canonical NaN built from five NaN patterns, the refusals).

## Implementation notes of slice tessera-hood-standin (H1, part A: the mechanism; 2026-11-24 22:50 to 23:31)

Built on the slice's branch from `TESSERA` 664f1543; ADR-001's amendment and ADR-005's notes of
the stand-in's runtime layout version record the header and the layout.

- **The header** (`mt_core::Header0`): bit 6 is `REMOTE`; bit 7, the one reserved bit left
  then, is `RESIZED` since main's 0.9.0 (D205). `mt_core::layout::stand_in` is the body: the
  OID (bytes 0–15), the timeline (16–23, big-endian), `oid_hash` the identity hash (TESSERA
  edition 16 R5.4: the OID's last four bytes, big-endian, modulo 2^30). Runtime layout version 15
  (the branch's own 11 and then 13 until it merged main, whose layouts 11, 12 and 14 are others);
  the well-known classes 80–81 are `RemoteObject` and `RemoteStandIn`.
- **How the VM finds the protocol**: as `MessageNotUnderstood` is, by its position among the
  well-known classes (81), filled by name when the image is built; `RemoteObject` is 80.
- **The maker** `standInNew` (`RemoteStandIn class >> for:oid:timeline:`;
  `mt_interp::primitives::remote`): refuses — into the body, which signals `InvalidArgument` — a
  receiver other than `RemoteStandIn`, a class the table does not record or that is not a strict
  subclass of `RemoteObject` (`RemoteObject` and `RemoteStandIn` themselves refused, and every
  metaclass), an OID that is not a `ByteArray` of 16 bytes, a timeline that is not an Integer
  `0 ≤ t < 2^64`. It allocates an identity byte object of 24 bytes in the home region (ADR-018 C.2)
  and `mt_heap::SharedHeap::seal_stand_in` writes the bit, the hash and tag 1. `standInOid`
  answers a fresh `ByteArray`, `standInTimeline` an Integer (a LargeInteger from 2^62 on). None
  has a speculative column: inside a speculative attempt each is a guard.
- **The send path** (`send_at`): with no lookup class the receiver's H0 is read once
  (`receiver_class`): `REMOTE` set, the lookup class is `RemoteStandIn`, otherwise the class of
  the header's index, as `class_of` read it. A lookup whose cache key is `RemoteStandIn`'s index
  fills from that class's own method dictionary alone (`lookup_for_fill`) — a property of the key,
  not of the path, so that neither a super send to `RemoteStandIn` from a subclass nor anything
  else can cache an inherited method under the protocol's key. A miss on a stand-in calls
  `remote_forward`, modelled on `does_not_understand`: the arguments into a fresh runtime `Array`
  (the home region), the stack's receiver and arguments replaced by the stand-in's class, the
  selector, the Array and the stand-in, and `remoteForward:arguments:to:` sent to the class in the
  send's own mode — ordinary execution, a transaction's attempt, the `Level0` continuation, the
  chain. The selector `remoteForward:arguments:to:` is read after the `Array` is made, which may
  collect and move it (`--gc-frozen-code off`, a re-formed code region, a build's boot phase; *amended
  2026-12-27*). A speculative attempt is dropped at the forward (`DropCause::Guard`), its inline send
  forwarding in the continuation. **A departure from D.2's text**, as the slice's brief settled
  it: the miss goes to the class side's `remoteForward:arguments:to:` with the stand-in, not to a
  protocol method `forward:arguments:`; so the protocol holds only what a stand-in answers itself,
  and the route is the remote class's, which TESSERA's classes and the tests' fixture define.
- **Identity** (`mt_values`): `representation_identical`, behind the runtime's `==`, answers two
  stand-ins identical when their 24-byte bodies are equal and a stand-in identical to nothing else;
  `semantic_equal` answers the same for two identity components of a value's key, so that `==`
  implies `=` for a value holding a stand-in too (`stand_ins_identical`). The `sendSpecial` fast
  path is unchanged: equal words are identical, anything else involving a heap object sends `==`.
  *Since main's 0.9.2* (merged 2026-12-24; ADR-001's amendment of slice WS-EQ) both relations walk
  the parts of two values without recursion to their depth, one look at a pair at a time: the look
  at a pair with an identity object in it answers by the bodies (`stand_ins_look`), in either form
  of the walk. The walk merges parts it finds alike, which asks an equivalence of the look, and the
  equality of two bodies is one.
- **The boundary engine** (`mt_authority::boundary`, `classify`): a stand-in passes and stops the
  walk before the class rules, wherever an `ActorReference` does; a stand-in the aborted attempt
  allocated is refused at the abort boundary as every protocol object is (rule 0), which an
  evaluation that encodes its change as bytes (C.1) never meets.
- **Shapes not from the class** (brief item 7): the collector, the compaction, the image's save and
  load and the frozen region's rule read every object's shape from its own header, so a stand-in
  needed no change there; the loader and the heap verifier now refuse `REMOTE` on any other shape.
  The one reader of an instance's shape from its class on a primitive's path is
  `primitives::objects::instance_size` (the class record's named-slot count, for `instVarAt:`,
  `instVarAt:put:`, `basicAt:`'s indexed size): a stand-in never reaches it by a send — `instVarAt:`
  is forwarded —, and the barrier's `slot_ok` bounds every access by the object's own format and
  length, so a forged path would fail (`NoSuchSlot`), never read bytes as an oop. Left as it is.
- **D141 and the protocol**: `RemoteStandIn`'s methods run on stand-ins, instances of other
  classes, where D141 has every method run on its compiled class's instances. Sound because
  neither `RemoteStandIn` nor `RemoteObject` declares an instance variable, so no protocol method
  has a receiver-variable instruction, and the barrier refuses a byte object's slot whatever
  reads it.
- **The third root as far as part A needs it**: the boot planner admits `RemoteObject` as a direct
  subclass of `Object` (a fourth is refused); `isAbstract` answers true for `RemoteObject` and
  `RemoteStandIn`, and `basicNew` refuses both by their well-known indices (a `RemoteStandIn`
  without the bit would be looked up under the protocol's key; a subclass's `basicNew` makes an
  ordinary resident); `Behavior primDefine:`'s refusal of a class under `Object` names the three
  roots; R-1-01's test asserts them (`testObjectHasExactlyTheThreeRoots`). The texts that now
  differ from the Foundation's §1 as it stands are listed in the slice's hand-back; Foundation §1 is the
  administrator's to revise ("Decided", T10).
- **The corpus**: `RemoteObject` (no `#kind`, `isValue`, `copy`, the class side's
  `remoteForward:arguments:to:` signalling `RemoteRouteMissing`) and `RemoteStandIn` in
  Kernel-Objects, `RemoteRouteMissing` (an `Error` with a typed escape schema: `messageText`,
  `className`, `selector`) in Kernel-Exceptions; `RemoteStandInTest` with the fixtures
  `RemoteStandInFixture` (whose class side keeps a stand-in the boot made, so that the image
  carries one) and `RemoteStandInUnroutedFixture` in Kernel-Tests.
- **Tests**: `mt-core` (the bit, the layout), `mt-heap`'s `stand_in_tests` (a
  stand-in through copies, compactions, the verifier and an image; the loader's and the verifier's
  refusals), `mt-authority` (the admission), `mt-interp`'s `tests/stand_in.rs` over the booted
  kernel image (the header and body, the hits and the forwards in ordinary execution, inside
  `Transaction atomic:` and under both Level 0 forms, whose attempts are accepted and dropped by
  guards with the same answers, the maker's refusals), the corpus's `RemoteStandInTest`.
- **Checks** (targeted, D137; 23:00 to 23:30): the tests of `mt-core`, `mt-values`,
  `mt-authority`, `mt-heap`, `mt-boot`, `mt-interp`, `manytalk`'s `cli` and `fixpoint`; clippy and
  rustdoc with `-D warnings` for those crates; `docs_check`, `corpus_syntax`,
  `conformance_sync --check`, `spec_matrix --check`; Kernel-Tests (1,048 tests, 17 skipped for
  `fault-injection`) and Conformance-Execution (19) under the reference executor, `--parallel`,
  `--level0` and `--level0=broad`, Kernel-Tests under `--gc-frozen-code on`, and
  `RemoteStandInTest` on a `frozen-verify` build under `--gc-frozen-code on` and
  `MANYTALK_GC_STRESS=200` on both executors — all green.
- **Not in part A** (the brief's part B): the receiver kind of both compilers below
  `RemoteObject`, `PackageManager`'s texts, R-1-01's documents beyond the matrix's renamed leg,
  the architecture, glossary and conventions texts on two roots, the CHANGELOG line.

## Implementation notes of slice tessera-hood-standin, part B (the third root's texts; 2026-11-24 23:35 to 23:48)

On `TESSERA` f96167ab (part A and tessera-hood-tx-float merged), after the TESSERA session's
go-ahead and its answers to part A's questions — the first closed by its amendment of D.2's text:

- **Question 2** (two stand-ins of equal bodies naming different classes): they stay `==`; D.4
  now says why — TESSERA's identity is (timeline, OID), a remote object's class never changes
  under `P0-default-22`, and a stand-in whose class differs from its object's is malformed.
- **Question 3**: a stand-in made inside an aborted attempt is refused at the abort boundary as
  every protocol object is, and that is accepted: a turn carries only bytes out of its
  transaction (C.1), so no turn depends on carrying a stand-in out.
- **Question 4**: `RemoteObject >> isRemote` answers false, so that a resident answers false and a
  stand-in true (the protocol's own method, which a stand-in finds first); `Object` gains nothing,
  the small hood's rule.
- **The receiver kind of both compilers** (`mt_compiler::boundaries::ReceiverKind::of_chain`,
  `ScopeAnalyser class >> receiverKindOfChain:`): `#owned` below `RemoteObject` — a resident is an
  identity object of its home's region, so the D27 boundary-capture warning applies to it — and
  `#shareable` below `RemoteStandIn`, whose methods run on stand-ins, which cross every boundary
  (D.1). The first match of the chain decides, so `RemoteStandIn` is shareable although it is
  below `RemoteObject`.
- **The texts on the roots**: `PackageManager`'s refusal of `Object` as a superclass names the
  three roots; R-1-01's seeded text (`tools/spec_matrix.py`), the matrix and its notes,
  `docs/maintain/coverage.md`, `docs/maintain/conformance.md`; `docs/understand/architecture.md`'s header table (H0 bit 6) and a
  paragraph on stand-ins; `docs/use/glossary.md` (RemoteObject, Stand-in); the conventions of
  `CONTRIBUTING.md`, `docs/maintain/development.md` and `corpus/README.md`; `docs/use/web-tools.md`, the
  comments of `Object`, `Behavior`, `Classification`, Conformance-Execution's package,
  `ClassDefinitionTest`, the `classDefine` row of `corpus/PRIMITIVES.md`; the plugin's
  `language` skill, whose run example `Object subclasses` answered the two roots since part A
  (`tools/plugin_check.py`'s examples failed on it) and whose refusal quotes `primDefine:`'s text,
  and `docs/use/claude-code.md`; and a comment of `web/mt-browser.js`, embedded again.
- **Where the code now differs from the Foundation's §1 as it stands** ("Its only direct
  subclasses are `ValueObject` and `IdentityObject`"), §1's wording being the administrator's
  (section "Decided", T10): the boot planner's name test and its Branch messages
  (`mt_boot::plan`); `Behavior primDefine:`'s refusal (`classDefine`, "three direct subclasses");
  `PackageManager`'s refusal; `isAbstract` and `basicNew`, which know `RemoteObject` and
  `RemoteStandIn` (well-known classes 80–81); both compilers' receiver kinds; the class
  `RemoteObject` itself, a third direct subclass of `Object`, with `Object`'s and Kernel-Objects'
  comments; R-1-01's test (`testObjectHasExactlyTheThreeRoots`) and its matrix text.
- **Checks** (23:44 to 23:48): `mt-compiler`'s, `mt-boot`'s and `mt-interp`'s primitive-table
  tests, `manytalk`'s `fixpoint`, `corpus_syntax`; Kernel-Compiler-Tests (169), Kernel-Tests
  (1,058, 17 skipped for `fault-injection`) and Conformance-Execution (19) under the reference
  executor and `--parallel`; clippy and rustdoc with `-D warnings` for `mt-compiler`,
  `mt-interp`, `mt-boot`; rustfmt; `docs_check`, `spec_matrix --check`, `conformance_sync
  --check`, `web/embed.py --check`, `plugin_check` with its examples over the built image, and
  the unit tests of `spec_matrix`, `conformance_sync` and `plugin_check` — all green.

## Implementation notes of slice tessera-hood-blocks (H10, clean blocks; 2026-11-25 00:58 to 01:41)

Built on the slice's branch from `TESSERA` b43101ec after the administrator's decision T18 ("Hood
item now, in TM1"); ADR-005, which owns closures ("Closures copy nothing"), has the amendment.
Three kernel rows in `mt_interp::primitives::clean_blocks`, rows in `corpus/PRIMITIVES.md`:

- **Clean** (`blockCleanRefusal`: `BlockClosure >> cleanRefusal`, `CompiledBlock >>
  cleanRefusal`, `isClean`): over the block and every block nested in it, no `self`, `super` or
  instance variable (`#receiver`, the manifest's `referencesSelf`), no class-side variable
  (`#classVariable`: a global instruction whose literal binding is not the globals table's
  binding of its key — sealed and `var` class variables alike, as the brief lists them), no
  `thisContext` (`#thisContext`), no captured `var` cell of a scope outside the block
  (`#mutableCell`, the manifest's `mutableCells`), no `^` (`#nonLocalReturn`), checked in that
  order. **Recorded where the block's code is described already**: the manifest holds three of
  the five, the code the other two (`pushThisContext`, the global instructions' literals), so
  neither compiler, the manifest's layout nor the fixpoint changes; the rows read them on each
  call, a walk of the block's bytecodes and literal frames.
- **The description** (`blockCleanParts`: `BlockClosure >> cleanParts`): a fresh read-only
  `{ homeMethod. blockIndex. copiedValues }`. The index counts the home method's blocks from 1,
  depth first over the literal frames in literal order, a block before those nested in it — the
  order `disassembly` lists them and `CompiledMethod >> blocks` answers them; an inlined form's
  block is none. The values are the closure's immutable bindings read from its outer context
  chain, in manifest order — ascending scope level, then slot index —, which is the order the
  brief's "the block's temporaries take them" names in ManyTalk, where captured inputs fill the
  defining contexts' slots rather than the block's own temporaries (R6's TIS-1 form);
  `captureManifest immutableBindingNames` names them. Both Arrays are made as `asReadOnlyCopy`
  makes one, so the boundary engine judges every element wherever they cross: integers,
  strings, symbols and stand-ins cross into an actor, an owned object does not.
- **The rebuild** (`methodCleanBlockAtCopying`: `CompiledMethod >> cleanBlockAt:copying:`): a
  `BlockClosure` over one fresh runtime-protected `Context` per scope level the manifest names
  (`HOME` `nil`), the values at their bindings' slots, its receiver `nil`; ADR-005's amendment
  has the shape. The values are read through the barrier with the caller's authority.
- **Enumeration** in ManyTalk over `literals`: `CompiledMethod >> blocks`, `blockCount`,
  `isCleanBlockAt:` (false for an index that names no block, so that it is true exactly when
  `cleanBlockAt:copying:` takes the index). The method is named by what exists: `methodClass`
  (its `isMeta` the side), `selector`.
- **Refusals** fail into the methods' bodies, which signal `CleanBlockError` (Kernel-Exceptions,
  an `Error` with a typed escape schema: `messageText`, `reason`) naming the reason: those of
  `cleanRefusal`, `#notARuntimeBlock`, and for the rebuild `#noSuchBlock`, `#notAnArray`,
  `#valueCount`. A third row, `blockCleanRefusal`, beyond the brief's two, lets the bodies and
  the enumeration name the reason without a second walk in ManyTalk.
- **Classes**: `blockCleanRefusal` and `blockCleanParts` immutable reads (the answer is fresh,
  as `methodLiterals`' is), `methodCleanBlockAtCopying` a managed write; all three
  transactional, so a turn rebuilds and runs a block inside its transaction; no third column, so
  each drops a speculative attempt of Level 0.
- **The code identity** (T1, G.1), from what exists: a caller takes `homeMethod` and
  `blockIndex` from `cleanParts`, names the method by `methodClass` (class name and side) and
  `selector`, and describes its compiled code canonically by `homeMethod disassembly` — the
  Rust disassembler's text of the method and every nested block, read back from the heap:
  headers, temporaries and their kinds, literals by value and bindings by name, instructions,
  manifests; no address, no source span, the same with or without sources and whichever of the
  two compilers compiled it (the fixpoint) —, then takes `H` of edition 16's encoding of
  `[className, isMeta, selector, disassembly, blockIndex]` (the exact record is TESSERA's to
  fix). A home registers every clean block of its classes' methods so (`1 to: m blockCount`,
  `m isCleanBlockAt: i`) and answers a block value `[9, codeIdentity, inputs]` with
  `m cleanBlockAt: i copying: inputs`. `sourceCode` would serve too, but is `nil` under
  `--no-sources` and changes with a comment.
- **Tests**: `mt-interp`'s `tests/clean_blocks.rs` over the booted kernel image (the description
  and the rebuild in ordinary execution, inside `Transaction atomic:` and under both Level 0
  forms, whose attempts drop at the rows' guards with the same answers; the rebuilt environment's
  shape; both rows under collector stress at every allocation); `Kernel-Tests`' `CleanBlockTest`
  with `CleanBlockFixture` (11: the parts, the values' order, round trips to an equal result over
  an Integer, a String, a Symbol and a stand-in — in this process, inside a transaction and in
  another actor that finds the method by its class's name and selector —, nested blocks rebuilt
  at their levels, every refusal of both, the enumeration of a method with thirteen blocks, an
  owned value refused at the actor's boundary).
- **Checks** (targeted, D137; 01:25 to 01:41): `cargo test -p mt-interp` (every test binary),
  `-p mt-tx`, `-p mt-syntax --test corpus_syntax`, `-p manytalk --test cli`, `--test fixpoint`,
  `--test forged_receivers`; `manytalk verify --fixpoint` over Kernel-Closures, Kernel-Exceptions
  and Kernel-Tests (0 differences); clippy (`--all-targets`) and rustdoc with `-D warnings` for
  `mt-interp` and `mt-tx`; rustfmt; `docs_check`, `spec_matrix --check`; Kernel-Tests (1,070, 17
  skipped for `fault-injection`), Conformance-Closures (13) and Conformance-SafeCallables (18)
  under the reference executor, `--parallel`, `--level0`, `--level0=broad` and
  `--gc-frozen-code on`; `CleanBlockTest` on a `frozen-verify` build under `--gc-frozen-code on`
  and `MANYTALK_GC_STRESS=200` on both executors (no store into the region) — all green.

## Implementation notes of slice tessera-hood-sha384 (H6, SHA-384 as a primitive; 2026-11-26 00:12 to 01:20)

Built on the slice's branch from `TESSERA` 18ab0d1c, ahead of the row's TM2–TM3, after the
administrator's go-ahead of 2026-11-26 00:10 ("Yes, please go on"): `H` is SHA-384 (edition 16
R0), `TesseraSha384` hashes about 128 KiB in 1.9 s in ManyTalk, and since the block form (T22,
D.10) every block request hashes a method's disassembly twice (3–13 KB, 45–200 ms each).

- **The function** (`mt_interp::primitives::sha384::sha384`): FIPS 180-4's SHA-384 written in
  the repository, std only (ADR-007; no crate, no `unsafe`, no platform intrinsics): SHA-512's
  hash computation (§6.4.2) from SHA-384's initial hash value (§5.3.4), the message's whole
  128-byte blocks compressed where they lie, the padding (§5.1.2: `0x80`, zeros, the bit length
  as 16 big-endian bytes) built in a buffer of two blocks, the first six words of the result
  answered as 48 bytes, most significant first (§6.5). Total for every length.
- **The row** `sha384Digest` (`Sha384 class >> digest:`), *pure*: a completed `ByteArray` of any
  length, read with plain loads as immutable storage (ADR-019 C.9) as `floatFromIeeeBytes` reads
  its eight bytes, answers a fresh completed `ByteArray` of 48 bytes; anything else — a String, a
  Symbol, a ByteBuffer, an Array, an immediate, a ByteArray still under construction — fails
  into the body, which signals `InvalidArgument`. The receiver is not read. Transactional by its
  category, so a turn hashes inside its transaction; Level 0's third column *shared* (the row's
  own function: storage-free, reading a completed value, its answer allocated into the attempt's
  chunks), so the kernel table's third column has 73 rows and `mt-tx`'s registry 295 entries
  (diagnostic 42, forbidden 87, transactional 166). The row stands in the table and in
  `corpus/PRIMITIVES.md` under "Text, symbols, bytes, characters", beside the byte rows; its code
  is a module of its own, as `clean_blocks` is, since the algorithm is most of it.
- **The class** `Sha384` in Kernel-Text, `ByteArray`'s package: a `ValueObject` of kind
  `#abstract` without instances, whose class side answers `digest:` (the primitive) and
  `hexDigest:` (96 lowercase digits, in ManyTalk over a `StringBuilder`, since Web-Server's `Hex`
  is not the kernel's). Its name cannot clash with the project's `TesseraSha384`; its comment says
  it is a digest and not a general cryptographic facility — no keyed hash, no streaming form, no
  other member of SHA-2. Web-Server's `Sha1` stays as it is.
- **1 MiB in one primitive** (brief item 1). Measured on the release machine, quiet, with the
  release binary over the kernel image: `Sha384 digest:` of a 1 MiB ByteArray 1,000 times in
  1.65 to 1.76 s over six runs against 0.03 to 0.04 s for the same run without the digests, so
  **about 1.7 ms a mebibyte** (some 600 MiB/s), a binding's 8 KiB about 14 µs, a disassembly's
  13 KB about 23 µs —
  `TesseraSha384` takes about 15 s for 1 MiB. The digest runs within the one step of its send,
  unpolled, as a large copy or big-integer arithmetic does (ADR-011's notes of slice 2, "Left for
  M2's exit and after"): its worker meets the quantum's preemption (one quantum is about 24 µs,
  ADR-030A D.5's table) and a collection's handshakes only when it returns (D.3), which delays
  that worker's part alone, never the program or another worker; an entry is at most 1 MiB.
  Nothing else limits it: a step budget (`run --eval`'s 200 million) counts it as the one step
  of its send whatever its length, and the test runner's limit is a test's wall time. So nothing
  is chunked. One note for H3: a work budget that counts steps counts a digest as one; should a
  turn's budget have to bound its time, H3 charges the digest by its length.
- **Tests**: `mt-interp`'s unit tests of the function — FIPS 180-4's four examples (the empty
  message, "abc", the 896-bit message, one million "a"), the padding's boundaries at 111, 112,
  127, 128, 239 and 240 bytes and a mebibyte against Python's `hashlib.sha384`, every prefix of a
  three-block message distinct —; `tests/image.rs`'s
  `sha384_digests_a_byte_array_through_the_kernel_image` over the kernel image (a fresh completed
  ByteArray at every call, the hex form, a mebibyte, a String refused with `InvalidArgument`);
  `Kernel-Tests`' `Sha384Test` (the examples, the boundaries, a mebibyte, the digest's shape and
  hex form, a fresh digest each call, the refusals, inside `Transaction atomic:`).
- **Checks** (targeted, D137; 00:58 to 01:20, the main session's `MEASURING` awaited from 00:22
  to 00:58): `cargo test -p mt-interp` (every test binary, 215 tests), `-p mt-tx` (9),
  `-p mt-syntax --test corpus_syntax`; clippy (`--all-targets`) and rustdoc with `-D warnings` for
  `mt-interp` and `mt-tx`; rustfmt; `docs_check`; Kernel-Tests (1,080, 17 skipped for
  `fault-injection`; `Sha384Test`'s 7 among them) under the reference executor, `--parallel`,
  `--level0` and `--level0=broad` — all green. The image's build: 0 errors, 0 warnings.
- **How the project calls it**: `Sha384 digest: aByteArray` answers what `TesseraSha384 digestOf:
  aByteArray` answers, byte for byte; `TesseraSha384 class >> digestOf:` can answer it at once and
  keep its Smalltalk computation under another selector as the tests' second opinion. Done on
  `TESSERA` after the merge (66a42709): `digestOf:` answers `Sha384 digest:`, `computedDigestOf:`
  the computation, which `TesseraSha384Test` compares with the primitive around every padding
  boundary up to three blocks. A transition charged exactly the transition bound (960 KiB, R5.5)
  commits, and one byte more is not admitted (`TesseraHomeTest >>
  testATransitionAtTheBoundCommits`): its test waited on H11, since the canonical encoding copied
  byte strings through image loops and the reference executor's test runner ended it at its step
  budget; with H11 it takes about 50 ms in the image, against 7.3 s before.

## Implementation notes of slice tessera-hood-bytes (H11, bulk byte copies; 2026-11-26 08:00 to 2026-11-27 16:27)

Built on the slice's branch from `TESSERA` 66a42709, after the administrator's go-ahead of
2026-11-26 07:4x ("Yes, build H11 now"): the kernel copied bytes through image loops, so
TCE-encoding a 983,000-byte string took about 1 s in the project image (release binary, reference
executor), decoding it about 1.9 s, an entry's checksum 0.5 s, and a transition at the profile's
bound (960 KiB) about 6 s to commit. The code was written while the machine was measured, without
a build, and built and checked afterwards.

- **The rows** (`mt_interp::primitives::bytes`, a module of its own as `sha384` is):
  `byteBufferReplaceFrom` behind `ByteBuffer >> replaceFrom:to:with:startingAt:`, a *managed
  write* generic over the access mode (ADR-019 C.5), its `InAttempt` instantiation the attempt's
  function and its `Speculative` one Level 0's third column (*built*: the attempt's own buffers
  alone, through the guarded barrier); `byteArrayCopyFrom` behind `ByteArray >> copyFrom:to:`,
  *pure*, a completed ByteArray read with plain loads (ADR-019 C.9) as `sha384Digest` reads its
  argument, the third column *shared*. Both are transactional by their categories, so the kernel
  table's third column has 75 rows and `mt-tx`'s registry 297 entries (diagnostic 42, forbidden
  87, transactional 168); 300 (forbidden 88, transactional 170) since the merge of main 0.6.0,
  whose WS-K44 and WS-MV6 add three. They stand in the table and in `corpus/PRIMITIVES.md` after
  `sha384Digest`. `ByteBuffer >> copyFrom:to:` needs no method of its own: the inherited one
  makes a buffer of the species and fills it with `replaceFrom:to:with:startingAt:`, and so do
  `,`, `ByteArray >> asByteBuffer` and a `WriteStream`'s growth, which all copy in one primitive
  now.
- **The loop's result for every input** (brief item 1). The replace copies as the inherited loop
  does rather than failing on an overlap: forward, index by index, each read seeing the stores
  before it (`forward_copy_within`) — a source at or after the destination, or a disjoint one,
  moves the old bytes; a source before the destination that overlaps it repeats its first
  `to - from` bytes, which the loop's later reads find it has stored. An empty range
  (`stop < start`, the three arguments SmallIntegers, as the loop computes `repStart - start`
  first) answers the receiver before anything is checked: the loop runs no iteration. Whatever
  the loop would treat otherwise fails into the body, `super`'s loop, before any effect, so that
  its errors and the stores it makes before one stay what they are: an index outside the receiver
  or the source; a source of another kind (an Array, an Interval, a String); a receiver or a
  ByteBuffer source of a subclass, told by the method's `CLASS` slot, so that a redefined
  `at:put:` or `at:` is sent; a read-only receiver; a receiver that is a shared location (region 0
  or a shared region), whose units the loop writes through the mode's shared write; and the
  barrier's refusals the loop signals, `OwnershipError` and `AccessSuspended`, which the loop
  meets at its first access of that object, before any effect, deciding byte by byte where a
  grant covers a range. A refusal that is no error — a wait for another attempt's grant or a
  candidate's turn, an attempt's retry, a speculative attempt's guard, broader Level 0's
  barrier — is the primitive's own (`primitives::fault`), before any store.
- **The range in a transaction** (brief item 1). A managed write is logged by the mode's
  `write_owned` before its store, one undo entry `(object, unit, old)` per 64-bit unit of a byte
  object, behind a 64-entry filter (ADR-019 C.2); the loop's byte stores told the mode once per
  byte. The new barrier accessor `mt_authority::write_owned_bytes_trusted` (beside
  `write_owned_byte_trusted`) tells the mode of every unit the range touches — at most `n / 8 + 2`
  for `n` bytes —, all of them before the first store, then writes each unit by one
  read-modify-write of its word (`Heap::update_unit_seqcst`), an edge unit's other bytes kept. So
  the undo log's record is unchanged, an entry per unit as the loop's stores leave it, an abort
  restores the range, a buffer the attempt allocated takes no entry, and a unit the mode refuses
  (broader Level 0's full logs, a guard) leaves the buffer as it was. No load-bearing record
  changed, so no ADR is amended. One undo record for a whole range would log a 1 MiB replace as
  one entry rather than 131,072, at the price of a new kind of entry (ADR-019 C.2). The timing
  below shows the per-unit records cost about 3.3 ms a mebibyte, and only for a buffer older
  than the attempt — the encoder's is the attempt's own —, so they are kept (the TESSERA
  session's word of 2026-11-26).
- **Authority** as `ByteBuffer >> at:put:` has it: a ByteBuffer source read with Read
  (`read_bytes`, a shared one unit by unit through the mode), as the loop's first `at:` reads it,
  then the receiver authorized whole for Write (`resolve_object`) before the first store; bytes
  store no reference, so a write under a lease validates nothing.
- **Tests**: `mt-interp`'s unit tests of the module (the receiver as its own source against the
  loop for every range and source start of buffers of 0 to 19 bytes, the two directions of an
  overlap, the bounds of a replace and of a copy at SmallIntegers' extremes); `mt-authority`'s
  `a_range_store_tells_the_mode_of_every_unit_before_it_stores` (the units told once, in order,
  before any store; the edges; a refusal before any store; the bounds, another format, a value);
  `tests/image.rs`'s `byte_copies_store_what_the_loop_stores_through_the_kernel_image` (every
  range of a 13-byte buffer from a ByteArray, a ByteBuffer and the receiver against the loop,
  every copy, a range past the end run by the loop); `Kernel-Tests`' `ByteCopyTest` (every range
  and overlap against an explicit `to:do:` loop, empty ranges, the refusals and the loop's stores
  before its error, the inherited copies, a mebibyte each way, inside `Transaction atomic:` a
  replace kept and replaces rolled back by an abort, and a buffer an actor owns refused with
  `OwnershipError` as a write and as a source, with PrimitiveBarrierTest's keeper).
- **The timing** (2026-11-27 16:26, the machine quiet, 3.7 % busy; the release binary over the
  slice's kernel image, `manytalk run --eval`, each run three times, the operands' own run of
  0.04 to 0.05 s taken off): a replace of 1 MiB from a ByteArray takes **about 0.55 ms** (100 in
  0.100 to 0.101 s), against 0.50 s for the loop's `at:put:` of the same bytes (0.53 to 0.55 s a
  run), some 900 times faster; the receiver as its own overlapping source about 1.35 ms (the
  repeated bytes built in a copy first); `copyFrom:to:` of 1 MiB **about 0.85 ms** (the copy, the
  allocation and the completion's hash), against 2.24 s for the inherited method, some 2,600
  times faster. Inside `Transaction atomic:` a replace into a buffer the attempt allocated takes
  about 1.2 ms a mebibyte (the attempt's range test per unit) and one into an older buffer about
  3.9 ms (131,072 undo entries). One call copies the whole range, unpolled, as `sha384Digest`
  hashes a whole message (1.7 ms a mebibyte): an entry is at most 1 MiB, so nothing is chunked.
- **Checks** (targeted, D137; 2026-11-27 14:08 to 14:25 on the merged tree, TESSERA's merge of
  main 0.6.0 under the slice, each run after the lock check): rustfmt; `cargo test -p
  mt-authority` (197), `-p mt-interp` (every test binary, 220), `-p mt-tx` (9),
  `-p mt-syntax --test corpus_syntax`; clippy (`--all-targets`) and rustdoc with `-D warnings`
  for `mt-authority`, `mt-interp` and `mt-tx` — clippy's doc lint found a module doc line that
  began with `>>`, rewrapped —; `docs_check`; the image's build (0 errors, 0 warnings);
  Kernel-Tests (1,092, 17 skipped for `fault-injection`; `ByteCopyTest`'s 9 among them) under the
  reference executor, `--parallel`, `--level0` and `--level0=broad` with the release binary, and
  `ByteCopyTest` with `PrimitiveBarrierTest` under the four with the debug binary, its debug
  assertions on — all green.
- **How the project calls them**: it does already. `TesseraByteWriter >> nextPutAll:` and `grow:`
  send `replaceFrom:to:with:startingAt:` to its ByteBuffer, and the checksums and OIDs take
  `copyFrom: 1 to: 16` of a digest, so encoding a byte string copies it in one primitive; the
  decoder's `readBytes:from:` can take `aStream next: aCount` (`ReadStream >> next:` answers
  `copyFrom:to:` of its ByteArray), refusing an answer shorter than `aCount` as truncated, instead
  of its loop of `next`. `TesseraByteWriter`'s class comment, which says the kernel has no bulk
  copy, is the TESSERA session's to change.

## Notes of milestone TM1 (one home in one image; 2026-11-24 to 2026-11-27)

TM1 is the first outcome (T7): TESSERA's object model and request contract (§1) for one home,
hosted in one ManyTalk image, the log behind its seam with one replica in memory. Its exit
conditions are met: the vectors and §7.2's one-home cases pass in the live image and from the
files under both executors; this record and the project's documents are current; the hood items
it needed are built on `TESSERA`; the administrator walked the example in the browser tools
(2026-11-26 00:46, `TesseraExampleDeployment walk`).

- **Built**, each package with its tests (the project's README lists them): the encoding with the
  port's float type and edition 16's vectors (TCE, VAL, OBJ, KEY, BIND, QRY, SKEY, RES, REJ, RCPT,
  CMP, OBS, OBX, JREG, CHG) byte for byte; the trust seam with its open stub suite; the Phase 0
  authority; a one-replica log; the object codec and a home's table; a home as an actor whose
  keyed requests run once, as turns that evaluate in a transaction they abandon and apply the
  committed transition (C); the caller's side, stand-ins and strict queries (D); the block form
  of a request by code identity (D.10, T22); deep immutability in one home (C.9, T23); §1.2's
  example in its own text.
- **The hood** as TM1 left it (F): H1 (the third root and the stand-in), H2 (the write set), H9
  (a Float's IEEE bytes), H10 (clean blocks), H6 (SHA-384) and H11 (bulk byte copies), each a
  slice merged into `TESSERA` with its notes above. H6 and H11 came early, on the administrator's
  word, when a block request's two digests and the encoding's byte loops made turns slow.
- **§7.2's cases of one home** that run: the base schedule (two buyers race for the last item, a
  concurrent retry of one key, a later strict read, a recorded rejection that survives
  replenishment, a shipment instruction, a history explained by a sequential model); the receipt
  cases (the largest receipt and read, too large a key or binding, a transition larger than an
  entry — the price list refused, published over three turns, rejected after its publication,
  shrunk to exactly the bound —, what the transition charge counts, CHG-01 to CHG-03); the
  coalescing cases C.4 names; the object-model cases of one home (C.9).
- **Left, by name**: what needs more than one replica — elections, lost replies, the decisive test
  (TM2), and with it §6.2's waiting groups (C.4); the reference model written apart, against which
  §7.2 runs the rejected price list with every early stop (TM2); the dependency set at its bound
  and everything staged (TM5); the work bound (H3, TM4).
- **Cost.** With H6 and H11 a commit at the transition bound takes about 50 ms in the image. A
  turn's cost still grows with the home: publishing 2,000 objects takes about 1.7 ms each in the
  reference executor, of which the codec's trace, versions, encoding and checksums are about
  0.4 ms; `TesseraHomeTable >> objectsInOidOrder` sorts every OID by its bytes on each call
  (about 250 ms at 2,000 objects), and `candidateObjects` encodes every kernel collection of the
  home at each turn. A bounded look (D75) stopped there; TM2, whose replicas apply every entry,
  takes it up.
- **Decisions** taken within TM1: the branch's T13 to T24, which get their D numbers with the
  merge, among them T17 (the home's entry records), T21 (when the branch is pushed), T22 (the
  block form), T23 (deep immutability without a hood item), T24 (H11).

## Implementation notes of TM2's first slice (allocation by term; 2026-12-01 00:2x to 00:4x)

TM2's design (the TESSERA session's design note; decisions T25 to T27) puts §1.1.1's allocation by
term first, in one replica, before the replicated log. TM1 allocated from the home's whole
reservation and carried the leader's counters in its entries for every replica to advance to,
and it decided "spent" from the leader's own counter (`TesseraHome >> unpublished:` against
`table nextSerial`): an OID taken and burned in the current term was ObjectGone where §1.1.1 says
NotYetPublished until a later term, and a refused evaluation's transaction rolled its allocation
back, so the next turn took the same OIDs again.

- **Blocks.** A home allocates only from blocks committed in its own term: BLK `[68, homeId, term,
  lowSerial, highSerial, lowEffect, highEffect]`, log type `allocationBlock` (the port's 19th: the
  block has no type among §2.1's), taken from the first serial and effect ID no committed block
  has taken (`nextBlock`); a replica records every block, the leader of its term allocates from
  it (`applyBlock:`), a further block of a term extending the one before it.
- **Readiness** (§2.1). Before any state-dependent admission — `open`, `submit:`, `lookUp:`,
  `query:` — a replica that holds no term begins one (`TesseraLocalLog >> beginTerm`; a Raft
  group answers it by an election) and commits the term's block, its own-term entry
  (`ensureReady`); recovery replays and begins nothing. A reservation that is spent gives an empty
  block, a readiness entry all the same, after which work that allocates is AllocationExhausted
  and all other work goes on (§1.1.1, step 3).
  - *Amended 2026-12-03 (a finding of TESSERA's full check of 8b090c31):* on a replicated group
    `nextBlock` counted only the blocks the replica had applied. A new leader's log may hold a
    block of an earlier term that it does not know to be committed — Raft learns that an earlier
    term's entry committed only through an entry of the leader's own term —, and that block
    commits together with the new leader's own: two blocks of one range. `tessera_nodes.rs`'s
    checker refused such a history after 181 elections under the check's load
    (`a_request_runs_once_across_the_end_of_its_leader`: the blocks of terms 18 and 199, both
    serials 1 to 16384). `ensureReady` now first applies what its voter knows committed, then
    takes its block above every block of the home in the voter's log after that, committed or
    not (`nextBlockAbove:`; `blocksOf:after:`, a question of every log port, answered by the
    voter's `TesseraRaftNode >> blocksOf:after:` and with none by TM1's one-replica log), which
    is §1.1.1's "disjoint from every earlier one by the committed order of the blocks". A voter
    whose log dropped those entries meanwhile (`#compacted`) leaves the replica unready that
    time. `TesseraGroupAllocationTest >> testANewLeadersBlockLiesAboveAnEarlierBlockItHoldsUncommitted`
    forces the order: a new leader crashes between its block's commit and its apply (crash
    point `#beforeApply`) before the third voter learns of the commit, and the third leads. The
    test failed before the change and fails again when the voter's question answers none.
- **Further blocks.** Before a turn, while the blocks held cannot supply the most one turn may take
  and the reservation holds more, a further block (`ensureBlocks`). The sizes and the reserves are
  the configuration's (`TesseraHomeConfiguration`, P0-default-22's 2^14 and 2^8 a block, 10,000
  OIDs and 16 effect IDs a turn, `withBlocksOf:effects:reserving:and:` for a gate run's shrunk
  blocks).
- **Burned stays burned.** A refused evaluation leaves its transaction by `TesseraTurnRefused`,
  whose escape schema carries the reason and the leader's counters out as bytes; the home advances
  its counters to them. They are the leader's alone, so `stateDigest` covers the applied blocks
  instead of the counters, and the entries' counters are recorded and applied but never decide an
  allocation of a later term.
- **Spent** (`isSpent:`): in a block of a term earlier than the term of the entry applied last
  (`appliedTerm`, from the entry's log position). `unpublished:` answers ObjectGone for it and
  NotYetPublished otherwise.
- **Tests** (`TesseraHomeTest`, 'tests - allocation'): a new term commits its block before it
  allocates, and allocates from it alone; an OID burned in its term is NotYetPublished, never
  handed out again, and ObjectGone once a later term begins (§7.2's one-home repeat of "two runs,
  one prefix"); a further block comes before a turn the blocks cannot supply; a spent reservation
  refuses only work that allocates, and a new leader gets ready with an empty block. The open
  test pins the block as the first entry; `TesseraLocalLogTest` pins the terms. The project:
  119 tests, green in the image and from its files under both executors.

## Implementation notes of TM2 (three replicas, simulated; from 2026-12-01)

TM2's design (the TESSERA session's design notes; decisions T25 to T27) builds the group in one
image, deterministic so that a run replays from its script and seed under both executors. After
its first slice (allocation by term, above):

- **The simulation** (`Tessera-Simulation`): `TesseraSeededRandom` (splitmix64: a seed decides
  faults, never the scheduler), `TesseraEventQueue` (by time, then arrival), `TesseraMemoryStore`
  (a node's durable state: entries and the term-and-vote record with checksums verified on read,
  a quota, one writer, corruption hooks; a rebuild empties the log, keeps a verified vote and
  counts an epoch, so that a rebuilt voter never votes twice in a term and is told apart from a
  reverted disk — a finding for the administrator on §2.1 L904–905). A vote that did not verify
  became `#abstain` at its term until slice 5p (2026-12-06): under TESSERA v1.6's L904 a voter
  whose record of its term and vote does not verify votes no more under its membership and
  rejoins only as a new voter, so the rebuild is refused, as the file store's was already
  (`TesseraRaftNodeTest`, L2499's two cases over both stores).
- **Raft** (`TesseraRaftNode`): a plain object the world steps, which appends the actions it
  wants (messages, timers, became leader, stepped down, committed through); one vote a term, the
  log-up-to-date rule, the consistency check and suffix truncation, a leader's commit of the
  highest index of its own term a majority holds (never an earlier term's by counting alone,
  §7.8 L2997), a store that fails its checksum silencing its node.
- **The world** (`TesseraWorld`, one actor): time, the network (seeded delays, cut links,
  partitions), the voters, scripted faults (crash, restart, partition, heal, a dropped reply, an
  armed crash point), the callers' deliveries and replies (its history), and the homes — one
  `TesseraHome` actor per voter, reached through a port. Since ManyTalk's actors answer from the
  turn that ran a request and the parallel executor interleaves freely, the world hands one home
  an event at a time (**the baton**) and takes no further event until that home yields — by
  waiting for its proposal, or at its turn's end — or crashes; a home whose turn waits takes no
  other turn, and its proposal stays waiting until the answer is delivered (two deadlocks the
  first runs found taught both rules).
- **The home's ports** (`TesseraLocalLogPort` over TM1's log, `TesseraWorldLogPort`, found by a
  `TesseraWorldAddress`): `propose:home:payload:whileWaiting:` (`propose:home:payload:` until
  TM5's slice 5e5a, below), `leaderTermFor:`, `leaderHint`, `committedIndex`, `entriesFrom:`,
  `crashPoint:`. The home applies every committed entry in index
  order (`applyThrough:`), so a new leader applies the inherited prefix before its block; a
  follower answers a redirect; a proposal whose voter leaves leadership answers an attempt or a
  status lookup `OutcomeUnknown` (§2.5) and a strict query `Unavailable` — a read that cannot give
  its service, never the failure or the result whose `NoOp` or observation did not commit (§1.4,
  §2.3; §7.2's "failure from a deposed leader", 2026-12-01, where `OutcomeUnknown` had been
  answered to queries too); crash points are armed in the port and checked in the home without a
  send, since an actor's send is refused inside a transaction (`#afterInstall` is §2.2's case: the
  installing transaction aborts, nothing half installed).
- **The decisive test** (`TesseraGroupTest`, §8): reserve the last item, lose the reply, crash
  during application, replace the leader, retry — the recorded outcome, no second reservation,
  one shipment instruction, the next buyer sold out, the crashed replica replayed to the others'
  state digest. Green in the image and from the files under both executors, and under the
  parallel executor over ten scheduling seeds.
- **The history export** (T27): `TesseraHistoryWriter` writes a run in the format of
  `tessera/docs/history-format.md` — the callers' invocations and replies, what was dropped, the
  faults, and the committed entries with their records decoded —, and
  `tessera/tools/export_histories.py` writes each scenario's history for the checker written
  apart (`crates/mt-conformance`, `tessera/docs/checker.md`). Written from the specification and
  the format alone, the checker rejected one of the first three histories: a retry of a recorded
  key had been answered from the completion without a logged observation (§2.3, §6.2), which the
  queue below corrects.
- **Receipts, crashes and corruption on the group** (`TesseraGroupReceiptTest`,
  `TesseraGroupRecoveryTest`): the largest receipt answered byte for byte after the leader's
  replacement, a lookup lost with its leader answered by a new observation, an attempt during an
  election answered honestly (§7.2); a crash at each point of an entry's life leaving all of it or
  none, and a voter whose acknowledged entry fails its checksum stopping until it is rebuilt from
  its peers (§7.3; the world's `#corrupt` and `#rebuild` faults).
- **The attempt queue** (§6.2; `TesseraAttemptQueue`, `TesseraWaitingGroup`): every delivery is
  received into the leader's queue (`TesseraHome >> receive:`): a request key has at most its
  attempt in progress and its group of lookups, a query key one group, each holding one position
  (1,024) and at most 64 members (the configuration's `queuePositions` and `groupBound`, which a
  gate run may scale). A mutating delivery joins its key's attempt in progress, or, where there is
  none and the applied state records the key, the group of lookups; a lookup always the group of
  lookups. Of every member the leader keeps the delivery and the digest of its binding, the full
  request only of the group's head. The first group is served in the slot (`serveNext`) and its one
  entry answers every member by its digest (`completion responseFor:`): a completion, or one
  status observation for a group of lookups — so a retry of a recorded key is answered by a logged
  observation, one for all the deliveries that wait together; an attempt that proposes nothing
  answers the members of its digest as it is answered and the others
  `NotAdmitted(BindingNotRetained)`; a full queue or group sheds with `NotAdmitted(QueueFull)`
  (`Unavailable` for a query). The world makes deliveries that arrive while a home's turn waits
  for its proposal wait in the home's inbox, received together once the turn is over (so
  "received before the entry was evaluated" is "in the queue when the turn began"), and serves
  the home again while groups wait. TM1's direct `submit:` and `lookUp:` are one delivery received
  and served at once, on the same path. In Phase 0a nothing stages, so every group is ready at
  once and no attempt awaits another machine; a full queue refuses the delivery itself.
- **Stale reads** (§2.3, T25; `TesseraHome >> readStale:minimum:`): a strict query's canonical
  form evaluated against one replica's applied state, leader or follower, outside the queue and
  the log, its reply naming the revision, timeline and recovery lineage read (one lineage until
  TM4's restoration); a minimum position not reached, or of another lineage or timeline, is
  `NoCachedValue` at once.
- **A failure is ordered as a result is** (§2.3): a strict query that fails, or stops with
  `MutationRequiresRequest`, commits a `NOP [69]` (log type `noOp`) where its observation would
  stand and is answered only then; an `Unavailable` is no answer and logs nothing; a stale read
  never logs.
- **Expected versions** (§2.1, L923, L925; C.7's TRN amended): a transition records the checksum
  of the applied version of each changed object that was published before it (since slice 5q of
  each object of its dependency set, which a rejection records too); every replica
  checks them inside the transaction that installs the entry, and a mismatch is a consistency
  fault (`TesseraConsistencyFault`), never another result: the entry is not installed and the
  replica quarantines itself — it applies, leads and serves nothing more until it is rebuilt from
  its peers (`TesseraGroupRecoveryTest`, the world's `#diverge` fault). A quarantined leader's own
  entry is answered `OutcomeUnknown`, as a lost leadership's.
- **No turn waits forever.** A reply cell is polled (`SharedQueue >> next`), so a home left
  waiting on an answer that never comes spins: the world answers a gone incarnation's proposal,
  and a proposal waiting when its voter crashes, `#crashed`, which ends the abandoned replica's
  turn (`TesseraCrash`).
- **Allocation across a change of leader** (`TesseraGroupAllocationTest`, §7.2 L2421, L2427): a
  leader cut off while it evaluates a request that publishes is replaced; the next leader commits a
  block of its own above every committed block and publishes from it alone, and the old leader
  commits nothing; after a refused evaluation that burned OIDs and a crash, the next leader's block
  lies above the burned ones.
- **The checker merged** (c1cbd167, `tessera/docs/checker.md`): it accepts the five exported
  histories.
- **Turn cost, the first half** (TM1's notes, Cost): the object table keeps its OIDs in byte
  order as they are registered (`TesseraHomeTable >> insertOrdered:`, appending in the common
  case), so `objectsInOidOrder` no longer sorts at each call: at 2,000 objects about 10 ms a call
  where the sort took about 160 ms (release build, reference executor).
- **Turn cost, the second half** (C.7 as amended): a turn traces and encodes only the published
  objects it wrote and what it publishes, where it traced every object of the home and encoded
  every kernel collection: in a home of about 2,000 published Arrays a small turn (a restock)
  takes about 3.5 ms where it took about 0.5 s (release build, parallel executor; under the
  reference executor the old turns ran out of the test runner's step budget, the new ones take
  about 3.5 ms too; a probe never committed, not a timed hold).
  `testAStoreIntoACollectionsArrayIsAChangeOfTheCollection` pins the stores that write only a
  collection's array.
- **A failure from a deposed leader** (§7.2; `TesseraGroupTest`): a cut-off leader's strict
  queries — one that fails, one that would store, one that reads — are answered `Unavailable` or
  redirected, never with what their uncommitted `NoOp` or observation would have ordered; its
  history is the sixth the checker accepts.

## Notes of milestone TM2 (three replicas, simulated; 2026-12-01)

TM2 is the plan's decisive test: a home on a Raft group of three, simulated in one image so that
a run replays from its script and seed. Its gate is met. §8's decisive test passes, with §7.2's
receipt at the result bound across a change of leader, the election cases (one leader a term, a
stale log that cannot win, an earlier term's entry never committed by counting alone, a
partitioned leader deposed, a restarted voter voting once a term) and §2.2's crash case (a crash
at each point of an entry's life). Beyond the gate: §6.2's attempt queue and §7.2's coalescing
cases, stale reads (T25), the failed query's `NoOp`, expected versions with quarantine, allocation
by term across changes of leader, a deposed leader's queries, §7.3's crash and corruption cases,
and the turn cost's two halves. The project's 158 tests are green from the files under both
executors, and the group's tests under the parallel executor over five seeds. The six exported
histories are accepted by the checker written apart (T27). The milestone closes with one full
`scripts/check.sh` on its close-out tree, which merges main a642ef5f.

- **Moved, by name.** §7.2's allocation cases with the authority away (L2397, L2433–L2437) need
  §6.4.3's leases under mechanism 3 and the authority's further ranges, and go to TM4 with fencing
  (T26). Everything staged (declared reads, `UndeclaredRead` from a deposed leader, a leader
  replaced between staging and evaluation) goes to TM5. Files, sockets and processes go to TM3.
- **Dismissed** (TESSERA's decision T31, the administrator, 2026-12-01). §7.2 L2200 runs the
  price list rejected after its publication "against the implementation and against an
  interpreter written apart from it", with every early stop that §1.3 permits. There is no
  evaluator written apart from ManyTalk's (T1: turns run ManyTalk bytecode), and the checker
  written apart judges histories and evaluates no code. The case is out of the branch's scope,
  and not needed while no other implementation of TESSERA exists.
- **Findings against the text**, collected for the administrator and not acted on: §2.1
  L904–905 (a rebuilt voter's vote, above; answered by v1.6's L904, slice 5p); Appendix A's
  coalescing row bounds waiting attempts
  per key where §6.2 bounds each group (G 14); §6.2 sheds past the group bound with
  `NotAdmitted(QueueFull)` (L1495), which L1095 lets conform only while the queue is full.
- **Decisions** taken within TM2: the branch's T25 (stale reads in TM2), T26 (fencing stays in
  TM4), T27 (the checker written apart, by an agent, from the text and the history format) and
  T31 (L2200's interpreter written apart dismissed).

## Implementation notes of slice tessera-hood-run (T28)

H12 (F), 2026-12-01, begun 12:22; the code and its tests committed 12:34, these notes 12:36. The
administrator's decision T28 (2026-12-01 12:19, "run with two new options approved"): a node of
TM3 is started as `manytalk run --project <dir> --kernel <corpus> --build-dir <node-dir>
--no-step-limit --eval '<serve>'`, and its evaluation serves until the process is stopped. The
change stays on `TESSERA` until the merge (T29).

**What `run` did.** Its evaluation ran under `Session::run_own_bounded`, the budget of
`session::STEP_BUDGET` (200 million steps) counting the evaluating process's own steps
(ADR-028 O.4 item 3); `Executor::run_until_own` already takes the budget as an `Option`.
`run --project` built the image with `project::build_for` into `<dir>/build/<name>.mtimage`,
through `build::write_atomically`: a temporary file `.<name>.mtimage.writing-<pid>-<n>` beside the
image, renamed over it. It takes no lock and opens no journal — `<dir>/build/mcp.lock` and
`<dir>/build/journal/` are `mcp`'s and `serve --project`'s —, so what processes started together
on one project shared was the image itself: each build replaced the others', and each process
loaded whichever was renamed last (the same bytes while the sources stand still). It installs no
signal handler and reads no standard input.

**What was built.**

- `--no-step-limit` (`RunArgs::no_step_limit`): `Session::run_own_unbounded`, `run_until_own`
  with no budget. The evaluation ends when it answers, fails or deadlocks, or when the process is
  stopped. The host's copy of the Transcript (`ReportSink::transcript`), which nothing under `run`
  reads, grew with every line; under the option it is dropped
  (`HostSettings::discard_transcript`, as `serve` and `mcp` set it), the echo on standard output
  unchanged.
- `--build-dir <dir>` (`RunArgs::build_dir`), with `--project` alone:
  `ResolvedProject::image_in` names `<dir>/<name>.mtimage`, and `project::build_for_at` builds
  there, making the directory. Nothing lands in `<dir>/build/`. With `--image`, or without
  `--project`, a usage error; given twice, one too. `test`, `serve` and the others do not take it.
- Stopping: `SIGTERM` or `SIGINT` with its default action, which a shell reports as 143 or 130.
  Nothing is left to clean up: no lock, no token file, the Transcript's lines flushed as they were
  written; the image stays for the next start's build to replace, and a process stopped during
  its build leaves its temporary file, removed by a later build into the same directory once ten
  minutes old. A background job a non-interactive shell starts (`manytalk run … &`) has `SIGINT`
  ignored, as POSIX gives every such job, and `run` keeps the disposition it inherits: a harness
  started from a script stops its nodes with `SIGTERM` (observed: `SIGINT` left such a node
  running, `SIGTERM` stopped it).

**Tests.** `cli::tests::parses_runs_long_running_options` (the options, their pass-through into
`RunArgs`, the usage errors); `tests/run.rs`: `without_the_step_limit_run_answers_as_before`
(an answer with its Transcript first, an unhandled exception and a deadlock, exit 1, under both
executors) and `a_serving_evaluation_runs_until_a_signal_stops_it` (`SIGTERM` under the
reference executor, `SIGINT` under the parallel one, the Transcript on standard output while it
serves); `tests/project.rs`: `processes_with_build_directories_of_their_own_share_a_project`
(two at once, both answer, each directory holding its image alone, the project's `build/` never
made), `nodes_serve_until_a_signal_stops_them` (the node's command line twice at once, one under
`--parallel`) and the usage errors. No test spends the budget: 200 million steps of
`[ true ] whileTrue` take about 79 s in a debug build (one run, not a timed hold), so the lift is
shown by its pass-through and the unchanged answers.

**Observed for TM3.** A node idle in `SystemClock sleepMillis: 20` used about 0.01 s of CPU in
10 s under the reference executor and about 0.74 s under `--parallel` (debug build, one probe
each, not a timed hold): the parallel executor's idle workers cost three nodes on one machine
about a fifth of a core.

## Implementation notes of slice tessera-hood-connect (H4, an outgoing loopback connection; 2026-12-01 12:21 to 13:55)

Built on the slice's branch from `TESSERA` feba0a5e, TM3's first hood item: TM3's replicas run as
three processes on one machine and talk over loopback TCP, so each connects to its peers'
listeners. The change lies in main's areas (mt-net, the CLI's host, Web-Server) and stays on the
branch until the merge (decision T29).

- **The operation** (`mt_net::Operation::Connect { addr, timeout }`, the primitive `netConnect`):
  a connection to a loopback address, entered in the pool's handle table as an accepted connection
  is, so that `netRead`, `netWrite`, `netShutdown`, `netClose`, `netHandOver` and `netClaim` serve
  it unchanged. An address other than loopback is refused before any attempt with
  `RemoteBindingRefused`, as a listen is (ADR-008, amended by this slice), and so is port 0
  (`InvalidArgument`). With a timeout each attempt is a `TcpStream::connect_timeout` of at most
  `WAIT_SLICE` (25 ms), made again while the deadline lasts, so that the pool's stop and the
  deadline are looked at as every other wait looks at them; a timeout of 0 makes one attempt of a
  millisecond. Without one (`nil`, the brief's "OS default") the one attempt is a blocking
  `TcpStream::connect` under the operating system's own limit (on macOS `net.inet.tcp.keepinit`,
  75 s): the one wait of the pool besides Windows' send that no slice bounds, so a shutdown may
  wait that long for it. (Until TM7's slice 7r, whose notes say why: one attempt now, for all of the
  time, on a thread of its own.) On loopback it answers at once — connected or refused — unless the
  attempt goes unanswered. std only (ADR-007), as the supervisor's hop already connects.
- **What answers `nil`**: `Outcome::ConnectRefused` — `ConnectionRefused` (nothing listens), and
  `ConnectionReset`, macOS's answer to some attempts on a listener whose backlog is full (the
  slice's probe: the 134th of 400 attempts on a backlog of 128 was reset at once, and a later
  attempt was taken) — and `Outcome::ConnectTimedOut`. A Raft peer that is down is normal, and its
  caller tries again. Any other failure (no descriptor, no ephemeral port) is the `NetError` of
  the primitive's body.
- **The host** submits `netConnect` (`host_service`, as `netAccept`) and serves it synchronously
  for a process outside the scheduler; it builds `127.0.0.1:port` from a port of 1 to 65535 — the
  only address input, so the image cannot name another host — and refuses anything else, and a
  timeout that is no SmallInteger ≥ 0 or `nil`, before effect. The connecting caller holds the
  connection as an accepting one holds its own (slice WS-MV3b's `NetOwners`).
- **The rows.** `mt_net::PRIMITIVES` and `SUSPENDING` name `netConnect` (external effect, may
  suspend); the interpreter's row is `external`, `host_service`, among the `Web-*` host rows in
  their alphabetical order (an index after it moves; images are build artefacts), forbidden inside
  a transaction and a guard in Level 0's speculative attempts; `mt-tx`'s registry counts 301
  entries (diagnostic 42, forbidden 89, transactional 170).
- **The class side** (`corpus/Web-Server`): `NetSocket class >> connectToPort:timeoutMillis:`
  answers a NetSocket (`onHandle:`) or `nil`, over `primConnect:timeout:`, built as
  `NetListener >> acceptTimeout:` is; the class comment, `PRIMITIVES.md`'s row, conventions and
  callers' table, SECURITY.md and ADR-008's amendment say what changed.
- **Found on the way** (its own commit): macOS refuses a socket's receive timeout (`setsockopt
  SO_RCVTIMEO`, `EINVAL`) once both directions are shut — the peer's end of file arrived and this
  side shut its own sending direction, as a client that sends its request whole and then reads the
  answer does —, so the pool's read failed there with `Invalid argument` and lost the bytes still
  buffered. Such a read never blocks, so on macOS the pool now reads without the timeout; held for
  accepted connections too.
- **Not run on Windows.** The timed attempts are slices there too; whether Windows reports a
  refused loopback attempt within one slice was not measured — if it does not, a refused port
  answers `nil` at the deadline instead of at once.
- **Tests**: `mt-net`'s `sync_net` (a connection to a listener of the pool and to one outside it,
  bytes both ways with each direction shut and read to its end, a closed port `None` with and
  without a limit, port 0 and four other addresses refused, `::1` never by the rule, the limit
  honoured against 127.0.0.2 — loopback to the rule, on macOS configured on no interface, so an
  attempt is never answered —, the read after both directions are shut) and `pool` (a submitted
  connect and its connection's read and close, a refused one, a timed connect ended by the pool's
  stop on macOS); the CLI host's argument test and its waker test, which connects through the
  synchronous path; Web-Server's `NetConnectTest` (a listener on port 0 reached at its `localPort`,
  bytes both ways, a request and its response each ending its direction, the connecting process
  holding the connection against another process's read, a closed port `nil` with and without a
  limit, ports and timeouts out of range).
- **Checks** (targeted, D137; 12:2x to 12:50 and 13:28 to 13:55, around the TESSERA session's
  `MEASURING` hold of 12:50 to 13:27): rustfmt; `cargo test` for `mt-net` (50 tests, five runs of
  its two network suites), `manytalk` (every binary, 369 tests), `mt-interp` (every binary, 236) and
  `mt-tx` (9); `-p mt-syntax --test corpus_syntax`; clippy (`--all-targets`, `-D warnings`) and
  rustdoc (`-D warnings`) for the four crates; the image built (0 errors, 0 warnings) and `manytalk
  lint corpus` at 0; Web-Server's 109 tests with the release binary under the reference executor,
  `--parallel`, `--level0` and `--level0=broad`, `NetConnectTest` over seeds 1..50 under both
  executors — all green; with the debug binary one `--parallel` run met the 10 s limit in
  `WebSocketFrameTest`, which passed under a longer limit and in every release run; `docs_check`,
  `cli_doc_check`, `spec_matrix --check` and `conformance_sync --check`.
- **For the threat model** (SECURITY.md): code running in the image now reaches every service
  that listens on the machine's loopback, as a local process does, and still no other host. The
  primitive needs no grant; whether TM3's nodes should be given one (ports named on the command
  line) before the merge is left open. (Decided by T32 the same day: slice tessera-hood-grant.)
- **How TM3 calls it**: `NetSocket connectToPort: aPeerPort timeoutMillis: 1000` in the
  transport's reconnect loop, `nil` meaning "try again after the backoff"; the socket then reads
  and writes frames as an accepted one does, in short polls until H7.
- **On Windows** (2026-12-01 18:3x, the first run there, on the administrator's machine; slice
  tessera-hood-connect-win): Windows answers a loopback connect to a port nothing listens on only
  after its own retries of the attempt, and each new attempt starts them over. So the attempts of
  a slice (25 ms) never saw the refusal, and every such connect with a time limit ended at its
  deadline as not made in time — three of `mt-net`'s tests failed, and a TM3 node would have
  waited out its whole limit for a peer that is down. On Windows a connect with a time limit is
  now one attempt for the whole time (`connect_attempt`); the pool's `shutdown` may wait for it, as
  for a connect without one. `a_connect_ends_at_its_time_limit` no longer assumes nothing listens
  on port 9 (something does on that machine): it takes a port nothing listens on. The refusal
  test bounds each attempt (4 s) instead of both together. Run there: `mt-net` (every binary),
  `manytalk`'s `run` tests, the scratch directory's test and the binary's, Web-Server's 117 tests
  and the project's 225 under both executors — all green, with H5 (whose directory sync Windows
  skips).

## Implementation notes of TM3 (three processes on one machine; from 2026-12-01)

TM3 runs TM2's group as three `manytalk` processes on one machine, talking over loopback
connections and keeping their logs and checkpoints in files with checksums verified on read
(the plan's milestone TM3). The administrator decided its open questions on 2026-12-01. A node is
started with `run`'s two new options (T28, H12 above). Everything TM3 changes in main's areas
stays on `TESSERA` until the merge (T29). Its harness is a Rust integration test (T30). §7.2
L2200's interpreter written apart is dismissed (T31). `netConnect` needs a grant (T32): a process
may connect to its own listeners and to ports named when it starts, and nothing else. The first
push follows the full check of the first slice (T33, T21's moment).

- **The first slice: two processes exchange a request.**
  - `Tessera-Net` is a project package. `TesseraFrames` frames a payload with its length, four
    bytes most significant first, and its checksum C (the first 16 bytes of H). A damaged,
    truncated or oversized frame is refused on read (§7.3, `TesseraFrameError`); a payload is at
    most 16 MiB, the port's own bound.
  - `TesseraWire` holds the wire forms, TCE-1 arrays of the port's own: a delivery
    `[1, operation, argument]` (submit, lookUp, query, hello, session), and an answer `[2, …]` for
    a home's response, `[3, …]` for the node's facts, `[4, …]` for a session's statement and
    `[5, …]` for a refusal. Names travel as UTF-8 bytes, since TCE-1 has no text. What is decoded
    is read-only at every level, so that it crosses to the home's actor.
  - `TesseraNodeServer` serves a home's actor to callers on loopback connections, one frame in and
    its answer out. `TesseraNodeClient` is their side; its class side builds a send-form request
    from the node's facts `{ timeline. homeId. rootOid }`.
  - `TesseraNodeExample` (Tessera-Examples) is §1.2's example as a node and its caller.
    `crates/manytalk/tests/tessera_nodes.rs` runs the pair as two processes. The server announces
    the port the system chose on standard output, and SIGTERM stops it. The caller's request
    commits once, its retry is answered with the same receipt and a read follows it. The test
    takes about 30 s in a debug build, most of it the two image builds.
- **The second slice, first part: a voter's state in files** (`Tessera-Store`, 2026-12-01
  16:40 to 16:56). `TesseraFileStore` answers `TesseraMemoryStore`'s protocol, so
  `TesseraRaftNode` runs over either, over a *disk*. A disk is the class `SystemData` of H5's
  data directory, or any object with its class-side protocol; the tests use `TesseraMemoryDisk`,
  which keeps synced and unsynced bytes apart and injects faults.
  - **Layout.** Under a prefix (`raft`): the term-and-vote record `{ term. vote. epoch }` in two
    copies, `vote-1` and `vote-2`, each replaced atomically, the first before the second; the log
    as segments `log/<first index in 12 digits>`, a new one begun when the next record would take
    the last past `segmentBytes` (8 MiB). *Amended in TM4's slice 4f2:* the file `eligible`
    holds the voter's record of eligibility `{ logIndex. logTerm. term. vote }`, replaced
    atomically, and each log record's body is the entry's seven fields followed by the term the
    voter accepted it in; a data directory of seven-field records is refused (see 4f2's note).
    *Amended in TM9's slice 9a1:* `eligible` holds the commit position as its fifth field; a file of
    four is read, and names none.
  - **A record** is its body's length in four bytes, the first 8 bytes of their checksum, the
    body — TCE-1 of the entry's fields, its own checksum among them — and the body's C. The
    header's own check keeps a damaged length from being taken for a torn tail. Every append is
    synced before it is acknowledged; an entry that fails its own checksum is refused before
    effect.
  - **Open (§7.3).** Every record is read and verified. A record cut short at the end of the
    last segment — what a process killed in an append leaves, never acknowledged — is cut away.
    Anything else stops the store, **the tail included**: a full-length record that fails its
    checksum may be a torn write or damage to the last acknowledged entry, and only stopping is
    safe (§2.1: never skip, truncate or guess; a stop is a lost domain, rebuilt from peers). So
    do a short record before the end, an entry out of place, a segment that does not continue
    the log, an unknown file, log entries without a term-and-vote record, and a damaged or
    missing first copy of that record. A second copy that is missing or behind the first — a
    crash between the two writes, whose answer was never given — is written again.
  - **Truncation** empties the later segments, then deletes them, the last first, then cuts the
    segment that holds the index; a delete that a power loss undoes leaves an empty segment,
    which open deletes.
  - **rebuild** keeps the term and vote of an intact copy, so that the voter never votes twice
    in a term, counts the epoch, and refuses when neither copy is intact: then the terms it voted
    in are unknown, and the node needs its operator. This is why the record has two copies.
    TESSERA v1.6's L904 says the same: such a voter votes no more under its membership, and
    rejoins only as a new voter, by a change of configuration (slice 5p).
  - **Tests:** `TesseraFileStoreTest` (27), and `TesseraRaftNodeOverFilesTest`, which runs
    `TesseraRaftNodeTest`'s eight cases again over file stores, a restarted voter reopening its
    store from its disk. `TesseraRaftNodeTest` gained three hooks for it (`newStoreFor:`,
    `reopenStoreOf:`, `damageEntry:of:`).
  - **Over real files** (after H5's merge, 2026-12-01 17:1x): `TesseraFileStoreOnFilesTest` runs
    the 27 cases again on `SystemData`, each test in a directory of its own (`TesseraScratchDisk`,
    `store-<n>`) of the scratch directory `manytalk test` grants the run; 26 pass, and the power
    loss, which real files cannot be made to suffer, is skipped. Where no directory is granted
    the cases are skipped.
  - **Open:** two processes on one data directory (§2.1, "two processes act as one voter") are
    kept apart by the deployment for now, one directory per node.
- **The third slice: a node in a process** (`Tessera-Node`, 2026-12-01 21:4x to 22:3x).
  - **One loop per node.** `TesseraNodeLoop` owns everything of a node that blocks: its voter
    over its file store, the listener its peers connect to, its connections to them and its
    deadlines. It runs in the one process that holds them, since a connection is its process's
    (WS-MV3b), and not in an actor, whose waiting turn would block its mailbox. Each pass answers
    the questions on its inbox, takes new connections, reads every whole frame its peers sent and
    steps the voter on each, fires the voter's deadlines, performs what the voter asks, reconnects
    to peers after a backoff (250 ms) and tells the home to apply what committed (§2.2). A message
    to a peer it holds no connection to is lost, as Raft allows. Time is milliseconds since the
    loop started; the timing is 400 to 800 ms for elections, 100 ms heartbeats and at most eight
    entries an append, so that an append at the entry bound fits a frame.
  - **Whole frames only.** `TesseraFrameReader` takes a frame once it has arrived whole, reading
    what has arrived through `NetSocket tesseraPull:` (an extension in the package) and waiting at
    most a millisecond. The read primitive answers a time limit of 0 as passed before it reads,
    and `poll:` reads nothing while bytes are buffered, so neither can complete a frame without
    waiting; a read under a time limit (`next:timeout:`) can stop in the middle of one.
  - **The peer wire.** `TesseraPeerWire` writes a voter's message as TCE-1 with its name as a code
    (1 to 4) and an append's entries as their seven fields. `TesseraLogEntry fields` and
    `fromFields:` are now the one mapping of an entry's fields, which the file store's records
    use too. A payload that is no message of its shape, or an entry that fails its checksum, is
    refused and closes the connection (§7.3). A connection's first frame is a hello naming the
    group and the sender's node id.
  - **The home's port.** The home reaches its loop through `TesseraNodeAddress`, a value holding
    the node id, the loop's inbox (a queue of many producers) and a life cell.
    `TesseraNodeLogPort` puts a question with a reply cell on the inbox and waits, as TM2's
    world port does. The loop sets the life cell to 2 when it stops; from then on the port
    answers itself (`TesseraCrash` for a proposal, the node being down). Without it a home would
    spin forever on a cell nobody answers.
  - **The home opens once.** `TesseraHome openIfLeading` opens the home when its replica leads
    and answers nil otherwise. Every node of a process deployment asks its own replica until it
    holds the root, so the home is opened on whichever node leads. `open` now looks for the root
    again after its readiness: a new leader applies an earlier leader's genesis there, and before
    the fix it would have published a second root. A turn that fails answers its error to the
    requester and the actor goes on, but the failure is logged as unhandled, which is why the
    deployment asks `openIfLeading` and not `open`.
  - **A node in a process.** `TesseraNodeMain runNode:peerPorts:clientPorts:deployment:root:classes:`
    builds the home's configuration as every node builds it. Phase 0's authority is
    deterministic: a fresh one over the same deployment issues the same home ID, reservations,
    credential and floor. It then spawns the home's replica, starts the loop over a file store in
    the process's data directory (H5) and serves callers on the client port in a `Task` of their
    own, after the home is open. A caller asks one node for its sessions, since each process
    holds its own copy of the authority. `TesseraNodeServer`'s hello asks the home for its root
    when it was given none, and a delivery the home fails on is answered as a refusal.
    `TesseraWire` gained a response text of form 3, an Integer: a redirect names its leader by
    node id, which the wire refused before.
  - **Tests in one image:** three loops in one `Task`, over memory disks and real loopback
    connections, elect a leader, open the home there, commit a request and reach the same state
    digest on every replica, in about a second (`TesseraNodeLoopTest`, 4 cases; the wire and
    the frame reader in `TesseraPeerWireTest`, 4).
  - **Open:** a write to a peer that does not read blocks the loop until the write's time limit
    (H7's ground); a follower's home reads the whole committed suffix it has not applied in one
    answer.
  - **Under `manytalk test`'s reference executor** the loop tests crawled: 321 s for the
    package's eight tests in one run, and a wait of 20 s missed in another, where the image takes
    about a second for each and `--parallel` runs the whole project in 21 s. The cause is by
    design (ADR-011's notes WS-K3, `session.rs` "The clock"; the main session's answer, 23:3x):
    `test` keeps the reference executor's **virtual clock**, on which a sleep ends only when
    nothing else can run and no service operation is pending, so that an interleaving stays a
    function of its seed; with sockets open a read or an accept is nearly always pending, and
    every sleep waits for its time limit. `run`, `serve`, the MCP image and the parallel executor
    sleep on the monotonic clock. So the two tests that need real elections and heartbeats skip
    on a virtual clock, which `sleepsInRealTime` finds before any loop runs: a sleep of 50 ms
    with nothing else to run ends at once there. They run in the image and under `--parallel`;
    the other six node tests run under both executors. A `test` option for the monotonic clock
    would be a main slice; TM3 does not need it, since the gate runs processes under `run`.
- **The gate across processes** (slice 3d, 2026-12-01 22:3x to 23:2x). `tessera_nodes.rs` gained
  its second case, `a_request_runs_once_across_the_end_of_its_leader`:
  - **Setup.** Three node processes (`TesseraNodeMain`) on six free loopback ports, each with a
    build directory and a data directory of its own and granted the other two peer ports. A
    caller in a fourth process (`TesseraNodeExample leaderChangeWithPorts:`) is granted the three
    client ports.
  - **The run.** The caller finds the leader by following redirects and replenishes the stock by
    two under one key there. It says `committed at node <n>`, and the harness kills that node's
    process with `SIGKILL`, a crash. The caller retries the key at the two nodes that remain:
    the new leader's readiness applies the old leader's entries, finds the key recorded and
    answers from the record with the same receipt (§1.4, §2.1, §2.2). The count reads 2.
  - **The restart.** The killed node restarts over its data directory, rejoins and applies its
    log; a second caller finds its replica holding the root again.
  - **Result.** Both cases of the file passed on the first run, in 98 s in a debug build; most
    of that is the processes' image builds.
  - **Found by the first full check** (2026-12-02 00:40, under the check's load): two node
    loops ended on "sleeping is unavailable", and the retry found no node. `run:` read the
    clock twice, once to see that a pass was shorter than `passMillis` and again for the rest,
    so a pass that ended at its limit asked for a sleep of 0 ms or less, which `SystemClock`
    refuses. The clock is now read once and only a positive rest is slept. The harness's failure
    messages now carry every process's standard error, where a node that ended says why.
- **The skills of TM3 and their check** (2026-12-02 02:0x). The plugin `tessera` gained the skills
  `testing` (four levels, from one home in one image to node processes, and what to assert) and
  `operating` (starting, stopping and killing nodes, a caller, what survives), each with the
  page it follows copied into its `references/` (decision T36).
  - **The check.** `tessera/tools/plugin_check.py` checks what a tool can see of T36. It covers
    the manifests at the workspace's version and the layout. Each reference that copies a page
    must be that page's rendering, with its links written as plain paths, since an installed
    plugin does not see the repository. Every class a skill, a reference or an eval names
    (`Tessera…`) must be a class of the project, and every `tessera:` or `manytalk:` skill named
    must exist. Every example a skill marks is evaluated in the project's image, built over the
    binary into a scratch directory.
  - **What it reuses.** It loads `tools/plugin_check.py` under a name of its own and reuses its
    readers, limits and example runner, so a marked example means the same in both plugins.
  - **Where it runs.** `scripts/check.sh` runs it in lane I, about 15 s on the debug binary,
    and its unit tests in lane P. That is a change in main's area, held on `TESSERA` until the
    merge (T29).
  - **Found by it.** `docs/testing.md`'s first example sent `receipt` to what the façade answers,
    the recorded result (an Integer), not a response. The page and the skill now show both: the
    façade's recorded result, and a raw delivery's response with its receipt.
- **The histories of processes** (slice 3e, decision T27; 2026-12-02 02:1x). The gate's run now
  goes to the checker written apart, as the simulated runs' histories do:
  - **The caller keeps the history.** `TesseraNodeCaller` (Tessera-Node) replaces
    `TesseraNodeExample`'s calls across a group. Each delivery goes over its own connection.
    Once the connection is made, the delivery is recorded as an invocation at that node, and
    its response, when one comes, as the reply. A delivery that found no node listening reached
    nothing and is not recorded. Each delivery is a fresh attempt under the same key, where the
    example had sent one attempt to every node it tried (§1.4: an attempt ID per delivery). The
    end of the killed leader, once seen, is a `fault` for the reader.
  - **The committed log comes from a node.** The wire's sixth delivery, `entries`, answers the
    group's committed log from an index, as the home's replica has it (`TesseraHome
    committedEntriesFrom:`, over the log port the loop answers). Each entry travels as its
    seven fields and is verified as it is rebuilt.
  - **One writer.** The history is written by the simulated runs' writer
    (`TesseraHistoryWriter`): the header from the configuration every node builds, the
    caller's events in the order it saw them, then the entries. The caller writes it framed on
    the Transcript.
  - **The checker.** `tessera_nodes.rs` includes `crates/mt-conformance/tests/tessera_support`
    by its path and fails unless `check_file` accepts the history. The first run was accepted:
    leader 2 killed, the retry answered at node 1 with the same receipt, in 77 s.
  - **Who may ask.** Until TM7 any caller may ask for the committed log, as for a session.
    TM7's roles confine both.
  - **Still to come** then: the rest of §8's faults across processes, slice 3f below.
- **The decisive test across processes** (slice 3f; 2026-12-02 03:1x to 06:4x). TM3's gate now
  runs §8's decisive test across processes, as TM2's `testTheDecisiveTest` runs it in one image:
  - **One caller, two phases.** One caller process runs the whole case, so that one history
    holds every key the log commits: the checker refuses a completion that no invocation in its
    history could have caused. The harness and the caller keep step through the caller's
    Transcript lines. The harness kills on `committed at node` and on `sent at node`, and
    restarts the first killed node once the caller has written the first phase's line.
  - **Phase 1: the leader ends after its commit.** As in slice 3d: a replenishment commits at
    the leader, the harness kills the leader's process, the retry under the same key is answered
    from the record with the same receipt at another node, and the read follows it. The killed
    node then restarts over its files, and the caller notes its return as a `fault` (`restart`)
    once it answers with the root.
  - **Phase 2: a lost reply, and a crash around the application.** The caller finds the leader
    with a strict read and sends it alice's sale without reading the answer
    (`TesseraNodeClient send:`, `TesseraNodeCaller submitWithoutReply:with:token:as:`): an
    invocation and a dropped reply in the history. The harness kills that leader as soon as the
    caller says it sent. The signal falls wherever the sale then stands at that node: not yet
    proposed, proposed but not committed, committed but not applied, applied without its
    receipt, or answered. Alice's retry under the same key at the others sells once; bob takes
    the last item; carol is told it is sold out; the read is 0. Each buyer has a session of its
    own (`sessions`, by name).
  - **Why a kill stands for a crash point.** A node process has no crash point a harness can arm
    from outside, and the kernel has no primitive that ends a process from inside. A restarted
    node replays its log, so a kill at any moment is a crash at whichever point the node had
    reached. The simulated runs arm each point in turn and repeat by their seed
    (`TesseraGroupTest`); the process run takes the point the signal finds.
  - **First runs** (two, on a debug build). Each killed leader 3 in phase 1, with the retry
    answered at node 1, and leader 1 in phase 2, with the retry run at node 2. The checker
    accepted both histories (52 and 50 lines: the deliveries that met a node gone, or a redirect,
    differ between runs). Each run took 123 s, most of it six image builds (three nodes, the
    caller, two restarts) and the elections after the kills.
- **Found on the way.**
  - A value class compares an Array or ByteArray field by identity, so two equal requests decoded
    apart are not `=`; the wire's tests compare field by field.
  - The phase 0 authority issues a session to anyone who asks the node (`session:`) until TM7's
    security layer.

## Implementation notes of slice tessera-hood-grant (T32; 2026-12-01 14:07 to 14:42)

The administrator's decision T32 (2026-12-01 14:04, "Own listeners + granted ports"): a process
may connect to the ports it listens on itself and to the ports named when it starts; every other
port is refused. Slice tessera-hood-connect (H4) had built `netConnect` without a grant, so that
code in the image reached every service on the machine's loopback. Built on the slice's branch
from `TESSERA` b4dd0d79; it stays on the branch until the merge (T29).

- **The rule, in the host** (`HostSettings::connectable`). Before any attempt, on both of
  `netConnect`'s paths (`submit`'s operation and the synchronous `net_operation` of a process
  outside the scheduler), port P is admitted only when (a) an open listener of the session's pool
  is bound to `127.0.0.1:P`, whichever process of the image bound it — `netListen`'s and the
  host's adopted ones alike —, or (b) P is among `HostSettings::connect_ports`, the ports granted
  when the process started. The pool keeps each listener's address in its handle table and answers
  `ServicePool::listens_on`; it refuses no port itself — the policy is the host's, as which files
  a read may reach is. The whole address is compared, so a listener on `::1` is none on
  `127.0.0.1`. A grant is a port, never an address.
- **A listener closed since no longer counts.** A listener counts from the `netListen` that bound
  it until the `netClose` of it (or the pool's stop): once closed, its port is no longer the
  process's, and another program may bind it the next moment — the case the rule exists for —, so
  a connect to it is refused unless the port is granted. The look is one, before the attempt: a
  listener the image closes between the look and the attempt leaves the attempt to the operating
  system, which refuses it (`nil`) unless another program took the port in that moment.
- **What a refused port signals.** The primitive fails (`HostError::Io` with
  `host::CONNECT_NOT_GRANTED`), never `nil`, which says "refused or not made in time, try again".
  The host's reason does not reach the image (`PRIMITIVES.md`, "Failure"), so `NetSocket class >>
  primConnect:timeout:`'s body names the argument it finds wrong — a port outside 1 to 65535, a
  timeout that is neither `nil` nor a SmallInteger of at least 0 — and else the rule: `NetError`
  with `cannot connect to 127.0.0.1 port P: not granted (a process connects only to the ports its
  own open listeners are bound to and to those granted when it starts: manytalk run --connect P),
  or no descriptor was left` — the last clause because an attempt that fails for want of a
  descriptor or an ephemeral port falls through the same body.
- **The grant**: `manytalk run --connect <port>`, repeatable, a port from 1 to 65535 parsed as
  `mcp header --port` parses one; any other value, a missing one, or the option on another command
  is a usage error with exit status 2 (`unknown test option` and the like). `RunArgs::connect`
  carries the ports into `HostSettings::connect_ports`, beside H12's `discard_transcript`, before
  the evaluation runs. `test`, `serve`, `mcp` and every other command grant none, so their images
  reach their own listeners alone.
- **What used `netConnect`.** Web-Server's `NetConnectTest` connected to a closed port and expected
  `nil`; under `manytalk test`, which grants nothing, that port is refused now, so the case expects
  the rule's `NetError` (`testAPortNoListenerOfTheImageHoldsIsRefused`), and a granted port
  answering `nil` moved to `run`'s Rust test. Its other cases connect to their own listener.
  `TesseraNodeServerTest` serves and calls in one image: its own listener, unchanged.
  `tessera_nodes.rs`'s caller is started with `--connect <the announced port>`, and
  `TesseraNodeExample`'s comment names it.
- **TM3's command lines now.** A node: `manytalk run --project tessera --kernel corpus --build-dir
  <node-dir> --no-step-limit [--connect <peer-port>]... --eval 'TesseraNodeExample serveStock: 0
  port: 7411'`. A caller: `manytalk run --project tessera --kernel corpus --build-dir <caller-dir>
  --connect 7411 --eval 'TesseraNodeExample exchangeWithPort: 7411'`. A process must know the
  ports it will connect to when it starts: nodes that connect to one another need ports fixed
  before any starts — a port chosen by the system and announced, as the first slice's server does,
  reaches only processes started after the announcement.
- **Tests**: `mt-net`'s `pool` (`the_pool_knows_the_addresses_its_open_listeners_are_bound_to`: a
  bound listener and an adopted one, another address at the port, a listener outside the pool, both
  closed since); the CLI host's `a_connect_reaches_its_own_listeners_and_granted_ports_alone`
  (another program's listener and a closed port refused, an own listener reached without a grant
  and refused once closed, a granted listener reached, a granted port nothing listens on `None`);
  `cli::tests::parses_runs_connect_grants`; `tests/run.rs`'s
  `a_connect_reaches_own_listeners_and_granted_ports_alone` (the built binary under both
  executors: the rule's text, the test's own listener never reached ungranted and reached granted
  with its bytes, `nil` for a granted port nothing listens on, an own listener and its closing);
  Web-Server's `NetConnectTest` (the refusal, a listener another process of the image holds reached,
  the range errors naming their argument); `tessera_nodes.rs` with the grant.
- **Checks** (targeted, D137; 14:08 to 14:39, before the TESSERA session's `MEASURING` hold from
  14:40): rustfmt; `cargo test` for `mt-net` (51 tests) and `manytalk` (every binary, 378 tests;
  in the first run `the_session_counts_its_copy_threads_up_at_its_start` spent its count-up's
  budget before a step while the binary's other tests loaded the machine, and passed alone — the
  copy threads' count-up, which the slice does not touch); `-p mt-syntax --test corpus_syntax`;
  clippy (`--all-targets`, `-D warnings`) and rustdoc (`-D warnings`) for both crates; the image
  built (0 errors, 0 warnings) and `manytalk lint corpus` at 0; Web-Server's 110 tests with the
  release binary under the reference executor, `--parallel`, `--level0` and `--level0=broad`, and
  `NetConnectTest` over seeds 1..30 under both executors; the project's 163 tests (`manytalk test
  --project tessera --kernel corpus`) under both executors; `tessera_nodes` (29 s); `docs_check`,
  `cli_doc_check`, `spec_matrix --check` and `conformance_sync --check` — all green.

## Implementation notes of slice tessera-hood-data (H5, a data directory for a process; 2026-12-01 15:30 to 17:05)

TM3's second hood item (the plan's item 2): a node keeps its Raft log, its term-and-vote record and
its checkpoints in files, every read verified and a torn tail cut on open (TESSERA §2.1, §7.3).
Before the slice an image could read a whole file of at most 16 MiB under `serve --assets-dir`,
replace Tonel files under a sources root and append the MCP journal's line, and nothing else. Built
on the slice's branch from `TESSERA` 39d86590; it lies in main's areas (mt-net, the CLI, Web-Server)
and stays on the branch until the merge (T29).

- **The grant, in the host's settings** (`HostSettings::data_root`, beside H12's
  `discard_transcript` and T32's `connect_ports`). `manytalk run --data-dir <dir>`, at most once:
  the directory and its parents are made when missing and its canonical path is fixed before the
  image is built or loaded (`host::data_directory`), so that a path that cannot be one fails at
  once (exit 1); given twice or empty, a usage error (exit 2); on every other command an unknown
  option. `manytalk test` grants every run a scratch directory (`host::ScratchData`):
  `manytalk-data-<pid>-<n>` in the system's temporary directory, made exclusively and owner-only on
  Unix before the session opens, granted once the session is there, and removed with its files when
  the guard is dropped at the run's end — after the session, whose workers are stopped by then —,
  or by output's hook when a reader that went away ends the run early (exit 141, slice WS-K7); a
  run stopped by a signal leaves it, as `test` installs no signal handler.
  `serve`, `mcp` and the others grant none, and every `data*` primitive then fails
  (`host::DATA_NOT_GRANTED`).
- **One scratch directory per run, shared by its tests and seeds** (the brief's choice to make).
  The runner runs every test and seed of a run in one session, which keeps the image's other state
  between them as well; a directory per test would need the grant changed between tests, and would
  still be shared by a test's own seeds. So a test names files of its own and removes them —
  `SystemDataTest` works in a directory named after each test and deletes its files before and
  after — and the run's end removes the whole, whatever a failed test left. *Amended 2026-12-15
  (the merge of main d69daec8):* a run is no longer one session. A session the runner opens afresh
  after a test that left something running (slice WS-K77's `Runner::renew`) is granted the run's
  directory as the one it replaces was; under `manytalk test --jobs N` (WS-K86) each child, a
  process with a session of its own, makes a directory of its own, removed at its end, also when
  its parent's end ends it, so that sessions side by side never meet in a test's files. Before,
  both sessions had none, and every `data*` primitive failed there (`DATA_NOT_GRANTED`); the
  scratch directory's test of `crates/manytalk/tests/test_cmd.rs` runs `--jobs 2` too.
- **The path** (`mt_net::data::DataPath`): `/` between one and four names of one to 128 bytes of
  `[A-Za-z0-9._-]`, never `.` or `..`; the empty path is the directory itself, which a listing
  alone takes. On Windows a name whose part before its first `.` is a device name is refused too
  (`sources::is_windows_device_name`). The host refuses anything else before submitting (the
  primitive fails), and `SystemData` checks the same rules first, so that its error names them:
  `SystemDataError` before any I/O. The bound of 128 bytes leaves room for a replace's temporary
  name within the 255 a file name may have.
- **Confinement** (`mt_net::data`). The canonical root is the operation's start; a component is a
  plain name, so a path leaves the root only through a link, and every component that exists is
  looked at with `symlink_metadata` during the operation: a symbolic link (on Windows a junction
  too, which std reports as one) is refused wherever it stands, leading out or not — simpler than
  resolving where it leads, and the image cannot make one. A file where a directory belongs, or a
  directory or a link where the file does, is refused as well. A program that swaps a directory for
  a link between the look and the open is outside the model (it may write the files itself);
  closing that gap would take `openat` and `O_NOFOLLOW`, which std does not offer and ADR-007's
  rules (no `unsafe` here, no dependency) leave out. *Closed 2026-12-24 by slice
  tessera-hood-nofollow, below.*
- **The operations**, one `mt_net::Operation::Data(DataOperation)` each, executed on a pool
  thread; the host submits them as `fileRead` (`host_service`), and serves a process outside the
  scheduler synchronously (`SyncNet::data`).
  - `dataAppend`: missing directories made one at a time (each looked at again when another
    operation made it meanwhile), the file opened for append, the bytes written; with sync,
    `sync_data`, and for a file the append made, its directory and the directories of the
    directories it made synced too, so that a new segment's entry is durable as its bytes are.
    Answers the size after it (`fstat`).
  - `dataRead`: at most 16 MiB a call (`data::MAX_READ_BYTES`, `fileRead`'s bound), refused before
    any I/O above it — a short answer means the end of the file, never a clipped count; empty from
    the end on; a missing file fails.
  - `dataSize`: the size, or `nil` for no file (or no directory).
  - `dataList`: the entries whose names the rules admit, regular files and directories alone, a
    link left out, sorted bytewise (`String`'s order), answered as one line per name, a directory's
    ending in `/` — characters no admitted name holds —, which `SystemData class >> list:` reads as
    an Array of `name -> isDirectory`. A missing directory answers empty.
  - `dataDelete`: a regular file removed, answering 1; 0 when none was there. No directory is
    removed: the store deletes segments, and the scratch directory's end removes the rest.
  - `dataReplace`: `.<name>.replacing-<pid>-<n>` created exclusively beside the target, written,
    `sync_all`, renamed over it (`pool::rename_over`, which on Windows retries a held target, as
    `fileWrite` does), then the directory synced; the temporary removed when a step fails. Its name
    is one the rules admit, so a temporary a crash left is listed and can be deleted.
  - `dataTruncate`: `set_len` and `sync_data`; a size beyond the end fails instead of lengthening
    the file with zeros, a missing file too. Answers the size.
  - A directory is synced through a handle of it (`File::open` and `sync_all`, on macOS
    `F_FULLFSYNC`) on Unix. On Windows `File::open` opens no directory (it would take the
    backup-semantics flag), and NTFS journals its metadata, so there the step is left out — and
    the slice was not run on Windows at all.
- **The rows.** `mt_net::PRIMITIVES` names the seven (external effect, none suspending: a local
  file operation is bounded, as `fileRead`'s is); the interpreter's rows are `external`,
  `host_service`, among the `Web-*` host rows in alphabetical order (the indices after them move;
  images are build artefacts), forbidden inside a transaction and guards in Level 0's speculative
  attempts, as `fileWrite` is; `mt-tx`'s registry counts 308 entries (diagnostic 42, forbidden 96,
  transactional 170).
- **The class side** (`corpus/Web-Server`): `SystemData class >> append:bytes:sync:`,
  `read:from:count:`, `sizeOf:`, `list:`, `delete:` (a Boolean), `replace:bytes:`, `truncate:to:`
  and `isGranted`, each checking its arguments before its `prim…` method, whose body signals
  `SystemDataError` naming the operation, the path and what the host may have refused (its reason
  does not reach the image). Bytes are a ByteArray or a String (its UTF-8). `SystemDataTest` skips
  where no directory is granted (a test run from the browser or the MCP endpoint).
- **Tests**: `mt-net`'s `data` module (the path rules: four names, 128 bytes, every refused shape,
  messages naming no path, Windows' device names on Windows alone; only a listing names the
  directory; a read's bound) and `tests/data.rs` (appends making directories, with and without
  sync; reads of a range, at the end, past it, of 16 MiB + 5 bytes in two parts; sizes; a listing
  sorted bytewise with a directory, a name the rules refuse left out; deletes; a directory or a file
  in the wrong place refused for every kind; a replace whole, twice, empty, nothing beside it; a
  truncate, to its own size, beyond it refused, an append after it; a submitted operation and
  `SyncNet::data`; on Unix a link out and a link in, where a directory and where the file stands,
  refused for every kind, the target untouched and links left out of a listing); `effect.rs` and
  `pool.rs`' tables; the CLI's `parses_runs_data_directory`, the host's
  `a_data_directory_is_granted_by_run_and_by_test_alone` (none by default; made, canonical, a file
  refused; the scratch directory fresh, owner-only, removed with its files) and its listing's lines;
  `tests/run.rs`'s `a_data_directory_is_granted_by_data_dir_and_outlives_the_process` (the built
  binary: no grant names the option; under both executors what one process appends, truncates and
  replaces the next reads back, deletes and sizes, the bytes on disk as written; the usage errors;
  a path below a file exit 1; on Unix a link put in the directory never followed);
  `tests/test_cmd.rs`'s `a_runs_scratch_data_directory_is_granted_and_removed_at_its_end`
  (`SystemDataTest` passing under both executors with a temporary directory of the test's own,
  empty afterwards, and after a reader that closed after the first line, exit 141); Web-Server's
  `SystemDataTest` (seven cases: an append read back, a missing file, a listing, a delete, a
  replace, a truncate, the refusals before the host is asked).
- **Checks** (targeted, D137; 15:30 to 16:05, then on the final tree from 16:40 to 17:00, after
  the TESSERA session's `MEASURING` hold): rustfmt; `cargo test` for `mt-net` (60 tests), `mt-tx`
  (9), `mt-interp` (every binary, 236; on the slice's second commit, only comments of its crates
  changed since) and `manytalk` (every binary, 383 passed, 2 ignored as before); `-p mt-syntax
  --test corpus_syntax`; clippy (`--all-targets`, `-D warnings`) for the four crates natively, for
  `x86_64-pc-windows-msvc` and with `--all-features` for `aarch64-pc-windows-msvc`, and rustdoc
  (`-D warnings`) natively and for `x86_64-pc-windows-msvc`; the image built (0 errors, 0
  warnings) and `manytalk lint corpus` at 0; Web-Server's 117 tests with the release binary under
  the reference executor, `--parallel`, `--level0` and `--level0=broad`, and `SystemDataTest` over
  seeds 1..30 under both executors; the project's 163 tests (`manytalk test --project tessera
  --kernel corpus`) under both executors, unchanged; `docs_check`, `cli_doc_check`, `spec_matrix
  --check` and `conformance_sync --check` — all green. In a debug build every `manytalk test` run
  spends about 30 s before its first test whatever it runs (`Base64Test` alone as long), so the
  new `test_cmd` case takes about 100 s.
- **For the threat model** (SECURITY.md): code running in the image under `run --data-dir`
  reads, replaces and deletes the files of that one directory, and nothing outside it; a node
  should be given a directory of its own. ADR-021 D.6 is amended: D.6's grant is unchanged, and
  this is a third one beside it.

## Notes of milestone TM3 (three processes on one machine; 2026-12-01 to 2026-12-02)

TM3 runs TM2's group as three `manytalk` processes on one machine. Its gate is met: §8's decisive
test passes across processes (slice 3f above). A request runs once although its leader is killed
after the commit, and again although the next leader is killed as soon as a sale's reply was
lost, wherever the sale then stood; the killed nodes restart over their files; and the checker
written apart accepts the run's history (T27). Under the hood TM3 brought H4 (`netConnect` on
loopback, granted as T32 decides), H5 (a data directory per process) and H12 (`run`'s options
for nodes), beside H6 from TM1. In the project it brought `Tessera-Net`, `Tessera-Store` and
`Tessera-Node`, the harness `crates/manytalk/tests/tessera_nodes.rs`, the pages `testing.md`
and `deploying.md`, the plugin's skills `testing` and `operating`, and the plugin's check. The
project's 234 tests are green from the files: 231 pass and 3 skip under the reference executor,
whose virtual clock the real-time loop tests skip, and 233 pass and 1 skips under the parallel
one. The milestone closes with one full `scripts/check.sh` on its close-out tree.

- **Moved, by name.** Full checkpoints in a node's files go to TM4 with compaction; until then a
  node recovers by replaying its log. H7 (many long-lived peer links without a pool thread each)
  waits for evidence.
- **Proposed** for the administrator, not acted on:
  - `run --data-dir` takes an exclusive lock on its directory, since two processes over one
    voter's state could vote twice in a term (§2.1);
  - the data directory's files are opened without following a link, closing the gap between the
    look and the open (slice tessera-hood-data above). That needs `openat` and `O_NOFOLLOW`,
    which ADR-007's rules leave out today.

  The administrator decided both on 2026-12-04 (T48): the lock is built (slice
  tessera-hood-datalock), and the open without links goes to TM7. "ADR-007's rules leave out"
  was too strong: D52 gave `mt-platform` the platform's calls behind safe wrappers, and `mt-net`
  depends on it everywhere since H13 (T46).
- **Decisions** taken within TM3: the branch's T28 to T30 and T32 to T36 (T31 is in TM2's notes).

## Implementation notes of TM4 (Phase 0a complete; from 2026-12-02)

TM4 completes Phase 0a, one home with its history and its answers (L2057). It is built in seven
slices (`tessera/ROADMAP.md`): the ledger of elapsed time, full checkpoints and qualifying
manifests, retirement, sessions, bounds, fencing mechanism 3, and the profile with 0a's
conformance report. The administrator decided its open questions on 2026-12-02:

- **T38, the claim.** By the text, 0a also enables the trust layer's first part (the suite,
  secure channels with their bounds, credentials issued out of band at initialization, the floor
  statement; L2061–2067, L2121) and `CodeControl` with resident code (L2108, L3367). TM4 claims
  0a with both as differences that MT-P0-1 states, as L568–570 allow: the trust layer comes with
  TM7, and `CodeControl` in a later step of its own (the plan's "a later step of its own").
- **T39, the leases.** Mechanism 3's lease cases run with the profile's 60-minute leases on the
  simulated group, where time costs nothing. Across processes a shorter lease is used and
  reported as a difference.
- **T40, a retired request's disposition.** The port's own edition of the reproducibility part
  adds OBS answers that carry `RetiredRequest`'s disposition, with vectors, as T6 adds data
  types. *Withdrawn* in slice 5o (2026-12-06): TESSERA v1.6 (L923) has a logged observation name
  the status alone, `RetiredRequest`'s disposition being the key's retirement evidence, home state
  at the observation's revision, so the port logs edition 16's answer 4 and answers 8 and 9 go.
- **T41, the authority.** Across processes the Phase 0 identity authority, which grants the
  leases, is a fourth process with a data directory of its own, which the nodes reach over
  loopback; on the simulated group it is an actor of its own. L3368 wants a separate durable
  store, and TM3's copies of the authority, one built in each node process, cannot grant leases.

**Findings against the text**, collected for the administrator and not acted on:
- The lease row (L3366) has no clause letting gate runs scale it, unlike `T_retire`, `T_session`
  and the disposition period (L3355, L3359, L3360); L2400 and L2722 then need leases of an hour.
- `RetiredRequest(WasCommitted | WasRejected)` (L701) has no encoding: edition 16's OBS answer 4
  carries no disposition (A1 L301).
- Certified coverage is 0c (L2113), yet a close on the authority's certification is recorded as
  certified coverage (L832).
- The outbox quota is 0a (L2117), but its one gate case needs the journal (L2503, 0c by L2071),
  and §7.3's general exhaustion names several homes (L2514, 0b by L2071).
- Restoration is a gate apart (L2133), where this record's profile (G, item 17) put it in TM4.
- **The ledger of elapsed time** (slice 4a, first part; 2026-12-02 09:3x to 09:5x).
  - **The tick.** `TCK [70, homeId, committedPosition, reading]`, the port's own record (edition
    16 encodes none), under §2.1's entry type `tick`. The voter takes the two values as it
    appends the entry at the leader: first its commit index, then its timer's reading (L790's
    order). A home cannot take them, since its turn holds its actor while its own entry waits,
    and a tick may be proposed while an entry is unresolved. So the port gains
    `proposeTickFor:`, for which nobody waits, and `wakeAfter:token:`.
  - **The credit.** Every replica applies a tick by adding, when the last tick applied is of
    the same term, the difference of the two readings divided by the rate bound and rounded
    down, so that the sum stays a lower bound (L796). The first tick of a term adds nothing.
    The credited time and the last tick are home state, in the state digest; a tick advances
    the home revision, as every applied entry does.
  - **The schedule.** A leader where something waits commits a tick when waiting begins (at its
    readiness, or when something comes to wait), then wakes at a sixty-fourth of the tick
    interval, a thirty-second and so on to the interval, and once an interval from then on; an
    epoch drops the wakes of a schedule that began again. The schedule is the leader's alone and
    not state. The world tells a home when its voter is elected (`worldLed`), so that waiting
    begins at the start of a term, as L790 asks, without waiting for a delivery.
  - **The timers.** On a simulated group each voter's timer reads whole microseconds, one
    simulated tick a millisecond, from its boot, at a rate a script sets (`timerRate:node:at:`).
    The configuration carries the tick interval and the rate bound (`withTicksOf:rateBound:`).
  - **Tested** (`TesseraLedgerTest`, through a probe that makes the leader schedule ticks as if
    something waited, since nothing does before retirement): the offsets double from waiting's
    start; every replica credits the same, within the rate bound of the simulated time; a new
    term's first tick adds nothing; a leader cut off by a partition holds ticks that never
    commit; a timer at half speed credits half.
  - **On node processes** (second part, 09:5x to 10:0x). `TesseraNodeLogPort` puts a tick and
    a wake on the loop's inbox without a reply cell. The loop's voter appends the tick as leader,
    reading the loop's monotonic clock (milliseconds since the loop started, times 1000); the
    loop keeps the wakes and sends the home `wake:` when one is due, and `led` when its voter is
    elected. The home's `wake:`, `led` and `probe:` do the work, and the world's `worldWake:`,
    `worldLed` and `worldProbe:` add the baton. `TesseraNodeLoopTest` shows three real loops: the
    leader's voter commits ticks, each carrying a position committed before it, and every
    replica credits the same, never more than the real time that passed.
  - **Left to 4c:** TM1's one-replica log (`TesseraLocalLogPort`) gets ticks and wakes when
    retirement first makes a home wait there; until then nothing waits on it.
- **Full checkpoints: the content** (slice 4b, first step; 2026-12-02 10:0x). `CKC [71, homeId,
  cutIndex, cutTerm, revision, blocks, rootOid, nextSerial, nextEffect, versions, completions,
  sessions, outbox, ledger]`, the port's own record: the home's applied state as of the index it
  applied through, every list in canonical order, so that replicas that applied the same prefix
  capture the same bytes (`TesseraHome checkpointBytes`). The objects travel as the OBJ bytes
  already applied, and are installed again by the transition's own path (`install:nextSerial:`),
  so their flags (the immutable bit) come with them. `recoverFrom:` installs a checkpoint into a
  replica that applied nothing and then applies only the committed entries after its cut
  (§5.1, L1383). Two tests: a replica recovered from a checkpoint taken before two more entries
  has the same state digest, outbox, root and checkpoint bytes as the home, and answers a retry
  from the record; the immutable flag survives.
- **Full checkpoints: copies, qualification, recovery** (slice 4b, first part; 2026-12-02
  10:0x to 10:2x).
  - **Capture.** The leader commits `CPT [72, homeId]` (entry type `checkpointControl`). Every
    replica, applying it, captures its state as of the entry before it, identical everywhere, and
    once the entry's transaction is over (a store is not written from inside one) hands it to its
    voter's store (`keepCopy`, port `storeCheckpoint:home:cut:`). The store keeps one copy per
    voter, replaced only by a later one; the memory store recomputes C on every read, the file
    store writes `raft/checkpoint` atomically, reads it back and checks C before it reports it,
    and checks C again on open and whenever the content is read.
  - **Reports without a message.** A voter's answer to an append carries its store's verified
    copy `{ home. cut. C }` (a sixth field, `TesseraPeerWire`'s `#copy`), and a leader's voter
    keeps one per peer, as it keeps `matchIndex`; a new leader learns them in its first round.
    The home asks its port who holds which copy (`holders`).
  - **Qualification** (L810, L3363). A leader that stored a copy asks, a sixteenth of the tick
    interval apart, until verified copies with one checksum are on two voters (`TesseraProfile
    checkpointCopies`); it then has its voter append `INC [73, homeId, cut, C, holders,
    committedPosition, reading]`, the inclusion record, which carries a tick taken as the voter
    appends it (L790, L792) and is credited as one. It asks again until the record is applied,
    so that a record lost with a leader is proposed again; an INC for a cut no later than the one
    known changes the ledger alone. A new leader holding a copy of a cut not known to qualify asks
    after it at its election.
  - **Recovery** (L1383). A replica that has applied nothing starts from its voter's verified
    copy and applies only the committed entries after its cut (`restoreIfFresh`). A damaged copy
    is neither reported nor loaded; until slice 4b2 drops prefixes the log still holds them.
  - **TM1's one-replica log** keeps no copy, so no manifest of its home qualifies and nothing
    waits on elapsed time there: its port answers so (`#refused`, no holders, no ticks), which
    replaces the note above that it would get ticks in 4c.
  - **Tested** (`TesseraCheckpointTest`): copies on two voters qualify and every replica applies
    the inclusion with one digest; with checkpoint storage withheld on two of the three voters
    nothing qualifies, and once it is back the next checkpoint does (§7.3 L2558); a restarted
    replica loads its voter's copy and reaches the others' digest. `TesseraFileStoreTest`: the
    file store's copy is read back before it is reported, kept across a reopen, replaced only by
    a later cut, refused while withheld, not reported once damaged, and dropped by rebuild.
  - **Found on the way.** A mutable Array inside a read-only one cannot cross an actor boundary,
    and a turn that fails holding the world's baton stops the run without a word: the inclusion's
    holders are made read-only at every level. The kernel's Array has no `at:ifAbsent:`.
- **Prefix drops and snapshot transfer** (slice 4b, second part; 2026-12-02).
  - **Who drops what** (§2.4, L1015, L3363). A replica that applied an `INC` naming a later cut
    has its voter's store drop the log's prefix through that cut (port `compactThrough:`, sent
    once the entry's transaction is over), and the store drops it only as far as its own
    verified copy covers: a voter without the copy keeps its log, so every allowed single loss
    leaves the prefix or a copy. While checkpoint storage is withheld nothing qualifies, so
    nothing is dropped (L2559); once it is back the next `INC` reclaims the prefix's bytes
    (L2562).
  - **Stores.** Both stores keep a base and its entry's term: `termAt:` the base answers the
    base's term, `lastIndex`/`lastTerm` count from it, and an entry at or below it signals
    `TesseraLogCompacted`, a `TesseraLogFault` that readers able to go on from the checkpoint
    ask for by name. The file store writes the base in its own record (`raft/base`), replaced
    atomically before any segment goes, then deletes the segments wholly at or below it; on open
    it verifies records below the base but serves none, deletes segments a crash left below it,
    and stops when no verified copy covers the base. Once a log is compacted, a copy that fails
    its checksum stops the voter: the prefix is gone, and nothing stands in for it. The file
    store's checkpoint file became a whole record, so that its checksum covers the home and the
    cut too, not the content alone (4b1 checked the content against C only).
  - **Snapshot transfer** (Raft's InstallSnapshot). A leader whose next index for a peer lies
    below its base sends `{ #snapshot. term. leader. cut. cutTerm. home. C. content }` (wire
    code 5, one frame, so a checkpoint is at most `TesseraFrames maximumPayload`; a larger one
    is noted unsent). The follower's store checks the content against C before anything
    changes, keeps it as its copy, and keeps its entries after the cut when it holds the cut's
    entry in the cut's term, dropping every entry otherwise; its commit index reaches the cut,
    and it answers as an append through the cut. A store that refuses it (withheld, the quota, a
    failed checksum) leaves it unanswered, and the leader sends again with its next heartbeat. A
    voter's commit index starts at its store's base, which was committed.
  - **The home** answers a log that dropped entries it has not applied (`#compacted`) by setting
    its applied state aside (`resetState`, split from `setConfiguration:log:`) and restoring its
    voter's copy (`resetFromCopy`); the attempt queue and what waits in it stay.
  - **The checker's history.** `TesseraWorld committedLog` answers the entries after the base of
    the voter that committed most, the least compacted of those; a run that compacts gives the
    checker a log without its prefix. TM3's gate does not compact; a checked run that does will
    need the checkpoint in its history, which the history format gains with 4g.
  - **Tested.** `TesseraCheckpointTest`: an inclusion compacts the voters that hold the copy; a
    follower down while the others compact catches up by the leader's checkpoint; each voter in
    turn removed while the others capture, qualify and compact (L2499); a damaged copy after
    compaction stops its voter until it is rebuilt by snapshot (L1015); withheld storage drops
    nothing, and its return drops the prefix (L2559, L2562). `TesseraRaftNodeTest` (and over
    files): a lagging follower gets the leader's checkpoint, and a voter restarted over a
    compacted store starts at its base. `TesseraFileStoreTest`: the base kept across a reopen,
    no further than the copy, a base without a verified copy stops, an installed snapshot
    replaces what it covers, segments a crash left below the base are deleted on open.
    `TesseraPeerWireTest`: the snapshot round trip and its refusals.
  - **Found on the way.** The image's `save_method` moves an existing method to
    `'as yet unclassified'` when no category is passed; reported to the main session.
- **Retirement** (slice 4c; 2026-12-02; §1.5 L778–818, §1.4 rule 2 L748).
  - **Inclusion.** A completion is in the checkpoint of cut c when its revision is at most the
    revision that checkpoint captured; every replica applying a `CPT` notes that revision
    (`captured`). An `INC` naming a later cut is the anchor of the verified inclusion of the
    completions its checkpoint included and no earlier one did (`includedRevision`): their
    retirement delay starts there, keyed by the cut, its baseline the credited time once the
    `INC`'s tick is credited (L793, L795). The checkpoint's content gains `captured`, `retired`
    and `includedRevision` (CKC fields 16 to 18), and the state digest the delays with them.
  - **The transition.** While a delay runs something waits, so the leader ticks; on each of its
    ticks a leader where `T_retire` has been credited since a delay's baseline commits
    `RET [74, homeId, cuts, keys]` (log type `retirement`) for every completion that delay's
    checkpoint included, each key with its disposition (1 `WasCommitted`, 2 `WasRejected`), at
    most `TesseraProfile retirementBatch` (1,024) keys an entry; the last entry ends the delays.
    Every replica applying it drops the completion and keeps the key's evidence (`retired`); the
    leader decides, the replicas apply (§2.2).
  - **Answers.** A retired key is recorded: a delivery of it, whatever its binding, joins the
    lookups and is answered by a logged observation with answer 8 or 9 (E.2, T40) and
    `TesseraResponse retired:revision:`, kind `#retiredRequest`; it is never executed as new
    (L816). The façade signals `TesseraRequestRetired`, its text the disposition.
  - **Inclusion within the bound.** A leader that commits a completion cuts a checkpoint half the
    inclusion lag bound later, and again every half bound while completions wait for inclusion
    (a checkpoint that could not qualify is followed by another); a new leader that finds such
    completions does the same (L812–813). The configuration carries `T_retire` and the bound
    (`withRetirementAfter:inclusionLag:`; Appendix A's 24 hours and 1 hour). The simulated world
    measures the lag from each completion's first commit to the commit of the `INC` that covers
    it, a bound from above (`inclusionLags`: the largest, how many, how many wait).
  - **Not yet.** The history format and the checker know no `RetiredRequest`: the history writer
    writes its kind alone until 4g's next format version, and a run for the checker retires
    nothing. A gate run's `T_retire` is reported by its configuration; 4g's report gathers them.
  - **Tested** (`TesseraRetirementTest`, `T_retire` 60 s, ticks of 6.4 s, an inclusion lag bound
    of 12.8 s): a committed key answers its receipt before `T_retire` and `RetiredRequest
    (WasCommitted)` after it, to a lookup, a retry and another binding, none of which runs, and
    the measured lag stays within the bound; a rejection retires as `WasRejected`; nothing retires
    while checkpoint storage is withheld, the key is included within the bound of the storage's
    return (§7.3, "Checkpoints withheld") and retires `T_retire` later; lookups across the
    retirement never go back from `RetiredRequest` to `Committed` (L2156–2157, L2189); a leader
    lost during the delay is followed by one that retires later; retired keys survive a restart
    from a copy. `TesseraRecordsTest`: OBS-MT-01 and OBS-MT-02.
  - **Found on the way.** `ifNotNil:ifNil:` is not in the kernel (only `ifNil:ifNotNil:`): one in
    a home's turn stopped every simulated run, the world's baton held, without a word. Three
    class definitions sent to the image at once left one unanswered for 26 minutes; reported.
- **Closing a session** (slice 4d, first part; 2026-12-02; §1.5 L818–837, §1.4 L617–630 and rule
  4 L750, the cases L2411–2420).
  - **The request.** `TesseraSessionClose` names the session, the requester (nil where no caller
    asks: the identity authority's certification relayed by the deployment) and a signed
    statement or none. It waits in the attempt queue as a group of its own, keyed by the digest
    of all three, so that requests with other evidence never share an answer, and is served in
    the slot after the leader's readiness, which resolves every inherited proposal.
  - **Evidence.** The authority's certification, a statement of type 2 naming the session that
    verifies under the floor, closes it whoever presents it. Otherwise the requester must be the
    caller that the home's session record or a verified statement of issuance names: another
    caller is unauthorized, and a request with neither is `NotAdmitted(SessionUnverified)` and
    records nothing. Never on the caller's word: a guessed or not yet issued ID is refused, and
    its owner's first request is still admitted (L2413, L2420).
  - **The transition.** `SCL [75, homeId, sessionId, kind, evidence]` (log type
    `sessionControl`): kind 1 a caller's request, evidence its `callerIdentity`; kind 2 the
    certification, evidence `H` of its bytes. Every replica records the session as closed with
    the revision of its first closure (`closed`, CKC field 19, in the state digest beside the
    session records); a later closure changes nothing, and a close on a statement records no
    session record. A request to close a closed session is answered with the first closure.
  - **Answers.** A key under a closed session with no completion and no retirement evidence is
    settled: a delivery joins the lookups, and an observation answers `ClosedSession` (OBS answer
    3, edition 16's) with `TesseraResponse closedSession:revision:`, to a lookup and an attempt
    alike, which never runs; completions keep their answers until they retire (rule 4 after
    rules 2 and 3). The table is complete for every session (no session fence before Phase 0's
    recovery lineages, §6.4.4). The façade signals `TesseraSessionClosed`; a caller closes its
    session at a home with `Tessera closeSession:at:`.
  - **Lifetime.** The authority issues every session with `T_session` (Appendix A: 7 days;
    `sessionLifetime:` scales it, no less than 60 s) on its own clock, a monotonic reading that
    only grows (`closeExpiredAt:`: on a simulated group the test reads it from the world's time;
    across processes the authority's process reads its own timer, with 4f). It closes a session
    whose lifetime has ended and answers its certification (`certificationOf:`, refused while
    the session is open). The home runs no timer of its own: a session it cannot verify stays
    open there until the certification arrives (L833, L835).
  - **Not yet.** The home does not ask the authority for certifications: one reaches it when a
    caller presents it or the deployment relays it; the requests for certified coverage, and
    ranges (statement type 3), are Phase 0c's (TM6). The floor-revocation part of L2417–2418
    needs a new floor at the home and the authority's renewed credential, the trust layer's
    (T38, TM7). The history writer writes a close as `op: close` until the format's version 2
    (4g). A close has no form on the wire yet: across processes it comes with the authority's
    process (4f). The compaction of closed sessions, their markers and dispositions follow in
    4d's second part.
  - **Tested.** `TesseraSessionCloseTest` (one home): L2412 to L2416 (a close on another
    caller's word, of an ID not yet issued, on another caller's statement, against a session
    record, and the owner's close on its statement, with `ClosedSession` to a lookup and an
    attempt and no session record), a certification presented by another caller, one that names
    another session, a malformed request. `TesseraSessionLifetimeTest` (a simulated group,
    `T_session` 60 s): an unverified session stays open past twice its lifetime with no
    certification, the authority closes it at `T_session` and not before, and the home closes it
    on the certification relayed (L2418 without the revocation, L2419); §7.3 step 2 (a gap
    token answers `ClosedSession`, committed and rejected tokens their receipts); a closure
    across a change of leader and a restart from a copy. `TesseraAuthorityTest`: lifetimes on
    the authority's clock.
- **Compacting a closed session** (slice 4d, second part; 2026-12-02; §1.5 L839–861, §1.4
  rule 1 L747, §7.3 steps 1 to 5 and 12 L2541–2552).
  - **What a home keeps.** Every replica keeps the keys that completed under each session
    (`sessionKeys`, CKC field 20), which decide the disposition and whose evidence goes with the
    compaction. A closure is `{ revision. baseline }`: it is included like a completion, by the
    first qualifying checkpoint that captured it, and applying that `INC` sets its baseline, the
    credited time once the `INC`'s tick is credited (condition 4 runs from there). A leader that
    commits a closure cuts a checkpoint within half the inclusion lag bound, as for a completion.
  - **The transition.** On its ticks a leader commits `SRT [76, homeId, sessionId, disposition]`
    (log type `sessionControl`) for each closed session where `T_retire` has been credited since
    the closure's baseline, every completion of it is retired (condition 2) and the table is
    complete (5; no fence in Phase 0a); 3 holds, as no merge dependency exists yet. The
    disposition is 1 `NoAdmissions` where no key of the session completed at the home, 2
    `HadAdmissions` otherwise. Every replica drops the session's record, its keys' retirement
    evidence and its closure, and keeps a `SessionRetired` marker (`markers`, field 21). An empty
    session is compacted as any other, after its own delay.
  - **Records of dispositions.** Each compaction records its run, here the one session, with its
    disposition, `{ revision. index. session. disposition. baseline }` (`records`, field 22). Its
    baseline is the credited time at the first tick whose committed position covers the
    compaction's index (L794): the leader proposes one right after the commit, and no tick
    proposed before it can serve. A record is dropped once the disposition period has been
    credited since its baseline (the port drops records whose period passed, L858's MAY); where
    keeping one would pass the disposition bound, the oldest goes first, and one that alone
    passes it is never kept. Units are counted as L859 counts them: two for the run's one
    sub-run, one for the baseline, one for a session with admissions. Records are dropped whole,
    never rewritten. `recordStats` (field 23) keeps for the report how many the bound dropped,
    the shortest credited time one was kept, and how many were never kept. The configuration
    carries the period and the bound (`withDispositionsFor:bound:`; Appendix A's 30 days and
    65,536 units).
  - **Answers.** A key of a retired session is settled: an observation answers
    `SessionRetired` with OBS answer 7 (`HadAdmissions`), 6 (`NoAdmissions`) or 5 (none, once the
    record is dropped), ahead of every other rule, and `TesseraResponse sessionRetired:revision:`
    (`#sessionRetired`, `disposition`); the façade signals `TesseraSessionRetired`, its text the
    disposition or `NoDisposition`. A close of a retired session answers its compaction.
  - **Waiting.** A closure whose inclusion is verified and a record awaiting its anchor or
    running its period wait on elapsed time, so the leader ticks while they exist, at least once
    in each tick interval (Appendix A) — for a record, the whole disposition period.
  - **Not yet.** Ranges and horizons, which absorb markers, the runs of several sessions with
    sub-runs, and certified coverage are Phase 0c's (TM6): a run here is always one session. The
    history writer writes `SRT` as `{ session, disposition }` and `SCL` as `{ session }`, the
    shapes the checker's reader takes, under the log type `sessionControl` until format 2 (4g).
  - **Tested** (`TesseraSessionCompactionTest`: `T_retire` 60 s, ticks of 6.4 s, an inclusion
    lag bound of 12.8 s, a disposition period of 60 s, a bound of 7 units): §7.3 steps 1 to 5
    for sessions compacted one by one (B's tokens `HadAdmissions`, C's `NoAdmissions`, A open
    and untouched, B's evidence and record reclaimed, its outbox item still `Pending`); no
    session compacted before its delay across a change of leader (step 3); step 12 (a record
    dropped after its period, the token then with no disposition, the shortest time kept no
    less than the period); the bound dropping the oldest record first; markers and records
    across a restart from a copy. `TesseraRequestsTest`: the façade's signals.
- **Bounds: the outbox quota and `maxBatch`** (slice 4e, first part; 2026-12-02; §2.4
  L1017–1036, §1.5 L887, §2.5 L1066–1069, Appendix A L3320, L3336, L3354).
  - **The charge.** A pending item is charged to the outbox quota at its full self-contained
    size when its transition is admitted (L887). The leader evaluates before it proposes, so it
    knows every part of each item but what the entry's commit gives it: the term, the index and
    the revision in the transition's identity (R8). It encodes each item with those three at
    2^64 − 1, nine bytes each, a safe upper bound (L887, L1028): 24 bytes per item above the
    item applied while they are below 24. The backlog is the bytes of the pending items as
    applied (`outboxBacklog`), a function of the applied state, summed when asked.
  - **The refusal.** After the evaluation, and after the recorded rejections (a rejected turn
    has no effects), a transition with effects whose items would pass the quota is
    `NotAdmitted(OutboxBacklogExceeded)`: nothing is recorded, the evaluation's private changes
    are discarded and the IDs it took stay burned, as for every refusal (L1033, L1069).
    Mutations without effects, reads, lookups and every control transition are not held back
    (L1034–1035): the check sits where a transition gains effects, and nowhere else.
  - **Not at step 3.** §2.5 claim 3 (L1066) lets step 3 end an attempt before its evaluation
    when the outbox quota is exhausted. The port does not: only the evaluation shows whether a
    transition has effects, and L1034 keeps a mutation without effects eligible. This is a
    finding against the text, for the administrator.
  - **Across the homes of a group** (TM6's slice 6i; L1031 to L1033, L1107). The group's quota
    is held by the voter that leads, as leader memory beside its store's shares
    (`TesseraOutboxAccount`). Each replica reports its home's applied backlog to its voter after
    a pass of applying that changed its outbox, followers too, so that a voter that comes to lead
    holds the same account; since 2026-12-29 also once it has begun with its voter's copy (this
    file's last section). A home's effectful transition reserves its charge, which leaves the
    evaluation's transaction with the entry (`TesseraTurnLeft`), before it is proposed, and
    releases it once the transition is resolved; a home has one unresolved entry at a time, so one
    reservation. A transition the group's quota cannot hold is refused as the home's own quota
    refuses one. Between the report of an applied transition and its release the charge counts
    twice, which refuses more and never less; a change of leadership drops the reservations. The
    home's configuration carries the group's quota, every home of a group alike, and the profile
    reports the ratio (`outboxQuotaRatio`, 1/8). The per-home storage quota beside the store's
    shares, and §7.3's general exhaustion with concurrent homes (L2514 to L2521), are slice 6i2's
    (TM6's notes).
  - **Phase 0a.** No item leaves the outbox before Phase 0c's registration and dispatch (TM6),
    so a full outbox refuses effects for good; item 4 of the drain test (L2503–2510) and its
    repetition with an `UnresolvedDelivery` are 0c's.
  - **`maxBatch`.** The configuration carries it (L3320, §7.1 L2095): 1, and any other value is
    refused, since home batches (§1.2 L537) are optional in Phase 0 and not built. The history
    format's version 2 (4g) writes it for the checker and the model.
  - **The configuration.** It adds `outboxQuota` and `maxBatch`, the profile's values by
    default. Every copying method now goes through `copyWith:`, which carries every field, so a
    field added later cannot be dropped by one of them.
  - **Tested** (`TesseraHomeTest`): the charge at its boundary (a quota one byte below an item's
    charge refuses it, with nothing in the outbox and the key unrecorded; a quota of the charge
    admits it, the item applied the same as under the default quota); a full outbox (an
    effect-producing request refused, proposing nothing, unrecorded, and refused again on retry;
    a mutation without effects, a strict read and a retry of a recorded key answered); the
    configuration's defaults, copies and `maxBatch`.
- **Bounds: storage classes and the control-record bound** (slice 4e, second part; 2026-12-02;
  §2.4 L1017–1036, Appendix A L3334, L3350–3353, §7.3 L2560–2565). Slice 6i2 (2026-12-22; TM6's
  notes) replaces what this note says of the normal share and of the per-home quota, which was
  one ceiling on the entries of a group's one home.
  - **Classes.** Every entry type has a storage class (`TesseraProfile storageClassOf:`):
    reclamation for `retirement`, `sessionControl` and `checkpointControl` (a CPT and an INC),
    readiness for `allocationBlock` and `tick`, normal for the rest — requests and their
    rejections, observations, a query's `NoOp`, the installation. Recovery and checkpoint
    staging are a voter's checkpoint copy, which is no entry.
  - **Separate shares.** Each class has its own share of Q (`storageShareOf:quota:`): normal 70%
    and no more than the per-home quota, reclamation 10%, readiness 5%; a class never spends
    another's, and what is left, 15% and more, holds the copy. Ceilings stacked one above the
    other (normal to 70%, reclamation to 80%, readiness to 85%) were tried first and fail: ticks
    fill past 80% while storage is withheld, then no INC fits, so nothing compacts and nothing
    frees; any order of shared ceilings starves one class. §2.4 asks for separate reserves.
  - **The per-home quota scales with Q.** A group of the port carries one home, so its entries
    are its voters' stores' entries, and the per-home quota, 1 GiB of 8 GiB, is the normal mark
    that binds. A gate run that scales Q scales it with Q, as the same eighth: a checkpoint copy
    of what normal entries hold is about as large as they are, and fits the recovery share only
    so. Appendix A does not say that the per-home quota scales; the port reports it as scaled.
  - **Where.** The voter checks, as leader, every entry it appends (`TesseraRaftNode
    admits:size:`): a home's proposals, ticks and inclusion records alike, on a simulated group
    and in a node process. It is the group's one writer, so its count holds every home's
    entries. It counts its store's entry bytes by class (`bytesOfClass:`), adding what is
    appended and counting again from the store when its base, or the term of the entry counted
    through, has changed (a compaction, a snapshot, a truncated suffix). An entry must also fit
    the store's quota, copy included. A follower takes what its leader sends within its store's
    own quota, as before. The leader judges by its own store: a follower's may hold a copy more
    or less.
  - **Answers.** A refused entry is not appended (`TesseraLogExhausted`, the world's and the
    node loop's `#exhausted`). The home answers a write `NotAdmitted(ResourceExhausted)` — the
    port's name: §2.4 says "apply §1.4 to writes" and names none — and a logged read, a query,
    `Unavailable(resourceExhausted)` (L1036); a status lookup `OutcomeUnknown` (§1.4 rule 5: a
    lookup belongs to an identified request, and L773 makes `Unavailable` no substitute for
    `OutcomeUnknown` there; the lookup answered `Unavailable` until 4g, when the checker written
    apart refused it); a retry waiting with a lookup, a mutating retry of a key the applied state
    records, is answered as the lookup is, `OutcomeUnknown`. The administrator confirmed this
    reading on 2026-12-04 (TM4's notes).
    The IDs a refused evaluation took stay burned. Control work
    refused waits: a checkpoint, a retirement or a compaction is asked for again at the next
    wake, an INC when the copies are next asked after, a tick at the next tick; no evidence is
    dropped (L1036). A leader whose block its readiness share cannot hold is unready and answers
    as one that leads no term; the share is there so that this does not happen.
  - **The control record bound.** Each control entry of the port is one record, within 256 to
    an entry; the largest, a retirement of 1,024 keys, is about 51 KiB, under 64 KiB (L3334).
  - **Not yet.** The report of a withheld interval as a missing dependency of row 5, the
    refusals left out of the offered load, and the run that has storage and cuts no checkpoint
    (L2563–2565) are 4g's report. The general exhaustion case across several homes (L2514) is
    Phase 0b's (built in slice 6i2).
  - **Tested** (`TesseraStorageClassTest`, then with Q of 16,000 bytes: a normal share of 2,000,
    reclamation 1,600, readiness 800; since slice 6i2 with 80,000 and a home's quota of 10,000):
    with checkpoint storage withheld from every voter, sales commit until the normal share is in
    fact full, the next is `NotAdmitted(ResourceExhausted)` and unrecorded, lookups then answer
    `OutcomeUnknown`, a query `Unavailable(resourceExhausted)`; a closure commits from the
    reclamation share and a new leader's block from the readiness share, and the new leader refuses
    the sale as the old one did; with the storage given back a checkpoint qualifies, the voters
    compact and the refused sale commits under its key; the profile's shares and the classes of the
    types; every control entry under the bound at the largest integers.
- **The identity authority's journal and its leases** (slice 4f, first part; 2026-12-02 23:5x
  to 2026-12-03 00:0x; §1.1.1, §6.4.1, §6.4.3 L1705–1730, L1572, L1574, L1589, L3366, L3368; the
  TESSERA session's 4f design and its decisions on Q1, Q6, Q7).
  - **The journal** (`TesseraAuthorityJournal`). Every act that changes the authority's state is
    one record, an Array of TCE-1 values, appended and made durable before the act is answered;
    the state is what replaying the records rebuilds (`TesseraAuthority start`, one `apply:`
    shared by an act and its replay). The records are log entries of group `authority`, term 1,
    home 0 and the port's own entry type 20 `authorityRecord`, in a voter's store: a
    `TesseraMemoryStore`, which a world keeps across the authority's crash, or a
    `TesseraFileStore` under the prefix `authority`, which syncs each record and cuts a torn last
    one on opening. Records (the port's own, numbered after the checkpoint's 70–79): AGEN `[80,
    deployment, lineage, mechanisms, servingEpoch, groupNumber, machines, leaseMillis]` at the
    first start, AHOM `[81, home]`, AINC `[82, home, incarnation]`, ARNG `[83, kind, home,
    incarnation, low, high, requestKey]` (kind 1 OIDs, 2 effect IDs; the key nil until 4f5),
    ASES `[84, session, caller, reading]`, ACLS `[85, session, reading]`, AGRT `[86, reading,
    servingEpoch, grants]` with grants `[holder, group, request, leaseMillis]` (since the review before
    the merge a fifth element, the voter's storage, in a node's), ACLK `[87,
    reading]` and ALIF `[88, sessionLifetimeMicros]`. A restart takes the genesis's deployment,
    voters and lease over, and refuses a journal of another deployment. Waiting requests and an
    outstanding proposal are not recorded: a crash forgets them, and the voters ask again.
  - **The clock** is a durable lower bound (Q7): the largest reading the journal holds starts a
    restarted authority, and ACLK records a reading once the clock has gone a minute past the
    last recorded one. Time stands still while the authority is down: Δ_guard then waits longer
    in real time, which is safe, and sessions expire later by the downtime, during which L3368
    certifies no expiry anyway.
  - **Leases.** `requestLease:at:` takes `{ holder. group. request }`: a voter that the genesis
    lists (the port believes the claimed machine ID until TM7, Q8), the one group, numbered 1
    (Q6), and a 16-byte request ID. A new request waits in one queue in arrival order
    (`#waiting`), a repeat keeping its place (L1730); a request granted is answered with the
    recorded grant's statement (L1717), unless the grant is older than Δ_guard on the
    authority's clock, when the repeat is refused (Q1: request IDs are unique for a holder's
    life, from a boot nonce and a counter, 4f2). `proposeGrantsAt:` fixes a transition's grants —
    waiting requests in order, at most one per scope (holder × group) and at most three
    (`TesseraProfile grantsPerTransition`) — and answers its token, or nil while none waits or one
    is outstanding (L1716, L2726); `commitGrants:at:` appends AGRT, and only then answers `{
    holder. request. statement }` for each, one statement per holder (L2023): type 13, subject
    `[null, null, 1]`, fence `[7, servingEpoch]`, body `[holder, request, duration in ms]` (R9.3).
    `lastGrantReading` and `guardEndsAt` (L1705) serve restoration and 4f3's oracle;
    `lineageMechanisms: 1` answers `#(2 3)` (L2566).
  - **The profile** (`TesseraProfile`): `leaseDurationMicros` 60 minutes, `leaseMarginMicros` 30,
    `leaseEpsilon` 1/100, `leaseGuardMicrosFor:` 62 minutes for the profile's lease and the least
    microsecond above `L × 101 / 99` for a scaled one (T39), `leaseMarginMicrosFor:` half a
    scaled lease, `leasesPerGroup` 3, `grantsPerTransition` 3.
  - **Not yet.** Nothing asks for a lease: the voters' holders, the fence check on the durable
    write and eligibility are 4f2; the world under leases and its oracle 4f3; the authority as a
    process of its own, with the clock H13 gives it, 4f4; keyed range requests 4f5. The actor
    form (`newActorBehaviour:`) keeps a journal in memory of its own, as before.
  - **Tested** (`TesseraAuthorityTest`, on plain authorities over a memory store or a memory
    disk): a transition grants at most three, one per scope, the rest in the next (L2727); a
    request during an outstanding transition waits for the next (L2726); a crash between
    proposal and commit gives nothing; a repeat is answered with the recorded grant until
    Δ_guard ends and refused after it; the statement's type, subject, fence and body, verified
    under the authority's credential and floor; requests of a non-voter, another group or
    another ID length refused, and the lineage's mechanisms; a replay restores homes,
    incarnations, ranges, sessions and closures, a scaled `T_session`, grants and the clock
    (L2396); the clock's records and restart; another deployment's journal refused; a torn last
    record of a file journal cut; Appendix A's lease values.
- **The voter's durable state for mechanism 3** (slice 4f, second part, first step; 2026-12-03
  00:1x; §6.4.3 'Quorum eligibility' and 'Across a restart', L1693–1697).
  - **The term of acceptance.** Each stored entry keeps the term of the leader from which the
    voter accepted it, "whether or not the voter needs a record of eligibility" (L1695), as
    evidence for §6.4.4's reconciliation, which comes with restoration after TM7 (T44): a
    leader's own entry is accepted in its term, a follower's in the term of the append that
    brought it (`append:acceptedIn:by:`, `acceptedTermAt:`; `append:by:` takes the entry's own
    term). A term of acceptance earlier than the entry's is refused. The memory store keeps them
    by index; the file store in each log record, after the entry's seven fields, whose own
    checksum is unchanged. This changes the file store's record: a data directory written
    before (seven fields alone) is refused on open, as nothing on this branch was deployed;
    records grow by a byte or so.
  - **The record of eligibility** `{ logIndex. logTerm. term. vote }`: how far the log is
    eligible, by index and term so that it cannot come to cover bytes written later at the same
    index, and the eligible term and vote by value (L1695). `recordEligibility:by:` refuses an
    index the log does not hold or a term that is not its entry's; the voter calls it only after
    the validation it records (4f2's next step). A truncation lowers it first to the entry
    before the cut; a snapshot that drops every entry lowers it to the cut; a compaction leaves
    it, what lies at or below the base being committed; a rebuild drops it. The memory store
    keeps it with a checksum (`damageEligibility` for tests); the file store in the file
    `eligible`, replaced atomically and verified on open: missing, nothing is eligible after a
    restart; damaged, or naming an entry the log does not hold in that term, the store stops, as
    for a damaged base.
  - **Tested** (`TesseraFileStoreTest`, over a memory disk and, in `TesseraFileStoreOnFilesTest`,
    a process's data directory; `TesseraSimulationTest` on the memory store): terms of
    acceptance across a reopen and their refusal, a seven-field record stopping the store; the
    record kept across a reopen or a crash, its refusals, lowered by a truncation and by a
    snapshot, kept by a compaction, a damaged one stopping the store, a rebuild dropping it; the
    file store's earlier tests with records a byte longer.
- **The holder and the voter's fence check** (slice 4f, second part; 2026-12-03 00:1x to
  00:2x; §6.4.3 L1686–1730; 4f's Q1–Q3, T42, T43).
  - **`TesseraLeaseHolder`**, one per voter incarnation, which the world (4f3) or the node's loop
    (4f4) owns and gives its timer's reading (`now:`): the world's per-node timer, or in a
    process H13's clock that counts through sleep (T43), so that no suspension detector is
    needed. `requestDue` answers a new request when no live lease holds more than the margin
    M, or the outstanding one again, its ID unchanged, on Appendix A's backoff (50 ms doubling
    to 5 s, L3343); IDs are C over `[machine, group, bootNonce, counter]`, cut to 16 bytes, so
    unique for the holder's life (Q1); the first sending's reading is taken once (L1704).
    `take:` verifies a grant (type 13, the authority's credential as role 2 under the floor,
    subject group, holder, request, fence `[7, servingEpoch]`) and keeps the latest-ending one;
    `isLive` holds strictly before the duration has passed since the first sending (L1720). A
    suite or floor given anew re-verifies the lease and drops it when refused (T38, through
    TS-0). `measureFromLastSending:` is L2730's first broken variant, for 4f3's oracle. A
    restarted process gets a new holder: no lease survives it (L1707's "need not").
  - **The voter** (`TesseraRaftNode fence:`; nil keeps TM2's plain Raft for the Raft tests
    alone). Without a live lease it writes nothing durably and reports nothing: an append, a
    vote request, a snapshot and any message of a later term go unanswered and change nothing, a
    follower or candidate does not campaign, a proposal answers nil, and a leader steps down in
    memory so that a leased voter can be elected (Q3; since TM7's slice 7z only after the shortest
    election timeout without a lease, see that slice's notes). With one, `validate` follows every
    durable write and precedes every report: what is durable then — the log through its last
    entry, by index and term, the term and the vote — becomes eligible, and the store records it
    when it changed (the option "re-validate after the write is durable", L1686; the record
    follows the validation, L1697). Reports are capped at what is eligible (L1695): an append's
    match and a refusal's hint at the eligible index (at least the base), a vote granted only
    when the eligible vote is that grant — a repeated grant found on the disk included —, and a
    leader's own count toward a quorum only through its eligible index. A restarted voter
    starts from its store's record, nothing beyond it eligible (L1696); `revalidate`, the
    owner's call when a lease is taken, makes what is durable eligible without a write, so that
    bytes written while a lease had lapsed become eligible under a later live lease (T42).
  - **The record per validation.** The record is replaced whenever a validation changes it,
    one atomic replace in a node's files per durable write; Q13 allows it to lag (once per
    loop pass), which 4f4 may take up when the loop is wired.
  - **Not yet.** Validation that stalls after the write (the world's fault, Q10) and the cases
    it shows — a write never acknowledged, a leader's own entry not counted — are 4f3's; the
    world and the loop own no holders yet, and no gate runs under leases.
  - **Tested.** `TesseraLeaseHolderTest` (with a plain authority): the first sending counts and
    a repeat keeps its ID on the backoff; live strictly before the duration; renewal at M and the
    later lease kept; another holder's grant, an unknown request, another type and bytes that are
    no statement ignored; a refusing suite ends the lease; IDs 16 bytes and unique; the broken
    variant keeps a lease past its end. `TesseraLeasedRaftNodeTest` (fences a test makes live or
    not): every case of `TesseraRaftNodeTest` under live leases; an unleased voter writes and
    reports nothing and does not campaign; an unleased leader proposes nothing and steps down,
    and a leased voter is elected; the record follows each validation and is never written
    unleased; after a restart only the record is eligible, and a later live lease validates
    what was durable, an acknowledgment then naming it; a vote is granted only as the eligible
    vote, and an unleased voter answers no vote request.
- **The simulated group under leases** (slice 4f3, from 2026-12-03 10:3x; §6.4.3, §7.2 L2396–2402,
  §7.6 L2722–2730; T39, T41, T45). The plan of its steps is the session's (from the code at
  ed62ba5d): the voter's and the holder's hooks, an authority that stops, the world's lease
  traffic, every group case under leases, the run's oracle, the authority's faults, the nodes'.
  - **An authority that stops** (first step, 10:4x). The world stops and restarts the authority
    actor in place, so that the references the tests, the homes and the world hold stay good:
    `crash` detaches its journal, what the journal holds staying, forgets the waiting requests
    and an outstanding proposal (which no record holds, L2726), and from then on every act —
    homes, incarnations, ranges, sessions, certifications, expiries, the scaled `T_session`,
    lease requests, proposals and commits — is refused by `TesseraAuthorityUnavailable`, a
    `TesseraAuthorityRefused` of its own that says nothing of the request (L2402: new sessions
    and ranges are refused while the authority is away), nothing recorded. `restart` replays
    the journal's store under its writer's next incarnation (`TesseraAuthorityJournal
    reopened`). The transitions' tokens go on counting across the restart, so that a commit of
    a transition proposed before the crash is refused as no outstanding one — the 4f3 plan's
    risk 3, where the world's event for that commit would otherwise meet a new transition of
    the same token. What only inspects the authority (its clock, journal and counts, the trust
    and lease values) stays answered while it is down. `leaseFacts` answers what the world
    needs of the genesis to hold leases: `{ groupNumber. servingEpoch. machines. leaseDuration.
    leaseGuard }`. Tested (`TesseraAuthorityTest`): every act refused while stopped and the
    journal unchanged; after the restart the home, its range, the session and the grant (its
    repeat answered with the recorded statement, L1717) known, nothing waiting, the old token
    refused and never given again, a second crash and restart; the facts across a restart; the
    actor refusing through a request and serving again after its restart.
  - **The voter's and the holder's hooks** (second step, 11:1x). The voter tells its fence of
    every validation, with the record it made eligible (`validated:`), and the holder keeps each
    with its timer's reading and its lease's request until its owner takes them
    (`takeValidations`): the data of the world's oracle (every validation before its grant's
    guard ends on the authority's clock, L2723, L2730). `deferValidation:` makes the voter's
    validations fail while set, the world's `#stallValidation` (Q10): it writes on, but reports
    nothing beyond what was eligible before — an append not acknowledged, a vote not granted, a
    leader's own entry not counted (L2710–L2712) — until its owner ends the stall and calls
    `revalidate`. Since a validation may now fail after a write, a truncation lowers what is
    eligible in memory as the store lowers its record (`lowerEligibleTo:`); before, the
    validation that always followed in the same event hid that the in-memory value could name an
    index whose entry had changed. An installed snapshot needs no lowering: what it covers is
    committed. The holder replaces a request outstanding for a whole lease since its first
    sending, whose grant could never be live (the plan's risk 5: after a long outage of the
    authority the first grant would otherwise arrive expired and cost a round), and says when
    its owner should wake it (`nextDueReading`: now, the end of the backoff, or the margin
    before its lease ends). Tested: `TesseraLeasedRaftNodeTest` (every validation told, none
    while unleased; a deferred validation reporting nothing beyond the eligible, then the
    acknowledgment after `revalidate`; a truncation lowering the eligible index under a deferred
    validation) and `TesseraLeaseHolderTest` (the replaced request, the next due reading, the
    validations kept).
  - **The world's lease traffic** (third step, 11:0x). A world told before it starts to use an
    authority actor (`useAuthority:seed:timing:`) holds its voters' leases through a
    `TesseraWorldLeases`: each voter incarnation gets a holder as its fence at boot, before the
    voter starts (L1659), its timer the voter's; the holder is brought up to date before every
    call the world makes of its voter (deliveries, timers, proposals, ticks, inclusion records)
    and serviced after it — its validations drained into the oracle, a due request sent, a wake
    set at `nextDueReading`. The world asks the authority within its own turn, as a home asks its
    log; the authority never calls the world (T41). The traffic is the world's events —
    `#leaseRequest`, `#leasePropose` (after the batch ticks), `#leaseGrants` (the transition's
    record written), `#leaseGrant`, `#leaseDue` — on the authority's clock (the world's
    `#authority` timer) and with delays from a seeded generator of its own, so that a run
    without an authority, and one with instant authority timing, draws and schedules what it
    did before; grants carry the authority's epoch so that 4f3's stops can drop stale ones. The
    oracle checks each validation in the event that made it: under a committed grant
    (`#unrecorded`) and before the grant's reading plus Δ_guard on the authority's clock
    (`#afterGuard`; L2723, L2730). `TesseraGroupCase` gains hooks — `usesLeases` (off in this
    step), `timing`, `delays`, `authorityTiming` (instant by default), `electionTicks`,
    `openTicks` — and `TesseraWorld spawnSeed:voters:timing:delays:`. **Cost** (Q4):
    `TesseraLeaseTest` runs Raft × 100 (elections after 15 to 30 s, heartbeats every 5 s),
    authority timing 1–10 ticks each way, 2 to write and 10 to batch: a simulated hour with the
    home open costs 5,073 events (and about a second in the image), three transitions renewing
    all three leases (boot, 30 and 60 minutes). Tested (`TesseraLeaseTest`): every voter leased
    and no violation before a request commits, the lineage's mechanisms `#(2 3)` (L1659, L2566);
    one transition of three grants at boot (L2726, L3366); renewal at the margin over 70 minutes
    with no voter unleased (L3366). Every other group case runs as before.
  - **Every group case under leases** (fourth step, 11:1x). `TesseraGroupCase usesLeases` is
    true: every test of a home on the simulated group runs under mechanism 3 from its lineage's
    first entry, as Phase 0a's gate runs (L2566), with the authority's traffic instant
    (`authorityTiming` `#(0 0 0 0)`), so that the voters hold their leases from their boot's tick
    and the seeded schedules — elections, crashes, restarts, partitions, crash points,
    compactions, retirements, session closures — are the ones they had: all 101 tests of
    `Tessera-Simulation-Tests` pass unchanged. **The cost, and what it took.** At first the
    package ran in 61 s against 39 s, and two long cases (`TesseraRetirementTest >>
    testNothingRetiresWhileNoCheckpointQualifies`, `TesseraSessionCompactionTest >>
    testARecordIsDroppedOnceItsPeriodHasPassed`, 27,642 events over 192 simulated seconds)
    passed `manytalk test`'s budget of 200 million steps under the reference executor. Every
    validation read the store's record of eligibility back, and the term, the vote and the last
    entry's term, each read verifying a checksum (TCE and H) — on every heartbeat. Now a
    validation writes the record only when it changes and never reads it back (what is eligible
    in memory is what the record says); a voter marks itself unvalidated at each durable write
    and a validation that finds nothing written since the last one makes the same eligible
    again without reading the store (`revalidate` reads afresh); the world services a holder
    fully only once its next due time has come, drains validations only when there are some,
    and the oracle keeps each voter's last grant, its request compared by identity. The package
    now runs in about 50 s from the files under either executor, and both cases pass.
  - **The run's oracle** (fifth step, 11:2x; L2566, L2723, L2726, L2730, L1695, L2539). Beside
    `#unrecorded` and `#afterGuard`, the oracle finds a validation under a lease whose request an
    earlier incarnation of the voter sent (`#fromEarlierIncarnation`, L2401: a lease kept across
    a restart; the world notes who sent each request first), a grant answering a request that
    reached the authority after its transition was proposed (`#addedAfterProposal`, L2726; the
    world numbers the requests' first arrivals and notes the count at each proposal), and a
    report beyond what the voter last validated (`audit:from:` after each call of a voter): an
    append's answer naming an index beyond its last validated record or its log's base
    (`#reportBeyondEligible`), a vote granted that is not the validated vote
    (`#voteNotValidated`). And it notes in the world's log when a majority's validated records
    first agree on an index, a majority of the stores holding one term there
    (`{ time. #eligibleMajority. index }`), beside the leader's `#committed` (L2539: "the run
    records both"). Every group case's `tearDown` asserts that the oracle found nothing; a case
    that provokes violations takes them first (`takeFenceViolations`). The authority gains
    L2730's first broken variant, `addToOutstanding:`, and the world `authorityTiming:` to slow
    the authority mid-run. Tested (`TesseraLeaseTest`): the eligible majority no later than the
    commit (L2539); the broken authority caught, the grant it added found as
    `#addedAfterProposal` (L2730); the correct authority making the late request wait for a
    second transition, both voters leased, nothing found (L2726). All 101 group and simulation
    cases pass under the oracle.
  - **The authority's faults** (sixth step, 11:3x; §7.2 L2398–L2402, §7.6 L2722, L2724, L2726,
    L2729). The world injects `{ #authority. #stop }` — the authority actor crashes in place,
    the world's events of its own traffic in flight (a proposal, a transition's record) carry
    the epoch before and are dropped, requests that reach it are refused and lost, and the
    holders ask again on their backoff — and `{ #authority. #start }` (a restart on its
    journal); `{ #authorityRate. r }` (its clock at rate r from now, for L2723); and
    `{ #withholdGrant. node. aBoolean }` (the grants given out to one voter lost). Tested
    (`TesseraLeaseTest`, the profile's 60-minute leases): an outage of 21 minutes from just
    before the renewals at 30, with the lease precondition of L2398 checked, stops nothing and
    the renewals are granted when it returns (L2722, L2724); one from 29 to 61 minutes stops
    every voter at its lease's end — no lease, no leader, no commit — and the group commits again
    within two minutes of the return (L2722, L2724); the leader replaced while the authority is
    away and the group committing without a grant (L2400); the whole group restarted while it is
    away — no lease, no term and no entry written, no leader — until it returns (L2401); new
    sessions and ranges refused while a known session keeps working (L2402); a stop between a
    transition's proposal and its record giving nothing out, and a later transition granting the
    voter (L2726); a withheld voter stopping at its lease's end while the others renew and commit
    (L2729's first half). All pass under the oracle.
  - **The voters' faults and the broken variants** (seventh step, 11:4x; §7.6 L2723, L2728,
    L2730, §7.2 L2401, L2410's rule, L2710–L2712). The world suspends a voter's machine
    (`{ #suspend. node. ticks }`: every event for the voter, its home or its holder that falls
    due meanwhile is put off to the resume, in order, while its timer counts on, as one that
    counts through sleep does — H13's clock in a process) and stalls its validation
    (`{ #stallValidation. node. ticks }`, then `#validate`); the leases take, per voter and
    across its boots, `{ #refuseSigner. node }` (a TS-0 suite refusing the authority's key: the
    lease it holds ends, no later grant verifies) and two broken variants for the oracle,
    `{ #keepLeaseAcrossRestart. node }` (the next incarnation takes over the last one's lease,
    measured on a timer started again — `TesseraLeaseHolder adoptLease:`) and
    `{ #measureFromLastSending. node }`. Tested (`TesseraLeaseTest`): holders slow by ε, the
    authority fast by ε and a voter suspended across its lease's end and the renewals — no
    validation after any guard, the group renewing (L2723); a kept lease caught as
    `#fromEarlierIncarnation` (L2401); on L2728's schedule — a grant committed, withheld five
    minutes while the holder repeats, then answered — the broken measure from the last sending
    caught as `#afterGuard` once the authority stops before the renewals (L2730's second
    variant), and the holder as it is measuring from the first sending and finding nothing
    (L2728); a refused signer ending the lease, also after a restart, the others committing
    (L2410's rule); the followers' validation stalled, an entry written but not acknowledged
    or committed until it resumes, its retry then answered with its receipt (L2710–L2712, beyond
    0a). L2715–L2716 show nothing with expiry as the revocation and stay with restoration (T44).
- **The authority as a process of its own** (slice 4f4, from 2026-12-03 14:5x; §6.4.1, §6.4.3,
  §7.2 L2398–L2402; T39, T41, H13). The plan of its steps is the session's (from the code at
  5423be97, checked against the code at 574d2286).
  - **The wire.** `TesseraAuthorityWire`, TCE-1 payloads in `TesseraFrames`: the requests [1]
    (the deployment's facts), [2, caller] (a session) and [5, holder, group, request] (a lease);
    the answers [1, the eleven facts: deployment, timeline, home, its first OID and effect-ID
    ranges, credential, floor, group number, serving epoch, machines, lease in ms], [2,
    statement], [6, request, statement] and [7, request or null, text]. Numbers 3 and 4 are kept
    for a session's close and its certification, 8 for 4f5's keyed ranges. What is decoded is
    read-only at every level.
  - **The authority's process.** `TesseraAuthorityMain runAuthority:deployment:voters:leaseMillis:`
    runs the authority over its journal in the data directory (`authority/`, a
    `TesseraFileStore`); `ensureGenesisHome` makes the deployment's home and its first
    reservations, each only while missing, so that a process killed between the genesis record
    and the reservations completes them at its next start. `TesseraAuthorityLoop`, which
    `TesseraNodeLoop run:` runs as it runs a node's loop, takes at most four connections and reads
    at most 16 requests a connection a pass (`TesseraFrameReader`, never waiting), answers each on
    its connection, and notes the connection of a lease request that waits; in the same pass it
    proposes and commits the transition (`proposeGrantsAt:`, `commitGrants:at:`: recorded before
    anything is given out) and sends each grant on its request's connection if that is still
    open — otherwise the voter repeats the request and the recorded grant answers it (L1717).
    Once a second it closes the sessions whose lifetime ended (`closeExpiredAt:`, which also
    writes ACLK); their certifications go nowhere yet. Its clock is the reading the journal's
    replay leaves plus what the clock that counts through sleep has counted since (H13), read
    afresh for every act (L2723), standing still while the process is down (L3368).
  - **A node under it.** `runNode:…authorityPort:…` asks the authority for the facts until it
    answers and keeps them in its data directory, the answer's bytes as one record of the store's
    form (length, body, C), so that a node starts again while the authority is down (L2401); a
    damaged copy, or facts of another deployment, keep the node from starting.
    `configurationFromFacts:root:classes:` builds the configuration `configurationFrom:` builds
    from a fresh authority of the deployment (tested; `TesseraNodeCaller`'s history header relies
    on it). The loop (`lease:authorityPort:`) makes the voter's holder its fence; the holder reads
    its timer afresh whenever it is asked or told of a validation (`timer:`), since a reading
    taken at the start of a pass would let a validation late in the pass count from an earlier
    time, the unsafe direction. A pass reads the authority's answers after the peers' frames and
    before the voter's deadlines (a grant taken makes the voter `revalidate`), and after the
    voter's actions drains the holder's validations (counted; no oracle reads them in a process)
    and sends the request due, only while connected, connecting on the peers' backoff. A node's
    server relays each session through a connection of its own (`TesseraNodeServer
    home:authorityPort:facts:port:`) and answers 'the identity authority is unavailable' while
    none is made.
  - **Decided on the way.** A transition is proposed and committed in the pass that finds
    requests waiting, with no window to gather more: requests that arrive together are one
    transition. The old `runNode:…deployment:…`, each process with its own copy of the
    authority, is gone: TM3's gate starts the authority as a fourth process, with leases of 20 s
    (T39). The record of eligibility stays one replace per validation that changes it (Q13 not
    taken up). A node's elections wait 2 to 4 s (`TesseraNodeLoop defaultTiming`, 400 to 800 ms
    before): a group whose three nodes start again at once, under leases, spent passes of 0.7 to
    1.3 s catching up on a debug build — every durable write followed by a validation's synced
    record, `#blocksAfter` and `#entriesFrom` reading the log afresh — and elections followed
    one another for a minute; Raft wants a round with its writes well inside the timeout.
  - **Tested.** `TesseraAuthorityWireTest` (every form round trip, read-only; malformed forms
    refused). `TesseraAuthorityTest`: a genesis killed between its reservations completed once.
    `TesseraAuthorityLoopTest` (real time, skipped on the reference executor's virtual clock):
    every client told the same facts; sessions distinct; a grant verifying as the voter's live
    lease; a repeat answered with the same statement; a machine that is no voter refused, the
    connection going on; three requests in one write granted in one transition; a request the
    wire does not read ending its connection alone; a frame half sent stalling nobody; a crash
    keeping what was recorded, the port listened on again; a session relayed by a node's server,
    and refused as unavailable while the authority is down; the facts cached and served while it
    is down, another deployment's and a damaged copy refused. `TesseraLeasedNodeLoopTest`: every
    test of `TesseraNodeLoopTest` again under leases; every voter leased and validating; with 4 s
    leases, an outage of 0.5 s stopping no commit, and one past every lease's end stopping
    commits until grants resume (§7.2 L2398, L2402). `tessera_nodes.rs`: TM3's gate under the
    authority's process and its 20 s leases (lease 20000 ms, margin 10000 ms, guard 20404 ms;
    the checker accepts the run's history); and the authority's outages across processes, a
    caller committing a new request every 100 ms and asking for a session every 2 s — killed
    and back within 9 s (L2398: about 1.1 s at most without a commit, sessions refused only
    while it was away), its sessions replayed (the next a new one), killed for 30 s (commits
    under the leases held for about 15 s, none once every lease had ended, commits again about
    2 s after its return), and killed with every node, the nodes started again from the facts
    they keep (no commit until it was back, then within 60 s).
  - **Not yet.** A session's close and certification across processes (records 3 and 4), Q13's
    record once a pass.
- **Further ranges** (slice 4f5, from 2026-12-03 15:4x; §1.1.1, Appendix A L3369; §7.2
  L2427–L2437; 4f's Q12).
  - **Keyed at the authority.** `TesseraAuthority range:of:for:incarnation:` answers the range of
    a kind with that number among those reserved to the home's incarnation, in the order they
    were reserved, the configuration's first: the recorded one to a repeat, a new one, recorded
    (ARNG, the number its request key) before it is answered, when the number is the next, and a
    refusal past the next or for another incarnation. So a lost answer, or a second leader that
    asks for the range its predecessor obtained, reserves nothing more. `rangeSizes:` records a
    gate run's smaller sizes (ARSZ [89, oids, effects]); the authority's ranges of one home are
    contiguous, as before.
  - **At the home.** The home's reservations of a kind are its configuration's range and every
    range a committed RSV [79, homeId, kind, incarnation, number, low, high] added
    (`furtherRanges`, applied state, element 24 of a checkpoint's content); a block is taken from
    the next unused part of them, within one range (`nextBlockAbove:`). A leader whose unused
    reservation of a kind is less than four blocks (`TesseraProfile furtherRangeBlocks`:
    Appendix A's 2^16 OIDs and 2^10 effect IDs at its block sizes, a gate run's shrunk blocks
    shrinking it) asks its port for the kind's next range by its number, outside the slot, once
    ready and before every turn (`askForFurtherRanges`, `wantRange:`); the answer
    (`rangeGranted:`) has the leader commit the RSV, log type `rangeReservation` (the port's
    21st), in the readiness class (§2.4). An RSV of a number already held changes nothing. The
    incarnation is 1: a clone or a restore, which would abandon it, is Phase 1's.
  - **Carried.** On a simulated group the request and its answer are the leases' traffic
    (`#rangeRequest`, `#rangeGrant`; the fault `#withholdRanges` has the authority answer no
    range while it grants leases); across processes the node's loop sends [8, home,
    incarnation, kind, number] on its connection to the authority and hands the answer [8, kind,
    number, low, high] to the home; TM1's one-replica log asks nothing. A request lost with the
    authority's absence is asked again before the next turn.
  - **Tested.** `TesseraAuthorityTest`: ranges numbered in reservation order, the next reserved,
    a repeat answered with the recorded range, a number past the next and another incarnation
    refused, the sizes replayed. `TesseraFurtherRangeTest` (ranges of 24 OIDs and 12 effect IDs,
    blocks of 2 and 1, reported): thirty publications commit, the leader obtaining range 2 (25
    to 48) before the first is spent and publishing from it; with the authority stopped, the
    reservation spent, a publication refused `AllocationExhausted` on every attempt and
    unrecorded while a restock commits and a read is answered, and the key committing once the
    authority is back — and the same for effect IDs; with ranges withheld while leases go on,
    a change of leader after every publication until the reservation cannot supply a block,
    then `AllocationExhausted` for work that allocates and not for a restock, and allocation
    resuming once ranges are answered. `TesseraAuthorityWireTest` and
    `TesseraAuthorityLoopTest`: request and answer 8; `TesseraLeasedNodeLoopTest`: blocks of a
    quarter range, a leader asking at once and committing RSV 2 over the connections.
  - **Not yet.** The checker's history format knows no RSV (4g); a gate run's report of its
    range sizes is 4g's report.
- **The profile and the claim** (slice 4g, from 2026-12-03 16:4x; §1.3, §7, Appendix A.1).
  - **Published.** `tessera/docs/profile.md` is MT-P0-1, version 1: every item of §1.3's list
    with the port's value and the `TesseraProfile` method that holds it; the reproducibility part,
    edition 16's three artifacts under the hashes Appendix A.1 names (the edition's text is the
    repository's `.md`, the same bytes as A.1's `.txt`) without `TIS-1`, and the port's edition
    MT-1, `tessera/docs/edition.md` (the float type with FLT-01 to FLT-05, a retired request's
    dispositions with OBS-MT-01 and OBS-MT-02, a block's code identity, record 67, and the port's
    own records); and 23 differences, section G's 17 brought up to date and T38's two (the trust
    layer's part of 0a, `CodeControl`), T39's lease across processes, sessions not yet carried
    between processes, further ranges keyed by number, and the façade's retry without backoff.
    The edition's hash goes into the conformance report of the run that uses it, so that the
    profile need not change with each correction of the edition's text.
  - **Then** (below): the history format's version 2 and its checker (responses
    `closedSession`, `retiredRequest`, `sessionRetired`; entries of retirement, session control,
    ticks, checkpoint control and further ranges), the checker's part from the specification and
    the format alone (T27); the decisive test across processes with retirement in it; 0a's
    conformance report from that run.
  - **Retirement across processes** (2026-12-03 17:0x to 18:xx). A node takes a gate run's scaled
    intervals as its start's last argument (`runNode:…scaled:`, `{ tickMicros. retireMicros.
    inclusionLagMicros }`), which the harness passes and the run reports; the caller keeps the
    committed log during the run (`collectEntriesFrom:`, merged by index) because a node's
    compaction drops the prefix an INC covers, and refuses to write a history with a gap. The
    first run found that no node had ever cut a checkpoint: under the profile's intervals the
    first comes half an hour after a completion, and every run so far was shorter. The leader's
    list of holders carried peers' copies as the wire decoded them, mutable arrays, and its reply
    to the home's actor ended the process's loops with a `BoundaryViolation` (a loop's pass has no
    handler: an error in it ends the node, as a crash would). `TesseraPeerWire messageOf:` now
    answers an answer's copy read-only. `TesseraLeasedNodeLoopTest testAKeyRetiresOnRealLoops`
    covers it on three loops in one image (T_retire 3.2 s, a unit test's scale), and
    `a_key_retires_across_processes` across processes at T_retire 60 s.
  - **The conformance report** is drafted as `tessera/docs/conformance-0a.md` (§7's list), its
    measured values left to the decisive run with retirement. The simulated retirement cases'
    inclusion lags are in it (2026-12-04 00:2x): 6.8 s against the scaled bound of 12.8 s, and
    with checkpoint storage withheld for 80 s inclusion within the bound of its return, which
    `TesseraRetirementTest` now asserts (§7.3, "Checkpoints withheld").
  - **The history format's version 2 and its checker** (2026-12-04 00:2x to 00:5x). A workstream
    agent wrote the checker's part on the branch `tessera-history-v2` from the specification,
    the format's draft and edition MT-1 alone (T27), never reading the implementation: the reader
    takes versions 1 and 2; the oracle checks §1.5's retirement conditions 1 to 4 and the
    disposition, a retired key never run again, a compaction's conditions 1, 2 and 4, the
    ledger's ticks, inclusions on a qualifying set of voters, the home's reservations (§1.1.1)
    and the header's scaled `T_retire` (Appendix A, no less than 60 s). Where the draft and the
    specification differed the specification was followed: answers 8 and 9 are MT-1's (edition
    16's R8 knows 0 to 7, its 4 without a disposition), the draft's response checks lacked
    retirement conditions 2 and 3 and compaction's 4, an inclusion needs a qualifying set of
    voters, a tick's committed position never runs back within a term, and a range number named
    again must name the same range. The retirement run across processes is a fixture it accepts
    unchanged. The writer then writes version 2 by default (`TesseraHistoryWriter`,
    `TesseraNodeCaller`), and `a_key_retires_across_processes` has its history judged.
  - **Every simulated run judged** (2026-12-04 01:2x to 03:xx). `export_histories.py --every`
    writes the history of each of the 77 simulated group cases. The first pass's checker
    accepted 50; the rest named the shop's requests, which no operation specification held
    (every header said `stock-1`, whatever the root), a session's close (an invocation the format
    had never defined) and stale reads (which its reader refused). The writer now names the
    root's specification (`operationsOf:`, `stock-1` or `shop-1`), and a second pass of the agent
    (branch `tessera-history-v2b`) gave the checker `shop-1` as the session stated it, the close
    and its answer `closed` (§1.4 rule 4, §1.5: the requester, the certification, nothing of the
    session run after its close), stale reads (§2.3, L995–L1003) and every response kind the
    runs give. Its one refusal of the 77 was a finding against the home: a status lookup past
    the normal storage share answered `Unavailable(resourceExhausted)`, where §1.4 rule 5 and
    L773 ask for `OutcomeUnknown`; fixed in `TesseraHome exhaustedResponseFor:`. (§2.4's "use
    `Unavailable` … for reads" seemed to cover the lookup; the administrator's answer is in TM4's
    notes.)
    Where the brief and the specification differed the agent followed the specification: no
    rule makes a stale read newer than an earlier one on its connection without a minimum
    (L1003).
  - **Found on the way.** The history writer built its text, and `TesseraTce hexOf:` its hex,
    one concatenation a character: the largest receipt's history (a result at the bound) did not
    finish in three minutes; with a `StringBuilder` it takes 12 s. And a simulated case's
    `tearDown` stops none of its world's actors: 77 cases in one process slowed down until one
    starved, which the test runner, a process per test, never shows; the exporter runs each case
    in a process of its own. A `tearDown` that stops its world is left for later. And the full
    check of 2026-12-04 04:30 failed the retirement run across processes: its caller fetched the
    log only every 2 s, at its retries, and on the loaded machine the nodes compacted the prefix
    an INC covers between two fetches, so the log it kept stopped at entry 4, before the INC and
    the RET (the nodes' own logs agreed, compacted alike). Every later fetch asked for entry 5,
    which no node had any more. The caller now fetches every 100 ms between the retries, and a
    log kept that does not reach the final read's revision is reported as a gap.
  - **Not yet.** The disposition period (the header names neither it nor the disposition
    bound); range closes and retired ranges (0c); the evidence for a close beyond the session's
    record; the inclusion lag itself (no wall time in the history). The shop's statement leaves
    open what `stock:count:` publishes, and the details of a shipment of an absent label and of
    `countOf:` for one.
- **The turn's work bound** (H3's use, both parts; 2026-12-03 07:5x to 13:xx; edition 16 §1.3,
  R5.4, R5.5; Appendix A, Turn work; G item 3; T47). The preconditions and the operation of a
  request run under `Transaction stepLimit: TesseraProfile turnWork key: turn workKey during:`
  (`leaveFromRequest:arguments:blocks:key:`, `evaluateRequest:operation:in:`), a strict query's
  and a stale read's evaluation under `stepLimit:during:` (`leaveFromQuery:arguments:`); at the
  bound the kernel ends the whole attempt, no handler or `ensure:` block inside it running, and
  `evaluateLeaving:` maps the `TransactionFailure` (`isStepLimit`) to
  `NotAdmitted(LimitExceeded(turnWork))`, a query's to `Unavailable(LimitExceeded(turnWork))`;
  nothing is recorded and no ID is lost (IDs are taken after the evaluation). What the home does
  after the evaluation — publishing, encoding, charging the transition — is not counted.
  - **The home's own work for a primitive.** Wired with H3's first part alone, the bound counted
    the home's Smalltalk implementation of §1.1.3's primitives — about 3,500 steps per object a
    `publishDeeplyImmutable` froze (`isKindOf:` alone about 136 a call), so that no more than
    about 300 objects could be published in a turn, where §7.2's case publishes 2,000 "within
    the turn-work bound". With the second part (T47) the home does that work with the bound
    paused (`Transaction uncounted:key:` under the turn's `workKey`, a fresh `IdentityObject`)
    and charges R5.4's extra-work column (`chargeSteps:key:`): the objects frozen for
    `publishDeeplyImmutable` and for `deeplyImmutableCopy` (each copy is frozen), whether it then
    succeeds or fails (an `ensure:`); none for `isDeeplyImmutable`; an outbox instruction's
    encoded bytes / 64, rounded up (`chargeOfInstruction:`). Every other step of the turn's code
    counts one, the port's step (a primitive one step, the executors' counts not identical;
    difference 3).
  - **Nothing of the application inside the pause** (main's review of the amendment): the walk
    over a turn's objects asks an object's class without a message to it — `Behavior classOf:`,
    a superclass walk (`TesseraObjectCodec is:kindOf:`), `Behavior isValueClass:`
    (`isValue:`), `Behavior allInstanceVariableNamesOf:` — and compares classes by the kernel's
    classes' `==`; what it must still send to a resident has no send-free form: the identity
    tables' `identityHash` and `==`, `isRemote` (a stand-in answers it from RemoteStandIn's own
    methods), `instVarAt:` and `instVarAt:put:`, and on the class side `basicNew`
    (`TesseraObjectCodec walkSelectors`, `walkClassSelectors`). A home whose classes define one of
    those, themselves or in a superclass below RemoteObject (`overridesOf:`), does not open
    (`TesseraHome open`, `refusedClasses`): the rule for an application's classes, which the
    guide states. The same rule makes the commit's encoding of a turn's objects, outside any
    bound, safe from such a class.
  - **Tested.** `TesseraHomeTest`: a turn that never ends is `NotAdmitted(LimitExceeded(
    turnWork))`, recorded nowhere, its retry stopped the same, the home going on; a handler of
    every exception and an `ensure:` block inside do not outlive the bound and the store before
    the loop is gone; a query that never ends is `Unavailable(LimitExceeded(turnWork))`; the
    price-list cases of §7.2 — 2,000 objects of 1 KiB published, refused only at the transition
    bound; the list at the bound; three turns publishing one list — pass again under the bound;
    a home whose class defines `instVarAt:` as a loop that never ends does not open.
    `TesseraRequestsTest`: a precondition that never ends is not admitted at each of the
    façade's attempts and the operation never runs. The reflection gap of the key is H's (G item
    3, ADR-019 B.12's known limit).

## Implementation notes of slice tessera-hood-steplimit (H3, a step limit inside an attempt; 2026-12-02 23:42 to 2026-12-03 00:24)

TM4's hood item for the profile's bounds: the work bound of a turn, which until now limited work
and reproduced no number (G item 3). The design was settled before the build (the session's draft,
the main session's answers and corrections, its review of the ADR-019 text); built on the slice's
branch from `TESSERA` b38533f4, after main's WS-J1a, in main's areas (mt-interp, mt-process,
mt-ledger, mt-tx, Kernel-Transactions), so it stays on the branch until the merge (T4, T29). The
home's use of it is the session's, not the slice's.

- **A region, not the attempt** (main's answer 1). `Transaction stepLimit: aCount during: aBlock`
  bounds a part of a transaction, so that a home can bound a request's evaluation and leave the
  commit work around it — tracing, encoding, the charge, which grows with the transition — outside
  the bound. One form, one row; no `atomic:stepLimit:` sugar.
- **The meter** (`mt_process::StepMeter` in `Attempt::meters`, ADR-019 B.3 as amended): the block's
  activation and the absolute `Process.steps` value at which the attempt ends, never above the
  innermost live limit. A limit applies while its frame is live; `Process::step_limit` drops the
  meters whose frames are gone, the live ones being a prefix of the list. A retry's record starts
  without one: each attempt gets the whole limit afresh.
- **The `FrameRef` after J1a** (the brief's step 1). A frame reference is an index and a
  generation; J1a moved the counter beside the frame stack's `#[repr(C)]` header, where every push
  stamps it (`push_frame`; from J1b a compiled activation alike, ADR-036 B.10) and nothing resets it
  (`rearm` goes on counting). The one re-push of a record, a queued shared access's native frame
  set aside across a checkpoint, puts back the same activation. So a reused slot never matches a
  meter, and no further key was needed (main agreed).
- **The check** (main's answer 4). `run_for` reads the limit before each dispatch of a process
  inside a transaction — one load and one compare without a meter — and gives the attempt's mode at
  most the steps left under it, keeping the rest of the quantum; at zero the attempt ends, and the
  rest of the quantum runs. So the abort comes exactly at the limit under the interpreter, and a
  limit not reached never moves a quantum boundary. The one-step API (`Interpreter::step`) tests per
  call. A step is `Process.steps`, the quantum's own count: an attention yield's step is given back,
  a primitive is one step, a wait costs none. A yield requested by the limit's very last step gives
  way to the abort, which comes first.
  *Since main's batch AH* (merged 2026-12-05; slice WS-J3b1): `run_for`'s arm for attempts calls
  `run_in_attempt`, which runs an attempt's compiled `InAttempt` code with the session's JIT on, and
  `run_metered` gives it the steps left under the limit where it gave `run_mode`. Compiled code ends
  as ADR-036 B.3's quantum does, at its first poll past those steps, so there the limit is at most
  one straight-line run late, and the abort comes at the next dispatch. A test in
  `crates/mt-interp/tests/jit.rs` ends a hot loop's attempt at the limit with the JIT on and under
  its exit stress, with the interpreter's answers.
- **The abort** (`Interpreter::abort_step_limit`) is ADR-020 F.6's exhaustion path with one more
  rule: a cancellation already unwinding inside the attempt wins, as at a retry. Otherwise the
  frames above the boundary go without their cleanups, the attempt rolls back with its open layers,
  and the outer boundary's existing reservation is delivered at the `atomic:` send, armed with the
  tag `#StepLimitExceeded` — a Symbol only, named by `TransactionFailure class >> stepLimitTag` so
  that the delivery finds it interned and allocates nothing — and the origin `#error`; its reason is
  `#stepLimit`, a new minimal-failure code, `mt_ledger::Reason::StepLimit = 7` (main's answer 2;
  Foundation §27.6.4 lists its codes as a minimum). The delivery is shared with `abort_exhausted`
  (`deliver_reserved_minimal`), and the cancellation test with the retry (`cancelling_above`).
- **The choices the layers left** (main accepted all four): outside a transaction the message
  signals `TransactionEffectError` — no transaction-only row refused outside an attempt before, and
  that is the transaction rows' class for misuse —; inside a family member it is refused too (no
  `atomic:` send to deliver at; members' steps are the gap); while a limit is live `collectionRun`
  and `reductionRun`, the two rows whose attempt functions admit a family, refuse before effect.
  Members started earlier in the attempt ran uncounted, but their operation's join returned before
  the region began.
- **Differences, recorded** (main's answer 5): a primitive is one step whatever its length, and the
  activation depth stays the global 4,096. Counting members' steps through a shared counter is
  TM4's gap.
- **Tests.** Rust (`crates/mt-interp/tests/transactions.rs`): the abort exactly at the limit with
  quanta of 1, 7 and 997 steps, one call for the whole run and the one-step API (one total of steps
  for all five, the abort beginning at the limit under a quantum of one); every quantum spent whole
  under quanta drawn as the reference executor draws them, through two hundred clamping limits not
  reached and one reached, and the same answer under the reference executor; the delivery (reason,
  tag, origin, no description, the minimal record's code 7, the reservation spent, rolled back,
  never retried, no handler or cleanup inside run); both executors, the meter moving between the
  parallel executor's workers; a cancellation unwinding through a looping `ensure:` winning; and
  one test per refused row. The quantum and the cancellation tests were checked to fail with the
  clamp's rest and the cancellation rule taken out. `mt-process` tests the meters' liveness, `mt-tx`
  the row's class and its failure into the body, `mt-ledger` the eighth reason. Corpus:
  `Kernel-Tests/TransactionStepLimitTest`, thirteen tests, under both executors and both forms of
  Level 0. The Rust tests live in `transactions.rs`, which already runs both executors with the
  transaction rows registered; `tests/executor.rs` registers no transaction rows.
- **Since main's D211 and D212** (merged 2026-12-23): `ensure:` masks a cancellation while its
  cleanup runs, however the receiver ended, so a request's turn whose cleanup loops can be ended by
  its limit alone; and a failure in a cancellation's cleanup no longer ends the cancellation. The
  limit follows both (ADR-019 B.12 as amended that day): `cancelling_above` counts such a failure as
  the cancellation, and the abort re-arms a request whose place a layer's failure took. Four tests
  more in `TransactionStepLimitTest`; each of the two rules was taken out once and its test failed.

## Implementation notes of slice tessera-hood-stepcharge (H3, second part; 2026-12-03 10:40 to 12:17)

Wiring H3 into the home showed that the limit counted the home's own work: its Smalltalk
implementation of TESSERA §1.1.3's primitives (`publishDeeplyImmutable`'s walk, about 3,500 steps
per object frozen) ran inside the turn's limit. Edition 16 counts each bytecode of the application
as one and charges such a primitive by R5.5's "extra work" column. The administrator's decision T47:
the kernel runs a block with a limit paused and charges a count; the home's side is the session's.
Built on the slice's branch from `TESSERA` ed62ba5d in main's areas (mt-interp, mt-process, mt-tx,
Kernel-Transactions), so it stays on the branch until the merge (T4, T29). Main reviewed the
ADR-019 text before the build had gone far (its four points, then three more), and accepted it.

- **The surface** is the session's proposal, unchanged in its names: `stepLimit: aCount key: aKey
  during: aBlock` (the row `transactionStepLimit`, by its arity), `uncounted: aBlock key: aKey`
  and `chargeSteps: aCount key: aKey`. `stepLimit:during:` keeps a meter without a key, which
  nothing pauses or charges.
- **The key** is compared by identity and traced with the record. Main asked that a key be a
  capability: every row that takes one refuses, with `InvalidArgument` at the send, an immediate,
  `nil`, a Boolean, an object of the value branch, an object of tag 0 or 1 (runtime-protected,
  read-only: a literal Array, a stand-in) and a recorded behavior; the intended key is a fresh
  `IdentityObject new` (`Object` is abstract here). A pause or a charge with a key no live meter
  carries does nothing, so the owner needs no test outside a metered region. Reflection stays a
  known limit (main accepted the wording): the turn runs in the home's process, and `thisContext`,
  `signalContext` and `instVarAt:` can reach the key; closing it needs a rule of reflection
  (Foundation §28.1), recorded in G item 3 and H.
- **The pause's end** is the method body's: `privatePauseSteps:` (row `transactionStepPause`)
  pauses the live meters carrying the key and answers a token, and `aBlock ensure: [ self
  privateResumeSteps: token ]` (row `transactionStepResume`) ends it on every exit, so the pause
  knows the exact step count of its end without a frame kind of its own. A native frame with a
  drop hook (`Level0Without`'s precedent) would have ended it during an unwinding too, but could
  not answer `Step::ModeSwitch` there, and the clamp would have stayed loose until the next
  dispatch; the bracket's cost is a constant few uncounted steps of its own. A step-limit abort
  or a retry drops the frames without the `ensure:` block, and the record and its pauses with
  them. Each meter that counts again moves its limit by the steps the pause took; pauses nest; a
  forged or stale token, or `nil`, does nothing.
- **A handler outside the pause** was a hole the bracket alone left: the handler of an exception
  signalled inside the pause runs above it while its frames are still live. The handler search
  now ends every pause whose activation it moves below — to ask an `on:do:` frame, to end at a
  boundary or at the bottom — at that step (`Process::end_pauses_above`), and answers
  `Step::ModeSwitch`; so no handler, `handles:` predicate or default action outside runs
  uncounted, and a resumption finds the meter counting. Main added the owner's obligation for the
  other way in: inside the pause the owner sends nothing an application class could override, and
  uses the send-free reads where they exist (`SystemChange class >> classOf:`, `Behavior class >>
  superclassOf:`); there is none for an object's slots or size.
- **The charge** lowers the limits of the live meters carrying its key, paused or not, saturating;
  when one is reached — the steps taken, or the count a paused meter stopped at — the attempt ends
  at the charge by H3's `abort_step_limit`. A charge inside a pause of its key counts all the
  same.
- **The clamp.** A meter now keeps its own limit (H3 recorded the minimum with the outer one,
  which would have let a keyless inner meter keep counting a paused outer key's limit) and
  `floor`, the least limit of the counting meters at or below it, recomputed over the few meters
  when a meter opens, a pause begins or ends, or a charge lands. `Process::step_limit` stays one
  load and one compare, the innermost live meter's `floor`. Every change that can lower the limit
  answers `Step::ModeSwitch`, so that `run_for` reads it again — the one rule J3's compiled attempt
  mode inherits (main's point 4). The family refusal asks `Process::has_live_meter`, paused or not.
- **Tracing.** `Process`'s tracing first drops the dead meters and pauses, so that the key of a
  meter opened inside a discarded `atomicNested:` layer, which lies in the layer's discarded
  chunks, is never traced (the collector would clear it, and B.7's check would fail).
- **Tests.** Rust (`crates/mt-interp/tests/transactions.rs`): a pause moves the limit by exactly
  its steps on a return, a non-local return, a handler outside and a handler inside, and nested;
  a 2,000-iteration pause under a limit of 300 completes and the loop after it ends at the moved
  limit with quanta of 1, 7, 997 and one call, and under the one-step API, with one total of
  steps; another key, an inner keyless limit and an outer limit of another key still count; a
  handler outside and a resumed block run counted; the charge ends the attempt at once (no
  handler, `ensure:` or `ifCurtailed:` inside, no retry), counts inside a pause, lowers the limit
  by exactly its count, and does nothing for another key or outside an attempt; every quantum is
  spent whole through two hundred pauses and charges under the reference executor's quanta;
  both executors; the refused keys at each of the three messages; keys traced under collector
  stress, and no reference cleared after a layer's discard. The handler-search rule and the
  resume's `ModeSwitch` were checked to fail their tests when taken out. `mt-process` tests the
  floors, pauses, charges and pruning; `mt-tx` the rows' classes and counts. Corpus:
  `Kernel-Tests/TransactionStepChargeTest`, a sibling of `TransactionStepLimitTest`, under both
  executors.

## Implementation notes of slice tessera-hood-clock (H13, a clock that counts through sleep; 2026-12-02 23:42 to 2026-12-03 00:35)

TM4's slice 4f needs it: the holder of fencing mechanism 3's lease must stop acting before its
lease ends by a timer "that keeps counting while its machine is suspended" (Appendix A L3366;
§6.4.3 L1706–1707), and a process restarted on the machine must read the same clock as its
predecessor. Before the slice the kernel had `clockMonotonicMillis` — Rust's `Instant`
(`clock_gettime(CLOCK_UPTIME_RAW)` on macOS, `CLOCK_MONOTONIC` on Linux, `QueryPerformanceCounter`
on Windows, by the documentation of the pinned 1.99.1), which stops while a Mac or a Linux machine
sleeps and counts from the process's first reading — and the wall clock, which jumps. The
administrator chose a hood item over a stated difference (T43, "Hood clock now", 2026-12-02) and
approved its three foreign functions (T46, "Approve all three (Recommended)", 2026-12-02 22:21).
Built on the slice's branch from `TESSERA` b38533f4; `mt-platform`, `mt-net`, the CLI's host and
Web-Server are main's areas, so it stays on the branch until the merge (T4, T29).

- **Where the calls live** (ADR-007's paragraph of 2026-12-03; main's requests, for a clean merge
  with WS-J1b): `crates/mt-platform/src/clock.rs`, a module of its own beside J1a's
  `code_region.rs`, which the slice does not touch; `lib.rs` declares it in a group of its own and
  documents it in a bullet of its own. One safe wrapper, `continuous_micros() -> Option<u64>`.
- **The three functions.**
  - macOS: `clock_gettime` with `CLOCK_MONOTONIC` (6); Apple's manual: it "will continue to
    increment while the system is asleep". It is the wall clock less the boot time, which the
    kernel moves when the wall clock is set: on the release machine at 23:4x it read
    139 758.48 s, `date` less `kern.boottime` to the microsecond, while `CLOCK_UPTIME_RAW`,
    `Instant`'s clock, read 132 336.84 s — the 7 421 s between are the time the machine had slept
    since its boot, which the old clock does not count. Its nanoseconds are whole microseconds,
    and it runs at the wall clock's rate, which the time service slews by at most 500 ppm.
    `CLOCK_MONOTONIC_RAW` (4) counts sleep too, at the hardware's rate; it is not the approved
    constant, and stood 7 s apart after 39 hours up.
  - Linux: the same declaration with `CLOCK_BOOTTIME` (7): `CLOCK_MONOTONIC` and the time
    suspended, zero at the boot, in nanoseconds. Declared for 64-bit Linux alone, whose
    `timespec` is two 64-bit fields (glibc's and musl's alike; `clockid_t` an `int`); 32-bit
    Linux answers `None`. Nothing ships for Linux.
  - Windows: `QueryInterruptTime` (Windows 10 and later, the supported Windows 11 among them,
    ADR-024): the interrupt-time count in 100 ns units since the boot, "biased" by the time spent
    in sleep or hibernation, which `QueryUnbiasedInterruptTime` leaves out (Microsoft's page
    "Interrupt Time"). It moves at each clock tick (0.5 to 15.625 ms) and is accurate within one;
    `QueryInterruptTimePrecise` reads the timer itself, but was not approved, and a lease's
    seconds do not need it. **The DLL** for `raw-dylib`: the api set
    `api-ms-win-core-realtime-l1-1-1`, where the function first appeared (the standard library
    links such a set, `api-ms-win-core-synch-l1-2-0`, for `WaitOnAddress`). The slice first named
    `kernel32`, as Microsoft's reference page does in its requirements; but Windows 11's
    `kernel32.dll` does not export `QueryInterruptTime` (nor the two `*Precise` functions; only
    `QueryUnbiasedInterruptTime`), as a run on the administrator's Windows machine found: every
    test binary that linked it, and `manytalk.exe`, failed to load with
    `STATUS_ENTRYPOINT_NOT_FOUND`, while `KernelBase.dll` and the api sets `-l1-1-1` and `-l1-1-2`
    export all four (**Run on Linux and Windows**, below). A `raw-dylib` import is not checked at
    link time, so only a run on Windows finds such an error.
- **Units and zero point.** Microseconds, the brief's unit and macOS's resolution; a
  `SmallInteger` holds 146 000 years of them. Zero at the boot on all three systems, the same
  clock for every process of the machine, so that a process's readings and its successor's
  compare (L1707); never decreasing within a boot.
- **No fallback but failure.** Where the call fails (`clock_gettime`'s -1), on 32-bit Linux and on
  every other system the wrapper answers `None`; `mt_net::clock::continuous_micros` fails with
  `Unsupported`, the host fails the primitive, and `SystemClock class >> continuousMicros` signals
  `Error` — T46's safe direction: the lease holder then grants no lease. `QueryInterruptTime`
  cannot fail; an export missing would stop the executable from loading, as for every `raw-dylib`
  import. `GetTickCount64` (`kernel32`, milliseconds, sleep counted), the fallback the brief
  considered, stays undeclared: not approved, and never taken while `QueryInterruptTime` is there.
- **Within a process** `mt_net::clock::continuous_micros` answers no less than the highest reading
  it answered before (one `fetch_max`), so the primitive never decreases inside a process even
  should the system's clock step back; across processes the system's own monotonicity holds.
- **The rows.** `mt_net::PRIMITIVES` names `clockContinuousMicros`, an external effect, not
  suspending (`Operation::ContinuousMicros`, `Outcome::ContinuousMicros`,
  `SyncNet::continuous_micros`); the interpreter's row is `external`, `host_operation`, beside
  `clockMonotonicMillis` in alphabetical order (the indices after it move; images are build
  artefacts), forbidden inside a transaction — the effect gate signals `TransactionEffectError`
  before it runs — and a guard in Level 0's speculative attempts, as the monotonic clock's row is;
  `mt-tx`'s registry counts 309 entries (diagnostic 42, forbidden 97, transactional 170). The host
  answers a `SmallInteger`. `mt-net` depends on `mt-platform` on every platform, its manifest's one
  line (no cycle: `mt-platform` depends on nothing internal), and holds no `unsafe`; `Cargo.lock`
  is unchanged.
- **`unsafe`.** The slice adds two blocks, both in `clock.rs`, one per arm — the call with a
  `timespec`, the call with a `u64`, each on the caller's frame and lent for the call alone —,
  each with its `// SAFETY:` comment; `code_region.rs`'s five are J1a's (ADR-036's notes).
- **The class side.** `SystemClock class >> continuousMicros` in Web-Server, its class comment and
  the package's; `corpus/Web-Server/PRIMITIVES.md`'s row, which also says now that the monotonic
  clock stops while the machine sleeps on macOS and Linux.
- **Tests.** `mt-platform`'s unit tests (a `timespec` and an interrupt time as microseconds, a
  negative or out-of-range field refused) and `tests/clock.rs`: 100 000 readings that never go
  back, and 40 ms of sleep advancing it by at least 40 ms less a tick; its pace against
  `Instant`'s over 200 ms, each reading bracketed by two of `Instant`'s, within a tick and 0.1 %; a
  second process — the test binary started again — reading between two readings of the first,
  which a clock of the process's own could not; on macOS and Linux its zero point the boot, within
  2 s of the wall clock less `kern.boottime`, or of `/proc/uptime`'s first field. `mt-net`: the
  clock's own test, `effect.rs`'s and `pool.rs`' tables, `sync_net.rs`'s
  `the_continuous_clock_advances_through_the_pool` (synchronous and submitted); the host's pool
  test reads it too. Web-Server's `SystemClockTest`: two readings that never go back; across 30 ms
  of the monotonic clock, busy-waited (the reference executor's sleep is virtual), an advance of
  at least 13 ms and at most the outer brackets' time and a tick — microseconds, neither
  milliseconds nor nanoseconds.
- **Sleep itself is not tested**: no test may suspend the machine. The manual check, for the
  administrator, with the slice's binary and an image built from its corpus:
  1. `date +%s; manytalk run --image <image> --eval 'SystemClock continuousMicros'`: the seconds
     D1, the answer A.
  2. `pmset sleepnow` (Linux: `systemctl suspend`; Windows: Start, Power, Sleep); leave the
     machine asleep for at least two minutes, then wake it.
  3. The first step again: D2 and B.
  4. Passed when (B − A) / 1 000 000 is within 2 s of D2 − D1, the time asleep included; failed
     when it falls short by about the time asleep. On macOS B / 1 000 000 is also within 2 s of
     `date +%s` less the `sec` of `sysctl -n kern.boottime`.

  The contrast with the monotonic clock, in one process: `manytalk run --image <image> --eval '|
  c m | c := SystemClock continuousMicros. m := SystemClock monotonicMillis. SystemClock
  sleepMillis: 180000. Array with: (SystemClock continuousMicros - c) // 1000 with: SystemClock
  monotonicMillis - m'`, the machine asleep for a minute or more of those three: on macOS and
  Linux the first number exceeds the second by about the time asleep (and the scheduler's sleep
  ends as much later, since it counts on `Instant`).
- **Run on Linux and Windows** (2026-12-03, by the integrator, after the slice's own checks).
  The slice could not compile the Linux arm for Linux: the release machine has no Linux target,
  and installing one is the administrator's to approve. It type-checked and linted it
  (`clippy-driver -D warnings`) in a copy of the module with the `cfg`s of macOS and Linux
  swapped, and that copy, run on macOS, answered `None` for clock 7 — the failure path; the
  Windows arm it linted for both Windows targets, never linked nor ran. Both have run since:
  - *The administrator's Linux machine* (x86-64, rustc 1.99.1; 00:37, at d95fb647, whose Linux
    arm 9266fdb9 leaves unchanged): `mt-platform`'s `tests/clock.rs` 4 passed and its unit tests
    of the clock 2, `mt-net`'s clock tests 2 and `tests/sync_net.rs` 13; clippy clean;
    `SystemClockTest` 2 passed under the reference executor and `--parallel` (127 workers).
  - *The administrator's Windows machine* (x86-64, `x86_64-pc-windows-msvc`, rustc 1.99.1, on
    main's 3b1c0109). At d95fb647 the binaries that call the clock — `mt-platform`'s
    `tests/clock.rs`, `mt-net`'s unit tests and `tests/sync_net.rs` — and `manytalk.exe` failed
    to load with `STATUS_ENTRYPOINT_NOT_FOUND` (0xc0000139), while `mt-platform`'s unit tests of
    the clock and clippy passed: `kernel32.dll` exports neither `QueryInterruptTime` nor the two
    `*Precise` functions, hence 9266fdb9 (**The DLL**, above). At 9266fdb9 (02:07 to 02:08):
    `tests/clock.rs` 3 passed (the zero point's test is for macOS and Linux), the unit tests of
    the clock 2, `mt-net`'s clock tests 2 and `tests/sync_net.rs` 13; clippy (`-D warnings`)
    clean; the release build's `manytalk --version` answered, the image built, `SystemClockTest`
    2 passed under the reference executor (seed 1) and `--parallel` (63 workers); and
    `tools/pe_imports.py` lists `api-ms-win-core-realtime-l1-1-1.dll` among `manytalk.exe`'s
    imports.

  Sleep itself stays untested on all three systems (above).
- **Checks** (targeted, D137; 2026-12-02 23:55 to 2026-12-03 00:30): rustfmt; `cargo test` for
  `mt-platform` (51: 47 unit tests and `tests/clock.rs`' 4, that binary also 30 times over),
  `mt-net` (62), `mt-tx` (9), `mt-interp` (every binary: 242 passed, and `jit`'s
  `the_jit_answers_as_the_interpreter` failing as on the base, where it compares an oop's address,
  already reported to main) and `manytalk` (every binary: 390 passed, 2 ignored as before;
  `run`'s `the_session_counts_its_copy_threads_up_at_its_start` failed once under the suite's
  load — the count-up under `--heap-limit 32M` read `#budget` where it expects `#memory` — and
  passed alone; nothing of the slice is on its path); `-p mt-syntax --test corpus_syntax`; clippy
  (`--all-targets`, `-D warnings`) for the five crates natively, for `x86_64-pc-windows-msvc` and
  with `--all-features` for `aarch64-pc-windows-msvc`, and rustdoc (`-D warnings`) natively and
  for `x86_64-pc-windows-msvc`; the Linux arm in its swapped copy (above); the image built (0
  errors, 0 warnings) and `manytalk lint corpus` at 0; Web-Server's 119 tests with the release
  binary under the reference executor, `--parallel`, `--level0` and `--level0=broad`, and
  `SystemClockTest` over seeds 1..30 under both executors; the manual check's two expressions
  under `manytalk run`, the machine awake (the second with a sleep of 1 s: `#(1001 1001)`);
  `docs_check` and `cli_doc_check` — all green.

## Notes of milestone TM4 (Phase 0a complete; 2026-12-02 to 2026-12-04)

TM4 claims Phase 0a under the port's profile MT-P0-1, with the two differences T38 states: the
trust layer's part of 0a comes with TM7, and `CodeControl` with resident code in a step of its
own. Its gate, §7.2 and §7.3 for 0a, is met as the conformance report
(`tessera/docs/conformance-0a.md`) says what was tested: the slices 4a to 4g above built the
ledger of elapsed time, full checkpoints and compaction, retirement, session lifetime and
compaction to markers with dispositions, the bounds with the turn's work bound, and fencing
mechanism 3 with the identity authority as a process of its own; the history format reached its
version 2, and the checker written apart (T27) accepts the history of each of the 77 simulated
group cases and of both gate runs across processes. Under the hood TM4 brought H3 in two parts
(a step limit inside a transaction, then its key, pause and charge) and H13 (a clock that counts
through the machine's sleep). In the project it brought the profile and the port's edition MT-1
(`profile.md`, `edition.md`), the report, the page `modelling.md` and the plugin's skill
`modelling`. The project's 400 tests are green from the files: 373 pass and 27 skip under the
reference executor, whose virtual clock the real-time loop tests skip, and 399 pass and 1 skips
under the parallel one. The milestone closes with one full `scripts/check.sh` on its close-out
tree.

- **Moved, by name.** Restoration (the procedure, `S_fence`, reconciliation) goes to a milestone
  of its own after TM7 (T44); a session's close carried between processes, and a simulated case's
  `tearDown` that stops its world, stay open (the roadmap's "Left open by TM3 and TM4").
- **Found by the checker written apart** and fixed: a status lookup refused for storage answered
  `Unavailable` where §1.4 rule 5 asks for `OutcomeUnknown` (4g, above).
- **The administrator's answer on §2.4 L1036** (2026-12-04). Its "reads" meant every logged
  read, and a retry lookup is one. But a retry lookup belongs to an identified mutating request,
  so where its observation cannot be logged, §1.4 rule 5 asks for `OutcomeUnknown(id)`: "the
  necessary authoritative lookup cannot be completed". And L773 says `Unavailable` "is not a
  substitute for `OutcomeUnknown` on an identified mutating request". The same holds for a
  mutating retry that a lookup's observation would answer. Two smaller gaps came with it: "or
  equivalent" leaves a strict read's response undefined, and a refused write has no named reason,
  where every other refusal §2.5 allows has a name and a condition (§2.5 L1109 lets §2.4's
  refusals conform "while the budget is in fact full" without naming them). The home already
  answered so (the storage-class test asserts the retry since this answer). The text's revision
  is the administrator's; the port names the two meanwhile `Unavailable(resourceExhausted)` and
  `NotAdmitted(ResourceExhausted)`, and follows the revised names when the text comes.
- **Proposed** for the administrator and still open: TM3's two (`run --data-dir`'s lock, and
  files opened without following a link).
- **Decisions** taken within TM4: the branch's T37 to T47.

## Implementation notes of slice tessera-hood-datalock (H5, one process per data directory; T48; 2026-12-04)

The administrator's decision **T48** (2026-12-04 04:34), on TM3's two proposals: `run
--data-dir` locks its directory, so that one process holds one voter's state; opening the
directory's files without following a link goes to TM7, the security layer, where the threat
model for files is looked at again. Two processes over one directory could each vote in one term,
one voter counted twice toward a majority, and would write over each other's log (§2.1); until
now only `deploying.md` said not to.

- **The lock** (`manytalk::host::lock_data_directory`, called by `run` after
  `data_directory` and before the image is built or loaded). The lock file is
  `.manytalk+lock` in the directory, made when missing and opened for reading and writing (Windows
  locks no file opened for append alone), then locked without waiting by std's `File::try_lock`
  (stable since 1.89; the workspace's toolchain is 1.99): `flock(LOCK_EX | LOCK_NB)` on Unix,
  Linux and macOS alike, `LockFileEx(LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY)` on
  Windows, as std documents. No `unsafe`, no dependency, no amendment of ADR-007. `run` keeps the
  file until it returns; the operating system releases the lock when the process ends, however
  it ends, so a node killed and restarted over its directory takes it again with nothing to
  clean up, and the harness's restarts, which wait for the killed process, are unchanged. A
  directory another process holds is `--data-dir <dir>: in use by another process` (exit 1);
  a lock file that is a link or no file, and a file system that cannot lock, are errors too.
  The lock is on the file, not its path: a second process naming the directory by another path is
  refused as well.
- **The file and the image.** `+` is no character of the image's data paths (`[A-Za-z0-9._-]`),
  so the image cannot name the file — read, replace or delete it, which on Unix would let a
  second process lock a new file — and `dataList` leaves it out, as it leaves out every name the
  rules refuse; a node's store sees the directory as before. On Windows the lock is mandatory,
  and nothing reads the file. The empty file stays after the process.
- **Where it holds.** Between processes on one machine's local file systems. `flock` on a network
  file system is the server's to honour (Linux emulates it with byte-range locks on NFS), so the
  pages say to keep data directories on local disks. A forked child would share the lock; `run`
  forks none, and std opens files close-on-exec.
- **Tests.** `host::tests::a_data_directory_is_granted_by_run_and_by_test_alone`: two handles in
  one process conflict, as across processes, a closed one gives the lock back, the name is no data
  name, and on Unix a link at the lock file's place is refused.
  `tests/run.rs::a_data_directory_is_held_by_one_process_at_a_time`: a `run` holding the
  directory, a second `run` refused by the directory's path and by another path to it, the holder
  killed, the next `run` taking the directory and listing it empty. The existing data directory
  test's listings show the file left out. Both tests use nothing platform-specific but the link
  case, so that they run unchanged on Linux and Windows.
- **On Linux and Windows** (2026-12-04 04:5x, run by the main session on the administrator's two
  machines from a bundle of the slice, rustc 1.99.1, x86-64): both tests pass on each, and the
  three runs repeated by hand give the same — the second `run` exits 1 with `in use by another
  process`, and after the holder's `kill -9` the third takes the directory. On Windows the message
  named the directory canonical, in its verbatim form (`\\?\C:\…`); it now names the directory
  as it was given, as `data_directory`'s errors do.

## Implementation notes of slice tessera-hood-readset (H14, the read set of an attempt; 2026-12-06 04:00 to 05:30)

TESSERA v1.6 §1.3 (L582) makes a turn's dependency set each published object of the turn's own
home that it read, tested or stored into, counted once and charged 32 bytes toward the transition
bound; Appendix A bounds it at 10,000 objects. The port knew what a turn stored into (H2) but not
what it read: the runtime keeps no read set of actor-owned storage (the profile's difference 4).
The administrator decided on 2026-12-05 (the v1.6 port impact, item 2) to keep a read set of the
own home's objects only, which the home maps to its published objects as it maps
`writtenObjects`. Built on the slice's branch from `TESSERA` a961776d in main's areas
(mt-authority, mt-process, mt-interp, mt-tx, Kernel-Transactions), so it stays on the branch until
the merge (T4, T29). Main reviewed the ADR-019 text (B.3, C.1, C.2, a new C.12, M, O) before the
build had gone far, found the design sound and asked for three changes, all made: C.12 says that
compiled `InAttempt` code exists in both backends (main's WS-J3b2 compiles it on x86-64 too and
removes `mt_jit::COMPILES_IN_ATTEMPT`); C.12's lifetime says the recording flag is the attempt's,
not a layer's; and the JIT test counts the `InAttempt` entries, which stop at `recordReads`.

- **The surface** is the session's proposal: `Transaction recordReads` (row
  `transactionRecordReads`) and `Transaction readObjects` (row `transactionReadObjects`), process
  state and transactional, in `writtenObjects`' category. `recordReads` is idempotent and answers
  nil; only the attempt's end ends recording, so a turn's application code cannot hide its reads.
  It answers through `Step::ModeSwitch` the first time, which is what lets compiled code go (the
  JIT below). `readObjects` is a snapshot in the order of first reads, allocated as
  `writtenObjects`' Array is, so reading the answer records nothing.
- **The hook.** The barrier already makes every owned load itself, so the hook sits there:
  `AccessMode::read_owned(heap, tag, oop)`, a default method that does nothing and is
  `#[inline(always)]`, called in the `Admit::Owned` arms of `read_slot`, `read_byte`, `read_word`
  and `read_bytes`, and in `resolve_object_in` for a whole-object read admitted as owned on the
  fast path or the slow one (the owner's, a lease's, a range's verdict) — the choke point of the
  primitives' bulk reads (`shallowCopy`, `asReadOnlyCopy`, a graph a primitive authorizes, the
  byte primitives). `Plain` and the speculative mode keep the default, so ordinary execution's
  code is unchanged. A primitive that reads an object after authorizing a write of it calls
  `read_owned_trusted`; one does: `byteBufferReplaceFrom` copying within its receiver.
- **What the attempt records.** `AttemptAccess::read_owned` tests the record's presence and its
  flag — two predictable branches where the brief allowed one: the flag lives in the record, and
  the mode reaches the record through an `Option` — and goes out of line to `record_owned_read`:
  the last-object filter, then tag 1 (completed values and read-only identity objects, immutable
  storage: C.9; staged objects of other homes are such values, and `asReadOnlyCopy`'s answer is
  one), tag 0 and `Attempt::owns` pass without an entry (and set the filter), and anything else is
  recorded. Broader Level 0's chain mode returns at once (`CHAIN`, a constant). The home marks its
  frozen objects immutable in its own table only, so its published objects stay ordinary owned
  storage, recorded when read.
- **The record** (`mt_process::OwnedReads`, `Attempt::owned_reads`): the objects in first-read
  order, a chain per identity hash and a map from the hash to the chain's head (one multiplication
  as the hasher, std only). Identity hashes never change for an object outside the value branch,
  and a value's completion inside an attempt meets only the attempt's own construction storage,
  which is never recorded; so a moving collection leaves the index valid, and `trace` visits the
  objects and forgets `last`, the one address kept. A layer's end forgets `last` too, since it may
  lie in a discarded chunk. Growth by `try_reserve`; a failure answers `Conflict::Exhausted`
  through the barrier's fault, which ends the attempt as F.6's witness exhaustion does.
- **The catalogue of reads the barrier does not see** (ADR-019 C.12): an object's header (class,
  size, format, identity hash, read-only bit) — its shape, fixed for a home's object across turns
  that run in transactions, since no `become:` exists and `basicResize:` and code modification are
  refused inside an attempt; `==` and `identityHash`; the interpreter's own reads of activations
  and code (Contexts and outer temporaries, closures, methods, literals: `rt_slot`); sealed
  bindings and `var` bindings; trusted reads after a write authorization (`byteBufferReplaceFrom`'s
  self-copy told; the `StringBuilder` append's reads of its builder, which it writes, so
  `writtenObjects` lists it); compiled code's inline loads and family members' reads, which do not
  happen while recording. A "test" in §1.3's sense that is a class test or an identity test is
  therefore not recorded; a test that reads a slot is.
- **The JIT.** A recording attempt runs interpreted: `Interpreter::run_in_attempt` asks the
  record's flag before choosing compiled `InAttempt` code. Giving compiled code the hook would have
  changed both backends' code generation in main's JIT for one branch's use; only recording
  attempts pay. The test removes the fallback by hand once: compiled code's inline loads then left
  the forty objects out (`SubscriptOutOfBounds` in the test's check), so it guards the property.
- **Families and Level 0.** While recording, `collectionRun` and `reductionRun` refuse with
  `TransactionEffectError` before effect, as under a step limit, and `recordReads` inside a member
  is refused: a member's record is handed in to its family, not to the parent's owned reads, and a
  hand-in would order the members' first reads by their interleaving. A turn's evaluation runs
  under a step limit, which refuses families already. Restricted Level 0 speculates outside
  transactions only, the rows being guards there; broader Level 0's chain record is no
  transaction's, so the rows do nothing there.
- **Tests.** Rust: `mt-authority`'s barrier test (every owned read told to the mode with its tag,
  writes and region-0 reads not, a refusal the read's fault, `Plain` unchanged); `mt-process`'s
  three (dedup under a shared hash, a trace that moves the objects, a layer's end and a retry);
  `mt-interp/tests/transactions.rs`'s four (exactly the owned objects read, under collector stress
  too; collections every third allocation between the reads and 20,000 objects; a retry starts
  without recording and an abort drops the record; the same answers and the family refusal under
  four workers); `tests/jit.rs`'s (four attempts, the `InAttempt` entries equal and at most a
  handful for 300 and 3,000 iterations after `recordReads`, above a hundred for the control);
  `tests/executor.rs`'s (the bodies, without `mt-tx`'s rows); `mt-tx`'s counts (315 rows, 176
  transactional). Corpus: `Kernel-Tests/TransactionReadObjectsTest` (18 tests) with the fixtures
  `TransactionReadObjectsFixture` (an actor's turn, instance variables) and
  `TransactionReadObjectsWords` (a word object).
- **Checks** (targeted, D137; no full check): `cargo fmt --check`; clippy (`--all-targets`, `-D
  warnings`) for the four crates natively, for `x86_64-pc-windows-msvc` and with `--all-features`
  for `aarch64-pc-windows-msvc`; rustdoc (`-D warnings`) natively and for
  `x86_64-pc-windows-msvc`; the tests of `mt-authority`, `mt-process`, `mt-tx` and `mt-interp`
  (every test binary); `-p mt-syntax --test corpus_syntax`; the image built (0 errors, 0
  warnings) and `manytalk lint corpus` at 0; `TransactionReadObjectsTest` (18) under the
  reference executor, `--parallel`, `--level0` and `--level0=broad`, and every kernel test class
  matching `Transaction` (318 tests) under those and `--workers 2`; `docs_check` — all green.
- **Left to the session:** the home's use (`TesseraHome`, its turns' dependency set) and
  `tessera/docs/profile.md`'s difference 4.
- **The home's use** (slice 5q, 2026-12-06). A turn's evaluation runs after `Transaction
  recordReads`, inside its step limit, and the home takes `readObjects` as soon as the evaluation
  returns, so its own work after it (encoding, publication) is not read on the turn's account.
  The home maps the reads and `writtenObjects` to its published objects as it maps writes, an
  object's private storage to its owner (`TesseraHome dependenciesOf:written:`), keeps those of
  its own home, and orders them by OID; objects staged from other homes are shared values and
  never owned reads. A flag test (§1.1.3's `isDeeplyImmutable`) reads nothing of its object, which
  the home answers from its table, so the home notes each object of its own that a turn tests
  (`TesseraTurn tested`); the checker written apart found the gap in an exported history.
  Recording costs nothing measurable: the shop's turns take the same steps under the reference
  executor and `--parallel` with and without it, and a turn that reads 10,000
  published objects takes about 0.56 s in the image, its set's checksums and ordering included.
  The cost the bound's case meets is publication's (about 0.8 ms an object), not the read set's,
  so the case scales the bound, the configuration's `dependencySet` (`withDependencySet:`), to
  100 objects, as gate runs scale `k` and the queue.
- **The history format's version 5** (slice 5q). Version 4's layout for every shape; a
  `mutationCompletion` carries `dependencies`; an observation of publication is typed
  `publicationObservation`, which versions 3 and 4 write as `strictObservation`. The checker reads
  it from its own slice (T27), from the specification and the format alone.

## Implementation notes of TM5 (Phase 0b's staging, several homes; from 2026-12-04)

TM5's design round (2026-12-04 07:00 to 07:55): the session read §1.2, §2.3, §2.5, §6.2, §7.1,
§7.2's staging cases, §7.8 and Appendix A, beside an agent's requirements extract and an agent's
survey of the tree.

**Decided by the administrator (2026-12-04, about 07:55):**

- **T49, the scope.** TM5 builds the staging half of Phase 0b (L2058) on the open stub suite,
  TS-0. The trust half (enrollment, renewal, key rotation, the rises of the floor and the floor
  statements after the first, revocation, re-attestation, and relayed signed statements of
  staging) stays in TM7, where H8 brings real signatures. A rise of the floor comes in TM5 as
  the stub suite refusing a signer from a point on, which is how §7.8 models it (L2817). TM5
  claims "Phase 0b's staging", never "Phase 0b".
- **T50, several groups.** The simulated world hosts several groups over the same three nodes,
  with a static directory from home to group and a transport between groups. The cases that
  need a silent or loaded other group run with a second group (finding 1 below), and the
  conformance report and MT-P0-1 state that as a gate configuration beyond P0-default-22's one
  group.
- **T51, the cache.** The optional cache of verified objects and facts (§1.2 rule 8, L504) is
  built, within the 12 MiB of staging memory beside the places, evictable when no attempt holds
  an entry, and dropped on a rise of the floor; §7.2's cache variants run. (The session had
  recommended leaving it out.)
- **T52, across processes.** One run: two homes of one group on three node processes, one
  staging a declared read from the other. Several groups across processes wait.

**Findings against the text** (for the administrator; not acted on):

1. **One group, and cases that need two.** P0-default-22 has one group of three voters (L3316)
   and up to 64 homes (L3317), and Phase 0b adds "more than one home in the group" (L2058). In
   one group every home has the same leader, which is a replica, and so a supplier, of every
   home. Yet §7.2 declares objects "whose only suppliers are a group that does not answer"
   (L2263, L2267), §1.2 has a home whose leader cannot be reached while the staging home's can
   (L450), and §7.8 loads "the home of an object" while "another home" stages (L2833). None of
   these can happen within one group. The port runs them with a second group (T50).
2. **`NotYetPublished` on an observation: 0b or Phase 3?** Row L2128 assigns "`NotYetPublished`
   on an observation of publication" to Phase 3; L2058 and row L2110 put observations of
   publication in 0b, and the one-timeline cases L2279–2319 need them. The port reads 0b.
   *Answered* by the administrator on 2026-12-05, in the seventeenth draft of v1.5: the step
   follows from what the observation is about. An object of the turn's own home needs none, the
   home answering from its own state (0a); an object of another home of the same timeline, or an
   OID no home holds, rests on an observation of publication or a lookup at the identity
   authority (0b, as L2058, row L2110, the §7.2 cases and §7.8's staging model have it); an
   object of a fork the turn's timeline has not yet imported belongs to Phase 3. Row L2128 is
   narrowed to that last case; its condition, an edition whose staged facts carry their position
   of publication, edition 16 already meets (`publishedAt`). No rule, value or encoding changes,
   and the port's reading stands. The repository then held the fourteenth draft; the seventeenth
   came with v1.6 (below).
3. **The dependency set and staged reads.** The transition charge counts 32 bytes for each
   object of the turn's dependency set (L580, L3333); whether a staged object of another home
   that the turn reads belongs to it is not said. The port keeps no read set (difference 4):
   its dependency set is what the entry records, staged objects are not recorded, and they are
   not charged.
4. **`CrossHomeTransaction`'s home.** L346 and L2379 say the rejection identifies the mutable
   object and its home; REJ reason 3's detail is a qualified reference alone (A1 L279). The port
   encodes what A1 says.
5. **Which revision a `NotYetPublished` or `ObjectGone` of the turn's own home names**: "the
   position of the read" (L452, L2239) or "the revision at which the turn is recorded" (L456).
   They can differ after a change of leader (L238, L2240, L2281). Since 0a the port names the
   applied revision that the evaluation read (`TesseraHome>>unpublished:`).
6. **No entry type for an observation of publication** (L912, L923; OBS has kinds 1 and 2, A1
   L288), and L968 makes it no compared record: the port's history format gains a record of its
   own (OBP `[77, homeId, revision]`, slice 5e1).
7. **"At most twice"** (L449) leaves out the further waits after a floor refusal that L446 and
   L962 count. Wording only.
8. Collected members appear in cases of a step in which deletion is disabled (L2312, L2313,
   L2316; L3370, L471). The port skips those parts and says so. Where the behaviour is the same,
   a replica that lags the member's publication stands in for it (slice 5e6: L2312, and L2316 but
   its repeat); L2313's first part has no such stand-in, since a supplier at the answer's revision
   holds the member, and is not run.
   *Answered* by the administrator on 2026-12-05, in the eighteenth draft of v1.5: the parts that
   need a collected member go to the deletion gate (§7.5), and what the port runs in 0b becomes
   what the text asks of 0b. L2312 is written with the lagging replica as its stand-in, the
   member being reached through another home's closure, so that rule 5's floor does not bind its
   first fetch; one assertion is added: once an answer shows the member published, its fetch names
   the answer's revision. L2313's repeat under a rise of the floor becomes the 0b case, "A second
   wait in the same pass", with its counterexample. L2316's repeat loses the collection and is a
   0b repeat: at most one wait at the identity authority and one at `B`. Rule 6's other direction
   (L471) is §7.5's "Fit after the collection". The port runs L2312's assertion and L2316's
   repeat next (slice 5k).
9. **An idle home and two observations in a row.** L966 makes the next state-dependent entry an
   observation "unless the preceding one was", and L967 bounds observations to one for every two
   such entries. A home whose last entry was an observation, that holds a request and has nothing
   else to admit, would make no entry and never answer. The port commits a NoOp then, and only
   then, so that the next entry can be the observation (slice 5e1); the text does not say whether
   that is meant, or whether a second observation may follow when nothing else waits.
   *Answered* by the administrator on 2026-12-05, in the nineteenth draft of v1.5: the gap is
   real, and the NoOp is not what is meant. The alternation is about fair access to the slot,
   and with nothing else waiting there is nothing to be fair to. §2.3 now has the observation go
   first unless the preceding entry was an observation and other work waits for the slot, a
   ready attempt or a transition of the home's own control work (retirement, session control);
   with nothing else waiting an observation follows an observation directly, so that the NoOp is
   an entry the rule does not allow. The bound of one observation for every two entries holds
   while other work waits; at an idle home each observation answers the requests that arrived
   during the one before. An observation is still at most the second state-dependent entry after
   its request (the first at an idle home), and a ready attempt waits behind at most one (§2.5,
   claim 2). §7.2 asserts the thousand-key count with `B`'s queue kept full and adds a case of a
   request to an idle `B` just after it began an observation; §7.8 adds the variant that waits
   for another entry. The port dropped the NoOp in slice 5l (2026-12-06; `TesseraHome
   serveNext`, the case L2306 added), and the oracle's check that no observation follows
   another, and the staging model, are revised apart (T27).
10. **A lookup when the OID names its home.** §1.2 rule 5 looks an OID up at the authority where
    neither the cache of range reservation records nor the home's state holds a range for it, and
    §7.2 L2287–L2293 reserve a range to a home after a lookup found it in none. Here an OID's key
    names its home (B.4), and the authority reserves a home's ranges only under its key, so an OID
    can only ever be published by the home its key names. The port's cache is the directory: a
    lookup is made only for a key that names no home the directory places and not the turn's own
    home (slice 5e4a). An OID of a placed home outside its ranges is decided by that home's
    observation, `NotYetPublished` naming it, which is true there; one of the own home's key is
    decided by the own state at the slot, so L2291 ("own state first") holds with no lookup; and
    L2293's second variant (a range reserved to `B` that neither the cache nor the state holds,
    `B` placed) has no form while the cache is the live directory.
    *Answered* by the administrator on 2026-12-05, with no change to the text: an OID's bits
    cannot replace the lookup. An OID names no home (edition 16 encodes it as an opaque string;
    §1.1.2: "the range reservation record resolves any OID to its home"), the port's layout is its
    own convention, and a declared OID's bits are what a caller sent (§6.3). The leader looks an
    OID up at the identity authority whenever neither its cache of range reservation records nor
    its home's own state holds a reservation containing it, whatever the bits say. Routing by bits
    records a different rejection for a range no home holds (`NotYetPublished` naming `B` and its
    revision, where rule 5 names the turn's own home and the revision the turn is recorded at),
    sheds a key forever where the bits name a home that does not exist, and would send a fork's
    object to its parent's home. What the port may save: a reservation is never withdrawn, moved or
    given out again (§1.1.1), so a cached record of any age routes an OID without a lookup; only
    the fact that an OID lies in no reserved range needs a fresh one. The port's directory stands
    in for a cache it does not keep, so an OID of a placed home outside its reservations, and one
    of the own home's key outside its own, are decided without the lookup they need. Slice 5m
    keeps a cache of reservation records and routes by it.
    *Done* in slice 5m (2026-12-06; `TesseraHome rangeOf:`): a leader routes a declared OID by the
    ranges its home's state holds, then by the deployment's records of every home's first
    reservation (the static directory records them with each home's group, `TesseraDirectory
    rangeOf:`; a node's loop holds them from the deployment's facts), then by the ranges its
    lookups' answers named (`TesseraRangeCache`, the record of each answer kept with it), and looks
    the OID up where none holds it, its own key outside its own ranges included. A lookup's answer
    carries the record `{ home. low. high }` (`TesseraAuthority rangeOfOid:`, the authority's wire
    too). An answer naming the turn's own home stages the OID as one in no range: at the slot the
    home's state decides it if it then holds the range (L456), and nothing is fetched from the own
    home. The rejection for an OID in no range names the revision of the state the evaluation
    read, as finding 5 settled, where the port had named the revision the turn is recorded at.
    In its second part a rise of the floor drops every cached range whose answer's credential it
    refuses (`TesseraRangeCache dropRefusedBy:`; a record the port answered has no answer and is
    kept); each attempt looks up again every OID of such a range that it fetches, awaits, holds an
    observation's answer for or had a lookup place, gives up its place for the wait as for a
    dropped answer, and keeps an observation's answer for the OID only where the new lookup names
    the home that gave it (`TesseraStaging dropAnswersRefusedBy:ranges:at:`, L465, L2294). Early
    shedding and probes look only at objects whose range the leader holds (`TesseraHome
    knownFetchHomesOf:`, L493); Phase 0 has no forks, so L498's exemption has no case.
11. **Fact charges past the bound** (rule 6, L469–L470). Only a supplier's statement of a size
    establishes that a binding does not fit, yet a fact charge can pass the bound as well: a
    closure that fills the bound to within less than a charge, beside a declared OID under which
    nothing is published, does not fit, and once the closure is staged no size statement can show
    it, so every attempt ends `UnstagedDependency` and none is refused. Found by the staging model,
    which takes such a charge as the report.
    *Done* in slice 5n (2026-12-06; `TesseraHome endIfPastBound:`): a staging that has counted past
    the bound, a fact's charge included, ends `NotAdmitted(LimitExceeded(stagedBytes))` before it
    fetches more (`TesseraStaging hasCountedPastBound`), whether the fact or the last size came
    first (L2229: `TesseraFetchWindowTest`, a closure that reaches a member of a third home, so
    that B's answer can arrive before the closure is staged). The staging model needs no change.
12. **"What the bound has left"** (rule 6, L471). With several fetches out whose limits together
    never exceed the bound, fit is independent of the order of replies only if a fetch's limit is
    the bound less what is counted, not also less the other fetches' limits, for the decision that
    a root does not fit. The port refuses on what the bound has left less what is counted (5e5c),
    and the staging model reads it so.
13. **A cached entry as evidence of size** (rules 6 and 8; L461, 'Staging keeps no statement').
    Whether a cached member's record establishes that it does not fit is not said. The port does
    not let it: a cached member that does not fit is fetched again, so `LimitExceeded` rests on a
    live statement and a silent supplier gives `UnstagedDependency`, as without a cache (5f). The
    staging model lets the record count. Both keep L2826, the outcome independent of the cache,
    under the same supplier behaviour.
14. **L2831 needs claim 1's premise.** "A key whose own supplier answers must commit" fails where
    silent keys that keep retrying take every queue position the healthy key needs: it is refused
    `QueueFull` on every attempt, as claim 1 (L2841) allows. The staging model found it as a
    progress counterexample (four keys, three positions); the case should state the premise.
    *Answered* by the administrator on 2026-12-05: the twenty-first draft of v1.5 takes the fix,
    the case stating that the load stays within the queue's positions. The staging model already
    runs the case under that premise; nothing of the port changes.
15. **A rise of the floor after a lookup that named a home** (L2827; rule 5). "Dropped and asked
    for again" would leave a fetch already sent to that home without its ground. The port drops
    every refused answer, a lookup's that named a home too, gives up the place and with it every
    fetch on its way, and looks the OID up again (5e4b); the staging model keeps a lookup's
    mapping across a rise and drops only the answers that decide.
16. **L2838's "one evaluation" for a query.** L2838 promises one staging and one evaluation for one
    query delivered twice "in every order". That holds only where the attempt relies on no fact that
    nothing is published, as in §7.2 L2346, whose objects are published: a second delivery that
    arrives after a request whose answer found X unpublished needs a second attempt (§6.2; L2840).
    The case should say so. Found by the query model.
17. **"And so decides whether the binding fits"** (§6.2). It can be read as a condition. The query
    model, like the port (5h2), takes every fact that nothing is published under a read declaration
    as relied on, since the leader cannot know what X's closure would have been; so with a constant
    query and a small X, a joined delivery that arrived after the request waits for a second
    attempt, which answers the same constant. The text could say "always".
18. **"Answered" in L2840.** Taken literally, "no delivery ... may be answered from an attempt that
    relied on" such a fact covers refusals too, yet §6.2 answers every member of a group with a
    refusal such as `UnstagedDependency` at the deadline. The model, like the port, reads "answered
    with a result or a failure", as §6.2's wording and §2.3's "Neither is an answer" suggest; L2840
    could say so.
19. **"An attempt that relied on an answer"** (§1.2 rule 5, 'Nothing else serves', last sentence)
    would include an answer that showed X published. §6.2 counts only facts that nothing was
    published; the model and the port follow §6.2. The rule could say "an answer that found nothing
    published".

**TESSERA v1.6 (2026-12-05).** The administrator's revisions of v1.5, its fifteenth to twenty-fourth
drafts, answer every finding of this record still open, and v1.6, which replaces them in the
repository, states the same rules once, with a history by topic in place of the notes of drafts: the
fifteenth draft TM5's 1 (a failing home under one group, made at its replicas), the sixteenth the
responses of a full general budget (TM4's L1036), the twenty-second TM2's three (what a rebuilt
voter keeps of its term and vote; the bound on a group of waiting deliveries and `QueueFull` past
it), the twenty-third TM4's (leases scaled in gate runs; a status names its answer, and
`RetiredRequest` takes its disposition from the retirement evidence; the certification of one
session in 0a; the outbox and exhaustion tests' steps; the window of a session's disposition), and
the twenty-fourth TM5's 3 to 7, 11 to 13 and 15 to 19 (the dependency set: the own home's published
objects that the turn read, tested or stored into; the home of a `CrossHomeTransaction` from the
range record; the revision of the state the evaluation read; the entry type
`PublicationObservation`; fit on what staging counted, facts included; a cached size at the bound; a
refused lookup's range dropped and looked up again; the query cases' premises and words). The
twentieth adds premises to early shedding: an attempt is shed only on account of an object whose
range the leader holds. v1.6 is committed unedited; edition 16's files and `P0-default-22` are
unchanged. What it asks of the port comes in slices 5k to 5q (ROADMAP, 'Left open by TM5'), the
dependency set with a hood item for a read set (H14, built; the home's use in slice 5q, profile
version 3). The
line numbers of this record and of the port, which cited v1.5's fourteenth draft, cite v1.6: each
was mapped to the line that holds the same paragraph, the fourteenth draft's words where the text
changed (findings quote them).

**TESSERA v1.6, its second draft (2026-12-15).** The administrator's revision of v1.6 answers the
six findings of the TESSERA session's TM6 design note: §7.6's cases for the outbox lifecycle are
0c's, beside §7.3's (L2119), and §7.6 sets them apart from restoration's (L2671, L2675); a home's
session-retirement records are defined as its closures not yet compacted, its markers, its retired
ranges with the horizon and its certified coverage, records of dispositions apart (L882); the
sessions open at a home and at the authority are bounded, with the refusal
`LimitExceeded(openSessions)` (L627, L823, L1104; the case 'Open sessions at their bounds', L2555);
the outbox quota refuses an attempt only after its evaluation (L532, L1033, L1090), as the port
does; a compaction whose run is empty records nothing (L857, L2550, L2846); and the drain test
asserts its item 3 over a span its report states, of at least three `T_retire` and two certification
intervals (L2510). No other rule, response, record or encoding changes; edition 16's files are
unchanged. The draft is committed unedited, and the line numbers of this record and of the port were
mapped to it (2,221 references in 104 files). The bound on open sessions at a home is §1.4's and so
0a's (L2112), like the coverage of one session (L2113): parts of 0a the port builds in TM6, which
the conformance report of 0a states.

**TESSERA v1.6, its third draft (2026-12-17).** The administrator's revision answers the nine
findings of slice 6l's models (ADR-T01's 6l note): §6.4.1 states the compaction of an outbox
item, only once the journal has acknowledged its resolution (L1629), that an item enters
`UnresolvedDelivery` from `Registered` too (L1627), and what a home does with an item the journal
does not know: it does not register it again, and an item not yet resolved goes to
`UnresolvedDelivery` (L1631); §6.4.2 makes an attempt
that the journal shows authorized and the home has not recorded an `UnresolvedDelivery` at a
recipient without idempotency, a leader not resuming it as its own (L1649), and §7.8 lists that as a
broken variant (L2874); §2.4's backlog isolation reads "resolved" (L1031); the delay of a session in
a range runs from the closure that first closed it (L868, L2547, L2549); the time within which
condition 4 is met refers to §1.5's statement with the rate bound and the tick interval (L2850,
L3358); step 10's count runs again from the request whatever the answer (L2550); the journal's
assumption names its dispatch and reconciliation state (L2815); and L2882 names the authority as
the party that never closes. No other rule, response, record or encoding changes. The draft is
committed unedited, and the port's line numbers were mapped to it (3,745 references in 143 files).

**TESSERA v1.6, its fourth draft (2026-12-18).** The administrator's revision answers the five
findings of slice 6n (ADR-T01's 6n note). §6.4.1 L1627: no attempt is authorized for an item until
its home has committed `Registered`, a change batched with none that follows an authorization, so an
item its home holds `Pending` has had no attempt. L1631: once a lookup finds the registration lost,
the leader sends no attempt under an authorization of it and reports those it holds to
reconciliation (§6.4.4); reconciliation may authorize a new registration where the recipient's
idempotency makes a repeated attempt safe, or where it proves that no attempt under the lost
registration was dispatched and none can still be, an attempt a leader or a worker holds unsent and
one in flight among them, which what the recipient holds does not prove; without either the item
stays quarantined; a `Resolved` item whose resolution the journal has not acknowledged is compacted
on reconciliation's evidence, and a leader that holds the acknowledgement already compacts it under
L1629. L2537's new leader has a tick for the first entry of its term, as readiness allows (§2.1),
and the text says that a leader that commits another entry first cannot tell the two ledgers apart
and runs the case as it does and again with a leader made to tick first, as the port does. §7.8
lists two broken variants more: a new registration at a recipient without idempotency on a finding
of what the recipient holds and what is in flight alone (L2875), and an attempt authorized for an
item its home still holds `Pending` (L2881). No other rule, response, record or encoding changes.
The draft is committed unedited, and the port's line numbers were mapped to it (323 references in 42
files: those from L2875 on move by two lines).

**TESSERA v1.6, its fifth draft (2026-12-18, noon).** The administrator's revision answers findings
6 to 9 of the 6n note. §6.4.2 L1649 states once what reconciliation must establish before a further
attempt at a recipient without idempotency: that no attempt authorized for the item made an order,
and that none can still be dispatched or arrive, none a leader or a worker holds unsent and none in
flight; what the recipient holds shows the first and not the second. §6.4.1 L1631 points to that
rule, which after a loss covers also the attempts the journal no longer shows, the leader's report
among the finding, a deposed leader's worker left to the deployment's statement; an attempt an
earlier reconciliation answered stays answered. A new paragraph (L1633) says what a new
registration is: the key's complete association, each item's state as reconciliation found it,
resolved, quarantined or open to one further attempt, the journal authorizing nothing for an item
it shows resolved or quarantined; reconciliation makes one where an item is open to a further
attempt and MAY make one to give the journal back its record of the key. §1.5 L882 has a new leader
ask for certification once its term begins, ready or not, and become ready only to commit what a
certification closes, as the port does since slice 6n; and §7.3's 'Leaders that do not stay'
(L2525) asserts that each new leader asks when its term begins. No value or encoding changes; edition
16's files are unchanged. The draft is committed unedited, and the port's line numbers were mapped
to it (2,706 references in 122 files: those from L1633 on move by two lines).

**TESSERA v1.6, its sixth draft (2026-12-18, 13:19).** The administrator's revision answers findings
10 to 12 of the 6n note, in five lines changed in place (L154, L1627, L1631, L1633, L1649), so no
line number moves. §6.4.2 L1649 says that the journal does not show either whether an attempt can
still be dispatched or arrive, and that the deployment states how its reconciliation establishes it,
a deposed leader's worker among them, before a loss as after one; §6.4.1 L1631 keeps only what a
loss adds, the attempts the journal no longer shows and the leader's report. L1627: reconciliation
records what it decides at the journal and the home learns it there by lookup, as it learns any
outcome; a later reconciliation may resolve an item an earlier one left quarantined, or open it to
a further attempt, once it has the evidence the earlier one lacked. L1633: after a loss
reconciliation records its decisions in a new registration, made once it resolves an item of the
key or opens one, and later decisions for the key go into it (the fifth draft's MAY is gone); a
`Resolved` item the journal had not acknowledged before the loss is compacted once the journal
acknowledges it in the new registration, in place of the fifth draft's compaction on evidence
reconciliation gives. No value or encoding changes; edition 16's files are unchanged. The draft is
committed unedited.

**TESSERA v1.6, its seventh draft (2026-12-23).** The administrator's revision answers the two
questions of slice 6o (findings 13 and 14), in three lines changed in place (L154, L1631, L1649)
and two added to §7.8's list of what a model must break (L2876, L2877), so the lines after them
moved by two. §6.4.2 (now L1651): an attempt that a leader holds unsent when its item enters
`UnresolvedDelivery` is not sent, and the leader reports it to reconciliation, with a loss or
without one; and a resolution stating that no order was made needs the finding that a further
attempt needs, none held unsent and none in flight, where one that rests on an order found needs
none. §6.4.1 L1631 follows: after a loss the leader reports what it holds "as for any item that
enters that state", never sends it, and a further attempt comes under a new registration. No value
or encoding changes; edition 16's files are unchanged. The draft is committed unedited.

**TESSERA v1.6, its eighth draft (2026-12-23, 12:07).** The administrator's revision answers the
three findings against the seventh (15 to 17 of slice 6o's note). §6.4.2 has a paragraph of its own
(L1651) for an item in `UnresolvedDelivery` at either kind of recipient, since a journal that loses
its registration leaves one at a recipient with idempotency too: an attempt that a leader holds
unsent is never sent, the leader gives it up and reports it, with no "until reconciliation answers
it"; and a resolution stating that no order was made needs the finding there as well, "idempotency
prevents a second order, not the first". §6.4.1 L1631: a resolution that an earlier reconciliation
made stands, reconciliation records it again in the new registration, and it keeps a record of its
own decisions apart from the journal. §7.8 names both kinds of recipient at L2876, has L2877 without
its last clause, and gains L2878, an item resolved as not ordered and opened to a further attempt
after a loss. The lines from the old L1650 on move by two, those from the old L2876 by three. No
value or encoding changes; edition 16's files are unchanged. The draft is committed unedited.

**TESSERA v1.6, its ninth draft (2026-12-23, 12:42).** The administrator's revision answers the two
findings against the eighth (18 and 19), in three lines changed in place (L154, L1631, L1633) and
two added to §7.8's list (L2879, L2880), so the lines after them move by two. L1633: after a loss
reconciliation makes the new registration also when it records an earlier resolution again. L1631:
what stays answered is an attempt that an earlier reconciliation's *finding* covered; one let stand
on the recipient's idempotency alone can still arrive, is not answered, and a later finding covers
it, as it covers the attempts of every registration that was lost; reconciliation's own record is
of its findings and resolutions. The model must break both omissions. No value or encoding changes;
edition 16's files are unchanged. The draft is committed unedited.

**TESSERA v1.6, its tenth draft (2026-12-24), with edition 17 and `P0-default-23`.** The administrator
agreed with the 19 findings of TM7 and changed the text for each. The draft and edition 17 are committed
unedited, under the hashes that Appendix A.1 names; edition 17's files take the place of edition 16's.
Three vectors differ, `TS-CHCTX-01` and `-02` in the profile's name and `TS-CHPROOF-01`; the port sent
those bytes already. References to lines are mapped to the draft.

- *Edition 17.* The initiator's proof names its own credential alone, the responder's names both (finding
  4, R9.4). A first enrollment is refused over every key that the issuer has certified before (5, R9.5).
  A floor carries on every retired suite (2, R9.3). A machine stores the order with its new key (11,
  R9.6).
- *The floor.* A revocation that a later statement omits is judged only where the epoch stands (1, L1846);
  the period runs from the last advance, the floor rises before the next one, and three epochs stand at
  most (7, L1846, L1593); a machine in reach is one with a channel, or with one that ended less than an
  opening deadline ago (19, L1848).
- *Enrollment.* The configuration that gives the issuer's address gives its machine's identity (6, L1862);
  the issuer keeps the digest of every key that it certified (9, L1864); a machine is provisioned again
  only once no credential of it stands (8, L1892); a lost master secret is answered by a *new secret*,
  which keeps the certified key (10, L1866); a machine SHOULD enroll where the issuer refuses its
  channel (13, L1868); a request that a network held back is the third cause of the mark (12, L1910).
- *Channels and names.* A credential record and a verification record keep the suite (3, L1977, L461); at
  most 1 MiB unsent for a peer that does not read, and 10 s until its channel may be closed (14, L1983);
  an identity with its roles in 4 KiB and a deployment's identity in 256 bytes (15, L3348); a statement
  that comes directly may still be asked for its signature (16, L3156).
- *A session rate for each caller* at the authority (17, L824), and *a leader that no majority answers
  steps down* (18, L899).

Open in §0.5: whether a revocation carries its epoch, and whether the profile fixes the session rate and
the time to step down. What the port still lacked is slice 7o's.

**TESSERA v1.6, its eleventh draft (2026-12-25).** The administrator agreed with the ten findings that
TM7 had against the tenth (20 to 29) and changed the text for each, in thirteen places; two paragraphs
are new (L3089, L3231), so the lines after them move by one and by two. No value, encoding or edition
changes: edition 17 and `P0-default-23` stand, whose row for credentials is reworded. The draft is
committed unedited, with the references to lines mapped to it.

- *A forced rise waits an opening deadline at most* (20, L1848): a machine in reach that has not asked by
  then counts as one out of reach, and enrolls again by itself (L3089).
- *A new secret for a record without a certified key* (25 and 27, L1866): what the machine is given says
  whether its record holds one. Where it holds none the machine discards the key pair that it has and
  makes one for its first enrollment, and the record keeps the window that its last provisioning opened.
- *Renewing while a rotation waits* (28, L1929): a machine MAY, over its old key, and keeps both key pairs
  and the order. The case after a period keeps the machine away from the issuer for longer (L3116).
- *An unused order* outlives an exclusion and a provisioning again (26, L1927); *the issuer's own machine*
  is given nothing with a new secret (29, L1866).
- *The responder's check of the `null`* in an initiator's proof is §6.5.4's now (23, L1971). Edition 17's
  R9.4 lacks it, which A.1 records as a known gap (L3386); the next edition adds it.
- *What the names' bounds count* (24, L3348): a deployment's identity its own bytes; the deployment and
  the issuer keep both bounds, and a side that reads a credential checks the opening bound alone.
- *Wording*: "a certified key" (22, L1597); the broken variant of a floor out of pace is two, with one
  consequence each (21, L3230, L3231).

The port did as the text says now in all of these but one: a machine provisioned again that had made its
key pair and not enrolled kept that pair on a new secret (slice 7r).

**TESSERA v1.6, its twelfth draft (2026-12-25).** The administrator agreed with the six findings against the
eleventh (30 to 35), three of which the model of machine trust had found, and changed the text for each, in
seven places; one case is new (L3090), so the lines after it move by one. No value, encoding or edition
changes. The draft is committed unedited, with the references to lines mapped to it.

- *A machine whose rotation waits SHOULD renew over its old key* (33, L1929, L1866), where the eleventh draft
  had MAY. It then holds a credential at the newest epoch, and a forced rise waits for no one. Without it two
  rotations that each need the rise wait each for the other's machine, and at the deadline one machine is
  refused although it asked. §7.10 has the case (L3090).
- *From when the rise waits* (34, L1848): from the revocation, or from the first request of a key rotation.
- *Wording*: how a machine that was passed comes back (30, L3089); no enrollments of machines in reach that
  asked (31, L3093); every other machine goes on renewing (32, L3116); up to three credentials listed by a
  rotation after an early advance (35, L1949).

The port did all of this. The case of two rotations at a full list came with the draft (slice 7r).

**TESSERA v1.6, its thirteenth draft (2026-12-26), with edition 18 and `P0-default-24`.** The administrator
agreed with the two findings that the review before the merge had against the twelfth (36 and 37). The draft
and edition 18 are committed unedited, under the hashes that Appendix A.1 names; edition 18's files take the
place of edition 17's. Four vectors are new, `TCE-15`, `TCE-16`, `TCE-BAD-11` and `TCE-BAD-12`, and two
differ, `TS-CHCTX-01` and `-02` in the profile's name. References to lines are mapped to the draft.

- *The bounds of the encoding* (36, R1; §1.3, L578): arrays and maps nest at most 4,096 deep, and a bignum has
  at most 512 bytes. A binding past them is malformed; a turn whose result, an object that it would write or
  an instruction would pass them ends with `LimitExceeded(nesting)`. New cases: L2195, L3077, and the broken
  variant L3221.
- *When a rebuilt voter votes again* (37, §2.1, L904): once it holds its leader's log as far as that reached at
  some moment after the rebuild; it stands for election no earlier. §7.3 has the case (L2499).
- *The responder's check of the `null`* in an initiator's proof is in R9.4 (23); A.1 records no gap any more.

The voter's rule is the port's since the review of 2026-12-25, and so are both bounds in its decoder. What it
lacked is in the last notes below ('the thirteenth draft').

**TESSERA v1.6, its fourteenth draft (2026-12-26, 19:07).** The administrator agreed with the three findings that
taking in the thirteenth had brought. Four lines of the text differ, none moves, and edition 18, its files and
`P0-default-24` stand.

- *What a record can hold* (38; §1.3, L578, and §7.2's case, L2195): a value passes the bounds of the encoding where
  its own encoding does, or where a record of A.1 that holds it would. So a binding, a result and a rejection nest at
  most 4,095 levels by themselves, an instruction 4,093, an object version and a query 4,096. Where an
  implementation's own entries or messages hold such a record, they hold its canonical bytes, or otherwise keep
  within the bounds.
- *One name for both bounds* (39, L578): `LimitExceeded(nesting)`, as the port has it.
- *The broken variant* (40, §7.10, L3221) exhausts the machine's stack, or holds the machine up while it follows the
  nesting to its end.

**What the port decides itself:**

- **Batches stay off** in the implementation (`maxBatch = 1`; optional for Phase 0 conformance,
  L2095, L2123). The batch reruns of §7.2 and §7.8 run in the model, as in TM4.
- **A supplier is a replica of the object's group,** reached through one message path whether it
  is the stager's own replica of that home or another machine's. The stager prefers its own
  replica and falls back to the others, so that a lagging replica and a fetch's least revision
  (L447) are exercised within one group too.
- **Staged objects are decoded into read-only copies for the turn,** held per attempt apart from
  the home table, which takes no other home's OID. Inside the turn a reference to a staged OID
  materializes as that copy, one form per OID (D's rule), and every other reference to another
  home's object as a stand-in that answers from what staging found (§1.2 rule 7). A write into a
  staged copy is an `ImmutabilityViolation` at commit, found in the write set (H2).
- **Deadlines, probes and the timing of observations** use the log port's `wakeAfter:token:`:
  simulated ticks in the world, the monotonic clock in a node.
- **C.4's second actor.** Since TM2 the attempt queue is an object inside the home's actor, not
  an actor of its own; TM5 keeps it so and gives it the places and each attempt's state.
- **No hood change is foreseen.** One that appears becomes a slice of its own.

**The slices,** in order (the ROADMAP lists what each brings): 5a several homes in one group,
with the history format's version 3 and its checker; 5b declared reads and tests within one
group; 5c several groups; 5d the deadline, places, silence, probes and early shedding; 5e
observations of publication and lookups; 5f the cache; 5g a rise of the floor; 5h strict
queries with declared dependencies; 5i the run across processes; then the close-out with
MT-P0-1's version 2 and a conformance report for 0b's staging. §7.8's staging model is written
beside them, apart from the implementation (T27's rule).

**Slice 5a1, a checkpoint per home (2026-12-04).** A voter's store keeps the latest full
checkpoint of each home of its group instead of one: `TesseraMemoryStore` by home, and
`TesseraFileStore` as a file per home, `checkpoints/<the home's canonical encoding in hex>`,
replaced atomically and verified as before (TM4's one file `checkpoint` is no longer read; none
was deployed). The log is compacted only through a cut that the copy of every home of the group
covers (`coveredCut`, the least of their cuts), so that the group's log keeps whatever one of
its homes still needs (L1015); `homes:` tells a store its group's homes, and a store never told
them takes the homes whose copies it holds, which for one home is TM4's rule. InstallSnapshot
carries every copy the leader holds, through the least of their cuts, or the leader's base for
a home of which it holds none (`snapshotCut`); the follower takes them together, and a copy of
its own that covers less than the cut goes. The peer wire's answer to an append carries a list
of copies, `{ home. cut. C }` each, and a snapshot a list of `{ home. cut. C. content }`; one
frame still carries a snapshot, so that a group's copies together are at most a frame's payload
(16 MiB). `holders` names a node once for each copy it holds, so that a home picks its own out
of the list as before, and a stored copy is asked for by home (`storedCheckpointOf:`). With one
home nothing a run shows changes. A crash inside an install after the base is written and
before a copy that covers less is deleted leaves that copy before the base, and the store stops
on open: safe, and rebuilt from its peers.

**The simulated store checks a record once (slice 5a1).** `TesseraMemoryStore` checks an entry,
its term and vote, and its record of eligibility the first time it hands one back, and not again
while it stays the same (`verifiedEntries` by index, `verifiedVote`, `verifiedEligibility`), as
`TesseraFileStore` already holds its term and vote, verified on open and written since. Its
records are immutable values that change only through its own methods, the fault injection among
them, so a damaged record is another value, which the next read checks: what a test observes is
unchanged. A check at every read had made the checksums most of a simulated run's steps (in the
image `termAt:` took 1,363 steps, the term and vote 969, a heartbeat round of three voters
21,700; now 178, 93 and 8,200). `manytalk test`'s reference executor counts every process's
steps against a test's budget of `session::STEP_BUDGET`, the world's actors' too, and
`TesseraRetirementTest >> testNothingRetiresWhileNoCheckpointQualifies` (180 simulated seconds,
27,203 events, about 179 million steps of the world's turns in the image) had run out of it once
this slice added a few steps to each answer to an append; its world's turns now take about 128
million, and the project's tests 66 s under the reference executor where they took 85 s. Two
waits that would have spent none of the budget were tried and dropped: a child task polling in
the test's place spends as much, and a wait that sleeps on the reference executor's virtual
clock wakes only when nothing else can run, never while a home polls in its turn, as homes do
between runs.

**Slice 5a2, several homes in the simulated world (2026-12-04).** `TesseraWorld` hosts every
home opened in its group. `openHome:replyTo:` opens one more each time, and a home open already
is answered `#alreadyOpen`. It keeps the configuration by home (`configurations`, and
`homeOrder` for the order homes opened), spawns the home's replica on every voter that is up,
and tells every store the group's homes (`homes:`); a voter's boot spawns a replica of each
home. A replica is named by the key `{ node. home }`, a read-only Array, which hashes by
content: the replica actors, their waiting proposals, their inboxes and the baton are kept by
it, and every event for a replica names it. A voter's own events (`#net`, `#timer`,
`#validate`, the leases') keep naming the voter, and a suspension puts off both kinds by the
voter. A voter's commit tells each of its replicas to apply, its election tells each, its loss
of leadership answers each one's waiting proposal `#lost`, and its crash ends all of them; a
crash point met in one replica crashes the voter. `TesseraWorldAddress` gains the home, and
`TesseraWorldLogPort` names its replica in every call. The world's selectors that name no home
mean the home opened first, so that the cases of TM2 to TM4 run unchanged: with one home the
world draws nothing more and schedules the same events. A form that names the home stands
beside each (`invoke:operation:node:home:at:replyTo:`, `homeOf:home:`, `checkpoint:home:at:`).
The inclusion lag is measured per home: an inclusion record ends the wait of its own home's
completions only. The history stays the first home's until the format's version 3 (slice 5a4).

The two-home cases found a gap in 5a1's compaction. A store dropped its prefix only when every
home's copy covered the inclusion record's cut; once two homes checkpoint at different times,
the later home's record lies past the earlier home's copy, and the log was never compacted
again. A home's inclusion record now compacts through the least of its cut and the other
homes' copies (`compactThrough:home:by:`, in both stores), provided the store's own copy of that
home covers the cut, as TM4 required of its one home. With one home this is the rule as before;
with several it is the ROADMAP's "lowest cut of its homes". A node process still
runs one home until the run across processes (slice 5i), so its loop keeps `compactThrough:by:`.

**Slice 5a3, a home's creation and the directory (2026-12-04).** §1.1.2 creates a home in three
steps: the identity authority issues its `homeId`, the directory records its group and placement
generation 1, and the group commits its creation. The authority already issued IDs (AHOM),
reserved ranges per home and answered `homeOfOid:` for any of them. The slice adds the
directory: `TesseraDirectory`, Phase 0's static directory (Appendix A: fixed placement, at most
64 homes, `TesseraProfile homesBound`), which records a home once, in its group, at generation 1,
and refuses a home recorded already or past the bound (`TesseraDirectoryRefused`). The world
keeps one and records a home in it before the home's replicas exist; it answers `#otherGroup`
for a configuration of another group (one group until slice 5c) and `#refused` for a home the
directory refuses. A group case makes each home's configuration from the authority's facts of
it (`factsOfHome:`), as a node does (`newHomeConfiguration`); for the first home that is, field
for field, the configuration `setUp` built by hand. The third step is not yet the spec's: the
home's open commits its root as an `Installation` entry, where §2.1 types `HomeCreate` as a
`PlacementControl` transition. The history format and the checker key on that type, so it is
retyped with the format's version 3 (slice 5a4).

**Slice 5a4, the history format's version 3 (2026-12-04).** A history of several homes needs
what version 2 left to its header: the home. Version 3 (`tessera/docs/history-format.md`) lists
the group's homes in its header in the order they opened, each with the operation specification
its root runs, its initial state and its first reservations; the rest of the profile holds for
every home. Every invocation names the home its delivery is addressed to, and the entries are the
group's log, every home's in one index sequence, each with its home and its home's revision. A
binding and a query carry edition 16's `declared` (BIND's and QUERY's last element, §1.2 rule 2),
which slice 5b fills: `[{"mode": "read" | "test", "ref", "timeline"}, ...]`, a version
reference's read with its `revision`. The home's creation is retyped: the home's open committed
its root as an `Installation`, which §2.1 lists among a move's transitions, where it types
`HomeCreate` as `PlacementControl`. The log's entry now has that type, and version 3 writes it as
`placementControl` with the record `{"control": "homeCreate", "root", "published"}`; versions 1
and 2 still write the record as `installation`, whatever type the log gives it, so the process
gate's histories, version 2, read as before. `TesseraHistoryWriter` writes version 3 when told
(`version: 3`); the world's `historyLines` writes it for a run of several homes and version 2 for
one, and the world's history notes each invocation's home as its seventh element. The checker's
reading of version 3 and its oracle per home are written apart (T27), from the format and the
specification alone.

**Slice 5b, declared dependencies within one group: its split (2026-12-04).** Staging (§1.2 rules
3 to 8) comes in four steps, each a commit: 5b1 the declarations in the façade; 5b2 the supplier,
a replica that answers a fetch with a closure bundle or a statement of size and flag, under a
statement of type 14 through the trust seam; 5b3 staging at the leader, with the attempt's
state in the queue (waiting for one of the staging places, staging, ready), the slot to the
earliest ready attempt (§2.5 claim 2), rule 4's verification, the staged-byte bound and the
deadline; 5b4 the evaluation on what was staged, with `UndeclaredRead` and
`CrossHomeTransaction`. Within one group a supplier is a replica of another home of the group,
the voter's own preferred. An OID under which nothing is published needs an observation of
publication (slice 5e) to decide anything; until then such a declaration stays unstaged.

**Slice 5b1, declarations in the façade (2026-12-04).** `Tessera
atomicOn:reading:testing:requestId:do:` and `atomicOn:reading:testing:requestId:send:withArguments:`
(with a raw `attemptOn:` form) build the binding's declared dependencies from stand-ins or
qualified references (`declaredReading:testing:`, over `TesseraRecords declared:`, which orders
them and refuses an object named twice). The home already admitted a declaration of its own home
and refused every other with `NotAdmitted(UnstagedDependency)` (`refusalOfBinding:`); that stays
so until 5b3, now with a test. The declarations count in the transition charge as TM1 made them
(the dependency charge, edition 16 R5.5).

**Slice 5b2, the supplier (2026-12-04).** A replica answers a stager's fetch `{ rootOid. limit.
leastRevision }` from its applied committed prefix, leader or follower (`TesseraHome
answerFetch:`), with a `TesseraBundle`, a value: `#declined` where the OID is not of its home or
its revision is below the least one; `#nothingPublished` at its revision, which has no signed form
(R9.3) and decides nothing; otherwise edition 16's items of a statement of type 14 in ascending
order of OID — `[2, oid, publishedAt]` for a mutable root, no byte sent; `[3, oid, publishedAt,
size]` for an immutable root that does not fit, or a fetch of limit zero; else the closure bundle,
the root and then breadth-first what it reaches (`TesseraObjectVersions referencesOf:`, named
fields in the order of their identifiers' bytes, then indexed values), each `[1, oid,
publishedAt, H(TCE(OBJ))]` with its OBJ bytes as a member and counted at its size plus the fact
charge (`TesseraProfile factCharge`, 256), until the closure is complete or the next object
would pass the limit. Every referenced OID not sent is listed as omitted: another home's object
always, and from the first object that does not fit on, the rest. `completed` holds where the
root and its whole closure were sent. `publishedAt` is new applied state: the home table records
the revision of the entry that first installed each OID (`notePublished:at:`; never moved, since
§1.1.3 allows no in-place conversion), and the checkpoint content carries it as **CKC position
25**, `[[oid, revision], ...]` in OID order (`publications`); a content of 24 positions, written
before, dates every object to its cut's revision, the latest it can have been published at. The
statement (`TesseraBundle signedBy:group:suite:`) has subject `[timeline, home, group]`, fence
`[5, revision]` and body `[count, H(TCE(items))]`, TS-STMT-03's form, and verifies through
`TesseraStatement verifiedWith:signer:floor:roleKind:` for a credential with the role `[1,
group]`. The machine signs, not the replica: in the simulated world a fetch is a delivery
(`fetch:node:home:at:replyTo:`) that the replica answers at once outside its queue, as a stale
read; the world signs an answer with objects on its way back with the voter's machine credential
(`supplierCredentialOf:home:`, issued as the authority issues one at initialization, of the
authority credential's deployment, lineage and epoch, under TS-0), for its group, number 1 while
a world runs one group (`groupNumber`); and the history, which records what callers send and
receive, notes nothing of a fetch (`note:of:`). Not yet: a bundle's member that references
another home's object, which a turn publishes only once that object's flag is staged (§1.1.3 for
a declared receiver; slice 5b4), and the omission of members of the stager's own home, which
rule 5 allows.

**Slice 5b3a, staging at the leader (2026-12-04).** 5b3 comes in two commits: 5b3a the stager,
5b3b the staged-byte bound made scalable for the gates, with its refusal tested, and the staging
deadline. An attempt in progress whose binding declares objects of other homes, or a read of an
object of its own home whose closure reaches one, forms its waiting group with a
`TesseraStaging`, leader memory that is neither logged nor checkpointed (rule 8). The group waits
at its position for one of the profile's four staging places (`TesseraProfile stagingPlaces`),
given in the order of positions (`TesseraAttemptQueue placesFor:`), and the queue serves the
ready group with the earliest position (`next`; §2.5 claim 2), a group that stages nothing being
ready at once. The stager makes one fetch at a time: a read with what the staged-byte bound has
left as its limit, so that the limits never sum past the bound, a test with a limit of zero
(*amended 2026-12-05 by slice 5e5c:* up to the fetch window of 16 at once, a read naming a share of
what the bound has left less the limits of the fetches on their way). A
fetch goes through the log port (`fetch:home:token:`): in the world to the replica of the fetched
object's home on the stager's own voter, as a delivery, its answer coming back as an event
(`#fetched`, `worldFetched:token:`); TM1's one-replica log and a node's process answer
`#unsupported`, which ends the staging unstaged, until staging crosses processes (T52). A reply
whose token no staging awaits is discarded unread. Rule 4's verification
(`verifiedBundle:staging:fetch:`): the answer carries the signed credential of the machine that
signed it, a new field of `TesseraBundle`, verified on arrival as rule 5 says a credential is;
the statement verifies for it under the leader's floor with the role `[1, group]`, the group the
static directory places the OID's home in (`groupOf:`); its subject, body, lineage, timeline and
position match the answer; every item was published at or before the position; the members are
exactly the items sent, each in its digest and flagged deeply immutable, and every reference out
of a member leads to a member, a staged object, an object of the stager's home or a listed
omission. Members are staged at their size plus the fact charge, a mutable object as its fact
and an object declared for testing as its size and flag, each with the statement's verification
record; omissions of other homes are fetched in turn, and those of the stager's own home walked
in its applied state for what they reach. A verified size of what a read covers ends the attempt
`NotAdmitted(LimitExceeded(stagedBytes))`; an answer that fails verification, declines or finds
nothing published ends it `NotAdmitted(UnstagedDependency)`, the latter until the observations
of publication (slice 5e). Step 3 at the slot walks the declared closure again, through the
applied state and the staged members, and refuses `UnstagedDependency` where a member of another
home is not staged (`refusalOfBinding:staging:`). A replica that stops leading redirects every
group, staging or ready. Until 5b4 lets a turn read what was staged, a turn whose evaluation
reaches a declared object of another home is refused `NotAdmitted(UnstagedDependency)`
(`isDeclaredForeign:binding:`), so that it is never recorded as an `UndeclaredRead` that its own
declaration contradicts.

**Slice 5b3b, the bound and the deadline (2026-12-04).** The staged-byte bound, the number of
staging places and the staging deadline move into the home's configuration
(`TesseraHomeConfiguration withStagedBytes:places:deadline:`, from the profile's 1 MiB, 4 places
and 10 seconds; `TesseraProfile stagingDeadlineMicros`), so that a gate run scales them and
reports what it used, as it does the queue and the outbox quota. A refusal for the bound now
follows rule 6 exactly: `LimitExceeded(stagedBytes)` only where the verified size of an object a
read covers, not yet staged, passes with the fact charge what the bound has left; a size that
would have fitted ends the attempt as an unstaged dependency, since only such a statement
establishes that a binding does not fit. The deadline is a wake of the leader's replica
(`wakeAfter:token:` with `{ #staging. pass }`, on the simulated voter's time), asked for when a
staging takes its place and is still fetching. Each pass is numbered by a token of the queue,
which the staging keeps as its place (`TesseraStaging takePlace:`), so that the wake of a pass
that has gone — its group served, redirected, or an earlier attempt of its key — finds nothing
(`TesseraAttemptQueue stagingOfPass:`). At the deadline a staging still fetching ends
`NotAdmitted(UnstagedDependency)`: its outstanding fetches are abandoned with it, a late reply
finds no staging that awaits its token and is discarded unread, the group is ready and answered
from the slot, and its place goes to the next position. A staging that completed keeps its place
until its evaluation ends, as rule 8 says; a broken variant that gave it up at the deadline is one
of §7.8's. A fetch is not abandoned and made again before the deadline, which rule 6 allows and
does not require. The world gains the fault of a silent supplier (`{ #silenceSupplier. node.
home }`, until `{ #answerFetches. node. home }`): every stager's fetch to that replica is lost.
On TM1's log and a node's process no staging is still fetching after it begins (their ports carry
no fetch), so no deadline is asked for there.

**Slice 5b4, a turn reads what was staged (2026-12-04).** Inside a transaction a stand-in's
forwarded message no longer signals `TesseraUndeclaredRead` at once: the router signals
`TesseraStagedRead`, a notification naming the object and the selector, and the request's
evaluation answers it from the attempt's `TesseraStaging`, which the turn now carries
(`stagedRead:in:`). A stored reference in a field of the home does the same through its
`doesNotUnderstand:` and its `isDeeplyImmutable`, so that local state can choose the object
(rule 7). The answer follows §1.1.4's table, what staging found coming before the kind of
declaration: a member of the declared closure is read from the turn's copy of its staged version;
the flag test is answered from the staged fact (`true` for a member or an immutable fact, `false`
for a mutable one, the turn going on), and so is `publishDeeplyImmutable` sent to the object (the
receiver unchanged, or `ImmutabilityViolation` for a mutable one); a read of a declared mutable
object is `Rejected(CrossHomeTransaction)` (`TesseraCrossHomeTransaction`, REJ reason 3), and a
read of anything else `Rejected(UndeclaredRead)`, a deeply immutable object declared for testing
alone among them. Both are recorded in the `TesseraTurn` before they are signalled, as an
immutability violation is, so a handler of the application cannot keep the turn from aborting —
a change from TM1, where a caught `UndeclaredRead` let the turn go on, which §1.2 rule 7 does not
allow. The send itself is performed by the sender, outside the home's handler, so that a send a
copy makes in turn reaches the handler again. The copies are made the first time a turn reaches
a staged member, all at once, by `TesseraStagedCodec`, a subclass of the object codec that fills
copies of its own in two passes from the staged versions, resolving a reference to a member as
its copy, one to the turn's own home as the resident (rule 5), and any other as a stored
reference; the work is not counted against the turn's work bound. A copy is never published: the
home's codec holds the turn's map from copies to OIDs while the turn runs (`foreign:`), encodes a
copy held in a field as its object's stored reference, leaves it out of what the turn publishes,
and answers a copy returned as the result as its object's live reference. Each copy's children
are kept when it is made, and a store into one is `Rejected(ImmutabilityViolation)` at the
commit, naming the copied object. A frozen graph takes a referent's flag from what was staged
(`freezeReferent:oid:in:`, decided as `publishDeeplyImmutable` is), which closes 5b2's note on
a member that references another home's object. The interim refusal of 5b3a
(`isDeclaredForeign:binding:`) is gone. Not yet: strict queries with declared dependencies (a
query still answers a send to another home's object `UndeclaredRead`), `deeplyImmutableCopy`
reaching a declared mutable object of another home through a stand-in, which §1.1.3 makes
`CrossHomeTransaction` and the port records as `ImmutabilityViolation`, and a dropped staging's
evidence (rule 7's last item, with the floor's rise).

**Slice 5c, several groups in the simulated world (2026-12-04; T50).** The simulated world hosts
several groups of three voters on the same three machines (`spawnSeed:groups:voters:timing:delays:`),
every machine running one voter of each group. The voters are numbered on from group to group —
group g's are 3(g − 1) + 1 to 3g —, so that every key that named a node names a voter as before:
its store, incarnation, timer and faults, and a replica's `{ node. home }`. A voter's peers are
its group's voters, its log entries carry its group's name (`'group-sim'` for the first, as every
world had, then `'group-sim-2'` and on), and it runs a replica of each home open in its group; a
home's configuration names its group, which the static directory records, and a home of a group
the world does not host is not opened. A stager's fetch travels between groups as within one, to
the replica of the fetched home's group on the stager's own machine, and is lost where that voter
is down. A machine signs with one credential, which carries a role `[1, g]` for each group whose
voter it runs, and its statement names the supplier's group, which the stager checks against the
directory's (rule 4). Two things stay the first group's. Its leases: the identity authority's
genesis names one group, its machines and its lease facts (`leaseFacts`), so a further group's
voters boot without a fence, as TM2's did — a gate configuration beyond P0-default-22's one group,
which the profile's gate runs state; leases for further groups wait for an authority that
registers them. And its log as a history sees it: the committed log, the archive of compacted
entries and the inclusion lag are the first group's, so the history of a run of several groups
covers the first group's homes. `TesseraSeveralGroupsTest`: each group elects its own leader and
runs its own homes; a staging at the second group's home reaches the first group's replicas, and
its turn reads the staged copy; with the first group down, the staging ends at its deadline as
`UnstagedDependency` while the second group goes on committing — the ground of §7.2's cases of a
group that does not answer (L2263), which 5d runs —; and a home of a group not hosted is refused.
The case met what §2.1 implies of a group restarted whole: its new leader commits nothing of the
earlier terms, and its replicas apply nothing, until it commits an entry of its own term, which a
home's leader does at the first delivery that needs its readiness. Until then its replicas
answer a fetch that nothing is published, so a staging from an idle restarted group ends
`UnstagedDependency` again; the case asserts it, and the retry after a request at the restarted
group's home commits. *Amended 2026-12-29:* where the log holds a completion, as here, the leader
commits that entry at its election and waits for no delivery (this file's last section); the case
fetches before it.

**Slice 5d1, time in staging (2026-12-04).** §7.2's cases of time and silence run on the simulated
world with two further suppliers: a slow one (`{ #slowSupplier. node. home. ticks. bytes }`), whose
answer that carries more members' bytes than the fault names arrives later than the network's delay
— an answer with no members, as a probe's is, arrives at once, as L2268's supplier that answers
every probe at once needs —, and one whose machine signs each member separately (`{ #signEach. node.
home. aBoolean }`), which rule 6's 'Evidence awaiting verification' serves one statement to a reply:
the fetch carries `#eachSigned`, and the supplier answers the root alone, the rest omitted, so that
a chain is fetched one reply after another. The stager's leader measures its places on its monotonic
timer, read through its log port (`reading`: the voter's timer in the world, the process's
continuous clock on a node, none on TM1's log): each staging notes when its attempt came to wait,
took its place and ended its fetching, and the attempt queue keeps the records of the last 64 holds
given up (`TesseraHome placeHolds`, `{ pass. queued. taken. ended. released. outcome. members }`)
and counts the replies discarded unread (`discardedReplies`); the world's fetch log gives the reply
times (`fetchLog`). `TesseraStagingTimeTest`, at the gate's deadline of one second with §7.2's times
scaled alike: a cold chain A → B → C from a supplier that signs each member and answers in 0.4 s
ends at its deadline with two members staged, `UnstagedDependency` and never
`LimitExceeded(stagedBytes)`, its place going to the next attempt in the order of the queue, and the
third reply is discarded unread (L2248–L2250, L2277); with replies of 0.2 s the same request commits
in one attempt (L2251); a supplier slower than the deadline on a large closure and quick on a small
one holds a place no longer than the deadline, and a small closure queued behind it is staged and
committed (L2274 without its probes, L2278); eight slow attempts at four places hold them for the
whole deadline, four at a time, and a key behind them is given a place within two deadlines with the
evaluations between (L2268 without probes: 1,980 ms against a bound of 2,000 ms); and keys whose
supplier never answers take places in turn, each for no longer than the deadline, under retries too,
while keys of a healthy home commit behind them (L2263–L2266). Each case writes what it measured to
the Transcript beside the deadline (L2253, L2268, L2278). One fetch of an attempt is outstanding at
a time, within the profile's fetch window of 16 (*amended 2026-12-05 by slice 5e5c:* up to 16 at
once), and a reply carries one statement, within its
evidence bound of 4 KiB. A place goes to the next attempt when the turn that held it is over, after
its entry resolved, where rule 8 lets it go when the evaluation ends; a hold's record shows the
difference as the time from its staging's end to its release. Not yet: probes and early shedding
(5d2), and the cache of L2252 (5f).

**Slice 5d2, probes and early shedding (2026-12-04).** Rule 8's probes and early shedding run at the
leader, as leader memory: `TesseraProbes`, kept by the attempt queue, never logged, checkpointed or
moved. A staging that takes its place probes each home it fetches from — a fetch of limit zero
naming the first object it declares there, through the port its fetches take, to the same supplier —
unless a probe of that home is on its way or was answered less than a deadline ago; a probe takes no
place, stages nothing and counts toward no bound. It is answered by a reply that verifies within one
staging deadline of its sending: an answer with no members whose statement verifies as a staged
answer's does (rule 4), or a statement that nothing is published under the OID, which has no signed
form and verifies by the supplier's lineage and timeline alone, as received from the supplier
itself. Any other reply is discarded unread. A probe fails at the end of that deadline, a wake asked
for before the staging's own, so that, due at the same time, the probe's failure comes first. A
failure sends the next probe of that home while an attempt that declares an object of it is queued
(rule 8's 'When'), or one was shed for it while the probe was on its way, which rule 8 allows ('It
MAY send probes at other times'): probes follow one another while attempts for a silent home keep
coming, and once it answers, the probe on its way fails within a deadline and the next is answered,
so shedding ends within one deadline of the recovery and the time of that probe. Before places are
given, every attempt waiting for one is shed — `NotAdmitted(UnstagedDependency)`, without a place or
an evaluation, answered from the slot as any attempt whose staging ended — where the leader's own
last probe of a home it fetches from failed, was sent in its current term, failed no longer than a
deadline ago, and none was answered since. Nothing else is evidence: not a staging that ended at its
deadline, not a probe of an earlier term, not what another machine reports, which nothing in the
port carries. No cache stages anything yet (rule 8's third condition, slice 5f), and Phase 0 has no
forks (rule 5's exemption). A group whose staging ended before it took a place no longer waits for
one (`needsPlace` of `TesseraWaitingGroup`). `TesseraProbeTest`, at the gate's deadline of one
second, on helpers moved up into `TesseraStagingCase`: eight silent keys at four places and a queue
of nine take the places until the first probe fails, the four that wait are shed then, and a key of
a healthy home behind them is given a place within a deadline of the first silent staging, with the
evaluations ahead of it (L2267, L2270: 1,000 ms, against a bound of the deadline and the evaluations
ahead); retries of the silent keys are each shed at once while the probes follow one another (ten
attempts shed in all, five probes of the silent home, each failing); a supplier that recovers
between two probes sees shedding end within a deadline, and a key after it commits (L2271); a new
leader, after the first crashed, holds no evidence and sheds nothing before its own probe has failed
(L2272); and a probe of an OID under which nothing is published is answered every time, nothing shed
(L2275). The slow suppliers of `TesseraStagingTimeTest` answer every probe at once: no probe of them
fails and nothing is shed (L2268, L2274), and its silent keys, retried more than a deadline after
the last failure, take places again in their turn (L2266). `TesseraStagingTest`'s silent supplier:
the attempt that waits behind the silent staging is now shed when the probe fails, and its retry,
once the supplier answers the next probe, commits. `testOnlyWhatVerifiesAnswersAProbe` of
`TesseraSupplierTest`: a statement that nothing is published of another lineage, timeline or home, a
declined fetch, or an answer whose statement does not verify answers no probe. Not yet: observations
of publication (L2269, 5e), the cache (L2252, L2273, 5f), a probe under protected mode (L2276, TM6).

**Slice 5e1, the observation of publication at the object's home (2026-12-04).** The home an OID
belongs to answers other homes' requests for observations of publication (§2.3). A request
(`TesseraObservationRequest`: the requester's home, the timeline, the OIDs) takes no queue position
and is never `QueueFull`: the leader keeps the latest of each requester
(`TesseraPublicationRequests`, leader memory kept by the attempt queue, which becomes version 5),
drops an earlier one unanswered, since its requester sends another only once the first one's channel
has closed, and a follower, or a replica that loses the lead, answers it with a redirect. When the
leader gives the slot to its next entry and holds a request, that entry is an observation unless the
preceding one was: one entry, OBP `[77, homeId, revision]`, the port's own record (finding 6), log
type `strictObservation`, answers every request held, from every home, each OID published,
unpublished or spent as the state at that revision shows, read once the entry is applied, since
whether an OID is spent depends on the term of the entry applied last (§1.1.1). The answer
(`TesseraObservationAnswer`) carries the home, its lineage, timeline and revision, and the answering
machine's credential, which the world attaches on the way as it signs a supplier's statement. The
entries that take the slot, TRN, OBV, NOP, SCL and OBP, are counted as every replica applies them
(`slotEntries`, `lastWasPublication`, the last taken as an observation after a restore from a copy,
which knows nothing of the entry before its cut); ticks and the other control entries are not, nor
are other homes' entries (L966). Where the last slot entry was an observation, a request is held and
nothing else is ready, a NoOp takes the slot first (finding 9). The history format's version 3
writes OBP as `{"observation": "publication"}`, and the checker, written apart, reads it and refuses
two in a row. `TesseraPublicationTest` delivers requests from stand-in requesters to a group of
three: published, unpublished and, after a change of leader, spent answers at the observation's
revision (L2280, L2281 at the object's home); a request that arrives while a publishing evaluation
holds the slot is answered after that evaluation's entry, the object published (L2282); two requests
received during one evaluation share one observation, and a later one on an idle home finds a NoOp
before its observation; among six ready attempts and three requests no observation comes more than
two entries after its request's receipt and no two follow each other; the latest request of a home
replaces its earlier; a follower redirects. Not yet: the requester's side, the wait and the decision
(5e2), parking at the deadline, giving way on a full queue and a session closed during a wait (5e3),
lookups at the identity authority (5e4), the cases under load (5e5).

**Slice 5e2, attempts that await an observation, and the decision (2026-12-04).** A supplier's reply
that nothing is published under a declared OID no longer ends the attempt: it has the staging await
the OID's home once nothing is left that it knows to fetch from there (rule 5, 'When an attempt
comes to wait'), and a staging is complete only when it awaits nothing. `TesseraStaging` (version 3)
keeps the OIDs found unpublished, the token of its first pass (`began`), and for each home the
highest revision at which an answer showed an object published, which every later fetch from that
home names as its least revision. The leader's `TesseraObservationRequester`, kept by the attempt
queue (version 6), has at most one request outstanding to each home, named by a token of the queue
so that it orders among the stagings' passes: its answer serves only the stagings whose first pass
began before it was sent, and a request is built from the stagings in the order of their positions,
whole attempts, each OID once, up to k = 254 (`TesseraProfile observationOids`: the binding bound
less 64 bytes, at 32 bytes a reference; *amended 2026-12-05 by slice 5e5b:* k is 478, at 17 bytes
a bare OID, since at 254 a binding at the binding bound could not have its OIDs named in one
request). The next request goes at once when an answer arrives or the
channel closes, if an attempt still awaits an answer the last did not give, and none on a timer. An
answer verifies when it names the home, the stager's lineage and timeline, and carries a credential
that the floor admits in the role of a replica of the home's group (role kind 1, the group the
static directory names): the answer has no signed form, and the credential stands for the secure
channel's peer. An OID shown published goes back into the staging's work; one shown unpublished or
spent is staged as the fact { #answered. code. home. revision } at one fact charge (§7.2 L2285). At
the serialization point a send to such an object, its flag test and `publishDeeplyImmutable` record
`Rejected(NotYetPublished)` or `Rejected(ObjectGone)` (R7 reasons 10 and 11), naming the object, its
home and the observation's revision, and signal `TesseraUnpublishedRead`; a send to an OID of the
turn's own home that its table does not hold is decided from the home's own state (rule 5, 'An
object of the turn's own home'); an argument that names one is a stand-in
(`argumentOf:references:`), where it was a reference value whose flag test answered `true`. The
simulated world carries a request to the leader of the home's group, of the highest term where two
voters think they lead, holds it while the group has none and sends it at the next election, and
closes its channel when that leader's voter crashes or the delivery is lost (`TesseraWorld` version
7, `observing`, `observationLog`). A node's port and TM1's local port answer `#unsupported`, which
ends a staging that awaits as before. `TesseraAwaitingTest`: an OID never given out (L2280, the
retry under the same key answered alike), a declared OID the turn does not send to (it commits),
flag tests and `publishDeeplyImmutable` of another home's and of the own home's unpublished OIDs
(L2239), the same after a change of leader (`ObjectGone`, L2240), and a second attempt that begins
staging just after the first's request is sent, which a request of its own decides at a later
observation. `testARequestWhoseChannelClosesGoesToTheNextLeader` of `TesseraSeveralGroupsTest`: the
object home's leader, cut off from its group, holds the request; its voter's crash closes the
channel, and the group's next leader answers the request sent again, `ObjectGone`.
`testAnOidWithNothingPublishedAwaitsAnObservation` of `TesseraStagingTest` replaces the case that
expected `UnstagedDependency`. Not yet: a fetch that a supplier lagging the answer's revision
declines, made again of another supplier, and the cases of L2282 to L2284 that rest on it (5e2b); an
attempt that gives up its place at its deadline and awaits publication at its position, giving way
on a full queue, and a session closed while it waits (5e3).

**Slice 5e2b, another supplier (2026-12-04).** §1.2 rule 5 ('After an answer shows an OID
published') has a supplier answer a fetch that names a least revision only from an applied state at
or above it and decline it otherwise, 'and the stager then fetches it from another supplier of the
home'. A decline that names the fetch's OID's home, the stager's timeline and lineage, at a revision
below the least the staging names for that home (`TesseraHome isLagDecline:of:in:`), puts the fetch
back at the front of the staging's work and counts the decline for the OID
(`TesseraStaging declined:kind:`; the class's version 4 adds `declines`). The home's port is given
that count as the supplier's turn (`fetch:home:token:supplier:`): the simulated world asks the voter
of the home's group on the machine that many places after the stager's own, from the first again
past the last, so that a group of three is asked in turn and a fetch that every supplier declines
goes round until the deadline. A node's port and TM1's local port answer `#unsupported` as for any
fetch, until staging crosses processes (T52). The world needs no new state: a lagging replica is
made by a partition of the voter on the stager's machine while the object commits. Tests: L2284
(`TesseraSeveralGroupsTest`), and in `TesseraAwaitingTest` L2281's two runs at another home, L2282
with the evaluation and the request delivered together (its order at the object's home is
`TesseraPublicationTest`'s), L2283 and L2285. The 5c case of a group that does not answer now
commits on the retry after the group's restart, since the retry awaits the first home's
observation in place of ending `UnstagedDependency`. Not yet: L2281's repeat at the own home and
its runs through the checker (with the checker's slice for rejections that name another home);
L2284's repeat with an answer just before the deadline, which needs 5e3's parking. The checker
(slice tessera-checker-5e2, T27) decides a rejection at A that names B from B's log: the position is an
observation of publication of B committed before A's entry and after a delivery that could run the
key, nothing is published under the OID there through it, `ObjectGone` exactly where it is spent,
and an OID found spent is never published later (checks `observed`, `spent`, `never-published`).
The history format writes a send to another home's object as a request whose receiver is of that
home; a case that sends to an argument has no form in it yet, so L2281's runs are not checked.

**Slice 5e3, past the deadline (2026-12-04).** §1.2 rule 5 says that awaiting publication 'is
not a fetch, and is not bounded by the deadline': at the staging deadline the leader parks an
attempt where nothing is left to fetch and an OID is still awaited, or where every fetch still
out was made after the last answer that served the pass (the answer just before the deadline of
L2284's repeat); otherwise it refuses `UnstagedDependency` as before. A parked attempt gives up
its place and what it staged, keeps its position, the pass it began in, the facts its answers
made, the revisions they named and what it declared (`TesseraStaging` version 5), and waits for
a place again once nothing is awaited; the place stages it again from what it declared, the facts
covering the OIDs answered. The tests give a group entries slower than the deadline with a new
fault of the world, `#slowAcks` (`TesseraWorld` version 8): it delays the acknowledgments a voter
sends, not its heartbeats' delivery, and the world's Raft has no check-quorum, so the leader keeps
its term. A full queue (§6.2) ends the parked attempt that still awaits with the latest position,
`NotAdmitted(QueueFull)` as the queue's own refusal answers, and gives its position to the
delivery; an attempt back from awaiting that waits for a place no longer gives way. A committed
`SessionClose` ends the queued attempts under its session and turns each group into the key's
group of lookups, whose observation answers `ClosedSession` (§6.2, 'When a session closes'); the
closures that the authority certifies take the same path at the slot. Not yet: lookups at the
identity authority, and the repeats of L2298 and L2301 that rest on them (5e4).

**Slice 5e4a, lookups at the identity authority (2026-12-04).** §1.2 rule 5, 'An OID that no home
holds': where the key of a declared OID, or of a member a bundle names, names neither a home the
port's directory places nor the turn's own home (finding 10), the leader moves it from the
staging's work to its lookups at once, before any probe or fetch of the pass, and sends a lookup
as it sends a request for observations: one outstanding at a time, naming whole attempts in the
order of their positions within k OIDs, recorded by the same requester under the destination
`#authority`. A lookup is awaited as an observation is: the staging is not complete while one is
outstanding, parks at its deadline, gives way on a full queue and ends with its session. The
answer, `TesseraLookupAnswer`, gives each OID's home or nil, read from the authority's committed
state when the lookup arrives (`TesseraAuthority homeOfOid:`), under the answering machine's
credential; the leader accepts it only in role 2 and under its floor, and otherwise closes the
lookup and sends it again at once. A home puts the OID back to be fetched from it; nil stages the
fact `{ #answered. #noRange. ownHome. nil }` at one fact charge, and a send or a flag test on it
is `Rejected(NotYetPublished)` naming the OID, the turn's own home and the revision at which the
turn is recorded: the next after the applied state the turn runs on, since the home has one
unresolved entry at a time. Each answer is kept for the attempt (`lookedUp`), so that a parked
attempt staged again makes no second lookup. A one-replica log and a node's process carry no
lookup (`#unsupported`, an unstaged dependency, as a fetch there is). The simulated world carries
lookups with the authority's traffic in `TesseraWorldLeases`, with delays from a generator of their
own, so that a case without lookups draws what it drew before, and never under one tick, so that
an answer refused and asked again moves the world's time; `#withholdLookups` holds them, as an
authority that cannot be reached, and `#lookupAnsweredBy` has a voter's machine answer under its
own credential. Not yet (5e4b): a floor raised during the wait (L2294), the records of answers in
the report (L2296), and lookups counted apart from observations in the requester's report.

**Slice 5e4b, a rise of the floor and the records of answers (2026-12-04).** §1.2 rule 5,
'Verification records', 'Records of answers' and 'When the floor refuses one'; §6.5.3. The
leader keeps, with each answer of an observation or a lookup, the record of what answered (a
`TesseraVerificationRecord`: the credential identity and epoch of the home's leader's machine or
of the authority's, and the lineage, timeline and revision an observation gave; a lookup gives
none in Phase 0), in the staging beside the fact (`answerRecords`) and in the requester's last
256 answers, which the leader's report gives (L2296). A floor that supersedes the leader's is
applied to every attempt in the queue not yet evaluated (an attempt leaves the queue before its
evaluation, so none there has been): one that staged a member or a fact under a supplier's
credential the new floor refuses ends `NotAdmitted(UnstagedDependency)`, completed or not, as
rule 3 states for an unstaged dependency (L2324); otherwise each kept answer whose credential the
floor refuses is dropped and asked for again — the attempt keeps its position and its other
answers, gives up a place it held at once (its hold `#answerDropped`), and is neither ended nor
evaluated on the dropped answer (L2294). L2291 runs as the own home's case of finding 10: an OID
of the home's own key is never staged, and the home's state at the slot decides it. Phase 0's
stand-ins, to be replaced by TM7: renewal is the simulated world's fault (`{ #renew. node }`, a
credential of the next epoch for what the node's machine signs; `#authority`, the authority's for
its lookup answers only, its leases and statements of issuance staying under the first), and a
raised floor reaches the homes' replicas that are up — not the lease holders, nor a replica that
boots later, which starts from its configuration's floor. Lookups are counted apart from
observations (`TesseraHome lookupReport`).

**Slice 5e5a, observations under load (2026-12-04).** §2.3, 'No queue', 'Within two entries',
'Coalesced'; §7.2 L2304, L2305. `TesseraObservationLoadTest` keeps a home's attempt queue full of
its own callers' ready attempts while two other homes' keys await publication there; the leader
keeps with each request the ticks and the positions held at its receipt, and the record of an
observation gives the most ticks since a receipt apart from the most slot entries
(`TesseraPublicationRequests` version 2). Three findings of the run changed the home and the ports,
and a fourth the simulated world.
First, a home whose queue stays full appended no tick at all — measured, ticks committed until
the queue filled and none until it drained, though something waited on elapsed time: its turn
waits in `commit:type:` for its entry, the simulated world put off every event of a replica whose
proposal waits, and a turn that ends with work left was served again before the put-off wake.
§1.2 says a tick takes no part in the slot and may be proposed while an entry of the home is
unresolved, and §1.5 asks for one at least in every tick interval while anything waits; so a wake
of the ledger's schedule (its token `{ epoch. offset }`) that falls due while the turn waits now
reaches that turn on its proposal's reply cell, as `{ #wake. token }`: in the simulated world
with the baton (`TesseraWorld wakeWaiting:token:`), which the turn gives back by
`yieldWaitingFrom:incarnation:`, its proposal still waiting; in a node's process only while the
cell is empty, so that the answer finds room (`TesseraNodeLoop wakeWaitingProposal:`, a cell of
two). The ports' `propose:home:payload:whileWaiting: aBlock` hands each such token to the block
and goes on waiting; the one-replica log, which commits at once, ignores it. The home's block
(`wakeWhileEntryWaits:`) proposes the tick, asks for the next wake and notes in its queue that
work is due (`TesseraAttemptQueue` version 2, `workDue`); the slot takes it — the retirements and
compactions the tick may make due (`takeDueWork`) — after a due observation and before its next
group (`serveNext`). The other wakes (a checkpoint's, a qualification's, a staging deadline, a
probe's) still wait for the turn's end; in the simulated world a replica that stays busy still
starves them, a node's mailbox does not. Second, retirement and session compaction are
state-dependent entries (§1.2 names retirement and session closure), so §2.3 counts them; the
home counted neither. A request received in the turn after an observation, which serves a group
since an observation may not follow an observation, stays held into the next turn, and a wake
that came first committed a retirement without observing, so that the observation came third.
RET and SRT are now counted as they are applied, and an observation that is due takes the slot
before each of them (`observeIfDue`, from `retireDue` and `compactDue`); no case shows it yet,
since T_retire is at least 60 s in a gate run. Third, with ticks proposed while the turn waits,
the run with B's commits slowed found an OBP whose payload named a revision other than the one it
was applied at: a tick appended after the last applied entry and before the observation advanced
the revision first. Every applied entry advances it (T17), and §1.2 lists the tick among the
transitions that are not state-dependent, which leaves T17 as it stands; so the leader must know
its own log. The proposal of a tick or an inclusion record now answers its position
`{ index. term }`, or nil where nothing was appended (the simulated world's `…replyTo:` forms; a
node loop's `#tick` and `#inclusion` on a reply cell; nil from the one-replica log), the queue
keeps those past the applied index (`TesseraAttemptQueue` version 3, `ahead`), and every payload
that names the revision it will be applied at takes `TesseraHome nextRevision` — the applied
revision, one, and the entries noted ahead of the leader's term past the applied index: an OBP, a
strict query's and a status lookup's OBV, and the position of a turn's `Rejected(NotYetPublished)`
for an OID that no home holds. Fourth, the slowed case ran past the reference executor's step
budget: an event for a replica whose turn waits for its proposal was scheduled again every tick
until the turn was over, so that a commit slowed by 60 ticks cost 60 events for each event put
off (15,164 events against 4,946 for the same run at full speed). The world now keeps such events
apart, in the order they came (`TesseraWorld` version 3, `putOff:for:`), and schedules them a tick
after the proposal is answered or the voter crashes (`releasePutOff:`), the tick at which trying
again first found the proposal gone; the slowed case takes 5,299 events and gives the same
observations, ticks, commits and refusals. The scales — nine positions, a
deadline of 100 ms, 128 ms ticks, 24 keys from each of two homes in place of a thousand — are in
`tessera/docs/profile.md`. Not yet: `k` as a configuration value and the rounds of requests
(5e5b), the fetch window (5e5c).

**Slice 5e5b, more than one request (2026-12-05).** §2.3, 'What a request names', 'The first
request, and the next at once', 'Rounds are bounded', 'Who waits'; §1.2 rule 8, 'The wait for a
place'; §7.2 L2307–L2310. `TesseraObservationRoundsTest` fills A's queue with attempts that each
await one unpublished OID of B and one that awaits `k` of them, and runs it three times: with B
answering at once; with B's entries slower than A's deadline and B's observations held back until
more attempts await it than one request names; and as the second, with new attempts taking the
positions freed as keys are decided. One finding changed the profile, and the checks needed records
the leader did not keep.
First, `k`. The 5e2 note set it at 254, the binding bound less 64 bytes at 32 bytes a reference, as
§2.3's "about 250" suggests. But §2.3 also says that the OIDs an attempt declares always fit in one
request, because its binding declares them within the same bound, and a binding at the binding bound
declares 370 OIDs at 22 bytes each (measured: `TesseraRequestsTest
testTheOidsOfTheLargestBindingFitInOneRequestForObservations` finds the largest binding by
halving). At 254 the largest binding's OIDs took two requests. A request names bare OIDs of
one home in one timeline — `TCE-1`'s 16-byte string and its tag, 17 bytes — not qualified
references, so k is now (8,192 − 64) ÷ 17 = 478, and the profile states the reading as its
difference 24. The port never encodes a request (it crosses actors as an object), so k is its
accounting, and the configuration carries it (`TesseraHomeConfiguration` version 2,
`observationOids`, `withObservationOids:`), so that a gate run scales it as it scales the queue: at
24 positions, k of 6 lets more attempts await B than one request names. A scaled k below the OIDs
of a run's largest binding breaks §2.3 and is the run's to report.
Second, the records. A request's record was `{ token. home. OIDs. attempts }`; to check that a
request named whole attempts in the order of positions, as many as fit and none whose staging began
after it, and to give each attempt's round, the leader now records, for each request, the attempts
it named — by their keys' digests, each with the OIDs it awaits, those named and the token of its
first pass — and those it left, which `oidsAwaitedBy:` answers as it builds the request; when it was
sent and answered on the leader's timer; and the OIDs still awaited once the answer had served the
stagings, from which "the next at once" is checked: a request whose answer left something awaited
is followed by one sent at the same reading (`requesterRecords`, `{ token. home. OIDs named. named.
left. sent. answered. awaiting }`). A hold's record names its attempt by the same digest
(`placeHolds`, `noteHold:of:`), and the queue keeps the last 256 holds, not 64, since every attempt
of the slowed runs gives up a place twice. Positions are the order of delivery, since the world's
invocations at one time are taken in order. The round of an attempt is one more than the requests
sent after it began to wait that left it; §2.3's j counts the waits ahead of it before it is named,
and since every request after it began names a wait ahead of it or its own, the check is the
stronger one: its round is at most one more than the waits ahead of it that those requests named.
Third, the hold. To have more attempts await B than one request names, the simulated world holds a
home's observations back (`TesseraWorld` version 4, `{ #holdObservations. home }` until
`{ #releaseObservations. home }`): a request made meanwhile waits as one does while the group has no
leader, and the release sends them in order. With B at once, 14 requests named at most three
attempts each against four places, no attempt awaited publication, and the longest wait for a place
was 323 ms, within rule 8's bound once the time a place was held by a ready attempt or an evaluation
is taken out. With B slowed and held, every first pass gave up its place at its deadline, at most
four in a deadline; six requests named 1, 6, 6, 6, 4 and 6 OIDs, the 4 because the large binding of
6 did not fit and took the next whole; rounds ran from 1 to 4. With 24 newcomers, 23 of them
delivered while earlier keys were undecided, one for each reply and none into a full queue (whose
`giveWay` would shed the latest attempt awaiting publication), the earlier attempts' rounds were
those of the run without them, and no request that named a newcomer left out an earlier attempt.
The runs take 1,992, 2,841 and 4,107 events. The scales are in `tessera/docs/profile.md`. Not yet:
the fetch window (5e5c), *done 2026-12-05:* see the next note.

**Slice 5e5c, the fetch window (2026-12-05).** §1.2 rule 6, 'Evidence awaiting verification' and
'The bound'; rule 5, 'An object that does not fit a fetch' and 'When an attempt comes to wait'; §7.2
L2311. A staging made one fetch at a time; it now keeps up to the profile's fetch window of 16 on
their way (`TesseraProfile fetchWindow`; Appendix A: "At most 16 replies of one attempt's staging
unanswered or unverified at one time", a value a gate run does not scale). A reply is verified in
the turn that receives it, so the fetches on their way are what the window counts; a probe is the
leader's, not a staging's, and does not count. The difficulty is the bound: "The limits of an
attempt's fetches together never exceed it". With one fetch, a read named all that the bound had
left. Now the staging keeps the limit of each fetch on its way (`limits`), and a read names a share
of what the bound has left less those limits, divided among the fetches it may make now — the room
left in the window, or its work for reading where that is less —, so that a fetch made alone still
names everything (`limitFor:window:`). A share has a cost: a root larger than its share, and not
than the bound, is answered with its size, which rule 6 lets establish `LimitExceeded(stagedBytes)`
only against what the bound has left. Such a root is fetched again first, with a limit no smaller
than its size and the fact charge (`needs`), once the replies on their way have freed that much;
once what the bound has left is smaller, the statement establishes the refusal (`exceedsBound:`).
The stager also checks now that a bundle's members, each at its size and the fact charge, come to no
more than the fetch's limit, which was safe to leave out only while the limit was all that the bound
had left. What the window buys is time against the deadline: a closure of 182 objects from a
supplier that signs one member to a reply, each learned from the one before, took replies of 1,994
ms in all and was staged in 158 ms under a deadline of 1 s. L2311 needs one fetch of an attempt
answered later than another, so the simulated world holds back the fetches of one root (`{
#holdFetchesOf. oid }` until `{ #releaseFetchesOf. oid }`). With X2's fetch held, the key that
declares X1 and X2 is named only once X2 is answered, 301 ms after X1, and the large binding of 40
OIDs, fetched 16 at a time, only once its fortieth fetch is answered; each is named whole, in one
request, at a stager whose k is 40, the large binding's. Not yet: L2317, more than a request holds
at the gate staging scale, *done 2026-12-05:* see the next note.

**Slice 5e5c, more than a request holds (2026-12-05).** §7.2 L2317; §2.3, 'What a request names',
'The first request, and the next at once', 'Rounds are bounded'; §1.2 rule 5, 'When an attempt comes
to wait'. `TesseraMoreThanARequestTest` builds the case at the gate staging scale with the profile's
k of 478: B publishes 600 small deeply immutable objects behind a root while its voter on the
stager's machine is cut off, a third home C in the stager's group publishes an object holding
references to all 600 (its turn declares B's root and copies its contents), and a key at A declares
only C's object and sums the labels of the 600. Every first fetch of the 600 goes to the lagging
replica and finds nothing published, so the key awaits all 600 at once. The staging deadline is the
profile's 10 s, not the 1 s of the cases beside it: some 1,800 fetches of B, 16 at a time, and up to
four requests make one pass, which took about 1.5 s. One finding changed the staging. An attempt
began to wait for a home only once nothing was left that it knew to fetch from there, and the
staging tested that condition every time a request was built (`awaitedFrom:`). But an answer that
shows OIDs published puts them back into work, so an attempt named in part — 478 of its 600 OIDs —
had fetches of B to make when the answer arrived, and awaited nothing from B: its other 122 OIDs
would have been named only once those fetches were answered, a request later than §2.3 bounds,
although 'the next at once' names exactly them: 'an OID of a named attempt that the request did not
name'. Rule 5's condition governs when a wait begins; a wait once begun goes on. The staging now
keeps the OIDs whose wait has begun (`TesseraStaging` version 3, `waiting`), marked when
`awaitedFrom:` finds nothing left to fetch from their home — which the home asks after every reply
and every answer (`requestObservations`), so a wait is kept from the moment it begins — and dropped
when an answer comes; an OID found unpublished by a later fetch, or awaited again when the floor
drops its answer, begins a further wait under the same condition. The order of the waits is fixed
with the world's holds. In the first run an attempt behind the key awaits one unpublished OID of B,
its fetch held until the key's first request is sent and B's observations held until it awaits too:
the requests name 478 and 123 OIDs, the key in full in 2 requests against j + ⌈600/k⌉ = 2, and the
attempt behind in its first round against a bound of 3, j counting the key's wait once for each k of
its OIDs. In the repeat an attempt ahead of the key declares 360 unpublished OIDs, most of a
request, and the attempt behind, whose one fetch comes back first, opens the round while B's
observations are held: the requests name 1, 478, 478 and 4 OIDs, the attempt ahead whole and the
key's 118 filling what was left, and the key is named in full in 3 requests against 1 + 2. In both
runs each leaf is fetched first and again from the lagging replica, which declines the answer's
least revision the second time, then from another supplier, and the key commits. L2317's last
sentence, the counterexample of a leader that names an attempt only whole, is the model's, not a
run's: the leader names an attempt of more than k OIDs in part.
*Amended the same day, the cost and the scale:* at the profile's k both runs passed in the live
image, once `awaitedHomes` no longer collected the awaited OIDs of a home once for each of its
unpublished OIDs, but not within the reference executor's budget of 200 million steps a test: each
run handled some 8,500 events of the world with 600 OIDs in one staging, and the questions the home
asks a staging after every reply each scanned them all. They now cost as many steps as the
staging's homes (`TesseraStaging` version 4): `unpublishedHomes` keeps the homes of its unpublished
OIDs; `begun` the homes whose waits have begun, a home leaving it when an OID of it is found
unpublished anew, so that `beginWaitsFrom:` does not look for work of that home again until then;
`unchecked` the items of work `takeLookupsWhere:` has not yet looked at; and `limitFor:window:`
counts the work for reading no further than the room in the window (`readsInWorkUpTo:`).
`TesseraOids homeOf:` reads an OID's first eight bytes alone, at 209 steps in place of 560. The key's
phases fell from about 15 s of wall time in the live image to 3.4 s. The test scales k to 40
(`withObservationOids:`, as `TesseraObservationRoundsTest` and `TesseraFetchWindowTest` do) with 60
objects and an attempt ahead of 30 OIDs, the same proportions at a tenth of the work: the requests
name 40 and 21 OIDs, and 1, 40, 40 and 10, the key in full in 2 of 2 and 3 of 3 requests, staged in
about 0.4 s; the class runs in 4 s under the reference executor.

**Slice 5e6, further waits and a chain behind a lagging replica (2026-12-05).** §7.2 L2312, L2314,
L2316, L2319; §1.2 rule 5, 'When an attempt comes to wait', 'After an answer shows an OID
published', 'One request may serve every attempt that began staging before it was sent'; §2.3, 'The
first request, and the next at once', 'Rounds are bounded'. The cases stand on
`TesseraLaggingReplicaCase`, which 5e5c's test now shares: B's voter on the stager's machine is cut
off before B publishes, so that it lags every object of the case, and a third home C in the
stager's group publishes beside B. That replica stands in for 'every replica of B but its leader
lags' and, where the behaviour is the same, for a collected member (finding 8): the member's fetch
finds nothing published, and the attempt awaits B. In L2312 the key's wait for X begins while C's
object is held back, the answer comes before C is released, and the leaf C's object reaches begins
a further wait, which the next request names alone. In L2314 the attempt ahead, whose fetch is
answered after the one behind began to wait, is named before it in the next request, in the order
of positions, the one behind in its first round. In L2319 the further key awaits B again in a
request of its own, since the earlier answer serves only the stagings that began before its request
was sent, and commits. In L2316 the key awaits B once for the chain of 8 members of B and 7 of C:
it gives up its place at its deadline keeping no revision and the one OID it awaits, and after the
answer every fetch of a member of B names the answer's revision, kept once for B, never per member;
each is declined by the lagging replica and answered by the next supplier. The run found one fault:
an answer that showed an OID published to a parked staging put the OID back into the staging's
work, and the pass it took next started again from what its binding declares, so that M_1 was
fetched twice at once; each decline then moved the next fetch on by one supplier. `published:home:
revision:record:` now leaves a parked staging's work alone, as `lookedUp:home:ownHome:record:` did
already. The world's fetch log names each fetch's least revision, and a home reports what its
parked stagings keep (`parkedMemory`). A test that asks a replica between runs must not ask one
whose turn waits for its proposal: the question waits behind that turn and the world, which only
the test runs, never answers the proposal; the first run of L2316 hung so, and the world now says
whether a replica waits (`waitsForProposal:`). Not run: L2313, whose first part needs a member
collected after a supplier applied the answer's revision — every fetch after the answer names that
revision, and a supplier at it holds the member, so no lagging replica stands in — and whose repeat
is a rise of the floor (5g); L2316's repeat, an OID whose range A does not know with deletion
enabled; and L2314's form in which E comes back from awaiting publication.

**Slice 5f, the cache (2026-12-05).** §1.2 rule 8, 'An optional cache', 'Early shedding'; rule 5,
'Verification records'; §7.2 L2226, L2227, L2252, L2273, L2328; T51. `TesseraStagingCache` is
leader memory, held by the attempt queue: each member a staging verified, with its bytes and
record, and each flag fact, `#mutable` or `{ #immutable. size }`, with its record, counted as
staging counts them (a member its size and the fact charge, a fact one charge), the entry used
least recently evicted first and one larger than the cache never kept. It keeps no answer of an
observation or a lookup, since an answer serves only the stagings that began before its request
(L2319), and no reply that found nothing published, and no decline. An entry serves only where rule
4 holds at use: its record's lineage is the home's and its timeline the configuration's. The room
is the configuration's `cacheBytes`, 0 by default, and the profile allows 12 MiB
(`stagingCacheBytes`): the earlier cases count fetches, and a parked staging's next pass would
stage again from a cache, so a cache on by default would change what they measure; rule 8 makes
the cache optional, and the conformance claim does not rest on it. The cache is asked per item of
work a staging takes next (`stagedFromCache:in:`, from `fetchNextFor:`), never by a walk of all
work, so that a staging's turn after a reply costs what it did (L2317): a cached fact covers a
test or a read as its kind allows, a cached member covers a test as the fact `{ #immutable. size }`
at one charge, and a read where its size and the charge fit what the bound has left less the
limits of the fetches on their way, its references then wanted as a fetched member's are. Anything
else is fetched as before, so that `LimitExceeded(stagedBytes)` rests only on a live supplier's
verified statement of a size and a silent supplier gives `UnstagedDependency` (L2226): in L2227's
warm run the two shelves the cache holds are staged from it and the third is fetched and refused by
its size. A staging keeps its own bytes and record, so no entry is held by an attempt, and evicting
every entry at any point takes nothing staged (L2328; `evictCache`, asked every ten ticks in the
case). Early shedding spares an attempt whose declared objects at the failed home the cache holds
within what the bound has left (`mayStageFromCache:home:`), and probes are sent as before. A rise of
the floor drops every entry whose record it refuses (`dropRefusedBy:`), and a replica forgets its
cache when it finds it no longer leads, or leads in a new term. A hold's record gains its count
toward the bound, `used`, at its eighth element (`placeHolds` keeps the key's digest eighth and the
bytes ninth), on which L2328's comparison rests. L2273's first run shed nothing: the probe that key
W's staging sent had been answered less than a deadline before the silent keys came, so it was
recent and their stagings sent none; the case now lets two deadlines pass after W. Not built:
L2290's cache of ranges; each attempt looks up afresh an OID that no home holds (5e4a), so no range
answer kept from before a reservation decides a key, as the new key of 5e4a's
`testARangeReservedLaterLeavesTheFirstKeyDecided`, sent after the reservation, shows.

**Slice 5g, a rise of the floor (2026-12-05).** §7.2 L2313, its repeat; §1.2 rule 5, 'When the
floor refuses one'. Most of the rise was built with the records of answers (5e4b: staged entries
end the attempt before its evaluation, L2324–L2327; kept answers are dropped and asked for again,
in a place or parked, L2294) and with the cache (5f: refused entries are dropped). What was left is
L2313's repeat: after an answer showed X published to a key that a lagging replica's fetch had sent
to await B, and before the fetch that follows was answered, the floor rises past the credential of
B's leader's machine. The answer is dropped, the attempt gives up its place, and the next request
names X again. It does, since a request names what each staging awaits now
(`observationOidsFor:`), not what the last request left out; L2313's counterexample, a leader that
sends a next request only for attempts the last one did not name, is not in the port.
L2313's first part, a member collected after a supplier applied the answer's revision, needs
deletion, which is disabled at the gate (finding 8). §7.8's rises (L2827) are the staging model's.

**Slice 5h1, strict queries with declared dependencies (2026-12-05).** §2.3, 'Queries that read
across homes'; §1.1.4; §7.2 L2329–L2333. `queryFrom:` accepts QUERY's `declared` with BIND's checks,
and a query key's attempt that forms its group gets a staging as a request key's does (`stagingFor:`
over `declaredOf:`): it waits for a place, stages under the deadline, is probed, shed, parked and
dropped by a rise as an attempt is. At the slot, step 3 runs over the query's declared dependencies
(`refusalOfDeclared:staging:`), and a refusal is answered `Unavailable` with its reason, which logs
nothing (`refusal:of:` for a query that gives way on a full queue). The query is then evaluated in a
`TesseraTurn` of its own on the staging (`leaveFromQuery:arguments:staging:`, `queryAnswerTo:in:`),
so that `stagedRead:in:` decides its sends to other homes' objects as a turn's: the first violation
the turn met is its failure even where the application caught it, and the failure is answered after
a `NoOp`. `CrossHomeQuery` is R7's reason 3, the reason a turn is recorded with: no encoding of a
query's failure is logged (§2.3: "no failure needs an encoding"). A store into a staged copy, and
`publishDeeplyImmutable` sent to another home's object, stop the query with
`MutationRequiresRequest`. A query served at once outside the queue (`query:references:`, one home
in one image) stages nothing; a stale read that declares dependencies is malformed. A world query
carries no classes for the stand-ins among its arguments, which arrive as qualified references
(D.4), so the tests reach another home's object through a field of the home. Which joined deliveries
one evaluation serves (§6.2, 'What an evaluation of a query serves') is 5h2; until then every member
received before the evaluation is answered by it.

**Slice 5h2, which joined deliveries an evaluation of a query serves (2026-12-05).** §6.2, 'What an
evaluation of a query serves' and 'What remains of a group'; §7.2 L2346–L2358. A member of a query
key's group keeps the queue's token at its arrival (`TesseraWaitingGroup` `add:digest:arrival:`, a
new class version with the `arrivals` field), and a staged fact that nothing is yet published under
an OID — an observation's `#unpublished`, a lookup's `#noRange` — keeps the token of the request
that obtained it, as the fifth element of its entry (`answered:code:home:revision:token:`;
`answerStagings:request:` and `answerLookups:request:` pass it). After the evaluation,
`requestsReliedOnConsulting:` collects the tokens of the changeable facts the attempt relied on:
those its evaluation used, and those of OIDs declared for reading, whose fact decided whether the
binding fits. What the evaluation used is read from its outcome (`consultedBy:`): a turn's first
violation is its outcome, and a send to or test of an object such a fact answers records
`NotYetPublished` naming it, so a result used none, a `NotYetPublished` failure the object it names,
and `MutationRequiresRequest`, which can stop an evaluation after the application caught such a
violation, is taken to have used them all — a member left unserved by that is served by the next
attempt. `split:` serves the members that arrived before every such token; `requeue:of:` makes the
earliest of the others the key's next attempt on the query kept, at a new position (the served group
gave its own up when it took the slot), staged afresh, and the rest join it. An attempt that ends
unevaluated answers every member alike. L2352's mutating repeat needed nothing new: a request key's
members are answered from the completion.

**Slice 5h3, the remaining cases of §7.2's queries and staging (2026-12-05).** L2334–L2340 and L2361
run on what 5b to 5h2 built; no code of the port changed. A failure from a deposed leader
(L2335–L2338; `TesseraDeposedLeaderQueryTest`) is run with each failure the spec names, and each
answer must be `Unavailable`, which shows that the cut-off leader evaluated the query and proposed
its `NoOp` (a redirect would pass a weaker test, and TM2's case accepts one). `NotYetPublished`
comes from a query whose receiver is the object the new leader published: a new leader allocates
from a block of its own term, so the object's OID is not known before the partition and cannot be
kept in a field the cut-off leader holds. A leader replaced between an attempt's staging and its
evaluation (L2339) is crashed while the attempt stages, a fetch held at a further home; the retry
stages again at the next leader. A lookup beside a staging attempt (L2361) is answered by its own
observation while the attempt's fetch is held. A misstating supplier (L2340) is a world of the
tests, `TesseraMisstatingWorld`, a subclass whose fault `{ #misstate. node. home. aspect }` remakes
a replica's answers with another lineage or timeline before its machine signs them, so the statement
verifies but names what is not the stager's: `isStatement:of:home:group:record:` refuses it and the
attempt ends `NotAdmitted(UnstagedDependency)` at once (`stage:fetch:limit:in:`). L2340's third
case, a publication position beyond the checkout cut, needs a checkout, which Phase 0 does not have;
the port checks that the statement's position is the answer's revision and that every item was
published at or before it. The helpers that hold a dependency at a further home (`heldSupplier`) and
outlast it (`waitingStager`) moved up to `TesseraStagingCase`.

**Slice 5i1, several homes of one group on a node (2026-12-05; T52).** The run across processes
begins with what a node process holds. The authority's process makes the deployment's homes at its
first start and names the further ones in a twelfth field of its facts, { home. oidRange.
effectRange } each, so that a one-home deployment's facts, and a node's cached copy of them, are
unchanged; the OID ranges are serials of each home, since an OID names its home. A node spawns a
replica per home on its one voter; each replica's address and port name its home, which a wake needs
(the loop must know whose wake it is) and nothing else does, since every other question names its
home already. The loop's waiting proposal becomes one per home: the old loop answered any waiting
proposal `#lost` when a new one came, which is §1.2's rule for one home and would have made two
homes on a node fail each other. A further range's answer names its home, a sixth element on the
authority's wire. The client wire's delivery may name its home as a fourth element; the server
serves the first home for a delivery that names none, so TM3's and TM4's callers and harness are
unchanged. On a node of one home nothing is named: the address, port and loop behave as before, and
the file store is told its homes only where the node has several.

**Slice 5i2, staging across the homes of a node (2026-12-05; T52).** A node never waits on a
replica, and a staging ends in a later turn than the one its request arrived in, so a node's
replicas now take their turns as a simulated group's do: the world's entry points (worldServe:,
worldFetched:token:, worldObserved:token:, worldLookedUp:token:, worldWake:) serve one entry a turn
and hand the baton back through the port, which on a node asks the loop for the replica's next turn
while ready groups wait (yieldServing:). One code path thus serves a simulated group and a node. A
stager's fetch goes, at every supplier turn, to the node's own replica of the fetched home: in Phase
0's run every home of a deployment is in one group, so the node's own replica is a replica of that
group and the only one a node reaches without a peer wire for fetches; a turn after a lagging answer
asks it again. The supplier's port signs the bundle with the node's machine credential, built from
the deployment's facts as the identity authority would issue it (TS-0, role [1, group]), as the
world signs its machines' answers; an observation answer carries the same credential. A delivery
names where its answer goes: a server's reply cell, or { #stager. replica. token. credential. group
} and { #observer. replica. token. credential }, so the supplier's port sends the answer to the
stager's actor directly. A lookup rides the node's connection to the authority as a new frame (tag
9) naming the stager's home and token, which the answer repeats, so the loop routes it without state
beyond the lookups not yet answered, which it sends again on a new connection and after a grant, the
authority then answering again. The node's server hands strict deliveries to the home's queue with a
reply cell and waits on it, bounded below the caller's own wait; a home on a local log keeps the
direct path, since nothing drives its turns. A node of one home names no home and answers staging
#unsupported, as before.

**Slice 5i3, staging across processes (2026-12-05; T52).** The run uses the shop of the simulated
cases (`TesseraShopFixture`, the checker's `shop-1`) for both homes rather than an example of its
own: the checker computes every result again from an operation specification it knows, and a
declared read changes nothing that `shop-1` computes, so `stock:count:` declaring an object of the
other home is decided by the checker as it stands; the staging itself is in the observation entries
and the declared dependencies the history carries. The test packages are part of the project's
image, so a node process runs the fixture. Each request at the second home declares one object and
sends to none, so each commits whatever the staging found (§1.1.1 'A reference under which nothing
is published'): the item is fetched, the unpublished OID observed at the first home, the OID of a
home never issued looked up. The caller takes the homes' configurations from the facts the
authority's process answers, since the history's header names every home's first reservations.

**TM5's close-out (2026-12-05; T49 to T52).** TM5 claims Phase 0b's staging half under MT-P0-1
version 2, in `tessera/docs/conformance-0b.md`; the trust layer's half is TM7's. Its gate, §7.8's
staging model, passes with §7.1's third first run among its cases. Exporting every simulated group
case's history showed that the oracle decides 10 of TM5's 74 cases: the staging cases run the shop's
publications of shelves and chains and the reads of them, which no operation specification defines,
and the worlds of two groups write their first group's history with the second group's invocations.
The report states this rather than drop the cases from the export; an operation specification that
fixes the order in which a published graph's objects take their OIDs, and a format of several
groups, are the checker's next work.

**Slice 5j: the checker decides TM5's histories (2026-12-05 to 12-06; T27).** The history format
gains the operation specification `shop-2`, the staging cases' shop, allowed from version 2, and
version 4, several groups: the header lists each group with its voters and homes, each entry names
its group, and each group's log is checked as version 3 checks one. The format leaves open which
OID a published graph's inner objects take; a reader learns an inner object only from a later
result that names it, so no order of allocation became part of the interface. The oracle's half
was written apart from the implementation; in the image's half the world keeps the entries a
compaction drops by group (`committedLogOfGroup:`) and writes version 4 for homes open in more than
one group, version 3 and below of such a world still its first group alone. Of 159 simulated
histories the oracle first accepted 157; the other two used three publications `shop-2` lacked,
which the format then defined and the oracle's second round decides. It accepts all 159.

**§7.8's staging model (2026-12-05; T27).** `crates/mt-conformance/tests/tessera_staging_model.rs`
is the executable model of §7.8's staging progress (L2821–L2842) on `stateright`, written by an
agent from the specification alone beside the 0a model. One staging home admits a few keys
through a bounded attempt queue, its staging places and the slot; two supplier homes answer
fetches from a leader replica and, where a case says so, a lagging follower, with closure bundles
and size reports, and make observations of publication (§2.3); the identity authority answers
lookups for an OID of no reserved range. The deadline, rises of the floor, probes, a cache with
eviction, a session's closure, a change of leader, a publication, a reservation and retries are
events of their own; the home's log is one committed log. Seventeen properties are checked in
every reachable state, and progress per key over the graph restricted to the states in which the
key is owed a decision, which is exact under weak fairness; the same check shows that rises of the
floor without end keep no waiting attempt from a place (L2827). Fairness and dependencies are
published in the file's header, and no case assumes a reply within the deadline, a cache's
content, or a supplier that answers. Every staging fault of L2885–L2897, L2909–L2913 and L2872,
and further ones of L2923–L2964 (36 in all), yields its counterexample, as do two variants of
L2813 in which a dependency fails (a reservation given out again, a timer that stops). Nineteen
tests run in about 15 s, the largest configuration at 288,722 states. Not modelled: queries with
declared dependencies (L2839, L2840; with slice 5h), home batches, and the quantities of
observations under load (L2833); the 0a model keeps retirement, compaction and allocation. Its
questions on the text are findings 11 to 15. Its author noted that the 0a model's progress check
looks for components of the whole graph in which a key is owed in every state, and so misses a
fair cycle confined to owed states inside a larger component; whether "owed" can change within
a component of the 0a model is still to be checked.

**§7.8's query model (2026-12-05; T27).** `crates/mt-conformance/tests/tessera_query_model.rs` is
the executable model of §7.8's queries with declared dependencies and of the joined query after a
publication (L2839, L2840) on `stateright`, written by an agent from the specification alone beside
the staging model, whose "Not modelled" it takes up. One staging home serves one query key; two or
three deliveries arrive at any point and join the attempt in progress or become it. The query
declares X, of another home or of its own, for reading or for testing alone, and a second dependency
at a supplier held back; it tests X's flag or returns a constant. The start of staging, the replies
(from the supplier's leader or a lagging follower), the request for an observation of publication,
the observation and its answer, a deadline where the held-back supplier is silent, the evaluation,
the entry it proposes (a result's observation or a failure's `NoOp`) and its commit, the next
attempt staged afresh, the publication (small, or the root of a closure past the bound), the
caller's learning of it, and a deposed leader are events of their own. Eleven properties are checked
in every reachable state, and progress (every delivery answered) under weak fairness: every answer
ordered inside its invocation, judged against the publication and the observations; no member served
on a fact that nothing is published requested before it arrived, whether the evaluation used it or
admission rested on it; every member an evaluation may serve served by it; a failure never logged
and answered only after its `NoOp`; every delivery answered by the first attempt staged after it
arrived, at the latest. Witnesses pin the configurations to §7.2's cases (L2334, L2347 and its
repeats, L2353, L2358), and a sweep checks all 208 combinations of the model's switches (823,846
states). The faults of L2913's query half, L2914, L2915 (one leader with §7.2 L2358's), §7.2 L2338,
L2872, L2897, L2898 and L2926 yield their counterexamples, L2926's by the progress check alone, as
do two seeded defects of L2840's clauses and a variant in which machine trust fails. Ten tests run
in about 15 s. The model shows that §7.2 L2338's leader breaks no answer's order where the failure
rests on another home's observation: the `NoOp` orders what the evaluation read of its own home. It
shows too that a query key's late member (L2872) is already kept out by the fact rule wherever a
fact that nothing is published was relied on, so that L2872's fault breaks only the property that no
delivery is answered by an evaluation made before it arrived. Not modelled: an attempt that awaits
publication past its deadline and is staged again, home batches, the other query failures, lookups
at the identity authority, deletion, the queue bound and other keys. Its questions on the text are
findings 16 to 19.

## Implementation notes of TM6 (Phase 0c; from 2026-12-15)

The milestone's design is the TESSERA session's TM6 design note (2026-12-15), its questions answered
by the administrator as recommended (T61 to T64: TM6 claims Phase 0c's step, `CodeControl` after
TM7; one run of each half across processes; §7.6's outbox cases in TM6, in 0c's gate since v1.6's
second draft; Appendix A's counts without a scaling clause scaled in the suites, with one run at the
profile's count). Its six findings against the text are answered by v1.6's second draft (above).
Slices 6a to 6z; 6.0 is the merge of main's batch with D190.

- **Slice 6a, runs and certified coverage** (§1.5, 'Monotonic IDs, retired ranges, and horizons',
  'Certified coverage'; L832; 2026-12-15). Sets of session IDs are `TesseraIdRuns`: sorted,
  disjoint, never touching runs, with union, intersection, difference and a binary search, checked
  against sets of single IDs on 300 seeded rounds. A certification closes a range: one of type 3
  names [low, high], one of type 2 the range of its one session (L832: a certification of one
  session is a range of one, recorded as coverage in the same way; v1.6 L2113 puts that in 0a, which
  the port's 0a lacked). The leader commits RSC [78, homeId, low, high, evidence] unless the
  certified coverage holds the range already (the same certification again changes nothing);
  applying it closes the sessions of the range that no closure or marker holds yet as one closure of
  runs, `{ runs. revision. baseline }`, and joins the range to the coverage, both in the checkpoint
  (CKC positions 26 and 27) and the state digest. A session closed before keeps its closure and its
  delay. The INC that includes a range closure sets its baseline as it does a closure's. Every
  reader of a session's closure asks `sessionClosureOf:`. Until retired ranges (6d), the sessions a
  range closure closed compact one by one as a session closed alone does where the closure holds one
  session or the home recorded the session; the others wait for 6d. SCL keeps kind 1, a caller's
  close; its kind 2 is no longer written and still applies from older logs. The identity authority
  certifies a range of closed sessions (`certificationFrom:to:`, type 3, fence [2, high]), refusing
  one that holds an open session or an ID it has not issued (L3275) — the authority's side of 6b,
  built here for the tests. The history format writes an RSC of one session as that session's close,
  the record versions 2 to 6 know; an RSC of more sessions needs the format's version 7 (6f).

- **Slice 6b, the identity authority certifies ranges** (§1.5 L822, L823, L832, L2556, L3275;
  2026-12-15). The authority keeps the sessions open there by ID with caller and issue reading, in
  the order of issue, and the sessions closed there as runs (`TesseraIdRuns`, moved to
  Tessera-Encoding, which every package requires). Before any act answers, and whenever its clock
  moves, it closes every open session whose lifetime has ended, oldest first (ACLS each): issue
  readings grow with the IDs and T_session is one for all, so the first session not expired ends the
  walk, which costs what it closes (measured: a scan of 10,000 open sessions took 22 ms, of 100,000
  would take about 220 ms per act). `closeExpiredAt:` answers the certifications of what its own
  move of the clock closed. While as many sessions are open as its bound allows (Appendix A L3361:
  100,000; ABND [90, bound] scales it for the suites, T64), it issues none:
  `TesseraOpenSessionsExceeded`, LimitExceeded(openSessions), nothing recorded. It certifies a range
  only of closed sessions it issued (type 3, fence [2, high], TS-STMT-01's form) and answers
  `closedRunsFrom:limit:` — the maximal closed runs at or above an ID, each its own type-3
  statement, with whether more remain (`TesseraProfile certifiedRunsPerAnswer`, 64, the port's). The
  port's decision: a closed session's caller is no longer kept, so a close of a session already
  closed is answered with its certification, whoever asks — a statement that serves whoever presents
  it (L832); another caller's close of an open session is still refused. The administrator kept it
  (T65, 2026-12-16), with two rules: an open session closes only at its own caller's request, and
  an ID never issued is never certified closed — a close of one is refused and records nothing, so
  the closed runs hold only IDs at or below the highest issued. The answer is a small oracle, not
  nothing: any authenticated caller learns whether a given ID is closed. Signing each maximal run
  once, rather than once a request, is TM7's, when `TS-1` makes a statement cost a signature. The
  authority's wire gains records 3, a close at the authority answered [3, statement], and 4, a
  request for runs answered [4, statements, more]; its process loop moves the authority's clock to
  its reading before it issues, closes or answers runs, so that a session past its lifetime neither
  counts against the bound nor is answered open. One run at the profile's 100,000 is a gate run
  apart (10,000 issues took 0.9 s in the image).

- **Slice 6c, a home asks for certification** (§1.5 L882; Appendix A L3362; §7.3 L2550, L2554;
  2026-12-15). A leader asks the identity authority for the runs closed there at or above the first
  session ID its coverage does not hold from 1001 (until 6d's horizon), once when it becomes ready,
  at least every `certificationEvery` (6 hours; a wake `{ #certify. term }`), and at once past
  `certificationCount` (1,024) sessions closed at the home outside coverage since its last request,
  the count reset at every request whatever the answer: the port's reading of L882, so that sessions
  closed at the home and open at the authority make it ask once and not again (L2554's
  counterexample, the variant that keeps the count, `keepCertificationCount:`, asks at every
  closure). One request at a time; one unanswered is given up at the next interval; an answer that
  says more remain is paged from past its last run. The leader memory is a
  `TesseraCertificationAsker`, begun afresh at each term. Each statement that verifies as type 3
  under the floor and that the coverage does not hold is committed as RSC in the slot, as a
  certification a caller presents is (`commitRangeClose:`), an observation of publication that is
  due first; what the store has no room for waits for `takeDueWork`. The request travels as
  `wantCertification:` on each port (nothing on TM1's one-replica log): in a world as the event
  `#certificationRequest` to the authority's traffic and `#certificationGrant` back, noted
  `#certified` (or `#certificationRefused` while the authority is down); across processes as record
  4 with the home and a token, `[4, low, limit, home, token]`, answered with them again so that a
  node routes it to the home that asked. The history format's version 7 writes every RSC as
  `closeRange [low, high]`; the checker reads it from the round that follows.

- **Slice 6d, retired ranges, the horizon and pins** (§1.5 L857 to L882; §7.3 L2546, L2547, L2551;
  2026-12-16). On its ticks (`compactDue`) a leader compacts each maximal run of IDs within the
  certified coverage that is not retired whole already. Every ID of the run is retired already, a
  marker's, or closed with `T_retire` credited since the inclusion of the closure that first closed
  it and no completion left under it. The run is compacted by SRR [92, homeId, low, high,
  admitted] (log type sessionControl, a slot entry), `admitted` naming the sessions of its run
  under which a key completed. An open session, one inside its delay, one with a completion not
  retired, or one not covered pins: no range holds it, and the runs on either side retire apart and
  join once it is retired. Every replica applying it:
  - retires the run, the IDs of the range no marker or retired range holds yet (L857), dropping
    their session records, keys, retirement evidence and closures;
  - absorbs the markers inside the range;
  - merges the range into `retiredRanges` (CKC position 28, in the digest);
  - drops the coverage inside it (L867);
  - keeps a record of the run's disposition, `{ revision. index. runs. admitted. baseline }`, under
    the disposition bound as a marker's record is (2 units a sub-run, 1, and 1 an admitted
    session, L859); a run that retires nothing keeps no record.

  A session closed by its caller outside the coverage still compacts alone to its marker (SRT).
  The port's decisions:
  - a retired range lies within certified coverage and the ranges retired before (L2884's broken
    variant), so a marker outside the coverage is absorbed only once a certification covers it;
  - a run that only absorbs markers is committed (L2547).

  The horizon is the retired range from 1001; the leader asks for certification from the first ID
  that is neither covered nor retired. Rule 1, a close, a range's closure and the coverage read the
  retired ranges (`isRetired:`); an SCL no longer closes again a session a range closed. The
  history format's version 8 writes SRR as `compactRange` with its range and `admitted`, and the
  checker reads it from slice tessera-checker-v8 (written apart, T27).

  The cases: §7.3 steps 6 and 7, the horizon, and a marker absorbed with no record
  (`TesseraRetiredRangeTest`); step 7's count of session-retirement records and step 9's expanding
  run (`TesseraRetirementRecordsTest`: six rounds of four sessions, the records held at 5 or 6
  while the retired range's upper end advances four a round). The 0a compaction cases keep markers
  for sessions closed by their callers; a session certified alone now retires in a range of one.
  The history writer now marks a close certified on a type-3 certification that holds its session
  too, as the format says (the checker found it on the first such case). Not yet built: the
  sequence of steps 1 to 12 under 'Leaders that do not stay' in both regimes (L2525 to L2530).

- **Slice 6d2a, the records once checkpoints are given back** (§7.3 'Checkpoints withheld', L2560
  to L2563; 2026-12-16). With checkpoint storage withheld on two voters for 135 simulated seconds,
  longer than the inclusion lag bound and `T_retire` together, sessions closed at the authority
  and at the home are not compacted, no prefix is dropped, and the session-retirement records grow
  round on round. Once the storage is back the leader's next checkpoint qualifies 6.4 s later,
  within the bound; each closure waits its whole delay from that inclusion, and one retired range
  is all that is left (`TesseraRetirementRecordsTest`).
  - *Raft timing in cases that span minutes.* Under the port's default timing a group's
    heartbeats were most of a long case's events, some 140 a simulated second: the expanding
    run's case (step 7) had come within a thousandth of a test's step budget, and the range case
    of steps 6 and 7 past 200 million steps. Both classes now take Raft timing × 10, as the drain
    test's repeat does; `tessera/docs/testing.md` says how a case near the budget
    is found.
  - *Found while reading: two of 0a's ledger cases have no case.* §7.3's 'Leaders that do not stay'
    (L2525 to L2530) and 'A delayed anchor' (L2532 to L2537), items 55 and 56 of TM4's list, were
    not built in TM4: no case changes the leader at intervals or starts a new leader's timer far
    from the last one's, asserts a waiting tail's sampled span, or delays a compaction's commit or
    the leader's knowledge of it. Phase 0a's report lists the ledger's cases of §7.3 among what was
    tested without naming these two. They are slice 6d2b's, with the sequence above; the report's
    next version says which were built when.

- **Slice 6d2b, leaders that do not stay** (§7.3 L2525 to L2528; §1.5 'Elapsed time across a
  change of leader'; 2026-12-16; first part).
  - *The world.* A voter's timer starts at a boot base (`timerBase:node:`, for a voter that is
    not up, so that no running timer jumps: a lease holder measures on its voter's timer). The
    log notes each tick a leader appends, with its index, term and reading, and a voter's reading
    when it steps down, stops or crashes.
  - *A wake runs on the voter's own timer.* The world's port had turned a home's wake after N
    microseconds into N/1000 ticks of the run's clock, while the voter's timer ran at its rate. A
    leader fast by the rate bound so ticked a hundredth late by its own timer: §1.5's example of a
    10 s tail sampled 3.789 s where its ticks fall at 3.75 s. In a tail longer than two intervals a
    fast leader's ticks would have come more than one interval apart, past the bound of L less
    one interval and c. `TesseraWorld>>wake:incarnation:afterReading:token:` waits until the
    voter's timer has run the microseconds, as a real home's wake runs on the oscillator its timer
    reads; at rate 1 nothing changes. Each wake is asked from the one before, so a tail's ticks
    still drift a millisecond a wake; the bounds are asserted less one millisecond on the leader's
    timer.
  - *The cases.* `TesseraChurnCase` changes the leader by cutting it off alone until the other two
    elect one, so that there is no leader for part of each change, and heals the cut. The three
    voters' timers start some four months, ten seconds and thirty years in, and run fast by the
    rate bound, slow by it, and at real time. Each term's waiting tail is read back from the log:
    its length L on the leader's timer, the longest time c a tick was outstanding, its sampled
    span. `TesseraLeadersThatDoNotStayTest` runs a completion and a closed session under terms of
    15 to 25 s, and under terms of 1 to 4 s (33 terms through all three voters). In both, the
    completion is retired and the session compacted; every tail meets (L − c) / 2, and the longer
    ones L less one interval and c; against the run's clock nothing was retired or compacted
    before `T_retire` from its inclusion. `TesseraWaitingTailTest` scripts §1.5's two examples at
    the default interval of 60 s: the 10 s tail samples at least 3.75 s and not half of L, and the
    240 s tail at least 60 s and not L less one interval.
  - *Waiting that begins late, and the broken ledgers* (L2529; second part). A term begins with
    nothing waiting and no tick: §1.5 lets a leader tick at its term's start while nothing waits,
    a tick that starts no offsets, and this one does not, so the idle term of L2529 credits
    nothing and has no span to assert. Waiting that begins 8 s into a term, past the interval,
    gets a tick as it begins and the doubling offsets from that tick, and the term deposed 2 s
    after samples at least (L − c) / 2 since (`TesseraLedgerVariantTest`). The broken ledgers the
    case must catch are a configuration's `ledgerVariant`, which only a test sets
    (`withLedgerVariant:`; a field of `TesseraHomeConfiguration`'s version 4):
    `#doublesFromTheTermsStart` ticks at its term's start and starts no offsets when waiting
    begins, and samples nothing of a term deposed within an interval of it; `#creditsAcrossLeaders`
    credits the gap between two leaders' readings, and retires a completion 33 s after its
    inclusion when a leader's timer starts months higher; `#ticksOncePerInterval` credits next to
    nothing under terms of 1 to 4 s, and retires nothing in 40 terms where §1.5's schedule retires
    in some 32. A ledger that credits from a tick that never committed has no variant: a home
    applies committed ticks only, and a reading proposed in an earlier term reaches the credited
    time only by crediting across terms, which `#creditsAcrossLeaders` is.
  - *A delayed anchor* (L2532 to L2535; third part). The world arms a hold
    (`{ #holdOnProposal. code. kind. ticks }`, a new ivar `holds`, so `TesseraWorld`'s version
    3) that fires as the first group's leader appends an entry of that record code, before any
    message carries it: the other voters' validation stalled (a late commit: no majority holds
    the entry eligible until then), or their acknowledgments slowed (late knowledge). With the
    disposition period scaled to 60 s, a session's compaction (SRT) is held for 65 s. Under a late
    commit the run's clock records the majority at second 65, the ticks proposed meanwhile follow
    the compaction with committed positions that do not cover it, the anchor is the first tick
    proposed once the leader knew, and the record is kept for the period of real time after the
    commit. Under late knowledge the compaction commits at once, ticks read after the commit do
    not show it, and the baseline in the home's state is the credited time after the first tick
    proposed once the leader knew (`TesseraDelayedAnchorTest`). The implementation already did
    both; the cases show it. A ledger that anchors the period as the compaction is proposed
    (`#anchorsAtTheProposal`, the configuration's fourth variant: the record's baseline taken as
    the compaction is applied) drops the record within a second of the commit.
  - *The checker and the broken ledgers.* The export's `--every` first wrote the cases of the
    broken ledgers too, and the checker, written apart, rejected two of them for what they are:
    the ledger that credits across leaders for a retirement after 12.8 s credited since the
    verified inclusion, below `T_retire`; the one that doubles from its term's start for a tick
    before the home's creation, its first term's start. A case that runs a broken variant on
    purpose answers `isCounterexample` and is left out of `--every`; 226 histories, all accepted.
  - *Across a change of leader, and an inclusion held back* (L2537; fourth part). Late
    knowledge across a change of leader: the compaction commits at once, its leader is cut off
    before it hears, and the new leader, which learns of the commit at second 65, ticks within
    50 ms of knowing, whose committed position covers the compaction, as §1.5 asks ('as soon as
    it knows'). A tick added to `applyThrough:` for that purpose was tried and not kept: the case
    passes without it. L2537's late commit across a change of leader is not built: no
    majority may hold the compaction eligible in its own term while a new leader is elected, and
    the simulated validation stall is per voter, so a voter that holds the compaction unvalidated
    cannot vote either; the case needs eligibility held per entry in the Raft node.
    `TesseraHeldInclusionTest`: an inclusion record (INC) held back both ways (the world's hold
    now fires in `proposeInclusion:…` too) retires the completion 65.2 s after the INC's tick, no
    sooner than `T_retire` and as soon as the credited time allows. With the followers' checkpoint
    storage withheld 40 s, the completion retires 73.5 s after the storage came back; a leader
    that records the inclusion on its own copy alone (`#includesBeforeVerifying`, the fifth
    variant) retires it 34.2 s after, the counterexample.
  - Still to build: the whole sequence of steps 1 to 12 under such churn (a gate run apart from
    the suites), and L2537's late commit across a change of leader (slice 6n, below).

- **Slice 6e, open sessions at a home** (§1.4 L627, L1104; Appendix A L3361; §7.3 L2556;
  2026-12-16). A home counts the sessions it has recorded that are open there
  (`openRecordedSessions`). A session record lasts from the first outcome under the session until
  its compaction; it is open unless closed at the home, alone or by a range. A retired session
  keeps no record. While the count stands at the configuration's `openSessions`, a first use is
  refused at step 3, before evaluation: an attempt under a session the home has not recorded, its
  statement of issuance verified and naming the caller. The refusal is
  `NotAdmitted(LimitExceeded(openSessions))` and records nothing. The bound is 10,000
  (`TesseraProfile openSessionsAtAHome`); a run scales it (`withOpenSessions:`, T64).

  A recorded session is never refused for the bound, and a caller's request to close is no
  attempt and is still admitted. The count is taken from the applied state when a first use asks,
  one pass over the session records; there is no counter of its own.

  The case scales the bound to 3, and closes recorded sessions both by their callers and by a
  certification. The run at the profile's count, apart from the suites
  (`TesseraHomeTest>>openSessionsAtTheProfilesCount`), recorded 10,000 sessions by their first uses
  and refused the next in 132 s in the image; with a count that asked `isClosedOrRetired:` of each
  record, it took 212 s. The history format's version 8 names the refusal.

- **Slice 6g, the test journal and recipient** (§6.4.1 L1605 to L1637, §6.4.2 L1639 to L1649,
  §6.4.5 L1787 to L1800, §7.6 L2673; 2026-12-16). A new package, `Tessera-Dispatch`, holds the
  doubles of NonProduction mode as plain objects whose state is what a durable journal and
  recipient keep. Their owner (the world in 6h, a process of its own in 6k) keeps them across the
  homes' crashes.
  - `TesseraTestJournal` registers a key's complete association, a JREG keyed by H of its KEY.
    The same bytes again are idempotent; other bytes for the key are quarantined and authorize
    nothing (R8).
  - The journal authorizes each outbound attempt before its dispatch. For a recipient without
    atomic idempotency it allows at most one outstanding, and leaves an unknown outcome
    `#unresolved` until reconciliation (L1649). For an idempotent recipient it allows another
    attempt under the same effect ID.
  - Reconciliation is the test's part as operator: resolve, or authorize one further attempt
    (`reconcile:resolve:`, `reconcileAuthorizingAnother:`). `acknowledge:` gives a resolution's
    compaction evidence; there is no discard.
  - `TesseraTestRecipient` offers `createIfAbsent:instruction:order:` and `lookup:` in its
    idempotent mode, an order each time in its non-idempotent mode, and in a third mode the
    defect of L2673, an ID marked seen before its order is created.
  - Both have §6.4.5's faults: unavailable, a lost reply, an ambiguous reply.

  `TesseraTestJournalTest` holds a case for each rule and the defect's counterexample. The world's
  events that carry registration, authorization, dispatch and report, with their delays and
  faults, come with the home's side in 6h.

- **Slice 6h1, the outbox lifecycle at the home** (§6.4.1 L1605 to L1637, §6.4.2, §6.4.5, §7.3
  L2503 to L2510; 2026-12-16).
  - *Where it applies.* A home's configuration says whether its items leave the outbox
    (`dispatchMode`). It is `#none` by default, as in Phase 0a, so every earlier run is unchanged;
    `#nonProduction` has the leader dispatch to the test journal and recipient. Edition 16's OBX
    has no field for the mode (L1789), so the configuration's holds for every item of the home.
  - *The item.* An item is `{ state. attempt. OBX }`. Each state change is an `OutboxControl`
    entry, OBC `[93, homeId, changes]`, a slot entry that every replica applies. The codes are 1
    Registered, 2 Dispatching n, 3 Resolved, 4 UnresolvedDelivery n and 5 compacted, which
    removes the item. The backlog, which the quota holds, counts an item until it is compacted
    (L1031). The checkpoint's outbox rows gain the attempt.
  - *The leader's steps.* The leader registers a key's complete association, the JREG built from
    its OBX items alone (`TesseraRecords journalRegistrationOf:`, L1607). It has each attempt
    authorized, and commits Dispatching n before it dispatches under the effect ID with the order
    `[home, revision, ordinal]` (L1637). It reports the outcome, commits Resolved, and compacts
    the item with the journal's acknowledgment as evidence. An unknown outcome is reported as
    such: an idempotent recipient gets another attempt under the same ID, and one without
    idempotency leaves the item UnresolvedDelivery, which the leader looks up every 5 s.
  - *Its memory.* The dispatcher (`TesseraDispatcher`) is the leader's memory of its requests,
    begun afresh each term as the certifier is. A new leader therefore reports an earlier term's
    attempt as of unknown outcome. Failed requests wait Appendix A's backoff, 50 ms doubling to
    5 s, without jitter so that a run stays a function of its seed (L3343).
  - *The world.* `TesseraWorldDispatch` keeps the journal and recipient inside the world, across
    the homes' crashes; mutable, they never cross to a test. It carries each request after a
    seeded delay, notes each call for the history, and injects the faults as events. The world
    gained an instance variable, and its subclass `TesseraMisstatingWorld` was removed and
    defined again around the new version, unchanged.
  - *History.* The format's version 9 writes the OBC entries and the calls, and `stock-1` gains
    `replenish:reorderingBelow:` for the drain test's item 3.
  - *Cases.* `TesseraDispatchTest` runs §7.3's drain test items 1 to 4 under an outbox quota
    scaled to 1,000 bytes, a lost reply resolved under the same effect ID, and a new leader
    taking up an earlier attempt.

- **Slice 6h2, unresolved deliveries** (§6.4.2 L1649, §6.4.1 L1627, §6.4.5 L1796, §7.3 L2501,
  L2511; 2026-12-16).
  - *The recipient without idempotency.* An attempt of unknown outcome leaves the item
    UnresolvedDelivery n. The leader makes no further attempt and looks the item up every 5 s.
    When the operator's reconciliation resolves it or authorizes one more attempt, the lookup's
    answer releases the item from the poll's hold at once.
  - *A crash point.* `#afterDispatching` crashes the leader between its commit of Dispatching n
    and the dispatch. The new leader reports the attempt as of unknown outcome. With an
    idempotent recipient that gives another attempt under the same ID; without idempotency it
    gives UnresolvedDelivery, and the operator, finding no order, authorizes one more.
  - *A loop found and fixed.* A backoff no longer shortens a hold an item is under. While the
    journal was unavailable, an unresolved item's failed lookup had backed off 50 ms from a fresh
    count, and the next pass polled it again: about 200 events per simulated second.
  - *The drain test's repeat (L2511).* `T_retire` is Appendix A's least, 60 s, the
    certification interval 60 s, under Raft timing ten times slower. Item 3 holds at each round
    of 47.5 s while completions retire and a closed session is compacted; then the operator
    resolves the delivery and item 4 holds. The gate run apart from the suites
    (`gateRunAtTheLeastRetireTime`) holds the delivery for four rounds, 190 simulated seconds,
    three `T_retire` and three certification intervals, in 1.8 s in the image. The suites' case
    holds it for two rounds, 1.58 `T_retire`, enough for the retirement and the compaction: the
    elapsed-time ledger's ticks, checkpoints and retirements over three `T_retire` pass a test's
    step budget whatever `T_retire` is scaled to, since their cost goes with the cycles.
  - *A second cost found.* A leader decoded every pending item's OBX and hashed its key at every
    pass of the dispatch, though the backoff held them all back: about 2 million steps a
    simulated second while the journal was unavailable. It now decodes only the items that are
    due (`registrationsDue:`).
  - *The journal unavailable alone (L2501).* The drain test also checks that, once the journal
    is back, each sale's lookup answers its receipt as before: only dispatch stopped.
  - *Cases.* The helpers moved to `TesseraDispatchCase`; `TesseraUnresolvedDeliveryTest` and
    `TesseraUnresolvedDrainTest` stand on it beside `TesseraDispatchTest`.
- **Slice 6j, §7.6's outbox lifecycle cases** (L2671 to L2675, in 0c's gate since v1.6's second
  draft, T63; 2026-12-16). No change to the home was needed; the cases are the test doubles'.
  - *A failure at each step* (L2671; `TesseraEffectGateTest`). At the home's commit (crash point
    `#beforeApply`, the caller retrying under the same key), at the registration (the journal
    away, then a lost reply), at the authorization (a lost reply, which uses up its attempt's
    number) and at the dispatch and the order's creation (the recipient away): each effect ends
    with one order, every item compacted, the replicas alike. A lost reply at the recipient and a
    crash between Dispatching and the dispatch were 6h's.
  - *Concurrent dispatch* (L2673). Four keys' items go through the journal and the recipient
    side by side. And one effect is dispatched by two leaders: a world fault holds the deposed
    leader's packet on its way (`{ #recipient. #holdNext. ms }`, L1649's packet that "can
    arrive"), its successor's attempt creates the order and the late packet finds it (`exists`).
  - *The defect that marks "seen" before it creates* (L2673, L1647;
    `TesseraSeenBeforeCreateTest`). The run shows the counterexample, an item resolved and
    compacted with no order, and is left out of the export of every case.
  - *An ambiguous answer without idempotency* (L2673, L1649). UnresolvedDelivery, and no further
    attempt across a change of leader.
  - *Two effects in one request* (L2674; `TesseraTwoEffectsTest`). Through retirement, the
    session's closure and compaction, a later checkpoint and the log's compaction past the entry,
    and a failover, the new leader registers the complete association from the outbox items alone
    and dispatches both. `stock-1` gains `sellOneFor:andOneFor:`, the history format's version 10,
    which the checker reads after its round written apart (T27).
  - *Another association for a journaled key* (L2675, L1609). A world fault registers the key's
    association with another binding and with another effect set: both are quarantined and
    authorize nothing; the same key with another binding at the home is `RequestIdConflict`.
- **Slice 6k1, sessions across processes** (§1.5 L834, L857 to L882; T62; 2026-12-16). The node
  loop already asked the authority's process for certification over its wire (record 4) and
  committed what it certified; what was missing was a caller's close between processes and a run
  that shows it. The caller closes a session at the authority's process (record 3,
  `TesseraAuthorityClient close:as:`); the retirement run across processes, whose intervals gain
  a fourth, the certification interval (15 s, `TesseraNodeMain scale:by:`), now also has the home
  close the certified range and compact it once `T_retire` has passed. Its caller writes the
  history in version 10, with a `reservation` event for each further range a home's log shows it
  took (`noteReservationsIn:`). The profile's difference 21 ends.
- **Slice 6k2, the journal's process and the drain test across processes** (§6.4.5 L1789,
  §6.4.1 L1605, §7.3 L2502 to L2510; 2026-12-17). The test journal and recipient run in a process
  of their own (`TesseraJournalMain`, `TesseraJournalLoop`): every call a leader makes is
  recorded before it is answered (`TesseraJournalRecords`, the authority journal's mechanism over
  a log type of the port's own, `journalRecord`, code 23) and replayed at a restart, each answer
  checked against the one recorded. A node's loop carries its homes' calls on one connection
  (`TesseraJournalLink`, wire `TesseraJournalWire`, whose values are tagged: TCE-1 has no text)
  and answers every call: `unavailable` at once without a connection, `lost` for a call
  outstanding on one that ends, so that no effect stays busy at its leader; the answers reach
  the home as a simulated world gives them (`worldDispatched:`). With it, the loop gives the
  authority's certifications as `worldCertified:` too: a closure's commit that finds leadership
  lost ended the turn by an unhandled error before, leaving the home believing it led. The
  journal's notes are timed by the clock that counts through sleep (H13), and so is the caller's
  history, which is version 10 with the journal's calls; a call outstanding when the connection
  ends shows in the history with the journal's answer, which the checker's rule — a change
  follows only an answer that allows it — reads safely. The drain case (`TesseraNodeCaller
  drainCaseWithPorts:…`, `tessera_nodes.rs`) kills the journal's process with items pending,
  sells until `NotAdmitted(OutboxBacklogExceeded)`, and starts the journal again: the items
  drain and the refused key commits.
- **Slice 6l, the models apart** (T27; 2026-12-17). Two models on `stateright`, each written from
  v1.6 alone by an agent that read no line of the implementation, beside the 0a, staging and query
  models. `tessera_reclaim_model.rs` adds §7.8's reclamation: an abstract identity authority that
  closes sessions at their callers' request or at `T_session`'s end and certifies only closed runs;
  one home with abstract Raft whose commits are events apart from their proposals; the ledger of
  §1.5 with its anchors, the rate bound taken as 1 and the tick interval as the unit of time, so
  that the doubling offsets and terms shorter than the tick interval are not modelled; urgency
  standing for the profile's bounds; and an unbounded stream of sessions above a pin whose retired
  IDs fold into their ranges, which makes L2846's records independent of the number of sessions a
  finite check (a cycle issues sessions, and the maximum does not change with the window). Its 14
  tests run in about 13 s; every reclamation fault of L2858 to L2982 that one home can show is
  found, the dependency variants for the timer and the authority show what falls, and the claims
  L2899 to L2902 fail. `tessera_outbox_model.rs` models §7.8's outbox items: the lifecycle of §6.4.1
  against the test journal and recipient of §6.4.5, reconciliation as the only way out of
  `UnresolvedDelivery`, the home and group quotas of §2.4 with §7.3's drain test, L2819's scoped
  progress, and the outbox's deliberate faults (L2873, L2891 and eleven more), each with its
  counterexample; its 24 tests run in about 12 s, the largest configuration of 2.1 M states. It
  makes one reading explicit that the specification leaves implicit, and checks it: a leader that
  finds at the journal an authorized attempt it did not get treats it as possibly dispatched, since
  one that dispatches under it makes a second order at a recipient without idempotency. The two
  agents reported nine wording points of v1.6 to the administrator (§6.4.1's compaction rule,
  L1031's "reconciled", that resume rule, a journal that no longer knows a recorded item, L2815's
  "registered", L868's "first covered", the rate factor in L2850's bound, L2550's "count must
  clear", and L2874's party).
- **Slice 6m, a journal that does not know an item** (v1.6's third draft, §6.4.1 L1631, L1627;
  2026-12-17). The third draft makes the fourth of those points normative: where a lookup finds
  no registration at the journal for an item the home holds `Registered` or later, the journal
  has failed its assumption (§6.3), and the home does not register the item again, since an
  attempt may have been authorized and dispatched under the registration that was lost.
  `TesseraHome journalLookedUp:reply:` takes the record `#unknown` of an item held `#registered`
  or `#dispatching` to `UnresolvedDelivery` (OBC code 4) under the item's own last attempt, from
  `Registered` directly with attempt 0 (L1627's diagram now has that edge), and polls it as an
  unresolved one; a `Resolved` item stays `Resolved`, compacted only on evidence the test journal
  cannot give. Only pending items are ever registered, so no second registration follows. The
  test journal's `forget:` loses an effect and the registration naming it (the world's fault
  `{ #forget. effectId }`); its reconciliation refuses an effect it does not know, so the new
  registration L1631 allows under the recipient's idempotency is not offered, a difference of the
  profile. `TesseraForgettingJournalTest` runs the item at `Registered` and at `Dispatching`, with
  another key dispatched beside it. The history format's version 11 adds the `journal` event
  `forget`, and the checker written apart reads it (T27).

**TM6's close-out (2026-12-17; T61 to T66).** TM6 claims Phase 0c's step under MT-P0-1 version 5, in
`tessera/docs/conformance-0c.md`; Phase 0 as a whole is not claimed, since 0b's trust layer is TM7's
and `CodeControl` comes after it (T61). The gate passes: §7.3's drain test with its repeat (the
repeat over three `T_retire` and three certification intervals at `T_retire` 60 s apart from the
suites), §7.6's outbox lifecycle cases, and §7.8's reclamation and outbox models (slice 6l). The
counts that no scaling clause covers run once at the profile's values apart from the suites (T64):
100,000 sessions open at the identity authority, 10,000 at a home, and the certification count of
1,024, each in the live image within about two minutes. Two of §7.3's runs are named as not yet run
(T66): steps 1 to 12 under leaders that do not stay, in both regimes of terms, and L2537's late
commit across a change of leader, which needs eligibility held per entry; they are the next slice. Exporting every simulated case's history in
version 11, the oracle written apart accepts all 245 (slice tessera-checker-v11). The outbox model
does not yet model a journal that loses a whole registration (L1631), which the simulated cases run.

**Slice 6n, the runs T66 named (2026-12-17).**

- *Eligibility held from one entry on* (L2537; first part). The simulated Raft node can hold its
  log's eligibility back from one entry on while its term and vote are validated as ever
  (`TesseraRaftNode holdEligibilityFrom:`, the world's hold `#eligibility` armed for a proposal):
  the entry is durable on each follower and eligible on none, each still votes, campaigns and may
  lead, and no majority holds it, or any entry after it, eligible until the hold ends. L2537's
  late commit across a change of leader then runs: the compaction's leader is cut off alone at
  once, one of the followers is elected, and the compaction commits only with the new leader's
  entries when the holds end at second 65; its record is kept for the period of real time after
  the commit, its anchor the first tick of the new term whose committed position covers it. The
  port's new leader proposes nothing of its term before its readiness entry (its block; §1.1.1,
  §2.1), so its first tick follows the commit and covers the compaction, and the broken ledger
  that L2537 names, which takes the new leader's first tick for the anchor, would pass there. The
  case therefore runs twice: as the port runs it, and with a leader that ticks at its start, before
  its readiness entry, as §1.5 allows (the configuration's `#ticksAtItsStart`), whose first tick
  precedes the commit and is not the anchor. The broken ledger, which ticks at its start too
  (`#anchorsAtTheNewLeadersFirstTick`), drops the record within seconds of the commit: the
  counterexample.
- *The outbox model learns a lost registration* (§6.4.1 L1631; T27; by an agent written apart,
  branch `tessera-outbox-l1620`). The journal's loss of a key's whole registration is a budgeted
  event: the leader notices it at a lookup, never registers the key again on its own, and takes an
  item not yet `Resolved` to `UnresolvedDelivery`; the operator's reconciliation resolves an item
  whose order it finds, makes a new registration with one further attempt, and gives a `Resolved`
  item the compaction evidence in place of the journal's acknowledgement. A new property, (R): a
  key past `Pending` is registered again only by reconciliation. Four faults each yield a
  counterexample: a registration again on the home's own, a compaction on no evidence, a new
  registration on no finding, and one over an authorization the lost registration gave. 32 tests,
  about 18 s; the sweep runs 352 fault combinations. Findings against the text, sent to the
  administrator: (1) at a recipient without idempotency, the operator's finding that makes a new
  registration safe must also establish that no attempt authorized under the lost registration can
  still be dispatched, which neither the journal (it lost it) nor the home (it has not recorded it)
  shows; the model's first run found two orders that way; (2) L1631 grants a new registration only
  "where the recipient's idempotency makes that safe", and whether one on the operator's finding is
  meant at a recipient without idempotency (L1627, L1649, L1785) is not said; (3) "Registered or
  later" is safe only if no attempt is authorized while the home holds the item `Pending`, which
  batched `OutboxControl` changes (L1627) would allow; (4) a leader that holds the journal's
  acknowledgement from before the loss compacts under L1629, not on reconciliation's evidence. The
  implementation's test journal refuses a reconciliation of a forgotten effect (difference 30), so
  the simulated cases run the loss and the item's `UnresolvedDelivery`, and the model the paths
  after it. A fifth finding is the session's: (5) L2537 presumes a new leader whose first tick
  precedes the commit, which the port's, ticking once its readiness entry commits, never has. The
  fourth draft answers all five (above). The port needs no change for them: its leader commits
  `Registered` as an entry of its own and asks for an authorization only once it is applied
  (`TesseraHome journalRegistered:reply:`, `itemDue:state:at:`), so a `Pending` item has had no
  attempt (L1627); its calls for one item go one at a time, and an attempt the journal authorizes is
  recorded `Dispatching` and sent in the turn that receives the authorization
  (`journalAuthorized:reply:`), so a leader that learns of a lost registration holds no unsent
  authorization of it, and has none to report (L1631); and its L2537 case runs both ways already.
- *The outbox model learns the fourth draft* (§6.4.1 L1627, L1631; §7.8 L2875, L2881; T27; by
  an agent written apart, branch `tessera-outbox-l2857`, 2026-12-18). A property (P): no attempt is
  authorized before the home commits `Registered`. After a lost registration the leader withholds
  and reports every authorization it holds unsent, and the operator registers anew at a recipient
  without idempotency only on its proof that nothing under the lost registration was dispatched;
  the recipient's lack of an order proves nothing, so an item whose dispatch was lost stays
  quarantined. Two faults more yield their counterexamples, L2881's attempt authorized while the
  item is `Pending` and a leader that sends after it found the loss; `UnseenAuthorization` is
  L2875's. 35 tests, about 24 s. Findings against the text, sent to the administrator: (6) L1631's
  proof and L1649's ordinary reconciliation differ on the same facts ("no order found, nothing in
  flight"), so that after a loss an item stays quarantined for ever that L1649 alone would let go
  on; (7) what "a new registration" covers, an item resolved on its order or kept quarantined, and
  whether the proof is per item while the registration is the key's; (8) who reports an
  authorization that a deposed leader's worker holds unsent.
- *§7.3's steps 1 to 12 under leaders that do not stay* (L2525 to L2530 with L2541 to L2552;
  decision T66; 2026-12-17 to 18). `TesseraChurnStepsTest` runs the retirement and session test as
  one sequence while the leader is changed at intervals shorter than `T_retire` throughout, in
  both regimes of terms, a gate run apart from the suites (T64), headless or in the live image.
  The run found two faults of the port. **A checkpoint carried each voter's own allocation
  cursors** (CKC fields 8 and 9): `applyBlock:` moves them on the block's leader alone, and refused
  turns burn IDs there, so once every voter had led a term with no transition after its block, no
  two copies of a cut agreed, none qualified, and nothing was retired or compacted (L2525's
  "Completions must still be retired and sessions compacted in both"). The content now carries
  the first serial and effect ID that no committed block has taken, a function of the applied
  prefix; a restored replica allocates only from a block of its own term, above every earlier one
  (§1.1.1). **A new leader asked for certification only once it was ready**, and the port's
  leader takes its readiness, its block, only for work: under terms shorter than the interval and
  nothing waiting, no leader was ready and none asked, so a session whose `T_session` ended at the
  authority was never closed at the home and the horizon did not advance (step 11; L882: "A home
  MUST request this certification at the interval the profile sets"). The leader now asks at its
  election, ready or not, and becomes ready only to commit a range the answer certifies (the
  profile's difference 31; finding 9 below). Each has a suite case that failed before its fix
  (`TesseraLeadersThatDoNotStayTest>>testACutQualifiesOnceEveryVoterHasLed`,
  `testAnExpiredSessionIsClosedAtTheHomeUnderIdleLeaders`). The run's own measures learned three
  things: a question to a replica whose turn waits for its proposal waits behind it while no run
  goes on (the first trials deadlocked, in the image past its 1,500 s limit), so it asks only a
  replica whose turn waits for none; the authority's clock must read the world's time for
  `T_session` to end there; and a waiting tail is measured from the tick at which the term's last
  waiting began, since a leader stops ticking when nothing waits (§1.5), which the home now tells
  its port (`endWaiting`, the world's line `#waitingEnded`). Step 9's session-retirement records
  are asserted not to grow with the sessions retired, as L882 bounds them, and reported (6 to 11
  over five rounds); the suites' constant of 8 holds without churn. Both regimes pass: 224
  changes of leader and 82 waiting tails with terms longer than the tick interval, 1,461 changes
  and 595 tails with shorter ones, every retirement and compaction no sooner than `T_retire` of
  real time after its inclusion (conformance-0c.md). Finding (9), the session's: L882's "It asks
  once when it is ready" presumes a new leader that becomes ready; one that takes its readiness
  only for work never asks under churn. Perhaps "once at the start of its term", or readiness at
  election.
- *The fifth draft in the port* (2026-12-18). Findings 6 to 9 are answered by v1.6's fifth draft
  (above). Its L882 states what the port does since the churn run, so the profile's difference
  31 is one no longer, and L2525 asks the run under churn to assert it: the simulated world notes
  each request for certification with its voter's term, and the suites' runs under churn and
  both gate runs assert that every leader elected in them asked once its term began (224 and
  1,467 leaders, each within 22 ms of its election). Its §6.4.2 L1649 asks reconciliation, before
  a further attempt at a recipient without idempotency, to establish that no attempt made an
  order and that none can still be dispatched or arrive. The simulated world's test as the
  operator now authorizes one further attempt only on that finding (`TesseraWorldDispatch
  findingAgainstAnotherAttemptOf:`: no order at the recipient, no call to it on its way, no
  authorization on its way back to a leader or held while its Dispatching entry waits); until
  then a case authorized a further attempt over the order a lost reply had made and showed its
  second order as the operator's decision, which the fifth draft forbids
  (`TesseraUnresolvedDeliveryTest`). The home needed no change for it: its leader never holds an
  authorization unsent past the turn that records it, and the test journal offers no new
  registration for an item it does not know (the profile's difference 30, L1633).
- *The outbox model and the oracle on the fifth draft* (T27, 2026-12-18). The model decides a
  further attempt by one finding before a loss and after one (L1649, L1631), and adds a worker
  of a deposed leader that keeps the leader's unsent authorization and sends it later: without
  it, held unsent never happens before a loss in the model, since the journal authorizes nothing
  while an item is unresolved and a change of leader ends what the leader held. A new
  registration carries each item's state (L1633), a property (A) of its own; an attempt a
  reconciliation answered stays answered, so the row-3 suspension after a lost dispatch is gone.
  Two faults more, 38 tests, the sweep 362 combinations. The oracle takes a call after an
  unknown outcome for the attempt's late packet (the history notes a call when it reaches the
  recipient, and the port's new case holds one on its way), and rejects a reconciliation that
  allows another attempt after an order at a recipient without idempotency; its fixture of
  version 9 that did so is now a rejected one, and the accepted fixtures reach a further attempt
  only where no call reached the recipient. Three findings go to the administrator:
  10. *Who establishes "none a worker holds unsent" before a loss.* L1649 requires it for every
      further attempt; only L1631, after a loss, says that the deployment states how it is
      established for a deposed leader's worker. Before a loss the journal does not show it
      either.
  11. *L1633's MAY, and how the home learns the outcome.* Where reconciliation makes no new
      registration, the text does not say how the home learns that an `UnresolvedDelivery` item
      was resolved, or how a `Resolved` item's compaction evidence reaches it. The model
      registers whenever it resolves or opens an item, and the operator hands the evidence to
      the leader.
  12. *A quarantined item taken further.* That a later reconciliation, once it has the finding,
      may resolve a quarantined item or open it to a further attempt is only implied (L1627);
      one sentence in L1631 or L1633 would settle it.
- *The sixth draft in the port and the model* (2026-12-18). v1.6's sixth draft answers findings
  10 to 12 (above). The port needed no change: its home learns a reconciliation's decision by
  lookup (`TesseraHome journalLookedUp:reply:`), as L1627 now says; the simulated operator's
  finding is the deployment's statement for the ordinary case too (L1649); the test journal still
  makes no new registration after a loss (the profile's difference 30). The outbox model's leader
  learns every decision by lookup, the operator's hand-off is gone; after a loss the new
  registration comes with the first decision that resolves or opens an item of the key, so only a
  key of two items shows an item carried quarantined and later taken further; a `Resolved` item
  the journal had not acknowledged is compacted once the journal acknowledges it there, and the
  fifth draft's compaction on reconciliation's evidence is a fault breaking (C). 39 tests. The
  model counts a `Resolved` item the journal had not acknowledged as a decision that "resolves
  an item of the key", since otherwise no new registration would be made for it. No finding.
- *Slice 6i2: the per-home storage quota* (2026-12-22; §1.1.2 'Size', §2.4 L1017 to L1042, §7.3
  L2514 to L2521, Appendix A's Group storage quota, Normal admission, Reserves and Per-home quota).
  Until now a group's normal entries shared one ceiling, an eighth of Q, whichever home they came
  from (slice 4e, when a group had one home): one busy home could spend its neighbours' room, and
  the group stopped at 12.5% of Q where Appendix A lets it fill 70%.
  - **Two quotas.** The voter that leads keeps an account of its store by class and by home
    (`TesseraStorageAccount`). A home takes two things of a store: its *log*, the bytes of its
    normal entries after the store's base, and its *holdings*, what its next checkpoint copy can
    take: the copy the store has of it, what its entries after that copy's cut can add, and its
    outbox, backlog and reservation. A normal entry that can make its home larger is admitted
    while the home's log and holdings, with it, stay within the per-home quota, an eighth of Q;
    one that cannot, an observation or a `NoOp`, while the home's log alone does, so a home its
    state has filled is still read ("A home at its quota refuses admission that would grow it");
    both while the logs and holdings of every home, with it, stay within 70% of Q. A reclamation
    or readiness entry is held to its class's share as before.
  - **Why holdings and not entries.** A copy grows by more than the entry that makes it grow: a
    completion's outcome and key are in it twice, by themselves and in the receipt, and each new
    object has a row of its publication beside its version. Measured: an entry of 390 bytes with
    sixteen effects adds 1,081 without their items, one of 4,084 with 62 new objects 5,628, a sale
    of 199 bytes 508. Counted by entries alone, a group could fill until no next copy fits beside
    the copies it replaces, and nothing would come free again. The charge is an upper bound (L1029,
    "reserve a safe upper bound"): twice the entry's bytes and 512 for a completion, a recorded
    rejection, a home's creation and an installation, its bytes and 128 for a control entry, nothing
    for an observation, a `NoOp` and a tick (`TesseraProfile copyGrowthOf:size:`). A first charge of
    the entry's bytes and 512 was measured as too small and dropped. What the bound leaves out is a
    few bytes for each closed session a home still holds, set by an inclusion record; the fortieth
    of Q between a home's eighth and the 15% for recovery and staging holds them.
  - **Control entries may pass the 70%.** They are admitted from the reserves, and what they add to
    holdings counts, so under withheld storage the checkpoints tried again take the sum a little
    above the mark; normal entries are then refused, as they should be.
  - **`OutboxControl` is reclamation** (L1024 names it), not normal as until now: a full home could
    otherwise not resolve and compact the outbox items that fill it.
  - **A fault found: a full home could stay full.** A home cut a checkpoint by itself only while a
    completion or a closure waited for its inclusion, and a store drops its log only through the
    oldest copy among its homes'. So a home that its reads had filled, one that had just retired
    what it held, and a busy home beside a quiet one could each stay full with checkpoint storage
    at hand, against §7.3's fourth point. It was there before this slice, hidden by the one
    ceiling. Now a refusal for want of room asks for room (`TesseraHome askForRoom`, the wake
    `#room`): in a tick interval every home of the group whose copy is older than the last entry
    that is work, neither a checkpoint's nor a tick, cuts a checkpoint (`roomWake`), at most one
    round in that time (`TesseraStorageAccount homesBehindAt:after:`), on a simulated group and in
    a node process alike. After one round every copy is as new as the last work, so no further
    round follows without new work. The caller that sends again under its key is then admitted.
  - **Tested.** `TesseraHomeQuotaTest` (two homes, Q of 64,000 bytes): a full home refused while its
    neighbour commits; a home its state fills read, and admitted again once its completions are
    retired; a home its reads fill read again; a quiet neighbour that holds no room back.
    `TesseraGeneralExhaustionTest` (eight homes, Q of 32 MiB, entries of 983,072 bytes): with
    checkpoint storage withheld and mutations, strict reads and retry lookups delivered to all
    homes at once, seven of the largest entries commit and the eighth home is refused by the
    group's mark with its own quota nearly empty; each refusal is answered as L2514's points ask;
    a closure and a new leader's blocks commit from the reserves; with the storage given back every
    home has a copy, every voter dropped its log, no record was lost, and the refused keys commit.
    A second case holds the account to its bound for the requests that make a copy grow most.
    `TesseraStorageClassTest` keeps the case of one home; `TesseraStorageAccountTest` holds the
    account by itself. On node loops with file stores a home its reads fill is read again
    (`TesseraSeveralHomesNodeLoopTest`, Q of 8 MiB). The tests fail as they should with the old
    ceiling, without the request for room, and with the first charge.
  - **The simulated store checks a copy once while it stays the same** (`TesseraMemoryStore`,
    `verifiedCopies`), as it does an entry since slice 5a1: a voter reports its copies at every
    heartbeat, and hashing each one again took most of the steps of a run whose homes are large. A
    copy is a read-only value, and a damaged one is another, which the next read checks. A store
    in files keeps the checksum it computed as it wrote the copy.
  - **Checked by the oracle.** The cases keep to operations of the history format's `shop-2`, so
    that the checker judges their histories. The account's second case cannot (sixteen effects in
    one request, new objects kept without a publication) and is left out of the export
    (`outrunsTheHistoryFormat`). Found on the way, for the format's next round: the format says
    that `publishPriceList: c of: s` publishes `c` objects, and the fixture publishes `c + 1`, the
    list and its entries. No history had shown a price list committed, only refused.
- **A node draws its election timeouts from entropy** (2026-12-22; §2.1). A node's loop seeded its
  generator with its id plus the wall clock's milliseconds (since TM3's slice 3c), which is one
  number for two nodes whose starts lie as far apart as their ids. Such a pair draws the same
  timeouts: once the leader is gone both campaign at the same instants, each votes for itself, and
  no leader is elected. A full check found it: `staging_across_homes` had no answer in 60 s, and
  the two survivors' vote files both stood at term 21, each vote its own. With one seed forced on
  all three nodes the case failed in three runs of three; seeded from the operating system's
  entropy (`TesseraNodeLoop newRandom`) it passed in five of five. Simulated groups were never
  concerned: a world draws every node's timeouts from one seeded generator.
- **Slice 6o, the history format's version 12** (T27; 2026-12-23). Two simulated cases were left
  out of the checker's histories, since version 11 could not say what they did, and the format
  counted a price list's objects wrongly.
  - **A call to the recipient is judged by the attempt it was sent under.** Its event was noted
    when the recipient handled it, with no attempt, so a deposed leader's packet that arrived after
    its successor's attempt read as a dispatch outside the latest authorization, which §6.4.2 L1649
    allows ("A worker lease expiring does not prove its earlier packet cannot arrive"). The event
    now carries `attempt` and `sent`. A home's request to the journal or the recipient has the
    attempt beside it (`TesseraHome ask:of:with:ids:attempt:`), and the simulated world adds the
    time a leader's request leaves it (`TesseraWorldDispatch`). The recipient is told neither: its
    contract is the effect ID and the instruction (L1641). Nor does the attempt cross the journal's
    wire between processes, whose runs stay in version 10.
  - **What a request may do more**: `enqueueMany:` (up to sixteen effects) and `keepItems:` (new
    mutable objects without a publication), which make a checkpoint copy grow most beside their
    entry (slice 6i2), and `countOf:` as a request, whose rejection is recorded.
  - **`publishPriceList: c of: s` publishes `c + 1` objects**, the list and its `c` entries, from
    version 12. The fixture always did; versions 1 to 11 keep the count they stated, and no
    history of the port in them holds a price list that committed. The storage case now commits one.
  - **The order of the work** kept T27: the format's text first, then the checker by an agent of
    its own from the specification and that text alone, then the port's writer beside it. The
    oracle accepts all 258 histories, the two cases among them; `outrunsTheHistoryFormat` is gone,
    and only the counterexamples run on purpose are left out.
  - **What the checker finds with the two fields** at a recipient without idempotency: a call on
    its way, or held unsent, when a reconciliation allows another attempt, which before showed
    itself only by the call that arrived; and a second call under one attempt. What it cannot see:
    which leader made a call, and what that leader knew, since the events name none.
  - **Two questions for the specification** (L1649; findings 13 and 14), answered the same day by
    v1.6's seventh draft: whether a reconciliation that resolves an item as not ordered needs the
    finding that no call is on its way (it does), and whether a leader may still send, for the
    first time, an attempt it holds once the item is `UnresolvedDelivery` where no registration was
    lost (it may not, and reports it).
  - **The seventh draft in the port.** The home needed no change: its calls for one item go one at a
    time, and an authorized attempt is recorded and sent in the turn that receives the
    authorization, so a leader whose item enters `UnresolvedDelivery` holds none of it unsent. The
    simulated operator resolved an item without looking for a call on its way; it now resolves one
    as not ordered only on the finding a further attempt needs (`TesseraWorldDispatch
    reconcile:as:`), and on an order it finds without it, as §6.4.2 says of each. Two cases more: a
    resolution refused while a call is held on its way and made once its order is found, and an
    attempt recorded and never sent, resolved as not ordered, after which no order is ever made.
    The `reconcile` event of version 12 carries `finding`, so that the checker can tell a
    resolution that denies an order from one that rests on one.
  - **The seventh draft in the model and the oracle** (T27, by two agents apart). The model runs a
    resolution as not ordered beside one on an order; (D) no order is made for an item so resolved,
    and (H) no leader sends for an item its home holds `UnresolvedDelivery` before reconciliation
    answers it, both hold, and L2876's and L2877's faults break them, the latter in both ways the
    text names. Both agents read "until reconciliation answers it" the same way: no answer releases
    a held attempt to be sent, since another attempt and a resolution as not ordered rest on none
    being held. Three findings went to the administrator, answered the same day by the eighth draft
    as proposed:
    15. *At an idempotent recipient.* After a loss an item is `UnresolvedDelivery` there too, and a
        call that arrives after a resolution that no order was made makes the order it denies.
        L1649's paragraph and L2876 speak only of a recipient without idempotency. The model fails
        (D) there without the finding; the oracle notes such a history; the port's operator asks
        for the finding at either recipient.
    16. *A resolution lost with the registration.* L1631 keeps an attempt that an earlier
        reconciliation answered answered, and does not say it of a resolution. If the journal loses
        a resolution that no order was made before the home has learned it, a later reconciliation
        may open the item to a further attempt, which makes the order denied. The model takes the
        operator to hold to its own.
    17. *What becomes of an attempt once it is reported.* L1649 has it "not sent until
        reconciliation answers it", which can be read as allowing it afterwards, and a further
        attempt needs "none that a leader ... holds unsent", which a reported attempt still held
        would never meet. L1631's "never sends them" says it for a loss.
  - **The eighth draft in the port.** No code changed: the simulated operator asked for the finding
    at either kind of recipient already, and the home holds nothing to give up. One case more shows
    it at the idempotent recipient (`TesseraForgettingJournalTest`): the journal forgets an item
    whose call is on its way, the operator does not resolve it as not ordered, and the call then
    makes the order. The test journal makes no new registration after a loss, so nothing in the
    port records a resolution again (L1631; the profile's difference 30).
  - **The eighth draft in the model and the oracle.** In the model (H) is now "never", and (D) and
    (H) hold at either recipient; the operator's record of its own decisions, which no loss
    touches, has a standing resolution recorded again, and the item reaches its compaction, after a
    second loss as well. The oracle judges both rules at either recipient, and an attempt allowed or
    authorized after a resolution. Two findings went to the administrator, each with a fault of the
    model that shows it, answered the same day by the ninth draft as proposed:
    18. *When the new registration is made.* L1633 has reconciliation make it once it resolves an
        item of the key or opens one; recording a standing resolution again, which L1631 asks for,
        is neither. Read to the letter, a key whose only item was resolved before the loss gets no
        registration, and the item stays `UnresolvedDelivery` for ever.
    19. *An attempt answered on idempotency alone.* At an idempotent recipient an attempt may be
        answered while it can still arrive, and "stays answered" (L1631). A finding after a second
        loss that leaves it out resolves the item as not ordered, and the attempt then makes the
        order.
  - **The ninth draft in the model and the oracle.** The port is unaffected. In the model an attempt
    is answered once a finding covered it, which the operator's record keeps; one let stand on the
    recipient's idempotency alone stays open, so that (B) admits a call under a closed
    authorization only from a deposed leader's worker at an idempotent recipient. The two faults
    that read the eighth draft to the letter are L2879's, found by the progress check alone, and
    L2880's, which breaks (D). The oracle needed no rule for version 12; in versions 9 to 11 it had
    taken a further attempt allowed at an idempotent recipient as answering the earlier one, and
    rejected that one's late packet, which it now accepts. What it cannot see, L2879 and L2880 after
    a second loss, `checker.md` names. No finding is open.

## Implementation notes of slice tessera-hood-nofollow (H5, no link followed; T48; 2026-12-24)

TM7's first slice, 7.0, the second half of T48: the data directory's files, and from slice 7a on the
private keys beside them, are reached without following a link at any moment. Until now each
component was looked at and the file then opened by its whole path; a program that swapped a
directory for a link in between led the operation elsewhere.

- **`mt_platform::Dir`** is an open directory. `openat` with `O_NOFOLLOW` opens one name in it, a
  directory or a regular file, and `mkdirat`, `renameat`, `unlinkat` and a listing concern its very
  entries (ADR-007's amendment of this date). A link, a directory where a file belongs and a pipe in
  a file's place are told apart in the refusal, which never decides by a second look. On Windows the
  directories of the path are opened as themselves and held without sharing their removal, so that
  their names stay theirs; `std` does it all.
- **`mt_net::DataRoot`**, the grant, is the open directory itself rather than its canonical path:
  `run` and `test` open it once, and the process keeps to it wherever its path leads later. The lock
  file of T48 is opened through it too. The seven operations keep their answers and their refusals.
- **What stays outside.** A hard link is a file of its own right, and none is refused: who may
  write into the directory can put a file there. Nor does the way *to* the directory concern the
  process: whoever grants it vouches for that. The sources root, the assets and the journal are
  main's and unchanged.
- **Tests.** `mt-platform`'s `tests/dir.rs`: every operation, the refusals, a directory swapped for
  a link after it was opened, a swap in a loop beside the opens, a pipe, and on Windows a junction
  and the held names. `mt-net`'s `tests/data.rs`: an operation stays in the directory that was
  granted when its path, or a directory of a file's path, becomes a link. Both crates' tests passed on
  macOS, on Linux and on Windows (x86-64; 2026-12-24). The cases that swap a directory for a link
  while it is in use run on Unix alone; on Windows the junction and the held names stand for them.

## Implementation notes of slice tessera-hood-trust (H8, the trust suite, its keys by name and its carrier; T67 to T69; 2026-12-24 13:33 to 14:35)

TM7's second hood slice, 7a. The algorithms, the private keys and the TLS state machine are
Rust's; what TESSERA defines over them — records, roles, openings, enrollment, floors — stays in the
image. Nothing of `Tessera-*` calls it yet.

- **`crates/mt-trust`** is the one crate that names third-party ones (ADR-007's amendment of this
  date). `verify` and the signing halves are §6.5.1's two schemes: the composite of RFC 10073,
  written here over `ml-dsa` and `ed25519-dalek`, both halves of which must hold, and
  SLH-DSA-SHA2-192s. The context is inside each scheme, never hashed by the caller, and signing is
  hedged. The code of an enrollment is R9.5's HKDF and HMAC over SHA-384.
- **Keys by name** (§6.5.3, T69): two directories, one file a key, made for their user alone and
  refused when others may enter, locked for the process like the data directory (T48), reached through
  `mt_platform::Dir`. A key is new or refused, complete or absent, read for one operation and
  overwritten in memory after it. No function answers one, so no log, checkpoint or dump can hold it.
- **The carrier** (§6.5.4, R9.4) has one version, group, suite and signature scheme, no ticket, no
  resumption and no early data; its certificate is over a key of its own and proves nothing. It has no
  socket: a later slice puts it on a connection.
- **The primitives.** Nine are external effects refused in a transaction, performed on the blocking
  pool: a root signature takes a quarter of a second. `mt-net` stays `std`-only, so the host hands the
  pool a function (`Operation::Hosted`). `trustVerify` is pure and runs where `sha384Digest` runs, in
  an attempt and in Level 0's; the interpreter links no algorithm either, and asks its host
  (`Host::trust_verify`), the one method of the host an attempt may call. A host without the suite
  makes the primitive fail, so that a check nobody could make is never taken for a wrong signature.
- **`trustKeyDestroy` names the directory** beside the key, since a departing machine destroys its
  secret as well as its key (§6.5.3).
- **Bounds** stand before any work: a context of 255 bytes, a message of 1 MiB, an info of 4096,
  exact lengths of keys and signatures. A failure's reason does not reach the image, as with every
  host primitive, so `SystemTrustError` names the operation and the key and says what it may be.
- **Measured** in a release build on an Apple M4 Max with other work running, from the image: a
  composite signature over 1 KiB 0.55 ms, its check 0.13 ms, over 1 MiB 0.85 ms (`sha384Digest` of as
  much 2.2 ms); a root signature 250 ms, its check 0.21 ms. In Rust: a key pair with its sync 9.5 ms,
  both ends' handshake in memory 0.29 ms.
- **Tests.** Known answers from NIST's ACVP files, RFC 10073, RFC 4231, RFC 7748 and Wycheproof, each
  with refusals; the carrier against other versions, groups, suites and schemes; the directories'
  rights, lock and damage (`mt-trust`); the options and what the next process finds
  (`manytalk`'s `tests/run.rs`); `SystemTrustTest` under both executors, two workers, `--level0` and
  `--level0=broad`. Both halves of a composite, the root's signatures and the handshake were also
  checked both ways against OpenSSL 4.1.1, by hand. On Linux (x86-64) the tests of
  `mt-trust`, `mt-net` and `mt-platform`, `manytalk`'s unit tests, its `run` and `heap_limit` tests and
  `SystemTrustTest` under the reference executor passed after the merge. No test ran on Windows, for
  which the slice was linted alone.

## Implementation notes of slice 7b (the trust layer's records; TM7; 2026-12-24)

Slice 7b completes the seam of H on the Smalltalk side while slice 7a builds the algorithms: every
record of edition 16's R9, and four corrections found by reading the port against v1.6.

- **Records.** `TesseraTrustRecords` builds types 45 to 49 beside 41 to 44. `TesseraChannelContext`
  keeps the canonical bytes, because both sides must send the same ones and their digest is the
  exporter's context. `TesseraEnrollment` and `TesseraRotation` are kinds of `TesseraKeyRequest`,
  which tells them apart by the type code (R9.5) and holds the check both share, that a request
  speaks for the connection it came on. The messages that carry them come with the slices that
  exchange them (7d, 7f, 7h).
- **The profile's name on the wire.** `CHCTX` takes a profile version as ASCII bytes. The port's is
  `MT-P0-1-v6` (edition MT-3), so a peer under another version has another binding.
- **Floors.** `supersedes:` compared the epoch first. A floor of an old sequence and a high epoch
  would have replaced a newer one, which only a faulty issuer signs, but the rule is what makes the
  order of arrival irrelevant. `replacing:` is now the one place that decides what a machine holds
  after it met a floor.
- **What two floors cannot tell.** §6.5.3 has a machine refuse a statement that omits a credential
  which the held one revokes "at or above the new epoch". A list holds identities, digests that
  carry no epoch. Where the epoch rises, a machine therefore cannot tell a revocation that fell
  below the floor from one that was withdrawn, unless it knows the credential from elsewhere. The
  port judges omissions at an unchanged epoch and takes the issuer's word at a higher one.
- **Retired suites.** The list of refusals in §6.5.3 does not name a suite that a later floor no
  longer retires; §6.5.6 forbids accepting it again. The port refuses such a floor. A verification
  record of §1.2 rule 5 names the credential's identity and epoch, by which a floor that retires a
  suite finds nothing to drop; the port's keeps the suite's number besides.
- **Statements.** No caller compared a statement's deployment or suite with its signer's, and only
  staging its lineage. The check is now the statement's own, before the floor's.
- **Keys by name.** No method takes a private key any more. The names are the issuer's (`issuer`)
  and, for a machine's first key, the machine's own; a rotation will name others (7h).
- **Left to the slices that need the issuer's key.** A credential that travels with an answer is
  still taken as well formed without its issuer's signature being checked, a node still writes its
  own credential, and a floor is installed unverified: the open suite verifies nothing, and a home
  is not given its issuer's credential yet (7e, 7g).
- **Tests.** `TesseraTrustTest` and `TesseraChannelRecordsTest`, 27 cases. The codes and secrets of
  the vectors are computed there from SHA-384 by RFC 2104 and RFC 5869, apart from the primitives of
  slice 7a.

## Implementation notes of slice 7d, first part (the opening apart from its socket; TM7; 2026-12-24)

The opening of a channel is written before the carrier of slice 7c, as an object that takes bytes and
answers bytes. The connection's binding comes from a block, so a test can play a relay between two
connections, and the node loop will pass the carrier's exporter there.

- **One place judges.** `TesseraMachineTrust` is what a machine holds after provisioning: the root's
  key, the deployment, the lineage, its identity, then a floor and its own credential. Issuers, floors
  and credentials are verified by it alone, whether they come in an opening message, with an answer
  or from a file. It tells those who watch of every floor it installs before anything more is judged,
  so that channels, staged evidence and leases fall in the same step (§6.5.4, "Ending").
- **Order.** R9.4 has the floor installed before the peer's credential is judged. The port checks
  besides what is cheap first: size, form and context come before any signature. A floor that verified
  stays installed when the opening that carried it is then refused; it is the issuer's word, whoever
  brought it.
- **The issuer's bytes are verified once.** Every opening carries the ISSUER, whose signature is
  SLH-DSA, the slowest to check. A machine that finds the very bytes of the issuer of its own
  credential takes the one it verified then. Any other bytes are verified.
- **What the initiator's proof names.** The initiator sends first and cannot know the responder's
  credential, which its `CHPROOF` is to name by R9.4 as written. The port's initiator names none
  (null), as the responder does to an enrollee; the binding still ties the proof to the connection and,
  through the context, to the responder's identity and role. The reading is one method,
  `TesseraOpening credentialNamedBy:`, and goes to the administrator as a finding.
- **Roles.** Four checks: a side opens only in a role that its own credential holds, the responder is
  asked in one that it holds, the path admits the initiator's role (a block the path gives), and the
  peer's credential holds the role the context claims for it.
- **This side's own credential** is judged again after the peer's floor is installed, and before a
  message is made: a machine learns of its own revocation from a peer, and then sends nothing.
- **Credential records** (§6.5.4) keep the suite's number besides the fields named there, for the
  reason given for verification records in slice 7b's notes.
- **Tests.** `TesseraOpeningTest`, 13 cases, under `TesseraDigestSuite`, a suite of the tests whose
  signature is a digest over key, context and bytes: under the open suite's fixed mark an altered byte
  or a wrong key would pass. One case changes a bit at every third byte of an opening message. The
  sizes and costs of real signatures come with slice 7a.
- **The link** (`TesseraChannelLink`) is what a loop holds in place of a bare connection. It is
  stepped, never waited on, and takes the timer's reading as an argument, so that its deadline is
  tested without a clock. A responder takes its place in the pool before it answers: its peer may
  send as soon as it has the answer, and a full pool has to close the connection "in place of
  accepting a protocol message" (§6.5.4). A responder also refuses bytes that came behind an opening
  message it has not answered. An initiator cannot tell such bytes from the first ones of an open
  channel, since the responder is done once it has answered.
- **Roles on the wires.** `TesseraWireRoles` is the one table of §6.5.3's role confinement for the
  port's four wires: what a path admits at the opening, and what a peer may ask on the open channel.
  A channel authenticates its peer to the machine at its other end and to no one else (§6.5.4), and
  what is relayed has to be signed (§6.5.5). So a node no longer relays a caller's question for a
  session, as it has since TM4: nothing would show the authority who asks. A caller opens a channel
  to the authority. A lease is asked for by the voter that will hold it, and a key's
  `callerIdentity` is that of the channel it came on (§1.4).

## Implementation notes of slice 7j (the second peer; TM7; 2026-12-24)

§7.10 asks for two peers that share no code above the primitives. The second is
`tessera/tools/second_peer`, about 3,500 lines of Python over the OpenSSL that Python is linked to,
written from the specification and edition 16 alone: its author read neither the port nor its
documents (T27). A change made to it only so that it agrees with the port would take the worth from
the gate, so a disagreement is settled by the specification's text or by a finding.

- **What it holds to.** Every `TS` vector of edition 16, the two contexts of edition MT-3, and cases
  published with FIPS 204, FIPS 205 and RFC 10073, each named with its source.
- **What it needs.** OpenSSL 3.5 or later, for ML-DSA, SLH-DSA and the hybrid key agreement. Its tests
  skip on an older one and say which algorithm is missing, so a check on such a machine does not show
  them.
- **Where the two read the text apart.** Its README lists its readings. Four concern the
  specification rather than the port and went to the administrator: what the initiator's proof names,
  an excluded machine's old key after the epoch has advanced, the identity of the issuer's machine at
  an enrollment, and revocations that a floor drops. The first is a difference on the wire: the port
  names no credential there, the second peer the one it met last. The run waits for the answer.
- **Frames.** Inside a channel the specification fixes no message, so the run uses echoed frames of a
  length in four bytes and the bytes, which the port's side of the harness has to answer too.

### The run (after slice 7f)

`tessera/tools/two_peer_run.py` plays the two against each other, 168 cases in half a minute: each
signs, enrolls, opens and accepts, and each refuses the other's hostile variants. The port's side is
the class `TesseraGatePeer` among the tests, one process for one connection, over the same
connections, desk and trust store as TESSERA's processes.

- **The run did not wait for the answer.** The second peer keeps its reading of the initiator's proof
  unless it is told the other (`--initiator-names nobody`). The run tells it, and plays two cases
  without: each side then refuses the other at that field and at nothing before it. So the two are
  shown to agree in all else. Whatever the administrator answers, one side changes in one place.
- **A refusal counts for its reason alone.** For each variant and place the tool holds the words with
  which the port refuses. A variant that had no occasion fails its case, and a test compares the
  tables with what the second peer can play, so a new variant without an outcome is seen.
- **What the run found.** The port's carrier took an initiator that offered the classical group beside
  the hybrid one, since the library passes over what it does not know and uses the right one. §7.10
  wants a peer refused that offers an algorithm outside the suite, so the responder now refuses it.
  A ticket or early data that is offered is no algorithm: it is passed over, and the handshake is a
  whole one.
- **Not yet played:** key rotation (slice 7h), and a request under an earlier provisioning number,
  which needs a machine that was provisioned twice (7g).

## Implementation notes of slices 7f to 7h, the issuer's records (TM7; 2026-12-24)

`TesseraIssuerRecords` (package `Tessera-Authority`) is the state that §6.4.1's item 8 gives the
identity authority, with §6.5.3's rules over it. It knows no connection, code or signature of a
request: those checks (R9.5 and R9.6, 1, 2, 4 and 5) come before it. No authority uses it yet.

- **One record for one act.** Records 91 to 102 follow the authority's 80 to 90. A record holds the
  signed credential and the signed floor themselves, since a signature made again differs, and a
  replay must answer the same bytes. A key rotation is record 95 alone and a revocation is record 96,
  which disables the machine's enrollment too, so neither can be found half done.
- **An early epoch is a record of its own.** Where a floor comes to list half of its bound, record 99
  follows the revocation's. An authority that stops between the two advances with its next act.
- **A first enrollment takes a key that was never certified**, for that machine or another. R9.5's
  check 6 does not say so; without it an excluded machine's old key could be certified again after
  the epoch has advanced, which §7.10 forbids. The question is with the administrator.
- **An order's identifier** is 16 bytes of a digest over the lineage, the caller and the request's key,
  so a repeated request finds its order. It is no secret: a rotation needs both keys and the code.
- **For the slices to come.** The issuer's machine has to issue to the machines it reaches before a
  revocation that `forcesRise:` says would pass the bound; whether a caller may revoke, order or
  withdraw is the authority's question; and changing the roles of a record has no act yet.
- **The exchange.** `TesseraKeyAsking` and `TesseraIssuerDesk` hold R9.5's and R9.6's two sides, each
  over a block that answers the carrier's exporter. A refusal is an exception whose words stay on the
  issuer's machine: the connection closes and nothing is sent. The asking machine learns the name of
  the key it now holds a credential over, which after a rotation is the whole of the answer. The
  issuer's machine meets its records' newest floor before it answers, and answers no one once its own
  credential has fallen below it.
- **The suite's seam** gains `publicKeyOf:`, `codeOf:secret:` and `isCode:of:secret:info:`, keys and
  secrets by name. The open suite `TS-0` has no codes, so nobody enrolls under it.
- **A floor that is not the held one is verified whatever its sequence** (`TesseraMachineTrust
  meetFloor:issuer:`; changed here). R9.4 lets a side accept nothing before the whole opening has
  verified, and in the steady state both sides hold the same bytes, which cost no signature.

## Implementation notes of slice 7c (tessera-carrier: secured connections, one wait, pending places; TM7; 2026-12-24)

Slice 7c puts slice 7a's carrier on `mt-net`'s connections (F row H8) and builds what H7 asked for.
The node loops, `TesseraChannelLink` among them, do not use it yet: that is slice 7d's.

- **The seam.** `mt-net` has a trait of its own, `Carrier`, a state machine without I/O, and
  `mt-trust` implements it; the host lends the maker (`ServicePool::carry_with`). So `mt-net` links
  no third-party crate, and its tests run the pool against a carrier of a few lines that can be made
  to fail at any point. A process has one initiator and one responder, each made at its first use:
  the certificate's key is made once, from fresh entropy, and never by a process that secures nothing.
- **One lock a connection.** The carrier and the socket are worked together under it, without
  waiting: the socket is non-blocking from `netSecure` on, and an operation waits outside the lock.
  So records leave in the order they were sealed, a record sent in part is finished before the next,
  and a read that waits holds up no write. ADR-024 B.12's limit on a send under Windows does not
  apply to a secured connection for the same reason.
- **What a write counts.** `netWrite` answers how many bytes it sealed. At its deadline the socket may
  not have taken the last of them; they leave with the next operation on the connection, and
  `netReady` asks the system for room while some wait. They cannot be taken back: a record sealed is
  a record the peer counts. *Amended 2026-12-27:* `netReady` also sends itself what waits, on every
  connection it is given, ready or not. It asked the system nothing about a connection that was
  ready, so that where something stood unread on one and nobody read or wrote there any more, the
  last bytes sealed stayed for good, while the peer waited for the end of its message (found on
  Windows under load; `what_was_sealed_goes_out_though_something_stands_unread`).
- **Failure and cut.** After a failure of the carrier the alert is sent, every later operation fails,
  and plain bytes that had arrived and were not read are dropped. A connection that ends without its
  peer's `close_notify` first gives what came before, then fails; it never answers an end of file.
- **`netReady`** answers what the image can act on: it carries handshakes and parts of records on by
  itself. It reports the end of a handshake once, until an operation has seen it, since a peer that
  waits for this side to speak sends nothing. A handle that is not open is reported, as an end is, so
  that a connection closed at its deadline ends the wait instead of failing it for all the others.
  `readyAmong:timeoutMillis:` does not look at what a `NetSocket` has read and kept (`available`).
- **Pending places.** One rule and one count a process. The place is taken before the accept, so the
  65th connection stays in the backlog. A thread that does nothing else keeps the deadlines, on the
  monotonic clock from the acceptance on. `netPending`, a seventh primitive, sets the rule. Main's
  admission (WS-RJ3) stays as it is: ADR-008's amendment compares the two.
- **Rekeying.** The carrier changes a direction's keys at the suite's limit of 2^24 records; `netRekey`
  changes both. `rustls` ends a connection whose peer asks for more than 32 changes without sending a
  byte between them, so `netRekey` does nothing after 16 with nothing written since.
- **`netCarrier`** answers `nil`, 1 or 0, as the host's other primitives answer truths in integers;
  `isSecured` answers the Boolean.
- **Measured** on the administrator's Mac (arm64, macOS), in a release build, untimed: other work ran
  on the machine (load average 30), so these are orders of magnitude. A connection made, secured at
  both ends in one process and closed: 0.48 ms. One direction over loopback in parts of 1 MiB:
  2.9 GB/s sealed, 4.9 GB/s plain. One look at 1,024 idle secured connections: 0.26 ms, which a wait
  repeats 40 times a second, about 1 % of a core. A byte written on one of them until `netReady`
  answers: 0.33 ms. The run is `mt-trust`'s ignored test `measured`.
- **Tests.** In `mt-net` the pool's part against a carrier of the tests' own (13 cases); in `mt-trust`
  the TLS carrier over sockets (10 cases: a handshake in pieces of any length from either side, both
  directions full while keys change, the change at a limit of 8 records, a peer that goes at each
  stage and this side's close at each, changed and replayed records, 64 pending with a 65th, an idle
  and a slow peer to their deadline, tickets, resumption and early data); in the image
  `NetSecureTest` (8 cases) under both executors, two workers, `--level0` and `--level0=broad`. On
  Windows nothing ran: it was linted for both targets. Linux was not compiled.

## Implementation notes of slice 7k (a model of machine trust; TM7; 2026-12-24)

§7.8 leaves machine trust out of its model (L2817: it is assumed, and said to be). The branch adds a
model of its own,
`crates/mt-conformance/tests/tessera_trust_model.rs`, written from
§6.5.3 and §6.5.4 alone and apart from the port (T27), because the floor, enrollment and key
rotation have interleavings that §7.10's cases visit one at a time.
`tessera/docs/checker.md` says what it checks.

Within its bounds the rules as written keep every property checked but one: three credentials of a
machine can stand at once, not the two of L1593 and L1949. Three is the most only if an early
advance begins the rotation period anew and a due rise goes before anything else. The port follows
both rules.

The model also shows what depends on a choice that the text leaves open. Each is a test that asserts
exactly what breaks, so that a decision on the text changes a test and not only a comment. All are
with the administrator:

- **When a machine may be provisioned again.** Once none of its credentials stands; else its new key
  is refused and an honest machine is marked. `TesseraIssuerRecords provision:roles:` refuses before
  that; an operator who will not wait for the floor revokes what stands.
- **Which keys a first enrollment may name, and what the issuer remembers.** Only keys never
  certified, so the issuer keeps the digest of every key that it certified, as the port does.
- **A rotation order's identifier** must be stored with the new key pair, or a crash locks the
  machine out (slice 7h).
- **An omitted revocation** can be judged at an unchanged epoch, and a machine that always refuses
  one is locked out by a correct issuer. Every later statement must carry on a retired suite.
- **A lost master secret.** The model supports one repair, a new secret under a higher number with
  the certified key, the mark and the orders kept. It needs L1880's "first enrollment" to mean that
  of a record without a certified key, since by the number's words a copy of the new secret takes
  the identity at a lapse. It also needs the secret to arrive within a rotation period, or a machine
  with a rotation under way is refused by its peers until it does.
- **The contested mark** can be set by an honest machine's request that a network held back past its
  key rotation.

## Implementation notes of slice 7e, first part (TS-1 and the trust store; TM7; 2026-12-24)

`TesseraSignedSuite` (package `Tessera-Trust`) is TS-1 over `SystemTrust` (F row H8), and
`TesseraTrustStore` (package `Tessera-Node`) is what a machine keeps of its trust. The programs that
make a deployment's keys, and the processes' use of both, come next.

- **The scheme follows from the context string.** An ISSUER is signed by the trust root's SLH-DSA,
  every other record by the composite. No caller chooses, so a root's signature under anything but
  an issuer verifies for nobody. The runtime signs by the scheme of the pair it is told to use; the
  suite refuses a signature of the other length before it leaves.
- **Unavailable is not refused.** A key that is not there, a damaged key file or a host without the
  suite signals `TesseraTrustUnavailable`. It is this machine's failure: whoever was judging a peer
  records no refusal for it. What a peer sent can only fail to verify.
- **Verifying runs in a turn, signing never does.** `trustVerify` is pure; every use of a key is an
  external effect and is refused in a transaction.
- **Recorded before used.** `TesseraMachineTrust` gives a floor or a credential to its recorder once
  it is judged, before it holds it and before those who watch are told. So a machine that stops
  anywhere starts again with at least what it acted on: a floor that closed a channel is not
  forgotten. A test stops the store before each of its records.
- **The store is judged as a peer is.** Its journal (`TesseraTrustJournal`, group `trust`, beside
  the voter's log) holds the signed objects, and opening it verifies each again under the
  provisioned root. Records 110 to 114: provisioning, a key pair's name and public key, an issuer, a
  floor, a credential.
- **Names of key pairs.** The first is the machine's own name, later ones have a number. A name is
  never used twice, and a pair that the runtime holds without a record, made just before a stop, is
  passed over: it is neither taken nor destroyed.
- **No compaction.** The journal grows by one floor for each rise or revocation and one credential
  for each renewal. At ten revocations a period this is some hundred kilobytes a month, against a
  quota of 64 MiB.
- **A store that stopped is not an empty one.** The damage test found that a log damaged in its
  first record answered no entries instead of a fault, in the files' store and in the memory's.
  Nothing was overwritten, since the first write was refused, but a process began as if it had no
  past. Both signal now.

## Implementation notes of slice 7e, second part (the issuing authority and the operator's steps; TM7; 2026-12-24)

The issuer exists as a program from here on: a trust root on a machine of its own, an identity
authority that holds the issuer's key, and machines whose first credential an operator carries to
them. `tessera/docs/deploying.md` has the steps.

- **A class of its own for the authority with keys.** `TesseraIssuingAuthority` inherits every act
  of `TesseraAuthority` and answers five things otherwise: its suite, its credential, the name of
  its key, its floor and records 91 to 102. A simulated world's authority keeps TS-0 and its journal
  as they were, so recorded histories do not change.
- **One journal.** The issuer's records stand among the authority's, so that one replay rebuilds
  both and the epochs are measured on the one clock that goes on over a restart. No record depends
  on two journals: this machine's own credential is recorded by the issuer first, and its trust
  store is brought up to it at every start.
- **Two keys on the authority's machine.** `issuer` signs credentials and floors, the machine's own
  key signs statements; no statement verifies under the issuer's key.
- **The operator's steps are repeatable.** A step that stopped is run again and completes what is
  missing. A test stops the authority's process before each of its changes to the disk. It found a
  start that refused for ever, between the issuer's first record and its own machine's enrollment;
  the start makes that record now.
- **What is compared by eye** is what no signature can show: which trust root a machine is given,
  and which request the root signs. Everything else the operator carries is judged as a peer's
  message is.
- **The trust root certifies one issuer in its directory** and refuses a second request, so that a
  mistake does not make two authorities of one lineage.
- **Issued out of band is on record as such** (`how` 5 in record 94), so that an operator can see
  later which machines never enrolled over a connection.

## Implementation notes of slice 7d, second part (every process speaks over channels; TM7; 2026-12-24)

The voters' wire, the authority's, the callers' and the journal's run on slice 7c's carrier, and the
processes use the keys and credentials of slice 7e. `tessera/docs/deploying.md`
has the operator's side.

- **No unprotected way in.** Every connection of every loop and client is a `TesseraChannelLink`,
  whatever the suite. The tests in one image run the same path with `TesseraDigestSuite`, so there is
  no second path that a mistake could leave open.
- **The channel says who speaks.** The voters' greeting is gone: the peer's machine says which voter
  it is, and a message that names another voter as its sender ends the channel.
- **A node relays no question for a session** (this replaces TM3's and TM4's notes). A channel proves
  its peer to the machine at its other end and to nobody else, so a relayed question would be a
  claim about a third machine without a signature. A caller has a channel to the authority.
- **The callers' server has a Task, a trust and connections of its own.** A write to a caller that
  reads nothing can block, and that must not stop the voter. The server never waits for a home: a
  delivery's reply cell is looked at each pass, one delivery outstanding a channel.
- **A second Task of a machine trusts what the first does and nothing newer.** `TesseraMachineTrust
  facts` hands over the provisioning, the floor and the credential; the copy refuses a floor or a
  credential it does not hold already, since it has no store to record one in first. Slice 7g brings
  floors to it.
- **A process refuses to start rather than run without proof**: no provisioning, no credential that
  stands, a certified key that is not in the key directory, or a node on another voter's machine.
- **A lookup's answer names the credential of the channel** it came on, not a signed statement: the
  authority answered this node itself (§1.2 rule 5, 'The lookup').
- **A supplier's credential is judged at every fetch** under the issuer's key, then its statement
  under it. What that costs is measured with slice 7g, where a floor may change it in between.
- **The committed log is evidence, not service.** It holds what every caller asked, so a node gives it
  only where it was started with `givesEvidence: true`.
- **The gate across processes runs under TS-1.** `tessera_nodes.rs` carries out the operator's steps
  once a run and copies each machine's directories to every case; its six cases pass and the checker
  accepts their four histories. The histories' header names no suite, and the checker judges no
  signature: that the channels refuse is the unit tests', and from slice 7j's second peer on, the
  two-peer run's.

## Implementation notes of slice 7f, second part (enrollment and renewal over connections; TM7; 2026-12-24)

The issuer's records and the requests' codes were slice 7b's and the first part's. This part
brings them to the connections, the operator's steps and the processes (§6.5.3, "Enrollment",
"Renewal", "Provisioning"; edition 16 R9.5).

- **A request to certify a key takes the place of the opening.** `TesseraConnections
  askAt:millis:with:` makes a link whose opening is a `TesseraKeyAsking`; it carries one request
  and one answer, is pending as long as it lasts and never opens. At the identity authority's port
  a **desk** (`TesseraAuthorityLoop`, over `TesseraIssuerDesk`) answers it. Every other port has
  no desk, takes the request for a malformed opening and closes, which is what §6.5.4 asks of a
  machine that does not act as the authority.
- **A renewal is record 10 of the authority's wire**, on a channel, from any role: its answer
  holds the issuer, the newest floor, the credential at the present epoch and the rotation orders
  that name the machine (slice 7h's). The desk's answer and the renewal's go through one judgement
  at the machine, `TesseraMachineTrust`.
- **`TesseraCredentialKeeper` asks**, for every process: at its start, then once in each order
  check interval of ten minutes (Appendix A), on a channel of its own that it closes after the
  answer. It was in the node's loop at first, on that loop's channel to the authority. The journal
  and the callers need the same, a key rotation (7h) will need it once more, and a channel costs
  little every ten minutes, so it is a class of its own that a loop steps.
- **A refused opening leads to an enrollment.** The initiator sends first, and a responder that
  refuses it closes without a word (§6.5.4). So a machine that was away while the floor passed its
  credential is refused and cannot learn why: by the floor it holds, its credential stands. The
  text's "MAY also enroll when it cannot open a secure channel to the issuer" is what helps it,
  and the keeper does so after one refused opening. An enrollment at the same epoch is answered
  with the credential there is, so a needless one costs a verification and no record.
- **The authority certifies only where its process holds the master secret**, and the operator
  makes that secret by a step of its own, not `beginIssuer:…` on the way: a lost one would then be
  replaced unseen, and every machine that had not enrolled would fail without a reason given.
  `expect:roles:` answers the same number until the machine has enrolled, and `forget:` removes
  the derived secret from the authority's machine once it was carried.
- **A machine's secret has the name `<machine>.p<number>`**, so that one of an earlier
  provisioning is not taken for the present one's.
- **The operator hears of a contested machine once** for each time that the mark is set: the loop
  looks before and after it answers a request.
- **Not here:** new epochs and floors while a deployment runs, and with them a floor's way to the
  Task that serves a node's callers (7g, below).

## Implementation notes of slice 7g, second part (a floor that rises while the deployment runs; TM7; 2026-12-24)

§6.5.3's epoch, floor, "The size of a floor statement" and "Exclusion"; §6.5.4's "Ending"; §6.5.5's
"What is held" and "Re-attestation"; §6.4.3 L1720 to L1724. The issuer's records are of slices 7f
to 7h's first part.

- **The authority tells, nobody polls.** A process that has a loop asks for its renewal with
  `[10, true]` and stays on that channel; the authority's loop answers again, unasked, whenever the
  epoch, the floor or its own credential changed. The order check of ten minutes stays as §6.5.3 has
  it, and is what helps when a channel died unseen. A process without a loop, a caller's or an
  operator's, asks once and refreshes when it is refused.
- **A renewal's answer carries the authority's own credential.** A statement names the credential that
  signed it, and a machine verifies it by that one (`TesseraMachineTrust authorityNamed:`), so it
  has to know it before the statement comes. The trust store keeps the authority's credentials that
  stand as record 115 (`TAUT`): a lease or a session signed under the last epoch is good until the
  floor passes it. A home and a lease holder therefore hold several signers, not one.
- **One order inside a node.** `TesseraNodeLoop tellTrust` runs wherever a step of the loop may have
  changed the trust, before anything goes on to a home or to the lease holder. So no home evaluates
  under a floor older than one its node has acted on, and a home whose mailbox is full gets nothing
  else until it was told. What crosses is `{ signed floor. signed credentials }`, bytes in read-only
  arrays: a home judges them itself. A floor may reach a machine before the authority's next
  credential does. Then none is told, and a home and a lease holder judge those they have under that
  floor, so that a lease ends with its signer whether or not a successor is known. What a replica
  trusts is not applied state: one that starts again from a copy of its home keeps its floor.
- **The callers' Task has a trust of its own, kept equal to the loop's** (`TesseraSharedTrust`). A
  trust object belongs to one Task, and one alone may write the machine's record. The loop hands
  over what changed; a newer floor that a caller brings goes the other way, and the Task waits until
  the loop has recorded it, two seconds at most, before it acts on it. Otherwise a node could refuse
  a peer, stop, and accept it again after its start. A hand-over that was under way when the Task met
  a newer floor may be refused under that floor; the Task passes it over, and the loop's next one
  follows. The loop watches the Task: if it fails, the process ends, since a node that serves no
  caller would look well to its group.
- **A channel is replaced before the floor ends it** (`TesseraKeptLink`, `TesseraConnections
  isBehind:`): §6.5.4's SHOULD. The successor opens beside the channel, which closes once the other
  is open. The link to the journal's process waits until no call is outstanding on it, since an
  effect whose answer is lost is unknown to its leader.
- **A revocation that finds the list full waits.** It raises the floor, and a machine that has not
  yet opened a channel under the newest epoch would have to enroll. The authority excludes the
  machine at once, begins an epoch where the rise needs one, tells everybody who stays, and signs
  the floor as soon as each of them has come again, or after the opening deadline of ten seconds.
  Everything else is served meanwhile. A run across processes found nobody in reach enrolling.
  Several that wait together are carried out in their order. After one has raised the floor, the
  next prepares its own rise, with the same time for the machines in reach; and one whose operator
  an earlier act revoked is dropped, though it had arrived before (§6.5.4, "Ending").
- **An operator is a caller whom the authority was told to obey** (§6.3): no role of edition 16 stands
  for one, and a caller's credential already says who speaks. None is obeyed unless the process is
  started so. A revocation's key is the identity it names. The secret of a machine that is expected
  again is written on the authority's machine and never crosses the wire.
- **The decoded floor is kept** in `TesseraFloor` beside its bytes: at 1,024 revocations a decoding
  took 8 ms, and every credential met and every record staged asks.
- **A link waits for no peer when it writes.** `NetSocket write:` waits up to 30 s until the peer has
  taken every byte, so one machine that stopped reading could hold a leader or the authority that
  long. `TesseraChannelLink` keeps in order what the connection does not take at once, and the
  loop's next passes send it on. A peer that takes nothing for ten seconds, and a frame that would
  make more than 32 MiB wait, end that link alone. Two rules keep the queue short. A message between
  replicas is left out while 1 MiB waits, since its sender repeats it. A peer that made the
  connection is not heard while 1 MiB of answers waits for it. The bounds are the port's own; the
  profile names none. The text sets no bound for a peer that stops reading an open channel.
- **What is scaled in a run** (Appendix A): the rotation period, 60 s at least, and the bound of 1,024
  revocations. The authority writes both; the case across processes runs with a bound of 2.
- **Not here:** a machine's change of its key pair (7h); an act that changes the roles of a machine
  that stands; a trust journal that drops the floors it no longer needs.

## Implementation notes of slice 7i (certifications signed once, and the sizes of signed objects; TM7; 2026-12-24)

- **A closed run is certified once** (T65; `TesseraAuthority signedOnce:about:body:do:`). The
  authority keeps the statement of each maximal run of closed sessions (type 3) and gives the same
  bytes to whoever asks until the run grows. A close answers the certification of the run that holds
  the session, where it answered one of the session alone (type 2) before: §1.5 takes either, and a
  home covers the whole run at once. The first run of `closedRunsFrom:limit:` is whole, since cut at
  the ID that a caller names it would cost a signature for each ID. What expires is signed when a
  home asks for the runs, not when it expires. An issuance stated anew is kept for its session until
  it closes, and a lease's statement for its request until Δ_guard has passed.
- **In memory alone, and under one credential.** What was signed under a credential that is not the
  authority's present one is given to nobody: all is forgotten when the credential changes, and
  signed anew when next asked for. The journal keeps none of it, so a start costs one signature for
  each run that somebody asks for. A machine that holds an earlier statement goes on verifying it as
  long as the floor lets its credential stand.
- **What a request costs the authority**, in signatures and verifications, counted over channels on
  loopback (`TesseraSigningCostTest`, `TesseraCountingSuite`):

  | Request | First | Again |
  |---|---|---|
  | an enrollment whose code fails | 0, 0 | 0, 0 |
  | an enrollment | 2, 1 | 1, 1 |
  | an opening by a machine of the same issuer and floor | 1, 2 | 1, 2 |
  | the deployment's facts; a further range; a lookup | 0, 0 | 0, 0 |
  | a session | 1, 0 | 1, 0 (another session) |
  | a session's statement anew | 1, 0 | 0, 0 |
  | a close of an open session | 1, 0 | 0, 0 |
  | the closed runs, at most 64 | 0, 0 to 64, 0 | 0, 0 |
  | a lease | 1, 0 | 0, 0 |
  | a renewal, once an epoch and machine | 1, 0 | 0, 0 |
  | an operator's account or exclusion | 0, 0 | 0, 0 |
  | a revocation | 1, 2 | 0, 0 |

- **What bounds the signatures** (§6.3). For closed sessions: one for each session closed, and one
  for each run and credential. Two requests cost a signature each time. An opening and an enrollment
  take the authority's proof, after the peer's own has verified, so that a stranger gets none and
  costs four verifications at most, of an issuer, a floor, a credential and a proof, the first that
  fails ending the connection; 64 pending connections and the opening deadline of ten seconds bound
  how many run at once. And a new session is a new statement and a record: at most 100,000 are open,
  but the text bounds no rate at which a caller opens and closes them. The memory is bounded with
  the open sessions: a statement takes about 3.5 KiB, one for each run, of which there is at most one
  more than sessions are open, and one for each open session stated anew. With 100,000 open sessions
  that is some 350 MB for each kind at the very worst.
- **A home verifies a certification once** (`TesseraHome verified`): it verified the same statement
  at every answer before, which a test showed. It keeps the digests of what verified, 4,096 at most
  and then none, and forgets them when the floor rises or the authority's credentials change. A
  session's issuance is not among them: the session's record stands for it.
- **The sizes, with the signatures of TS-1** (`TesseraTrustSizesTest`; §7.10; Appendix A). Under a
  floor of 1,024 revocations, 54,596 bytes, and for a machine whose credential is the largest that
  the port signs, 9,473 bytes: an opening 85,830, an enrollment's answer 91,222 (by its parts), a
  renewal's answer 87,704, each far below its bound of 131,072 bytes or a frame's 16 MiB. An opening
  of exactly 131,072 bytes is accepted over a connection, and a length one byte over it ends the
  connection.
  The statements of types 2, 3, 13 and 14 take 3,473 to 3,539 bytes, one of issuance 4,477 for a
  caller's name of 1,000 bytes: below the 4 KiB of evidence for what a supplier signs, and the 64 KiB
  of a control record.
- **A machine's identity and roles take at most 4,096 bytes**, encoded (`TesseraProfile
  machineBound`; `TesseraIssuerRecords provision:roles:`). The port's own bound: Appendix A gives a
  size for the largest opening and none for the names in a credential, of which one long enough
  would keep its machine from opening any channel. The deployment's identifier stays unbounded.
- **No staging reply is relayed.** §6.5.5 asks for a signature on a supplier's statement when it is
  relayed, and lets the secure channel stand for it when the stager fetched it itself. All homes of a
  deployment are in one group (T52) and each node runs a replica of each, so a stager is supplied by
  its own node, and nothing relays. The record (R9.3, type 14), its vector (TS-STMT-03) and the
  judgement are there: `TesseraHome verifiedBundle:staging:fetch:` asks nowhere who delivered an
  answer, and refuses what a relay changed
  (`TesseraSupplierTest>>testARelayedReplyIsJudgedByItsStatement`). The home asks for the signature
  of every answer with objects, a direct one too. §6.5.5 allows that (an answer on its own channel
  "MAY" rest on it), and §7.10's "Direct and unsigned" does not.
- **What a second group will need**: `TesseraNodeLoop groupOf:` to place a home in another group;
  the way of a fetch to one of its nodes, and the role that admits it there; the answer's wire form
  with the supplier's statement and credential; and either that signature on each answer or the
  judgement of a direct one by its channel.

## Implementation notes of slice 7h, second part (a machine changes its key pair while it runs; TM7; 2026-12-24)

§6.5.3's "Key rotation", steps 1 to 7, and what it "keeps" and "answers"; edition 16 R9.6; §7.10's
cases of a rotation. The issuer's transition is of 7h's first part, the channel to the authority and
the wait before a floor rises are 7g's.

- **Two records at the machine.** 116 (`TROT`) has the order's identifier, the new pair's name and
  public key and the old pair's name, and is written before anything can ask for the new key; 117
  (`TEND`) says that an order was answered with the old key. The credential's own record (114) over
  the new key ends the rotation too. While one is under way the store makes no other pair and
  refuses to enroll: an enrollment over either key would be a conclusion drawn from silence. A
  higher provisioning ends it. A process that stops between making the pair and the record leaves a
  pair that nothing names; its name is passed over and it stays in the directory.
- **In place of the renewal.** A renewal may say so in a third field, `[10, stays, true]`: where an
  order names the machine, the answer is its present credential and the order, and issues nothing,
  so that a machine which was about to renew puts one revoked credential on the floor's list and not
  two. After an attempt that failed the machine asks for a plain renewal: it does not lapse over a
  rotation that cannot be made.
- **The old pair goes last.** It is destroyed when the loop holds the new credential and the Task
  that serves a node's callers took it over (`TesseraSharedTrust isTaken`), or at the next start.
  The Task counts what it took: a hand-over that its floor refuses leaves the queue and is not
  taken, and the Task still shows the credential before it.
- **A rotation that forces the floor up waits as a revocation does**, but without an answer: the
  request is refused, nothing is recorded, and the machine asks again, for an opening deadline at
  most. In reach is also a machine whose channel ended a moment ago. A machine that changed its key
  is just then without a channel, and without this rule the last of five that rotated at once under
  a small bound made the first enroll again. The rule holds for a revocation's wait too. Rotations
  and revocations that wait together each prepare their own rise: a rotation does so with every
  request, and has its time again when the epoch moved on.
- **An epoch begun early comes before the rotation's credential**, which is therefore at the current
  epoch (§6.5.3, step 5), and needs no renewal after it.
- **An operator orders once.** `rotate:` looks for an unused order first, and its request has a
  random key, since a second rotation of the same machine is another act. `withdrawOrder:` has the
  order itself as its key.
- **The authority's machine** rotates in the issuer's turn, once a second, by the same records and
  without a request to itself. Its channels end by its own floor; leases and sessions are stated
  anew by what 7g built, and what 7i keeps signed goes with the credential. A directory of keys that
  fails leaves the order unused, is told to the operator, and does not end the process.
- **A channel that ended is opened again at once.** `TesseraKeptLink` counts its wait from the last
  attempt and not from the end, so that a rotation costs a link one opening and no pause.
- **Seen across processes:** three nodes, the leader among them, and the authority's machine change
  their keys under a caller that commits every 40 ms, with a bound of four revocations. Nobody
  enrolls again. The longest commit took 1.1 s while the nodes changed their keys and 2.6 s after
  the authority had changed its own, in one run on a machine with other work. The second was an
  election, traced in slice 7z and mended there: every lease signed under the old credential ends.
- **Not here:** the change of the issuer's key and of the trust root's; an act that rotates a whole
  fleet at a rate; a machine without an enrollment secret, which has to be provisioned again.

## Implementation notes of slice 7m (a leader that hears nobody steps down; TM7; 2026-12-24)

§2.1's elections, on a path that carries one way and loses the other, which slice 7l's relay showed
between processes: a leader that its followers heard, and that heard none of them, stayed. It
committed nothing, and its heartbeats kept the others from an election. Both rules are standard
Raft's; nothing durable and no message changes.

- **A leader steps down for want of answers** (`TesseraRaftNode isAnsweredWithin:`, `quorumRounds`),
  in memory and in its term, as one without a lease does: once it has sent as many heartbeats as the
  longest election timeout has, and one more, and no majority answered one of them; under the node's
  timing 41, in about four seconds. It counts heartbeats and not time, so that a process that stood
  still judges by what it sent since.
- **A voter that hears a leader leaves a request for a vote unread**, whatever its term
  (`hearsLeaderAt:`), and so does a leader whom a majority answers. Without this the first rule does
  harm: the voter that hears nobody campaigns in one term after another, and each ended the term of
  the leader that the others had elected. When the path is whole again its later term still ends
  the leader's, once.
- **Patience is part of a group's timing**, its fifth element. Two cases of the specification want a
  leader that no majority answers for longer than an election timeout: §7.3's late knowledge of a
  commit (every answer held back for 65 seconds) and §7.2's failure from a deposed leader (cut off,
  and asked by a caller after another leader committed). They, and the cases that slow every answer
  by seconds, run with 200 or 2,000 unanswered heartbeats (`TesseraGroupCase patientTiming`); every
  other case runs with the port's default.
- **Seen in the simulated group** (`TesseraWorldTest`; the world's fault `#lose`): under the loss of
  either way the group has one new leader, which keeps its term while the path stays broken.

## Implementation notes of slice 7l, first part (addresses beyond loopback, and a relay in the path; TM7; 2026-12-24)

Decision T70; §6.5.1, §6.5.4, §7.10; ADR-008's last amendment has the network policy. It amends T32:
a grant names a loopback port, or an address with its port. Everything here ran on loopback. No
listener was opened on another address yet, and no second machine was used.

- **Who keeps the rules.** `mt-net` knows from a connection's two addresses whether it leaves
  loopback, and then lets nothing but a carrier use it. A test may hold a loopback address to the
  same rule (`ServicePool::expose`), which can only make it stricter, and that is how the rule is
  tested in every check. With the rule taken out, that test fails.
- **A place** is how TESSERA's processes name each other: an integer, a port of loopback as before,
  or a string, an address with its port: `'192.0.2.7:7401'`, `'[2001:db8::7]:7401'`
  (`TesseraConnections class >> addressAndPortOf:`). `TesseraNodeMain`, `TesseraAuthorityMain`,
  `TesseraJournalMain`, `TesseraCredentialKeeper`, `TesseraAdministrator` and `TesseraNodeCaller`
  take one wherever they took a port, and the two may be mixed. The selectors keep their names. A
  place is no identity: who answers there is what its credential says.
- **A loop waits for no connection.** `connectTo:…millis:` waited, which on loopback is nothing, and
  over a network a round trip, or its whole time where nobody answers. A leader would have missed
  its own heartbeats for a peer that is switched off. Now a link is there at once, over a connection
  that is begun (`netConnectBegin`), and fails later if nobody took it (`isUntaken`), which is not
  reported: a peer that is down is normal. A node gives an attempt two seconds. `std` has no connect
  that does not block, so each attempt has a thread for its time, 64 at most. The clients that ask
  and wait (`openTo:…millis:`) still wait.
- **The relay** (`crates/manytalk/tests/tessera_harness/relay.rs`) stands between every two
  processes of a run and holds no key. It counts, records, delays, throttles, stalls, cuts, repeats,
  exchanges and alters, by the outside of the carrier's records. The cases are `tessera_relay.rs`'s
  (`tessera/docs/testing.md`, "A relay in the path"), and they hold.
  `tessera_nodes.rs` and it share one harness (`tessera_harness`).

**What the relay found.** Two rules were missing, neither of which lets anything false be said. Each
has its test, and both are built since (slice 7m, above, and slice 7n, below).

1. *A leader that hears nobody but is still heard did not step down.* If only what its peers send
   was lost, its heartbeats went on and kept them from an election, while it could commit nothing:
   the group stood still until the path was whole. It happens where a machine's incoming connections
   are blocked and its outgoing ones are not (`a_leader_that_hears_nobody_steps_down`).
2. *No channel was given up for silence.* A path can forget its connections without telling either
   end, as a firewall does that starts again. Then both ends kept the channel until the system's
   buffer was full and nothing was taken for ten seconds, or the system gave the connection up. A
   voter's heartbeats are some 50 bytes, so that took minutes, and the voter was cut off meanwhile
   (`a_path_that_forgot_its_connections_is_opened_anew`). For the same reason a caller waited up to
   60 seconds for an answer on such a channel before it asked another node (`TesseraNodeClient
   answerMillis`).

**What the cases cannot show here.**

- *M2-01* asks that the harness know every key of the run. The keys of the channels never leave the
  processes, so the recording is searched for the private keys, secrets and credentials that lie in
  files, for the markers, the machines' names, and the identifiers.
- *One machine* has no round trip, loses no packet, and answers for every address of its own. So two
  machines must show: a connection that takes a round trip to make, while the loop goes on; one to
  an address where nobody answers at all, which here only a stalled relay stands for; the system's
  own repetition of lost packets; and what each system's firewall asks.
- *M1-04 to M1-08* need a listener on an address that the network reaches. They are written, and run
  where `TESSERA_NETWORK_ADDRESS` names an address of the machine; otherwise they say that they were
  skipped. What of them loopback can show runs in every check: that the plain bytes of the case do
  arrive on loopback, that a listener on one loopback address does not answer on the other, and
  M1-08 whole, the third party put in the place of a peer by the relay.

**What the program for several machines will need** (`tessera/tools/machines_run.py`; the cases
M2-11, M2-12 and part 4):

- *An inventory* outside the repository: for each machine how to reach it, its system, its directory
  for the run, the address to listen on, and its ports. The report numbers the machines and names
  none.
- *The same program on each machine*, built there from one commit, its image too; the manifest
  identities compared (M3-12).
- *The operator's steps apart*: each machine makes its keys itself, and only public files and each
  machine's own enrollment secret are carried, as `tessera/docs/deploying.md`
  has it. The harness here copies directories instead.
- *Starting, stopping and killing by exact process id*, the id written by the process that started
  it, and a deadline on the machine itself, so that nothing goes on when the program loses its way
  to it.
- *A clock for the histories.* The checker reads one time line. The caller's own clock gives it
  where one caller runs; the journal's calls (§7.3) are noted by another process on the same clock
  today.
- *The relay as a program of its own*, to stand on a machine between two others; today it is a
  module of the tests.
- *The administrator's agreement* to a listener on each machine, for the time of a run, and somebody
  at the machines for the cable, the sleep and the clock (M3-04 to M3-06).

## Implementation notes of slice 7n (a silent channel is given up; TM7; 2026-12-24)

§6.5.4 ("Ending"), §1.4; slice 7l's second finding, above. TESSERA leaves the wire beneath its
messages to the port, and the time after which a peer counts as gone too.

- **The sign is no frame.** It stands where a frame may begin: four bytes that give a length no frame
  has (`TesseraFrames sign`, FF FF FF FF), and nothing behind them. An empty payload was taken: it is
  a frame like any other, and its owner would be given it. The sign has no checksum, since the carrier
  authenticates it as it does everything else and it says nothing but that its sender lives and
  reads. `TesseraFrameReader` passes over it. No record of the reproducibility part changes, nor the
  frames of the run of two peers, which are that run's own.
- **One rule, in `TesseraChannelLink lookAt:`, for every role.** What the side that made a connection
  says stands *unanswered* from its first bytes until any byte comes back.
  - *The accepting side* gives a sign at the second look that finds it so: one to two seconds after
    the bytes came. What it writes of its own takes the sign's place, so that a request answered at
    once costs nothing. Part of a frame counts, or 16 MiB on a slow path would end the link that
    carries them.
  - *The making side* ends the link at the eleventh look that finds it so: ten to eleven seconds after
    it wrote. What it writes meanwhile begins no new count, else a voter's heartbeats would keep a
    dead link for ever.
- **Looks are counted, not time.** A link looks once a second at most. A process that was stopped for
  an hour has made one look in it, and reads what came meanwhile before the next.
- **Why the accepting side ends nothing.** It cannot open the link again, so it would gain a place in
  a pool and no more. And the clients that wait (`TesseraWireClient`) step nobody between their
  requests, so a server that waited for a sign of theirs after each answer would end every idle
  caller, or they would have to give one with each answer, at the price of a record and a pass of the
  server's loop for each request. So a sign goes one way, and the making side gives none.
- **Who steps the links.** A loop's connections look at all of them once a second (`TesseraConnections
  tendAt:`), those too that are paused while a home works on a request, or held back because the peer
  does not read. A client that waits looks for itself (`nextPayloadWithin:`). A link of this machine's
  on which something stands unread is not silent, and is left out.

**A process that works for longer than ten seconds.**

- *A node* and *the callers' Task* go on with their passes while a home works, and *the authority*
  while an operator's act or a rotation waits for the machines to hear of it (up to ten seconds, slice
  7g): the sign goes out, and the rule leaves the request alone from then on, however long it takes.
- *The journal* and every answer that one pass gives by itself, as a node's log to a caller, are
  worked out within the pass. One that took more than ten seconds would lose its link, and the maker
  would ask again. None comes near that.

**What the cases show** (`tessera_relay.rs`, a debug build beside other work): a cut-off node's
channels were opened anew 9 to 14 seconds after the path forgot them, ten to eleven after the first
message that nothing answered; a caller had its answer after 22 seconds, having asked two nodes over
channels that were both forgotten. Each channel is found out by itself, so a caller that waits for
one node after another pays the ten seconds for each.

**What stays.**

- *A path that forgets a connection after the sign and before the answer*: nothing is outstanding by
  this rule then, and a caller waits its 60 seconds as before (`TesseraNodeClient answerMillis`). It
  takes a request that a home works on for more than a second. A sign repeated for as long as the
  answer is owed would close this; it needs the owner of the link to say that one is.
- *The other half of a forgotten channel* stays with the side that accepted it, for a time: the
  system never ends it where nothing is written on it, and it keeps its place. So each process that
  accepts has a rule of its own. A voter's is closed by the same voter's next channel
  (`voterConnected:`), a caller's after ten minutes without a request. At the authority a machine
  stays on its newest channel alone (`TesseraAuthorityLoop renew:staying:rotating:`), so that a
  revocation that raises the floor waits for no dead one; and the authority and the journal close a
  channel on which its maker said nothing for thirty minutes, three order check intervals
  (`TesseraConnections endIdleAfter:`). What the accepting side writes itself does not count there.
- *A channel that is idle when its path is forgotten* is found out at the next message of the side that
  made it. What the authority tells unasked is lost on it, and the machine hears of it with its next
  question, ten minutes later at most (Appendix A, "Order check interval"), or from the next peer that
  opens a channel to it.

## Implementation notes of slice 7z, first part, the cases in one process (TM7; 2026-12-24)

Tests, and one repair; no layout, message or rule changed.

**What the reading of §7.10 against the tests gave.** A case that the tests name is not yet a case
that they assert. Most sentences without an assertion were of two kinds: that something does *not*
happen (nothing read after a length over the bound, no signature verified, no mark set, nothing
listed), and that the record or the machine is as it should be *after a restart*. The new cases
assert these at the record, the count or the bytes, and not by the absence of an error.

**The new classes.**

- `TesseraForcedRiseTest`: twice as many machines out of reach as the issuer has pending places.
  `TesseraFewPlaces` is `TesseraConnections` with four places, because the rule for pending
  connections is one for the process and every listener of a test must ask for the same.
- `TesseraEnrollmentCasesTest`, `TesseraPendingConnectionTest`, `TesseraDeskCostTest`,
  `TesseraLargestFloorTest`, `TesseraUnsignedStatementTest`: enrollment and rotation with a second
  party, connections that are not open channels, what a refusal costs, a stop inside the largest
  floor, and statements without their signature.
- `TesseraRotationUnderBacklogTest` (the home, in the simulated world) and `TesseraJournalTrustTest`
  (the journal, over channels): §7.10, "Rotation under backlog". The world's floor passes its
  credentials by revoking them at one epoch, since its credentials know no second one; over channels
  the epoch turns twice.

- `TesseraIsolatedQuorumTest` and `TesseraRotatingFleetTest`, on node loops in real time, with
  `TesseraOperatedAuthorityLoop`, the authority's loop for a test in another Task that places orders,
  reads the issuer's records, or has it revoke everything. The isolated voters are cut off by the
  authority's closing its connections before it revokes, and by the third voter's stopping: a third
  voter that had heard of the floor would carry it to them in its next opening.
- `TesseraSupersededStatementTest`: statements of types 1, 10 and 14 after their identifier was
  superseded, judged by the home's state digest and by what a staging holds.

**What the port's form of a case differs in.** A registration at the journal carries no signature of
its own: the channel says which replica offers it. "The same association under a credential of the
earlier epoch" is therefore an opening under that credential, which the journal refuses. No home takes
a code publisher's statement (type 10): its manifest is a digest of its configuration. So the newest
is refused like an older one, at each of the three places where a home takes a statement.

**A leader waits for its next lease in its role.** §6.4.3 counts one round of lease requests for every
home where the floor refuses the credential that signed the leases, as at each rotation of the
authority's key, and §7.10 asks for a commit within that round. In the port an election came on top: a
leader without a live lease stepped down at once (TM4's slice 4f, Q3), and its next lease, some 30 to
500 ms later, found it a follower. Now it **pauses** (`TesseraRaftNode isPaused`):

- It writes nothing, sends nothing and hears nothing, as a leader does that is cut off for a moment, and
  looks for its lease with each heartbeat that would be due. The first heartbeat under the next lease
  asks the followers again for whatever they answered meanwhile. Nothing is committed on what came
  while it had no lease.
- After the shortest election timeout without a lease it steps down in memory, as before. A follower
  that heard its last heartbeat stands for election no earlier than that in any case, so that another
  voter's election is not put off by the pause; and one that is elected meanwhile, by voters that have
  leases, ends the pause with its first message under a lease.
- What its homes propose meanwhile waits in the voter's owner and is appended in the same term, or is
  answered lost where the leader steps down (`TesseraNodeLoop pause:reply:`, `TesseraWorld
  proposePausedOn:`). A home has one unresolved entry (§1.2), so that one proposal a home waits at most.

The fence is what it was: without a live lease nothing is written and nothing reported (L1720). The
rule that changes is the port's own, not the text's. Longest time without a commit after the change of
the authority's key, two homes, one machine, 2026-12-24, elections after 2 to 4 s: 2.5 to 4.0 s before,
0.27 to 0.36 s in three runs after. `TesseraLeaseTest>>testLeasesThatEndTogetherCostNoElection` has it
in simulated time, over the world's fault `#endLeases`; four variants that break the rule and three
that break the waiting are each caught by a test.

**Where memory can be read.** `RuntimeDiagnostics collections` tells the words that survived a
collection, of the whole heap. Under the parallel executor other tests fill it at the same time, so
that `testMemoryDoesNotGrowWithTheConnectionsTried` reads it under the reference executor alone and is
skipped elsewhere.

**Found, and mended.** `TesseraConnections advanceAt:` took a refusal and a network error of an
opening, and not `TesseraTrustUnavailable`, which says that the machine's own pair is gone or its
directory of keys fails. The error left the loop's pass. A machine whose pair was lost while its
credential stood at the floor it held opened under that credential first, and did not get as far as
enrolling; and one whose directory failed for a moment lost its loop to the next peer that called. Now
such an opening ends alone (`testALostKeyPair`, `testAnOpeningThatNobodyCanSign`). At the issuer's desk
a signature that fails changes nothing, since the issuer signs before it records. A floor or a
statement that the authority cannot sign outside an opening still ends its process, as a journal that
fails does.

**A wait counted in rounds is no wait.** `TesseraIssuerTestCase>>stepUntil:` gives up after 2,000
rounds of 5 ms at most. A channel that holds what nobody reads ends each of them at once, and 2,000
are over in about four seconds, less than the five that a refused keeper may rest. The cases above
one keeper's rest wait by the clock (`TesseraForcedRiseTest>>stepUntil:`).

## Implementation notes of slice 7z, first part, the cases across processes (TM7; 2026-12-24)

§7.10; §6.5.3, §6.5.4, §6.4.3 mechanism 3; Appendix A. The cases stand in
`crates/manytalk/tests/tessera_gate.rs`, over the harness and the relay of slices 3d and 7l. No rule
of TESSERA was changed for them. What a run needs beside them:

- **The bound of a node's callers can be given** (`TesseraNodeMain callerChannels:`), since a case
  cannot open 1,024 channels in a moment; the node reports it in a line (Appendix A). The channels
  with other voters are counted by the connections of the node's loop, those with callers by the
  server's, each with pools of its own (`TesseraChannelPools`).
- **A node tells the events of its loop** where it is asked to (`tellsEvents:`), and a caller says
  what was delivered for a commit of half a second or more (`TesseraNodeCaller deliveriesSince:`).
  Without them the pause below had no cause that one could read.
- **A period below 60 seconds is a test's**, and the authority's process says so
  (`TesseraAuthorityMain class>>runAuthority:obeying:period:bound:testing:`). `period:bound:` goes on
  refusing it.

**The search for keys** (`tessera_harness/keys.rs`). It looks for every sixteen bytes in a row, at any
place, of each private key and secret: as they are, in hex, in base64 at each of the three places a
byte can have there, and as a ByteArray prints. The public part of a key is left out, as it stands in
every credential. The keys come from their files, at which a thread looks every 50 ms, for a rotation
destroys the old one; so a key that lived for less is not looked for. The keys of a channel are in no
file and cannot be known here. What stands compressed or enciphered would not be found; the journal,
the files of the store and the image are neither.

**What the cases found.**

- *One count of pending connections stands for a machine*, over all its ports, as §6.5.4 has it. So 80
  silent connections at the callers' port delay the opening of a voter as those at its own port do:
  a voter that was cut off had its channel again at its second attempt, once the first silent ones
  had met their deadline. The commits went on without it.
- *A machine from a backup* ends before it opens anything towards a peer, and says that it does not
  hold the key of its credential. With the authority in reach it connects there first, and cannot
  sign that opening. Before the repair above, that error ended the process, under the words "cannot
  sign with the key 'node-2'".
- *A rotation period lasts longer by other clocks where the authority crashed in it*, by the time it
  was away and by what its clock lost: it begins again at the largest reading that a record holds, a
  minute before the crash at most. The reading that begins an epoch (record 99) was not among those,
  so the clock could stand behind the beginning of the epoch at which it issues: in one run by six
  seconds, and a period of 12 s took 26. Nothing was refused too early for it. It counts since slice 7o
  (`TesseraIssuingAuthority apply:`).
- *A voter whose path takes connections and ends them* reads this as a refusal and asks to enroll;
  the authority away behind a relay looks like that. It enrolls once it reaches the authority, with
  nobody's help, or finds its credential good.
- *A voter that was away for a period has to catch up before its vote counts.* The leader sent it
  eight entries at most with each heartbeat (`TesseraNodeLoop defaultTiming`) and none on its answer
  (since slice 7o the next eight on its answer):
  240 entries took 5.2 seconds in one run, 30 rounds of 170 ms, of which the voter wrote for 60. Where
  another voter is lost in that time, a commit or a strict read waits for as long: 1.7 to 5.7 s with
  periods of 12 s, 13.7 s in the one run with 60 s, whose rounds took 0.4 s; why was not traced.

**The pause after the authority's own rotation** (slice 7h, "The longest commit took … 2.6 s"). It
comes again, 3.4 and 4.3 seconds in two runs, and its cause is an election. The floor that refuses the
authority's old credential refuses the lease that was signed under it (§6.4.3). In the second run the
leader heard of it 0.38 s after the change, stepped down in the same pass, since a leader without a
live lease does (`TesseraRaftNode timeout:random:into:`), and had its next lease 0.48 s later. By
then nobody led, and nobody stood for election before a timeout of 2 to 4 seconds ran out: the same
node led again 3.5 s after it had stepped down. The caller's machine adds to it: the floor passed its
credential too, and it was enrolled anew, for about a second. Where a leader without a lease was
left in its role for up to a second (an experiment, not kept) there was no election, and the longest
commit there took 2.2 s, about half of it the caller's. The pause is mended since (6c8f5e8b5; the
notes of the cases in one process): a leader without a live lease waits in its role, writing and
answering nothing.

## Implementation notes of slice 7o, what the tenth draft asks (TM7; 2026-12-24)

**The session rate** (§1.5 L824, §7.3 L2556). The authority issues at most as many sessions to one
caller in any minute as the deployment's rate says, and refuses a further request with
`LimitExceeded(sessionRate)` (`TesseraSessionRateExceeded`), having signed and recorded nothing.

- *The minute slides*, on the authority's clock: it keeps who had a session in the last sixty seconds,
  in the order of issue, and a count for each caller, and forgets both as the minute passes. What it
  keeps is bounded by what it issued in a minute, whoever asked. A session that was closed counts, since
  its issue and its close are what the rate bounds.
- *Nothing new is recorded for a session.* The records of issuance (84) carry caller and reading, and a
  replay rebuilds the minute from them. The authority's clock stands still while it is away, so a restart
  gives nobody a fresh minute.
- *The rate is a fact of the deployment*, one record of the authority's journal (105), which the operator
  states on the authority's machine (`TesseraTrustSetup sessionRate:`) and the authority's process says
  at its start, for the report. Until it is stated 600 a minute hold, a value of the port's
  (`TesseraProfile sessionRate`): the text leaves open whether the profile fixes one (§0.5).
- *Requests that sign nothing are not counted*: a session stated anew, a close asked for again.

**A voter that was away catches up batch after batch** (`TesseraRaftNode acknowledge:from:into:`). An
acknowledgment that moves a peer on, and leaves it a whole batch or more behind, is answered with the
next batch at once; before, each batch waited for a heartbeat. A peer that lacks less is served as
before: with several homes the entries under way are such a lag, and an answer to each acknowledgment
would send them twice.

**A peer that does not read** (§6.5.4, L1983; §7.10). The bounds of slice 7g, 1 MiB and ten seconds, are
the profile's since the tenth draft, the unsent bound and the stall time, and the rule names no side. So
the side that made a channel does not read either while more than the unsent bound waits on it
(`TesseraConnections holdsBack:`); slice 7g held back the accepting side alone. A sign of life may then
lie unread, so the making side counts no silence meanwhile (`TesseraChannelLink lookAt:`, slice 7n): a
peer that is gone takes nothing, and the stall time finds it. What a side holds is at most the bound and
one message, since a node reads no further delivery on a channel before it answered the last, and leaves
messages between replicas out while a link is crowded; the 32 MiB at which a link ends remain as the last
stop.

## Implementation notes of slice 7o, the issuer's part: a new secret (TM7; 2026-12-24)

§6.5.3, "A new secret", "The enrollment record" and "Exclusion"; §7.10; Appendix A, "Credentials". The
draft's other new rules held already (slices 7e to 7n) and are cited where comments spoke of a reading of
the port's.

**The act** (`TesseraTrustSetup replaceLostMasterSecret`) is an operator's step on the authority's
machine while its process does not run, as `expect:roles:` is.

- *One record* (`ASEC [103]`) raises the number of every enabled record. It names no machine: which records
  were enabled follows from the records before it, so a replay raises the same ones. A disabled record
  keeps its number; only provisioning enables it, under the next one.
- *The numbers go up before the master secret is made.* A stop between the two leaves numbers that nobody
  has a secret for, and the step raises them once more when it is run again. The other order would leave a
  new master under the old numbers, and the step could not tell that anything was left to do.
- *Where it refuses.* A master secret that is there stays: the step then writes the files again if numbers
  were raised before, which completes one that stopped, and refuses otherwise. It refuses, too, in a
  process without a directory of secrets, where each would seem lost (`TesseraTrustSuite keepsSecrets`).
  `makeEnrollmentSecret` refuses once the journal shows that a secret was given out: a new master under the
  old numbers would void secrets without a word. No other step makes one.
- *The authority's own machine* has a record, since the issuer certifies itself by it, and that record's
  number goes up with the others. Its trust store keeps the number that it began with, no file is written
  for it, and it has no secret: it enrolls over no connection (`certifyMyself`).

**On the machine** `takeIn:` does both, a provisioning and a new secret, since the operator does the same
for either. The file says which it is, by a seventh field: the number under which the issuer provisioned
the machine last (`TesseraEnrollmentRecord firstNumber`). Where the machine's own number is no lower, it has
known that provisioning, and takes the number alone (`TNUM [118, number]`, `TesseraTrustStore
takeNumber:of:`); where it is lower, the machine missed one, and needs a new key pair, which the issuer asks
of it. Without that field, a machine that was provisioned again and never got the file, before the master
secret was lost, would have kept a key that is refused for ever, and been marked for it. (Since slice 7r
the field says whether the issuer's record holds a certified key.)

**The number decides nothing about keys.** The issuer looked at whether the record holds a certified key
before, and does so now (`TesseraIssuerRecords isKey:certifiedFor:`; R9.5's check 6). A broken variant that
takes the raised number for a new provisioning grants a second party's key at a lapse, and fails the cases.

**A rotation under way.** The text lets such a machine ask for the rotation in place of renewing, so that
its credential falls below the floor after a period without the secret. The port's machine renews over its
old key again after a rotation that failed (slice 7h: "a machine must not lapse over it"), so in reach of
the issuer it never lapses. The case after a period is run with the machine away for two.

**The deployment's bound** is checked where a trust store is provisioned, the one place through which every
machine of a deployment passes, the authority's first. The sizes were measured under `TesseraSizedSuite`,
whose signatures and keys are as long as TS-1's: an opening of 95,012 bytes (92.8 KiB; the text: about 93)
and an answer of 104,739 (102.3 KiB; about 102). The runtime derives a secret from at most 4,096 bytes of
names (`SystemTrust class >> maxInfoSize`), so a machine whose identity alone nears 4 KiB could not enroll
in band under TS-1. The steps give machines names of 100 bytes at most.

## Implementation notes of slice 7o, the second peer and the two-peer run (TM7; 2026-12-24)

§7.10, 'Two independent peers'; edition 17, R9.4 to R9.6. The second peer's author read the text, the
edition and the second peer, and nothing of the port, as in slice 7d.

- **The two cases of the open question are gone**, with `--initiator-names`: the tenth draft settled
  what an initiator's proof names, as the port had it. In their place both open again after the other
  has renewed, with nobody told. The responder's check that the field is `null` is not among the
  edition's checks; both make it.
- **False floors are signed by the second peer's issuer with its true key**, so that a refusal is one
  of the content. A machine can tell such a floor only by the one that it holds. The cases therefore
  play against a machine that has met a revocation and a retired suite, also where it asks to enroll.
- **What the run cannot play** stays with other gates: a peer that does not read (`tessera_gate.rs`),
  a renewal, whose bytes the edition does not fix, and a new secret from the port's issuer.

## Implementation notes of slice 7o, the model of machine trust (TM7; 2026-12-24)

§6.5.3, §6.5.4, §7.10; edition 17, R9.4 to R9.6. The tenth draft decided what slice 7k's model had
left open. Where
`crates/mt-conformance/tests/tessera_trust_model.rs` had readings it
now has the rules, each with a variant that breaks it. Its header maps the variants L3222 to L3231
to their tests; L3223 is `TesseraConnectionsTest`'s and `tessera_gate.rs`'s.

- **The model had been too kind to a machine with an old floor.** It let the issuer's refusal of an
  opening bring the new floor. A refusal sends nothing, so the machine enrolls (L1868), and one that
  waits instead is locked out in three steps.
- **L3230 and L3231, one line until the eleventh draft, break one bound each.** A floor that rises at an advance alone lets a
  credential serve past two periods, and three epochs stay the most. A period counted from a regular
  advance alone lets more than three epochs stand, and no credential serves past two periods. The
  five epochs that slice 7k counted there came of a period of three units of time: with six units
  there are eight, the bound of the search.
- **The rule of one holder follows from the others** since a machine is provisioned again only once
  none of its credentials stands (L1892). Without it nothing breaks unless that rule is broken too.
- **Open: a forced rise waits for a machine that cannot renew.** L1848 asks for the issue at the newest
  epoch to every machine in reach. One that asks for a rotation and has no new secret yet is in
  reach and gets nothing, so a revocation that needs the rise waits with it. The port waits ten
  seconds at most for the machines in reach (slice 7g), after which such a machine is refused until
  its new secret arrives.

## Implementation notes of slice 7l, second part, first half (a program for several machines, and a slow path; TM7; 2026-12-24)

§6.5.3, §8, §2.1, §5.1; what the first part's list "What the program for several machines will need"
asks for. Everything here ran on loopback of one machine. No other machine was
spoken to and no other address opened: the administrator has agreed to neither yet.

**The program** is `tessera/tools/machines_run.py`, and what it knows of machines is `machines.py`
beside it (`tessera/docs/testing.md`, "On several machines").

- **One line for each act.** Whatever is asked of a machine is one line of its shell. For a machine
  reached by `ssh` that line is the command `ssh` carries; for one called `here` the same line goes to
  this machine's shell. So the runs on three directories try the very lines that macOS and Linux would
  be sent. What `ssh`, `scp` and Windows would be sent is compared as text, and was not tried.
- **A process outlives the connection.** A shell on its machine starts it, writes its id, ends it at
  its deadline and writes how it ended. The program looks at these files, and ends the process by the
  id in them. On Windows an SSH server ends what its connection started, so the supervisor is started
  by the system's own service there (WMI).
- **What is removed is the run's own.** The run's directory must not exist, and gets a mark with a
  number drawn for the run. The end removes a directory with that mark and no other.
- **Secrets.** Each machine makes its keys itself. The enrollment secret is read on the authority's
  machine and written on its own, in one call each, over standard input and output; it is in no
  argument, message, log or file of the program's (`test_machines_run.py` looks for it in all of
  them). The operator's comparison of digests by eye is a comparison by the program here, which sees
  both sides; an operator who carries the files by hand compares them still.
- **Each run founds a deployment of its own**, so that any may be chosen alone. The caller's cases are
  `TesseraNodeCaller`'s, those of the harness in Rust; their histories went to the checker, which
  accepted them all.
- **What ends a caller's case** was a listener of the harness. Here it is a process of the port on the
  caller's own machine, on loopback, so that nothing listens beyond it for this.
- **Two changes for it elsewhere.** `TesseraGatePeer` listens at a place it is given (`serve:at:`) and
  reads statements to judge from a file (`verifyIn:`), since three of them are longer than a command
  line may be. The second peer takes `--address`, 127.0.0.1 without it; nothing else of it changed.

**M3-12 compares more than the case asks for.** A home's manifest identity is the digest of the
deployment's name (`TesseraNodeMain configurationFromFacts:…`; `tessera/docs/profile.md`,
difference 19). Machines that run different code would therefore agree in it. So the run compares what
`manytalk inspect` says of each image too, in which the hash of the sources stands. Whether anything
keeps nodes of different sources apart when they meet was not tried.

**M2-11: a longer way costs time and no election** (`a_longer_way_costs_time_and_no_election`). Every
path of the group, to the authority and to the caller too, took the delay each way:

| Delay each way | 0 ms | 1 ms | 20 ms | 100 ms | 300 ms |
|---|---|---|---|---|---|
| Commits a second | 4.7 | 5.4 | 2.6 | 1.3 | 0.6 |
| Another channel after a cut | | 0.2 s | 0.4 s | 0.6 s | 1.3 s |
| Elections, also after a cut | | 0 | 0 | 0 | 0 |

One run of a debug build on one machine beside other work, with one caller that has one request at a
time and reads after every fifth; no bound follows from it (§7.9). The profile's timing leaves room: a
heartbeat goes out every 100 ms and waits for no answer, so that at 300 ms each way six are on their
way, of the 41 after which a leader that no majority answers steps down; and an election takes a round
of 600 ms, of the 2 to 4 seconds after which a voter that hears nobody asks for votes. `check.sh` plays
20 and 100 ms.

**M2-12: a path slower than a checkpoint. Three rules do badly on it** (slice 7p, below, changed the
first two). A voter was
away until its group had cut a checkpoint and dropped the log before it, and came back over paths of a
limited rate:

| Bytes a second | The checkpoint | Sent | The voter caught up | Terms of the commits meanwhile |
|---|---|---|---|---|
| 5,000,000 | 44 to 70 KB | 1 to 3 times | after 0.9 to 3.4 s | 1 |
| 100,000 (before slice 7n) | 115 KB | some 33 times | not in 40 s | 1 |
| 30,000 | 71 KB | 8 times | after 29 s | 1, 5, 8 |
| 8,000 | 63 to 89 KB | 3 to 6 times | not in 40 s | 1, 8, 12, 16 in one run, alike in the others |

The group committed all the while, 0.8 to 4.4 times a second, and the checker accepted every history
that was written. In two of the four runs at 8,000 since slice 7n there was none: the voter still gave
no log at the end, though the limit had been lifted, and why was not found. Slice 7o's quicker batches
are of entries, not of checkpoints: the first and the last row were played again with it, and the
voter fared alike.

1. *A voter that hears nobody deposes a leader that is well.* While the one large message is on its way,
   the voter hears nothing for longer than its election timeout, and campaigns. The others leave its
   requests unread, since they hear their leader (`hearsLeaderAt:`, slice 7m). But its own term has
   risen, and stays risen. When the checkpoint of the lower term arrives, it refuses it with its own
   term (`install:from:at:random:into:`, and `accept:…` for entries), and a leader that reads a later
   term steps down (`receive:from:at:random:into:`). The next leader sends the checkpoint again, from the
   beginning. The known remedy is the vote before the vote (Ongaro's dissertation, §9.6): a voter asks
   whether it would be elected before it raises its term.
2. *A leader sends a whole checkpoint with every heartbeat* until the first one is answered
   (`sendAppendTo:into:`, `sendSnapshotTo:into:`), ten a second. On a path that takes one in a second or
   more the copies queue, and everything else to that voter waits behind them. One on its way at a time
   would do, sent again after a time without an answer; so would parts of it, each a message, which would
   also let the voter hear its leader meanwhile and so ease the first point.
3. *A channel that takes nothing for ten seconds ends, and what waits on it is lost*
   (`TesseraChannelLink`, "the peer took nothing for 10000 ms"). Behind the queue of copies this ended
   the leader's channel to the voter 19 and 38 seconds after the return, and each new one began with an
   opening of 32 KB, four seconds of such a path. It is the rule of before; slice 7n's, for silence,
   ended none here. The relay takes 64 KB and rests until less waits, so that a real path may take more
   evenly.

All depend on how long a checkpoint takes, not on the rate alone: a home whose checkpoint is large meets
them on a path that is fast. The case stands in `tessera_relay.rs`
(`a_checkpoint_slower_than_an_election_arrives_and_the_leader_stays`); it was left out until slice 7p.

**What stays.**

- *The runs between machines*, and with them everything that loopback cannot show (first part, "What the
  cases cannot show here").
- *M3-04, 05, 06 and 13* need somebody at a machine and were not played.
- *The second peer's enrollments and rotations with hostile variants* are played on one machine alone
  (`two_peer_run.py`): their responder is a desk of the test that listens on loopback. So are its false
  floors, which need the key of the deployment's issuer.
- *What passes on the connection that enrolls* (M3-07) is not looked at between machines: no relay
  stands there.

## Implementation notes of slice 7p (a voter that comes back over a slow path; TM7; 2026-12-24)

Slice 7l's case M2-12 found that a voter which returns over a slow path deposes a healthy leader again and
again and is kept out by copies of what it was sent already (the note above, points 1 and 2). Raft's rules
of agreement were never wrong there, and are unchanged: who gets a vote, what a leader counts, when an
entry is committed.

**The vote before the vote** (Ongaro's dissertation, §9.6). A voter whose election deadline passes asks
the others whether they would vote for it in the next term, `{ #preVote. the next term. id. last index.
last term }`, and raises its term only when a majority, itself included, says yes
(`TesseraRaftNode >> askAt:random:into:`, `countSupport:at:random:into:`).

- *Who answers.* A voter that hears a leader leaves the question unread, as it does a request for a vote
  (slice 7m). Another says yes where the term asked about is later than its own and the asker's log is at
  least as good as its own, the rule of the vote itself. It answers with its own term, `{ #preVoted. its
  term. id. the term asked about. yes or no }`, so that one that is behind learns of it.
- *It promises nothing.* The answer is not written down, needs no validation under the fence (§6.4.3) and
  binds nobody. The vote that follows is asked for, recorded and validated as before.
- *What follows.* A voter that was cut off comes back in its group's term and takes the leader's next
  heartbeat. An election takes one round trip more. A voter whose lease outlives its grant by a fault finds
  no support among voters whose leases have ended, and writes nothing: §7.6's second broken variant (L2730)
  is caught with two such voters now, not with one (`TesseraLeaseTest`,
  `testMeasuringFromTheLastSendingIsCaught`).

**One checkpoint on its way at a time.** A leader sends a peer its checkpoint once and counts on it
(`noteCheckpoint:to:`). Until the peer has acknowledged it, each heartbeat to that peer is an append of
nothing after nothing, which every log accepts. The checkpoint goes again with the next heartbeat where
the node knows that it did not arrive: no channel was open, too much waited on it, or another channel
opened since (`checkpointLostTo:`). It goes again by the clock after 8 × 41 heartbeats, some 33 seconds,
then after twice as long, up to eight times, for a peer whose store refused it.

**Each entry once.** With the checkpoints alone cured, the voter still was not back after 40 seconds at
8,000 bytes a second. A leader also sent the entries that a peer had not acknowledged again with every
heartbeat, up to eight of them ten times a second. A TESSERA channel keeps the order and loses nothing
while it stands, so a node's voter now sends an entry once (`isToldOfLosses:`):

- the next index for a peer moves on when entries are sent, not when they are acknowledged;
- while some are on their way, a heartbeat is an append of nothing after the last entry sent. A peer that
  has them accepts it; one that has not refuses, and gets what it lacks at once (`mend:after:into:`);
- a peer that is being given what it lacks gets one batch at a time. The appends that were on their way
  behind the lost ones are refused as well, and each of those refusals would bring another copy. So an
  answer to an append now names, as its last field, the index which that append followed. While a batch
  is on its way a refusal counts only where it names the batch's end, when the batch was lost, or its
  beginning, when the peer has another entry there and the leader goes back by one. The first form of
  the rule knew only the end: a leader that had been cut off with entries that nobody else has was then
  sent the same batch for ever. `a_leader_whose_paths_stall_is_replaced` found it.

The simulated network loses messages, lets one overtake another and tells nobody, and keeps the rule of
before unless a case asks for the new one (`TesseraWorld >> sendEntriesOnce`). The decisive test and the
recovery cases run under both (`TesseraGroupOfEntriesSentOnceTest`,
`TesseraRecoveryOfEntriesSentOnceTest`), and so does every case of `TesseraRaftNodeTest`
(`TesseraEntriesOnceTest`). `testTheLogsMeetAgainAfterAnyCuts` there plays forty schedules drawn from
their seeds, in which channels end with what is on them, leaders change and checkpoints replace logs; what
is committed stays, and afterwards the logs meet within 40 rounds. It fails with the first form of the
rule.

**The wire between voters** (`TesseraPeerWire`) has two messages more, 6 `preVote` and 7 `preVoted`, and
an append's answer one field more. Nodes of before and after do not form a group; the wire is the port's
own, and no vector of edition 17 names it.

**Measured** with the case of slice 7l, one run each of a release build, other work beside it:

| Bytes a second | Everything sent to the voter while it was limited | The voter caught up | Terms of the commits meanwhile |
|---|---|---|---|
| 30,000 | 68 KB | after 5.7 s | 1 |
| 8,000 | 95 KB | after 21.3 s | 1 |

One caller's commits a second at 0, 20 and 100 ms each way, one machine: 3.5, 2.3 and 1.0 with each entry
sent once, 3.3, 1.9 and 0.9 with the entries sent again; one run of each, and no claim (§7.9).

**The harness runs fewer groups at once.** With this case in `check.sh`, three others ran out of their
minute: the three test binaries started every case at once, some 200 processes on 16 cores, and a commit
took 1.3 s. A binary now runs a quarter as many cases at once as the machine has cores, two at least
(`tessera_harness`, `Turn`).

**What stays.** Point 3 of the note above: a channel that takes nothing for ten seconds ends, and a path
that is slower than the rate at which its group commits keeps a voter behind for ever, as it must.

## Implementation notes of slice 7r, what the eleventh draft asks (TM7; 2026-12-25)

§6.5.3, "A new secret" and "Key rotation"; §7.10. The other rules of the draft held already; the cases that
show them cite the text now.

- **The file that brings a new secret says whether the issuer's record holds a certified key** (L1866), in
  the field where slice 7o had the number of the machine's last provisioning. Where the record holds one,
  `takeIn:` takes the number alone. Where it holds none, the machine is provisioned under the new number and
  makes a key pair (`TPRV [110]`, `TKEY [111]`), as after any provisioning. Under slice 7o's rule a machine
  that had been provisioned, had made its pair and had not enrolled kept that pair; nobody had certified it,
  so nothing was refused, but the text has one rule for every record without a key.
- **A machine that holds no key of its own refuses a file that says its key pair stays.** Its request would
  be refused, and would mark the record; the operator hears it at the step instead.
- **A discarded pair is asked for no more, and is not destroyed.** What a provisioning replaces stays in the
  machine's directory of keys, as before; only a key rotation destroys the pair that it replaced.
- **A file from before this slice is refused** with the word to write it anew. No deployment has one.
- **An unused order outlives an exclusion** (L1927): `testAnUnusedOrderOutlivesAnExclusion`. The port did so
  and had no case for it.
- **A revocation that waited behind another's rise gets its own opening deadline** where the floor must rise
  a second time for it (`TesseraAuthorityLoop isDue:`): it forces that rise from then on, and the machines in
  reach have to be issued a newer epoch once more.

## Implementation notes of slice 7r, what the first runs between machines found (TM7; 2026-12-25)

The nine unattended runs of `machines_run.py` were played between three machines, two under macOS and
one under Linux, some 16 ms apart at most (`tessera/docs/testing.md`, "On several
machines"). Eight went as written. The ninth lost one opening of 84, and that was a fault of the hood.

- **A waiting connect reached no machine farther off than 25 ms** (F row H4; `mt_net`'s
  `Operation::Connect`). It was made in attempts of one of the pool's slices, each begun anew, so that
  the worker saw the pool's stop. A TCP connection takes a round trip. One of nearly a slice was
  sometimes given up in the very moment in which it was made: the other machine then saw a connection
  that ended at once. Over a longer one no attempt could succeed. A caller and an operator's act connect
  so (`TesseraConnections connectAt:millis:`); a node begins its connections (`netConnectBegin`), whose
  attempt always had its whole time, and was not concerned.
- **Loopback had hidden it.** There a connection takes no time, and the relay of the tests delays what a
  connection carries, not its making.
- **Now one attempt for all of the time**, on a thread of its own as `netConnectBegin`'s is, for which the
  worker waits in slices. On Windows it was one attempt before, for another reason; the two are one rule
  now, and the pool's stop waits for no connect. `ServicePool::distance`, by which a test puts loopback
  far away, holds for both kinds, and the new case fails under the old rule.
- **A network filter held up a new program.** The very first run stopped at an enrollment whose opening took
  more than ten seconds. One of the machines has filters that judge each program's connections: there the
  first opening of a new file of `manytalk` beyond loopback took 5 to 11 seconds (12 of 12 copies), a later
  one 0.2, and one over loopback no longer than ever; on a machine without a filter the first was as quick
  as the others (6 of 6). A node asks again by itself. The program asked once; now it asks again and says
  how often.

## Implementation notes of slice 7r, what the full check after it found (TM7; 2026-12-25)

- **A refused lease request was repeated for ever** (§6.4.3; since TM4's slice 4f2). A voter repeats an
  unanswered request under its ID. Where the grant was lost and the voter then out of the authority's reach
  for longer than Δ_guard, the authority refuses the repeat (4f's Q1). The node noted the refusal and asked
  the same again. It has a rule for an old request, one that is a whole lease old is replaced, and took the
  profile's 60 minutes for the lease as long as it held none. So under the profile's leases the request was
  replaced in time, and under shorter ones the voter stayed without a lease for up to an hour, and without a
  vote. Now a refusal of the outstanding request has a new one take its place, at the pace of the repeats
  (`TesseraLeaseHolder refused:`). Nothing unsafe came of it: without a lease a voter writes nothing.
- **How it was found**: the case of three rotation periods failed once, in a run of the three binaries side by
  side, since its node was cut off between a grant and its arrival.
- **The simulated world keeps losing a refusal**, as its network may lose anything; its voters ask anew after
  the profile's lease.
- **Two cases of the harness.** A port that a case had drawn and not yet listened on was drawn by another
  binary's case, whose node a caller then took for its signal to finish: a drawn port is reserved now until its
  case ends (`free_ports`). And the end of a channel on which nothing is read had a limit that a debug build
  under a full check's load passes.

## Implementation notes of slice 7r, the model of machine trust (TM7; 2026-12-25)

§6.5.3, §7.10. `crates/mt-conformance/tests/tessera_trust_model.rs`
follows the eleventh draft, again from the text alone (T27). What slice 7o's model had left open, a
revocation that waits for a machine without its new secret, is a rule now, with a property of its own:
what forces the floor up is held up for an opening deadline at most (L1848, L3089).

- **Time stays abstract.** The deadline passes once each machine in reach has asked for what its rules
  have it ask, and was answered where the issuer can. It passes a machine that has no new secret and does
  not renew meanwhile, and one that is only late. The first comes back by its rotation, the second by an
  enrollment.
- **Renewing while a rotation waits is safe** (L1929). The model has the renewal on a channel of its own,
  with each request and each answer lost, held back or overtaken by the other's. A rotation that is made
  later revokes what was renewed, and the machine asks for the rotation again. A machine that takes the
  renewal's answer for the rotation's is locked out.
- **What a new secret says of the record is needed both ways** (L1866). A machine that always keeps its
  pair is refused for good if it was provisioned again and had not learned it. One that always discards it
  is refused for good if it was enrolled.
- **An unused order outlives a provisioning** (L1927) without harm. The model had it so before: a
  provisioning touches no order. A run now has to show it.

Open, and with the administrator:

- **Two rotations while the list is full.** Each needs the forced rise, and each rise waits for the other
  machine's credential at the newest epoch. At the deadline one rotation is made, and the other machine is
  refused by its peers until its own is, though it asked in time (L3088). L1848 has it so. If a machine
  whose rotation gets no answer always renewed meanwhile, which L1929 only allows, none would be refused.
- **L3089 names a machine that does not enroll.** One whose rotation waits for its new secret asks for the
  rotation again (L1870), and comes back only once it has the secret (L1866).
- **From when a key rotation waits.** L1848 counts the deadline from the revocation. In a key rotation
  nothing is revoked before the rise, and the connection that asks ends at the same deadline (L1980). The
  model counts from the first request. An issuer that counted anew for each request would not rotate the
  key while a machine in reach does not ask and the list stays full.
- **A key rotation can list three credentials**, where L1949 has one or two: after an early advance three
  stand (L1593).

The twelfth draft answered all four (L1848, L1929, L1949, L3089), and the model follows it: the first is a
rule with a case of its own now (L3090), and the test that had found it shows what the SHOULD of L1929 is for.

## Implementation notes of the merge of main's changes to the Foundation (2026-12-25)

Main's 811aee640 holds the revision of the Foundation that 0.10.0 brings. What it asked of the branch:

- **Numbers.** Main came first with runtime layout 14 and the well-known classes 76 to 79, so the
  stand-in's layout is 15 and its classes are 80 and 81 (ADR-005's notes). The image format is 3 (4 since
  the merge into `main`, D256).
- **Equality** (Foundation §1.7.4): D.3 as amended above.
- **Array literals are values** (Foundation §1.11; ADR-042). `#(1 2)` is a `LiteralArray` and equals no `Array`.
  Before, a literal in a home's field was an object of the home, an `Array` with an OID; now it is a
  value. R2 knows the tuple alone, which comes back as a read-only `Array`, so a field would not have held
  what was stored into it. By the rule of T6 the port's edition has a kind of its own for it, 64 (**T74**;
  `tessera/docs/edition.md`, section 7). A request's argument, a result and an
  instruction cross in the same way: a literal arrives as the literal, an `Array` as a tuple. The vectors
  of edition 17 are tuples, so the tests write them with braces. No code of the extension stored into a
  literal or asked for its class.
- **The search for a handler** (Foundation §18.4, §18.5; ADR-040, ADR-041) goes over more kinds of frame now. It ends
  a step meter's pause (H3, T47) where it did before: when it asks a handler, crosses a boundary or
  reaches the bottom. An answer plan that is asked runs nothing of the program's, and ends none.
- **A cancellation that began in an attempt** is on the attempt's record (ADR-020 E.5). The abort at a
  step limit reads it there, and gives back the precedence that the transaction may hold (Foundation §16.8.2), as the
  abort at an exhaustion does. An error that escapes the cleanup of a cancelled process asks no handler
  outside it (Foundation §8.3, D219), so the case in which a transaction handled one and then met its limit is gone.
- **A failure summary holds no stand-in** (Foundation §19.12.3): it tells and gives no access, and what is sent to a
  stand-in reaches its home. An `ActorReference` is refused there for the same reason.
- **Compiled code inside a transaction** forwards a stand-in's message in the transaction's mode, as the
  interpreter does; it had used the plain one.

## Implementation notes of slice 7z, TM7's close-out (2026-12-25)

- **The profile's version 6 is published**, with the edition MT-3 and the trust layer's half of Phase 0b in
  `tessera/docs/conformance-0b.md`. The administrator waived §7.10's requirement of a
  second implementation, since none is known (**T72**): the two peers of the gate are the port and a test
  peer written apart, and the transcripts of their run are not published.
- **The last three runs between machines** took a Windows machine in the Linux machine's place (**T73**).
  It has no standby, so it was hibernated; its network interface was deactivated, where the run asks for a
  cable or a switch. Its peers cannot tell the difference: it is silent from one moment to the next.
- **A script that reads what is sent to a Windows machine** may lose it. Where the SSH server starts a
  PowerShell for a line, that shell reads its input too, whatever it is asked to run, and what is sent goes
  to the one that reads first. In 9 of 25 writes of 100 kB the script waited for ever. The program asks
  once which shell it is, and gives such a script to a PowerShell itself (`Windows.given` in
  `tessera/tools/machines.py`).

## Implementation notes of the review before the merge (2026-12-25)

Three independent reviewers read the branch before its merge with `main`. What they found in the hood:

- **Inlined control refuses a stand-in** (D.3). Where a conditional's receiver is no Boolean the virtual
  machine sends `mustBeBoolean`, which the protocol did not answer: it was forwarded, and a home that
  answered chose a branch. `RemoteStandIn >> mustBeBoolean` signals now what `Object`'s does.
- **A weak structure refuses a stand-in** (D.4; ADR-023 A.3), `at:ifAbsentPut:` before its block runs. Two stand-ins of one object are `==`, so a
  `WeakIdentitySet` lost an entry while the program still held a stand-in that it takes for the same. The
  store into a weak slot and into an ephemeron's key refuses one, as it refuses a value (D47).
- **A resident is copied as an identity object is** (B.1): in one transaction where another execution may
  write it (D178). `RemoteObject >> copy` had left that out, and mixed two commits now and then.
- **An extension of the deep copy goes on working** (D.11). `RemoteDeepCopies` overrode `defersCopyOf:` and
  `afterWalk` without the kernel's own, so what an application added to `DeepCopies` was never asked. It is
  asked for every referent that is no stand-in, and its `afterWalk` runs last, with its records. What it
  walks with the same map may defer stand-ins again; both take turns until none is left.
- **A deep copy without stand-ins costs what it costs on `main`** (D.11). Asking each referent's class took 44
  steps a referent, 89 a dictionary's entry and 12 a set's member, in every program. A deep copy begins with
  `LocalDeepCopies` now, which asks nothing. A stand-in that the walk reaches finds that map in `deepCopyIn:`
  and abandons the walk, as an object that another execution may write abandons one outside a transaction;
  then `RemoteDeepCopies` walks from the receiver again. A deep copy that a class's own `deepCopyInto:` begins
  inside another one is `RemoteDeepCopies`' from the start, or a chain of such objects would double its work
  with each link; a dynamic binding tells it. The whole costs 129 steps a copy, and none a referent.
- **A clean block may be nested as deep as its source is** (H10). Beyond 256 levels the question whether a
  block is clean ended the virtual machine. The walk keeps its place in the heap now, and has no bound.
- **The inspector shows a stand-in without its home** (D.3): as a protocol object, with its OID and its
  timeline as its fields, no elements and no object ID. It asked for the remote object's slots before, and an
  unreachable home left it without an answer. The slot accessors are the home's as before.
- **A super send tests no receiver** (D.2). Compiled code tested the receiver's header there too, though the
  prelude acts on none: its lookup class is its site's. With the mask 0 the code is `main`'s, byte for byte.

And in TESSERA itself:

- **A rebuilt voter's vote.** The store marks a rebuild in the record of the term and the vote, before the first
  file goes. While the mark stands the voter votes for nobody and does not campaign. It asks its leader
  (`#restoring`, with the rebuild's epoch) how far the log goes, and the answer (`#restoreThrough`, with the
  same epoch) ends the mark once the voter holds that much in the leader's term. Everything it ever
  acknowledged is in that log: under this leader the entry was appended before the question, and a committed
  one of an earlier term is in the log of every leader elected without the voter's vote (finding 37).
- **A storage's identity.** The file `raft-begun` beside a store's directory holds 16 bytes drawn when the store
  was begun, and a copy inside it (`raft/storage`) heals it, as it heals the copy: only the loss of both is
  the loss of the storage. A lease request names them, the first grant binds the voter to them in the authority's journal
  (AGRT), and a request with others is refused, whatever credential the machine has. So neither an emptied
  directory nor a new disk makes a voter that begins anew. A deployment begun before has no binding, and gets
  it with the next grant of each voter.
- **An installation that a stop cut short.** The base record says that the segments on the disk are still those
  of the log that the checkpoint replaces; the next start brings the replacement to its end and lowers the
  record of eligibility to the base. A record beyond the last entry stops the store in every other case: it
  says that the voter acknowledged more than it holds.
- **Bytes before the proof** are read up to a number of elements, by a reader that counts them
  (`TesseraBoundedReader`), beside the opening's bound of bytes (finding 36 for the nesting).
- **A checkpoint in pieces.** A message of the voters that is larger than 256 KiB, which only a checkpoint is,
  goes as pieces on the same channel, each when nothing else waits there (`TesseraPieces`).

## Implementation notes of the review of the Foundation's new features (2026-12-26)

The administrator asked to what extent TESSERA can and should use what ManyTalk 0.10.0 brings (ADR-040 to -042).
**Little of it.** A home is one actor whose turn starts nothing, so task scopes, supervised children and
`TaskScope cancel` have no place in it, and TESSERA has no task scope elsewhere: staging sends messages with a
reply token and may park past its deadline (§1.2 rule 5). An answer plan in a request, or a lapsed offer in a
rejection, would be new bytes in a published record, for something that a handler in the block says today. Two
uses are worth their cost, after the merge (`tessera/ROADMAP.md`, "After the merge"). Restarts and answer plans
work inside a turn as they do elsewhere, under its work bound.

The review found faults, two of them new with the changed rules, and the repair of one led to a sixth:

- **A refusal ends the application's blocks before it leaves the turn** (C.7; R5.7). It left the transaction through
  them, and since a failure in a cleanup block takes the place of the one that is leaving (Foundation §18.4) and asks no
  handler outside, the caller got the cleanup's error. `TesseraHome >> evaluate:answering:` notes the
  refusal, returns, so that the blocks end inside the transaction, and signals it then. The same method
  takes every exception and not only an `Error`: one that nobody handles is the application's failure (R5.3),
  and a `Warning` or a `Notification` goes on with its default action's value, a handed on one too. Left to the
  transaction's boundary, a handed on one discarded the turn, and `atomic:` answered `nil` (Foundation §18.1; since 0.11
  it signals a `TransactionFailure`, §18.2). The action
  runs while the signal lasts (Foundation §5.5.5), and what it signals finds the application's handlers first and then
  the turn's. Since 0.11 a signal in a handler block no longer reaches the handlers between the block and its
  `on:do:` (ADR-040 C), so the method counts on none of them: the action of a warning that nobody handed on is
  ManyTalk's to run, at the signal, and what goes wrong in that of one handed on, or in an answer of the turn, is
  signalled again in the place of the warning or the question (`TesseraTurnSelector`, `resume:with:`;
  `TesseraHomeTest >> testWhatADefaultActionSignalsIsTheTurns` guards it). Other than outside a turn, an exception of a class directly below `Exception` is a failure even if its
  class has a default action that goes on.
- **An instruction may be an array literal** (T74): `isInstruction:` did not know the kind 64.
- **Hashed collections are filled last** (E.5; `TesseraHashedFill`). `applyAll:` makes every object, then fills each, so
  that versions may refer to each other in any order. A `Set` or a `Dictionary` was filled before the Arrays that
  are its keys: these were empty, those of one size equal, and entries were lost on every replica alike. The
  digests agreed, since they are taken from the versions. So everything else is filled first. Then each
  collection that places an object holds its entries, unplaced, and is right for whoever enumerates it or asks
  its size; then the keys are placed, those of the collections last whose keys have a hash of their class's own,
  since such a hash may read any other. No key is asked whether it equals another: keys with the same hash stand one
  behind the other (`TesseraKeyTable`). A staged copy, a copy of a remote object and `deeplyImmutableCopy` fill in the same way. The bytes
  are unchanged.
- **Every committed entry can be applied** (T83). A turn may change a key after it has placed it, into one that
  holds itself, or one whose class's `hash` then fails. Its entry could not be applied, on any replica, at any
  later time, and neither could a checkpoint that holds the collection. Now the fill counts what a hash reads before it
  asks for it. One that reads up to 64 objects and values is always asked for; the others share one budget of 2^20
  for the whole fill, about a second's work: a bound for each key would let one Array, put into a thousand keys and
  then grown, take minutes on every replica each time. What a class's `hash` signals is taken, a
  `ResourceExhausted` excepted, which says nothing about the key. A key that fails either stays in the table, in a place that other scans
  hardly meet (`TesseraKeyTable`): it is held and enumerated, and not found, as no turn could find it. The
  alternative, to refuse a class of a home that defines `=` or `hash` as one that defines `==` (T47), was not
  taken: a class of a home may define both, which decide there, and it would not help a key that holds itself.
  A class's own `hash` that never ends holds the application up still.
  *Amended 2026-12-29:* the shared budget is gone. An entry fills what one turn changed, but a checkpoint the whole home
  at once, and so a replica that was recovered from one could leave keys without a place that every other replica found:
  27 of 250 in fifty Dictionaries whose keys share a description of 4,681 values. What a request had put there was
  committed, and a turn under that replica as the leader did not find it. Now the fill takes the hash of each Array,
  OrderedCollection and Dictionary in the keys once, from those of its parts (`hashOf:`, which does what the kernel's two
  `hash` methods do; a test compares them), so that what keys share costs nothing twice and no budget is needed. A key has
  a place unless its own hash reads 2^20 objects and values, whatever is filled with it. What is left without one, a key
  that holds itself, reads that much, or whose class's `hash` fails, is found by no turn on any replica. That a leader
  refuses the turn which made it so, once planned, is not built: such a turn changes the key and seldom the collection, and
  the home would have to look for every collection that holds it.
  *Amended 2026-12-28:* the same holds for an object of a class that the home's configuration does not name. No
  replica could make it from its version, so the home that had committed one answered nobody again. It has no version
  now (`TesseraObjectCodec >> namedVersionOf:oid:`): the turn is recorded as rejected, `#notPersistable`, and a home
  whose root's class is not named does not open. And for a reference to an OID of the home under which nothing is
  published, which a turn may store (TESSERA §1.1.2; §7.2, 'A reference under which nothing is published'): applying
  the entry failed, so an argument with an invented OID ended a home for good. The field keeps the reference
  (`valueOf:`), and the codec keeps which objects await which OID. Once an object is published there, the home fills
  these again from their versions, so that they hold the object, as they do at a replica that is rebuilt. A copy of
  such an object is refused by `deepCopy`, and `level1Copy` keeps the reference as a stand-in of `TesseraObject`.
- **A deep copy places a key once the stand-ins in it have their copies** (D.11; `RemoteDeepCopies`). An Array that
  holds a stand-in was placed by the stand-in's hash during the walk; then the copied object took the stand-in's place,
  and the key was in the collection and not found. Where a stand-in was the value beside such a key, its copy was
  mostly stored in a second entry, and the first kept the stand-in. It is so since D.11 was built (T57). Now a key
  that holds a stand-in waits, and is placed after whatever it holds. Every other key is stored during the walk as
  before, since a collection of a class with its own rule for its keys may send them a message, which a placeholder
  does not understand; such a class still meets one where a key of it holds a remote object. A key whose class
  copies itself with `deepCopyIn:` waits where its walk has deferred something. A key may hash by an object that is
  walked still when the key is stored, the owner of the `Dictionary` that the key names: so each collection that has
  stored an object at once is rehashed at the end, where the walk met a stand-in. A member that holds a stand-in and
  occurs n times in a `Bag` costs n steps, as a stand-in does. In a turn a staged copy holds what was staged with it as
  itself, and no stand-in: the case arises there with the stand-ins that the turn puts into keys of its own.
- **Not repaired here: a closed child of the turn** (C.8, C.9, D.9). The home answers `enqueue:`, §1.1.3's primitives and
  the reads of other homes in a handler around the turn, and no signal but a failure leaves a nested
  transaction (ADR-019 L.1). `guide.md` names the limit.

A `Dictionary` whose keys are values costs what it did. Installing an Array and its place as a key costs about
twice what it cost before.

## Implementation notes of what the thirteenth and the fourteenth draft ask (2026-12-26)

- **A value's depth is counted where it becomes a structure** (`TesseraValues structureOf:depth:within:`), not only where
  its bytes are written. A turn's result and its instructions are encoded by the home after the evaluation, outside
  the turn's work bound. An Array that holds itself, which a caller's own block can make, was followed there for ever:
  the home's turn never ended, and the home answered nobody again. A result nested too deep, but with an end, raised
  the encoder's error through the home, and its caller got no answer of TESSERA's. Now both signal
  `TesseraEncodingBoundError`, and `TesseraHome bounding:during:` makes it `NotAdmitted(LimitExceeded(nesting))`, or
  `Unavailable` for a query. Everything else that has no encoding stays an application failure, recorded as before.
- **So is its length** (`TesseraByteBudget`). A value may hold one Array many times and is written out each time: Arrays
  that each hold the one before twice are 40 objects at forty levels, far from the bound on nesting, and 2^40 elements when
  they are written. One ByteArray held ten thousand times is the same in width. Sizes were compared once everything was
  encoded. Now what a value takes at least is counted while it becomes a structure, against the bound that it has to
  keep: a result's, one for all instructions of the turn, one for all versions that the turn changes. Past it the attempt
  ends by that bound's name, `resultBytes`, `effectBytes` or `transitionBytes`, as it always did for what could be
  encoded. A version that comes out unchanged is not counted, as it is not charged. An instruction that is refused is
  charged what was counted of it; it was free, so a turn could have the home look at one again and again.
- **A value nests as deep as the deepest record that holds it lets it** (§1.3, L578). `TesseraTce encode:under:` and
  `decode:under:` take how many levels stand around it: one around a binding or a result (`TesseraRecords
  levelsAroundOutcome`: CMP, RCPT, OBS, OBX), three around an instruction (`levelsAroundInstruction`: JREG), none around an
  object version or a query. For the few hours between the two drafts the port kept 32 levels back for every value.
- **The port's own records keep within that by holding bytes.** A TRN holds its binding and its outcome one level down and
  its instructions three, exactly as deep as A.1's records do, so these stay structures. Deeper stood, and are canonical
  bytes now: the object versions in TRN and GEN (two levels down) and in SNAP (two), the OBS in an OBV, whose RES stands
  two down, and a completion's outcome in CKC (three). `TesseraCompletion` keeps the outcome's bytes, which is what it
  answers. All other messages and stores held bytes already. The leader puts the bytes into the entry that it has
  just encoded to compare them, and a replica keeps those it reads, so that a version is encoded once less on each side.
- **What was written before is read** (`TesseraHomeEntries recordOf:`, `bytesOf:`): a field that is no byte string is the
  structure that entries and checkpoints held before. This serves a machine that is started on a newer version. A group
  cannot run two versions side by side, since machines under different profile versions open no channel to each other.
- **One name for two bounds.** §1.3 names `nesting` for a value past either bound, so an Integer of 2^4096 as a result is
  `LimitExceeded(nesting)` too, where it was recorded as `#resultNotAValue`. Under `TIS-1` no turn can hold one.
- **The checker reads without recursion** (`tessera_support/tce.rs`). It stopped at 64 levels, which refused input that R1
  has a decoder accept. With 4,096 allowed, the recursive reader overflowed a thread's stack of 1 MiB. It keeps the arrays
  that are still open in a list now, and passes the four vectors on half a megabyte. The second peer stopped at 64 as well.
- **The broken variant of §7.10** (L3221), a decoder without the bound, exhausts no stack here: ManyTalk's frames lie on the
  heap. It follows 128 KiB of arrays in each other to the end in 0.4 to 0.7 seconds, during which the loop serves nobody.
  The port's openings are bounded more tightly still, by 128 elements in all. The two-peer run plays the case in every
  exchange and on both sides (`deep-nesting`).
- **One case is outside the history format.** `testADeepCopyInATurnFindsItsKeys` (D.11) sends two operations that the
  checker's `shop-2` does not have. It is named so (`isOutsideTheFormat`) and is judged by its own assertions alone.

## Implementation notes of the rest of a node's loop (2026-12-28)

A loop rested 5 ms between the starts of two passes, since a question that a home puts on its inbox ends no rest: only a
connection does (F row H7). So a node that nobody asked for anything made 200 passes a second.

- **Two rests.** `restMillis` answers how long a loop may rest: not at all while something is under way that only a pass
  moves on (`isStirred`: a home was asked or told something within the last second, a full mailbox, pieces of a
  checkpoint, bytes that a peer has not taken), else until the first of its deadlines. `TesseraNodeLoop class >> run:`
  bounds it by 5 and by 25 ms. The server of the callers looks in each pass while a home owes it an answer, the
  authority while a revocation waits.
- **Every deadline of the loop's own ends a rest:** the voter's (`TesseraRaftNode dueAt`), a home's wake, the request for
  the lease, a channel that is made again (`TesseraKeptLink dueAt`), the openings under way and the look at the channels
  once a second (`TesseraConnections restMillis`), the keeper's questions (`TesseraCredentialKeeper restMillis`).
- **What another process of the node sets ends none,** and waits 25 ms at most: a home's question or proposal, a wake
  that it asks for, a floor that the Task which serves callers met, what that Task is told of the machine's trust. A wake
  comes after its time and not at it, and the ledger reads the clock when it ticks. A floor reaches the machine's other
  channels by themselves as well, and the time that it may take is counted in renewal periods (§6.5.3).
- **No lease hangs on it** (§6.4.3). The holder reads its timer whenever it is asked, and it is asked at each proposal,
  each write and each message (`TesseraRaftNode isPaused`, `isUnleased`). `TesseraLoopRestTest` ends a lease in the middle
  of a rest: the proposal that was appended a microsecond before is not, and a message is not answered. It also keeps a
  lease through 500 rests with a margin of half a rest, where Appendix A's is 30 minutes.
- **Measured** on a Linux machine, release build, three groups of each kind side by side, 16 processors a group, twice,
  with much other work on the machine. A node at rest: 5.4 to 9.4 % of a core against 13.9 to 21.5, the most where it
  leads; the loop 0.81 million steps a second, 1.26 where it leads, against 2.6 to 3.0; the authority 2.7 to 3.4 %
  against 8.1 to 12.0. A hundred commits, each 40 ms after the last: 8.4 to 9.4 s against 8.4 to 8.9 where the caller's
  first node leads, 22.0 to 23.2 against 22.1 to 23.3 where another does, since the caller pauses before it follows a
  redirect. The first request after 1.5 s of quiet, medians of 21 and the longest: 48 to 50 ms, 66, against 38 to 39, 55;
  behind a redirect, where two nodes at rest are asked, 175 to 178, 205, against 148 to 154, 192.
- **Why 25.** With rests of 50 ms the same medians were 71 to 81 and 223 to 233 ms, for a node at 4 to 7 % of a core: the
  price grows with the rest and the gain hardly.

## Implementation notes of keys that change (2026-12-29)

A replica that is recovered from a checkpoint fills every Set and Dictionary anew; one that goes on fills those that an
entry brings. The two are to answer alike, and a search for where they did not found a key that a turn takes out,
changes and puts back (`TesseraHomeTest`, `assertReplicasAnswer:to:with:`). `stateDigest` was the same at all replicas,
since it is taken from the versions, and a version does not say where a key stands.

- **What is recorded.** §1.3 charges a turn for each published object that it stored into. The port left out what has the
  same version afterwards, which is right for all but these collections. Placing a key, taking one out and `rehash` write
  the count or the table in the collection itself, a store of another value under a key does not; so the write set (H2)
  tells the two apart (`placedAnew`). Such a collection is in the entry if one of its keys is an object, and every
  replica fills it. A query is judged as before, by whether a version is another.
- **Tried first and dropped:** a codec that keeps which objects the keys' hashes have read, and fills a collection again
  when an entry brings another version of one. It covered a key that is changed where it is, too. But whatever a class's
  own `hash` may read had to be watched, one change could move the answer of the next hash, and turns that touched no
  key cost up to forty times more: a shop's own counter, where 800 articles as keys know their shop.
- **Residents whose hash looks something up** in a collection with keys of that kind, their own or another, are placed
  again until no slot moves, sixteen times at most, with nothing kept of the hashes of the round before (`placeLate:`).
  The order in which the objects were published decided before what was found. A hash that signals has no place in a
  round; only one that still signals at the end is heard of, where a copy is made.
- **A filled Set or Dictionary has a table for what it holds**, and not the one that it had when it was larger.
- **What is left.** A key that is changed where it is and not placed again, by itself or in what its hash reads, stands
  where it stood at the replicas that go on, and is placed anew by one that is rebuilt. `modelling.md` says so, and that
  `rehash` ends it. The same holds for a key that names an OID of its own home under which nothing is published yet, once
  an object with a hash of its own is published there; a caller has to have guessed the OID.

## Implementation notes of a turn that ends in the middle (2026-12-29)

The kernel ends a process that runs out of memory (the Foundation's §27.6), and an actor's turn with it; what the turn had
set in the actor stays. Three things of a home were not done then: nobody answered the group that was served (all
deliveries of the key that had joined it, §6.2), nobody asked for the turn that serves the next group (`yieldServing:`),
and the block's IDs were burned only at the next evaluation (`burnWhatIsUntold`, which is enough for them).

- **Who notices.** Not the server, though it waits for the answer: a turn also serves what others handed over, and the
  loops hand over, too. An actor's reporter hears of every one-way message whose turn failed (§15.4). So each home has a
  `TesseraHomeWarden` for one, which sends it `goOnAfterALostTurn` and passes the report on to the reporter that the home
  would have had. It costs an actor for each home, and nothing while turns end as they should.
- **What is answered.** `serveNext` notes the group that it takes from the queue (`underWay`) until it has the answers. The
  next serving turn, the warden's or an earlier one, finds the note and answers as for a lost leadership: `OutcomeUnknown`
  for an attempt or a lookup, `Unavailable` for a query. That the evaluation proposed nothing is known in most cases, but
  not that the turn passed a bound of the profile, so no `LimitExceeded` is claimed (§2.5).
- **No circle.** The warden's own turn may end so as well, where the next group asks for as much; each takes one group
  from the queue. A heap that stays full would end every one, so from the fourth in a row on it waits before each,
  5 seconds at most. A message that was discarded, since the home is gone, is followed by none.
- **What is lost with the turn.** Deliveries that the turn was handed and had not received yet. A turn receives all that it
  is handed before it serves any, but for stale reads, which it answers first: one of these that runs out of memory takes
  those handed with it along. Only the simulated world hands over stale reads.

## Implementation notes of what a new leader cannot know (2026-12-29)

Found by asking where a replica that is rebuilt behaves otherwise than one that went on running. Two repairs; neither
changes a record or an encoding.

- **What waits may lie behind what a replica has applied.** A voter that comes to lead holds every committed entry in
  its log and does not know the last ones to be committed: Raft counts an entry of an earlier term only with one of the
  leader's own (§2.1). Its commit index is what the last leader told it, with the heartbeat after the commit, and after
  a restart its log's base. `TesseraHome led` asked what waits by the state that the replica had applied, and found
  nothing. Two cases, both forced:
  - a leader answers a sale and stops before its next heartbeat (100 ms on a node). Its successor went on running, had
    the sale in its log and did not apply it. The caller had its answer and asked nothing more, so the shipment stayed
    in the outbox until somebody sent the home another request (`TesseraDispatchTest >>
    testALeaderDispatchesWhatItsPredecessorAnsweredLast`; over real loops `TesseraNodeLoopTest >>
    testWhatALeaderAnsweredLastIsAppliedOnceItIsGone`);
  - all machines of a group start again. In the simulated world every replica stayed at revision 0. A node's process had
    a way out: it asks each home every 200 ms whether it is open (`TesseraNodeMain class >> open:`), which makes the
    leader ready where the home has no checkpoint; and a home that begins with one always has a cut that it does not
    know to qualify, for which `led` makes it ready.
- **So the leader asks its voter's log as well** (`holdsUndecidedWork`): whether it holds an entry of the home after the
  one applied last, committed or not, after which something may wait. Then it becomes ready at its election, as for what
  waits in its state: its block commits what stands before it, and dispatch, ticks and checkpoints follow. That is a new
  question of every log port, `holdsEntryOf:after:except:`, answered by `TesseraRaftNode` up to the first such entry, by
  TM1's one-replica log with no, and with yes where the entries were dropped with a compacted prefix.
- **What it does not write.** Blocks, further ranges, ticks, observations, NoOps and the home's creation leave nothing
  waiting where nothing waited before (`typesAfterWhichNothingWaits`), so the entry that makes a leader ready never
  gives the next one a reason, and a home that nobody asked anything writes nothing at an election, nor when all
  machines start again. A home that completed something writes one block after each start of all its machines, and none
  at a change of leader whose successor had applied everything (`TesseraGroupRecoveryTest >>
  testAnElectionWritesNothingWhereNothingWaits` counts them). A block takes 2^14 OIDs of a reservation of 2^20; the
  first request of the term would have taken the same.
- **Not taken:** to become ready at every election. It is simpler, and Raft's authors advise an entry at the start of a
  term; but an idle group whose leaders do not stay would write a block in every term (§7.3, L2525's ground).
- **`TesseraSeveralGroupsTest` had this state for its ground:** a group restarted whole, with a leader, whose replicas
  answer a fetch that nothing is published. That state lasts until the election now, so the case sends its request
  before it, having seen that the replicas have applied nothing, and asks for the same answers.
- **The group's outbox account counts what a replica began with.** A replica reports its backlog to its voter after a
  pass that changed the number of its items (§2.4 L1031). One that began with its voter's copy put the copy's items into
  the outbox before that count began, and reported nothing until the next item came or went. After a restart of all
  machines the leader took both outboxes for empty, and admitted effects past the group's quota: 1,512 bytes of 1,500 in
  the case, in general up to what each home's own quota allows. `restoreIfFresh` answers whether it restored a copy, as
  `resetFromCopy` does, and `applyThrough:` reports then too (`TesseraGroupOutboxQuotaTest`,
  `testARestartedVoterKeepsTheGroupsAccount` and `testAGroupThatWasRestartedKeepsItsQuota`).

## Implementation notes: values are told by their class (2026-12-30)

`TesseraValues structureOf:` asked `isArray`, `isString`, `isSymbol`, `isCharacter` and `isInteger`, and took whoever answered
yes for one. An instance of a subclass of `Array` crossed as a plain `Array`, in both directions and without an error, where
modelling.md says "exactly these classes and not their subclasses". A declared value that answers true to `isString`
crossed as a `String`, and a field kept it as one, so that the object read back was another than the one stored. A
field refused the subclass of `Array` already, because it is no value and none of the five collections (E.5).

- The class decides now, read without a message to the object (`Behavior classOf:`), as the codec tells what is
  persistent: `Array`, `LiteralArray`, `String`, `Symbol`, `Character`, `ByteArray`, `SmallInteger`, `LargeInteger` and
  `Float` exactly, and `nil`, `true` and `false` by identity with the constant as the receiver. Anything else has no
  form in R2 and is refused as an `OrderedCollection` is.
- **A second look** found three more of the kind. A declared value that answers
  true to `isNil`, a null object, crossed as `nil` and stayed in a field as `nil`. One with a method `tesseraStructure`
  crossed as whatever that answers; the method is asked of the port's own four classes alone now (`structuredClasses`).
  And one that answers `TesseraStoredReference` to `class` came into a field the same way (`fieldStructureOf:`).
- The router's walk for the references among the arguments goes by the class as well, so that it does not ask an object
  to enumerate itself that is refused in the next step. So do the places at which a home and the codec tell a resident
  (`is:kindOf:` in place of `isKindOf:`): with the step limit paused no method of an application's class may run there
  (T47).
- **Left on purpose:** `isRemote`, asked of an instance of a `RemoteObject` subclass. The kernel answers it for a
  stand-in, and a home refuses a class that defines it (`walkSelectors`). A class that no home has may claim to be a
  stand-in, and then crosses as the reference that its `timeline` and `oid` name. Anybody can build that reference, and
  it confers nothing (section D).
- No byte of an encoding changes, and nothing that a home or a log holds is read differently.
- `TesseraTce put:on:depth:` still asks: it gets the port's own structures and records, never an application's object.
- **Tested** (`TesseraRequestsTest >> testOnlyTheClassesNamedCross`): a subclass of `Array` and a declared value with
  ten claims, one after the other (`TesseraShopFixture claims`), alone and inside an `Array`, as arguments of a query
  and of a keyed request, whose id serves another request afterwards, as answers and in a field.
- **Nor is an object asked for its class where it is refused, published or failed with** (after 0.11). The refusals named an
  object by `anObject class name`. One whose class overrides `class` and answers a number, `nil` or an error broke the
  refusal itself: the caller got a bare error in place of `#resultNotAValue`, and the outcome of a keyed request was not
  recorded, so that a retry was evaluated again; nothing in the home changed either time. A resident of such a class could not be published, and one that named another
  class of the home was published as an object of that one. `TesseraValues classNameOf:` reads the name without a message
  to the object or to its class (`Behavior nameOf:`, `classOf:`), and the codec takes a resident's class and slots the same
  way. An application's exception is told by its class too (`failureOf:`, `isRefusal:`, `TesseraTurnSelector goesOn:`), and
  its message text is taken where it has one that is a String (`textOf:`). The class OID of a class whose own side overrides
  `name` is made from its true name now; objects of such a class in a log written before are not found again.
- **Tested** (`testOnlyTheClassesNamedCross` with four more claims and the name that the refusal gives;
  `testAnObjectIsPublishedAsWhatItIs`; `testAFailureIsRecordedAsWhatItIs`), each red before.

## Implementation notes: a checkpoint that ends at the eligible entry (2026-12-30)

A leader's checkpoint through entry c takes the place of a log whose own entry c is of another term. The store set its record of
eligibility to the cut where it named an entry AFTER c, and not where it named c itself, which then stood there in a term that
no entry has any more. The next validation writes the record anew; a process that ended before that refused to start (a record
that names an entry in another term means damage). Both stores set it at the cut too, and so does the voter's memory
(`lowerEligibleTo:`). A store that opens a directory left so takes the record as one from before the checkpoint, since what a
verified checkpoint covers was committed.

## Implementation notes of slice 9a1 (a voter keeps how far its log is committed; TM9; 2026-12-30)

The first slice of restoration from backups (T44, T87). A restoration reads what the voters of the old lineage left
behind, and gives a definite answer about a request only where that shows whether its entry was committed (§6.4.4,
'What a recovered log shows'). A voter's durable commit position shows it, and the evidence of one voter is enough. The
port's voters kept theirs in memory alone. After the loss of two machines of three, which is what restorations are for,
nothing but the last checkpoint would then have shown a commit, and everything after it would have stayed
`OutcomeUnknown` for good.

- **Where.** The record of eligibility has a fifth field, the commit position as the voter knows it when it writes the
  record (`TesseraRaftNode >> recordCommitWith:`, `recordEligibility:committed:by:`, `commitPosition` of both stores).
  It goes with a write that every entry causes anyway, so a voter under load writes and syncs no more than before.
- **What it says.** With each entry, the commit of the entries before it. The last one is recorded in the second round
  of heartbeats that brings no entry, by the leader and by the followers, once (`recordCommitAtRest`): 100 to 200 ms
  after it under the nodes' timing. What was committed after a voter's last
  record, and is held by no readable majority, stays unknown.
- **What it costs.** Counted on the simulated voters over 20 seconds, with heartbeats every 100 ms: entries in every
  round cause one write each, as before; from 150 to 200 ms apart it depends on how they fall between the heartbeats,
  one write each or two; further apart two, the second when the caller has long had its answer. So a voter writes at
  most five times a second more, and nothing more under load. The heartbeat that finds the write due waits for it, as an
  entry waits for its own: some 8 ms on the Mac where it was measured.
- **It is never lowered**, and never past the log: a store refuses to record such a position, and one that is opened
  and finds one stops, as it does for a record of eligibility that names an entry it lacks; a store that has stopped
  answers none. A truncation leaves it,
  since no committed entry is truncated; a snapshot that drops every entry sets it to the cut; a rebuild forgets it. It
  is at least the base.
- **It follows the validation**, being part of a record that does (§6.4.3, 'The record follows the validation'): a
  voter without a live lease writes nothing. It would be true without that. It says what a leader told, and a leader
  counts only eligible reports.
- **A directory written before** has a file of four fields. It is read as naming no commit position, and gets the fifth
  with the voter's next record that knows one. An older ManyTalk refuses a file of five, and its node stops. So a node
  does not go back to an older version over the same directory. The identity authority and a machine's trust keep their
  journals in the same store and record no commit position; their files stay as they were, for every version.
- **Not used yet.** Nothing reads the position but the tests; the reconciler will (slice 9e1). In particular a voter
  that starts again still takes its commit index from its base and learns the rest from its leader, as before.
- **Tested** (`TesseraLeasedRaftNodeTest >> testEveryVoterKeepsHowFarTheLogIsCommitted` and
  `testAVoterWithoutALeaseRecordsNoCommit`; `TesseraSimulationTest >> testTheStoreKeepsHowFarItsLogIsCommitted`;
  `TesseraFileStoreTest >> testHowFarTheLogIsCommittedIsKeptWithTheRecordOfEligibility`, over a memory disk and over
  files). Ten deliberate breaks of the code are each noticed by one of them.
- **Read by another pair of eyes**, with some 1,800 random schedules of losses, crashes, rebuilds, snapshots and lapsed
  leases, the file store opened after every single write: no position past what was committed, none lowered. Two faults
  were found under a world's hold of the eligibility alone, which no node has, and are repaired with a case each: the
  store refused the write at rest of a voter whose record lies behind its base (`testAHeldVoterBehindItsBaseRecordsNoCommit`),
  and such a record lowered the position to the base as the file store was opened
  (`testARecordBehindTheBaseKeepsHowFarTheLogIsCommitted`).
- **Found on the way, and older than this slice:** a voter that took a leader's checkpoint in place of its log kept the old
  eligible index in memory, while its store lowered the record. With a validation that failed then and at the next
  entries it reported those as eligible, and the leader committed on it. `install:from:at:random:into:` lowers it now, as a
  truncation does (`testAnEntryAfterASnapshotCountsOnlyOnceValidated`).

## Implementation notes of sending a request again (2026-12-29)

The first of the two uses that the review of 2026-12-26 found worth their cost. A second reading on the same day found
what stands under *Amended*.

- **One place** makes a delivery and signals that it brought no answer, for requests and strict queries
  (`TesseraRouter answer:by:repeating:`). Only the signal stands under the restart `#sendAgain`, not the delivery: a
  handler inside the home's turn never sees it. Chosen, it falls back into the loop, which waits and delivers the same key and binding as
  the next attempt (§1.4), so what is uncertain stays so until the home answers.
- **Offered where the same delivery may be answered later** (`TesseraResponse mayComeLater`): an unknown outcome, no
  leader, or a refusal whose reason ends without the request. *Amended:* each reason is decided for itself from the
  specification, not by how its name begins. `TesseraRefusalReasonsTest` has the list with the sections, reads from the
  port's methods which reasons they give, and fails at one that nobody has decided.
  - *May come later:* `QueueFull` (§6.2), `BindingNotRetained` (§2.5), `LeadershipLost` (§2.3), `ResourceExhausted` and
    `OutboxBacklogExceeded` (§2.4), `AllocationExhausted` (§1.1.1), `UnstagedDependency` (§2.5), and two that were taken
    for lasting before: `LimitExceeded(openSessions)`, since the same request is admitted once a session closes at the
    home, and `SessionUnverified`, since the home cannot establish the session *now* and admits the same request once a
    statement verifies (§1.4). A statement whose signer has fallen below the floor has to be stated anew by the
    authority; the text does not say which of the two it is.
  - *Stays:* every other `LimitExceeded`. Work that does not fit is owed no execution (§1.3, §2.5), and `stagedBytes` is
    decided by the binding as long as nothing is deleted (§1.2 rule 6). Such a turn can fit once the objects that it
    works on have changed; no wait brings that about, so nothing is offered, and the page says what has to change.
- **The signal says whether it was offered** (*amended*). A handler runs on top of the signal that it handles, whose
  restart is still established there. `canSendAgain` asked for a restart of that name, and so said yes for another
  request that failed in the handler: choosing it left the handler and sent the first request again, for ever where its
  home did not answer, whatever bound the second had. `answer:by:repeating:` marks the exception that it signals under
  its restart (`TesseraUnavailable offerToSendAgain`), and `canSendAgain` answers for that alone. A plan matches by
  class and name, and a restart cannot be hidden from what runs above it: that a callback asks nothing else inside its
  handler stands in the page.
- **The wait is TESSERA's,** since an answer plan chooses at once, and eight of them would otherwise ask a home that has
  no leader without a pause. *Amended:* it is Appendix A's *Client retry*, 50 to 100 ms at first, twice as long each
  time, 2.5 to 5 s in the end, so that neither end is passed; none after `BindingNotRetained` (§2.5). It stands before
  every delivery after the first, and thus also between the three that the façade makes by itself, which followed one
  another without a pause since TM1; a request that is refused for a reason that stays is not sent again at all. A
  choice of the restart makes one delivery, not another three. The generator of the jitter is made at the first wait, so
  that a request inside a transaction is refused for its message to the home, as before, and not for its random numbers.
- **Attempt IDs** (§1.4: a fresh one for every delivery). The deliveries of one call are numbered in turn, also across
  the restart. A second call under the same request ID begins at 1 again, by `e retry` as by a caller of its own, and
  there the façade does not do what §1.4 asks of a sender. Nobody can tell: a delivery is answered to who made it and by
  nothing else, no response names an attempt, and a home neither records nor compares them (`TesseraAttempt`). It is
  left so. A number that no other call has had would need a source that all processes of the caller share, or chance at
  every request. A client whose history an oracle reads numbers all its deliveries in one series (`TesseraNodeCaller`),
  as §7.2 asks.
- **It may be chosen from outside** (`withRestart:offering:report:do:` with no arguments), so that a plan reaches it
  across a task's boundary. In a `parallelCollect:` without one, the first lost answer ends the other callbacks, whose
  requests are then uncertain to the caller.

## Implementation notes: a storage without its identity (2026-12-30)

A voter's leases are bound to one storage (T79), known by an identity that is drawn at the first start and kept twice, in the
log's directory and beside it. One missing copy is written again from the other. With both missing, the store took what it found
for a first start and drew another identity, although a vote or a log lay there. It stops now (`TesseraFileStore >> open`,
`isUntouched`); a first start that ended between its first vote record and the identity still begins. Two things rest on it: a
node that was moved to another disk is made unusable on the old one by taking the two files away (§2.1 asks a deployment to say
how it keeps two copies of a voter from running), and a part of a copied directory is no voter. The administrator allows such a
move to another disk of the same machine alone.

## Implementation notes of slice 9e1 (what a recovered log shows; TM9; 2026-12-30)

A restoration has to say of every request of the old lineage whether it was carried out, and may say so only on evidence
(§6.4.4, 'What a recovered log shows'). This slice is that judgement alone, as pure objects in a package of their own,
`Tessera-Recovery`: no actor, no clock, no wire, and nothing that commits a proof or replays an entry. That comes with the
restoration itself.

- **What is read.** `TesseraRetainedVoter` is one old voter as its store was left: the log after its base with each
  entry's term of acceptance, the record of eligibility, the commit position (slice 9a1), the checkpoints. A voter that the
  deployment's record does not show retained is `unread`, with the reason, and so is one of whose store any checked part
  fails its checksum: it is never read in part. A voter rebuilt from its peers that does not hold again what it once
  acknowledged (`isRestoring`) gives evidence by what it holds and none by what it lacks.
- **Committed** (`TesseraVerdicts`): what lies at or below a voter's base or commit position in that voter's log; what a
  majority accepted from the leader of its own term, each with an eligible write (under mechanism 2 every stored write); what
  evidence given out on an entry names; and everything before such an entry in every log that holds it.
- **A checkpoint shows its index and its keys, not its voter's log.** With several homes in a group a voter can hold a
  leader's checkpoint whose cut lies after its log's base, beside entries of an earlier leader that nobody has replaced
  yet. So the cut does not show which entry of that voter's own log was committed.
- **Not committed** by the count: the possible holders and the voters that could not be read are fewer than a majority. A
  voter whose applied state covers the index counts among the possible holders. Or by another entry: one of another term is
  shown committed at the same index, or at the index of an entry before it in a log that holds it (finding 45, decided for the
  next text on 2026-12-30). Where only a checkpoint is left of the committed entry its term is not known, and the second rule
  proves nothing. The log is the one that its voter would load: what a leader's checkpoint replaced is none of it, and a
  voter whose terms fall counts as unread, with a reason of its own (`#termsFall`) that the deployment is to be told. An entry that was never committed does not yet settle its key: the conditions of
  'From entries to keys' stay.
- **Keys** (`TesseraRetainedKeys`): `#completed` by a committed transition or by a checkpoint's table, retired keys among
  them; `#sessionRetired`; `#notAdmitted` where every entry that carries the key is shown not committed and the unread
  voters are a minority; `#open` otherwise. `openSessionsOf:` names the sessions that a proof cannot cover yet.
- **Contradictions are refused whole** (`TesseraEvidenceConflict`): two logs that show different entries committed at one
  index, by an entry there or by one that follows it (finding 47), a later one in a lower term among them, two entries of one index and term, and a commit that too few voters hold for a majority ever to have held it, while
  the others are said to be whole. The last is what a copy taken too early or a disk set back leaves (L2736). The deployment's
  record has to be corrected then; a verdict drawn from such voters could tell a caller something false for good.
- **Tested** against the gate's named cases as evidence written by hand (`TesseraVerdictsTest`); against what really
  happened in random schedules of three voters with losses, crashes, rebuilds, compactions, lapsed leases and stalled
  validations, judged at every fifth step with every set of voters read (`TesseraVerdictSchedulesTest`; 1,600 further
  schedules once, none contradicted); over a real group whose last request only its leader held
  (`TesseraRetainedGroupTest`). Sixteen deliberate breaks of the rules are each noticed, and
  ten more of those that findings 45 and 47 brought.
- **Judged a second time, by another hand.** `crates/mt-conformance/tests/tessera_verdict_model.rs` has a reconciliation of
  its own, written from the specification alone, and a model of a group that runs into the fence, which holds it against
  every history within its bounds (checker.md, 'What the verdict model checks'). Both judge the same 241 cases
  (`TesseraVerdictCasesTest`). The first comparison differed in ten: eight cases written by hand were evidence that no
  history can leave, which this side refused and the other judged, and both refuse now; two turned on a voter that holds a
  stale entry beside a checkpoint that covers its index, which finding 45 settles wherever the committed entry's term is
  known.
- **A retained directory is read and never written** (`TesseraFileStore class >> retainedVoter:disk:prefix:`,
  `TesseraRetainedDisk`). A store puts in order what a stopped process left as it opens: it cuts a torn tail, deletes
  segments that a checkpoint covers, writes a missing second copy. Over this disk all that stays in memory, and an append is
  refused, so that no voter runs over it (§6.4.3, 'Readable, and unable to serve'). A directory without any copy of the
  term-and-vote record is `#wiped`: a voter writes that record before anything else, and an empty directory would otherwise
  open as a voter that holds nothing (L2740).
- **Not in it:** a joint configuration, since the port changes no membership; the deployment's record of what was kept,
  which says whether a directory may be read at all; the proof's commit and the replay.

## Implementation notes: what an independent reading of TM9's first slices found (2026-12-30)

A second reader read the store and the verdicts, and ran a store of its own making to its end some 20,000 times. No ordinary
stop, at any point between two writes, kept a voter from starting or lost anything that it had validated. It found this:

- **A wiped voter that was started once more read as an intact one that holds nothing.** Its process writes a vote and an
  identity before the authority refuses it a lease. `retainedVoter:storage:disk:prefix:` takes the storage's identity on which
  the authority gave the voter its leases, and any other storage is a voter that could not be read (`#anotherStorage`; L2740).
  Without that a key which had completed was proved not admitted.
- **A checkpoint missing for one of several homes went unnoticed.** `raft/base` holds a third and a fourth field now: whether a
  leader's checkpoint is taking the log's place, and the homes whose checkpoints stand in for what the log let go. A store that
  misses one of them stops as it opens. A record of two or three fields is read as before, and the next compaction writes the
  new form; an earlier version does not read that, as it does not read the record of eligibility with its fifth field (slice
  9a1). A retained directory with the old form counts as not read where its log begins after a base (`#homesUnknown`).
- **A leader's checkpoint that lacks a home of which the receiver holds an older one is refused** (`installSnapshot:`, by both
  stores), before anything changes. It was taken, and the receiver's own went, so that a leader's loss became the group's. No
  leader whose store is whole sends one: a home it has no checkpoint of was created after its base, and then nobody's covers less
  than the cut. This closes besides the one point at which the process could end in an installation and not start again, a gap
  that the method's comment had admitted since TM5.
- **Empty segments are let go before the last one is looked for.** A truncation empties them, synced, and deletes them, which
  nothing syncs. Where the power failed within the next append they could stand there again, the half written record was not at the
  end of the log, and the store stopped for damage. A segment that damage emptied is still missed, by the one after it or by the
  record of eligibility.
- **A rebuild is refused without the storage's identity**, and a voter given twice for a verdict is refused.
- **A node that finds damage as it starts ends**, with the reason on its standard error; `deploying.md` said that it runs on.
  `a_node_that_must_not_start_says_why_and_ends` runs both cases with real processes.
- **The reader's test of the store stays** (`TesseraStoreByChanceTest`, 240 sequences over `TesseraFailingDisk`): a process that
  ends before, within or after any change, also while the store opens, and a power failure that undoes deletions. With this
  day's repair of a checkpoint that ends at the eligible entry taken out, each of its six parts finds that fault. 16,000 further
  sequences found nothing.

## Implementation notes of slice 9a2 (the authority keeps several recovery lineages; TM9; 2026-12-30)

A restoration ends one recovery lineage for good and begins another (§6.4.3). This slice is the identity authority's part of
it: the records, the statements and the refusals. No home and no voter of a group takes part yet, and no profile lets a
deployment do it: `TesseraProfile restoreActivation` answers false, and only the tests switch an authority of theirs on. The
forms are the ones the administrator approved for the edition after 18.

- **Who holds what.** `TesseraLineage` is one lineage as a value; `TesseraLineages` holds a deployment's lineages, its
  registered backups and the rules, and answers either the record of an act or a refusal. The authority checks who asks, makes
  the record durable, applies it and signs, as it does with the issuer's records. `TesseraBackupRecord` (`Tessera-Trust`) is
  the description of a backup, `BKUP`; its test holds it and the statements 4 and 15 against the bytes that the
  specification's reference program encoded.
- **The records of the authority's journal:** 120 a backup registered, 121 destroyed; 122 a lineage reserved; 123 the
  present lineage fenced; 124 the baseline declared; 125 a body given up; 126 a machine's storage confirmed for a place. Each
  names its lineage. They are the port's own and stay out of the edition. *Amended:* 127 to 133 came later; the notes below tell of each.
- **The fence is one record** (123). Applying it closes every session that the old lineage issued, takes the highest of them
  as `S_fence`, drops its waiting requests for leases and its grants, gives every home the next allocation incarnation, so
  that what the old one left of its ranges stays spent, and passes to the new lineage's number, serving epoch, group and
  credential. There is no state in between in which the old lineage has stopped in part.
- **One lineage is current.** A session or a lease is given out in it alone. A request for a lease names its group, and a
  group's number is never used in a second lineage, so that an old voter's request finds no group. The new machines have
  names of their own for the same reason.
- **No lease before the wait has ended.** The new lineage's voters get none until `Δ_guard` after the last lease of any fenced
  lineage, the wait of an earlier one included where the one after it gave none; and none at all before the backup was
  confirmed to their storage. The baseline is refused as long.
- **The confirmation of a backup** (statement type 15, with type 4 beside it) goes to one storage of a place, once; the same
  storage gets it again until the lineage is in service. It is refused to a storage that holds another voter, an old
  lineage's among them as far as its leases named it.
- **An empty place** is one whose voter has not shown within the last minute that it runs on the storage confirmed for it: a
  request for a lease shows it, and so does the question for the fences (`showStorage:of:in:`), which a restored voter asks
  while it waits for its lineage's return to service. The minute is the port's own value. The word is kept in memory alone, so after a
  start of the authority the voters say it again. The deployment names the empty places it accepts, and those are exactly the empty
  ones: one it does not name, and one that is not empty, are both refused.
- **Two rights** (`restoredBy:bodiesGivenUpBy:`), nobody's unless the deployment names callers: one for the acts of a
  restoration, one for giving up a body. An administrator who may rotate keys has neither. *Amended on 2027-01-01:* three rights, see the last
  notes of this record.
- **The port's own refusals, beyond the text's:** a reservation that leaves behind a home which some registered backup holds;
  a return to service of a group without a majority, which could commit nothing; the destruction of a backup that a lineage not
  yet in service starts from. A reservation answers besides which homes no backup holds, since those would be lost. A
  reservation stops nothing, so the next one takes its place.
- **A backup may be of an earlier lineage than the one replaced.** A lineage that loses its majority before it was in service
  has no backup of its own, and the next one starts from the same backup as it did (§6.4.4, 'Restoring more than once').
- **Which lineage issued a session** follows from the fences alone, since IDs only rise: the first whose fence is not below
  it. A lineage that issued none has the fence of the one before.
- **Read as follows, not settled by the text:** a body may be given up once *any* later lineage has declared its baseline. The
  text asks for the baseline of "the restoration that fenced the lineage", which never comes where that restoration was itself
  replaced before its return to service. *Amended on 2027-01-01* (finding 51, T103, T105): once the lineage that is *current* has declared its, and no lineage is reserved.
- **With keys nothing is restored yet** (`TesseraIssuingAuthority checkRestores`): the new lineage needs an issuer that the
  trust root certifies for it, and every machine is enrolled again (slice 9g). Registering a backup works there already.
- **Tested** by `TesseraLineagesTest`, one of whose cases starts the authority again after every step. Forty-four deliberate breaks:
  42 were noticed, one showed a check that another had made already, which was removed, and one changes nothing that can be
  seen (what was shown in the old lineage is forgotten at the fence).

## Implementation notes of slice 9c (a home under a fence; TM9; 2026-12-30)

A home that was restored from a backup does not know what the old lineage did after the backup was cut. This slice is what such a
home answers, and what it keeps in its state about it (§6.4.3, 'The session fence'; §6.4.4). Nothing restores a group yet: the
tests put a replica of a log into the next lineage, with the authority of slice 9a2 fencing the one before.

- **`TesseraRecovery`** is the part of a home's applied state that a restoration left: its lineage, the fences before it, the
  first serial of its new allocation incarnation, the sessions whose table is complete (*settled*), the proofs for single keys, and
  the revision of the recovered baseline. A home of the first lineage has none, and its checkpoints keep their bytes: the part is a
  29th element that only a restored home's content has.
- **Three entries of the home's log**, the port's own (T17), of type `sessionControl`: SFN 106 installs the fences from the
  authority's statement of type 4, RCN 107 commits a proof, for one key or for runs of sessions, and BAS 108 declares the baseline.
- **Which lineage a home serves comes twice:** from its configuration, as the authority said, and from its applied state. While
  the two differ (`isBehindItsFence`) the home answers nothing out of its state, diagnostic reads included, and its leader is not
  ready: it commits SFN and nothing else (corrected with slice 9d, below), and its first block lies in the new incarnation's range.
- **Before the baseline** the answers are those of the decision T94 (`answerUnreconciled:`). A close is treated as a request
  that changes something. A fetch by another home is declined, so that its request is not staged on what the baseline may still
  change, and a request for an observation of publication is sent again. The check stands where deliveries are received and
  where a query is evaluated, since a direct query passes the first by; a test found that.
- **The fence closes every old session** by one range closure, so that an old key goes the way of the lookups as under any
  closed session, and can become no attempt. `ClosedSession` then asks one thing more than before: that the session is settled or
  that a proof for this key stands. Otherwise the answer is `OutcomeUnknown`, and nothing is committed for it, so that asking again
  costs the log nothing. What is shed for want of room under such a session is unknown too.
- **What the image shows keeps its force:** a completion, a conflict, a retired key, a retired session.
- **An incomplete session is not compacted**, alone or in a run, and so pins the horizon for good where nothing can settle it.
- **A proof names the lineage whose requests it is about,** and is refused unless that one issued the session: what a later
  lineage's log shows proves nothing about it. What one restoration settled stays through the next.
- **A home that begins in the new lineage** gets the same fence with every session at or below it settled (`isNew`): it did not
  exist, so nothing can have been admitted at it.
- **Every OID below the new incarnation's first serial is spent** unless something is published under it: the authority gives a
  home's serials in ascending order, so that no list of the abandoned ranges is needed.
- **A restored home dispatches nothing,** since the identifier that orders dispatches is not defined across a restoration
  (§6.4.1).
- **The new refusal reason `Unreconciled`** ends by itself, and a caller may send again (`TesseraRefusalReasonsTest`).
- **Not in it:** the completions that reconciliation recovers (the third kind of RCN, `LATE`), and the group that starts from a
  backup (slices 9b, 9d and 9e2); lineages in the history format and the oracle, which come with the first simulated restoration.
- **Tested** by `TesseraHomeUnderAFenceTest`, 15 cases. Of 36 deliberate breaks seven were not noticed at first; five cases
  were added or widened for them, and all 36 are now.

## Implementation notes of slice 9b (a backup of a group; TM9; 2026-12-30)

- **`TesseraBackup`** (`Tessera-Recovery`) is the artifact: its description (`BKUP`, slice 9a2), a copy of each home and the
  entries of the group's log after the least of their cuts, through a position that the replica making it knows to be
  committed. It is made from what a voter's store holds verified, and refused while a home of the group has no checkpoint yet.
- **What the port writes in it,** which the edition leaves to the profile: a copy is a checkpoint's content (CKC), an entry the
  canonical bytes of its seven fields, its own checksum among them.
- **Nothing in it is taken on trust.** Each part is compared with the description, by digest and then by what it says of itself:
  the copies' cuts and revisions, the entries' order, log and terms, and that they end at the position. The description is compared
  with the authority's registration for the new group (type 15), and its statement of the fences (type 4) has to show the backup's
  lineage fenced and the new one not in service. The replica's own signature was looked at once, when the authority
  registered the backup (§6.5.5).
- **The new group begins with the state at the backup's end, not with the old log.** `copiesAtMyEndFor:` applies the entries to the
  copies as a replica applies them, over a log that does nothing else (`TesseraBackupLog`). The same bytes come out at each
  machine, also from the backup of another voter that had dropped more of its log. So no entry of the old lineage stands in a
  log of the new one, and what the old voters can still show after the backup's position is replayed at the same place (slice 9e2).
- **A new voter's store** then begins its log after that position, with the position's term as its current term, so that the
  terms of its log go on rising, and without a vote. It has to hold nothing of a voter. A process that ends within the
  installation goes on where it is called again.
- **Not in it:** a file, and an operator's command for either end (slice 9g).
- **Tested** by `TesseraBackupTest`: two real homes over one log of two terms, the real authority, a process that ends
  before each change of the installation; 26 deliberate breaks, all noticed.

## Implementation notes: a home created after a compaction (2026-12-31)

- **The fault, as old as compaction with several homes:** a replica that has applied nothing starts from its voter's checkpoint of
  the home, or from the log's first entry. A home created after the log was compacted has neither (§1.1.2, §5.1). Its leader never
  became ready, and `coveredCut` kept the group from compacting again, since one home had no copy. Found by the first restored
  group, whose log begins after the backup's position; forced then in a group that was never restored.
- **The rule was there already:** a prefix is dropped only through what every home's copy covers, so that every entry of a home
  without a copy lies after the base (L1015). `startOf:` of both stores says so, and `beginAfterBase` of the home acts on it.
- **A home whose copy is lost must not begin empty.** The store answers only where the base record names the homes whose copies
  stand in for the prefix, and this home is none of them. A record of 0.11 or earlier names none. The store completes it when it
  is told homes of which it holds every copy, at the first start of a node after the update.
- **A leader sends no checkpoints** while one of its homes has no copy and it cannot show that home to be new: the peer would take it
  for a new one.
- **Tested** by `TesseraHomeCreatedLaterTest` (the home opens, and the log is compacted again; a follower that was down meanwhile) and
  by `TesseraStoreEndingTest testWhereAHomeWithoutACheckpointBegins`.

## Implementation notes of slice 9d (a group restored from a backup, simulated; TM9; 2026-12-31)

A whole group begins from a backup, in simulated time, while the old one runs on: steps 1 to 4 and 6 of §6.4.3. Step 5, what the old
voters can still show, is slice 9e2. An independent reader went through the slices 9a2, 9c and 9b meanwhile. What the reader found stands
below, each point forced by a test before it was repaired.

**The simulated restoration**

- **Each lineage has a world of its own** (`TesseraWorld restore:homes:storages:at:quota:`), and they share the identity authority alone,
  as machines of two lineages do. The new world's time goes on from the old one's, so that the authority's clock runs for both.
- **The machines ask, the homes follow.** From its start until its lineage is in service a machine shows the authority its storage every
  ten seconds and gets the statement of the fences (`TesseraWorldRestoration`; the approved formats, 7). It hands the statement to each home
  that it runs. A home keeps it while it needs it, at followers too, and whoever leads commits what it allows (`followFences`): SFN, and BAS
  once the statement says that the lineage is in service. An entry that was refused is tried again after a second.
- **Placement generations** of a lineage are its number (§6.4.3, step 1): no home moves in Phase 0, so that each home has one in a
  lineage, and the authority reserves the number with the lineage.
- **A home's allocation incarnation** is part of its configuration. A leader names it as it asks for a further range. It said 1 before,
  which the authority refuses after a fence: a restored home would have stopped allocating at the end of its first range.
- **The leases last ten minutes in these runs**, in place of the profile's hour (T39).

**What the reader found**

- **A leader behind its fence is not ready.** `ensureReady` answered its term, and everything that asks for readiness went on: certified
  closures, checkpoints, ticks, and after `T_retire` the compaction of sessions of whose incompleteness only the fence tells. A key that
  the old lineage had run was then `SessionRetired(NoAdmissions)`, proof that it never ran. Now such a leader commits its fence alone.
- **A home is new where its first reservation is its first ever** (its lowest serial is 1), and no longer where its revision is 0. The
  authority never gives a serial twice, so that a home that existed in an earlier lineage begins above it. A home that no backup holds
  begins empty, as the deployment was told, and its old keys are `OutcomeUnknown`, no longer `ClosedSession`.
- **After a restart of the whole group** a leader does not know its own SFN to be committed. It settles its log with a `NoOp` first
  where the log holds an entry of the home that it has not applied. A second SFN or BAS changes nothing: applied as before it took the
  return to service back.
- **An old voter's store is not taken for one already installed** because it begins at the backup's position. A vote, a record of
  eligibility, an entry or another copy says otherwise (`isInstalled:in:`).
- **A backup is replayed under the name of the log its entries come from**, which stands in the identifiers of their transitions. The
  manifest in the receipts is the deployment's (its name's digest) and so the same in every lineage. A manifest of the code (T61) will have to
  stand in the backup.
- **The fence looks once more at the homes**: one created, or put into a backup, since the reservation was in no answer to the
  deployment, and the reservation has to be made again.
- **The state digest covers `recovery`**, and `openIfLeading` answers nothing behind the fence. A request for an observation of publication
  is sent on, as the notes of 9c said: the check compared with a selector that does not exist.

**Tested** by `TesseraRestoredGroupTest` (§7.6 L2679 to L2684, L2705, L2710 to L2713), `TesseraSameRevisionTwiceTest` (L2703),
`TesseraLongWaitForAFenceTest`, `TesseraRestoredRangesTest` and `TesseraRestorationByChanceTest`: two homes, forty rounds of faults and
requests at each of eight seeds, and 300 seeds once by hand. 37 deliberate breaks are noticed, and those of the slices before still are.
L2714 cannot arise in the port as it is written: a voter
records what is eligible before it acknowledges.

**Not in it:** lineages in the history format and in the oracle, so that these cases are judged by their own assertions
(`isOutsideTheFormat`); what the old voters can still show (9e2); nodes (9g).

## Implementation notes of slice 9e2, first part (what the old voters show is brought back; TM9; 2026-12-31)

Step 5 of §6.4.3. A backup ends where it was cut. What the old group did after that stands in its voters' directories, and slice 9e1
judges what of it is shown committed. This part uses the judgement: the new group begins with the state at the last entry that can be
reached, and commits what that settles about old requests.

- **One state, made in one place** (`TesseraReconciliation`). It replays every entry that is shown committed, from the image that
  reaches furthest: the backup, or the checkpoints of an old voter, where the old group compacted its log past the backup. The result is a
  backup without entries (`recovered`), so that no new machine replays anything by itself and none can come to other bytes. Images that
  reach equally far give the same bytes; a test holds that.
- **A home created after the backup comes back too:** its whole history is in the logs, or a later checkpoint holds it.
- **The authority names the recovered state in the backup's place** (record 127, `recoverGroup:in:from:caller:key:`), on the order of
  whoever may restore. Nobody signs it: what the old voters showed is the deployment's evidence. It is refused before the wait after the
  last old lease is over, since the old voters may commit until then; once a machine of the group was given the backup; and where it
  goes less far than the backup or lacks a home of it. The statement of type 15 keeps its form and names the new digest.
- **What is settled** (`settledRunsOf:from:through:`): every session of the old lineage but those with an open key, where enough voters
  were read to leave no room for an entry that nobody shows. Where the voters show more to be committed than can be replayed, a
  session stays open under which a completed key or a compaction is shown that the state lacks; and all of them do where such a key's
  session is unknown, since a checkpoint names keys by their digest. In an open session a key that is shown never admitted gets the proof
  for itself (`provedKeysOf:`).
- **The home commits it** as RCN 107 (`reconcileBy:`), before the baseline or after it, and nothing twice.
- **On whose word** is left to the nodes (slice 9g): in the simulation the case is the deployment.
- **Tested** by `TesseraReconciledGroupTest` (three voters, one, none; an open key beside a proved one; a home created after the
  backup; an old group that compacted past it), `TesseraReconciliationTest` (evidence by hand, where the voters show more than can be
  replayed), a case of `TesseraLineagesTest`, and in two seeds of three of `TesseraRestorationByChanceTest`; 300 seeds once by hand. 22
  deliberate breaks, all noticed after six cases were added.
- **Not in it:** what is found only after the group has a state of its own (`LATE`; second part, below), and the report to the deployment.

## Implementation notes of slice 9e2, second part (a request found too late; TM9; 2026-12-31)

An old voter's directory may turn up when the restored group has long gone on. What it shows completed cannot be brought into the
state any more. Decided (T93, T96): no object changes, the answer says so, no effect is sent, and a person decides.

- **The home commits the finding** as RCN 107, kind 3 (`recordLate:issuedIn:evidence:`), and answers the key from then on with the
  outcome and the receipt of that time. It is evidence for that key alone. It is refused where the home committed proof that the key was
  never admitted, since one of the two is wrong then. `TesseraReconciliation latesOf:since:` finds them: every completion in the state
  that the old voters show and not in the backup from which the group began.
- **`LATE` stands beside the answer** (code 51, `TesseraRecords lateKey:lineage:record:serving:revision:`; the two approved vectors are a
  test): also beside `RetiredRequest`, which alone would say that the change was made here. It is an element of `TesseraRecovery`, so a
  further restoration keeps it.
- **An answer from a restored home names two lineages** (finding 48): the one that completed the request, in which the receipt's revision
  counts, and the one that serves; a strict read names the second. The port's wire form of an answer has two elements more then, and
  is unchanged for a home that was never restored.
- **The façade signals `TesseraChangeLost`** in place of answering a value. To resume it is to take the old result. A
  rejection found late lacks no change and is signalled as a rejection.
- **The deployment's list** (`lateReport`): `LATE`, outcome, receipt, the effects held, and the binding where a log of the old voters
  still has the request's entry; a checkpoint has its digest alone. An item stays until `decideLate:evidence:` (kind 4). Until then the
  result is not retired and the session not compacted (`awaitsDecision:`; §1.5 names conditions that retirement needs, and no duty to
  retire). The decision starts the retirement's delay anew, since the first may have ended without it.
- **Tested** by five cases of `TesseraHomeUnderAFenceTest` and more there on retirement and compaction, one of
  `TesseraReconciledGroupTest`, two of `TesseraReconciliationTest`, one each for the wire, the façade and the record, and in a third of
  the seeds of `TesseraRestorationByChanceTest`; 300 seeds once by hand. 35 deliberate breaks, all noticed after seven cases were added.
- **Not in it:** whether a held effect is found at its recipient or shown never sent, which needs the journal's word (§6.4.4). The list
  shows every effect as held.

## Implementation notes on a second reading of slices 9d and 9e2 (TM9; 2026-12-31)

An independent reader forced ten faults in slices whose own tests were green. None of it had left the branch. What changed:

- **A store holds back its base for every home that it knows of**, not only for those that the node told it: also those that its log has
  an entry of, and those whose copies it holds (`homes` of both stores). A node that still ran without a new home let that home's entries
  go, and took the home for a new one when it was told: it answered `Unrecorded` for a committed request and opened the home a second
  time. This came with the repair by which a later home opens at all. A snapshot that lacks a home of which the store has committed
  entries is refused. A base record of 0.11 is completed only where the log shows no further home. A node of one home tells its
  store too (`TesseraNodeMain storeOf:homes:on:`).
- **A backup is evidence for the judgement of the old voters** (`TesseraVerdicts withWitness:`): its last entry was committed, so a
  majority held it, and voters that cannot have held it are refused; so for every witness. Each entry of the backup is compared with
  what they show.
- **An entry that nobody shows keeps a home's sessions open** (`hasGapFor:`): at an index known to be committed, where a majority may
  have held an entry that is in no log that was read and in no checkpoint of that home.
- **A home settles only what it holds** (`reconcileBy:`). The report names for each settled session what stands for its keys, and the
  home compares: a report about another state than the group began with leaves the session open, and the home answers which. So
  the log of the first lineage may be brought to the third (§7.6, L2695 to L2700): what it shows completed is told with `LATE`.
- **A home that the evidence shows and the reconciliation was not given is refused;** one that the recovered state lacks has nothing settled.
- **Replaying across two lineages:** entries are applied under the name of their own log, and the state is labelled with the lineage and the
  group whose voters show it, in which its position and revisions count. Record 127 has two fields more for that, and is refused where a
  home of the state is in another new group's backup.
- **Tested** by the reader's cases, taken over in short form, and 43 deliberate breaks, all noticed. `TesseraRestorationByChanceTest` now has
  faults in the old group after its backup too: over 300 seeds the old group confirmed 1,368 such requests, and the new one denied
  none of them.
- **For the nodes (slice 9g):** a machine goes on asking for the fences while one of its homes needs them, since a home drops a
  statement that it cannot verify yet; and whoever reconciles reads the old directories after the authority's wait is over.

## Implementation notes: the histories of a restored group and their checker (TM9; 2026-12-31)

- **One history tells both lineages** (the format's version 13, `tessera/docs/history-format.md`): the old group and the new one run side
  by side on one clock over one authority. The header says from which group and position a group began; the authority's fence and return to
  service are events; what the homes commit of either, and of reconciliation, are entries (`TesseraHistoryWriter linesFor:acts:`).
- **The checker was written by another hand from the format and the specification alone** (T27; `tessera_support/oracle/lineages.rs`;
  `tessera/docs/checker.md`, "Several lineages"): 153 fixtures of the version, 152 rules broken one at a time, each noticed. It knows the
  whole log of every group, so it knows what each lineage carried out, and judges every answer, proof and `LATE` by that.
- **What the comparison brought.** The first one rejected 321 of 322 histories, for how they were written: the format did not say that the
  state a group begins with is its first checkpoint, nor that the fence records the image's proofs again (L1777); the writer left out homes
  opened later, the recipient's kind, and old entries that only a late reconciliation shows committed. No wrong answer to a caller was
  among them. Now all are accepted: every restoration case and 300 schedules by chance.
- **It refuses what it should:** five breaks of the implementation itself. With four the histories are rejected (`denial`, `fenced-incomplete`,
  `late`, `proof` and others); with the fifth, unread voters taken for voters that lack an entry, the evidence contradicts itself and the runs
  stop before anybody is answered.
- **A world remembers how far each group was ever known to be committed.** Its voters forget it when they start again and hear no leader,
  and the history would then end before the truth does.

## Implementation notes on a third reading (TM9; 2026-12-31)

Another independent reader took the repairs and the late findings, asking first whether a deployment that was never restored is worse off.
What changed:

- **A node of several homes shortens its log as far as all of their checkpoints reach** (`compactThrough:home:by:`, as the simulated world
  always asked). The loop asked for its own checkpoint's cut alone, and where another home's was older nothing went: with checkpoints in
  turn the log stayed whole until the store was nearly full. A fault since nodes have several homes, 0.11 among them.
- **A leader that may send no checkpoint sees so before it reads one**, at every heartbeat; and a request at a home that was never restored
  decodes its key once less.
- **A report is about the sessions of one lineage.** What a home of lineage 2 had found late about lineage 1 is no part of the report on
  lineage 2; named there, it had the home refuse all of it.
- **A checkpoint does tell a completed key's session:** beside the completions it lists the keys of every session (element 20), those
  whose results are discarded too. So one discarded result keeps its own session open, and no longer every one.
- **What a restoration commits is included in time** (§1.5 L812): a leader cuts a checkpoint after a fence and after a late finding, as after
  a request.
- **A lineage given up before a backup of its own was made** may have begun from a recovered state (record 127): the next one is
  reserved from the backup that a machine made, and may still begin from what its voters show.
- **A machine that never installed the backup was no voter** (`TesseraVerdicts of:mechanism:beganAt:`). Its empty store would have
  contradicted the machine that had.
- **`TesseraChangeLost` is for a change:** a rejection found late, its result discarded since, is a retired request as any other.
- **Tested** by the reader's cases and three more; 16 deliberate breaks of it, all noticed, and the earlier ones repeated.
- **Left as it is:** an entry of a deposed leader keeps its session open for good where voters have compacted past it, although their
  checkpoint shows that its key never completed. The specification does not name a checkpoint as proof that an entry was not committed
  (§6.4.4); 2 of 240 schedules by chance came to it. The answer stays `OutcomeUnknown`, which is true.

## Implementation notes: the issuer of a further lineage (TM9, slice 9g0; 2026-12-31)

An authority with keys can now fence its lineage and serve the next one. Restoring stays disabled in the profile (T94), and no operator can
order it over the wire yet (slice 9g1).

- **Each lineage has an issuer of its own** (§6.5.3), with its own key pair, enrollment master secret, enrollment records, epochs and floor.
  The trust root certifies it, so **the root's key is needed at a restoration**: where it is lost, nothing can be restored.
- **No fence without a successor.** The order is: reserve (122), `makeNextIssuer`, the root's `certifyIssuer:`, `beginNextIssuer:` (91), then the
  fence (123). It is refused until the next issuer has begun and while this process lacks the issuer's pair or its own machine's pair there,
  since after it nobody could certify or sign anything. A reservation that is replaced takes a new number and so another certificate.
- **The journal's records keep their form.** 91 carries the signed issuer, which names its lineage; 92 to 104 are of the lineage that is current
  at that point, since the issuer of a reserved lineage does nothing but begin. What was signed in a fenced lineage can still be judged under
  its last floor: a backup made before the fence may be registered after it.
- **The door passes with the authority.** From the record of the fence on nothing that waits on a channel of the old lineage is answered; the
  loop closes them all and listens on the same port in the new lineage. Openings, enrollments and channels name their lineage (R9.4, R9.5), so no
  machine of the old one comes in again, after a start and after the body was given up too.
- **Every machine is provisioned and enrolls anew**, callers, the journal and the operator's own among them. It may keep its data directory: the
  trust of each lineage has a journal of its own there (`trust`, `trust.l2`), and a process opens the last one it was provisioned for. The
  authority goes by its journal instead, since it is provisioned for the next lineage before the fence.
- **Names carry the lineage.** Provisioning numbers begin at 1 again, so the secret `node-1.p1` of the first lineage would have been taken for the
  second one's; it is called `node-1.p1.l2` there.
- **A machine named `issuer`** at the authority had its own first key pair taken for the issuer's. It is refused now, in the first lineage too.
- **Tested** with a stop before every change of the authority's disk from the next issuer's beginning to the fence, with true keys, and with 24
  deliberate breaks, two of which showed that nothing had checked that the new lineage lives without the old issuer's keys.

## Implementation notes: the steps of a restoration over channels (TM9, slice 9g1; 2026-12-31)

- **The wire** has one more request, `[13, step, argument, key]`, and its answer `[13, step, result]` (`TesseraAuthorityWire steps`): register, reserve,
  makeIssuer, beginIssuer, fence, recover, confirm, show, declare, surrender, destroy, standing. It is the port's own; no approved format changes.
- **Who may ask.** A replica of the group confirms its backup and shows its storage, for its own group, and its machine is the one that the channel
  names. A backup is registered by such a replica, or brought by a caller with the right to restore, since the replicas of a fenced lineage have
  no channel. Every other step is a caller's with that right, giving up a body one with the other right (T92). An administrator has neither.
- **The switch stays off** (T94). `TesseraAuthorityMain runAuthority:obeying:restoredBy:bodiesGivenUpBy:lossesDecidedBy:oneHolder:period:bound:testing:` takes the rights, and
  the authority refuses every step but one except in a test's process, which says so on its Transcript. No request leads to the switch. The one
  is a voter's: it registers its backup, since one that was not registered when it was made could never be restored.
- **The fence names both lineages**, so that an operator never fences for another reservation than the one seen. It ends the operator's own
  channel after the answer. The same step provisions that machine for the new lineage with the roles it had, and the answer names the files to
  carry. Where they cannot be written the fence stands, and the answer says what is left to do at the authority's machine.
- **`TesseraRestorer`** is the operator's side: `standing` lists lineages, usable backups with their digests, places that do not run yet, homes in no
  backup and how long an old lease may last. A second `reserve:lineage:` of the same orders nothing.
- **The facts of a deployment** as a node of 0.11 reads them name no lineage. Such a node would begin the homes of a restored lineage empty, so
  they are refused there; a form that tells of the backup comes with the node that reads it (slice 9g3).
- **Tested** over channels from the backup to the return to service; 19 deliberate breaks, all noticed. An operator's process of its own has not run
  these steps yet: that comes with the backup of a running node, which they start from.

## Implementation notes on a fourth reading (TM9; 2026-12-31)

An independent reader took slices 9g0 and 9g1, asking first who gets a right that is not theirs. What changed:

- **An excluded machine orders no fence.** Its credential stands until the floor passes it, and the fence would have provisioned it for the next
  lineage, although nothing more may be issued to it (§6.5.3, "Exclusion").
- **After the fence the authority listens where it did before.** The loop had kept the port's number alone, which is the loopback one, so an authority
  that was told an address was reached by no other machine. Where somebody took the port meanwhile, it says so and tries again.
- **The key pairs of a later lineage have names of their own** (`authority.l2`). A pair that a rotation replaced is destroyed by its name at every
  start; the pair made for lineage 2 had taken such a name, and the next start in lineage 1 destroyed it.
- **A reservation can be made again** after a home was created, which the fence asks for, and with `reserveAgain:lineage:` where the next issuer's key
  pair is lost, since the root certifies no second key for one lineage.
- **`standing` tells of a recovered state**, which no machine made. It had failed for good after the step `recover`.
- **Giving a body up and showing a storage ask the switch too.** Registering a backup does not, on purpose: see slice 9g1.
- **A failed write of the next issuer's files** is told, and the step can be asked again: what the machine keeps of that lineage is opened anew. A failure
  of the authority's own journal ends its process as ever, and is no longer taken for the failure of another file. A store marks itself as
  stopped only while the failure unwinds, so whoever handles one has to ask afterwards.
- **A trust journal whose directory is lost stops its machine** in a later lineage as in the first. The machine had started in the lineage before.
- **Homes are added after a restoration** by the same step as before, with either certificate.
- **A compaction reads each home's checkpoint once** and not twice; that second pass had come with the repair for nodes of several homes.
- **Tested** by the reader's cases and three more; 16 deliberate breaks, all noticed, and the earlier ones repeated.

## Implementation notes: the backups of a running node (TM9, slice 9g2; 2026-12-31)

- **Beside the loop and not in it.** Reading and checking a log of 48 MiB takes five seconds, and elections begin after two. `TesseraBackupKeeper` runs
  in a Task of its own and reads the voter's files itself (`TesseraFileStore node:besideVoterOf:prefix:`), through the disk that writes nothing
  (`TesseraRetainedDisk`). It asks the loop three short questions: how far the log is committed, what the machine says of a backup
  (statement type 11), and that the authority register it, on the channel on which the voter asks for its leases.
- **A Task for each round.** What runs out of memory ends its Task, which then says nothing any more, and nobody would have noticed that a node makes no
  backups. The Task that starts the rounds takes next to no memory; it tells how one ended and waits an hour before the next.
- **The files change under the reader.** The voter may compact its log, replace a checkpoint or cut off an uncommitted end between any two reads. What was
  read then does not fit together, and the reader stops as at damage and begins again a minute later. No lock and no pin: a compaction
  follows a checkpoint, and those are half an hour apart. It does not look at the vote and the record of eligibility, which change with every entry.
- **How far the log is committed is asked before any of it is read,** and only of a voter that hears a leader. An entry read earlier may have been cut off since and another committed in its
  place; the backup would then hold what no majority ever had.
- **One file for a backup** (`TesseraBackupFile`), as records of the log's form: the description first, then the copies of the homes, the entries in
  parts of about 8 MiB, and last what the replica says of it, signed. A file with that record is whole; one without is what a process left that ended, or
  a copy taken too early. After it comes a note that the authority registered it. It is a sequence of appends in one file and not a directory, since the
  data directory's operations make directories and remove none.
- **The disk is the voter's too.** A full one would stop the voter. So the part of a backup that could not be written is deleted at once, and old
  ones are let go whether or not the authority can be reached. The last registered one stays beside those kept, and a damaged file is told and left.
  What a stop left of the one being written is known by a file that holds its name, and nothing else is deleted but what a killed write of that small file itself left, `.<name>.replacing-<process>-<number>`
  (since 2027-01-02; `TesseraFileStore class >> removeLeftoversIn:of:`, which a node asks for its data directory too as it starts).
- **A backup is written in pieces of 1 MiB, each synced** (since 2027-01-02; a record of up to 8 MiB was synced at its end before). The loop syncs its log several times in a pass, and
  a file system may let each of these wait until what others wrote has gone out. Measured beside a file of 64 MiB that is written again and again, on a Linux
  machine with a fast disk: of 100 small syncs, 99 took at most 1.6 ms with pieces of 8 MiB and 0.4 ms with pieces of 1 MiB; on a Mac 9.1 ms with either. How it is on a slow disk was not measured.
  To write 48 MiB so takes 0.2 s more on that Mac, and no longer on the Linux machine.
- **Who asks for a registration is answered at once where the channel that carried the question has ended,** or where the question never went out (since 2027-01-02). An answer comes on that channel alone, and the
  keeper waited out the 10 seconds before. They still count for an authority that is connected and says nothing. The keeper asks twice in a look, and the next look is a minute later: after a lost channel
  the second question used to find the new one. So a backup may be registered up to a minute later than before.
- **The authority is not told of a deleted backup.** Its list names every backup that was registered and not destroyed on an operator's word
  (record 121). Only who holds the files knows which are there; a node's word would say no more about the copies that were made of them.
- **Measured** on a Linux machine, a log of 48 MiB in entries of 8 KiB and a copy of 8 MiB: opening 1.8 s, reading 3.4 s, writing 0.5 s. The longest time in which another
  Task got no turn was 111 ms on one worker (up to 163 ms before the change below) and 12 ms on many, against 6 without a backup. The process's memory rose by 480 to 580 MB. It had been up to 930, until the
  list of entries was joined in one copy for its digest and read once, not twice. 40,000 entries of 256 bytes take 20 s in all, on the reader's own time.
- **Tested** over a disk that changes before each of the reader's calls in turn, over one that ends at each point of the writing or is full in its midst, over real loops with the
  authority's process, and with three nodes as processes that back up every two seconds under a caller's load. 52 deliberate breaks, all noticed.

## Implementation notes on a fifth reading (TM9; 2026-12-31)

An independent reader took slice 9g2, asking first what makes a running group worse off and then what makes a backup none. What changed:

- **What is registered was read again, whole.** The parts of a file were synced only with its last record, and the first and the last record were looked at
  before it was registered. After a loss of power within that sync a file without its entries could have been registered, and the good one before it deleted.
  Each record is synced now before the next is written, and a file is read again, record by record, before it is registered: the checksums, each copy
  against the digest in the description, how many entries there are, and the description against the node's group. Read as a whole it would have taken another
  400 MB. A backup of 48 MiB of log rose the process's memory by 830 MB on one worker and 650 on many, once each, and took 5.2 s.
- **A home that was opened and never used no longer keeps its group from having a backup.** It gets no checkpoint, since only a completion asks for one. Its entries
  all lie in the log, and the keeper makes the copy that a checkpoint would have been (`TesseraBackup copyOf:in:through:`). So the first backup waits for no
  checkpoint either.
- **A node that hears no leader says so** and makes none. It had taken its own stand for the group's: right after a start, when the voter knows no more
  committed than its log's base, and for as long as it was cut off, silently.
- **The looks go by the clock that nobody sets.** A wall clock that was set back while the node ran had ended the backups until it caught up, without a word.
- **Damage is told, and left where it is.** What a stop left had been told from a damaged file by its place, the last one, and was deleted. A note of the
  registration that was cut short is written again in its place, and one file that cannot be read no longer keeps the others from anything.
- **A store whose base names no homes** (a version before TM9 wrote it) is not backed up while the voter has not named them: a home that lost its checkpoint would be missing
  from the backup.
- **Ten minutes at least** lie between two backups. The authority's journal takes 82 bytes for each and is never shortened: 818,400 of them fill it.
- **After a full disk** the next attempt comes an hour later, not at each look. That a voter which writes in that moment stops is so for whatever else fills its
  disk; the guide says how much room it takes, and how much memory.
- **The machine signs for its own group and lineage alone,** whatever it is handed.
- **Tested** by the reader's cases, turned round, among them one that holds the order of the first question and the reading; 83 deliberate breaks, all noticed.

## Implementation notes: a node that begins from a backup (TM9, slice 9g3; 2026-12-31)

- **The facts of a lineage** are asked by another request, `[1, 2]`, and have a thirteenth field: the lineage, its fencing mechanisms, the allocation
  incarnation of each home, and what the group begins from, by its digest (`TesseraAuthority lineageFactsOf:`). A machine asks by the lineage of its own
  trust, so that a node and an authority of which one is of 0.11 still understand each other in the first lineage, whose bytes do not change. Whoever asks
  the old way in a later lineage is refused, as before: it would begin the homes empty.
- **The authority reserves the homes' new ranges as the lineage begins,** and completes that at its next start.
- **Each lineage has a directory of its own for the voter's store,** `raft`, then `raft.l2`. A machine that serves in the next one too keeps what its old
  voter left, untouched, for the reconciliation, and nobody has to move anything. The group's log has another name as well.
- **`TesseraRestoredStore` begins the store,** once, before the node runs. The file has to be the one whose digest the facts name; then the authority is asked to
  confirm it to this machine on this storage, and its two statements are compared with the file; then the state at the backup's end goes into the empty store.
  A node never begins empty where its group did not: without the file its process ends and says which one is wanted. Started again it needs no file.
- **The receipts stay what they were,** byte for byte, since the identifiers in them come from the old log's name and the manifest from the deployment's.
- **Until the lineage is in service** the loop says every ten seconds that its machine runs on that storage, and hands the authority's statement of the fences to its homes.
  The authority declares nothing while a place has not said so within a minute.
- **Tested** over the real authority with a store on a disk that ends at each point of the beginning, and with processes: three nodes back up and are killed,
  the operator takes the steps of slice 9g1 from a process of their own, three new machines enroll and begin, and are in service 15 s after the last of
  them started, most of it the wait for the old leases. 30 deliberate breaks, all noticed.
- **Not yet:** what the old machines still show (slices 9g4 and 9g5), so everything after the backup is unknown; several groups on nodes; the guide.

## Implementation notes: the record of what was kept (TM9, slice 9g4; 2026-12-31)

- **Authority journal record 128** `[128, reading, caller, key, lineage, group, machine, kind, storage, digest]`: the state of that old voter is retained in place (1), as a
  copy (2), or not (0). It is an act of whoever may order a restoration. A later one takes the place of an earlier one, since a disk may be found, or a voter
  started by mistake while a copy exists. Once the body of the lineage is given up every voter counts as not retained and nothing more is recorded.
- **Not before the old leases have run out** on the authority's clock: what the voter still wrote would be missing. The operator's command asks and waits for the same.
- **`digest` covers every file of the voter's store** by name, size and content (`TesseraKeptDirectory`). A voter that is started again writes its term and its vote, so
  its directory is another one and is not read, without any counter of starts. What it cannot tell is whether a voter was started, or a copy made too early,
  before the record: that is the operator's word, as the specification has it.
- **`storage` is the one on which the authority gave that voter its leases.** A directory of another storage is refused, and so is a voter that never had a lease: it
  acknowledged nothing.
- **A voter of which nothing was said yet** is told apart from one that is not kept. The operator sees both (`TesseraRestorer standing`).
- **A directory is named by one name** under the data directory of the operator's process, since a path there has four names at most and the store needs three.
- **Tested** with 32 deliberate breaks, all noticed.

## Implementation notes: what the old voters show beyond the backup (TM9, slice 9g5, first half; 2026-12-31)

- **`TesseraGroupRecovery`** reads the backup's file and the kept directories, all in the data directory of an operator's process, has `TesseraReconciliation` bring the
  state as far as they show it committed, and writes that state into a file. Only then does the authority hear of it (record 127), so that it never names a
  state that nobody has. The new machines begin from that file in the backup's place.
- **It concludes nothing where the operator can still settle something:** a lease that may be in force, a voter of which nothing was said, one that is recorded as
  kept and was not given or is not what was recorded. A voter that cannot be read is never passed over in silence.
- **It may be run again,** with a voter more, from the file that it wrote, until a machine of the group has begun. If that file is lost, the same voters and
  the file before it bring back the same bytes.
- **The homes are told as to the group's nodes,** by a `TesseraNodeMain` that does not run. The present lineage's configurations replay the old entries, under the name
  of the log that they come from.
- **Which voters belong to a backup** is found from the lineages: the group that the backup was made of, or the group of the lineage that ended last that began from it.
- **Tested** over the real authority, and with processes: of three killed nodes two are read, the request answered after the backup is answered with its old receipt, and
  the group goes on from there.
- **What the evidence settles about old sessions** is the second half, below.

## Implementation notes on a sixth reading (TM9; 2026-12-31)

An independent reader took slice 9g3. What changed:

- **A restored home takes its own objects of before the backup for its own.** After the fence it knew the ranges of its present allocation incarnation alone: a request that
  declares an older object was looked up at the authority each time, never admitted where the object's closure reaches another home, and an old OID with nothing
  under it was called not published yet, though it is spent. Every OID of the home below the present incarnation is one range now (`TesseraHome ownRangeOf:`).
- **Facts are cached in a later lineage once the store has begun,** and asked for again where they name fewer homes than the node was told of. A node that was started too
  early had kept what the group began from at that time, and refused the right file for good. The second case holds in the first lineage too: a node did
  not start after a home was added.
- **A voter that has stopped** neither shows its storage nor asks for a lease. The operator would have been told of no empty place.
- **An authority that restores no more answers `show`.** The return to service would else have reached no node that asked after it.
- **The refusal of a step names the step,** so that a refused `show` does not end a registration.
- **A store that has stopped or is being rebuilt is left alone** when its node starts in a later lineage.
- **The confirmation is asked for last,** since it is given once and the group begins from nothing else after it.
- **Tested** by the reader's cases, turned round, and 32 deliberate breaks of this and of the recovery, all noticed.

## Implementation notes: what the evidence settles, told to the homes (TM9, slice 9g5, second half; 2026-12-31)

- **An operator's order goes over the identity authority** and not over a node's door for callers. Every other step of a restoration does, the right is
  checked there (`TesseraAuthority checkOrderFor:in:caller:`), and a node believes its authenticated channel to the authority as it does for its leases. So no
  node has to know who may order what, and nothing is signed that was not signed before.
- **Two steps on the wire:** `#settle`, an operator's, `{ group. home. the order's bytes }`, answered with the home's result or nil while there is none, and asked again; and
  `#orders`, a machine's, `{ group. nil or a result }`, answered with the next order. The node that leads its group asks every ten seconds in a later lineage that is in
  service, and at once when it brings a result. The authority keeps orders in memory alone: what a home commits stands in its log.
- **An order** (`TesseraHome carryOut:`) is a report to commit, a decision about a late finding, or the question what is open. The leader alone answers. One that is lost on
  the way is given again, and nothing is committed twice.
- **A report is cut into parts** that stand by themselves and fit a frame, the completions that the home lacks first (`TesseraGroupRecovery ordersFor:`).
- **A running node's backup ends after its copies.** What it holds in entries counted as missing when a voter was found later. That left sessions open which the group
  could have settled; it told nothing false. The copies are brought to the backup's end first (`TesseraReconciliation copiesAtTheEndOf:`).
- **The operator is told** which sessions stay open because a home holds other requests than the logs show, and of each request that was carried out and whose change is
  missing (`TesseraRestorer settle:from:reading:like:`, `late:home:`, `decided:of:home:because:`).
- **Tested** on simulated groups, whose reports all go this way now, over the authority's loop, and with processes: a request that was never sent is unknown before the
  order, and answered as one that never ran after it. 32 deliberate breaks, all noticed.

## Implementation notes on a seventh reading (TM9; 2026-12-31)

An independent reader took slices 9g4 and 9g5. No home gave a false answer; what the operator was told, and in which order things could be done, was at fault. What changed:

- **No machine of the new group begins before the old voters were looked at.** The first one that begins settles what its group begins from, so one that was started early with the
  backup's file shut out for good what the old machines hold. The authority confirms a backup only once somebody said of every voter of a fenced lineage what became of it, and
  where one of the lineage that ended last is kept, only after record 127, which is written now also where the backup is all there is (`TesseraLineages obstacleFor:`). That a
  voter is lost may be said at once; only that one is kept has to wait for the old leases. `standing` and the node's own words name what is missing.
- **A request that was refused is told as refused,** with nothing missing. It had been listed as carried out, and whoever did the work again would have done what was refused. The list
  has what each asked for, its result and receipt, and the effects held.
- **What ended after the backup and whose result was discarded since** cannot be recorded at a home, and nobody was told. The operator is told now, with what it asked for as long as a
  log has the entry, and of sessions that were compacted since (`TesseraReconciliation endedOf:since:from:through:`).
- **The voters of any fenced lineage can be read later** (`settle:lineage:from:reading:like:`). The state on which the present group rests is found by going back from what each group began
  from (`TesseraGroupRecovery baseOf:`).
- **The operator reads what stays unknown and why,** what a home refused, and that a home did not answer, and no success beside it. Entries that are in a log and that nobody can judge are
  named, since another old voter could settle them.
- **A home's findings are told on demand, a page at a time.** With every result they could have passed the bound of a frame, which ends the node, and the next one that leads.
- **One finding that is refused keeps back no other,** and a home that gives no result holds up no other home.
- **A node whose voter has stopped rests again.** Since the reading before, its loop had gone by a lease that it no longer asks for. Facts that stand are not written anew at a start.
- **Tested** by the reader's cases, turned round, the process test, whose machines begin too early twice, and 38 deliberate breaks, all noticed.

## Implementation notes on the gate of a restoration (TM9, slice 9h; 2026-12-31)

The cases of §7.6 for a restoration (L2676 to L2743) were gone through one by one. Most had a test already. These were added, and none of them needed a change of the code:

- What is shed under a session that is settled, and under one of which a single key is (L2692, L2694); a key without evidence, which the log never gains an observation for (L2702); and that
  nothing is fetched for a request under an unsettled session, whatever it declares (L2693).
- A backup whose signer's credential the floor has passed since: it restores on the authority's word (L2701).
- Records of eligibility that a crash lost, that arrived after the fence, and that a broken voter wrote before it validated, which is the counterexample (L2714 to L2716). A voter of the
  port writes its record before it acknowledges, so the simulated store has a fault for it (`#delayRecord`). A later term and vote that no validation covers hide nothing (L2738).
- A key that stays unsettled while sessions of the new lineage are closed and compacted, and is settled then (L2741). Its session is compacted once a person has decided about the request:
  until then its result has to stay on the list (the decision T93).
- The body given up (L2742, L2743): the old voters' directories, though whole, count for nothing; the fence, its epoch and its session fence stay, also after the authority started again.

Not in the port, and so without a case: moves of a home, version references, joint configurations, and fencing mechanisms 1 and 2.

## Implementation notes on an eighth reading (TM9; 2026-12-31)

An independent reader took the repairs of the seventh reading and walked the operator's guide, word for word and with mistakes that are easy to make. It brought twenty points. What changed:

- **What was looked at is kept for each old lineage,** and no longer once for the group (`TesseraLineages sourcesOf:`, `keptSourcesOf:`). A lineage may be given up before it had a backup of its own;
  the voters of the one before it were forgotten then, and a machine could begin with the bare backup. A voter that is found after the recovery holds up the first machine again,
  until it was read too. Once a machine has begun nothing holds up the others. Nobody need say anything of a voter that never had a storage. Record 127 names the lineage whose voters
  were read, and is refused where none of them is kept.
- **A group can go on from one of two lineages** where voters of both are kept. The operator names it (`recover:lineage:from:reading:like:`); without a name the one that was not read yet is taken, where there is
  one alone.
- **A copy that was made while its voter could still write is one of its own kind** (3 in record 128). It shows what ran and never what did not: taken for a later one, it had a request that ran answered as one that never did.
  Nothing in the files tells the two apart, so the operator has to say which it is (`keep:of:lineage:in:as:`).
- **What stays unknown is the home's own word** (`TesseraHome openRuns`, in every result of an order), and no longer worked out from the voters that were read this time.
- **A body is not given up by a slip.** While a voter is kept the homes are asked first, and one that could still learn something from it is named.
  `giveUpUnaskedTheBodyOf:` goes ahead.
- **An order is ordered anew each time that an operator asks,** so that an earlier refusal is not told again after its cause has gone.
- **A backup is reserved by its file,** which is read whole first, since the group can begin from that one alone; `look:` tells what a file holds.
- Entries that are shown not committed no longer send the operator to look for another voter, and voters that contradict each other are named by their machines.
- **The guide** says now how a step is run, what the operator's machine does after the fence, that callers keep their names, which files to keep and for how long, and what cannot be undone.
- **The simulated restorations say what became of the old voters,** and name the storages of their voters, so that they go through the authority's rules like real ones. Until now they had read voters that they had said were lost.

## Implementation notes on a ninth reading: the tree of the logs (TM9, slice 9g8; 2026-12-31)

A third reader took the rules by which a restored group may begin. It found no way by which a request that ran is answered as one that never did, and twelve other points. Five of them had one
root: the rules went from digest to digest of the backups that groups had begun from, and two backups of one log were strangers to each other. So voters of a lineage that had served were passed over where the next
one was reserved with an earlier backup, a kept disk could not be read from the backup's file, and two states of one position could make the authority go round for ever.

- **The logs of all groups are one tree** (`TesseraOrigins`). A group that was restored goes on from an entry of an earlier group's log, and two logs are the same up to the entry at which they part. From that alone
  follows which voters a new group could go on from, and what of theirs it holds already. The authority and the operator's side ask the same class. It is tested against logs that are written out, two hundred
  deployments by chance. Where a lineage was parted into several groups, only the one with the same homes counts.
- **Nothing is brought back from one lineage before every voter that the group could go on from was spoken of,** since taking one may shut out another. The step names what stood said of the voters when they were read, and is refused where
  something else is said now: a disk that turned up during the reading had counted as read.
- **What two histories have in common is the file that is needed** (`TesseraGroupRecovery from:reading:homes:`), and the refusal names its digest and its entry. Where that state was brought back from old voters and its file is lost,
  it is made again from an earlier one, byte for byte, and written. So the voters of a lineage that was not gone on from can be listed later.
- **A chosen backup may be said to be gone** before its lineage serves (`destroyed:`). There had been no way on where it held a home that no other backup holds.
- **The open sessions that a home tells cover all of them,** however many; they had been cut after a thousand runs, and a body could have been given up behind that.
- The operator reads why a session stays open where the old group had thrown the results away, that nobody is to be looked for where every voter was read, and the names of voters that contradict the backup.

## Implementation notes on a leader that stood against itself (2026-12-31)

`staging_across_homes` failed once under load: nobody answered a request for 107 seconds although the group had a leader and its leases. The nodes' files showed one node leading term 2 and then term 4, and no entry since.

- **The cause** was the vote before the vote (slice 7p, above). A candidate whose deadline passes before the votes come asks who would vote for it in the next term. Then the late votes make it the leader of this one.
  `becomeLeader:into:` kept the question, so the late yes to it had the leader campaign (`countSupport:at:random:into:`). It led no more, and said so to nobody, since only a leader that steps down says so.
- **What followed.** The node's loop answers the waiting entry of a home `#lost` when its voter says that it leads no more (`TesseraNodeLoop perform:`). It never heard it, so the home's turn waited for its entry. An entry of an
  earlier term commits only with one of the leader's own (§2.1), and the home that waited was the one to propose it. Any other entry of the group ended the wait. No agreement was at stake: every rule by which a vote is given and
  an entry committed held.
- **The repair:** whoever is elected drops its question (`supporters`).
- **The rule that had been missing in the tests:** after every step of every voter's test, the random schedules among them, whoever leads has said so, and whoever leads no more has said that (`TesseraRaftNodeTest dispatch:from:`).
  The schedules of slice 7m had met the fault from the first seed on, and nobody had looked.
- With real processes, 36 groups at a time on a Mac with 32 processors, one of each group's three nodes killed: before the repair a leader stood against itself in 26 of 108 groups, and in 29 the lead changed twice;
  in an earlier run one home of 105 groups fell silent. With it, in 0 of 180 groups, and the lead changed twice in 14.
- Brought about in the published 0.11.0 by a path of 1.2 s each way between the two nodes that were left, for some seconds: left alone for five minutes, the home stayed silent, for a request that it had answered long before too. A
  request to the group's other home, the leading node started again, or every node started again in turn ended it, each time with the right answers and receipts.

## Implementation notes on a path too slow to open a channel (2026-12-31)

- **Opening a channel between two nodes takes some 64,000 bytes**, by the relay's records 32,053 from the side that opens
  it and 32,312 back, one way after the other; nearly all of it is the two opening messages with their chains and
  proofs. The opening deadline is ten seconds. So a path of fewer than some 6,500 bytes a second each way opens no
  channel at all, and one of 8,000 leaves two seconds for the work of both sides.
- **Where an opening is not done in time, the side that made it ends it and begins anew**, for as long as it takes. The
  group goes on with its majority; the voter behind that path hears nothing, and gets no checkpoint.
- The case of the returning voter (M2-12, slices 7l and 7p) went over 8,000 bytes a second from the first byte on. It failed on a
  machine with four processors for several test programs: no checkpoint had gone. With 28 of the cases on four
  processors every opening ran out of its ten seconds, one after another, for minutes. The case now slows the path once
  the channel is open, which is what it is about, and waits for events in place of a duration.

## Implementation notes on what a rise of the floor costs (2026-12-31)

`TesseraRisingNodeLoopTest` failed at GitHub in both parallel runs, on four processors with other work beside it: three commits
while the floor rose three times. The floor rises every 1.5 s there, and three nodes and the authority share one process.

- **Commits do not stop, but each rise holds them up**, since every channel is opened anew under the new credentials. With time to spare the
  longest pause was 0.25 s, on one processor and on eight, against 0.05 s under a calm floor. It is work and no wait: with a
  backoff of 20, 250 or 1,000 ms between two attempts to connect it stayed the same.
- **It grows as the machine has less time for it.** With 24 to 30 of these groups on four processors a group made some 13 commits in six
  seconds, with pauses of 1.5 s and of 5.9 s at most; under a calm floor and the same load 32 to 45, with 0.4 s at most. No request was
  refused in any of 106 runs. A floor that rises once in a rotation period, 30 days, or at a revocation costs one such pause.
- With each node a process of its own (`the_floor_rises_under_load`) the longest commit was 0.76 s, and all of 31 runs passed, with up to 16 groups on
  four processors.
- The test waits for a commit after each of four rises now, and counts none in a time. A session that is stated anew may
  meet the next rise on its way: its caller asks again, under the same key.

## Implementation notes on who may do what in a restoration (2027-01-01)

The administrator asked for an assessment of three open points from a security point of view, and agreed to the stricter form of each (T102 to T104).

- **The right to restore covers the reports to the homes** (`TesseraHome carryOut:`, kind 1). It gives no larger power: whoever restores names the state that the
  new lineage begins with, and nobody can check that. But an order can be given as long as a session stays open, and a false proof of non-admission
  has a request run twice. So each is recorded at the authority before a home is given it: `[129, reading, caller, key, lineage, group, home, kind, digest
  of the KEY or nil, digest of the evidence, digest of the order]` (`TesseraLineages orderOf:…`). The evidence's digest is the one in the home's own
  record RCN. The same order of the same caller is recorded once; asking for its result records nothing. `standing` tells the newest 64.
- **That a person decided about a lost change** (kind 2) needs a right of its own, `lossesDecidedBy:`, nobody's unless told, and is recorded in the same way.
- **To look needs any one of the three rights** (`checkLooker:`): the standing, and the list of findings (kind 0), which changes nothing and is not recorded.
  The checked way to give a body up asks the homes, and had needed the right to restore.
- **The authority reads an order now**, to know what it is, once as it comes and not at each asking for its result. What is no order is refused
  there (`TesseraLineages class orderFrom:`), and no home sees it.
- **A body is given up only while the current lineage has declared its baseline** (finding 51). "Any later one" had let lineage 1's go while lineage 3 was being restored after
  lineage 2, which had served, was lost; a test had even said so. Lineage 3 may begin from a backup of lineage 1, and where lineage 2's voters cannot be read, lineage 1's
  are all that shows what was acknowledged after it. The specification's sentence has the same gap.
- **A voter's own checkpoint tells whether that voter holds an entry of a key in its applied state** (finding 52, `TesseraVerdicts verdictOnCarrierAt:…`). It counts for its voter
  alone, and a majority has to lack the entry. That one checkpoint should be enough by itself, as first drafted, is right by logic and weak in practice: what lies on a disk has
  a checksum and no signature, and one altered disk would outweigh two that hold the entry. The count is no defence against every altered disk either. It still counts as one.
- **So checkpoints are compared** (`checkCopiesOf:with:entries:`): one that lacks a key which a committed entry up to its cut, the backup, or another checkpoint shows to have ended, and does
  not show its session compacted, contradicts them, and nothing is concluded. The backup was registered while the lineage served, by its digest, so it is the best of these witnesses.
- **Tested** in the three executors' modes and by the process run of a restoration. Forty deliberate breaks, each noticed by a test. In the first round nine were not. Three of them were
  witnesses against a changed checkpoint, hidden behind the backup's in a whole reconciliation; each witness has a case of its own now.
- **Written twice.** `tests/tessera_verdict_model.rs` has the rule of finding 52 from the finding's text alone, and both judge its 258 cases alike; 17 are new, and five older ones went from open to not admitted. In its
  40,277,118 states no key that a caller was answered as committed is shown not admitted. In a group of three the rule helps only where all three voters were read.

## Implementation notes on findings 51, 52 and 54 as approved (2027-01-01)

The administrator read the three texts, changed each and approved them so (T105 to T107). Where they ask more than the notes above, the port follows them.

- **A restoration is under way from its reservation** (finding 51). Between the reservation of lineage 3 and the fence of lineage 2, lineage 2 is current and has declared its baseline, so the check of T103 let
  lineage 1's body go, which lineage 3 may need. `surrenderOf:` refuses while a lineage is reserved.
- **A reservation can be withdrawn** before any fence, or one that nobody wants any more would forbid the step for good: `[130, reading, caller, key, lineage]` (`withdrawalOf:…`, the step `unreserve`). The number stays spent, as
  a replaced reservation's does, and with it the issuer that the root may have certified for it.
- **A checkpoint speaks for its voter only where it is of the key's home and timeline, in the entry's lineage and group** (finding 52). A home keeps its ID in a fork, and a checkpoint's content did not say of which timeline it is.
  `checkpointEnd` writes the timeline as a thirtieth element wherever it is not the first, with nil before it where there was no restoration. So every checkpoint made until now is as it was, and is read as one of the first
  timeline, which it is. A replica of another timeline refuses to begin with it. The lineage stands in what a restoration left (`TesseraRecovery`). The group is that of the directory: the authority knows a kept voter by its storage, and a checkpoint
  itself does not name its group. One of another timeline tells nothing at all, neither for nor against; one of another lineage still shows what completed.
- **"From entries to keys" holds beside it:** another entry with the same key after the checkpoint's cut keeps the key open, or shows it completed. Three cases for that are in the file that both hands judge.
- **Whoever had a part in a restoration does not decide about what it lost** (finding 54), though named for both rights. A part is: reserving the lineage that came to be, the fence, what is said to be kept or lost, a recovered
  state, the baseline, and a reconciliation that a home is given. The text names the restoration and the reconciliation; the acts between belong to the restoration. What counts is the lineage that issued the key's session: a restoration
  before it lost nothing of it. `oneHolder:` is the deployment's declaration that one person holds both rights, and a decision made so is recorded as such. The authority knows callers by name, and not who stands behind two names.
- **The deployment's list is the home's and the authority's together** (`TesseraRestorer late:home:`). A home that began from a backup made before a decision holds the finding as open, and one that began from a still earlier state may not hold it at all.
  The authority knows every decision (`decisionsAbout:from:`), so the list shows each as decided, and nobody decides anew: another decision about the request is refused, in whatever lineage. The same one may be given again, which is
  how such a home learns it (`decidedAsBefore:of:home:`), and a home takes the same one twice as once.
- **A decision stands once its home carried it out:** `[131, reading, lineage, group, home, digest of the order]`, as a machine of the group brings the home's result. Before that it is an order that the home may refuse, since it has no such finding, say; the
  list shows the request as open, and the order beside it. The first repair recorded the home's refusal instead, and that cannot be right: a refusal may come late, twice or not at all, and by then the home may have carried the same decision out. What was
  done stays done, so it may come in any order. Of several orders of the same decision the last before the home's first word is the one that stands, since whoever gave an earlier one may have been refused and be barred by now; the
  same word once more changes nothing.
- **The word of it can be lost,** where the node that led dies and another order has the place at the desk by then. But the home tells it in its list of findings, which passes the desk, and the authority records it from there
  (`confirmationOfDecision:…`): whoever looks at the list heals it. Where nobody looked before the lineage was lost, the list says that no home has confirmed the order, which is true, and a person decides again.
- **Each order is recorded under each request key.** One that came again under another key was not, though the home was given it again, and that key could then name another order.
- **Lists told in pages have an order that nothing changes:** the home's findings that of their keys, decided or not, and the authority's decisions that of the orders, which are only ever added. With the decided findings behind the others, one that was decided
  between two pages moved, and another was left out.
- **Who reads a report looks at all of it** (`TesseraRecords class isReport:`), the authority before it records it and the home before it begins. A home that failed over one gave no result, and was given it again for ever;
  a finding whose outcome was none was committed, and then no replica could apply it; and one without a receipt would have spoiled every later reconciliation (`isFinding:`).
- **A contradiction names both sides, and all of them:** which checkpoints lack a request, and which voters, logs or the backup show it.
- **A voter with a checkpoint of another timeline** is no state to recover from and says nothing about what its log no longer shows, and an entry with a key of another timeline is none of this home's.
- **The record 129 holds the whole KEY** and whether both rights were used: `[129, reading, caller, key, lineage, group, home, kind, KEY or nil, digest of the evidence, digest of the order, both]`. So the deployment's list can be read from
  the authority alone.
- **A finding that was decided stays** in the home's state with the digest of the reason, also once its session is compacted (`lateList`). It had gone with the session. What a decision alone needed, the binding and the effects, goes with it as before.
- **Read by another hand** against the approved sentences, with the code and no word of mine. Four rounds: seven points, then six in the repair, one of them that refusals were recorded, then four, then three. The fourth also put 27 requests through a real reconciliation, with effects, large values and keys at their bound: every genuine finding passes the
  check of a report. All are repaired above, each forced by a test first; the rules on giving up a body and on who may decide held in every run that was tried.
- **Tested** in the three executors' modes, one test with a group whose homes are of timeline 2, and by the process run of a restoration. The checks of T102 to T107 were broken on purpose, 144 breaks, one at a time. In the last round 136 were noticed; for the
  other eight a case was written each, and then they were. Not tried: a decision about a lost change between real processes. The simulation and the desk's own test have that.
- **Record 129 and a finding's row have other parts than in the notes above,** and no conversion is written: restoring was never switched on, and no release has them.

## Implementation notes on the names of a stored class's variables (2027-01-01)

An object's version holds its fields in the order of its class's variables, and no name (R3). `fillNamed:from:` compares their number. So a class whose two variables had changed places between two starts read `label=5, count='widget'`, and a group of
three nodes started with it and said that it was ready. It was noticed by reading, for D274's sake, by which a class will get variables while its objects exist.

- **Each node keeps the names** (`TesseraStoredClasses`), in the file `classes` of its data directory, and looks at them before it spawns a home. It refuses a class that has as many variables as a form it saw before and other names.
- **Not in the log, and not in a checkpoint.** Nodes of two versions run side by side while a deployment is updated, and one of 0.11 knows no entry of a new type. The specification's way is the code manifest in the home's state (§1.1.6, `CodeControl`), which is not built
  (T38); when it is, the shapes go there, and this file goes.
- **Every form that was seen is kept, and only one of the same number of variables is compared.** A start with a class of another number ends as the first object is read, as before, and leaves its form in the file. Had it taken the place of the right one, the right class would have been refused next.
- **What it does not see:** a class that was changed before the first start with this version, or two nodes that were given different classes at their first start; and the operator's machine that recovers a state from old voters, which is told the classes by hand.
- **Tried** with three real nodes and the authority: without the check all three said that they were ready with the two variables of `TesseraStock` swapped, and the next request was rejected; with it none started, each said why, and with the class as it was the group went on.

## Implementation notes on how long old data are kept (finding 53, T109; 2027-01-01)

What the machines of an ended lineage retained, its body, may be needed once more: a backup that was made before the homes settled the requests of that lineage lacks what was settled, and a group that began from it would
have to read those machines again. Until now only the operator's tool looked, and it asked the homes alone. The administrator decided (T109) that such a backup holds the body back, as a policy that a deployment can change, since its
own rules may forbid keeping the data that long: in one place, and clearly documented.

- **One place:** a fact of the deployment, recorded by the identity authority as the session rate is (105): `[132, reading, policy]`, 1 `#whileABackupNeedsThem`, 2 `#untilSettled`. It is stated on the authority's machine while its process does not run
  (`TesseraTrustSetup here keepOldData: #untilSettled`), and no request of the wire leads there. Each change is a record. A deployment that states none has the first and no record, and stating what holds already writes none.
  An authority of 0.11 knows no record from 120 on, and opens no journal that has one: the first registered backup (120) is such a one already, whatever the policy.
- **The authority judges,** where a body is given up (`TesseraLineages needOf:`), and no longer the tool alone. `giveUpBodyOf:` is refused while a home has not said that nothing of that lineage's requests is open, while no present group serves a home that the lineage served, which its
  voters alone may show, and under the first policy while a backup that is not destroyed is not known to hold what was settled. The step `surrender` says which of the two acts is meant, `[lineage, whether whatever is open]`. `giveUpUnaskedTheBodyOf:` goes ahead, and the answer says what it leaves:
  `[lineage, homes, homes that no group serves, four backups at most, how many]`. `standing` says the same beforehand, for each fenced lineage, and which homes are to be asked.
- **The record of it keeps the answer:** `[125, reading, caller, key, lineage, whether unasked, homes, homes that no group serves, backups, how many]`. A repeat is answered as the first was, also once a later restoration has changed what the homes know, and the journal shows whether somebody went ahead.
- **Nothing said is not nothing kept.** Nothing is looked at where every voter of the lineage is said to be lost. One that had a storage, and of which nobody has said anything, may be kept. The steps of a restoration ask only about voters that the new group could go on from, so a lineage from which the present one
  did not go on can be left unspoken of; its voters may show what its callers were told, and the first version gave them up without a word (found by the independent reader, with real homes).
- **Whose requests a body may show** (`TesseraLineages lineagesShownBy:about:beyond:by:`). Its own lineage's, always. Those of the lineages before it in two cases alone, looked at for each home and against the state that is to do without the body, the present one or a backup's: where its group began with something for that home that is not in the
  history of that state, as with what was recovered of machines that are lost by now; and where the home was told in that lineage what machines of an earlier one show (an order of kind 1), which stands in its log then. Otherwise that state has whatever the group began with. The second version looked at the lineage's own requests alone, and gave
  up a body that showed a request which its caller had been told was done; the third took every lineage before, and then no body of a later one could ever go by the plain step once all machines of the first were lost, which is the ordinary disaster.
- **A home that a lineage began without** may have been served in it all the same: its nodes are told of the deployment's homes, and one that the state lacks begins empty there. The authority cannot know it. So every home that was created before the lineage ended is asked, and one without which a later lineage on the way to the present one began is named as one of which the body may be
  all that shows what it had, for as long as the body is there, whatever later states name that home (`homesLostSince:`). An outcome may be told to such a home; its objects come back by a restoration alone. The third version took such a home for one that had nothing to say, and gave up the only evidence of a request committed in it.
- **Finding 51 stands before both, and under each policy:** nothing is given up while a lineage is reserved or the present one has not declared its baseline.
- **Which backup holds what was settled** is judged by the log and by no clock. A home's result now ends with the index through which it has applied its group's log (`TesseraHome carryOut:`). Where its list of open sessions names none that a fenced lineage issued,
  the authority records that once: `[133, reading, lineage, group, home, fenced lineage, index]`. What a home settled it never unsettles within a lineage, and what it applied is committed, so a backup of that group that ends at or after the index holds it, for every backup's
  position is an index of the same log. One that ends before it is not known to hold it, and the words say no more than that: the home may have settled everything before somebody asked. A new backup decides it. Of one of the fenced lineage itself, or of an earlier one, it is never known.
- **What needs no word of a home** (`TesseraLineages knownAt:in:group:of:`): a lineage that issued no session has no requests; a home that was created after the lineage had ended, by the order of the journal's records (81 and 123), has nothing to know of it; and a group that began from a state which held what was settled
  holds it from its first entry on, and so does each of its backups, since what is settled stays so in every later lineage.
- **Not by the readings of the records.** A backup can be cut before a home settled a request and be registered after the authority heard of it. Its registration (120) then stands behind the order (129) in the journal.
- **The word of a home** comes as the word that a decision was carried out does (131): from a machine of the present group, over a channel that the authority opened to that role. What has another form is passed over, and of a result without an index nothing is recorded.
- **A backup may come late.** A node that cannot reach the authority registers its backup when it can, perhaps one that was cut before the home settled, and once the body is gone. It is registered all the same, for one that is not could never be restored. `standing` marks it: what it may lack, nothing can show any more.
- **A backup is judged by the homes that it holds.** With several groups in a lineage none holds all homes, and each would hold the others' back for ever.
- **No automatic end, and no date.** The authority's clock stands still while its process does not run, so a number of days measured by it would end late. Whoever has to be rid of the data by a date gives the body up on that date, by `giveUpUnaskedTheBodyOf:`, which waits for nothing but the end of a restoration.
- **Many backups at once.** Each registered backup counts until somebody says that it is destroyed, and a node that deletes its own old ones tells the authority nothing. One at a time, a group with a daily backup would need hundreds of steps, and the first policy would be left for that
  reason alone. So the step `destroyOlder` (18 on the wire, a digest) says it of all that one backup can stand in for (`TesseraLineages backupsReplacedBy:`): each earlier state of its own history (`TesseraOrigins wayFrom:to:`), where every state on the way from which a group began has each home of it: one that lacks a home has it begin empty, and what it had had before is in no later one, though they name it. That a backup is of an earlier lineage is not enough, as the first version had it: where the group began from an older one, a newer one
  of the lineage before holds requests that this history never had. Each is a record of its own as before (121), under a key made from the step's and the digest, at most 64 in one step, which answers `[how many, how many are left, how many others there are]`; a repeat is answered so too and orders none. The operator's tool reads the new backup's
  file whole first, since none of the others can be restored afterwards, asks until none is left, and says how many others there are. It is refused while a restoration is under way, which may begin from one of them.
- **Tested** in the three executors' modes: the rules at the authority, the steps over channels, and with a real home and real backups, where the state that a group would begin with from each backup shows what the authority says of it, to the entry. Two homes in one group show that the index is the log's and not a home's revision.
  The process run of a restoration is refused first, changes the policy at the stopped authority, and goes on. An independent reader found ten faults in the first version, six in the second and three in the third, one or two of them serious each time, and in the fourth none that loses an outcome; all are repaired, and the reader's tests are among ours.
- **And by a model,** since single cases had missed such faults three times (`TesseraLineagesTest evidenceFrom:steps:`). Random histories of a deployment that is lost and restored again and again, in which homes are created, lost and begun empty, homes are told what disks show, backups come late and are destroyed, and nobody speaks of some disks. The model knows where the outcome of each committed request can be
  seen: in the present state, in each backup, on each lineage's disks. Of no lineage whose body the authority calls not needed may the disks show one that the present state lacks, or a backup that holds its home; and none that a backup lacks which is said to stand in for another. Six histories run with the tests, chosen because they notice each of the serious
  faults of the earlier versions when it is planted again, and five of six others. 600 histories, with 7,894 such answers and 47,177 replaced backups, showed no fault. The reader held the model against the real thing: a report tells of the requests of the lineage alone whose voters were read, a state may be recovered from an older lineage than the last,
  and a body may go unasked; the model has all three since. It knows outcomes alone, and nothing of a home's objects, of several groups, or of the second policy.
- **What a report does not tell.** Where a body alone shows a request of a lineage before its own, `settle:from:reading:like:` with those machines does not say so, since a report is about the sessions of the lineage that was read. Another restoration that reads them brings it back. The refusal and the guide say that; that a report could tell of both is left open.

## Implementation notes on what storing a field costs (2027-01-01)

The count of a turn's memory (T88) showed that the home's own work on a turn's objects, which runs with the step limit paused (T47), can be far more than the turn's: freezing took 443 steps and 52 words for each field. Timed in an unmodified image, a request that published 800
Arrays of 376 nils, within every bound, held its home for 10 s, and one with 9,000 for 57 s before the transition bound refused it. Ordinary storing took some 20 µs a field.

- **The cause:** whether a field holds a value was asked at every pass by `Behavior isValueClass:`, which collects the class's superclasses, then whether it is a stand-in, a staged copy and a resident, each up the same way. And all of it runs in the interpreter, since a request records its reads.
- **Each class is asked once** (`TesseraObjectCodec isValueClass:`). A class keeps its superclass for as long as it is there: another one takes a new version, which is another class (Foundation §28.6.1). The table is the codec's own, and what a turn that is rolled back adds to it is asked again.
- **What is no value is all that is looked at** when objects are found, frozen and copied (`identitiesIn:`), and a neighbour of the same class as the value before it costs one comparison.
- **nil and a small Integer are their own form in R2,** and are written and read without the questions that the others need. An Integer made a limit of 65 bits for each, twice.
- **No byte of any record has changed,** and no refusal: the vectors of edition 18 and the port's own hold as before.
- **Measured** on a Mac, two workers, requests at a home with the one-replica log, once or twice each: 200 Arrays of 376 nils kept 1.55 to 1.75 s before and 0.32 to 0.40 s after, frozen 2.2 to 2.3 s and 0.43 to 0.55 s; 2,200 frozen 23 s and 4.7 s; 9,000 57 s and 7.8 s.
- **What is left:** the work is still not counted, and the longest request within the bounds holds its home for some 8 s. A home finds the objects of a frozen graph three times and compares their fields once more; that could be one pass. A text costs some 30 µs, since it is written twice and read once.

## Implementation note on the term of a proposal (2027-01-01)

What a leader evaluates rests on the state that it was made ready with in one term (§2.1, §1.2). Until now a proposal did not say which, and a home did not notice that it had not applied an entry of its own. So an entry could rest on a state of before.

- **The causes,** all forced:
  - the voter lost the lead during an evaluation and had it back before the proposal;
  - the turn ended by itself after its entry was committed and before it was applied, as the kernel ends one that runs out of memory;
  - an observation of publication was lost with the lead, and the entry after it named no term;
  - an answer of the journal, and a report of a reconciliation, were compared with the state first, and the home was made ready again after that;
  - a request of the home's own image took a due observation before the home was ready;
  - a turn ended in the middle of a readiness, after its block: the home passed for ready, with the dispatcher, the certifier and the ledger's schedule of an earlier term;
  - a turn ended after the voter had appended a tick and before the home had noted where: the next observation named a revision too low.
- **What came of it:** a replica compares the versions of the objects that a transition depends on (L923) and not whether its key is answered. With nothing read that changed since, a second completion for one key was applied, with another receipt. With an object changed since, every replica found the conflict, which is a consistency fault and quarantines it, and a restart reads the same entry again.
- **One rule.** A turn is ready first and looks at the state then. Every entry of a home names the term in which it was made ready (`commit:type:`, `TesseraRaftNode propose:home:payload:term:into:`), and the voter refuses one of another term and one that names none. The NoOp and the fence that come before a home is ready name the term in which it has caught up (`caughtUpIn`). Work that an earlier turn began asks first whether the home is ready still (`isReadyStill`).
- **A turn that ended.** `isSettled` is false from a proposal until its entry is applied, and while a tick or an inclusion is appended until its place is noted; `readyIn` names the term once a readiness has come to its end. Where either says otherwise the home is made ready anew, with a block of its own in the same term, which brings everything before it.
- **Not through `commit:type:`** go a tick and the record of a checkpoint's inclusion: the voter makes them itself in the term that it leads. A cut that is older than the one that counts is passed over.
- **No record and no message between voters has changed,** so nodes of both versions make one group and apply the same. An ordinary run commits the same log as before: 363 simulated cases, compared entry by entry, with 903 blocks in either (compared before the last two causes were closed).
- **The search** (`TesseraEveryStepTest` and its subclasses, `TesseraEveryStepOfARestorationTest` and its own among them): a home learns and commits nothing except through the port to its log. So the messages to the port are all the moments at which another leader can matter to a turn, and its state changes between them only by what they answered. Each is tried, with another leader's work there, with the end of the turn, with both, and with a log without room. What the log holds then is judged entry by entry on the state before it, by the specification and not by the home's own checks; `TesseraStepJudgeTest` plants wrong entries for that judge. It works with replicas over the one-replica log, which refuses a proposal that names an earlier term than one of the same home did.
- **Not searched:** an inclusion, a retirement of more than 1,024 keys, and more than two things in one turn.
- **Left as it is:** applying does not compare keys. An entry of this kind that stands in a log already is applied or refused as before, since nodes of an earlier version in the group would decide otherwise.
- **In the simulated world** what waited for a lease was proposed at the voter's next timer, behind ticks that fell due in between, and an observation named an earlier revision than it stood at. It goes with the lease now, as a node's loop has done all along.

## Implementation notes on a turn's memory (T88; 2027-01-02)

A turn that ran out of memory ended its process (D199): its caller heard only that the outcome is not known, and every home of the node had a full heap meanwhile. ManyTalk now bounds what a transaction
allocates (`Transaction allocationLimit:key:during:`, ADR-019 B.12), and a home sets that bound for each request and each query (`TesseraHome bounded:in:`).

- **256 MiB** (`TesseraProfile privateAllocationHeap`; a run may scale it, `TesseraHomeConfiguration privateHeap`). Edition 18 bounds the same thing by 4 MiB of encoded sizes, which the heap does not know: an
  Array of nils has one byte for each there and eight here, an Integer of 4,096 bits counts for nothing there. So we counted instead what turns within the edition's bounds allocate: 12,448 turns of the tests and
  gate runs took up to 7.7 MiB, and the largest that we could write within 1,000,000 units of work, 10,000 objects and 4 MiB took 185.8 MiB with its stack. Above that nothing is refused that the edition admits, and
  what is refused has passed the edition's bound too. So it has that bound's name: `NotAdmitted(LimitExceeded(privateAllocation))`, for a query `Unavailable`.
- **The end is that of the work bound:** no handler and no `ensure:` block runs, all is rolled back, nothing is recorded, and the serials that the turn took stay burned, one by one and not with the rest of
  the block, since what was kept under the key outlives the end (`endedKeeping:at:`).
- **The bound on the heap lies outside the one on the work,** so that setting it costs the turn no step.
- **The home's own work is not counted,** with the same key and for the same reason as its steps (T47). A catalogue of 200 entries of 1,000 bytes takes its turn less than 300,000 bytes, and with the home's freezing
  more than 1,300,000.
- **But a copy counts** (§1.1.3, "Bounds"). `deeplyImmutableCopy` is the home's work, charged one step an object whatever its size, so a hundred copies of 4 MiB passed every bound and ended the process. The home
  now adds up what the copies of a turn take as encoded, each before it is made (`TesseraObjectCodec leastEncodedSizeOf:`, never more than R3 writes), and refuses the turn past the edition's 4 MiB. What a child
  transaction copied and discarded counts too: a second sum, of the whole KiB that each `deeplyImmutableCopy` takes, is kept under the turn's key where no rollback reaches it, in one
  number with the next serial (`keptUnit`). What a copy takes beyond its whole KiB is lost to that sum; a turn's own work admits fewer than 4,400 copies. Without it a turn could copy
  4 MiB in each of a thousand children. Twelve of them held the home for 8.7 s.
- **A key's own `hash` is asked within bounds** where the home places keys while the turn's are paused: in a copy of a `Set` or a `Dictionary`, and where what was staged from another home is made. T47's rule, that no method of
  the application runs without a bound, did not hold there. Each round of it, two to eighteen, has the two bounds of a turn for all its keys together (`hashBounds`; the kernel counts a limit that is opened inside a pause), and
  for the home's own work 5,000 steps more for each key and each thing that the hash of one reads. It takes up to 1,500 for a key and less than 300 for a thing; how many exactly goes by the identity hashes of the image, which showed
  only when a test ran many times. So a collection from earlier turns whose keys' hashes together take more than a turn's work cannot be copied in one.
- **The turn asks each of these keys once itself, from its second copy on.** The bounds above are for one copy, and a turn could make sixty of a `Set` whose key takes 800,000 steps to hash: 1.4 s of the home's, and nothing of
  its own work. So what the home spends on hashes in all goes by what the turn spends. The first copy stays free, since most turns make one. The keys are asked once the copy is filled, because a `hash` may look something
  up in a collection that is being placed.
- **Freezing is the home's work too, and has no bound of its own.** `publishDeeplyImmutable` of an Array of 20,000,000 nils, 160 MiB, holds the home for 13 s. What a turn can make bounds it.
- **Nothing stays of what a `hash` does** (since 2027-01-02). Where an entry is applied, the transaction commits. So a key's own `hash` that wrote there changed the key, at each replica by itself, and could change the home that
  asked, which it finds on the stack (`thisContext sender`). It could also leave an object in a temporary of an activation outside the transaction. Tried: the counter of an `Array >> do:` in the home, which then sent the object
  `<=` where nothing is refused, and that signed with a key of the process. Nobody could use it, since code comes to a node with its program alone; it came up in the design of code that travels (`CodeControl`, part two). Now each
  such `hash` is asked in a nested transaction that is always discarded, and an exception carries the number out (`TesseraHashedFill hashAskedOf:`). A discarded transaction takes back temporaries and fields of whoever it reached.
  It takes 3.7 microseconds a key on a Mac, and fewer than 100 steps. Around the whole filling it would have let the key break the filling's own loops, and stop the home. The home sends a key no `=` there.
- **Where an entry is applied nothing is bounded,** as before. A limit there could leave one replica with another state than the next, where they count otherwise. Every replica would have to come to the same end.
- **The rule of a write-once binding** runs in the turn that reads the binding first, and within both bounds. One without an end had held its home for ever until the kernel read the limit on steps there too.
- **What can still run out** is the heap of a node: a turn of each home at once, the home's own work, and a backup. Then it is as before (the notes of a turn that ends in the middle), and the tests of that raise the
  bound above what the heap has.
- **Tested** with turns that keep what they make, drop it, ask for a tebibyte, call themselves without end, or do so in a rule, with a handler and an `ensure:` block around them, as requests and as queries; with copies alone and together, and with keys whose `hash` asks for a tebibyte or never ends; 41 deliberate breaks, all noticed.
  An independent reader found the copies and the keys, in a second look the discarded children and that all rounds shared one bound, and in a third that
  small objects in such children counted as nothing and that a turn paid for no hash.
