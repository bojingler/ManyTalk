# ADR-T01: TESSERA on ManyTalk — remote objects: a home as an actor, a request as one turn that evaluates in a transaction it abandons and hands its change to every replica, a third root `RemoteObject`, a reference value that forwards, and TESSERA's canonical encoding with data types for ManyTalk's values

Status: Proposed (2026-11-24), on branch `TESSERA`. Written for milestone TM0 of the branch's plan;
documents and the spikes of `tessera/src/Tessera-Spikes` only. Its number is the branch's own, as
the branch's decisions are T1, T2, …: it gets its ADR number, and they their D-numbers, when the
branch merges into `main`, which is its outcome (T5).
Date: 2026-11-24
Spec: TESSERA v1.5
([`spec/TESSERA_foundation_specification.md`](../../spec/TESSERA_foundation_specification.md))
§0 to §2, §6.1 to §6.5, §7.1, §8, Appendix A; its reproducibility part, edition 16
([`spec/TESSERA-A1-edition-16.md`](../../spec/TESSERA-A1-edition-16.md)), R1 to R8; the Foundation
§1, §2.1, §3.4.1, §4.1, §13 to §15, §16.6, §18, §19.11, §28.3, §30. ADR-001, -002, -006, -007,
-008, -011, -014, -016, -017, -019, -021, -023, -035. The branch's decisions T1 to T9.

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
- Authority follows the process, never the reference (§4.1; ADR-002): a send to another process's
  object runs in the sender and fails at the first slot it touches. Routing to a home therefore
  has to happen before the send reaches a slot, at the reference.
- An actor has one turn at a time, a bounded mailbox and a region of its own (§13 to §15;
  ADR-017); a turn that waits keeps the actor's exclusion.
- `Transaction atomic:` covers actor-owned storage for rollback (§3.4.1; ADR-019 C.2), refuses
  every effect before effect — clocks, entropy, files, sockets, sleeps, spawns, actor sends
  (§16.6) — and hands an exception that crosses its boundary to the outside as a typed
  reconstruction of the fields its escape schema declares (§18.2, §19.11; ADR-016).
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
| A reference outside the home | `RemoteReference`, a value that forwards (D) |
| The identity authority, the directory, the journal | Actors, in their Phase 0 forms: a single-instance authority, a static directory, a test journal and recipient |
| A Raft group | Replica actors behind a transport seam (in memory first, loopback sockets later) and a storage seam (memory first, files later) |
| The trust suite and its statements | A seam used everywhere from the start, with an open stub suite (H) |
| `TIS-1` | Not adopted: turns run ManyTalk bytecode over the kernel's corpus (T1; G) |
| `TCE-1` and the records | Adopted byte for byte, with data types of the port's own for what edition 16 cannot express (E) |

### B. The object model: `RemoteObject`, a third root

1. **`RemoteObject` is a kernel class, a third direct subclass of `Object`**, abstract. Its
   instances are physically identity objects: the class has no `#kind`, so its subclasses are of
   kind identity, the header keeps one branch bit and the runtime layout version stays 10. What
   the third root changes is what the hierarchy says: a remote object is neither a value nor an
   ordinary identity object, and `isKindOf: IdentityObject` is false for it. The Foundation's §1
   needs the administrator's revision for it (question 1); the hood change is item H1 of F.
2. **A remote object is resident in exactly one home**, the home of the turn that published it,
   for ever (TESSERA §1.1.2). In its home it is an ordinary object of the home actor's region:
   its methods run on its fields, which may hold any object of the corpus — numbers, strings,
   collections, other residents —, so a `RemoteObject` contains ordinary objects as the
   administrator asked.
3. **Only remote objects leave their home, and only as references.** An ordinary identity object
   inside a home is home-private: the home's reply path converts each resident to its reference
   and answers everything else as it is, so a home-private object is refused at the boundary
   (`BoundaryViolation`; spike (b)). Values leave by value.
4. **Identity.** A resident has a 128-bit OID from its home's reservation (§1.1.1): the home's
   key in its first bytes, so that an OID names its home without a lookup. `==` between two
   residents is ManyTalk's identity, between two references the equality of their fields;
   one form per OID is kept by converting at every boundary, so that a resident and a reference to
   it do not meet inside one evaluation (D.3).
5. **Publication and immutability** (§1.1.1, §1.1.3). An object becomes persistent when the turn
   that made it commits with it reachable from a published object; `publishDeeplyImmutable`,
   `deeplyImmutableCopy` and `isDeeplyImmutable` are methods of the extension; a deeply immutable
   object is materialized read-only.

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
   builds its facade; spike (b)).
5. **Queries.** A send from outside any turn is a strict query at the receiver's home (§1.1.4):
   the same turn, whose evaluation must have written no published object (checked from the
   attempt's write set, H2), logged as a `StrictObservation` (§2.3), and answered by value or by
   reference. `MutationRequiresRequest` stops one that writes.
6. **Where TESSERA's parallelism comes from in ManyTalk.** Homes are actors, so the homes of one
   image evaluate side by side on the workers; staging forks its fetches in a task scope that its
   deadline cancels (§1.2 rule 6); encoding and checking a change's objects are pure operations
   over values, parallel collections where they pay; verified immutable closures and the routing
   tables are shared without copies.

### D. References and routing

1. **`RemoteReference` is a value of two fields**, the OID (16 bytes) and the timeline, nothing
   else, since `==` between values compares every field. It is reference-free, so it crosses every
   boundary without a walk (spike (b)). Anyone may build one: an OID is not a capability (TESSERA
   §6.3), and authority is decided at the home.
2. **What it answers itself, what it forwards.** It answers what `Object` and `ValueObject` define
   (`==`, `=`, `hash`, `class`, `isNil`, `yourself`, `printString`, `isKindOf:`, …) and forwards
   every other message through `doesNotUnderstand:`. Inlined control (`ifTrue:` and kin with
   literal blocks) never sends, so a remote Boolean is resolved first.
3. **Where a forwarded message goes.** Outside any turn: to the router, which turns it into a
   strict query of the receiver's home (C.5) and answers what the home answered. Inside a turn of
   another home: to what the request staged — a read of a declared deeply immutable object, or the
   recorded rejection TESSERA names (`UndeclaredRead`, `CrossHomeTransaction`, …; §1.1.4). A turn
   never sends to an actor (C.1), so no request cycle between homes can arise.
4. **The router keeps the homes of the image** in a `SharedDictionary` behind a sealed class-side
   constant, holding its `SharedReference` (ADR-014's pattern; spike (b): it is bound by the
   class-side `initialize` in the project's load step, and an actor spawned there survives the
   build).

### E. The encoding

1. **Edition 16's `TCE-1` and records are adopted byte for byte**: the values of R2, the records
   `KEY`, `BIND`, `QUERY`, `SKEY`, `RES`, `REJ`, `RCPT`, `CMP`, `OBS`, `OBX`, `JREG`, the checksum
   `C` and the digest `H` (SHA-384). Spike (c) reproduces TCE-01 to TCE-14, VAL-01 to VAL-08 and
   KEY-01 in ManyTalk and refuses TCE-BAD-01 to TCE-BAD-10, each for its own reason.
2. **ManyTalk's values that edition 16 cannot express get data types of their own** (T6), in an
   edition of the port's reproducibility part with its vectors; nothing edition 16 expresses
   changes a byte. First a float type (question 3); then `Fraction`, the declared value classes
   (by class and fields), and the kernel's collections, more as they are needed.
3. **Objects are encoded as R3's `OBJ`**: an application class's instances by their fields under
   stable field identifiers that the extension keeps per class version (the image offers names and
   a local count only); the kernel's collections by their contents, not their slots.
4. **Hashes are per image in ManyTalk** (identity hashes drawn, value hashes salted), where TESSERA
   derives them from the OID. So a hashed collection is encoded by its contents and rebuilt on each
   replica, and its iteration order is not part of a home's state: code whose result depends on it
   may answer differently under another leader, while the replicas' states still agree, since they
   apply recorded changes.

### F. Under the hood

Everything not listed is written in ManyTalk in the extension's packages. Each item is a slice of
its own with its ADR amendment, kept as a separate commit on `TESSERA` until the branch merges
(T4).

| # | Change | First needed | Size |
|---|---|---|---|
| H1 | `RemoteObject` under `Object` (B.1): the Foundation §1 and the glossary, the boot planner's name test, `isAbstract` and the refusal's text, the receiver kind of both compilers, `PackageManager`'s text, row R-1-01 with its test and documents | end of TM1 | S |
| H2 | `Transaction class >> writtenObjects`: the distinct objects of the current attempt's undo log and redo targets, kept already for rollback (ADR-006) | TM1 | S |
| H3 | A work budget on an attempt that ends it at the boundary with a typed failure | TM4 | S–M |
| H4 | `netConnect`, an outgoing connection, loopback only | TM3 | S |
| H5 | A data directory grant with append and sync, ranged read, listing, delete (beside main's journal primitives) | TM3 | M |
| H6 | SHA-384 as a primitive (std only) | TM2–TM3 | S |
| H7 | Waiting on many long-lived links without one pool thread each | TM3 or later | M |
| H8 | The trust suite `TS-1`, TLS 1.3 and addresses beyond loopback: crates under ADR-007, ADR-008 and SECURITY.md | TM7 | L |
| H9 | A `Float` read as, and built from, its eight IEEE 754 bytes, for the float type (E.2) | TM1 | S |

Optional, only on evidence: identity by OID inside `==` and `identityHash` for the third root; a
callable built from compiled code and captured values, for a block operation shipped to another
image; a strict gate refusing diagnostics in a turn's transaction; a hook in an actor's reply that
converts a resident to its reference.

### G. The port's execution profile

The port publishes a profile of its own, working name `MT-P0-1` (§1.3): the sizing of
`P0-default-22`, edition 16's encodings and the port's edition, and every difference:

1. Turns run ManyTalk bytecode over the kernel's corpus, handlers allowed; an unhandled exception
   is the application-signalled failure; code identity is `H` of a canonical description of the
   compiled code. The vectors of `TIS-1` (`CODE`, `CLASS`, `MAN`, `EXE`) are not reproduced (T1).
2. The data types of E.2.
3. The work bound limits work and reproduces no number until H3, and then counts ManyTalk's steps,
   which are not the same under both executors.
4. An entry records the objects it wrote with their expected versions and what its binding names;
   the runtime keeps no read set for actor-owned storage.
5. Determinism is bounded, not enforced: inside the transaction every effect is refused, while
   diagnostics and shared mutable state stay readable.
6. Loopback only until H8: a deployment of three nodes is three processes on one machine.
7. One code base per image: the homes of one image run one manifest.
8. Hashes per image (E.4).

### H. The security layer: late, with its seam from the start

`TrustSuite` (the digest, the checksum, sign, verify, open a channel), `Credential`, `Floor`,
`SignedStatement` and `VerificationRecord` exist from TM1. Every place TESSERA §6.5 touches a flow
calls the seam: the caller's identity on a request, the statement of a session's issuance, a
supplier's statement in staging, a lease, a code publisher's statement, the confinement of
messages by role. The open suite `TS-0` checks structure and identities and signs nothing, and can
be told to refuse a signer, so that every path on which a floor refuses a credential runs long
before real keys exist. TM7 replaces the suite, not its callers.

### I. The order of the work

TM0, this record and its spikes; **TM1, the first outcome: one home in one image** — the object
model and the request contract of TESSERA §1 with the log behind a seam and one replica in memory
(T7); TM2, three replicas in one image, simulated, and TESSERA's decisive test (§8); TM3, three
processes on one machine; TM4 to TM6, Phase 0 in its steps 0a to 0c; TM7, the security layer;
TM8, the merge into `main`. Each milestone ends ready to merge.

## Consequences

- The extension is ManyTalk code over the kernel, with nine small changes under the hood, two of
  them (H1, H2) needed for the first outcome.
- A remote object is used like any object: messages to a reference look like messages to the
  object, and inside its home it is the object.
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

## Open questions

1. **The third root (H1).** The Foundation's §1 would read: "`Object` is abstract. Its direct
   subclasses are `ValueObject`, `IdentityObject` and `RemoteObject`. Every application-visible
   object belongs to exactly one of the first two branches; the instances of `RemoteObject`'s
   subclasses are identity objects whose identity is their home's (TESSERA)", with §1.1's rules
   unchanged. *Recommended:* this wording, the administrator's revision of the Foundation, and H1
   built at the end of TM1; until then the extension's `RemoteObject` sits under `IdentityObject`
   and application code does not change when it moves.
2. **The write set (H2).** *Recommended:* `Transaction class >> writtenObjects` as F states, in
   TM1, with its row in `corpus/PRIMITIVES.md` and a note in ADR-019.
3. **The float type's form** (T6). (a) The port's `TCE` admits CBOR's own binary64 item (major
   type 7, additional information 27, eight bytes) and nothing else of floating point: never half
   or single precision, one NaN (`0x7ff8000000000000`), the two zeros kept apart; a `Float` is then
   a value of its own in R2 as an Integer is. (b) A value kind of R2, `[10, eightBytes]`, the bytes
   in a byte string. *Recommended:* (a), a float in the encoding as a float, the decoder still
   strict about every other item of major type 7; (b) would write a float inside a byte string,
   which is what T6 turned down for Integers.
4. **The name of the reference.** *Recommended:* `RemoteReference` for the value of D.1, the
   façade `Tessera` (`Tessera atomicOn:requestId:do:`, `Tessera outbox`) as TESSERA's text writes
   it, and the extension's packages `Tessera-*`.
