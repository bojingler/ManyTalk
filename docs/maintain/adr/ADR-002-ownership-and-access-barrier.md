# ADR-002: Ownership representation and the access barrier

Status: Accepted (the administrator's approval 2026-10-18 after the acceptance review: "ADR-001 to 005, 007, 008 and 011 accepted; ADR-006 accepted in part (instrumentation rule and day-one hooks), its transaction design stays Proposed until M5; open questions as recommended";
evidence from spike `spikes/authority-barrier` recorded below)
Date: 2026-10-17
Spec: §4 (ownership and access authority, §4.11–4.23 minimum protocols), §7 (boundary
validation), §14.1 (turn authority), Companion §1, §4, §5

## Context

"Possession of a reference and authority to access its protected state are separate. Every
protected access must be justified by the current logical execution's authority" (§4.1), and
ownership enforcement is a prerequisite, not an optimisation (§34). Ordinary access, reflection,
retained aliases and managed native access must all meet the same check. Borrows must suspend
authority through every alias (§4.15.4–4.15.6), and the check must be cheap enough to run on
every slot access of a bytecode interpreter.

## Decision

**Invariant:** authority is a function of (current logical process, storage tag, operation),
never of the reference.

Runtime-protected structures (header tag 0; cross-references by id, never by address):

- `Domain = Process(pid) | Actor(aid) | Shared | Escrow | Discarded | Runtime`
- `Region { domain, root_sub, sealed: Option<UnitId>, escrow: Option<EndpointId>, grant_tree, range_grants: u32 }`
- `Subdivision { region, parent, children, kind: Registered | Fresh(LeaseId) }` — a fresh-storage
  footprint (§4.21.5, §4.22.5) is one subdivision per allocation lease; allocating under the
  lease writes its id into H1, so the footprint grows only by fresh allocation. Return
  consolidates by re-parenting the subdivision under the issuer's subdivision (§4.22.6); the
  outermost return re-parents under `root_sub`. O(1), no relabelling of objects.
- `Footprint = Sub(SubdivisionId) | Range { obj, first, len, layout_ver } | Union(Vec<Footprint>)`;
  descriptors grant nothing (§4.11.2).
- `Lease { kind: Exclusive | ReadOnly | Alloc { dest, depth, quota, fresh_sub }, footprint,
  principal: pid, issuer, lifetime: OpId, state, grant_class: Ordinary | TransactionLocal(attempt),
  ledger links, wait_queue }`
- `SharedRef { region, mode: RW | RO }` — bearer capability; the management capability is
  owner-bound (§4.14).
  *Amended 2026-10-17 (ADR-011 E.1):* replaced by the heap object `shared_reference { STORAGE, MODE }`
  over a runtime-protected `shared_storage_object { STATE, MANAGER, SIZE; 2·SIZE indexed cells }`
  that has no region record — a shared storage created at boot needs no persisted region table;
  the management capability is `shared_storage_control { STORAGE, PRINCIPAL }`
  (`mt_core::layout`).*
- `TransferUnit { region }` sets `region.sealed`; `Endpoint { state: Pending | Ready | Claimed |
  Abandoned | Failed | Cancelled, recipient_domain, unit, disposition_link }`. Escrow is
  `region.domain := Escrow`; claim sets the recipient domain; managed discard sets `Discarded`
  forever (§4.20.1).
  *Amended 2026-10-17 (ADR-011 C.1–C.3, E.3):* the typed `Endpoint` and `TransferUnit` stubs become
  `mt-ledger` `EndpointRecord`s (alive until the endpoint is terminal *and* the producer has
  settled, §4.20.4) and read-only `transfer_unit` descriptors; `check` gains the verdicts for
  `Domain::Escrow` and `Domain::Discarded` — an alias into an escrowed or discarded unit fails
  with `OwnershipError` before touching contents (F-34.3-033).*

Per logical process: `AuthorityContext { home_domain, alloc_stack: [(RegionId, SubdivisionId)],
leases: SmallVec<LeaseId>, cache_rd: [Tag; 16], cache_wr: [Tag; 16] }`. The two caches are
*per-operation tag sets*, direct-mapped by `tag & 15`: a hit in `cache_rd` means "this tag may be
read", a hit in `cache_wr` means "this tag may be written"; read-only verdicts live only in
`cache_rd`; denials are never cached (a denial is an error path). A turn process's `home_domain`
is its actor's domain (§14.1).

**One access barrier per logical location**, dispatching on the H1 tag; there are no raw fast
paths, and reflection and managed native access use the same entry point:

1. tag `1` (immutable contents: completed values, array literals among them since
   ADR-042, read-only Arrays, value descriptors, capture manifests): reads succeed for every execution; writes fail with `ImmutableError`.
   Equality semantics come from the BRANCH bit, not from the tag (decided 2026-10-17 when
   mt-values and the image lowering met).
2. tag `0` (runtime-protected): fail with `OwnershipError` unless inside a trusted primitive.
3. shared region: bypass the cache; follow the versioned-cell protocol (ADR-006), which also
   reads one region state word (`exclusive_active`, `readonly_count`); stores additionally run
   boundary validation (§4.14.2).
   *Amended 2026-10-17 (ADR-011 E.3):* restated — for region 0 (the image's shared domain:
   globals, class-side state, `#globals` instances) reads proceed and writes are boundary
   validated (`boundary::validate(value, Recipient::Shared, RepeatedSharing)`,
   `AccessFault::Boundary` → `BoundaryViolation`) before the store; the cells of a
   `SharedStorage` are never reached by this dispatch — the `shared*` primitives are their
   barrier and follow the versioned-cell protocol with the `STATE` word of the storage object
   (E.2).*
4. private region: probe `cache_rd[tag & 15]` (or `cache_wr` for a store) for equality with the
   tag — two loads, one compare, no verdict decode; a miss calls the slow path in one `#[cold]`
   call that refills the sets and **returns to the loop, which re-executes the bytecode**. Doing
   the slow path inline with live values across the call makes LLVM spill the fetch registers
   and triples the measured barrier cost.

Slow path `authority::check(p, tag, op)`: subdivision → region → (a) `p` owns, or is the active
turn of, `region.domain`, unless the grant tree holds a covering exclusive grant to another
principal, or any read-only grant and `op` writes (§4.15.4–4.15.5); (b) otherwise a lease in
`p.leases` covers this subdivision or an ancestor with the required mode; (c) otherwise
`OwnershipError` before touching contents. Subdivisions with live range grants return
`RangeChecked` and are never cached: each access is checked per object and index.

**Suspension through retained aliases** (§4.15.6): acceptance marks a grant `Pending`, then
`quiesce(affected)` runs a safepoint handshake (`Quiescer` trait, implemented by `mt-sched`) with
every worker executing an affected principal (owner, lease holders over the footprint; shared
regions bump their state word). Each flushes its authority cache at its next bytecode safepoint;
then the grant becomes `Active`. Any later alias access by a non-principal reaches the slow path
and fails. Read-only grants block *all* writers from the storage side, never by inspecting the
borrower (§4.15.5). The same handshake serves transfer acceptance, registration (§4.13.2
rewrites members' H1), sealing and GC.

*Amended 2026-10-17 (ADR-011 A.1–A.2):* `Quiescer::quiesce` is implemented by `mt_sched::Scheduler`:
slice 1 flushes the running process's caches; slice 2 runs the handshake over the per-worker
attention words with the per-slot state as the acknowledgement.*

`boundary::validate(oop, recipient_domain, mode)` (§7) walks value representations via
BRANCH / COMPLETED / tag until it reaches a protocol object (actor reference, shared reference,
handle, transfer envelope, borrow); a raw reference with a foreign tag fails. It runs under the
acceptance lock and the handshake so intervening mutation cannot invalidate it (§7.5).

`allocateDuring:` pushes onto `alloc_stack` under a mandatory runtime cleanup frame popped on
return, exception, cancellation and non-local return (§4.12.2, §4.21.4). Temporary footprints
(§4.23) are `Range` entries owned by the lease record and die with it.

## Consequences

- Every protected slot access costs two loads and one compare on the fast path. Budget by regime
  (§34.4 "ownership checks"): ≤ 5 % in dispatch-bound interpreter code (measured 2.2–2.4 %),
  with an intrinsic floor of ≈ 0.25–0.35 ns per access on Apple M4 Max; in tight, well-predicted
  loops the same check is ≈ +0.3 ns per access (+28 % of a 0.6 ns bytecode), which only a
  per-method hoist or a later JIT can remove.
- The caches are 16 entries each per process (128 bytes, one line) and are flushed by handshake,
  so grant acceptance latency is bounded by the slowest worker's time to its next safepoint.
- Slow-path misses cost 30–100 ns once the real subdivision → region → grant-tree walk exists;
  at 1 % misses that alone is +0.3–1 ns per access, so hot code must stay below ≈ 0.5 % misses.
- Range-granted storage is slower (uncached); the corpus steers bulk partitioning towards
  subdivisions and temporary ranges within fresh storage.
- Boundary validation is synchronous with acceptance by construction.

## Evidence

`spikes/authority-barrier` (2026-10-17, Apple M4 Max, rustc 1.99.1, release, medians of 61
rounds; `RESULTS.md` there has the method, three result tables and the assembly analysis). A
16-way jump-table interpreter over a 1 Mi-word pseudo-bytecode stream (70 % reads / 30 % writes,
52 % of bytecodes touch a slot, receiver switch every ≈ 7 accesses) with two-word-header objects.
Δ ns per slot access against unchecked access, and interpreter overhead:

| Variant | random stream, 64 KB working set (5.40 ns/bytecode) | random, 2 MB | tight predictable loop (0.62 ns/bytecode) |
|---|---|---|---|
| ADR text: `(tag, verdict)` cache, all home tag | +0.43 (4.2 %) | +0.38 (3.7 %) | +0.88 (78 %) |
| same, 8 distinct tags cached | +0.44 (4.2 %) | +0.36 (3.5 %) | +0.88 (78 %) |
| same, ≈ 1 % cache misses | +0.52 (5.0 %) | +0.52 (5.0 %) | +0.93 (82 %) |
| same, shared-region state word (`ldapr`) | +0.46 (4.4 %) | +0.42 (4.1 %) | +0.95 (84 %) |
| `(tag, verdict)` packed in one word | +0.49 (4.8 %) | +0.49 (4.8 %) | +0.99 (88 %) |
| 3-way verdict hoisted to the receiver switch | +0.26 (2.5 %) | −0.10 | +0.86 (77 %) |
| **ADR order + per-operation tag sets** | **+0.25 (2.4 %)** | **+0.23 (2.2 %)** | **+0.32 (28 %)** |

Findings adopted: the cost is neither the second header load (packing changes nothing) nor the
three pre-checks (≤ 0.1 ns), but the dependent 3-way verdict decode and its extra branch; the
binary per-operation layout is the only one that delivers "two loads, one compare". Hoisting a
3-way verdict per method does not help. Calling the slow path inline inflated the apparent cost
to 14–19 % through register spills; refill-then-re-execute removes that. Caveats: single-threaded;
the slow path was a HashMap stand-in; the baseline has no bounds checks or sends, so the
percentages are conservative upper bounds.

## Implementation notes (M1c slice 1, 2026-10-17)

`mt-authority` implements the tables (`Domain`, `Region`, `Subdivision`, `Footprint`, typed
stubs for leases, shared references, transfer units and endpoints), `AuthorityContext { pid,
home, alloc_stack, cache_rd: [u32; 16], cache_wr: [u32; 16] }` and the barrier: `read_slot` /
`write_slot` (fast path exactly as decided: tag 1 read ok / write `ImmutableError`, tag 0
`OwnershipError`, `IMAGE_SHARED_TAG` plain single-worker access marked for M2's versioned
cells, else the per-operation cache probe; a miss enters a `#[cold]` refill and answers `Retry`
so the interpreter re-executes the bytecode), `*_resolving` variants for primitives, `*_trusted`
variants behind a `Trusted` token that only primitives can construct (no ownership check; writes
to tag 1 still fail), byte and word accessors, and a `Quiescer` trait with a single-worker no-op.
Every accessor is total: a bad index or format answers `NoSuchSlot`, never a panic. One deliberate
override: class-side methods reach class-instance variables (slots ≥ 15 of a `RUNTIME`-tagged
class object; ≥ 16 since runtime layout version 3, ADR-016) through
`pushReceiverVariable`/`storeReceiverVariable`; the runtime slots stay
protected (`instVarAt:` on a class → `OwnershipError`). Registration and sealing exist in the
tables; their primitives arrive with the next slice.

Slice 2 (same day) added registration (§4.13): `FootprintRecord { region, kind: Range | Subregion |
Union, valid }` with validity kept in the tables; a `FootprintDescriptor` is a read-only identity
object (tag 1) carrying the corpus slots plus a hidden indexed slot with the runtime footprint id;
the region's `RegionControl` holds the registration array and is a GC root of the tables;
`registerDisjointRanges:` validates every specification before registering any;
`registerSubregionContaining:` rewrites the members' H1 tags under the (single-worker) handshake
while the owner keeps authority through a cache refill; `basicResize:` shrinks *logically*
through a traced `(oop, len)` table consulted by every indexed-size path until `mt-heap` offers a
header-size setter, and invalidates the ranges it cannot preserve atomically.

## Implementation notes (M2 round 1, WS-F, 2026-10-17)

`mt_authority::boundary` implements `boundary::validate` (§7, ADR-011 D.2) as an explicit-stack
walk bounded by depth and node count, with `BoundaryKinds` (the class table of ADR-011 C.5) held
by `AuthorityTables`; `mt_authority::shared` implements the versioned-cell protocol of
shared-storage cells (`GVC`, `Orec`, `read_cell`, `write_cell`, the `STATE` checks). Dispatch rule
3 is in force: `write_slot` on an `IMAGE_SHARED_TAG` object validates the stored value
(`shared_store_check`) and fails with `AccessFault::Boundary(Violation)` before the store; the
class-side-slot override of the interpreter and `globalAtPut` run the same check; reads are
unchanged. `tables.check` still answers `Ok` for `Domain::Shared`; the `Escrow`/`Discarded`
verdicts arrive with the ledger (WS-A). `write_cell` takes `&mut Heap` until A.2 step 2 of
ADR-011 makes the heap's slot stores `&self` atomics.

## Implementation notes (M2 slice 2, WS-A2, 2026-10-17)

The quiescence handshake is real under the parallel executor (ADR-011 A.2). A grant change calls
`Interpreter::quiesce`, which proceeds in three steps:

1. The caller flushes its own process's caches.
2. `Heap::quiesce` stops the world. Every other worker reaches a safepoint, where the executor
   flushes the authority caches of the process it runs, and parks or is held idle.
3. The scheduler's `Quiescer::quiesce` flushes the caches of parked processes.

A retained alias therefore reaches the slow path on every worker before the grant becomes active.
`AuthorityTables` is shared as `SharedTables` (`RwLock`): the slow path reads under the read lock,
and grant changes take the write lock. `write_cell` and `write_slot` take `&Heap` now that heap
stores are `&self` atomics; `write_cell` claims the orec with a real compare-exchange (ADR-011
E.2).

## Amendment (ADR-015, 2026-10-17)

The barrier's private-region path is the plain path of ADR-015: after the process-local tag-cache
probe, the access is a relaxed single-word load or store with no fence and no log. Entering or
leaving a borrow, a range grant or a transfer is a synchronizing hand-over (ADR-015 H3, H4), which
is why the cache flush at the next safepoint suffices.

*Merge of slice 2 (2026-10-18):* region 0 (dispatch rule 3) is shared storage, so its slot reads
and writes — `var` class variables, class-side cells (the interpreter's class-side-slot override),
`#globals` instances — are sequentially consistent single-word operations (`slot_seqcst`,
`set_slot_seqcst`) under both executors. Their orecs, and with them the whole versioned-cell
protocol, arrive with transactions (M5, plan item 8); without transactions §3.3 needs only the
single total order that sequentially consistent operations give.

## Amendment (regions are logical ownership domains, 2026-10-17)

Confirmed by the administrator on 2026-10-17. A region, and a transfer unit made from one, is a
logical ownership domain, never a root set.

- **Membership is a label.** Every object's H1 carries its subdivision tag, written at allocation
  from the current allocation domain (§4.12.2: membership is part of each allocation's
  acceptance) and rewritten afterwards only by subregion registration and lease consolidation,
  inside a handshake round (ADR-015 §5). A region's domain, seal, escrow and discard state is one
  entry of the region table, so transfer, escrow publication, claim and managed discard change
  that entry and touch no object. The authority tables hold ids and identity hashes, never object
  references; the collector copies tags with their objects and never traces regions.
- **Liveness is ordinary reachability** (§4.12.1, §4.21, §29). The collector may reclaim an
  unreachable member of an owned region or a sealed unit at any time: before `TransferUnit
  define:`, between sealing and publication, in escrow, and after the claim. While a unit is in
  escrow, its endpoint record holds the `TransferResult` as a pending-ownership root (§29), so
  what the root reaches survives and nothing else is kept on the unit's account.
- **§4.17.1 fixes what changes owner, not what survives.** "It is not an arbitrary graph selected
  by reachability": every member of the region changes owner, reachable from the root or not. An
  unreachable member can never be observed, so transferring it and reclaiming it first are
  indistinguishable.
- **Escrow validation is scoped to the root's graph** (§4.18.3; ADR-011, round-2 notes of WS-F2).
  The outgoing references validated at publication are those of the graph reachable from the
  root. A member-wide check would make publication depend on collection timing, because a
  garbage member referring into the producer's storage would fail publication only until it was
  collected. The root's graph is also everything the recipient can ever reach: the producer's
  retained aliases fault after publication, and boundary validation refuses every other path for
  a process-owned reference.
- **Registrations are the one explicit retention.** A region's control lists its registrations
  (`registeredFootprints`), and range and subregion descriptors name their objects, so a
  registered object stays alive until `unregister:` while the control is reachable. That is
  program state created by an explicit act, not a region-wide root set, and it must be strong:
  if a registration could vanish with collection, `registeredFootprints` and `isValid` would
  expose collection timing.
- **No member enumeration or member count on regions.** None exists; an inspector that needs one
  defines it as a traced walk from the roots, as §28.4 requires for instance enumeration, so that
  it never exposes collection timing or discarded allocations.
- **Managed discard needs no enumeration** (§4.20): the region entry becomes `Discarded`, the
  endpoint record releases the root, and the collector reclaims what nothing reaches.

## Amendment (ADR-017: turn authority, 2026-10-18)

M3 slice A4.0 implements ADR-017 A.3 in this record's terms:

- **`AuthorityContext.actor`** (`Option<u32>`, an `ActorId`; a generation-qualified
  `Option<ActorId>` since M4 slice 0, below) is set only by
  `AuthorityContext::for_turn`; every other constructor leaves it `None`. The slow path
  (`AuthorityTables::check`) gains one arm, `Domain::Actor(a) if ctx.actor == Some(a)`, before the
  denials; the fast path and the dispatch order are unchanged, and a turn's caches start empty
  because each turn is a fresh process (§13.2), so no verdict outlives a turn.
- **`Principal`** (`mt_authority::tables`) is who exercises authority in a structural operation:
  a pid and, during a turn, the actor. `owns`, `seal`, `register_subregion`, `register_range`,
  `unregister` and `publish_escrow` take `impl Into<Principal>` (a bare pid is the process
  principal, an `&AuthorityContext` carries its actor), so a turn seals and registers in its
  actor's regions (§14.3, a transfer out). `Principal::domain` is the domain of a principal's new
  regions: `OwnedRegion create` inside a turn creates a `Domain::Actor` region, which the actor
  table records; a claim inside a turn moves the unit into the actor's domain.
- The boundary engine's `Recipient::Actor(ActorId)` has the verdicts of `Recipient::Child`;
  `ActorReference` is a protocol object (passes, stops the walk), `ActorControl` owner-bound and
  `ActorMessage` never crosses. In transfer mode the engine descends into the published unit
  whether a process or an actor owns it (a turn's transfer reply, slice A4.4).
- **`AuthorityTables::transfer_to(region, unit, principal, recipient)`** (slice A4.4) moves a
  sealed region straight from its owner to an actor at a transfer envelope's acceptance, inside a
  world stop, after which the sender's caches are flushed (ADR-015 H4).
- **Restoring an image's regions** (slice A4.6, ADR-017 H): `retire_regions(n)` fills the region
  table to a saved image's region count with `Domain::Discarded` regions (since 2026-12-27 it raises
  the mark alone, ADR-018 G.3), `restore_region(domain,
  tag)` recreates an actor region whose root subdivision carries its saved tag again, and
  `retire_tags(next)` fills every other saved tag with a subdivision of no region (`NO_REGION`):
  `check` denies such a tag, `region_of_tag` answers `None`. `persistable_region` says whether a
  region can travel (plain: unsealed, outside escrow, no `RegionControl`, no subregion or range).
- **A caller-supplied argument Array is read through the barrier** (A4.7 review): the primitives
  that spread one into a send, an activation, an actor message or a new value
  (`performWithArguments`, `blockValueWithArguments`, `safeCallableValueWithArguments`,
  `valueFromFields`, `actorSend`) read its elements with the process's authority
  (`primitives::read_arguments`) and signal `OwnershipError` before any effect; trusted reads
  had let a retained alias into an actor-owned unit deliver its contents.
- **Every primitive reads and writes the application storage it receives through the barrier**
  (WS-K1, extending the note above). Application storage is anything but a runtime-protected
  object (tag 0) or a completed value. A primitive receives it as its receiver, as an argument,
  or through an object it reached that way: authority over an object does not extend to what it
  references (§4.4). The primitive uses `read_slot_resolving`, `write_slot_resolving`,
  `read_bytes` or `read_arguments`, or, before a bulk access, `resolve` for the object's tag and
  the operation. It authorizes before its first effect, so a refusal (`OwnershipError`, §4.11.4)
  leaves everything unchanged. The trusted accessors (`read_slot_trusted` and the other
  `*_trusted` functions, and `rt_slot`, `rt_set_slot`, `rt_bytes` over them) serve
  runtime-protected objects and completed values, storage the primitive has just allocated, and
  storage the barrier has admitted for the same access: receiving an object is never authority
  to touch it (§4.1). An audit of the trusted accessors found more primitives that bypassed the
  barrier, so that a retained alias into a unit sent to an actor reached its contents:
  - `valueComplete` needs Write on the construction storage. Without the check, completion also
    relabelled the foreign storage as a value that every execution could read.
  - `stringBuilderNextPut` and `stringBuilderNextPutAll` authorize the `ByteBuffer` apart from
    the builder: Read for the growth copy, Write for an append in place. They store the
    builder's slots through the barrier, so a builder in region 0 refuses a process-owned buffer
    (`BoundaryViolation`). A byte count beyond the buffer fails instead of panicking.
  - `exceptionSignal` needs Write on the exception before it records the signal context: a
    foreign exception signals `OwnershipError` at the `signal` send, and no handler is searched
    for it (§5.1). The context itself is still stored with the trusted accessor, as a
    runtime-handled field (§19.11.1). Region 0 holds the boot process's own exceptions
    (ADR-009), and a validated store would refuse the `Context` there, so that no exception
    could be signalled in that process, not even the resulting `BoundaryViolation`.
  - `unhandledException` (`Error >> defaultAction`) needs Read on the exception before its
    report hands the `messageText` to the host.
  - The host (`mt_interp::traits::Host`) has no authority context, so the primitive that calls
    it authorizes what the host reads. `host_operation` and `host_service` authorize every
    byte-object argument (`netWrite`'s bytes, `fileRead`'s path), and since 2026-12-28 an Array with
    the objects in it (`netReady`'s handles, the paths of `sourcesDiverged`; `host_list`), of which the
    host gets a copy where one of them is shared. `valueClassDeclare` authorizes
    the declaration graph to the six steps the host reads (`primitives::authorize_graph_read`:
    the Arrays and Dictionaries, the Associations or pairs in them, their Symbols); a graph
    beyond 65,536 slots fails into `InvalidDeclaration`, and an Array of more fails its host
    operation. Until 2026-12-28 only the objects were counted, and not before the slots were queued.
  - `scheduleInstall` reads its Arrays with `read_arguments`; it, `checkpointReach`,
    `checkpointAwait` and `faultInject` authorize the names they read.

  `Kernel-Tests` `PrimitiveBarrierTest` holds one regression test per primitive of this list,
  under both executors.

## Amendment (ADR-017 M4 slice 0: freeing actor records, 2026-10-18)

ADR-017's amendment "M4 slice 0, D17" reclaims a terminated actor's record once nothing in the
runtime refers to it and reuses its table slot for a later actor. The rule of this record is
unchanged; its actor ids are generation-qualified:

- **`Domain::Actor`, `AuthorityContext.actor` and `Principal.actor` carry an `mt_core::ActorId`**
  — the slot and its generation — instead of a raw `u32`. `check`, `owns` and the structural
  checks compare whole ids, so a turn of the actor that reuses a slot holds no authority over the
  regions of the actor that held it before, whose domain keeps the old id: they stay in that
  actor's domain with nobody holding turn authority (§15.8), exactly as after its termination, and
  the boundary engine keeps classifying their objects as actor-owned.
- **Not chosen: retiring the regions to `Domain::Discarded` at reclamation.** A retained alias
  into such a region would change its verdict from `ActorOwned` to `Discarded` at a moment that
  depends on when the record's last hold went, which would make reclamation observable; with
  generation-qualified ids nothing in the region table changes at reclamation.

## Amendment (ADR-018: grants, leases and the tables' storage, 2026-10-18)

ADR-018 (M4's runtime interfaces, Proposed) amends this record for structured execution. Decided
there, built by its streams: the **grant table** beside the regions (B.2) — grants by lease, the
active grants per region, range grants per target confirmed by the target's identity, the
context's lease list — and the **slow path of B.4**: fresh storage first, then ownership
suspended by a covering grant or admitted by a lease, per-object range checks never cached, and
**store validation** of every write admitted by a lease with `Recipient::Owner` of the target's
domain. A grant's acceptance runs under the tables' write lock with the issuer's own cache flush
— a world stop only for a shared-storage grant — and a return needs neither (B.3, B.6); fresh
subdivisions are parented under the issuing lease at creation, so consolidation re-parents nothing
(C.4); `resolve` is range-aware, and `basicResize:`, `unregister:` and layout changes of borrowed
storage are refused with `BorrowConflict` (B.4, C.8). The **trusted-write rule** above is amended:
a primitive's fill of storage under a live `Fresh` subdivision validates each stored reference
(C.3), and runtime-created objects (closures, contexts, `Process` objects, signalled exceptions)
are allocated in the home region under any selection (C.2). Results written into a fresh result
collection are validated for its destination (F.4); `Process` objects become runtime-protected
(G.2); the default region is created lazily from a tag credit, regions are retired with forgotten
processes and reclaimed actors, and the issuer's authority over a footprint's region is checked
before the footprint's validity (B.3, G.3); the tag budget bounds creation (D.2, G.3).

*Built in slice M4.0 (2026-10-18; ADR-018 A.7, "Implementation notes (M4.0)"):*

- **The tables hold regions, subdivisions and footprints by id in maps**, each with a high-water
  mark; ids and tags are never reissued. A tag below the mark without a subdivision record is
  retired and belongs to no region — `NO_REGION`'s meaning without a record per tag — and keeps
  one bit, the kind of its former owner, so the boundary engine still classifies its objects
  `ProcessOwned` or `ActorOwned` and the barrier answers `OwnershipError`. A freed footprint
  record keeps one validity bit. `retire_region` and `free_footprint` are the storage operations
  (called from WS-A7 and WS-A8 on); the tag budget counts tags issued and tag credits held.
- **Leases are named by `mt_core::LeaseIdx`** (`SubdivisionKind::Fresh(LeaseIdx)`); the M1 stubs
  `LeaseId`, `Lease` and the authority's own `LeaseKind` are gone (`mt_authority::LeaseKind` is
  the ledger's). A `Selection` records the allocation lease it runs under (`Selection.lease`).
- **The boundary signatures with interim verdicts**: `Recipient::Owner(domain)` with its final
  verdict; `validate_result(heap, tables, root, invoker)` — `Recipient::Child`'s verdicts plus the
  invoker's own domain, until WS-A6 adds borrow coverage and WS-A8 the fresh-storage ancestry —
  and `validate_structured(heap, tables, root, child, coverage)` — `Recipient::Child`'s, until
  WS-A6 adds the plan's coverage. `TaskScope`, `ScopedResult`, `ChildAuthority`, `BorrowLease`
  and `AllocationLease` are owner-bound classes of the engine.
- `AuthorityContext.pid`, `Principal.pid` and `Domain::Process` carry 48-bit pids (A.1).

*Built by WS-A7, slice A7.1 (2026-10-18; ADR-018 G.2–G.3, "Implementation notes (WS-A7, slice
A7.1)"):*

- **`Process` objects are runtime-protected**, every one: a host's, a child's, a turn's.
- **A child's default region is created lazily**: its `AuthorityContext` starts unbound
  (`AuthorityContext::unbound`, `has_home`, `bind_home`) and `Interpreter::home_tag` creates the
  region at the first allocation in the default domain from the child's tag credit
  (`Process::tag_credit`, reserved at admission and handed back unspent in settlement).
- **Creation is counted against the tag budget** (`AuthorityTables::try_create_region`,
  `create_region_from_credit`; a subregion's registration answers `ResourceFailure`), so a spent
  budget is a `ResourceExhausted` before any effect.
- **Retirement runs in batches** (`AuthorityTables::retirement_candidates` and `retire`,
  `SharedTables::retire_owners`): the regions of forgotten processes and of actors whose record is
  gone leave the tables with their subdivisions and footprint records in one write lock; a
  `RegionDescriptor` of a retired region answers `isSealed` false, as before.

*Built by WS-A7, slice A7.4 (2026-10-18; ADR-018 G.3 as amended, "Implementation notes (WS-A7,
slice A7.4)"):* a forgotten owner's sealed regions and every managed discard retire too. A retired
tag keeps its region's kind — process, actor or discard (`RetiredKind::Discarded`) — and whether it
was sealed, a retired region id whether it was sealed (`AuthorityTables::region_is_sealed`), so the
boundary engine (`Discarded`), the barrier (`OwnershipError`), `is_sealed` and `isSealed` answer as
before; escrowed and shared regions stay.

## Implementation notes (M4 WS-A6: grants and borrows, 2026-10-18)

WS-A6 builds the grant table and the slow path of ADR-018 B (its notes "Implementation notes
(WS-A6)" have the details and the departures); in this record's terms:

- **The grant tree** is `mt_authority::grants`: grants by lease, the live grants per region (a
  short list), per range target's identity hash (confirmed by the target the grant holds), per
  holder, and the shared storages' grants. A grant's oops are roots of the tables. A lease is two
  records under one `LeaseIdx`: the grant here, the bookkeeping in the ledger's lease slab, whose
  reservation pre-assigns the index so that the grant is installed — the acceptance point —
  before the record is filled.
- **The slow path** (`AuthorityTables::verdict`, `verdict_at`): (a) the owner or the active turn
  is admitted unless a live grant covering the subdivision suspends it — an exclusive grant to
  another holder, any read-only grant for a write; (b) otherwise a lease of the context admits
  the operation its mode permits, unless a sub-lease it issued covers the subdivision and
  suspends it there; (c) otherwise `OwnershipError`. Verdicts of (a) and lease reads are cached as
  before; **a write admitted by a lease is never cached**, and the slow path validates its stored
  reference with `Recipient::Owner(target's domain)` before the store; a subdivision with live
  range grants is decided per object and slot for everyone (`RangeChecked`), the barrier probing
  the slots on a miss. The fast path is unchanged: two loads and one compare.
- **Primitives** resolve the whole object before a bulk access (`resolve_object`, range-aware,
  answering `Resolution::ValidateStores` for a write under a lease); the tag-only `resolve`
  refuses what it cannot decide and stays for code that has no object.
- **Quiescence of an acceptance** is the issuer's own flush: under ownership no other principal
  can hold a verdict a new grant suspends. A grant over **shared storage** is accepted inside a
  world stop, which sets its marks (`readonly_count`; `EXCLUSIVE_ACTIVE` and `Granted` orecs),
  and the shared primitives consult the grants while `STATE` records one. **A return** needs
  neither: it only restores authority; the returning holder flushes its own caches.
- **Structural operations** on lent storage — `basicResize:`, completion, registration, moving
  members into a subregion, `unregister:` of a lent registration, `TransferUnit define:` of a
  region with a live grant — answer `BorrowConflict` to the owner and the holders and
  `OwnershipError` to anyone else, before any effect (§4.13.4, ADR-018 C.8); a
  region a grant names does not retire.
- **Whole-region and shared-storage footprints** are footprint kinds of their own, not
  registrations.

## Amendment (ADR-018 A9: default allocation leases, 2026-10-19)

ADR-018's amendment "default allocation leases and redelegation without a depth" (M4's follow-up
slice A9, after the Foundation revision of 2026-10-19: §4.3, §4.21–4.22, §6.8.11) amends this
record. In its terms:

- **A fourth subdivision kind, `SubdivisionKind::Default(Pid)`**: the fresh storage of a
  structured child's default allocation lease. It is created at the child's first allocation in
  its default domain from the tag credit its admission secured, as a lazy home region is (ADR-018
  G.3), beneath its destination — the region's root subdivision, the fresh subdivision of the
  explicit lease the invoker had selected, or the invoker's own default subdivision. Its record,
  `DefaultLeaseRecord { sub, region, live, escaped, temporaries }`, is keyed by the holder's pid
  in the fresh-storage tables (`mt_authority::fresh`); a default lease has **no grant entry and
  no ledger record**.
- **`AuthorityContext.default`** (`mt_authority::DefaultLease { region, parent, lease, quota,
  sub }`) is the destination recorded at the child's acceptance; an operation's positions share
  their operation's (`mt_ledger::DefaultAllocation`). `Interpreter::alloc_tag` and `runtime_tag`
  answer the default subdivision's tag for a child that has one, so its closures, exceptions,
  messages and the descriptors it creates are default storage, and such a child has no home
  region at all. Contexts and `Process` objects stay runtime-protected. The trusted-write rule of
  ADR-018 C.2 is amended accordingly: runtime-created objects follow the default domain, never an
  explicit lease's fresh storage.
- **The barrier's fresh arm** (B.4 step 2) finds the nearest live `Fresh` or `Default`
  subdivision. A live `Default` one admits its holder alone, with `Verdict::Owner` — cached like
  any ownership verdict, its stores **not validated** (§4.21.5 as revised) — and answers
  `OwnershipError` to everyone else, the invoker included. Consolidation is clearing `live` at the
  holder's settlement, allocation-free and under the read lock (`live` is atomic; the write lock
  only when the lease issued temporary footprints); the ended subdivision then answers as its
  parent does. The fast path is unchanged.
- **Counting instead of records**: `RegionEntry.default_leases` counts the live default leases
  into a region (one per fork child, one per collection or reduction), so the region does not
  retire, is not lent whole and does not become a transfer unit meanwhile (`region_has_grants`;
  a whole-region borrow is `BorrowConflict`).
- **Escape and retirement**: the boundary engine marks a default subdivision `escaped` when it
  admits an object of it for a target above it (`validate_result`, `validate_store_into`); the
  retirement batch retires a forgotten child's default subdivision that never escaped, with its
  subtree, before it retires the owners' regions (`retire_defaults`, then `retire_owners`); an
  escaped one stays a subdivision of its destination. A parent's list of children compacts
  lazily.
- **Two checks at use** close the aliases that the default domain makes reachable (and a latent
  M2–M4 race): activating another process's block whose manifest names a mutable cell outside
  the block, and `Context >> tempAt:` / `tempAt:put:` on another process's context, answer
  `OwnershipError` (`VmError::ForeignEnvironment`).
- **Redelegation has no depth**: an allocation lease record carries `delegable` instead
  (`AllocationLeaseRecord.delegable`); `AllocationRefusalKind::DepthExceeded` and
  `MAX_REDELEGATION_DEPTH` are gone.

## Note (2026-10-19): shared regions of ordinary objects (roadmap D25)

The Foundation's revision of 2026-10-19 adds §4.14.5: a shared region created empty, filled by
allocation under `allocateDuring:`, whose objects every execution may access, each slot access a
shared access. For this record it means a second kind of shared region beside `SharedStorage`:
the barrier's shared-region branch serves ordinary pointer objects; a store into such an object
is boundary-validated for repeated sharing; the management capability registers subregions and
lends them through the grant table; such a region never becomes a transfer unit or owned
storage. Built in M5, whose design round fixes the representation (orecs per slot or per
object, the region kind in the tables) and amends this record.

## Amendment (ADR-019: access modes, suspended access and shared regions, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on
2026-10-20) amends this record for transactions. **Rule 3 restated** (ADR-019 D.1, D.2, J.3): region
0 and the shared regions of ordinary objects follow the versioned protocol — region-0 objects'
slots, shared regions' objects and class-side `var` slots over striped orecs, `var` bindings over
their own inline orec —; a shared region's tags never enter `cache_rd` or `cache_wr` and are
recognised through a third set, `cache_sh`. **The barrier is generic over the access mode** (C.1):
ordinary execution's `Plain` keeps every function as it was, an attempt's mode undo-logs owned
writes and runs TL2 for shared accesses. **Two refusals are told apart** (I.1):
`AccessFault::Ownership` for missing or revoked authority and `AccessFault::Suspended` for authority
a live ordinary grant suspends, which the interpreter signals as `AccessSuspended`, an
`OwnershipError`; an external access that meets only a transaction-local grant waits instead
(`Denied::Wait` and a `ReExecute` frame for a bytecode, F.3). `resolve_object` answers
`Resolution::Shared` for a shared region's object, which a primitive then accesses slot by slot
through the mode (J.3). The implementation note's three quiescence steps (M2 slice 2) gain an
install step inside the round: a registration or a grant over a shared region is installed, and the
parked and queued processes' caches are flushed, before the world is released (J.6). The note on D25
is answered by ADR-019 J.

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):*

- `mt_authority::mode`: the trait `AccessMode` (`write_owned`, the hook before an admitted owned
  write; `read_shared` and `write_shared` over `tm::Location`; refusals as `ModeFault`) and
  `Plain`. The barrier's slot, byte and word functions take the mode as their first argument;
  every call site passes `&mut Plain`. With `Plain` the code is what it was: the hook is empty, a
  region-0 slot is one sequentially consistent load or store (`shared::plain_read`,
  `plain_write`), byte and word objects are plain in every region. A `ModeFault` reaches the
  caller as `Denied` (a conflict as `Retry`, provisionally until WS-T2.2).
- `AccessFault::Suspended`, `Resolution::Shared` (`validate_store` validates it with
  `Recipient::Shared`) and `AuthorityContext.cache_sh` with `admit_shared`, `permits_shared` and
  `flush` emptying it with the other two sets; nothing answers them before WS-A9.1 and WS-A9.4.
- `Recipient::AbortBoundary { attempt, receiving }` with `Recipient::Repeated`'s verdicts until
  WS-X1.1; `SharedRegion` a protocol object of the engine's class table.
- The session's stripe table in `SharedTables` (`set_stripes`, `stripes`; `--orec-stripes`).

Not built: `Denied::Wait` and the bytecode park (WS-A9.3), the suspended verdicts (WS-A9.1),
shared regions, `Verdict::Shared` and the install step (WS-A9.4), the versioned protocol for
region 0 (WS-T2.2).

*Built in slice WS-A9.3 (2026-10-21; ADR-019 F.3, A.5 as amended):* the slow path classifies a
refusal that only the transaction-local grants of other attempts cause as
`AccessFault::Coordinate(lease)` before rule I.1 classifies it, and the dispatch answers it to a
bytecode as `Denied::Wait(lease)`; neither is cached, as no refusal is. The `*_resolving`
accessors, `resolve` and `resolve_object` hand it to primitives as the fault. The fast path is
unchanged: the classification runs for refusals only, one load while no transaction-local grant
lives.

*Built in slice WS-A9.4 (2026-10-21; ADR-019 J, A.2 as amended):* the dispatch answers how it
admitted an access (`Admit::Owned` or `Admit::Shared`) — the reserved tags, region 0's constant
test, the read or write set, then, in a cold miss path, the third set `cache_sh`, then the slow
path —, so an owned access that hits pays nothing more. The slow path answers a shared region's
tag `Verdict::Shared { cached }`, cached in `cache_sh` while no grant covers the subdivision and
decided per access while one does; the accessors send a shared admission to the mode, a store
validated with `Recipient::Shared` first. The install step of the quiescence round is
`Interpreter::install_in_round` (a world stop the installing process leads, the install and the
flush of every process the scheduler holds inside it), and the round advances a **shared epoch**
in `SharedTables` that a context compares before it probes `cache_sh`
(`AuthorityContext::sh_epoch`, `sync_shared`): a worker that parks through a round inside an
allocation's collection request flushes no cache — only the executor's safepoint flushes the
caches of the process it runs —, so the third quiescence step reaches every process only through
the epoch. Owned regions keep the three steps as they were.

## Amendment (ADR-020: verdicts with the family, and their deciders, 2026-10-22)

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) amends this record for closed child transactions. **Every verdict takes the accessing
context's family** (`AuthorityContext.family`, ADR-020 I.1): a transaction-local grant admits its
holder and its delegates, answers `OwnershipError` to the rest of its transaction and `Coordinate`
to external executions. **A transaction-local exclusive grant over a `SharedStorage`** marks its
`STATE` and leaves its orecs `Unlocked` (I.3). **A member's explicit return** of a
transaction-local lease completes at its establishment (H.7; refused since the Foundation's 0.10.0,
ADR-020's amendment). **Every verdict answers its
decider** — no authority, the member's own, its parent's, a preceding position's grant, or an
external execution's —, and a member's verdicts are entries of its witness, checked at its
establishment against those its actual entry state gives (D.3; D35, question 10).

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* `AuthorityContext.family`, `None` everywhere; `tm::Decider`, `tm::Decided<T>` and
`tm::VerdictEntry`. The verdict paths — `verdict_at`, `shared_verdict`, `validate_grants`,
`boundary::validate`, `validate_store_into`, `validate_result` and `validate_structured` — answer
`Decided`: `External` for a refusal another execution's grant or state decides (`Suspended`,
`Coordinate`, a plan's refusal other than `OwnershipError`, a boundary's process- or actor-owned,
escrowed, discarded or indeterminate violation), `Own` otherwise; their callers take `.verdict`.
`AuthorityTables::verdict`, the check by tag alone of the tables' `check` and the tests, stays
bare, as does `install_grants`. `shared::grant_exclusive_local` and `return_exclusive_local` set and clear
`EXCLUSIVE_ACTIVE` without touching the orecs; the pending count per footprint (`PendingKey`,
`PendingWaiter`, `PendingRegistration`) is declared in `AccessQueues`, empty. Nothing consults a
decider, records an entry or calls the local forms: WS-A10.1 builds the family in the verdicts, D.3's
deciders and an entry at each check D.3 lists, the local forms over shared storage and the pending
count (I.1, I.3–I.5, I.7); WS-A10.2 the deferred return (H.7). The barrier's fast path is unchanged.

## Amendment (ADR-021: the baseline's rules, `ownerOf`, a run-time class's region-0 facilities, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: the cache placement and the per-method home-tag flag of the
open questions below are decided by ADR-021 E.4 (a)'s rules in slice P1.2 — the cargo feature
`barrier-stats`, a measuring build, counts slow-path entries by cause over the suite, G.5's program,
the soak's selection and a browser session; more than 0.5 % misses from collisions hash the tag into
the slot (`(tag * K) >> 28`) or go 2-way, the cheaper that brings collisions under 0.5 %; the flag
is adopted at 2 % on dispatch-bound code or 10 % on the tight owned loop without a loss elsewhere —;
the registration of a region's ranges becomes O(log n) (E.4 e, a defect fixed in A11.1);
worker-local batches of subdivision records and tag credits join the tables' storage if E.4 (f)'s
rule adopts them (A11.2); `ownerOf` (D.3, `RuntimeDiagnostics ownerOf:`) answers an owner's kind and
pid, never a tag; and the **declaration path allocates a run-time class's form facilities into
region 0** (C.8, alternative (a′), the administrator's decision D37, question 16): `classDefine`
allocates one `ProcessLocal`, `DynamicBinding` or `WriteOnce` per declared `local`, `dynamic` or
`once` binding into the image-shared region (`IMAGE_SHARED_TAG`) — the only path that allocates
there beside the boot process, reachable only through the one writer, as the primitive's class
objects are runtime-protected today — and stores them into the fresh bindings before answering,
while a hand-written class-side `initialize` stays under ADR-011 E.3.

*Declared in slice M7.0 (2026-10-23; ADR-021 "Implementation notes (M7.0)"):* `ownerOf` as an
always-failing placeholder with its row in `corpus/PRIMITIVES.md`, built by WS-A11.1. The barrier
is unchanged.

*Built in slice WS-A11.1 (2026-10-24; ADR-021 "Implementation notes of slice A11.1"):* the
**registration of ranges in O(log n)** (E.4 e) — `AuthorityTables` keeps, per region, a sorted index
of its valid range registrations (`BTreeMap<(identity hash of the target, first slot, footprint id),
length>`, `tables.rs`), which `add_footprint` fills, `invalidate`, `free_footprint`, `unregister`
and `retire_region` empty, and `range_conflict` answers §4.13.4's disjointness test over the two
neighbours of the new range, each candidate confirmed against its descriptor's target by the caller
since two live objects may share a hash (`primitives/ownership.rs`'s `overlaps_registration`, with a
binary search over the control's registration list by footprint id, the descriptor class looked up
once per search rather than by name at every probe); `ranges_of_object` serves `basicResize:`'s
invalidation the same way; the shared tables wrap both under the read lock. The table-level test
registers 10 000 ranges well under 100 ms, the corpus test (`BorrowTest`) bounds the same loop
through the primitive —; **`ownerOf`** (`RuntimeDiagnostics ownerOf:`, D.3) answers `{ domain. pid.
actor. referenceFree }` from the object's branch and tag and, for a subdivision tag, the region's
`Domain` (`#process` with the pid, `#actor` with the actor reference's identity hash, `#shared`,
`#escrow`, `#discarded`, `#runtime`; `#image` for `IMAGE_SHARED_TAG`, `#readOnly` for tag 1,
`#retired` for a tag whose region is gone), never the tag itself, an address or a worker; and the
**declaration path's region-0 allocation** (C.8, alternative a′): `classDefine` builds, for every
`local`, `dynamic` or `once` binding its class's generated `initializeDeclaredBindings` would bind
(ADR-021 F.1, the boot's text; a subclass's inherited class-side slots included), one
`ProcessLocal`, `DynamicBinding` or `WriteOnce` in region 0 (`IMAGE_SHARED_TAG`, through the image
builder's allocation, `mt_boot::declared`) from the declaration's rule — a literal (read-only,
shareable) or a block, which becomes the runtime-protected `SafeCallable` `asSafeCallable` would
build with the class as `self`; a `WriteOnce`'s cell the runtime-protected one-cell `SharedStorage`
and `SharedReference` `WriteOnce rule:` creates —, and stores it into the fresh binding or
class-side slot, so the method itself never runs in the definer's turn, where ADR-011 E.3 would
refuse what it allocates; an expression rule is refused before effect, and `classUpdate` does the
same for an added binding. The barrier itself is unchanged; the tag budget's counting (`tagBudget`,
E.4 h) reads `TagBudget` and the live subdivision count.

## Amendment (ADR-021 E.4 f: worker-local batches of subdivision records, 2026-10-27)

ADR-021 E.4 (f)'s rule adopted the remedy ADR-018 A9.6 named, built by slice WS-A11.5 (ADR-021
"Implementation notes of slice A11.5" hold the numbers): a structured child's first allocation
under its default allocation lease no longer takes the tables' global write lock. In this record's
terms:

- **The batch** (`mt_authority::batch`). Each worker's thread holds a `SubdivisionBatch` (a
  thread-local of `mt_interp::defaults`, so the interpreter's layout stays as it was): `n`
  consecutive tags (`BATCH_TAGS`, 64) reserved above the high-water mark from what the tag budget
  can spare beside the credits held, each with a slot for its record, taken from the tables under
  one write lock when the worker's batch runs dry (`AuthorityTables::open_batch`). The child's
  first allocation takes the next slot without any lock: the `Subdivision` record — kind
  `Default(pid)`, its parent and region — is written once into the slot and published by the
  slot's state word, which carries the default lease's `live` and `escaped` beside the slot's
  phase (reserved, active, promoted, retired). A member of a transaction-compatible operation, whose
  transaction-local lease its role holder ends by pid (ADR-020 I.6), and every child once the
  budget has no tag to spare, still creates its record under the write lock.
- **The tables' storage.** The tables hold the batches too, ordered by first tag, so a lookup by
  tag (`AuthorityTables::subdivision`) finds a slot's record when the map does not hold the tag,
  and every walk, verdict and boundary judgement reads it as a record of the map: the barrier's
  slow path, the fresh arm's walk, `region_of_tag`, escape marking. A slot's record never changes
  once published: before anything would change it — its holder becomes an invoker (its
  subdivision a parent), issues temporary footprints, a subdivision is registered beneath it, a
  range grant counts on it, or it escaped and its holder is forgotten — it is **promoted** into the
  map under the write lock, with its place in its parent's children and its lease record. The
  holder's end runs under the read lock in the slot (a compare-and-swap on the state word, which a
  promotion's write lock excludes); a forgotten holder's record that never escaped retires in its
  slot under the read lock, its tag keeping its region's kind bits there until the spent batch
  leaves the tables and the bits move into the tables' own; a record whose parent or region retires
  first retires with it (the write lock's retirements scan the batches' slots, which are few).
- **No retained alias gains authority.** A slot's tag is reserved above every tag issued before,
  handed to one holder and never reused, retired or not, so no object carries it before its
  holder's first allocation; a tag a batch never handed out is given back only at an image save's
  quiescence, when it is the unused tail at the top of the tag space — never carried, so never an
  alias.
- **Verdicts and caches.** No verdict changes: the slot's record answers what a record of the map
  would. The creating path admits the new tag into the holder's read and write sets (outside an
  attempt, whose mode records the slow path's verdicts; ADR-020 D.3) — the verdict the slow path
  gives the holder's own live default storage, which no grant can cover at that instant —, so the
  first access no longer misses; a flush empties it as any entry. The fast path is unchanged.
- **The tag budget** (ADR-018 D.2, G.3; ADR-021 E.4 h). `TagBudget` gains `reserved`, the tags the
  batches hold unused: `issued` stays the tags turned into subdivisions, `credits` the credits held
  (a child's credit is spent when it takes its slot), and `available` — `tagBudget`'s `remaining` —
  is fewer by `reserved`, at most the workers times 64. Admission still secures a credit for every
  child before acceptance and refuses an admission the budget cannot cover with `ResourceExhausted`
  before effect.

## Amendment (ADR-022: the barrier's `GUARDED` test and `ModeFault::Guard`, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: the barrier changes in two places —
`AccessMode` gains `const GUARDED: bool`, which `dispatch` tests before the region-0 branch and the
cache probe (a guarded mode admits tag 1 for reads and the attempt's own chunks for reads and writes
and faults on everything else; the compiler removes the branch from `Plain` and `InAttempt`, and the
`Plain` loop is measured), and `ModeFault` gains `Guard` —; a helper's `AuthorityContext` holds the
owner's home tag only, its caches empty and never consulted, the probe and the slow path never
reached; the quiescence handshake reaches helpers as workers and finds nothing to flush; the two new
modes implement the trait in `mt-interp` (C.4).

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* `AccessMode::GUARDED`,
a required constant, `false` on `Plain`, `AttemptAccess` and the barrier's test modes;
`ModeFault::Guard` and beside it the barrier's own form `AccessFault::Guard` — a departure of the
slice: `dispatch` answers `Denied`, whose faults are `AccessFault`s, so its guarded branch needs
one; never signalled, `raise_fault` treats one that reaches it as a defect —; `dispatch`'s test of
the constant first, its guarded branch `dispatch_guarded` out of line: a tag-1 read admitted, a
tag-1 write `Immutable`, every other tag `Guard`, the owner's home tag included, the caches
untouched (a test mode with `GUARDED` true shows it). The admission of the attempt's own chunks is
WS-L1.1's, with the `Speculative` mode's access. No mode is guarded in slice M8.0: the `Level0` and
`Speculative` modes are skeletons whose access is `Plain`.

*As built in slice WS-L1.1 (2026-10-29; ADR-022 "Implementation notes of slice L1.1"):* the
`Speculative` mode's access, `mt_interp::transactions::SpeculativeAccess`, is the one guarded mode:
`GUARDED` true, and `AccessMode::guarded_owns` — a default method answering `false` for every
unguarded mode — the range test over the shell's `Attempt.chunks`. `dispatch_guarded` admits a
tag-1 read, then an object whose tag is not `Tag::RUNTIME` and which lies in the attempt's chunks
(reads and writes in place), and answers `Guard` for everything else; an access checked by tag
alone has no object to test and is refused. The mode's `read_shared`, `write_shared`, unit hooks
and `write_owned` answer `Guard`, so a `var` binding or a shared cell read through `read_binding`
is a guard, while a sealed binding (tag 1) is read plainly. A shell's `AuthorityContext` is
`AuthorityContext::new(SHELL_PRINCIPAL, home region, home subdivision)` — the owner's home tag for
its allocations, a principal beyond the pid space owning nothing —, so a primitive whose access
reaches the slow path in `Plain`'s mode from inside an attempt finds no authority and faults, and
the fault drops the attempt. The `Plain` loop's numbers with the guarded branch are in ADR-022's
notes.

## Amendment (ADR-022 J row 4: the grant tree's range index, 2026-10-29)

ADR-022's hand-over 4 (ADR-021's notes of slice P1.2, which located `parks`' growth with the
family) amends the slow path's grant tree; built by slice WS-A12.2 (ADR-022 "Implementation notes
of slice A12.2"). **Range grants are kept apart from a region's subtree grants.** A region's list —
the "small list per region" of the M4 amendment above — holds only the grants with a part that is
not a range (a subtree, fresh storage, a whole region, a union with such a part); every range part
of every live grant is in the grant table's **range index** (`mt_authority::grants`, its module
`range_index`): one tree per identity hash of the target, ordered by first slot, each node naming
its grant's lease and the part's ordinal and each confirmed against the target the grant holds
(B.2's identity confirmation: a hash is not unique). The trees are treaps keyed by first slot,
lease and part, with priorities hashed from the key, each node keeping its subtree's greatest end,
so that an interval query prunes every subtree that ends before its slots: the live ranges of one
object may overlap (read-only grants, and a sub-lease inside the lease it is delegated from), so the
neighbours of the first slot do not suffice. So the slow path for a subdivision with live range
grants (`RangeChecked`) finds the grants over the slots touched in O(log n) instead of walking every
range grant of the object and every grant of the region — the walk a family of n members, each
holding one slot of one Array, paid n times per access —, and so do a refusal's classification
(`local_exclusion`), a structural operation's lenders and an establishment's compatibility with the
live grants. The nodes live in one arena whose room the acceptance's step 2 reserves, so the
acceptance's insertion and a return's removal allocate nothing; the index holds no oop and adds no
root. The verdicts and the fast path are unchanged.

## Amendment (ADR-022 J rows 5 and 6: retired tags reissued by proof, 2026-10-30)

ADR-022's hand-overs 5 and 6 (ADR-018 G.3's open question 6) amend the tables' storage of the M4
amendment above — "ids and tags are never reissued" — and of A11.5's batches; built by slice
WS-A12.3 (ADR-022 "Implementation notes of slice A12.3"). **A retired tag is issued again once a
full collection has proved that no live object carries it, never before.**

- **Awaiting, free.** The tables keep every retired tag in a list of runs that **await a census**
  (`AuthorityTables::census_limit`): a record leaving the map, a batch leaving the tables with its
  retired, promoted-and-retired and unused slots, a restored image's gaps. The heap's collection,
  while a tag awaits, notes every survivor's H1 tag in a bitmap over the issued range
  (`mt_heap::census`); inside its round the tables' hooks (`mt_authority::TagReissue`) turn each
  awaiting tag the census proves absent into a **free** tag (`AuthorityTables::reissue_absent`),
  its kind and seal bits cleared. A tag a live object carries — a retained alias's — stays
  awaiting, census after census, so the alias keeps failing with `OwnershipError`.
- **Issued again, before the mark grows.** A record of the map takes the highest free tag, a
  worker's batch a run of free tags (a run that holds the whole batch, else the high-water mark,
  else the highest run's tags), each with a fresh record — no range grant, no child, its new
  creation's parent, kind and region —; a free run reaching the mark lowers the mark, so the
  census's range and a saved image's mark stay at the highest tag held. A restore still takes its
  own root tags above the mark.
- **Never a named tag.** Grants and leases name live subdivisions only (a region a grant names
  never retires; a default subdivision retires with its forgotten holder, whose grants returned
  first), a pending registration names a footprint or a storage, no tag; a tag inside a batch the
  tables still hold waits until the batch leaves them — the batches' ranges stay disjoint for the
  lookup by tag —; and the lists of children that retired children leave lazily (ADR-018 A9.1) are
  compacted before a census frees a tag. Debug builds assert it over every grant, lease record and
  record's parent.
- **Caches.** When a census frees a tag, every cache of every process the scheduler holds is
  flushed and the shared epoch advances inside the round (through `Quiescer`), as J.6's install
  round does; a running process caches only tags it holds authority over, and none of those
  retires while it lives. The fast path is unchanged.
- **The budget** (ADR-018 D.2, G.3). `TagBudget` gains `free`, `reissued` (the tags returned so
  far) and `held` (the tags below the mark that are not free); `issued` counts every issue — a
  reissued tag again —, 64 bits wide; `available` is the limit less `held` and the credits, so the
  limit bounds the tags held at once. A11.5's batches keep their retirement scan (a holder's
  record leaves the tables when its holder is forgotten, census or none) and no index by holder.

## Amendment (ADR-028: no change to the barrier, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) changes nothing here: the access of its
`Level0Chain` mode is `AttemptAccess`, the `InAttempt` mode's, over the chain's record outside a
transaction, so no access type is added (ADR-028 B.5); `dispatch` and its cache are the release's;
the refusals the access raises for a transaction (`REGION_ZERO_OWNED_STORE`,
`COMPLETION_OF_OLDER_STORAGE`) are barriers of the chain — resolved first, the instruction run again
in the `Level0` mode —, never a `TransactionEffectError` outside a transaction.

*Slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* nothing changed here; the mode
constant `Mode::CHAIN` is declared in `mt-interp`, false on the four modes.

## Amendment (ADR-036 B.4: the check in compiled code; slice WS-J1a, 2026-12-02)

ADR-036 B.4 as built by its first part (the administrator's decisions D164 and D167). With the
JIT on (`--jit on`; since slice WS-J5a the parallel executor's default), compiled code runs this
record's dispatch at every
`pushReceiverVariable`, `storeReceiverVariable`, `popStoreReceiverVariable` and `pushGlobal`, its
fast path inline (`mt_jit`'s barrier template): the holder a reference, located, of a format that
holds oops, without an overflow length, with the slot below its size — `slot_ok` —, then the H1
tag: tag 1 read plainly and never written, tag 0 and region 0 (`IMAGE_SHARED_TAG`) out of line,
any other tag probed in the process's own `cache_rd` or `cache_wr` (its way the tag's low bits: two
loads and a compare). Every refusal and every miss exits to the interpreter at the instruction's
`pc`, which executes it again: this record's refill-then-re-execute, whose reason — no registers
spilled around an inline slow path — holds for compiled code too; the faults, the shared protocol
and the class-side slots stay the interpreter's. Compiled code reads the process's own caches,
never a copy, so a handshake's flush reaches it at the safepoint at which it reaches the
interpreter, and the decode's constants (the format kind's and SIZE's fields, the tag's shift, the
ways) are `mt-core`'s and `mt-authority`'s, so that a change of the header changes the compiled
check with it. No check is removed: ADR-036 B.4's rule for a later removal — a repeated check of
one holder for one operation between two consecutive safepoints of one compiled method, by verified
construction, with its test — is written there before any slice ships one. An outer temporary is
read as the interpreter reads it (`rt_slot`'s check, no ownership check: a `Context` is the
runtime's); its store stays the interpreter's in that slice.

## Amendment (§28.2: protected classes and the raw operations, 2027-01-02)

This record protects the runtime's own objects by their tag: whoever has no authority over them gets `OwnershipError`. That was less than §28.2
asks. A block and an `OwnedRegion` are their creator's own objects, so the barrier let `shallowCopy` make a second one; a store into an `OwnedRegion`
was carried out; `basicNew` answered an instance of any concrete class. None of these had a handle's authority, because the trusted primitives take
what they read through by positive identity. But §28.2 rejects each of them before effect, with an error of its own.

- **The rule belongs to the class.** Each class has a raw rule in the class table: open, no raw instance, or protected. It is inherited at the
  definition and never loosened. So one load answers, and a class that a program adds needs no care. Considered and not taken: a test of the
  object's tag, which the objects of the first kind above don't have; a method per class, which a class below could replace.
- **It is asked first,** before the operation looks at its destination (a copy and a new object may wait there, ADR-019's amendment on waiting
  allocations) and before the barrier. A refusal is the same whoever asks and wherever.
- **Not stored in an image.** The rules are the running runtime's: an image that is older or was made elsewhere gets them when the session begins.
- **Positive identity stays.** It is the second line. A debug build opens the first one for its tests alone (`MANYTALK_TEST_FORGERIES`).
- **`deepCopy`** of a protected object is refused as `copy` is, and one that the walk reaches is kept (§28.2, "Protected objects"). That amends D174 (3)
  and D180, by which each answered itself also as the receiver.
- **Left as they are:** `basicResize:`, which refuses what its caller doesn't own with `OwnershipError`, and `OwnedRegion` as an ordinary object of its owner with
  two variables, which its own methods assign.

## Open questions

At the acceptance review (2026-10-18):

- Cache placement: direct-mapped by `tag & 15` is the default; if real workloads show > 0.5 %
  misses from tag collisions, hash the tag into the slot (`(tag * K) >> 28`) or go 2-way before
  growing the cache. *Assigned to M7:* the miss rate is measured in the §34.4 baseline
  ("ownership checks").
- A binary per-method "all accesses are home-tag" flag could remove the remaining +0.3 ns in
  tight loops. *Assigned to M7:* decided with the §34.4 baseline.
- ~~Exact layout of the shared-region state word shared with ADR-006's orecs.~~
  *Answered 2026-10-17 (ADR-011 C.2):* `shared_storage_object.STATE` — `readonly_count` in 30
  bits, `exclusive_active` and `pending_external` above — plus one orec word per cell (low two
  bits the state `Unlocked | TxLocked | Granted`, the rest the version, attempt or lease id).*
