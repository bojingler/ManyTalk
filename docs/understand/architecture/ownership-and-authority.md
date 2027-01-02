# 3. Ownership and authority

**Modules:** `crates/mt-authority` · `crates/mt-interp/src/primitives/ownership.rs` ·
`crates/mt-interp/src/local_grants.rs` · `crates/mt-interp/src/storage_descriptors.rs` ·
`corpus/Kernel-Ownership`

Authority is a function of (current logical process, storage tag, operation), never of the
reference. Every object carries its subdivision's tag in H1 from allocation; the authority tables
map tags to regions, grants and leases, and one access barrier per logical location checks each
access against the process's cached tag sets before it touches contents. Because another process
is refused before it reads, private storage needs no fences: ownership pays for the memory model.
[ADR-002](../../maintain/adr/ADR-002-ownership-and-access-barrier.md) governs it, with ADR-018 (leases and
footprints) and [ADR-015](../../maintain/adr/ADR-015-memory-model-race-freedom-through-ownership.md) (the memory
model); the terms are the [glossary](../../use/glossary.md)'s.

## The authority structures

Runtime-protected structures reference each other by id, never by address:

- `Domain = Process(pid) | Actor(aid) | Shared | Escrow | Discarded | Runtime`; an `aid` is an
  actor table slot and its generation (M4 slice 0).
- `Region { domain, root_sub, sealed, escrow, grant_tree, range_grants }`
- `Subdivision { region, parent, children, kind: Registered | Fresh(LeaseIdx) | Default(Pid),
  returned }`; `returned` holds the clock positions at which reading and writing its storage last
  came back (below)
- `Footprint = Sub(id) | Range { obj, first, len, layout_ver } | Union(..) | SharedStorage { storage,
  manager } | StorageRange { storage, first, len, manager }`; the last two cover cells of one storage
  (`Coverage::SharedCells`), and so does a union of them
- `Lease { kind: Exclusive | ReadOnly | Alloc { dest, delegable, quota, fresh_sub }, footprint,
  principal, issuer, lifetime, state, grant_class: Ordinary | TransactionLocal(age),
  ledger links, wait_queue }`
- `SharedRef { region, RW | RO }`, `TransferUnit { region }`,
  `Endpoint { state, recipient_domain, unit, disposition }`

**Subdivisions.** A fresh-storage footprint is one subdivision per allocation lease. Allocating
under the lease writes its id into H1, so the footprint grows only by fresh allocation. It is
parented under the issuing lease's subdivision at creation, so a return consolidates by ending
(ADR-018 C.4). A `Default` subdivision is a structured child's default allocation lease, created at
its first allocation (ADR-018 A9.1). It has no entry in the grant table, so a check that asks who
may touch an object's storage asks for it apart: the barrier by the walk over the subdivisions
(`live_fresh_holder`), a registration by `ordinary_lease_over`, and what concerns the whole region
by the count of the region's default leases (`default_lease_count`). Both kinds are bookkeeping of
the runtime. To a program an object that a lease allocated is a direct member of the root
subdivision from its allocation onward (§4.13.2), and the registration of a subregion asks
`AuthorityTables::is_direct_member`, which walks past them, and not for the root's tag. The new
subregion's tag then takes the place of the fresh one. The subdivision of a subregion that has been
unregistered is bookkeeping from then on, too: its members keep the tag and can be registered anew
(§4.13.5). It counts them, and its record goes with the last one that leaves. In a shared region the
registration then changes the state of the grants under each tag that an object leaves
(`members_leave`), since attempts have recorded their reads under it.

**An Array as an argument.** Another process may write it while a primitive runs: the borrower of a slot,
or anyone where it lies in a shared region. A registration, of a region's storage or of a shared
storage's slots, and `unionOf:` therefore read their Array once, through the barrier with the caller's
authority (`argument_elements` in `ownership.rs`), and check, register and retag from that copy, which
is rooted in `Interpreter::scratch` (ADR-018's amendment to B.3 and C.8).

**What a union is.** Its record names the ids of its parts, and the descriptor's `PARTS` holds their
descriptors, since the tables hold no objects. Whoever walks over the parts goes through `union_parts`, which
compares the two, and looks at each part once, however often it is named. The record also keeps the
registrations that the union is made of, through all unions within it, each once. The tables ask these
(`AuthorityTables::registrations`), so no question to them recurses or allocates; `lenders_of` finds
by them who has borrowed a registration in whatever union. Unions nest as deep as a
program makes them, those that are lent too (ADR-018's amendments to B.3 and G.3).

A union may name thousands, and whoever registers, lends or returns waits while a plan is checked under the
lock of the tables. So nothing there compares each part with each once a plan names more than 16: the
plan's own parts are swept, and what the issuer has borrowed and what else is lent in the region is looked up in
sorted lists (`first_overlap_swept`, `SortedParts`). A live grant's parts are one flat list, and the
range index finds each by its place (ADR-018's amendment on what a large union costs).

A change of a class's layout (§28.3; WS-LY3) changes no grant. A part over a named variable holds its slot number, so
`Coverage::trace` gives it the new one while that change visits the roots, and the range index follows
(`GrantTable::trace_translating`). A part whose variable is removed covers nothing; the grant stays and returns as
any other. Indexed slots are counted for themselves, so their numbers don't move.

**Registered ranges.** A range is registered by whoever has structural authority over its storage:
the owner of the region, the manager of a shared region, or the manager of a shared storage, for
whose slots the storage's control registers them (§4.14.1; ADR-018's amendment on the ranges of a
shared storage). It is refused while a live allocation lease covers the object, or a live borrow one
of the range's own slots; what is lent beside them is no obstacle (§4.13.3). A manager is a process
or, for what a turn has made, the actor in all its turns (§4.14.4). The descriptor of a registration
names what it covers in a slot that no program reads and no boundary asks for, so it crosses
everywhere, and `target` and `parts` answer from it only whoever may reach the footprint. The
registration's end empties the slot, so a kept descriptor holds nothing (ADR-018's amendment on what
a descriptor holds). A shared storage belongs to no region that could retire, so the records of its
footprints go when its manager has ended, and the retirement batch empties their descriptors, which
the session holds weakly for it, by manager (`mt_interp::storage_descriptors`). No registration
lives on in an image, and a restored session never issues the number of a saved footprint again.

**Another process's block.** A block reached through storage is checked at its activation, and only
where the process of its environment is another (`Interpreter::admit_foreign`, §6.8.11): refused
with `OwnershipError` when it lies in the storage of an allocation lease the process has returned or
its environment holds a mutable cell, with `CannotReturn` when its code contains a `^`; otherwise it
runs with the evaluating process's authority. What is made of a block — a safe callable, a future or
task, a fork, a callback — goes through `capture::resolve_plan`, which asks for the returned lease in the
same way (`Interpreter::in_returned_storage`).

**Regions.** A region is a logical ownership domain, never a root set (ADR-002 amendment):

- membership is the subdivision tag each object carries from allocation;
- region state is one table entry, so transfer and discard touch no object;
- liveness is ordinary reachability, so the collector reclaims unreachable members of a region
  or a sealed unit at any time;
- escrow publication validates only what the root reaches — its outgoing references, and that no
  block, `Context`, environment or exception which a settled child left there moves (§4.17.4) —, and explicit
  registrations are the one structure that keeps members alive.

## The authority tables and the tag budget

The tables hold regions, subdivisions and footprints by id in maps, each with a high-water mark
(ADR-018 A.7, M4.0). The ids of regions, footprints and transfer units have 64 bits, of which a
descriptor's slot holds 62, and none is given twice. What is kept for an id whose record has gone is
one bit, in pages that exist where a bit is set, so a session on an image that has given out many ids
starts with none of them (ADR-018 G.3).

- **Retired tags.** A tag below the mark without a record is retired. It belongs to no region and
  keeps one bit, the kind of its former owner, so retirement changes no verdict. A freed
  footprint keeps one validity bit.
- **The tag budget** counts the tags issued and the tag credits admissions hold. An image lineage
  holds at most 2³² − 3 tags at once.
- **Batches of reserved subdivision records** (ADR-021 E.4 f; ADR-002's amendment; WS-A11.5).
  Each worker's thread takes 64 tags at a time under one write lock. A structured child's default
  lease takes its record from its worker's batch without the lock. Such a record answers a lookup
  by tag as one of the map does, moves into the map before anything would change it, and ends and
  retires in its slot under the read lock. The budget counts the batches' unused tags as
  reserved, neither issued nor available.
- **The tag census** (ADR-022 J row 5; ADR-002's amendment; WS-A12.3). A retired tag awaits a
  census: every full collection after a session's first retirement batch notes each survivor's
  tag in a bitmap over the issued range. The tables free the retired tags it proves absent —
  their bits cleared, every authority cache flushed inside the collection's round — and issue them
  again before the mark grows, the mark coming down over the free tags at its top.
- **Batches and the census.** A batch's retired slots and unused tags return once the batch has
  left the tables; no tag inside a batch the tables hold is freed. The budget counts the tags
  returned (`reissued`) and the tags held below the mark, against which an admission's credit is
  checked.

## The access barrier

Each process carries an `AuthorityContext { home_domain, alloc_stack, leases, cache_rd[16],
cache_wr[16] }`. The two caches are per-operation tag sets: a hit means "this tag may be read" or
"may be written", which makes the fast path two loads and one compare.

**One access barrier per logical location** dispatches on the H1 tag:

| H1 tag | Access |
|---|---|
| value | reads allowed, writes rejected |
| runtime-protected | rejected outside trusted primitives |
| shared region | the versioned-cell protocol ([part 6](transactions.md)) |
| private region | tag-set probe (two loads, one compare), then direct access |

A miss refills the sets in one cold call and re-executes the bytecode. The slow path walks
subdivision → region → grant tree → the process's leases, and fails with `OwnershipError` before
touching contents. The barrier costs 2.2–2.4 % in dispatch-bound interpreter code (ADR-002
Evidence).

**Authority that comes back** (§3.4.1; ADR-019's amendment of slice WS-RA). The return of an
ordinary grant, the end of an allocation lease and an actor's acceptance of a unit record a position
of the global version clock on each subdivision they give back, before the authority is usable. The
slow path asks the access mode before it admits owner-only storage (`AccessMode::takes_authority`):
ordinary execution goes on without a look, and a transaction's attempt extends its view past the
position or retries ([part 6](transactions.md#what-needs-conflict-detection)). A hit asks nothing,
because no cache keeps a tag from before the event.
The return of an exclusive grant over cells of a `SharedStorage` releases them with a version above the
clock, which is what everybody else meets. The cells of an exclusive holder are `Granted` and carry
no version. So the return of what that holder lent on records its position in the holder's grant
(`Grant::returned`; ADR-018's amendment on sub-leases of a storage), and the access mode is asked
there as well (`AccessMode::takes_cells_back`).

**The state of the grants has versions** (`grant_versions`; ADR-019's amendment "Refusals and grants in
an attempt's view"). A `SharedStorage` and each subdivision have two locations in the session's
stripe table, one for reads and one for writes. Whoever changes which ordinary grants suspend an
access changes them: `install_grants` for storage that carries versions, `remove_grant` and
`end_default_shared` for all storage, the registration of a subregion in a shared region; a
transaction-local grant never. Over a shared region the event covers every subdivision beneath the
footprint. An attempt's shared accessors record the location with an admitted access
(`tm::Tx::admitted_under`). A refusal comes with the versions it rests on, taken under one lock with
the verdict (`verdict_with_ground`), and the barrier hands both to the access mode
(`AccessMode::refused_on`; [part 6](transactions.md#what-needs-conflict-detection)). Ordinary
execution takes neither.

**The caches** (ADR-021 E.4 a, c; WS-P1.2):

- The sets are direct-mapped, a tag's way `tag & 15`. Collisions are rare: the measuring build
  (`--features barrier-stats`, never shipped; each context remembering the last 8 tags of each way
  since its flush) counted them on at most 0.000 49 % of the probes over the suite, G.5's program,
  the stage-6 soak's selection and a browser session. The other misses are a tag's first use and
  its first use after a flush.
- The heap's header and slot accessors that a shared read crosses crates for are `#[inline]`
  (ADR-019 D.9 "Inlining"), so the barrier's and the bytecodes' code reads the heap without a
  call, as thin LTO would have it; since the administrator's decision D187 the release profile
  builds with thin LTO as well (ADR-027's amendment "Thin LTO measured again (D187)").
- A subdivision with a live range grant is decided per access. That decision reads the grant
  table's range index — the range parts of the live grants per target identity hash, ordered by
  first slot, apart from a region's subtree grants — and finds the grants over the slots it
  touches in O(log n) (ADR-022 J row 4; WS-A12.2; measured by `family_costs`' `parks`). The
  grants over cells of a `SharedStorage` lie in the same index, by the storage's hash.

**A shared storage is lent whole or in parts** (§4.14.1; ADR-018 B.5 and its amendment on the loans of a
part). Whether an access has to ask the grant tables stands in the storage itself, and
`AuthorityTables::mark_cells` and `unmark_cells` keep it so in the locked step that installs or removes a
grant: a loan of the whole marks the `STATE` word, a loan of a part its cells' orecs and one bit of `STATE`.
An access to a cell that carries no mark takes no lock ([part 6](transactions.md#shared-locations)). The
verdict is the cell's (`SharedCell`): only the grants that cover it count, so the holder of one part
is a stranger to the others.

## What primitives may read and write

- **Arguments through the barrier.** A primitive reads a caller-supplied object through the
  barrier too. The argument Arrays that `perform:withArguments:`, both `valueWithArguments:`,
  `fromFields:` and an actor send spread are read with the process's authority
  (`primitives::read_arguments`), so a retained alias cannot launder contents through a trusted
  read (ADR-002 notes, ADR-017 review fixes).
- **Application storage.** More generally, a primitive that receives application storage, as its
  receiver, as an argument or through them, authorizes each read and write under the calling
  process's authority before its first effect. The trusted accessors serve runtime-protected
  objects and completed values, and storage that is fresh or already authorized. The host has no
  authority context, so a host primitive authorizes what the host will read (ADR-002, WS-K1).
- **No safepoint between the question and the access** (ADR-018's amendment "what a verdict rests on once the
  lock is released"). A loan over a shared region appears in a stop of the world, so a verdict on an object
  there holds until the next point at which the worker may stop. A primitive that allocates in between asks
  again for the object read anew (`local_grants::resolve_again`). Builds with debug assertions check that. The
  heap handle lists what has been admitted since that point (`Heap::note_admitted`), and a trusted access to a
  shared object that is not on the list panics (`barrier::check_admitted`).
- **Trusted reads in one locate** (WS-PF6; round PF's C1). `read_slot_trusted`,
  `read_shared_slot_trusted`, `read_byte_trusted`, `read_word_trusted` and `bytes_trusted` check
  the format and the bounds and load over one locate of the object (`SharedHeap::slot_checked` and
  its kin; [part 5](heap-and-collector.md#semispaces-handles-and-the-store-site)); they are trusted
  because their callers read the runtime's own structures — methods, classes, dictionaries,
  contexts — or what the barrier already admitted, so the checks guard against a forged shape and
  never against authority. The barrier's reads (`read_slot` and its kin) keep their separate checks
  and tag dispatch. The JIT's templates that mirror the trusted reads — a method's literals, the
  outer contexts' walk and a materialised frame's temporaries (`checked_object`, arm64 and x86-64)
  — test the same predicate inline, the physical length included, and miss to the interpreter on an
  object with an overflow length, which the interpreter's read admits.
- **`basicResize:`** (§4.13.4; D205) shrinks by marking the object (H0's RESIZED, its logical length
  in its dropped tail, [part 2](object-header.md#the-two-header-words)), the dropped slots `nil` or
  zero; a growth back within the physical size is performed in place, a growth beyond it fails into
  the body. It is the owner's alone (the review RV-PF6): region 0's objects and a shared region's,
  which every process may write, lent and sealed storage, tag 0 and a closure (slice WS-K40's rule)
  refuse it before any effect, and it is forbidden in an attempt. Every indexed-size read of a
  program's object goes through `Interpreter::logical_len` — the arguments `valueWithArguments:`
  and `perform:withArguments:` spread, the barrier's bulk byte read and the host's byte arguments
  among them —; the slot checks above and the JIT's bound the physical length, as before.
- **Positive identity.** What a trusted primitive reads or writes *through* — a class's method
  dictionary, a control's registrations, a closure's block and outer context, a handle's record
  index — it takes by positive identity, never by class, shape or length. Any method may name any
  primitive (WS-K33, WS-K34; §28.3). Since the protected classes (next section) no program makes an
  instance of such a class either, so this is the second line. `crates/manytalk/tests/forged_receivers.rs`
  holds it: a debug build gives its tests the instances that a program can't make.

What counts as positive identity:

- a behavior, only when the class table records it (`Interpreter::is_recorded_behavior`);
- compiled code, contexts and the runtime's capabilities (controls, shared regions, lease, task,
  cancellation, transfer-receiver, scope, shared-reference and actor handles, actor messages, child
  authorities, safe callables) and its `Process` objects, only when runtime-protected, as only the
  runtime's constructors allocate them;
- a descriptor — of a region, a footprint, a transfer unit or a transfer result — only when
  read-only, as its constructor leaves it (WS-RG): no program can complete an instance of these
  identity classes, which `basicNew` answers writable;
- an `OwnedRegion`, which is its owner's own object, by the `RegionControl` it holds and that
  control's own descriptor (`Interpreter::owned_region_parts`; WS-RG);
- a failure description, only as the encoder completed it.

**A region's control follows its owner** (§4.17.5; ADR-011's amendment). There is one `RegionControl` for a region, in runtime storage, and the
tables say at each use who owns the region. So a transfer changes nothing in it, and what a previous owner has kept is refused. The
new owner gets an `OwnedRegion` of its own by `Interpreter::region_handle`, in four ways:

- `OwnedRegion containing:` by the object's tag (`AuthorityTables::owned_region_containing`);
- `TransferReceiver >> region` by the descriptor that the claim has written into the receiver, for its domain;
- `Array >> regionAt:` by the identity of the answer of `parallelCollectTransfer:`, which a weak table has with the
  numbers of its regions (`mt-interp`'s `handed_off.rs`): no store changes them, and a copy has none;
- `RegionControl >> unit` answers the `TransferUnit` object that the region's record keeps while it is sealed.

None of them reads an object, so nothing that is lent suspends them.

## Allocation under a selected region

`allocateDuring:` selects a region's control for the process (`AllocationDomain`; §4.12.2;
[ADR-018](../../maintain/adr/ADR-018-m4-structured-execution-runtime-interfaces.md) A.7, C.2). A selection is a
binding, not an authority that lasts: the block may seal the region, hand it over or lend it, and a
region already sealed may be selected.

- **One place decides** (`Interpreter::selected_target`, `mt-interp`'s `allocation.rs`): every
  allocation the program makes asks it, with one look at the authority tables, and it refuses
  before the allocation — `RegionSealed` while a transfer unit seals the region, `OwnershipError`
  once the region is not the process's (in escrow, transferred, retired), `AccessSuspended` while a
  borrow of the whole region excludes the process. The selection stays in force. With nothing
  selected nothing is asked.
- **A lent region.** The region's record counts the live grants over the whole region
  (`Region::lent_whole`), kept where a grant is installed and removed, so the one look tells whether
  there is a grant to ask about. Only then `AuthorityTables::growth_verdict` decides, as for a write
  of the region as a whole: an exclusive borrow excludes everybody but its innermost holder, a
  read-only one everybody. That holds for a shared region too, whoever lent it. Another
  transaction's grant alone makes the allocation wait like an access (§4.16.6; `allocation_waits`), and so does
  an ordinary one over a shared region inside `SharedRegion awaitAccessDuring:` (§4.14.5; `growth_awaited`).
  Inside an attempt the answer is placed in the view, refused or not, so that no transaction is
  established whose objects joined a region that is lent.
  Borrows of ranges and subregions exclude no allocation.
- **Who asks.** `basicNew` and `basicNew:` (`instance_target`), `shallowCopy` (`copy_target`), the
  Arrays primitives answer (`new_array`, `new_array_to_fill`), the string builder's growth
  (`alloc_tag`) and a structured operation for its children's default domain (`children_default`),
  before one is accepted. Compiled code has no allocation of its own, and `--low-latency`'s local
  route and Level 0 leave an allocation under a selection to these primitives.
- **A copy asks twice** (§28.2; `shallow_copy`): before it reads a field, and again once it has read and validated all of them,
  since a shared region may be lent meanwhile. What it has allocated is no object of the region before the second answer. If it
  waits for a grant, it begins again, and `Process::copying` says what is behind it: the first answer, or the filled
  storage.
- **Where the objects lie** is noted with each allocation into an owned region (`Interpreter::note_allocation`,
  `mt_heap::Stretches`), for the transfer that asks for all of them
  ([the members of a transfer unit](#the-quiescence-handshake)).
- **What never enters a selected region, shared region or lease** (§4.14.5 "Execution-bound
  objects"): blocks with their variables, contexts, what reports a future's outcome or a failure,
  and exceptions, whoever makes or copies them. They go to the working domain (`runtime_tag`), the
  domain the process has with nothing selected. Under a selection `basicNew` therefore asks first
  whether the class is an exception's (`instance_target`). A value's construction storage goes into
  an owned region while it accepts, and to the working domain otherwise.
- **The refusal is signalled at the send** (`Interpreter::primitive_error`), not by the primitive's
  method body: a body that builds its message allocates under the same selection.
- **Before an operation is accepted** the same question is asked twice more: for the destination of
  a plan's allocation request, whose holder is not running yet (`growth_excluded`,
  `BorrowConflict`, §4.21.6), and by a transfer collection for the place of its result
  ([part 4](processes-and-scheduler.md#parallel-collections-and-reductions)).
- **The restore** (`privateRestore:`) takes a region back without asking for its state, since each
  allocation asks.
- **Handlers run under the selection.** A handler runs on the signaller's stack before the selection
  is left, so one that reports a failure of a program's code makes the report with
  `AllocationDomain reporting:`, around the report alone: the test runners and the tool session do,
  and a class definition that its `initialize` abandoned. The block runs once, under the selection
  while that admits allocations (`allocationDomainAdmits`, which asks `selected_target`), since the
  program's own `printOn:` and `messageText` run in it, and in the working domain only where the
  selection refuses them. That is the default domain, but for a child that allocates in a shared region by default, whose
  own region it is (`AllocationDomain workingDuring:`). A structured operation's plan is made there too.

## Returning a lease

A lease ends at its holder's settlement, or before by the holder's explicit `return` (`leaseReturn`;
§4.16.1; ADR-018 B.6). The return waits for the leases issued beneath it, then ends the grant and
frees the record; a second one is a no-op. Three explicit returns are refused before effect:

- **any inside a transaction** (`TransactionEffectError`), by the effect gate, before the primitive
  looks at the handle: the holder's transaction relies on its ordinary grant, and a transaction-local
  one ends at its member's establishment
  ([ADR-020](../../maintain/adr/ADR-020-m6-closed-child-transactions-runtime-interfaces.md) H.7);
- **a default allocation lease's** (`OwnershipError`): its fresh storage is the holder's working heap
  (§4.21.9). `AllocationDomain defaultLease` answers a handle of it, or signals `OwnershipError` for a
  process that has none;
- **an explicit allocation lease's while its holder runs on it** (`OwnershipError`; §4.21.9):
  `allocation_lease_in_use` reads the holder's activations, at such a return alone, for an
  `allocateDuring:` of the lease that has not ended, a block in its fresh storage being evaluated, and
  an exception in it being signalled or handled. The holder's own blocks lie in its default domain, so
  the last two are a settled descendant's.

Signalling an exception that lies in storage the process writes under a lease leaves the signalling
`Context` out of it (`signalContext` is nil), since no context enters another owner's graph.

## Protected classes

§28.2: of a protected runtime object no reflection makes a copy, none stores into it, and its class has no raw
instantiation. `mt_interp::protected` lists the classes, and the heap's class table has the rule for each class
(`RawRule`, two bits of a record's `meta` word). `ClassTable::define` and `set` give a class the rule of its
superclass, and nothing loosens one, so a class that a program defines below `Future` is protected from its
first moment. The session sets the rules when it begins; an image says nothing about them.

- **Who asks.** The eight raw operations, `RAW_DOORS`: `basicNew`, `basicNewSize`, `valueFromFields`, `shallowCopy`, `instVarAtPut`,
  `instVarNamedPut`, `basicAtPut` and `namedSlotsReplace`, each with `refuse_raw` before anything else. Before the
  destination, since a copy and a new object could wait there for a loan (§4.14.5); before the tag, which would say
  `OwnershipError`. The answer is `ProtectedObjectError`, whoever asks. The runtime makes its own objects through the
  allocator, which asks nothing. `exceptionSignal`, which writes into its receiver, fails for a protected one.
- **A new primitive is asked by itself.** Any method may name any primitive, so `crates/manytalk/tests/every_primitive.rs` sends every
  one of the registry to each kind of protected object, and with each as an argument, and compares it before and after.
- **Two rules.** `Protected` for these classes; `NoRawInstance` for the value classes whose instances the runtime alone
  completes, `SmallInteger`, `Float`, `Character` and those of `nil`, `true` and `false`. The other value classes have
  `basicNew` as the first step of their construction (§1.3), `String`, `Symbol` and `LargeInteger` among them.
- **The same list decides** whose layout never changes (`refuse_kind`, §28.3).
- **Not on it:** what holds a handle and is none itself, such as `SharedQueue`, `DynamicBinding` or `ActorCreation`, and the
  runtime's reports, such as `Outcome`. A copy of one has what the fields have, and no more.
- **What a copy is** of everything else (§28.2): a completed value is its own, and so is a stand-in; an identity object has a new one, which its
  process can write, also where the original is read-only and has the tag of a completed value. So `shallowCopy` asks for the value, not for the tag.
- **In the corpus** `Object >> basicIsProtected` asks for it. `deepCopy` refuses a protected receiver, as `copy` does, and keeps
  one that its walk reaches (`deepCopiesBySnapshot`).

## Closures and method installation

The rule takes a closure's block and its environment each as the runtime's. What binds them as the
pair the closure was made over is that **a closure's slots are written by the runtime alone**
(WS-K40; §6.8.1, §6.8.4):

- `createBlock` fills them.
- No reflection copies a `BlockClosure` or stores into it ("Protected classes"), and `basicAt:` doesn't show its environment
  (§28.1; `OwnershipError`). The string builder and `exceptionSignal` fail into their methods
  (`Interpreter::is_closure`). A closure is its creator's own object, and the barrier alone
  admits those stores.
- No receiver-variable store reaches a closure, without a check per store, because **a method is
  installed only in the class it was compiled for or a subclass of it** (D141; §28.3, active
  storage safety). `behaviorInstallMethod`, which every install path reaches, refuses another with
  `InvalidArgument`.

Every method a receiver runs, a super send's too, was therefore compiled for an ancestor of its
class; the verifier bounds its receiver-variable indices by that class's instance variables; and
`BlockClosure`, `IdentityObject` and `Object` declare none. The rule keeps a closure's copy, given
another context of its own process, from writing that context's argument slots (which
no context's message does, §28.1) and from returning from a live activation it was never given a
block of. No layout changed: ADR-005's closure keeps its three slots. A new writer of program
objects, and a new install path, keeps the rule.

## The rule for future writers

A trusted writer refuses an object of tag 1, and an object of tag 0 unless the lowering is
building it. So nothing writes a compiled method or block, its inner objects, a Symbol or a
read-only literal once the method exists for anyone else (ADR-033 G.4, H.3; WS-FC1).

- The frozen code region (`--gc-frozen-code on`;
  [part 5](heap-and-collector.md#the-frozen-code-region)) rests on this rule: it has no store
  barrier, and a store into it would leave a slot outside its outward list.
- **One writer is excepted** (ADR-033 G.4's amendment; WS-LY2): `WorldStop::patch_region` gives code whose
  class has changed its layout its new bytecodes, in a world stop, and puts the slot into the
  outward list itself.
- Every new writer keeps the rule: a primitive, the in-image compiler's install (which writes the
  method dictionary, never the method), M10's `become:` and save, the JIT's compiled stores.
- The region verifier's write guard (`frozen-verify`) fails a writer that breaks it; it is a gate
  of `scripts/check.sh` and of the release gate (WS-FC4).

## The quiescence handshake

Suspending authority through retained aliases (§4.15.6) uses a **quiescence handshake**:

1. the grant is marked pending;
2. every worker executing an affected principal flushes its authority cache at its next
   safepoint;
3. the grant becomes active.

The same handshake serves transfer acceptance, registration, sealing and GC. Boundary validation
(§7) runs under the acceptance lock and the handshake, so mutation cannot invalidate it.

**The members of a transfer unit** (`mt_interp::unit_members`, `mt_interp::unit_region`; §4.17.4, ADR-011's two amendments). A
unit goes to another owner only if every object that somebody still holds may go along, whether or not the root leads there.
Where the owner ends with the transfer, nobody else can hold one, and the walk from the root decides. Where it goes on, the
objects that lie in the region are judged first, all of them and without asking who holds them: if each may go, the unit
goes, and nothing is left out. Where they lie is noted at their allocation (`mt_heap::Stretches`), as long as the owner alone
has allocated there and no collection has come. The units of one message are judged together, and a reference from one into another is
an internal one (`boundary::Units`). Otherwise a second walk looks through what the owner holds itself: its stack, its
bindings, the state of its actor. What neither finds is left out, and nothing yields it any longer:
weak references, registered footprints and the variables of activations that have ended are cleared. Both walks go in
steps, between which they answer a stop. A region remembers whether an earlier owner may have kept a reference
(`Region::held_outside`). Then, if something lies there that may not go along, the world stops and everybody is asked what he
holds (`unit_members::everybody`, `mt_heap::Held`): every process, in a transaction by its state at the entry, and every actor.
The same happens where a weak reference leaves open whether its object is held, if need be through shared storage too. No collection
decides, for the collector follows more than what somebody holds. What is cleared in the unit is cleared everywhere (§28.4), and the
region's stretches are noted anew from what is still held, so that what was left behind is looked at once. A region that its
owner has received is gone through as well if something is left behind, until everybody has been asked and nobody else can get at
anything there. An open transaction that has read
an object that is left out runs again. After a collection, one walk through the heap finds the objects of all sealed regions
again.

**Results of a parallel collection.** The runtime writes them into the result Array itself, past the barrier's check
of a store. So the engine judges each one first by what the Array is: for the invoker; for the lease's destination as well,
where the Array is fresh storage of a lease; and for repeated sharing, where it lies in a shared region
(`validate_shared_result`; §4.21.2, §11.6).

**Stand-ins at a boundary** (ADR-T01 D.1, the decision T10). The boundary engine
(`mt_authority::boundary`) reads a reference's H0 once: a stand-in, an object with `REMOTE`
([part 2](object-header.md#formats)), passes for every recipient and stops the walk, before the
class rules and whatever its class, as a protocol object such as an `ActorReference` does. Its
body is an OID and a timeline, immutable bytes that grant nothing.

## Transaction-local grants

Inside a transaction (M6; ADR-020 H.2, H.5, H.7, I; WS-A10.2), a plan admitted inside an attempt
grants with the same compound acceptance, but its borrows and allocation leases are
*transaction-local*:

- **Class and holders.** They are of class `TransactionLocal(age)`, the transaction's, held by
  the invocations (`Holder::Invocation`), each per-position grant knowing its position. A
  member's default allocation lease excludes transaction-locally too, without a lease record.
- **Exclusion.** Such a grant excludes for real: the holder and its delegates are admitted,
  another execution of the same transaction meets `OwnershipError`, and an external one that only
  it refuses waits for its return and revalidates (§4.16.6).
- **Return.** The family's owner returns the grants: a member's at its establishment, after the
  merge or the discard; the operation's at its end; an abandoned operation's once every member
  has stopped. They never return at a re-execution, and no lease, theirs or an ordinary one, is
  returned explicitly inside a transaction (§4.16.1).
- **Inspection.** Ordinary inspection never shows them; `RuntimeDiagnostics leases` answers
  `#transactionLocal` with the transaction, and `RuntimeDiagnostics leasesIssued` counts them with the
  other leases that the running process has issued as the owner (`leases_issued`, from the issuer that
  each lease record keeps).

## The memory model

Ownership pays for the memory model (ADR-015). Owned and actor-owned storage, completed values
and sealed bindings are accessed with plain loads and stores (relaxed single-word atomics, no
fence, no log), because another process is refused before it touches the contents (§4.2). Only
shared cells use sequentially consistent operations (§3.3–3.4).

Privacy belongs to the logical process, not the thread. A process, its authority or an actor turn
moves between workers only through a synchronizing hand-over, each a release on one side and an
acquire on the other, once per hand-over:

- the scheduler's queue;
- a handshake round;
- borrow and lease acceptance and settlement;
- escrow publication and claim;
- the mailbox;
- the code-modification boundary.

## Attempt modes

Transactions and Level 0 add their logging, validation and guards only inside an attempt, by
mode-specialised dispatch instead of a test per access (ADR-015 §4, as amended by ADR-019,
ADR-022 and ADR-028). `Interpreter::run_for` picks a process's mode once per quantum, and every
function a step reaches — the barrier's slot, byte and word accesses, the send, a primitive's
instantiation — is compiled once per mode.

| Mode | What runs in it |
|---|---|
| `Plain` | ordinary execution |
| `InAttempt` | a transaction's attempt (M5; ADR-019 C.1) |
| `Level0` | the continuation in a session under `--level0` (M8.0; [part 8](level0.md)) |
| `Speculative` | a helper running a speculative attempt (M8.0) |
| `Level0Chain` | a process with an open chain under `--level0=broad` (M9.0; ADR-028 B.5; WS-L2.1) |
| `PlainLowLatency` | ordinary execution under `--low-latency`, `Plain`'s on twin (ADR-037 F.3; D195; WS-Y2) |
| `InRule` of either | the rule of a write-once binding outside a transaction: that mode with the effect gate's refusals (§4.9.5; [part 7](syntax-sources-image.md#initialization-rules)) |

- **Guarded access.** The barrier's `dispatch` tests the access mode's constant
  `AccessMode::GUARDED` first. It is false for `Plain` and `InAttempt`, whose instantiations the
  compiler compiles without the guarded branch, and true for the `Speculative` mode's access
  (WS-L1.1). That access reaches only what any process reads plainly — completed values, read-only
  identity objects, sealed bindings (ADR-015 §1) — and the attempt's own allocations, tracking
  nothing.
- **The chain's mode** (`Mode::CHAIN`) is the one `run_level0` dispatches to. Its access is the
  transactions' `AttemptAccess` over the chain's record: an owned store logged and a shared one
  buffered ([part 8](level0.md)).
- **Owned reads** (ADR-T01 F row H14; ADR-019 C.12 as amended). Before the load
  of every read its dispatch admits as owned — `read_slot`, `read_byte`, `read_word`,
  `read_bytes`, and a whole-object read `resolve_object_in` admits on either path — the barrier
  tells the mode, `AccessMode::read_owned` with the object's tag, and a refusal is the read's
  fault. `Plain`'s hook is the trait's empty default, inlined away, and so is the speculative
  mode's; an attempt's mode records the object while its code has asked for its owned reads
  ([part 6](transactions.md#private-storage-and-the-attempts-chunks)). A primitive that reads an
  object it authorized a write of says so (`read_owned_trusted`).
- **Bulk owned writes** (ADR-T01 F row H11; ADR-019 C.2).
  `write_owned_bytes_trusted` writes a range of a byte object's bytes for `byteBufferReplaceFrom`:
  it tells the mode of every 64-bit unit the range touches before the first store, so that a unit
  the mode refuses leaves the object as it was and an attempt logs each unit of an object older
  than it once, the entry a byte store makes; then it writes each unit by one read-modify-write of
  its word.
- **The store's form** (ADR-037 F.3; D195 (3); WS-Y2). The barrier's owned stores and the trusted
  stores take the store site's post-write half in a form named by a type
  ([part 5](heap-and-collector.md#semispaces-handles-and-the-store-site)): `write_slot`,
  `write_binding`, `write_slot_trusted`, `write_owned_slot_trusted` and
  `write_bookkeeping_slot_trusted` keep their names in `ByFlag`'s form, which tests the switch
  `--low-latency` — the runtime's stores and the primitives' off the hot loops —, and each has an
  `_as::<…, F>` twin through which the interpreter stores in its mode's form (`Mode::Store`):
  `Unengaged` in every mode but `PlainLowLatency`, whose `Engaged` tests the escape predicate with
  no test of the switch. The access mode is the same `Plain` in both twins; only the store's form
  differs.
  `write_slot_resolving` has its `_as` twin too: the primitives that store on hot loops
  (`basicAt:put:`, `instVarAt:put:`, the string builder's) store in their mode's form, and the
  on twin calls their `::<PlainLowLatency>` instantiation from the registry's second table
  (`entry_low_latency`; ADR-030 J.4 (a)), so that neither twin tests the switch there.
- **The crossing's escape** (ADR-037 C.4; slice WS-Y3). The boundary engine's validations
  (`validate`, `validate_store_into`, `validate_result`, `validate_structured`, `validate_shared_result`) escape their root
  first under `--low-latency` (`SharedHeap::local_escape`): what crosses into another domain is
  global before any check reads it — an immediate or a global root in O(1), a local root by the
  walk over its local closure (rule 0's completed value included: a completed value with
  referents walks them, the review RV-Y3's F7) —, and `objectId` escapes the object it names in
  the world's table.
