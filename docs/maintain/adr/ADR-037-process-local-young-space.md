# ADR-037: A process-local young space: ADR-030's level one revisited on today's heap — one local space per allocation domain, an escape test at the store site, escapes in place, non-moving local collections, every global stop taking the local spaces

Status: **Accepted** by the administrator's decision D193 (2026-12-15), conditional on its item (7):
built once the holds' last rows advise nothing against it (K.5, K.6). **Built** on the
administrator's decision D195 (2026-12-16), which met (7) by judgment and builds it in every
executor at no cost without its switch: slice WS-Y1 audited the hot primitives (B.2), slice WS-Y2
built the switch and the store's post-write half (F.3 as built; "Implementation notes of slice
WS-Y2"), slices WS-Y3 and WS-Y3b the space, its domains and collections, slice WS-Y4 its remaining
parts — compaction and the re-form with space 3, the stack's low-water mark, the System view's
counters ("Implementation notes of slice WS-Y4") — and slice WS-Y5 the x86-64 store test; Level 0
with the switch stays refused (J.6 as read by WS-Y4). Slice WS-Y6's holds read the off form within
1 % of main in every executor, the administrator's merge condition D196 (K.7), and it merged
with its on form's costs as follow-ups (D197), which slice WS-Y7 took — the on twin's primitive
call, the allocation's fast path, an actor's turn ("Implementation notes of slice WS-Y7", K.8).
Drafted on D191 ("Yes, please start M3."). Written by slice WS-Y0, round GC0's design round;
documents only, no code changed. Phase 1 wrote the design's outline and the prototype's plan (J);
phase 2 (the same day) built the prototype on the measuring branch ws-y0-proto, which never
merges, and filled K with its readings and a recommendation.
Date: 2026-12-15
Spec: §1.3, §2.2, §3.3, §4.10, §6.8, §6.9, §7, §15, §16.7, §17, §22 to §26, §27.6.8, §28.3, §28.5,
§29, §29.1, §34.4. ADR-002, -005, -011 (WS-K91's amendment), -015, -018, -019, -020, -022, -023,
-028, -030 (D), -030A, -031 (the notes of WS-GC1 to WS-GC3, on their branches), -032 (E.10), -033
(B, G), -034, -036 (B.1, B.2, B.5, B.7); the administrator's decisions D84, D93, D101, D135, D189,
D190, D191, D192, D193.

## Context

**The administrator's words.** D191 (2026-12-15, about 10:02): "Yes, please start M3." On the
escape test (2026-12-14): "In doubt (and the compiler should know) we just don't touch these
objects and leave it to the stop-the-world collector." D189's hypothesis, which WS-GC3 read: "The
combination of measures will also lead to a reduced global live pool that tends to collect
faster." D93 (2026-11-11): "Yes, a shorter stop is acceptable in place of no stop at all."

**What round GC0 measured** (ADR-031's notes of WS-GC1, WS-GC2 and WS-GC3, on their branches;
untimed census and simulation; M3 is WS-GC3's variant P: every allocation of a step under the
domain's own tags outside attempts, an attempt's entry freezing the domain, the live bound of
ADR-030 D.4, a budget of 1 MiB):

| Workload | Today | M3 | Local collections | Longest local pause |
|---|---|---|---|---|
| The administrator's recorded sequence (6 601 MCP calls), default heap: global stops inside requests a thousand | 33.4 | 0.15 (with M0 and M1: 0) | 0.65 a request | 0.09 ms |
| The same with 1 GB live | 0.24 | 0 | as above | as above |
| Big evaluations at 1 GB: global stops a big evaluation; hiccups over 50 ms | 0.31; 31 % | 0; none | 377 a big evaluation (30 ms) | 5.2 ms |
| A session building its own data (76 M words live): stops inside requests a thousand | 250 | 13 | about 8 a request | 0.36 ms |
| The image suite, reference executor: threshold stops (their ms); requested stops | 97 (52); 154 | 4 (2.4); 154 | 1 560 (74 ms of CPU) | 1.0 ms |

Its costs: an MCP request makes about 8 600 tested stores (1.4 µs at 0.16 ns), 72 escaping stores
and 1 400 promoted words (the largest walk 8 194 words); the suite 30.8 M tested stores (4.9 ms),
185 000 escaping stores, 4.4 M promoted words and 4 113 freezes at an attempt's entry; a big
evaluation promoted 4.5 M words (its elements stored into its frozen result) and froze 1.8 M. Of
the 1 MiB variants, ADR-030 D.1's site list leaves 12 % of an MCP session's words global, routing
every site 1.2 %. **The global live pool does not shrink**: at today's real stops the words local
at that moment are 0.3 % of those copied (p50) in the recorded sequence and 0.1 % in the suite and
the data-building session, since what requests keep escapes by construction; a big evaluation's
in-flight data is frozen by the live bound before any global stop. So M3 makes global stops
rarer, not shorter: a stop stays the live set's copy, 0.5 to 0.8 ms at the default heap and 25 to
55 ms with 0.6 to 1 GB live. WS-GC3's model copied (survivors and promotions at 2.6 ns a word) and
assumed a local collection's fixed cost of 20 µs; it named six points a prototype must settle
first, four of which are this record's questions (E).

**What changed since ADR-030 D was written and parked** (D84, D93). The collector is ADR-032's
parallel stop-the-world copy with E's heap rule and, since D189, E.10's idle trigger; ADR-034
compacts in place under a ceiling; every store of an oop slot passes one store site, shipped as a
no-op and checked by the bypass test (ADR-033 B, D101); the image's code and completed values lie
in the frozen code region, which nothing stores into (ADR-033 G, D135); the JIT emits every
reference store through `emit_ref_store` (ADR-036 B.5) and holds no oop in a register across a GC
point (B.2); the MCP endpoint waits for events (WS-K89), `ifNil:` and its kin are inlined (WS-K90),
a safe callable over immutable bindings shares one environment (WS-K91, ADR-011's amendment) and
the idle trigger collects in quiet gaps (WS-K92). Zoning's stages I and T are not built (D135).

**What this record is.** ADR-030's level one, alone, on today's heap: its unit (A), its
allocation route (B), its escape test (C), its collection (D), the four questions of D191 (E),
its cost (F), what escapes (G), its interactions (H), the honest expectation (I), the prototype
(J) and, after it, the readings (K). Level two, a concurrent global collector, stays parked (D93);
I.3 says what level one leaves to it.

## Decision

### A. The unit, its budget, its memory

**A.1 The unit: the allocation domain** — a process, or an actor across its turns (ADR-030 D.1;
D84's answer "Process or actor"; WS-GC3's domains). Not a worker: processes migrate between
workers and a worker runs many processes in quanta (ADR-015 H1). Per process alone would end an
actor's space with each turn, so that the state a turn leaves in its actor escapes at every turn;
per domain keeps it local across turns, the actor's record among the domain's roots. A process's
domain ends with it; an actor's lives with the actor.

**A.2 The budget**: the words a domain allocates locally between two of its local collections: 1 MiB
by default, set by `--gc-local-budget` (D193 (1)). WS-GC3's grid: local collections a request in the
recorded sequence 2.6 at 256 KiB, 0.66 at 1 MiB, 0.16 at 4 MiB; in the reference suite 6 730 (288 ms
of CPU), 1 560 (74 ms), 308 (15 ms). A domain's chunks grow lazily — the first 32 KiB, doubling to
the budget, as a worker's TLABs grow today (`next_chunk_words`) — so a short process holds little.
**The live bound** stays ADR-030 D.4's four budgets (D.3).

**A.3 Memory.** A domain holds its free lines (at most a budget), its survivors and its escaped
objects, at most the live bound before it freezes (D.3). An MCP session holds about ten domains,
seven of them actors (WS-GC3): about 10 MiB at 1 MiB, 40 MiB at 4 MiB; the global semispace's
mean falls from 11 to 3 MiB. The local spaces count in the ceiling, `--heap-limit` and
`--heap-fixed` (*as built by slice WS-Y3b*, the review RV-Y3's F1: space 3's carved words and the
active space's top stay within the allocation bound together, both carved under the chunk table's
lock, a local carve past it refused into the global route). A parked domain keeps its space until it
next runs or the next global stop takes it (E.3).

**A.4 Where it lies: a fourth space.** The local spaces are chunks of one space of their own at
`base + 3·SPACE_STRIDE`: `locate`'s mask already decodes four spaces (the semispaces 0 and 1, the
frozen region 2, an empty 3; ADR-033 G.2). The space has a chunk table of its own — a chunk's
owner (a domain) and its kind: **L** (plain local), **LX** (holding an escaped object) or **F**
(frozen: global in place) —, per chunk a mark bitmap and an escaped bitmap (a bit per two words)
and a line map (128-byte lines, ADR-030 I.2). *Not taken*: ADR-030 I's level-one chunks inside the
semispaces, where the value's half of the test needs a kind table's load and local recycling mixes
with the global carve and the chunk table's append-only order. The space closes ADR-033 A.2's
numbering for zones, which are not built (D135); the count-up's scratch heap stays at
`base + 4·SPACE_STRIDE`.
*As built (slice WS-Y3)*: the space is reserved for 1 024 domains at the footprint bound (eight
budgets each; build notes 1) under `--low-latency` alone, its tables carved beside it in step; a
domain that finds it carved out asks a global stop, which empties it (E.3 (a)), and allocates
global if it is still full after it — the reservation's exhaustion is a global stop, never a
failure.

### B. Allocation: which sites go local (question 2)

**B.1 The route: global unless the site says local** (the administrator's "in doubt … leave it to
the stop-the-world collector"; ADR-030 D.1). An allocation goes local only when the domain's own
process makes it under its home or default-lease tag (`alloc_stack` empty), outside an attempt
(ADR-030 M.1), for no explicit lease or region, at an audited site, and below a size (8 KiB, a
judgement: a larger object goes global, so a hole never has to fit it). *Amended by slice WS-Y1
(its review's item 5)*: the format and the class are route conditions too, decided on the
request, whatever site makes it — a weak format and an `Ephemeron` go global (`basicNew` builds
every ephemeron, `shallowCopy` keeps a weak receiver's format, and D.2 has no weak pass), and so
do the classes B.3 keeps global (`Symbol`, `CompiledMethod`, `CompiledBlock`, `SafeCallable`;
the prototype's exclusions). A Symbol would escape at once in any case: `intern` stores it into
the symbol table, a global holder, through the store site (`rt_set_bookkeeping_slot`). *Amended
by slice WS-Y3b*: a frame's `Context` under the runtime tag goes local whatever the request's
runtime flag (`materialise` asks without it, and WS-Y3's route kept the suite's 67 M words of
materialised Contexts global, so each store of a local object into a captured temporary escaped
it); the route's other conditions stay — a materialisation for a process other than the one
attached on the worker, inside an attempt or as an `outside_attempt` request goes global. *Amended
in 0.10.0*: a default lease that descends from a lease with a quota (`DefaultLease.quota`) goes
global too. The global path charges the quota (ADR-018 A9.3, C.6) and the local one never did, so
that a child allocated past its ancestor's quota (§27.6.3). A local object needs no charge later: an
escape marks it in place and a collection moves it, neither allocates it again.

**B.2 The sites.** ADR-030 D.1's list — `basicNew`, `basicNew:`, a `BlockClosure`, the `Context`
of a frame, the number boxes, `PushConsArray` and the value constructors — and the primitives the
audit finds safe. WS-GC3: D.1's list leaves 12 % of an MCP session's words global, every site 1.2
%; the difference is the string, printing and collection primitives, which the audit takes first,
in the census's ranking by site. The audit's form is ADR-030 D.2's registry column `escape`:
`Safe` (stores only through the store site, hands no reference to Rust memory or another domain;
its allocations may go local), `EscapeArgs` (the receiver's and arguments' closures escape before
it runs), `Freeze` (the domain freezes first and the row's allocations are global while it runs,
the prototype's form; the default for every primitive not audited).

*Amended by slice WS-Y1 (2026-12-16; the build's first slice, D195 (4); its review's fixes the
same day): the audit.* **The column**: `mt_interp::primitives::EscapeClass` on `PrimitiveEntry`
(`escape`), one byte in the row's padding (the row stays 48 bytes), `Freeze` from every
constructor, `Safe` or `EscapeArgs` given row by row (`PrimitiveEntry::safe`, `escape`); nothing
reads it on this branch but the tests, and WS-Y3 routes allocation by it. It replaces K.1's
departure (2), the prototype's category rule, for the build. **`Freeze` is the freeze and the
prototype's rule together**: the domain freezes first *and the row's allocations are global while
it runs*. The freeze alone would not do: a creation (`childCreate`, `actorSpawn`, `scopeFork`)
would allocate the handles and the `Task` the ledger names (`ChildInit.handle`, `accept_bound`)
into the fresh chunk the freeze leaves, and the next local collection would recycle them. **The
rule** a row is read against, its own function and the helpers it calls: *safe* when on every
path it stores a reference into a heap slot only through the store site (D101, ADR-033 B.1) or as
a fresh object's fill; keeps no reference past the call in Rust memory but its own process's
record, an oop kept as an untraced key — an address in a cache — counting as a kept reference;
holds one across an allocation inside the call only in a root a local collection reads (its
process, the interpreter's `scratch`, `pinned` with the facilities' `Pins`, `parked`; D.2 as
amended), since a local collection may run at that allocation (D.1); hands none to another
process or domain but through the store site or the boundary engine (C.3, C.4); and re-enters
Smalltalk only by frames of its own process. *escapeArgs* when it hands its receiver's and
arguments' closures to another domain as its purpose and nothing else of its domain's. The
interpreter's paths a row ends in (a send, an activation, a signal, a park) are routed with the
bytecodes' (C.4; ADR-030 D.2's rows), not by the column — but one native frame, below.
**The rows** (`corpus/PRIMITIVES.md`, "The young space's audit", each with its reason): read in the
census's ranking by allocated words and by calls (WS-GC3's census of the administrator's recorded
MCP sequence, 300 requests, and of the reference suite; interpreted), **77 safe** — the object and
reflection rows (`basicAt`, `basicAtPut`, `basicSize`, `instVarAt`, `instVarAtPut`, `shallowCopy`,
`basicNew`, `basicNew:`, the identity, equality, hash and class reads, `perform:withArguments:`,
`valueComplete`), the behaviours' and compiled code's reads and fresh copies (`behaviorReadOf`
with its ten readers, `methodLiterals`, `methodPragmas`), the blocks' activations, every string,
symbol, byte and builder row of the census, the numbers (`floatPrintString` among them), `globalAt`,
the clock and stdio host rows, `checkpointReach`, `processYield`, the dynamic bindings' reads, and
of the facilities `sharedAt`, `futureState`, `taskObservation`, `actorCurrent`,
`actorMessageSelector`, `actorMessageRun` and `arrayAsReadOnlyCopy` —; **2 escapeArgs**:
`actorSend` (its arguments into an actor's mailbox) and `sharedAtPut` (its value into a cell every
holder reads; escaping first puts the bits before the publishing store, ADR-015's row). Three of
them carry a condition. *`behaviorMethodDictionary`'s native frame*: ADR-030 D.2 makes a native
frame's steps `Freeze` by default; this audit reads `NativeKind::BuildDictionary`'s steps
(`step_build_dictionary`) with the row — they allocate nothing and store no reference into a heap
slot, keep the snapshot and the dictionary in the process's own frame and send `new` and
`at:put:` in its own process —, so the build routes that kind's steps as safe and every other
native kind's as `Freeze`. *The host rows* (`clockSleepMillis`, `clockMonotonicMillis`,
`stdioReadLine`) rest on the `Host` trait's contract, now stated in its documentation: a host
holds no oop past a call (it has no root of its own). *`stringAt`* rests on WS-Y3's fix of the
worker's positions (`CharPositions`, WS-K54), a merge gate of WS-Y3: the positions key a completed
String by its address and byte count in each worker's interpreter and are emptied at every
collection that traces it, while a local collection recycles in place and a process that ran on
another worker may have left a local String's address there. The review's case: `s1` (`'é'`
followed by 60 `$a`) read at a high index on worker A, its process moved to worker B, `s1`
recycled by a local collection there and `s2` (20 `'é'` followed by 22 `$b`, the same 62 bytes)
allocated at its address; back on A, `s2 at: 30` answers `$é` from `s1`'s position where `$b` is
right. The fix compares an epoch the local collections advance at lookup, or records global
Strings only (the method cache, `code_places` and the operation cache key code and runtime
objects, global by B.3). **The share**: the census gives the primitives 8.3 % of the sequence's
words and 11.7 % of the suite's (beside D.1's `basicNew` sites, 15.2 % and 20.3 %); the safe rows
allocate 94.5 % of those in the sequence (7.9 % of all its words), 88.0 % in the suite (10.3 %),
93.1 % in WS-GC2's MCP edit mix; the rows not frozen take 99.93 %, 99.85 % and 99.91 % of the
primitives' calls. **What stays `Freeze`**, read and left: the creations (`childCreate`,
`actorSpawn`, `scopeFork`, the structured operations), which hand the creator's dynamic bindings
and environment over besides their arguments (G's "a new process's roots"); `futureValue`, whose
failure paths publish a description they materialise into the handle and reconstruct the
exception (§7), not read through; `objectId` and `basicResize` (C.4, G); the host services; and
every row not reached — among the words the safe rows leave, `sharedStorageCreate` 0.30 % of the
suite's, `actorSend`'s message 0.29 % (escapeArgs: the runtime's), `actorSpawn` 0.16 %, the
diagnostics' snapshots, `fileRead` 0.06 % of the sequence's; among the calls `futureValue`
0.02 %, the rest under 0.015 % each. *As amended by slice WS-Y3b* (the suite's freezes by
cause, ADR-037's notes of WS-Y3: 130 K before unaudited rows, most of them reads, and 93 K before
native steps under the reference executor): a fourth class, **handover** — a row that hands other
processes its receiver's and arguments' closures, what it allocates while it runs and, a creation,
the creator's dynamic bindings, keys and values, and nothing else of the domain's: those closures
and bindings escape before it runs, its allocations are global while it runs, what a new process
starts with escapes at its spawn, and the domain's other objects stay local, no freeze (G's "a new
process's roots"; `childCreate`, `actorSpawn`, `scopeFork`, `actorClose`, `sharedStorageCreate`,
`regionCreate`; the retention check reads the safe rows alone, a handover row resting on I1's check
of the holders outside a local collection's roots and on its own escapes, which the checked probes
exercise) —; **47 more safe rows** read by the rule above, the reads and fresh answers the
suite froze most before (`futureValue` with its failure paths read through: the description
published once by `compare_exchange_slot`, the exception reconstructed fresh; `exceptionSignal`,
`exceptionReturn`, `contextSender`, `actorState`, `actorControlReference`, `transactionIsActive`,
the dynamic bindings' bind and unbind, `objectIsReadOnly`, the behaviours' and code's reads, the
diagnostics' snapshots, the host's `clockWallMillis`, `entropyBytes`, `transcriptFlush`,
`stdioWriteLine`, `fileAppend` and the journal's and sources' comparisons, `processAwaitEvent` and
others, each in `corpus/PRIMITIVES.md` with its reason): 125 safe, 2 escapeArgs, 6 handover (126
safe since slice WS-RG's `allocationDomainAdmits`, which only reads; 124 without `identityEqual`
and `identityHash`, operations of the runtime since §1.7.4 of the Foundation 0.10.0; 125 with
`exceptionIsResumable`, which only reads; 126 with `numberAsFloat`, whose answer is a fresh box
of words; 140 with fourteen rows of TESSERA's, ADR-T01's table F and B.4, read by the same rule: the bytes,
the digest, the stand-in's three, the clean block's three, a clock and the check of a signature; 144 with
`instVarNamed` and `instVarNamedPut`, which are `instVarAt` and `instVarAtPut` after a lookup in region 0, and
`namedSlots` and `namedSlotsReplace`, the same for all variables in one step; 147 with `characterProperty` and
`characterCase`, immediates in and out, and `stringCase`, which copies bytes into a fresh String as
`stringEncodeUtf8` does; 148 with `actorSenderBinding`, which reads the running turn's message as `actorMessageSelector` does; what the message
tells of its sender escapes with the message, C.4; 150 with `elementAt` and `elementAtPut`, `basicAt`'s and `basicAtPut`'s accesses; 151 with `objectIsProtected`, which reads
the class table; 152 with `netDescriptorLimit`, an Integer or `nil` from the host); and
**the native frames read per kind**: a handler's search and return, an unwind's continuation, a
fault's completion, `allocateDuring:`'s return, a parked send reissued (whose primitive `send_at`
routes by its own row), the fault scope's answer and a parked access re-executed move their own
process's frames and send in it, as `BuildDictionary`'s steps do, and run as the bytecodes do; a
scope's exit, a structured join, the transactions' boundaries and the Level 0 frames stay `Freeze`.
**The tests** (`crates/manytalk/tests/young_space_audit.rs`; the unit tests of the default and of
`READ_OF`): the table against the registry, every other row `Freeze`, D.1's sites safe, no safe row
of the authority, reflective-modification or creation categories; each safe row's probe — its
function reached through a send (`==`, which the runtime answers before any lookup, through a method
compiled to name `identityEqual`, until that row went), a hundred times, twice, on fresh objects under the reference
executor — leaving no live word after a requested collection (a control that keeps its objects reads
620 words); `stdioReadLine`, which only the MCP endpoint's serving process may run, also reached a
hundred times through `manytalk mcp`'s line channel; each escapeArgs row's argument reaching the
other domain as itself and staying live there; every reader of `behaviorReadOf` a safe row. **Open
points for WS-Y3**: `stringAt`'s positions (above, a merge gate); the prototype never froze for a
primitive, so the rows left `Freeze` — 0.07 % of the sequence's primitive calls, 0.15 % of the
suite's — are read against its form; the retention check over Rust holders outside D.2's roots, GC
stress under `--low-latency` and the I1 verifier's extension (the review's list).

**B.3 Never local**: Symbols, code, method dictionaries and class definitions; weak objects and
ephemerons (ADR-030 N.1's level-one clearing is a later choice; ADR-023 A.4 allows a later
clearing); a safe callable with its template and, since WS-K91, its shared environment, built
global where `safeCallableCreate` and `structured_callable` build them, so that a frame of another
process may point into it (ADR-011's amendment of WS-K91); the runtime's records and the
facilities' objects; an attempt's allocations, in its labelled chunks as today; Level 0's shells.

### C. The escape test

**C.1 The invariant I1** (ADR-030 D.2): a plain local object of a domain is referenced only from
that domain's frames, value stack and rooted locals, its own plain local objects and its records;
an escaped object's referents are escaped or global. *Global* means the semispace, the frozen
region, an escaped object, and an F chunk.

**C.2 Escapes in place, never by copying.** An escaped object stays where it is and is marked: its
escaped bit set, its chunk LX. A copy at the escape would leave the domain's own frames and local
objects naming the old copy, and once escaped an object may be on another domain's value stack,
so an escaped object moves only in a stop (identity is the VM's, D190; §2.2). *General knowledge,
labelled so*: promotion by copying at the store (Doligez and Leroy's heaps for ML) relies on
immutable objects; thread-local heaps for Java (Domani and others, 2002) mark objects global in
place. **The walk** sets the bit on the value and on every plain local object of the domain it
reaches, follows weak slots too (their referents escape), allocates nothing (a pre-reserved
stack) and on overflow freezes the domain.

**C.3 Which stores test.** Every store of a reference into a heap slot passes the store site
(D101; ADR-033 B.1's three physical stores); the test is the site's post-write half, with the
local space in the young zone's place of ADR-033 B.3: **the value is a plain local object of the
running domain and the holder is not** → the slow path.

- *Inline*: (i) the value outside space 3 → done (one subtraction, a shift and a branch, as
  B.3's; an immediate whose bits fall in the range goes on, and the out-of-line path tests
  `is_reference` first); (ii) the holder in space 3 with its chunk's entry (this domain, L) →
  done (a load and a compare); else the out-of-line path. *Amended by slice WS-Y4*: (ii) also
  answers a holder whose granule's entry is this domain's LX (an escaped object's granule, an
  adopted orphan's among them) when the holder's own escaped bit is clear — a second compare and
  a bitmap load on that path alone —, in the on twin's form and arm64's compiled predicate.
- *Out of line* (ADR-033 B.4's may-nots: no allocation, safepoint, lock a leader holds, Smalltalk
  or unwind): the value escaped or not this domain's (an F chunk, another domain's escaped
  object) → done; the holder a plain object of this domain in an LX chunk (its escaped bit clear)
  → done; else the walk.
- *The running domain*: a field of the worker's interpreter state, set at a quantum's start for
  the whole quantum, primitives and settlement included; a register of compiled code's context.
  Another domain never reads a domain's escaped bits: its decision rests on the chunk's owner,
  set before any reference into the chunk exists.

**C.4 The Rust paths that move a reference** (ADR-030 D.2's channels). The boundary engine's
crossings — a fork's, a future's, a scope's and a collection's arguments and captures, actors'
messages and replies (§15), `validate_result`, failure export (§7) — walk the value before it
becomes visible to another process; a process's end (`Executor::settle`) walks its result, and a
process's domain then frees its L chunks and turns its LX chunks into F (an actor's lives on;
*amended by slice WS-Y3b*: a chunk with a pinned line becomes an orphan, F until the next domain
that needs a chunk adopts it — its free lines that domain's holes, its escaped objects pinned
where they are, its granules' LX bits kept —, so that the dead words of a short process's chunk
are allocated again before the next stop rather than counted against its threshold);
an ID (`objectId`) escapes its object; reflection across processes (a debugger's frames,
`suspendedContext`, the web tools' and MCP's inspectors of another process's objects) freezes the
target domain (D.2's default). *Amended by slice WS-Y1 (its review's item 3; the integrator's
choice, the form the administrator's readings were taken on)*: **a completed value escapes where
it crosses, not at its completion** (§1.3) — the prototype's form. A reference-free completed
value crosses in O(1) without a visit, by the boundary engine's rule 0 (`mt_authority::boundary`:
`validate`, `validate_store_into` and their siblings answer a root that is no reference or is
reference-free before any table): that test is where the build escapes the root, the one object
such a value is. Completion itself escapes nothing, so a value a domain completes and keeps stays
local.

**C.5 Where the test is omitted** (the administrator's "the compiler should know"). The bytecode
is unchanged (bytecode 2): the interpreter tests at the site at run time. Compiled code omits the
test only where the compiler knows the answer: a store of an immediate, `nil`, `true`, `false` or
a literal of the method (all global); a store into a holder the same compiled run allocated with
no GC point between (ADR-033 B.9, ADR-036 B.5), whose route then decides: local, no test; global,
the value's half alone. Nothing else without §4.10's verified construction (ADR-036 B.4's form):
a value just loaded from a global holder is global or escaped by I1, a later lever.

### D. A local collection (question 4: its fixed cost)

**D.1 When**: at an allocation site, a GC point, when the domain's local words since its last
collection reach the budget. Never at a store: the slow path walks or freezes, it never collects.

**D.2 How** (ADR-030 D.4, non-moving; the domain's own process alone waits):

1. *Roots*: the domain's `Process` (frames, value stack, handlers, bindings), the actor's record for
   an actor, the worker's `scratch` and the allocation's lent roots, read through a read-only
   visitor of the existing `Roots` walks (no slot rewritten). *Amended by slice WS-Y4* (RV-Y3's
   hazard 7): the frames and the value stack from **the stack's low-water mark** up — the topmost
   frame whose generation stamp the domain's last collection that left nothing plain reachable saw,
   and every frame above it —, the frames below not having been returned to since; a frame written
   below the top (a `Context` materialised for an older frame) lowers the mark. *Amended by slice
   WS-Y1 (its review's item 2)*: also the interpreter's `pinned` — the embedder's handles and the
   facilities' `Pins`, which hold oops across an allocation inside a primitive — and `parked`, the
   processes a host steps outside the scheduler: a local collection runs at an allocation (D.1),
   inside a primitive too, and every oop a runtime path holds there must be a root it reads. *Since
   2026-12-24* the values of a failure export (`Interpreter::exported`; ADR-016's amendment) too.
2. *Mark*: from each root reference into this domain's L and LX chunks, a plain object is marked
   and scanned; escaped, foreign and global objects are not entered (their referents are escaped
   or global by I1). No weak object is local (B.3), so no weak pass.
3. *Recycle in place*: per chunk the line map is rebuilt (a line is free when no marked or
   escaped object overlaps it), the holes listed with a filler header each (so that the space
   stays parsable for the verifiers), a wholly free chunk returned to the pool, the marks cleared.
   The allocator's fast path stays a bump against a limit, the limit a hole's end; the next hole
   is its slow path.

**D.3 The live bound**: when the marked and escaped words pass four budgets, the domain
**freezes**: its chunks become F (global in place, O(chunks)), counted in the global heap's
words, and the domain goes on in a fresh chunk. A freeze also follows an attempt's entry, an
unaudited primitive (B.2), a reflective read (C.4) and a walk's overflow; each is counted by cause.
*The footprint bound* (phase 2, K.4; adopted by D193 (2) and (6)): the domain freezes the same way
when its chunk words pass a number of budgets after a collection (8 in the prototype, a knob for
the build to tune), since sparse pins otherwise keep chunks the heap rule does not see; a system
counter counts these freezes, shown on the browser's System view as fragmentation pressure
(*as built by slice WS-Y4*: the System view's section "The process-local young space", its
freezes by cause with the footprint bound's first).

**D.4 Its fixed cost**: the roots' walk over one domain, the bitmaps' clearing (8 KiB a MiB of
chunk), the line maps and the pool. WS-GC3 assumed 20 µs; the suite's 1 560 local collections
would spend 31 ms on it beside the 74 ms modelled, so it decides whether M3 costs the suite
throughput. The prototype reads it (J.3).

**D.5 Why non-moving.** In-place escapes pin objects (C.2): a copying local collection would leave
every chunk holding an escaped object to the global heap, and escapes run 72 a request and 185 000
in the suite; marking recycles around them at the line. And ADR-036 B.7 ("objects move only inside
a stop") stays true, so compiled code's contract does not change. The price: fragmentation inside a
domain's chunks, which the live bound bounds and the next global stop removes (E.3), and a
hole-bumping slow path.

### E. The four questions (D191)

**E.1 Copying or marking a big evaluation's data once the live bound freezes it.** WS-GC3's copy
model promoted 4.5 M words a big evaluation: each element stored into the frozen result was copied
out with its closure. Under C.2 that store's escape sets bits: the walk visits the element's
closure and copies nothing; the escaped elements pin lines of the domain's chunks until the bound
freezes them too. The freeze itself: *recommended* in place (F chunks, O(chunks)); the alternative
is a tenuring copy of the domain's survivors into the semispace at that local collection, 1.8 M
words a big evaluation (about 5 ms on one thread at ADR-032 E.6's rate), which frees space 3 and
leaves no F chunk but moves plain objects at a GC point (ADR-036 B.7 amended). The prototype reads
per big evaluation the words escaped after the freeze, the walks' time, the lines pinned, the
freezes, the local collections and their longest pause, and the F words the next global stop
copies; the copying alternatives are derived from the same counts.

**E.2 Which allocation sites go local**: B. The prototype routes D.1's list and the audited
primitives, and counts the words each site leaves global and the freezes by cause, so that the
audit's remainder is visible.

**E.3 Whether a requested collection takes the local spaces too.** *Recommended* **(a): every
global stop takes them**, requested, threshold, idle or the save's alike: its copy treats space 3
as one more from-space, every reached local object, plain or escaped, is copied into the global
to-space, and every local chunk is freed after it; the escaped bits and F chunks go with it, and
a requested collection keeps its meaning (a full collection, ADR-023's contract over every weak
slot). *The alternative* **(a')**: a domain's plain survivors copied into fresh chunks of its own
(its label kept, as an attempt's is, ADR-032 A.4), only escaped objects into the global space, so
that a domain's in-flight data stays local across a stop and its later stores into that data
escape nothing. *Not recommended* (b): the local spaces as roots, left in place, which needs every
domain's trace inside the stop and gains nothing over (a'). Beside them, ADR-033 C.3's young
stage in this form: `RuntimeDiagnostics collectLocalGarbage` (D6: a class-side selector beside
`collectGarbage`), the sender's domain alone, offered (D193 (3)). The prototype builds (a)
and counts what each stop takes from space 3 and the escapes after it that (a') would have saved.
The suite's 154 requested stops stay under every form.

**E.4 A local collection's fixed cost**: D.4, read in holds (J.3).

**E.5 The option T-local: collecting at an attempt's end instead of freezing at its entry** (the
administrator's question of 2026-12-15: "Wouldn't it make more sense collecting on a transaction
commit than on a start?"). *Recorded, not recommended now; parked by the administrator's decision
D192.*

*The option.* No freeze at an attempt's entry (H's first item): the attempt allocates in its
domain's local space, and the domain records a mark at the entry (its chunk count and top). *An
abort or a retry* (ADR-019 B.6, B.7) resets the domain to the mark: what was allocated since is
dead by definition, so no collection runs; the attempt's stores into the domain's older local
objects come back from the undo log (C.2), each restore through the escape test (C.3), since the
holder may have escaped since. *A commit* (D.5) publishes only what its write-back stores: each
buffered value stored into a shared location escapes by C.3's walk, as any store does; the rest of
the attempt's allocation stays local for the domain's next collection.

*What exists already.* Today's attempt is most of T-local in the global heap. Its allocations go
to its own label (ADR-032 A.4, ADR-019 B.8); a rollback discards the label without a collection
(the next stop drops it); every store into an owned object outside the innermost label takes an
undo entry (C.2). T-local moves the label into the domain's chunks, and replaces "the label becomes
committed state" with "the write-back's values escape".

*The counts* (phase 2, untimed: J's prototype at 1 MiB with the entry's flag kept, ws-y0-proto
9cbbac4f's counting fields; G.5's scaling rows are family_costs' doit inside `Transaction atomic:`
at K = 10 000, 100 000 and 200 000 on 1 and 15 workers):

| | suite `--reference` | suite `--parallel --jit on` | G.5's scaling rows |
|---|---|---|---|
| words allocated inside transaction attempts | 3.19 M (1.8 % of 179.5 M) | 3.27 M | 80 K to 1.6 M an attempt |
| committed words / published by the write-back | 3.05 M / 12 596 (0.41 %; 1 504 objects, largest 1 032) | 3.06 M / 12 706 | all / 0 |
| undo entries: the domain's older objects / other older objects; shared writes (redo) | 465 / 162; 19 348 | 465 / 162; 20 270 | 0 / 0; 0 |
| the entry freeze (the flag kept): collections, their time, words turned global | 3 441, 42.3 ms, 216 769 | 3 445, 40.8 ms, 216 944 | 1, 3.5 µs, 20 |
| rollbacks, the words a reset would drop (largest) | 661, 69 384 (3 468) | 1 146, 152 674 (3 468) | 0 |
| `atomicNested:` layer discards | 43 | 43 | 0 |

Under Level 0 the prototype attaches no domain: the restricted suite allocates 11.7 M words in
shells, the broad one 13.0 M in shells and 0.23 M in chains. Of J.2's MCP workloads only the
recorded sequence enters attempts (4 400 words in 600 requests). G.5's attempts publish nothing (no
shared write; the result goes back to the doit), and keep their whole allocation live until the
commit, so that from K = 100 000 on they pass D.3's live bound at 1 MiB and freeze there anyway.

*The hard parts.*

- *Level 0's speculation* (ADR-022, -028). A shell is a process of its own, so its domain is its
  own (A.1); a dropped speculation resets to the mark as an abort does, and a deferred word is a
  store not yet made, which escapes nothing until it is admitted and written back. The chain's
  segments (ADR-028 B.4) keep their own undo logs: a segment's release is a commit for it, its
  undo a rollback. The hard case is a speculative value another shell reads before admission:
  today both labels lie in the global heap; under T-local the value must escape at that read (a
  load by another domain's process, C.4), which walks speculative state that may yet be dropped.
- *Closed children and families* (ADR-018, ADR-020 B.2, D.4). A child runs in its own process and
  domain and cannot see the parent's local objects: what it receives (the closure, its captures,
  the collection) escapes at its start, as the boundary engine's walk does today (C.4). Today a
  child's chunks are relabelled into the parent's label at the hand-in; a domain's chunks belong
  to one process, so under T-local the child's result escapes at the hand-in (a store into the
  parent's record) and what it reaches becomes global in place, the rest dying with the child's
  domain. A family's in-flight results stay global, as today.
- *An `atomicNested:` layer's abort* (ADR-020 B.2). Each open layer records its own mark (a stack
  of marks on the domain); the layer's discard resets to its mark and replays the layer's undo
  segment, and the outer attempt's allocations below the mark survive.
- *A global stop inside an attempt* (E.3 (a)). The stop copies the domain's survivors into the
  global to-space, and a later rollback must still discard the attempt's: the copy has to route
  the objects above the mark into a to-space chunk under the attempt's label (E.3 (a') for the
  attempt's part), which makes the stop read every open attempt's marks.
- *The JIT's attempt code* (ADR-036). Compiled code inside an attempt reaches the same owned-store
  and shared-write helpers (the counts are equal under both executors); allocation stays a helper
  call (B.1), so the mark is the helper's to keep; the inline store predicate (C.3) is unchanged;
  ADR-036's attempt entries record the mark beside the entry checkpoint.

*Why not now.* On these counts T-local keeps local the 1.7 % of the suite's allocation that the
entry freeze sends global, saves 42 ms of entry collections over the whole suite, and publishes
0.41 % of the committed words; the MCP workloads hardly enter attempts, and G.5's attempts freeze
at the bound either way. Its hard parts each touch a load-bearing layout (ADR-019's undo, ADR-020's
labels and layers, ADR-022's speculation, ADR-032's copy). *Recommended* for the build: the entry
freeze with the flag kept in the domain (persist + collect: a collection at the entry turns the
survivors global in place, as D.3's freeze does). T-local stays recorded with its
counts, to be taken up when an application builds its data inside attempts — a share of its
allocation well above the suite's 1.8 %, which the counting fields read.

### F. Its cost

**F.1 Per store.** The test runs at every store through the site. WS-GC3 counted 8 600 tested
stores an MCP request, 1.4 µs at 0.16 ns, and 30.8 M in the suite, 4.9 ms. ADR-033's spike
(`spikes/gc-barrier`, arm64, a tight loop) read +0.130 to +0.167 ns a store for a test of one
word; C.3 adds the holder's chunk entry, a load, when the value is local. *Under the interpreter*
the site sits in `set_slot` behind `write_slot`, `rt_set_slot` and `write_temp`, and a step costs
11 to 23 ns (WS-J0A), so a store-heavy step pays a few per cent at most. *Under the JIT* the
predicate is inline and its slow path leaves by `miss` to the interpreter, which stores through the
site (the form `emit_ref_store` already has for the test builds); compiled code three times as fast
triples the share (ADR-033 B.10: about 1 % at the most).

**F.2 Escapes and local collections.** 72 escaping stores a request, 1 400 words walked (the
largest 8 194); the suite 185 000 and 4.4 M words. Local collections: 0.02 ms of CPU a request;
the suite 74 ms against 52 ms of threshold stops removed: a latency measure, not a throughput
one (WS-GC3). F's numbers are modelled until J reads them.

**F.3 Not engaged.** The space is engaged by `--low-latency` and off without it (D193 (4)); with
the switch the escape test may cost up to 5 % on store-bound code, and nothing measurable without
it (D193 (5); (8): the 5 % is the store's cost alone, the whole weighed gain against cost). The off
form must therefore be a mode specialisation (ADR-030 J.4 (a)), not a test per store: the
prototype's `test` arm, the predicate with nothing local, reads 1.028 a compiled store (K.5).

*As built* (slice WS-Y2; D195 (3): "not engaged, the space costs nothing"):

- **The forms.** A store path names the form of the site's post-write half by a type
  (`mt_heap::StoreForm`): `Unengaged`, no half; `Engaged`, C.3's predicate with no test of the
  switch; `ByFlag`, one test of the heap's switch (`HeapConfig::low_latency`, fixed for the heap's
  life) and then the predicate. The interpreter's `Mode` carries its form (`Mode::Store`, the
  constant `Mode::LOW_LATENCY` derived from it), and the bytecodes' stores and the interpreter's
  own on their behalf — a materialised frame's temporaries, a new closure's slots, a frame's
  `Context` materialised, `doesNotUnderstand:`'s `Message` — go through `_as::<…, M::Store>` forms
  of the barrier's and the runtime's stores. `SharedHeap::set_slot`, `set_slot_seqcst` and
  `compare_exchange_slot` themselves are `ByFlag`'s, so every other store tests the switch.
- **Which modes have an on twin: `Plain`'s alone.** `InAttempt` needs none, by H's design, which
  WS-Y3 builds with the first local allocation (nothing is local in this slice): with the switch
  on an attempt's entry freezes its domain (E.5's persist + collect) and the attempt allocates in
  its labelled chunks of the global heap (B.1: local only outside an attempt), and a family's
  members are attempts too (`Process.txn` set), so that no plain local object of the running
  domain exists while `InAttempt` runs, interpreted or compiled. Level 0's three modes need none:
  `--low-latency` is refused with either Level 0 form — a usage error at the command line, and an
  assertion in `run_level0` for any other wiring — until J.6's "Level 0 with the local space" is
  built. *What it binds*: the four conditions under "Open for WS-Y3" in the slice's notes, or
  `InAttempt` takes a twin.
- **The twin and its choice.** `PlainLowLatency` (`mt_interp::transactions`) is `Plain` but for
  `Mode::Store = Engaged`; its access is the barrier's `Plain`, its compiled code `Plain`'s mode's.
  `run_for` tests the heap's switch once per dispatch, after Level 0's test and before the JIT's,
  and runs the twin out of line (`run_low_latency`), so that its `Plain` arms keep their code.
  Two more places choose the same way, each with one test of the switch that the off form pays
  there, outside `step`, `exec` and `send_at`: `Interpreter::send`, the re-dispatched send of
  `perform:` and its kin, once per such send, and `Interpreter::step`, the hosts' one-step API.
- **The hot primitives: ADR-030 J.4 (a), a table per store form** (main's ruling on the review
  RV-Y2's finding 1: they must not test the switch with it off, D195 (3)). The rows whose
  functions are mode-generic and store references on hot loops — `basicAt:put:` (then every
  `at:put:`), `instVarAt:put:`, the string builder's `nextPut:` and `nextPutAll:` — and those
  beside them (`contextTempAt:put:`, `signal`'s `signalContext`) store in their mode's form
  (`write_slot_as`, `write_slot_resolving_as`, `rt_set_owned_slot` with `M::Store`): their
  `fun`, `::<Plain>`, tests nothing. The registry holds a second table of the same length, the
  on twin's (`PrimitiveRegistry::entry_low_latency`): each row the first's but where
  `LOW_LATENCY_FUNS` gives the function `::<PlainLowLatency>`, whose stores test the predicate.
  `send_at::<M>` picks the table by `Mode::LOW_LATENCY`, a constant, so that the interpreter's
  calls and the JIT's helper sends (`send_for_jit::<M>`) take it alike, and nothing is tested at a
  call. The row stays 48 bytes with WS-Y1's `escape` byte, and the registry, a field of every
  interpreter, keeps its size (the second table lies in the same vector, after the first). Every
  other row stores in `ByFlag`'s form, testing the switch: the primitives off the hot loops.
- **The reference executor** runs the same twins: `run_for`'s test per dispatch is its flag test
  (D195 (3)). Its own decisions from WS-Y3 on — a domain attached at a quantum's start, local
  collections at exact counts of a domain's local words, so that its collection points stay per
  seed (H; question 4) — test the switch where they run.
- **(ii), the running domain and the out-of-line path.** Inline is (i) alone in this slice: (ii)
  compares the holder's chunk entry with the running domain, and space 3's chunk table, whose
  granule follows the chunks' sizes (A.2), is WS-Y3's. The running domain is a field of the
  worker's handle (`Heap::running_domain`), none until WS-Y3 attaches domains where a quantum
  starts; the on twin hands it to the out-of-line path. That path (`SharedHeap::local_store_slow`,
  cold, ADR-033 B.4's may-nots) returns for an immediate and for a reference above space 3's top
  — every reference in this slice, the space being empty —; WS-Y3 continues it with (ii), the
  value's chunk and the walk. The half runs before the physical store, and before a
  compare-exchange's exchange (ADR-033's amendment of WS-Y2).
- **The JIT** (ADR-036's notes of slice WS-Y2): the region carries the switch, and `Plain` code
  compiled under it tests (i) before every reference store in four arm64 instructions, its miss
  the interpreter's on twin; C.5's omission of an immediate's store kept (a return's `pc`);
  `InAttempt` code tests nothing. **x86-64**: every compiled reference store out of line under the
  switch, until WS-Y5 brings the predicate — correct, the JIT on. *As built by slice WS-Y5*:
  x86-64 tests (i) and (ii) inline as arm64 does (ADR-036's notes of slice WS-Y5: (i) in four
  instructions, `mov`, `sub` from the context's `local_base`, `shr`, `jne` past (ii); (ii) in
  eleven, the holder's word index below space 3's top and its granule's owner entry the context's
  `running_domain`, both compared in memory; 78 bytes, `r9` and `r10` clobbered), the miss the
  interpreter's on twin; the off emission's digest and the golden listing unchanged. Run on x86-64
  on 2026-12-16 in WS-Y4's form (ADR-036's notes of WS-Y5, as run): the predicate natively over the
  model's stores on both x86 machines, and the image suite's legs with the switch, every outcome
  the oracle's but one test that the run's missing `--timeout 60` left to the local checks' cost.
- **The off form's proof.** *The listings* (ADR-029 H.2's method): release builds of main deb0ea59
  and of the branch from `git archive`s in trees of one path length, at L0 and at L1 (`-C
  metadata=placement-1`), their `objdump` listings compared instruction by instruction with the
  addresses, `adrp` pages and their page offsets and the calls into the system's stubs left out.
  On the branch as merged (rebased onto WS-Y1, with the review RV-Y2's fixes), at both layouts:
  `step::<Plain>` (`exec` inlined; 2 640 instructions, 10 560 bytes) and `send_at::<Plain>` (352
  instructions, 1 408 bytes) are main's, every instruction and operand, the branch targets within
  them included: **no instruction added, none moved**; and so are the hot store primitives' off
  forms, the `fun` of their rows — `basic_at_put::<Plain>` (317 instructions),
  `inst_var_at_put::<Plain>` (264), `string_builder_next_put::<Plain>` (104) and
  `string_builder_next_put_all::<Plain>` (221), with `context_temp_at_put::<Plain>` (185) and
  `exception_signal::<Plain>` (359). Of the 94 functions these eight call directly, 86 are main's,
  among them the off forms the slice gave names of their own (`write_slot_as::<Plain,
  Unengaged>`, `write_slot_resolving_as`, `write_binding_as`, `rt_set_owned_slot`'s and the
  trusted stores' `Unengaged` instantiations, `materialise_unengaged`, `create_block_unengaged`,
  `write_temp_unengaged`: the off forms of the last three are functions of their own, public, so
  that their calling convention stays the old functions' — as generic instantiations local to the
  crate LLVM passed their result in `x0`, six moves fewer in `step` and four instructions more in
  `materialise`); two are no functions (a stub, an outlined `grow_one`). Six differ, each named:
  `step_scope_exit` and `unwind`, whose own instructions are main's, call the runtime's trusted
  store in `ByFlag`'s form, which tests the switch; `shared::write_location`, the shared stores'
  versioned protocol out of line (from `signal` only for an exception of region 0), tests it at
  its two SeqCst stores (`ByFlag`; 218 → 257 instructions: the test, (i) and the cold call each);
  `write_slot_trusted`'s off form, `does_not_understand::<Plain>` and `primitives::fault` differ
  by alignment `nop`s after their last instruction (+10, −2, −3). One call further from the
  primitives (depth 2), `builder_slot::<Plain>` and `class_name_of` differ by trailing `nop`s,
  `read_bytes::<AttemptAccess>` by a constant's page offset, and `shared::write_cell` tests the
  switch at its SeqCst store as `write_location` does. The other modes' `step` and `send_at`
  (`InAttempt`, `Level0`, `Speculative`, `Level0Chain`, and `Level0Chain`'s `exec`) are main's but
  for alignment `nop`s after their last instruction and one call to a function the linker folded
  under another name. *What still tests the switch without it*: a scan of the binary for the
  switch's load and branch finds 181 tests in 73 functions — the shared and trusted stores'
  `ByFlag` forms, `run_for`'s, `send`'s and `step`'s choice, the image builder's —, none in a
  bytecode's path and none in the hot store primitives; the primitives that reach one within two
  calls store on construction, reflection, class definition, concurrency and shared storage, or
  signal an error (`signal_class` through `send`). *The JIT*: its off emission is the one before
  the switch, byte for byte (ADR-036's notes of slice WS-Y2: a digest over every template and
  3 000 generated methods, written at the slice's base; the test passes on the branch as merged).
  *Size and build* (untimed in D55's sense: no hold): the release binary's `__TEXT,__text` grows
  by 53 632 bytes at L0 against its base with WS-Y1 (4 824 728 → 4 878 360, +1.11 %; against main
  deb0ea59 4 824 600, L1 4 824 472 → 4 878 040) — the on twin's instantiations about 20 KB
  (`step::<PlainLowLatency>` 10 560 bytes), the forms' own copies of the store functions and the
  hot primitives' on forms about 25 KB, the rest `ByFlag`'s test inlined at the runtime's stores; a
  clean release build of `manytalk` took 31 to 33 s for main and 29 to 34 s for the branch. No
  timed reading in this slice: the five placements' reading of the off form (ADR-029 G.2) comes at
  the end of the build, a condition of its merge (D195 (4)).
- **The gate's legs** (D195 (2)): `scripts/check.sh` runs the whole image suite with
  `--low-latency` under the reference executor, under the parallel one interpreted (`--jit off`)
  and, among the JIT's gates, with the JIT on, in the tail beside its other runs, each paired with
  the reference executor's run without the switch (`tools/level0_diff.py results
  --complete-pair`). No value of the suite falls in space 3, so the outcomes alone would agree
  with the switch dropped (the review RV-Y2): each leg's counts (`MANYTALK_JIT_STATS`) show it took
  effect — the quanta the on twin ran (`low_latency_quanta`, at least 1, under every executor)
  and, in the JIT's leg, the reference stores compiled under the switch (`local_stores`, at least
  1) beside its entries into compiled code. On the slice's last check (8f4c0793, the review
  RV-Y2's fixes rebased onto m3, 12:18:47 to 12:24:18) the legs took 68, 73 and 38 s and the tail
  108 s against 96 s on main's last check (deb0ea59; its longest run sets it), the whole check
  5 min 31 s; on 5d2a3fd7 before it 70, 75, 39 and 105 s.

### G. What escapes

| Channel | What happens |
|---|---|
| A store into a shared or older object: the semispace's, an escaped object, an F chunk's, another domain's escaped object | the test's walk (C.3) |
| The frozen code region | nothing stores into it (ADR-033 G.4), so no region slot names a local object; its outward list is unchanged |
| A send's result crossing processes, a future's result, a fork's and a scope's arguments, collections' members | the boundary engine's walk (C.4) |
| Actors' mail and replies (§15) | the same; an actor's own state stays in its domain (A.1) |
| Transactions' write sets (§16, §17) | none exist locally: the domain freezes at an attempt's entry (ADR-030 M.1, WS-GC3's P), so a commit's write-back and a rollback store global values only |
| Safe callables and their environments (WS-K91) | built global (B.3); a local collection does not assume that a frame's outer context is its own domain's |
| Weak references and ephemerons | allocated global (B.3); a local referent stored into one escapes and is cleared by a global stop (ADR-023 A.4) |
| An ID | the object escapes (C.4) |
| A value's completion | nothing escapes at completion; a completed value escapes where it crosses, a reference-free one at the boundary engine's rule 0 (C.4, as WS-Y1 amended it) |
| Reflection across processes | the target domain freezes (C.4) |
| A process's end | its result escapes; its LX chunks become F (C.4) |
| *Found by phase 2's I1 checker* (K.2), each closed on ws-y0-proto: | |
| An actor's message at `accept_message` (its three sites; §15) | escapes at the accept |
| An actor's record (§15): its reference, name, behaviour, reporter and environment (`accept_actor`, the init turn's behaviour, `declareEnvironment:`) | each escapes before the ledger holds it |
| A structured scope's record (§7; `accept_scope`): its callable, receiver, inputs, bindings and minimal failures | each escapes when the record is accepted |
| A new process's roots (the structured spawn, `spawn_invocation`, the host's spawn) | escape before it is scheduled |
| A process's remains: its result and its exceptions, `TestSkipped` held by the world and a parked process | escape at the process's true end (its settlement), not at its `Done` step |
| `basicResize`'s object | escapes (the world table names it); since slice WS-PF6 no table does — the object carries its length (H0's RESIZED, D205; ADR-001's amendment) — and it no longer escapes for it, its row staying `Freeze` (B.2) |
| A structured invocation's process (ADR-018 G.4) | allocates global: a parked invocation held a plain `BlockClosure` and `Context` |
| A primitive whose effect category is not Pure, ImmutableRead, ManagedReadWrite or Unclassified | allocates global while it runs (the prototype's rule, K.1; the build's is B.2's column, slice WS-Y1's audit: `Freeze` unless audited) |

### H. Interactions

- **Transactions and Level 0** (ADR-019, -020, -022, -028): the domain freezes at an attempt's
  entry (`atomicRun` unaudited, D.2's default; E.5 weighs collecting at the attempt's end
  instead), the attempt's chunks are labelled in the semispace as today, and local allocation
  resumes after its commit or abort. Level 0's shells
  allocate attempt-labelled; a domain with live Level 0 slots or an open chain allocates global.
  The prototype refuses `--level0` with the local space, as ADR-030 H.3 did before its R3; so does
  the build (WS-Y2), WS-Y4's reading of what it would take in J.6.
- **The JIT** (ADR-036): `emit_ref_store` emits C.3's predicate and branches to `miss` on its
  slow path; the worker's context carries the running domain and space 3's chunk table; allocation
  stays a helper call, a GC point (B.1, B.2); B.7 holds as written (D.5); the bypass test and the
  region's write guard run with the JIT on as today.
- **The parallel copying stop** (ADR-032): it takes space 3 (E.3); its heap rule reads L, A and
  B on the global words, local allocation being no carve while escaped and F words are; the
  count-up and the thread counts are unchanged; local collections fall at exact counts of a
  domain's local words, so the reference executor's collection points stay per seed (ADR-032
  C.1). **The
  idle trigger** (E.10) reads the global words alone and becomes a backstop: WS-GC3 found one idle
  collection in 48 hours of the recorded sequence under M3 with M0 and M1. **Compaction**
  (ADR-034) cannot slide space 3 into the semispace: the prototype refuses `--gc-compact always`
  and a ceiling with the local space; the build chooses between a copy of space 3 into the
  semispace before the slide and space 3 as roots of it. *As built by slice WS-Y4* (ADR-034's
  amendment): neither as written — a compaction marks space 3 in place in its own mark and
  evacuates the marked objects to a tail above the semispace's top before the summary, the slide
  mapping references into space 3 through their forwarding headers; the re-form's mark traces
  space 3 (the notes of WS-Y4). **Zoning** (ADR-033): the local space does
  what stages I and T were for without a remembered set or cards — an escape walks instead of
  recording —, as the store site's post-write half; stage C composes unchanged (space 2).
- **The verifiers**: the heap verifier gains I1 (no reference from a global, escaped or foreign
  object into a plain local object; no marked or escaped object in a free line); GC stress takes a
  local collection at every N-th allocation and poisons freed lines (ADR-030 L.3); the bypass
  test and the region verifier are unchanged.
- **Image save** (ADR-005): the save's collection is a global stop and empties the local spaces
  (E.3), so an image never holds one; `manytalk build` and the boot run without them; image format
  1, bytecode 2 and runtime layout 10 unchanged, the side tables never saved.
- **The scheduler**: a domain's chunk list belongs to its process's (or actor's) record; the worker
  attaches its current chunk at a quantum's start and publishes its top at the end (the attempt
  frames' pattern in `alloc.rs`), so a migration or a steal moves the record and nothing else; a
  parked domain keeps its space (A.3); an actor's domain lives between turns.
- **§29**: "All retained references participate in relocation": only global stops relocate, as
  today, and local collections relocate nothing; "one tracing domain": ADR-030 N.5's argument holds
  (a partition of the work, not of reachability).

### I. The honest expectation (ADR-030 C's form)

**I.1 What it buys.** Collections of a request's or an evaluation's own garbage stop only its own
process, for at most a few milliseconds; global stops become rare: inside requests of the recorded
sequence 33 in a thousand to 0.15, and to none with the polling fix and the idle trigger already on
main (D189); a heavy 1 GB evaluation's hiccups over 50 ms from 31 % to none, replaced by local
collections of at most 5.2 ms; the reference suite's threshold stops from 97 to 4; the global
collector's CPU in the recorded sequence from 509 ms an hour to about 1 ms (WS-GC3, modelled).

**I.2 What it costs.** A test at every reference store (F.1) and a walk at every escape (F.2);
local collections' CPU, more than the global stops they replace in a throughput run (the suite: 74
against 52 ms); about a budget of memory a domain (A.3); a second allocation route, a registry
column audited primitive by primitive, a fourth space in the collector, the verifiers and the
gates' legs.

**I.3 What it does not do.** A global stop is as long as today's: the live set's copy, 0.5 to 0.8
ms at the default heap and 25 to 55 ms with 0.6 to 1 GB live, whoever built the set; data kept
across requests is global by construction; requested collections stay (the suite's 154); attempts
gain nothing (the scaling rows allocate inside them). **What level one leaves to level two**
(ADR-030 E, a concurrent global collector, parked by D93): the stop's length on large live sets,
which only a collector that marks beside the mutators shortens.

**I.4 The sentence for the README**: "With `--low-latency`, each process collects its own
short-lived objects without stopping the others; the stop-the-world collector runs rarely, for
what processes share and keep."

### J. The prototype (phase 2; branch `ws-y0-proto`, a measuring branch that never merges)

**J.1 What is built** — the least that answers E and prices the test on real code. One commit at
two settings (WS-Z3a's pattern): the branch's default build is the base, a feature `local-space`
builds the prototype, and a knob selects the arm: **base**, **test** (the predicate at every store,
every allocation global: the test's own cost) and **M3** (the whole), with the budget at 256 KiB,
1 MiB or 4 MiB. On macOS (Windows compiles it off). ws-gc3's tools (`mcp_replay.py`, `m3_sim.py`,
the census) merged in for the reading.

1. Space 3, its chunk table, bitmaps, line maps, holes and pool (A.4); the domains' records and
   the worker's local frame attached per quantum (H, the scheduler); B.1's route at D.1's sites and
   the audited hot primitives (B.2), the audit's verdicts written into the notes.
2. The test in the store site and the walk (C.2, C.3); the crossings and settlement (C.4); the
   freezes by cause (D.3).
3. The local collection (D.2, D.3), its phases (roots, mark, recycle, clear), survivors, holes and
   pinned lines in `gc-log`.
4. Every global stop takes space 3 (E.3 (a)); the rule's readings on the global words (H); per
   stop, the words taken from space 3 and the later escapes (a') would have saved.
5. The JIT's predicate in `emit_ref_store` on arm64, the slow path by `miss` (F.1).
6. Correctness on the branch: the image suite under both executors and the stage-6 soak's
   selection over seeds 1 to 20 with the heap verifier's I1 check and GC stress's local
   collections, the JIT on and off; the reference executor's run twice a seed with equal
   collection sequences (ADR-032 C.3's test, local collections included). Refused with the local
   space: `--level0`, `--gc-compact always`, a ceiling, `--zeroed-semispaces`.

**J.2 The workloads** (WS-GC3's four): (W1) the administrator's recorded sequence: replays of its
tools at four workers with the JIT on, the default heap and 1 GB, and `m3_sim.py`'s sequence fed
with the prototype's real local collections, escapes and global stops in place of the model's;
(W2) the heavy 1 GB evaluations (WS-GC1's H1 session, 13 big evaluations in 30 requests); (W3) the
session building its own data (release run to 76 M words); (W4) the image suite under the
reference executor and `--parallel` with the JIT off and on. Beside them the guard rows (ADR-032
G.3) for the per-store cost.

**J.3 What is timed, and what stays untimed.** *Timed*, in holds under the mac-hold skill (booked,
D55's rule first and D150's form after 30 minutes, D164 (8); the MEASURING lock; the release
machine on AC and `pmset -g log` read for sleeps in the hold's window; arms from git archives;
both layouts, L0 and L1; medians of five, ADR-031 J.4):

- H1, about 60 min: the per-store cost: the guard rows (the interpreter's store-heavy, `loop` and
  `SmallInteger` rows, `family_costs --only scaling`), base, test and M3 at 1 MiB, the JIT off and
  on.
- H2, about 60 min: the suite's wall time and CPU (W4), base, test and M3; in the same runs the
  local collections' pauses from `gc-log`, whose survivor-free ones give the fixed cost (E.4).
- H3, about 45 min: the heavy 1 GB session (W2), base and M3: hiccups over 50 ms inside requests,
  the local pauses' p99 and longest, the requests' latency.

*Untimed*: every count — tested stores, escapes and walk sizes, freezes by cause, the words each
site leaves global, local collections and survivors, pinned lines, F words, what each global stop
takes from space 3, the memory's peak —, W1's and W3's simulation, and the correctness runs.

**J.4 The machines.** The release machine alone is planned. The x86-64 machines are not needed for
E's four answers; one hold of about an hour there (the guard rows, base, test and M3) would give
the predicate's cost under the JIT's x86-64 templates and at many threads (ADR-033's spike read a
checked mark at +0.27 ns there against +0.40 on the release machine). Main's and the
administrator's call; not assumed.

**J.5 The estimate**: about 5 to 6 working days — the build about 3 (size L, as WS-Z3a and WS-Z3b
together: the space and the domains, the test and the walk, the local collection, the stop's take,
the JIT's predicate, the verifiers), the untimed runs and the simulation about 1, the three holds
about 1 (bookings and the quiet floor permitting), K's readings and the recommendation half a day.

**J.6 What the prototype leaves to the build's amendment**: compaction with space 3 (H), Windows'
reservation arm, weak objects and ephemerons local, Level 0 with the local space, the audit beyond
the hot primitives, (a') of E.3 unless (a)'s counts ask for it, and the executors that engage the
space (question 4 below). D193 settled the default (off, engaged by `--low-latency`) and the
not-engaged form (a mode specialisation, F.3). *Read by slice WS-Y4*: compaction with space 3 is
built (H as built); **Level 0 with the local space is not small, and stays refused** — its reading
in the notes of WS-Y4.

### K. The readings and the recommendation

Phase 2, 2026-12-15, on the measuring branch ws-y0-proto (never merged): the feature
`local-space` (macOS), the knob `MANYTALK_LOCAL=off|test|addr|on` with `MANYTALK_LOCAL_BUDGET`
(KiB), `MANYTALK_LOCAL_ATTEMPT=collect|persist|inplace` and `MANYTALK_LOCAL_FOOTPRINT`
(budgets); the checkers `MANYTALK_LOCAL_VERIFY` (I1 and the hole check) and
`MANYTALK_LOCAL_POISON`; the counts `MANYTALK_LOCAL_REPORT` and `MANYTALK_LOCAL_LOG`. The commits
named: 7bbd7ea4 (the first whole form), b39c1640 (HA's and HB's arms), 8d5da9d9 (the bitmaps),
027d9d58 (HC's arms). Untimed figures come from builds under `nice` with the machine busy; the
timed ones from three holds (K.5; `crates/mt-conformance/benches/RESULTS.md`, "WS-Y0").

**K.1 What was built, and where it departs from J.1.**

- *Departure (1): local chunks inside the active semispace*, not A's space 3. A chunk is carved off
  the semispace's bump pointer, granule-aligned (4 KiB) with a granule of padding, its words
  credited to the threshold at the carve and debited when they turn global; a table of one u32 a
  granule names the domain (0: global), bit 31 marking a chunk that holds an escaped object. The
  test reads the value's granule entry, a load, where A.4 compares the value's address with space
  3's range. *Its cost*, read in HB (the JIT): the table's load against A.4's address test (the
  `addr` configuration, nothing local) is 0 to 0.75 ns a compiled store (storeRef: test +1.75 ns at
  both layouts, addr +1.75 and +1.0); under the interpreter the two are equal within the noise (HA).
  *What the separate space would have bought*: that 0 to 0.75 ns; chunks carved back to back without
  a padding granule; no credit and debit against the global threshold for local words, so the heap
  rule and E.10's idle trigger read the semispace's words by construction; compaction (ADR-034)
  composing without the prototype's clearing after a slide; a reservation of its own, sized by
  domains × budget. With space 3 escaped words count in the heap rule at the escape, by
  construction, which removes the accounting half of K.4's footprint bias (the prototype counted
  them only at a freeze or at their domain's end); the other half, sparse pins keeping chunks out of
  the rule's sight, remains in either layout, and the footprint bound bounds it (K.4). *What it
  would cost*: that reservation and its address test on Windows (J.6), and at every stop (E.3 (a)) a
  copy out of space 3 instead of a flip that takes the chunks with the semispace. The prototype
  chose the semispace to build faster, not on a finding.
- *Departure (2): "in doubt, global" by effect category*, in place of B.2's audit: a primitive
  whose category is not Pure, ImmutableRead, ManagedReadWrite or Unclassified allocates global
  while it runs. The words it leaves global (the suite at 1 MiB): 1.25 M of 179.5 M, 0.70 %
  (diagnostics 0.75 M, authority 0.23 M, process state 0.13 M, independent creation 0.11 M,
  suspension 19 K, reflective modification 14 K, external 75); the recorded MCP session 0.25 %;
  the heavy session 12.8 K words.
- *A domain's key* is a key of its process, reset when a process is re-armed, not its pid: pids
  are reused, and a domain keyed by pid was ended by a later process's end. A domain ends where
  its process is done (its settlement), not at its `Done` step, after which a future's
  settlement runs on.
- *The attempt's entry* (D.3, E.5): the flag "nothing local since the last freeze" is kept in the
  domain across attaches and set by a global stop, and the entry's collection marks the survivors
  global in place (persist + collect). Until b39c1640 the flag was lost at every attach: 32 742 of
  the suite's 33 653 local collections were entry collections, 29 308 of them marking nothing.
  `inplace` (no collection, the chunks frozen whole) took the suite's local collections from 303
  to 87 ms but turned 9.26 M words global (0.22 M with collect) and added 3 threshold stops; E.5's
  T-local was parked by the administrator (D192).
- *The line map* (D.2): per-chunk pinned-line bitmaps kept by the escape walk (8d5da9d9). Until
  then a collection re-read every escaped range of its domain, up to its list's 65 536, about 0.5
  ms a collection in a big evaluation, whether per chunk or from one sorted list (b39c1640). With
  no list to overflow, D.3's whole freeze follows when the domain's pinned words pass the bound.
- *The footprint bound* (027d9d58): D.3's whole freeze also when a domain's chunk words pass 8
  budgets after a collection (K.4); the number is a knob for the build to tune, not a finding.
- Not built, as J.6 planned: space 3's own reservation, compaction with local chunks (the
  prototype clears the granule table after a slide), Level 0 with the local space (no domain
  is attached under `--level0`), weak objects and ephemerons local, E.3 (a').

**K.2 Correctness.**

- The image suite (2 319 passed, 135 skipped) is identical to the base build's under
  `--reference`, `--parallel --jit off` and `--parallel --jit on`, at 256 KiB, 1 MiB and 4 MiB, at
  every commit above.
- Stress (64 KiB, poisoned recycled lines, the I1 checker at every local collection and every
  domain's end, the hole check from b39c1640 on): no violation in 19 runs of the suite over the
  three executors (7bbd7ea4 6, b39c1640 3, 8d5da9d9 5, 027d9d58 5), nor in check.sh's JIT soak
  selection over seeds 1 to 20 (1 068 tests, `--parallel`, the JIT on and off; 8d5da9d9 and
  027d9d58).
- One MCP test (`testTheSeamHasNoSecondPath`) timed out at 10 s in 3 of 4 parallel stress runs on
  7bbd7ea4 and passed alone 4 of 4 under the same settings: the roadmap's "tests under load".
- Determinism (ADR-032 C.3): a deterministic doit run twice under the reference executor gives
  the same 1 415 local collections (survivors, live words, chunks, words since) and the same
  global stops. The whole suite is no such test: the base build's own runs differ in 95 of 223
  stops' copied words.
- *The I1 checker's findings* are G's added rows; two bugs came with them: the pid as a domain's
  key, and a domain ending at `Done`.
- *The latent pinning bug and the hole check.* Reviewing the line map (b39c1640) found that a
  range of escaped objects joined across two adjacent chunks pinned the first chunk's lines only.
  It cannot happen in the prototype: every chunk is carved with a granule of padding, so no two
  chunks touch (300 000 small arrays escaping one by one, the trigger, give no failure under the
  old map). That is why neither the I1 checker, which reads references and not lines, nor the
  poisoning saw it; a space carving its chunks back to back would meet it. The hole check, under
  `MANYTALK_LOCAL_VERIFY` at every local collection and independent of the map's code, fails when
  any word of a survivor, an escaped object or an inherited pin lies in a hole the collection hands
  to the allocator.

**K.3 The four questions.**

- *E.1 Copy or mark at the live bound: mark.* The heavy session's 557 bound freezes (7bbd7ea4)
  turned 278 M words (2.2 GB) global in place, none copied. WS-GC3's census model, given the
  prototype's 8 KiB size cut (`MANYTALK_M3_SIZE_CUT=1024`, the same six evaluations, order and 1
  GB), gives per big evaluation 0 global stops and 0 hiccups, 347 local collections — the
  prototype's 4 515 / 13 exactly —, 4.43 M escaped words (4.51 M without the cut) and nothing
  frozen; the build reproduces the model without the cut (4 611 local collections, 31.9 ms, 4.42
  M, 1.88 M frozen, against WS-GC3's 4 897, 29.9 ms, 4.51 M, 1.80 M). The size cut is not what
  separated prototype and model; large local objects are not the build's main question.
- *E.2 Which sites go local*: every allocation of the attached process under its own tag outside
  attempts, but objects above 1 024 words, a structured invocation's, leases', weak objects and
  the excluded classes. The words each rule leaves global (the suite at 1 MiB, 179.5 M words):
  the size cut 3.3 % (1 988 objects), attempts 1.8 %, invocations 1.3 %, the effect rule 0.70 %,
  another tag 0.48 %, no domain attached 0.13 %, leases 0.05 %; local 92.2 %. The data-building
  session's 289 M words left global are the size cut's (639 objects of about 3.6 MB: the
  dictionary's growing arrays and the queries' collected values).
- *E.3 A requested collection takes the local spaces (a)*: the suite's about 150 requested stops
  stay, 63 against 69 ms (untimed); every stop took the local chunks (the suite's 173 stops 14.2
  M chunk words, 82 K a stop). The escapes (a') would have saved after a stop were not counted.
- *E.4 A local collection's fixed cost*: untimed on 8d5da9d9, p50 1.6 µs, an empty collection
  about 1.2 µs, p99 0.17 ms; the suite's 4 328 collections 50 ms in all (7bbd7ea4: 33 653
  collections, 289 ms). HB's suite, which would have timed it, did not fit (K.5).

**K.4 The workloads, untimed** (base against M3 at 1 MiB; each replay pair run side by side, so
latency is not compared).

- The suite: threshold stops 67 to 5 (`--reference`), 65 to 6 (`--parallel` JIT off), 63 to 6
  (JIT on); 7 with the footprint bound; the requested ones about 150 either way.
- The recorded sequence (W1, the default heap): global stops 26 to 1 (base: 25 idle stops and one
  threshold stop; M3: one idle stop, E.10 counting global words), in-request 1.67 to 0 per 1 000;
  136 local collections, 0.022 ms a request (8d5da9d9), p99 0.32 ms, longest 0.41 ms. At 1 GB: 8 to
  6 stops, none inside requests either way.
- The heavy session (W2): read with its setup (the ballast's 14 evaluations and the driver's three
  requested collections), 200 to 145 in-request stops per 1 000; the replay phase alone, 100 to 0,
  and hiccups over 50 ms in 3 of 13 big evaluations to none. The first reading counted requests
  the workload does not make; the report reads the replay phase alone since. Local pauses per big
  evaluation: 94 ms (7bbd7ea4), 175 ms (b39c1640), 16.2 ms (8d5da9d9), 10.1 ms with the footprint
  bound (longest 0.07 ms); WS-GC3's model with the cut 7.1 ms. 14.1 M escapes, about 41 ns a walk.
- The data-building session (W3): in-request stops 67 to 47 per 1 000 with the footprint bound
  (027d9d58), local 0.20 ms a request, longest 0.3 ms. Without the bound the reading was 33 on
  8d5da9d9 — biased: the domain's sparse pins kept up to 17.3 M words of chunks (135 budgets),
  credited to the threshold at the carve and hidden from the heap rule while they lasted — and
  46.7 on 7bbd7ea4 and 43.3 on b39c1640, where the escaped list's overflow froze domains whole.
  The stops M3 leaves inside requests are longer: the longest 79 ms with the bound (027d9d58's
  form) and 65.9 and 55.5 ms on 8d5da9d9, against base's longest 40 ms (untimed, the pair side by
  side). WS-GC3's model read 250 to 13 on a larger run of its own, not this one.
- *A domain's footprint needs a bound of its own.* D.3 bounds pinned words, not chunk words; with
  8 budgets the largest domains held 1.2 M words (W2, W3) instead of 3.6 M and 17.3 M. D193
  adopts the bound (its freezes counted by a system counter on the browser's System view, D193
  (6)); its number is a knob for the build to tune. A build may also debit a chunk's pinned lines
  as they are pinned.

**K.5 The timed readings** (the release machine; the rule fixed first and accepted by the
integrator at 12:47; arms from `git archive`s at L0 and L1; RESULTS.md has the builds, the times,
every ratio and the robustness checks below).

- *HA, the interpreter* (2026-12-15, MEASURING 19:45:07–19:58:46 under D150's form, the floor
  coming after macOS's media analysis; the store rows first by a change made mid-hold for the time
  left, recorded with the hold): storeRef, test against base +2.3 ns a store (1.010 at both
  layouts), addr the same, M3 1.010 and 1.021, every range overlapping base's; storeOld, test
  +0.5 / +3.0 ns a store (1.002, 1.014), addr +0.5 / +1.0, M3 0 / +3.25, all overlapping; object
  and Array under M3 1.044 / 1.028 and 1.039 / 1.027 (Array apart at both layouts, both above 1.03
  at L0 alone); garbage under M3 0.71 / 0.70 (4 and 3 rounds).
- *HB, the JIT* (`run --workers 1 --jit on`; MEASURING 20:47:39–21:13:42 under D150's form): the
  test +1.75 ns a store on storeRef (1.028 at both layouts, ranges apart), storeOld +2.0 / +1.5 ns;
  addr +1.75 / +1.0 ns; M3 storeRef 1.032 at both layouts, ranges apart — **the escape test's
  price under the rule: about 2 ns a compiled store**; M3 object 1.079 / 1.062 and Array 1.073 /
  1.053, apart — the price of the route and the local collections in allocation-heavy compiled
  code, 6 to 8 %; garbage 0.62 / 0.62. Plain within 1 %; loop, send and SmallInteger run 24 to 36
  ms, where 1 ms is 3 to 4 %, so they cannot resolve 1.03 (loop's test 1.042 at L1, send 0.97 —
  faster — at both layouts, every range overlapping).
- *The night's holds* (2026-12-16, the same arms and rule, rounds ordered by the corrected form
  below; D150's form after five minutes by the administrator's grant for the night, as the
  integrator relayed it):
  - HD (`--reference`; Plain in its first part, 00:16:58–00:24:26, ended by two failed settle
    guards when macOS's media analysis came back; Plain reported on rounds 0–3, since round 4 had 4
    of its 8 configurations and its test-L1 run, read at 24.7 / 23.5 % after the first failed guard,
    was marked and not rerun — HB's precedent; the rest in HD2, 00:35:01–01:07:52): Plain under M3
    1.002 / 1.009, test 1.006 / 1.006, addr 1.004 / 1.001; loop, send, SmallInteger, Float and
    ifNotNil under M3 0.998 to 1.017 of base, test and addr within ±1.5 %; garbage, a whole row this
    time, M3 0.727 / 0.701; the suite's wall under `--reference` 52.72 / 52.87 s against M3 54.52 /
    54.56 s, 1.034 / 1.032, ranges apart, on the 3–4 rounds the deadline left (round 4 and M3-L0's
    round 3 deferred). HF (02:41:03–03:06:43 under D55's floor, floor median 2.33 %), the suite's
    wall under `--reference` on five rounds: 52.86 / 52.69 s against M3 54.50 / 54.51 s, **1.031 /
    1.034**, ranges apart.
  - HE (`--workers 1 --jit on`, 01:31:25–01:50:58): Float and ifNotNil within ±1.7 %; **the suite's
    wall under `--parallel --jit on` 30.92 / 30.88 s against M3 32.12 / 32.12 s, 1.039 / 1.040,
    ranges apart** — the mixed measure's price, the fewer threshold stops already inside it.
- *HC, the heavy 1 GB session* (MEASURING 21:32:22–22:07:38 under D55's floor; 027d9d58's
  gc-timeline builds at L0; medians of five): in-request global stops 100 to 0 per 1 000; hiccups
  over 50 ms inside requests, 3 a run (15 in 5 runs, 15 of the 65 big evaluations, 23 %), to none
  in any run; local pauses, summed, 3.98 ms a request, p99 0.044 ms, longest 0.06 ms; the runs'
  longest global stop, a median of five, 99 ms (the longest of all 107 ms) against 67 ms, outside
  requests; the requests' latency p50 19.3 against 19.5 ms, p95 10.60 against 11.17 s (+5.4 %),
  their sum 50.2 against 52.5 s (+4.6 %). The +5 % is put down to the escapes (about 14 M a run)
  and the route by inference, not measured apart. Base's three stops, 77 to 107 ms, sat inside
  big evaluations of 10.6 s, under 1 % of their latency, while M3 makes those requests 0.5 to 0.7 s
  slower. HC replays one request at a time, so it cannot show what M3 is for: a global stop
  halts every other process too (a browser, other clients), a local collection only its own.
- *The order of the rounds.* HA, HB and HC ran under a form whose reversal undid its rotation:
  base came first against test-L0 and m3-L0 in 4 of 5 rounds of HA's and HB's rows (3 of 5 for
  the other pairs), and in all 5 of HC's. The ratios at L0 under test and M3 carry that — among
  them HB's storeRef, object and Array under M3 at L0 (1.032, 1.079, 1.073) and HA's object and
  Array under M3 at L0 (1.044, 1.039) —, as does HC's +5 %; the stop counts are structural. The
  night's holds rotate by k // 2, which gives 3:2 or 2:3 for every pair over five rounds.
- *Robustness.* A rerun read at 5 % or more again was used as read: 25 of HA's 187 values, 74 of
  HB's 361, ten of HB's read at 10 % or more (jit/storeRef/addr-L0/4 at 40.5 %). With every such
  value dropped the verdicts hold: HB's storeRef under M3 1.032 / 1.032 and its object and Array
  apart as before, HA's no row above 1.03 at both layouts.
- In every hold `pmset -g log` showed no sleep or wake in the lock's window, the machine on AC.

**K.6 The recommendation, and D193 (8)'s balance.**

D193 builds M3 in this ADR's form, with phase 2's amendments: the domain keyed by its process and
ended at its settlement; persist + collect at an attempt's entry (E.5 parked, D192); per-chunk
pinned-line bitmaps; the footprint bound beside D.3's (D193 (2), (6)); G's added escapes; the I1
checker and the hole check in the heap verifier; behind `--low-latency`, off by default (D193
(4)), with its budget `--gc-local-budget` (D193 (1)). *The space*: A.4's space 3, the form D193
accepted, recommended over the prototype's chunks in the semispace on S2's corrected reasoning
(K.1): space 3 gives escaped words back to the heap rule at the escape, by construction, where the
prototype counted them only at a freeze or a domain's end; its test saves 0 to 0.75 ns a compiled
store; and the sparse pins' fragmentation is bounded by the footprint bound in either layout
(K.4). The build revisits the layout only on a reading, as an amendment.

*The balance in D193 (8)'s form* (the readings advise against the build only where its total gain
falls below twice its total cost), per workload, with what is measured on which:

- *The rows* (one row a program shape, gain and cost on different rows): allocation of objects
  that live costs 6 to 8 % compiled (object, Array) and 3 to 4 % interpreted (at L0; L1 below 1.03);
  allocation of garbage gains 38 % compiled and 27 to 30 % interpreted; a store costs about 2 ns
  compiled (3 % of a store-bound loop) and 1 % interpreted, with no gain; the other rows are level.
  The administrator's 1:5 is garbage's gain against the allocation rows' cost: a ratio of
  different rows, not one program's.
- *The suite's wall* (the one mixed measure of a whole program set): **+3.1 / +3.4 % under
  `--reference` (HF, five rounds) and +3.9 / +4.0 % under `--parallel --jit on`, with no gain in
  wall time** — the threshold stops it removes (63 to 6, about 0.6 ms each) are already inside it.
  On throughput alone it falls short of (8)'s 1:2: no throughput gain against 3–4 %. M3's gain on
  the suite is in pauses, which the wall does not count.
- *HC*: the cost measured, about 5 % on a big evaluation's latency (possibly order-affected, K.5);
  the gain, that a global stop of 77 to 107 ms no longer halts every other process, not measured —
  HC runs one request at a time, and within it the removed stops are under 1 % of a request.
- *W3* (untimed): in-request stops 67 to 47 per 1 000, but the stops left are longer (79 ms
  against base's 40 ms) — gain and cost on one workload, neither timed.
- *W1* (untimed): in-request stops 1.67 to 0 per 1 000, idle stops 25 to 1; its costs not read.

So the gain M3 is built for is measured where it shows: HC's timed hold read in-request global
stops 100 to 0 per 1 000 and hiccups over 50 ms 15 to 0; what is not measured is its worth to the
other processes a global stop halts. The one throughput measure of a whole program set shows a cost
of 3 to 4 % without a throughput gain. Under D193 (5) that cost is paid only with `--low-latency`,
provided the off form specialises (F.3: `test`, the predicate with nothing local, reads 1.028
compiled). Whether the latency gain is worth a 3–4 % throughput cost with the switch on is the
administrator's judgment under D193 (7) and (8); the readings do not settle it. Before the build:
B.2's audit of the hot primitives (the effect rule leaves 0.7 % global and is a stopgap) and, if
wanted, J.4's hour on x86-64, which needs the x86-64 predicate first.

**K.7 The build's readings beside the prototype's** (slice WS-Y6, the night of 2026-12-16 to 17;
`crates/mt-conformance/benches/RESULTS.md`, "WS-Y6", has the rule, the builds, the holds and every
ratio). The build on m3 7a94c5d6 (its code 2f4909d9's: WS-Y1 to WS-Y5) against main deb0ea59, on
the release machine, nine holds under D55's floor, two of them ended by the system's own work (an
application's update, Spotlight's indexing; the rows run whole before the first failed guard kept,
as WS-Y0's HD).

- *The off form against main, D195 (4)'s merge condition, as the administrator's decision D196
  ("no more than 1 % slower than main with the switch off") makes it precise* — ADR-030 question
  8's form: the median over ADR-029 G.2's five placements (L0, L1, `placement-2` to `-4`) of the
  geometric mean of m3's time over main's on eighteen rows (WS-Y0's eleven and seven of the paths
  WS-Y4's item 5 (a) lists: an Array `at:put:` of SmallIntegers, `OrderedCollection add:`,
  `StringBuilder nextPut:`, `shallowCopy`, a shared region's `shallowCopy`, `instanceVariableNames`,
  a safe callable's invocation), and of the reference suite's wall: **the interpreter 1.0029, the
  JIT 1.0079, the reference suite 1.0025** — each at or below 1.010: **the off form passes D196**.
  No row lies above 1 + its spread at three or more placements. The off form reads 0.3 % slower
  interpreted and 0.8 % compiled; the listings (WS-Y2 to WS-Y4) found no added instruction on the
  off twins' hot paths, so what is left is the 3.7 % larger text's placement and the paths still
  testing the switch.
- *The on form's rows* (`--low-latency` against the off form, L0 / L1), the prototype's K.5 beside
  them:

  | row | build, interpreted (`--reference`) | prototype, interpreted (HA, HD) | build, compiled | prototype, compiled (HB) |
  |---|---|---|---|---|
  | storeRef | 1.022 / 1.015 | 1.010 / 1.021 | **1.057 / 1.053** | 1.032 / 1.032 |
  | storeOld | 1.007 / 1.016 | 1.000 / 1.015 | 1.057 / 1.049 | 1.024 / 1.020 |
  | object | 1.075 / 1.067 | 1.044 / 1.028 | 1.137 / 1.145 | 1.079 / 1.062 |
  | Array | 1.051 / 1.053 | 1.039 / 1.027 | 1.124 / 1.121 | 1.073 / 1.053 |
  | garbage | 0.845 / 0.831 | 0.727 / 0.701 | 0.675 / 0.675 | 0.621 / 0.621 |
  | actor (80 000 turns) | 1.153 / 1.153 | – | 1.169 / 1.169 | – |
  | the suite's wall | 1.027 / 1.032 (`--reference`) | 1.031 / 1.034 (HF) | 1.073 / 1.075 (`--parallel --jit on`) | 1.039 / 1.040 (HE) |

  The store test costs about 3.3 ns a compiled store (D193 (5)'s 5 % passed on storeRef at both
  layouts, flagged), an allocation about 9 ns an object in either executor: the allocation's own
  path under the switch (the on twin's `basicNew` and `new:` through B.1's route out of line), not
  the local collections, which took 0.3 to 1.6 ms of those rows' 19 to 38 ms (untimed counts, the
  bounded look). An actor's turn costs 15 to 17 % (its domain lives one turn, departure F3).
- *The latency* (Hold C: WS-Y0's HC session with a concurrent client polling the browser tools'
  WebSocket five times a second): in-request global stops 133 to 33 per 1 000, hiccups over 50 ms
  inside requests 15 to 0 over five runs, the longest stop 79 to 41 ms; the concurrent client's
  requests met by a global stop 2.4 per 1 000 to none (7 of its 9 over 50 ms), its p50 / p95 / p99
  23 / 24 / 25 ms either way (a stop meets 0.24 % of them, below p99); the big evaluations about 5 %
  slower (the prototype's 4.6 %); local collections 19 259 a run, 304 ms in all, the longest 0.15
  ms.

*D193 (8)'s balance restated with the build's readings.* Without the switch nothing measurable is
paid (D196 met). With it: **the gain** is latency — no global stop over 50 ms inside a request of
the heavy session, none meeting the concurrent client, the longest stop halved —, and garbage-heavy
code 15 to 33 % faster; **the cost** is throughput — the suite's wall 2.7 to 3.2 % under the
reference executor (the prototype's 3.1 to 3.4 %) and 7.4 % under `--parallel --jit on` (the
prototype's 3.9 to 4.0 %), live allocation 5 to 15 %, stores 1.5 to 5.7 %, actor turns 15 to 17 %,
a big evaluation 5 %. On the one mixed throughput measure, the suite's wall, the switch gains no
throughput against a cost of 3 to 7 %, so D193 (8)'s 1:2 is not met on throughput, as at K.6; what
it buys is the pauses, whose worth to the processes a global stop would halt is not a throughput
number. The cost is paid only with `--low-latency` (D193 (5), D196). Whether the latency is worth
it with the switch on stays the administrator's judgment, as at K.6. The readings name where the
build's on form costs more than the prototype's — the allocation's route (about 9 ns an object),
the compiled store test (about 3.3 ns against the prototype's 2), an actor's turn, the parallel
suite — for a later slice to take, if wanted.

**K.8 The follow-up** (slice WS-Y7, 2026-12-17; the administrator's decision D197 (3); the notes of
WS-Y7 have the findings and the untimed counts, `crates/mt-conformance/benches/RESULTS.md`, "WS-Y7",
the rule, the builds and every ratio). ws-y7 bb9ac76c on the release machine. **Both holds ran
under D150's 10 % form**: H1 (MEASURING 12:20:52–12:53:03) after a wait from 10:55 (macOS's media
analysis, system intelligence, the machine in use; the load median 8.0 %; 253 of its 258 second
tries read at 5 % or more again), H2 (13:09:09–13:56:36) in that form from its start on the
integrator's grant (the day's background 6–8 %; the load median 10.0 %, the parallel suite's own
included), so every ratio carries that caveat. `--reference`'s actor, ivarRef and ivarOld are
H2's, the rest of hold (a) H1's.

- *The on form's rows* (`--low-latency` over the off form, L0 / L1), WS-Y6's build (K.7) and the
  prototype's (K.5) beside them:

  | row | ws-y7, `--reference` | WS-Y6 | ws-y7, the JIT | WS-Y6 | prototype, the JIT (HB) |
  |---|---|---|---|---|---|
  | storeRef | 1.007 / 1.009 | 1.022 / 1.015 | **1.024 / 1.016** | 1.057 / 1.053 | 1.032 / 1.032 |
  | storeOld | 1.002 / 1.015 | 1.007 / 1.016 | 1.008 / 1.004 | 1.057 / 1.049 | 1.024 / 1.020 |
  | ivarRef (a compiled store) | 1.015 / 1.029 | – | **1.046 / 1.046** | – | – |
  | ivarOld | 1.005 / 1.012 | – | 1.000 / 1.000 | – | – |
  | object | 1.016 / 1.012 | 1.075 / 1.067 | **1.038 / 1.015** | 1.137 / 1.145 | 1.079 / 1.062 |
  | Array | 1.012 / 1.015 | 1.051 / 1.053 | **1.013 / 1.006** | 1.124 / 1.121 | 1.073 / 1.053 |
  | garbage | 0.770 / 0.773 | 0.845 / 0.831 | 0.664 / 0.654 | 0.675 / 0.675 | 0.621 / 0.621 |
  | actor | 1.071 / 1.075 | 1.153 / 1.153 | 1.077 / 1.066 | 1.169 / 1.169 | – |

- *The gates* (the slice's brief and the integrator's addition): storeRef, ivarRef and ivarOld
  at most D193 (5)'s 1.05 at both layouts under the JIT — met (ivarRef within a tick of the clock
  of it); object and Array below WS-Y6's at both layouts in both executors — met, and below the
  prototype's. storeRef's price was the on twin's primitive call, not compiled code's predicate
  (the notes, item 1); what compiled code's predicate costs, ivarRef reads: about 0.5 ns a store,
  4.6 %, on a loop of 11 ns a store.
- *An actor's turn*: 1.077 / 1.066 under the JIT and 1.071 / 1.075 under `--reference`, apart, where
  1.169 / 1.169 and 1.153 / 1.153 — its cost about halved; the attach and detach of each quantum
  and the domain's life of one turn (F3) are left for a later slice.
- *The off form under `--parallel --jit on`* (D197 (3); H2): ws-y7 without the switch over main
  before the young space (deb0ea59), the suite's wall, each pair whole: L0 1.0094, L1 1.0049, P2
  1.0114, P3 1.0110 (apart), P4 1.0076 — **M 1.0094**, within D196's 1 % (WS-Y6's 1.010 and
  1.008 at L0 and L1). The off form's code is main's by listing, so this reads the young space's
  off form as merged.

*D193 (8)'s balance restated.* Without the switch the young space costs what D196 accepted: under
one per cent (M 1.0094 under the parallel suite; the off twins' listings main's, the JIT's off
digest unchanged). With it, **the gain** is K.7's latency — no global stop over 50 ms inside a
request of the heavy session, none meeting the concurrent client, the longest stop halved —, and
garbage-heavy code takes 23 to 35 % less time (K.7: 15 to 33 %); **the cost**, read again here: a
store through a primitive (storeRef) 0.7 to 2.4 % where K.7 read 1.5 to 5.7 % (storeOld 0.2 to 1.5
%), a compiled instance-variable store (a new row) 1.5 to 4.6 %, live allocation 0.6 to 3.8 % where
5 to 15 %, an actor's turn 6.6 to 7.7 % where 15 to 17 %. The suite's wall with the switch (K.7: 2.7
to 3.2 % under the reference executor, 7.4 % under `--parallel --jit on`) was not read again — the
slice's rule read the off form there —; the rows that drove it now cost a few per cent at most.
D193 (8)'s 1:2 stays a question of what the pauses are worth, as at K.6 and K.7, with a smaller cost
on the other side.

## Consequences

- With `--low-latency`, a process's own garbage is collected by that process alone, and the
  stop-the-world collector runs for what processes share and keep: rarer stops, as long as today's.
- Every reference store pays a test where it is engaged; ADR-033's store site gets its post-write
  body, and the JIT's helper emits it.
- The collector gains a fourth space, a registry column and an invariant (I1) that the verifiers
  check; "in doubt, global" keeps every unaudited path on today's collector.

## Amendments to earlier records (each by the slice that builds it)

- **ADR-030**: D is revisited here (a note; the record stays parked, D84, D93); J.4 (a) built for
  M3 (a note; applied by slice WS-Y2).
- **ADR-033**: B's post-write half takes C.3's predicate (the local space in the young zone's
  place); A.2's numbering's space 3 taken (applied by slice WS-Y2: (i) inline, the out-of-line
  path's entry, the store forms).
- **ADR-036**: B.5's `emit_ref_store` emits the predicate; B.7 unchanged (D.5) (applied by slice
  WS-Y2: arm64's predicate, x86-64's out-of-line form until WS-Y5; (ii) on arm64 by WS-Y3; x86-64's
  predicate, (i) and (ii), by WS-Y5).
- **ADR-032**: E's readings on the global words; the copy takes space 3 (E.3); E.10 on the global
  words.
- **ADR-034**: compaction with space 3 (H).
- **ADR-011**: WS-K91's note answered: shared environments are built global (B.3).
- **ADR-015**: rows for the local space (written by its domain's running worker alone), the chunk
  owner's publication before any reference into a chunk, and the escape's bits before the store
  that publishes the reference.
- **ADR-005**: no change (H).

## Open questions (the administrator's; with the prototype's readings)

1. **The unit and the budget**: answered by D193 (1): the allocation domain (A.1), 1 MiB by
   default, `--gc-local-budget`.
2. **Escapes in place and non-moving local collections** (C.2, D.5), the freeze in place (E.1):
   answered by D193 (2): "I confirm the 'escaped' bit and the freeze".
3. **Every global stop takes the local spaces** (E.3 (a)), and `collectLocalGarbage`: answered by
   D193 (3): (a), and `collectLocalGarbage` is offered.
4. **Which executors engage it**: answered by D195 (2) (2026-12-16): every executor — the
   reference executor, the interpreter and the JIT — honours `--low-latency`, the reference
   executor's local collections falling at exact counts, and one gate leg runs with the switch on;
   D193 (4) settled the default (off, engaged by `--low-latency`). Built by slice WS-Y2 (F.3 as
   built): `scripts/check.sh` runs the image suite with the switch under all three, each paired
   with the reference executor's run without it, the differential's oracle.
5. **The per-store cost's tolerance**: answered by D193 (5) and (8): up to 5 % on store-bound code
   with `--low-latency`, nothing measurable without it; the build as a whole weighed gain against
   cost, advised against only where its total gain falls below twice its total cost (K.6).

## Implementation notes of slice WS-Y2 (the switch, the store's post-write half; D195; 2026-12-16)

On branch ws-y2 from m3 (main deb0ea59 with D195's record); F.3 as built has the design and the
off form's proof, question 4 the executors. What the slice built, by crate:

- **`mt-heap`**: `HeapConfig::low_latency` and `SharedHeap::low_latency`; the module `local` —
  `LOCAL_SPACE`, the store forms (`StoreForm`: `Unengaged`, `Engaged`, `ByFlag`), `DomainId`,
  C.3's (i) inline and the cold out-of-line path, its entries counted for the tests
  (`local_slow_paths`), the running domain on the worker's handle; the store site generic over
  the form (`store_site::<F>`, `set_slot_in::<F>`, `Heap::set_slot_as::<F>`), the three physical
  stores `ByFlag`'s, a compare-exchange's half before the exchange.
- **`mt-authority`**: `write_slot_as`, `write_slot_resolving_as`, `write_binding_as`,
  `write_slot_trusted_as`, `write_owned_slot_trusted_as`, `write_bookkeeping_slot_trusted_as`; the
  old names `ByFlag`'s.
- **`mt-interp`**: `Mode::Store` and `Mode::LOW_LATENCY`; `PlainLowLatency`; `run_for`'s
  `run_low_latency`, `Interpreter::step`'s and `send`'s choice; the bytecodes' stores in their
  mode's form (`exec`, `does_not_understand`, `runtime`'s `_as` forms); `materialise`,
  `create_block` and `write_temp` with a function per form (`*_unengaged`, `*_engaged`, the old
  name `ByFlag`'s as every old name, `*_in::<F>` choosing); a return's `pc` store `Unengaged` in
  every mode (C.5); the JIT's region given the heap's switch where a worker makes its JIT;
  `run_level0`'s assertion that Level 0 never runs over a heap with the switch; the on twin's
  quanta counted (`low_latency_quanta`, in `MANYTALK_JIT_STATS`' line); the hot store primitives
  (`basicAt:put:`, `instVarAt:put:`, the string builder's, `contextTempAt:put:`, `signal`) in
  their mode's form, the registry's second table for the on twin (`LOW_LATENCY_FUNS`,
  `PrimitiveRegistry::entry_low_latency`) and `send_at`'s choice of it by `Mode::LOW_LATENCY`.
- **`mt-jit`**: `Region::set_low_latency`, `compile_as(…, local)`, arm64's `local_predicate`,
  x86-64's out-of-line form, `emit_immediate_store`; the context's `local_base`; the stores
  compiled under the switch counted (`Stats::local_stores`).
- **`manytalk`**: `--low-latency` for `run`, `test`, `serve`, `verify --fixpoint` and `mcp`, refused
  with either Level 0 form and by `build`; `RuntimeOptions::low_latency` into the heap's
  configuration.

**Tests**: `mt-heap`'s `local::tests` (each form against the switch, (i)'s bounds, the
compare-exchange); `mt-jit`'s `the_off_emission_is_the_emitters_before_the_switch` (the digest at
the base) and `the_low_latency_emission_tests_every_reference_store`; `mt-interp`'s
`tests/low_latency.rs` (every executor with and without the switch: the bytecodes' stores, the
primitives', references passing inline; compiled stores missing to the twin); `manytalk`'s
`the_low_latency_switch_is_parsed_for_the_sessions_and_refused_with_level0`.

**The gate's legs** (`scripts/check.sh`): F.3 as built; the slice's last check passed on 8f4c0793
(the review RV-Y2's fixes rebased onto m3; 12:18:47 to 12:24:18; 5d2a3fd7's before it, 10:49:01 to
10:54:28), the three legs paired with the oracle and the JIT's leg entering compiled code, in
attempts too.

**Open for WS-Y3**: `InAttempt`'s want of a twin rests on four conditions (the review RV-Y2):
(1) the freeze at every way into `Process.txn` — an attempt's entry, a nested `atomicNested:`
layer's label, a retry, a family member's activation (`activate_member_entry`); (2) B.1's
"outside an attempt" tested on the process's open attempt, so that C.6's allocations
`outside_attempt` (`alloc.rs`) go global while an attempt runs; (3) never E.5's T-local without a
twin; (4) a verifying build in which an `Unengaged` store with the switch on asserts that its
value is no plain local object. Beside them C.4's Rust channels — the boundary engine's
crossings, settlement, IDs and completion, reflection across processes —, which this slice left as
they were; (ii) inline with space 3's chunk table and its granule, in the on twin
and in compiled code (the context's register for the running domain beside `local_base`); the
running domain attached where a quantum starts, the reference executor's included; the
out-of-line path's walk; whether `set_slot_seqcst`'s stores may be `Unengaged` — a shared
location takes only values that pass the sharing check, which no plain local object passes, so
its `ByFlag` test is conservative (the I1 checker can confirm it); a row whose function comes to
store in its mode's form is listed in `LOW_LATENCY_FUNS` (its test holds the table to the list,
not the functions to it). **Open for WS-Y5**: x86-64's inline predicate in
place of the out-of-line form, and the run of the x86-64 legs (the JIT's on form there has run
only as emission on the Mac). *Built by WS-Y5* (F.3's JIT bullet; ADR-036's notes of WS-Y5); the
x86-64 legs ran on 2026-12-16 on the administrator's Windows machine and the Linux machine
(ADR-036's notes of WS-Y5, as run).

## Implementation notes of slice WS-Y3 (the space, its domains, its collections; 2026-12-16)

On branch ws-y3 from m3 (91f4966f: WS-Y1 and WS-Y2 on main deb0ea59). What the slice built, by
crate:

- **`mt-heap`** (`local`): space 3 reserved under the switch alone (A.4 as built), its owner table
  (a word a granule: the domain's number, LX, F), its escaped and mark bitmaps and its pinned-line
  bitmap carved in step, the pool of free chunks; domains in a registry sharded by pid, attached to
  a worker's thread for the on twin's quantum (`Heap::local_attach`, `local_detach`), bumping
  through holes, pooled chunks and fresh chunks (a granule first, doubling to the budget), the 8 KiB
  cut; C.3's (ii) inline in the `Engaged` form, the out-of-line path's escape walk in place with a
  stack reserved in the record (65 536 entries; its overflow freezes whole), escaped words debited
  from the threshold at the escape (build notes 3); the local collection (D.2) non-moving, from the
  roots the interpreter lends, its line maps from the pins and the survivors, holes opened by a
  filler header (or poisoned), free chunks pooled; the live bound (four budgets) and the footprint
  bound (eight, `MANYTALK_LOCAL_FOOTPRINT`) freezing in place, counted by cause; every global stop
  copying with space 3 as a from-space and emptying it (E.3 (a)); the counters
  (`LocalCounters`, `MANYTALK_LOCAL_REPORT`, the words each rule leaves global); the checks
  (`MANYTALK_LOCAL_VERIFY`: escaped objects' referents, the hole check; `heap-verify`'s assertion
  on `Unengaged` stores, RV-Y2's condition (d)). The settings reach the heap through
  `with_local_config`, not `HeapConfig`, which the shared heap holds: a field there moved the
  allocation path's offsets.
- **`mt-interp`** (`local_route`): `Interpreter::alloc`'s one test of the switch, the mode paths'
  `alloc_as::<Mode::Store>` (the off form `alloc_unengaged`, main's `alloc`); B.1's route with
  its reasons; the due collection and its roots (the process, `scratch`, `pinned`, `parked`), the
  I1 check over the holders outside them first under `MANYTALK_LOCAL_VERIFY` (the world, the
  authority tables, the ledger, the scheduler's processes); the row's `EscapeClass` around
  `send_at`'s call in the on twin (`EscapeArgs` escapes first, `Freeze` freezes by marking and
  blocks the route while the row runs), a native step's freeze out of line
  (`step_native_low_latency`, `BuildDictionary`'s steps excepted); the freeze at every way into an
  attempt (`run_in_attempt`, the `InAttempt` step, the quantum that opened one; RV-Y2's (a)), the
  route tested on the process's open attempt ((b)), no collect-at-end ((c)); the crossings'
  escapes (the ledger's accepted messages, records and scopes, a spawned process's roots and
  `Init` behaviour, a settled value), the domain's end at settlement; `collectLocalGarbage`
  (safe) and `localSpace`; the String positions' epoch; the retention check
  (`MANYTALK_LOCAL_RETAIN=N`, every N-th safe row's call).
- **`mt-authority`**: the boundary engine's validations escape their root first (C.4).
- **`mt-jit`**: `locate`'s span of four spaces in code compiled under the switch, arm64's (ii)
  inline (ADR-036's notes of WS-Y3).
- **`manytalk`**: `--gc-local-budget` and `MANYTALK_GC_LOCAL_BUDGET`; `--gc-compact always`
  refused with the switch, every collection copying under it.

**Departures.** (1) *The domain's key is its process's pid while the process lives*, not a key of
its own: a field in `Process` moved the off twins' offsets (the layout probes), and pids are
fresh for every process but a host's re-armed one (`Scheduler::spawn`), whose every life ends
its domain at its settlement before the next begins — K.1's failure (a later life ending an
earlier one's domain) needs two lives at once, which a pid does not have. (2) *No compaction or
re-form under the switch* (H): WS-Y4's. (3) *Every freeze by marking is a local collection*:
the counters count them among the collections, and the reasons apart (`freeze_*`). (4) *The
Windows arm* (the space committed as it is carved) is compiled and linted here, not yet run
(the evening window's, with WS-Y5's x86-64 predicate). *Run* on 2026-12-16 with WS-Y5's: mt-heap's
18 local-space tests and the image suite's `--low-latency` legs on the administrator's Windows
machine, every leg's local space allocated locally with no violation (ADR-036's notes of WS-Y5).

**The merge gates** (untimed, on the Mac, 2026-12-16; the image suite's 2 461 tests, each run paired
with the reference executor's run without the switch, `tools/level0_diff.py results`): (1) the suite
under the switch in the reference executor, the interpreter and the JIT at 256 KiB, 1 MiB and 4 MiB:
nine runs, every outcome the oracle's; (2) the same three with `MANYTALK_LOCAL_STRESS=1000`,
poisoned lines, `MANYTALK_LOCAL_VERIFY` and `MANYTALK_LOCAL_RETAIN=97`: every outcome the oracle's,
no violation; the JIT soak's selection over seeds 1 to 20 with the switch and the checks: 1 071
outcomes the oracle's; the interpreter's leg under the verifying binary (`heap-verify`'s assertion):
no violation; (3) the safe rows' probes with every check on and the retention check at every call
(`young_space_audit.rs`): no violation; (4) RV-Y1's String case in the three executors
(`low_latency.rs`): `s2 at: 30` answers $b, 'é' with the epoch removed; (5) a doit run twice under
the reference executor at 256 KiB: the same counters, local collections (409) and global stops among
them; (6) the off form against main deb0ea59 at L0 and L1: `step::<Plain>` and `send_at::<Plain>`
identical, the hot store primitives but for the span check, the raw call targets WS-Y2's renames and
`alloc_unengaged`; the JIT's off digest unchanged.

**The counts beside the prototype's** (K.3, K.4; the suite at 1 MiB, `--reference`): local words
94 M (the prototype's suite 165 M of 179.5 M); local collections 223 855, of them 223 629 freezes
by marking — 130 348 before a `Freeze` row (`actorSpawn` 16.7 K, `futureValue` 14.7 K,
`actorState` 8.2 K, `atomicRun` 7.6 K, `objectIsReadOnly` 7.1 K, `childCreate` 6.5 K,
`transactionIsActive` 5.8 K the most) and 93 281 before a native step (2.9 K in the parallel
executor) — and 226 at the budget or on request (the prototype's 4 328, 50 ms), 479 ms in all, the
longest 0.96 ms; escaped words 37 M (40 % of the local words), live-bound freezes 14, footprint 0;
global stops by cause (`gc-log`) 67 threshold, 151 requested without the switch and 97 and 149
with it (the prototype's 67 to 5). **The departure** is the `Freeze` class's freeze by marking: the
prototype allocated global while an unaudited row ran and froze nothing, the build freezes the
domain before each such row (B.2, D.2 as written), so most survivors escape in place, their
words count against the threshold at the escape (build notes 3) and a domain's end freezes its LX
chunks whole; the local space then saves fewer threshold stops than it causes. The levers, for
WS-Y4 and the administrator: the audit of the rows the freezes come from (most are reads), a
native step's class read per kind as `BuildDictionary`'s was, and the domain's end crediting a
frozen chunk's dead words back at the next stop rather than at the end.

## Implementation notes of slice WS-Y3b (gate 7's departure, RV-Y3's findings; 2026-12-16)

On branch ws-y3 after aacf9b23 (WS-Y3, reviewed by RV-Y3). The goal, the integrator's: the switch
pays for itself again — the suite's threshold stops at 1 MiB near the prototype's, the freezes by
marking down by an order of magnitude, W1's global stops near the prototype's one — with every
`Freeze` row keeping its meaning (a freeze and global allocation while it runs).

**What drove the departure, by lever.** (f) *The tag rule's 67 M words were the frames'
Contexts* (class 49, `Tag::RUNTIME`, the request's runtime flag clear: `materialise` asks
without `for_runtime`, which WS-Y3's route required); every store of a local object into a
captured temporary escaped it, 37 M words in all. B.1 as amended routes them; local words 94 M to
162 M, escaped words 37 M to 5.0 M. (a) *The audit* (B.2 as amended): 47 more safe rows read by
WS-Y1's rule, each with a probe in `young_space_audit.rs` under the retention check and the
checks, and the class **handover** for six rows that hand other processes their closures (the
creations with the creator's dynamic bindings, which escape first) and allocate global while they
run, no freeze. (b) *The native steps per kind*: the reference executor's 93 K freezes before a
native step against the parallel executor's 2.9 K were its parked sends' reissues (`Resend`):
counted by kind with something allocated since the last freeze, 113 903 under `--reference`
against 21 797 under `--parallel --jit off` — on one worker a send that waits (a future's value,
an actor's reply) parks and is reissued far more often than where the awaited process ran
meanwhile on another worker —, beside 6 110 handler searches in both and `BuildDictionary`'s
395 K steps (safe since WS-Y1); those kinds move their own process's frames and now run as the
bytecodes do (90 native freezes remain). (c) *Creations* are
**handover**: `childCreate`, `actorSpawn`, `scopeFork` (and `actorClose`, `sharedStorageCreate`,
`regionCreate`). (d) *`atomicRun`*: the quiet flag lives in the domain's record, which attaches and
detaches carry (K.1's bug is absent); the row's freeze leaves the domain quiet, so the attempt's
own entry freezes nothing (no `attemptEntry` freeze in the suite); 7 404 row freezes, fewer than
144 of them empty. (e) *The domain's end*: the suite's 65 416 domain ends froze 157 M words of
chunks with an escaped object whole, 76 M of them debited past the allowance — after (f) the
threshold stops' main cause. Built not as a credit at the stop but as **orphans** (C.4 as
amended): an ended domain's chunk with a pinned line stays F until the next domain that needs a
chunk adopts it, its free lines that domain's holes; nothing is debited at the ends now (51 852
adoptions; chunks carved 31 315 to 5 537). Its cost: an adopter's objects in a granule whose
owner entry carries LX take the store's out-of-line path, which answers there (C.3 (ii) compares
the whole entry): the suite's out-of-line entries 8.6 M to 18.2 M. An escaped-bit test in the
inline predicate would take them back, for WS-Y4's timed holds to weigh.

**The counts** (the suite at 1 MiB, untimed; `gc-log` for the stops, `MANYTALK_LOCAL_REPORT` for
the rest; before = WS-Y3 on aacf9b23):

| | WS-Y3, `--reference` | WS-Y3b, `--reference` | `--parallel --jit off` | `--parallel --jit on` |
|---|---|---|---|---|
| threshold stops (base 67, the prototype's 5) | 97 | 7 | 8 | 8 |
| requested, runner, compacting stops | 149, 4, 2 | 151, 4, 2 | 146, 4, 2 | 146, 4, 2 |
| local words | 94 M | 162 M | 151 M | 151 M |
| local collections | 223 855 | 23 795 | 23 869 | 23 881 |
| freezes before a row | 130 348 | 22 970 | 23 129 | 23 139 |
| freezes before a native step | 93 281 | 90 | 89 | 89 |
| escaped words | 37 M (40 %) | 5.0 M (3.1 %) | 4.9 M | 4.9 M |

With the last six rows audited (`processAwaitEvent`, the four host rows and `transferState`;
after the table's runs), `--reference`: freezes by marking 22 650 — 22 559 before a row, 90
before a native step, 1 at the footprint bound — against WS-Y3's 223 629 (9.9 times fewer), local
collections 23 362 against 223 855; what remains is mostly `atomicRun`'s, whose attempt's entry
freezes in any case (D.3), and rows of categories the audit leaves (authority, reflective
modification, code). The freezes by row at the table's runs (`--reference`): `atomicRun` 7 404,
`allocationDomainSelect` 2 390, `behaviorModifyOf` 1 343, `globalAtPut` 1 276, `sharedWatchCell`
856, `compiledMethodAssemble` 765, `transferClaim` 637, `transferState` 629, the rest under 520
each; the empty ones 5 119 (`globalAtPut` 1 255, `behaviorModifyOf` 942, `transferState` 626,
`transferClaim` 611). The words still global by rule: objects past 8 KiB 10.1 M, the execution's own
2.3 M, a blocked route (a `Freeze` or handover row running) 1.7 M, an attempt's 1.7 M.

**The merge gates again** (untimed, on the Mac, 2026-12-16; on 0da20b2c — the stress runs and the
soak on a build with or without 01bd98f4's idle reading, rebuilt as they started; its five rows
after them; `scripts/check.sh` on the final commit): (1) the nine runs (three executors at 256 KiB,
1 MiB and 4 MiB) paired with the reference executor's run without the switch: every outcome the
oracle's; (2) the three stress runs (`MANYTALK_LOCAL_STRESS=1000`, poisoned lines,
`MANYTALK_LOCAL_VERIFY` with H's new scan, `MANYTALK_LOCAL_RETAIN=97`): every outcome the oracle's,
no violation, `foreign=0`; the JIT soak's selection over seeds 1 to 20 under the checks: 1 071
outcomes the oracle's; the reference executor at `MANYTALK_LOCAL_STRESS=7` with poisoned lines:
every outcome the oracle's (124 s); (3) `young_space_audit.rs`: the 46 new probes, the handovers
under the checks, the ceiling's case; (4) RV-Y1's String case in the three executors; (5) the
determinism doit twice at 256 KiB: the same counters (199 local collections, 44 domains) but the
times; (6) the off form against main deb0ea59: `step::<Plain>` and `send_at::<Plain>` identical at
L0 and L1, every listed function's verdict at L0 as at WS-Y3; at L1 `create_block` and `materialise`
identical (placement differences at WS-Y3), `step_structured_join` 215 instructions (WS-Y3's 214,
main's 209), `primitives::fault` 65 (68, 67). `idle.rs` and `local.rs`, 01bd98f4's, hold none of the
listed functions.

**W1** (the administrator's recorded MCP sequence, 607 requests from the 1 000th, the prototype's
parameters: `--workers 4 --jit on`, 1 MiB; no request failed in any run). *First reading*, the
build before its last two changes, beside WS-Y3's replay and the prototype's (K.4): global stops 4
threshold and 2 requested — WS-Y3's 24 threshold, 1 idle and 2 requested, the base's 25 idle and 1
threshold, the prototype's 1 —; local words 33.5 M (22.0 M; the prototype's 34.5 M); local
collections 7 555 (26 899; the prototype's 136); escaped words 2.1 M (8.1 M; the prototype's
0.76 M); the words the tag rule kept global 1 152 (11.5 M: the Contexts); freezes before a row
7 522 (`processAwaitEvent` 1 287, `sourcesDiverged` 1 179, `fileAppend` 662, `sourcesCompare` 610,
`stdioWriteLine` 607), none before a native step; 14 971 orphans adopted, nothing debited at the
ends. *The idle trigger*: none of its stops under the switch, because E.10's reading counted the
words allocated in global chunks alone — under the switch a few a request — while the escapes
lowered the threshold to a stop inside a request; the reading now adds the words the local space
debited since the last stop (ADR-032's note of WS-Y3b), and those five rows are audited safe.
*Second reading*, base (the same binary without the switch) and the build side by side, each
stop's end in wall-clock time against each request's send and reply (`gc-log` with a wall-clock
field and the replay's wall-clock stamps, a measuring patch of this reading alone): the base 30
stops — the setup's 4 inside its first request (`open_workspace`: two at the image's load, two
requested; 3.7 to 6.4 ms), 1 threshold stop inside request 120 (0.63 ms; 1.65 a 1 000 requests,
K.4's 1.67), 25 idle stops in gaps (0.48 to 6.2 ms) —; the build 6 — the setup's same 4, none
inside a later request, 2 idle in gaps (4.2 and 0.68 ms) —; local collections 3 292, escaped
words 1.0 M, freezes before a row 3 177, the out-of-line path's entries 4.2 M.

**RV-Y3's notes on Contexts.** (1) *Escaped Contexts*: measured, not seen — escaped words fell to
3.1 % of the local words with the Contexts local. (4) The route's attached-domain test stays for
them (B.1 as amended). (5) `validate` escapes its root before any test may refuse it (C.4; WS-Y3).
(7) *A deep recursion through a `Freeze` row*: a block recursing to depth n, each level
allocating and calling `globalAtPut`, collects in 13, 56, 214 and 624 ms over 1 000 to 8 000
levels — quadratic, with or without materialised Contexts: each freeze reads the whole process
stack as its roots (D.2), while what it marks is linear (escaped objects are not entered). The
remedy, for WS-Y4: the stack's low-water mark since the last freeze bounds the frames a freeze
must read (a frame below it was not returned to since, so it names nothing allocated after the
last freeze, unless a primitive writes into it through its Context, which would lower the mark).

**The review RV-Y3's findings.** *F1* (a stop's copy aborted, the switch ran past
`--heap-limit`): A.3 as built — space 3's carve and the global carve within the allocation bound
together, under the chunk table's lock; the side tables carved to what they cover and space 3's
commit ahead within the room on Windows; the review's case in `young_space_audit.rs`
(`the_ceiling_counts_the_local_spaces`: exit 134 and a silent pass before, an orderly out of
memory now, as without the switch). *F2*: one walk stack per thread, reserved at its first
attach (a walk inside a no-allocation zone on a thread without one freezes whole). *F3*
(departure, recorded): **an actor's domain lives one turn**, not across its turns (A.1, D.2, H
describe one living between turns): a turn ends its process and its domain, and what the turn
keeps escapes into the actor's record — the build's actors keep their state in the record, not
in a process that lives between turns, so a domain across turns needs a process that does; the
orphans (C.4 as amended) recover the turn's chunks. *F4* (not built, recorded): **the reflection
freeze** (C.4, G's row) has no caller: `local_freeze_parked` and `FreezeCause::Reflection` wait
for the first primitive that reaches another process's frames or objects by reflection — a
debugger's frames, `suspendedContext`, an inspector of another process's objects —, which must
call it on the target's pid before it reads. *F5*: (a) `MANYTALK_LOCAL_VERIFY` reads H's main
clause at every local collection: a survivor naming another domain's plain object (during the
mark), an escaped object a domain's record names, and — the reference executor's one worker
attached — every global object of the active space (a seeded-defect test,
`the_check_reads_h_s_main_clause`); (b) `check.sh` requires `foreign=0`; (c) a fourth leg, the
reference executor with `MANYTALK_LOCAL_STRESS=7` and poisoned lines, paired and counted (its
checks off: with them, H's scan at each of its 2.6 M collections took the suite to 823 s); (d)
**compiled `InAttempt` stores carry no `Unengaged` assertion, by argument**: an attempt's
process holds no plain local object — every way into an attempt freezes the domain first
(RV-Y2's (a)) and the route sends every allocation inside one global (B.1, tested on the
process's open attempt) —, and the interpreter's `InAttempt` stores, which the verifying binary
asserts, store what compiled code would; (e) the verify legs give a test 60 s. *F6*: a handle's
drop detaches its domain, and debug builds assert that no other heap's domain is attached on the
thread at an attach. *F7*: `Interpreter::alloc`'s test of the switch on every allocation that
passes no twin (`basicNew` among them) is not in the listed off form (gate 6 lists the bytecodes'
and the hot store primitives' paths; `alloc` is called out of line), one load and a branch,
for WS-Y4's timed holds; the O(1) of a completed root corrected in `ownership-and-authority.md`.

**The delta review of aacf9b23..ff397a37** (RV-Y3's second reading: mergeable, no blocker). Its
item 1: an orphan's escaped objects were in no live domain's record, so neither H's scan nor the
hole check read them; under `MANYTALK_LOCAL_VERIFY` an orphan now keeps its escaped ranges, H's
scan reads them while it is an orphan and its adopter's checks (I1's second clause, the hole
check, H's scan) once adopted. Its item 2: a whole freeze after an adoption counted the orphan's
pinned words again (they were counted at their escapes); the record keeps the adopted pinned
words and the freeze leaves them out. **Two limits of the checks stay**: H's scan of the global
objects runs only while one worker is attached — the reference executor's legs, not the parallel
ones —; and the barrier verifier (`barrier-verify`) no longer records stores into space 3's
holders, so a store that bypassed the site into an escaped object in space 3 is found by
`MANYTALK_LOCAL_VERIFY` alone (I1's second clause and H's scan at the next local collection).

**WS-Y5's verifying leg's abort** (its check on 6cee240d, the integrator's question): the barrier
verifier's failed interval, whose one line was the message ("the interval after collection 150
overflowed …; worker 0's log lost 238 212 records past its 4 194 304"), then its abort. The store
site's recorder logged the stores into space-3 holders at their word in space 3, which (i)
marked the active space's word at the same index as recorded, hiding a bypass there, and (ii)
filled the logs: under the switch most stores are into local objects and the global stops few
(267 intervals against 2 100), so the largest log held 4.04 M of 4.19 M records on a passing run
and passed its end under load. The recorder now skips a holder in space 3 (ADR-033 B.8's snapshot
is the active space's); and since WS-Y3b's suite stops even less often (its stores into global
objects alone passed a log's end after collection 55 in WS-Y3b's own check), a log a quarter full
asks its interval's end — the threshold lowered and the local space's next refill refused into a
global stop (ADR-033's note of WS-Y3b) —: the suite's largest log 1.6 M of 4.2 M records since.

## Implementation notes of slice WS-Y4 (compaction, the stack's mark, the counters; 2026-12-16)

On branch ws-y4 from m3 (2f304e05: WS-Y1 to WS-Y3b). The brief's six items, each as built or as
read; untimed throughout (the holds follow the build).

**1. Compaction with space 3** (H; ADR-034's amendment of the slice). *The decision from the code*:
the slide does not compose after a copy of space 3 as it is, and neither of H's two forms holds as
written. A copy of space 3 alone before the slide needs every reference into it, which only a full
trace finds — the compaction's own mark —, and its destination is the semispace, where a
compaction runs precisely because a copy's room is missing. Space 3 as the slide's roots, left in
place, would keep its F chunks and orphans past every compacting stop — under `always` space 3
would never empty — and could not judge a weak referent or an ephemeron key in it. Built: **the
compaction's mark marks space 3 in place** (a bitmap of its own, a bit a word: space 3's mark table
has a bit per two words and cannot tell an object's first word; the objects pushed past the stack's
bound, so that no rescan walks space 3; an ephemeron on an unmarked local key waits in the leader's
list, released between phases; the weak pass reads a local referent's bit), and after the weak pass
**the leader evacuates the marked objects in space 3's address order to a tail** carved above the
semispace's top before the side tables' commit — A.3 keeps the active top and space 3's carved
words within the allocation bound together, so the tail fits the reservation —, each copy's words
marked, each old header a forwarding one; the summary, the plan and the slide take the copies as the
semispace's last objects, and the slide's rewrite, the roots' second visit, the ephemeron roots and
the `IdTable` map a reference into space 3 through its forwarding header. The install empties space
3 as a copy's does. One layout at any thread count holds (the tail's order is space 3's; the layout
oracle is not taken under the switch). **The re-form's mark traces space 3** (a bitmap of its own),
so that a region object only a local object names is reached; the copy that follows takes space 3 as
before. **B.2's test** counts space 3's carved words in the copy's need. **The command line** takes
`--low-latency` with every `--gc-compact` setting; the session's `never` under the switch and
`SettingRefused::LowLatency` are gone. *Tests*: `mt-heap`'s evacuation, weak and ephemeron, and
layout (1 and 4 threads) tests; `young_space_stops.rs`: `--gc-compact always`, and a 64 MiB ceiling
over 40 MB live — an out of memory under the switch on m3 2f304e05
(`semispace capacity 3051577 words`), every executor compacting now. *The gate*: the interpreter's
`--low-latency` leg on the verifying binary runs with `--gc-compact always` (A.2's check before each
slide, the heap verifier after each compaction; 90 s untimed, every outcome the oracle's, no
violation, `foreign=0`); the suite with `--low-latency --gc-compact always` under the three
executors: every outcome the oracle's, no violation.

**2. Deep recursion through a `Freeze` row** (RV-Y3's hazard 7; build notes 16). Built as WS-Y3b
proposed, at no cost on the hot paths: **the stack's low-water mark by the frames' generation
stamps**, which every push takes afresh (compiled code's pushes too). A collection that leaves no
plain local object reachable from the process — a freeze by marking, the live bound's escape, a
whole freeze — records the process's generation counter in the domain's record
(`Heap::local_set_stack_mark`); the next collection reads the frames from the topmost one whose
generation is at most that (the frame running then, or one returned to since) and every frame above
it, and the value stack from the lowest receiver slot among them (`Process::local_roots_from`,
`trace_local_roots`); the process's other roots — bindings, handlers, its attempt, its state —
always. A frame below that point was not returned to since the mark, so its slots and record were
not written but by a primitive that writes an older frame: `materialise` of a frame below the top
(`Context >> sender`'s) lowers the mark to it (`Heap::local_frame_written`; the off twins' form has
nothing there). The runtime's other writers of older frames — the unwinder's transfers, a
boundary's phase, a handler's retry — drop the frames above first, so the frame they write is the
top. Under `MANYTALK_LOCAL_VERIFY` every collection reads the frames below the mark and counts a
plain local object there as a violation (none in the gate's legs). *The case*: a block recursing 8
000 deep, each level allocating and calling `Smalltalk at:put:` (`globalAtPut`, a `Freeze` row): 32
001 frames read over the 8 002 freezes (four a level) in each executor, where the whole stack at
each read about 32 M; its local collections 106 ms against 730 ms on m3 2f304e05, untimed
(`young_space_stops.rs` holds the count below sixteen a level). The suite under the switch reads 146
K frames in all.

**3. The System view's counters** (group B of the counters' plan; D193 (6)). Counted on slow paths
alone and nothing without the switch: the bounds in force (computed at the read), the words the
route left global by reason (per heap, on the route's global path), the local collections over 1 ms,
the frames their roots read, the frozen words awaiting the next stop (whole freezes and orphans,
reset by the stop), the free pool's words (read under the pool's lock), the live words the global
stops took (a copy's lanes count them, a compaction's evacuation), the `Freeze` rows' freezes by
name (at the freeze), and per live domain its chunk words and freezes, published at its refills,
collections and freezes. `RuntimeDiagnostics localSpace` appends them after WS-Y3's elements (fifty
in all, the last `topRows`, read-only `{ row. freezes }`), `RuntimeDiagnostics processes`' records
`localWords` and `localFreezes`. `ToolSession >> localSpaceDiagnostics` groups them for
`diag.system`'s `localSpace` (`{ on }` alone without the switch), the System view shows a section of
nine parts — the footprint bound's freezes first among the freezes by cause, as the pressure D193
(6) asks for —, and the Processes view two columns. *The rule kept per allocation* (the review
RV-Y4's S2): what is counted at every allocation under the switch — the objects and words
allocated locally, the words the route leaves global by reason — is counted in the worker's
handle, plain (`LocalTally`, as `Heap`'s `alloc_stats`), and added into the heap's counters at the
worker's slow points: a chunk's refill, a local collection, the quantum's detach, a safepoint's
park, a managed wait, the handle's drop, a read through the handle. A reading lags at most what the
other workers allocated in their running quanta. `localSpaceStats` is itself a `Freeze` row, so the
view's own reading shows among the top rows of a quiet session.

**4. Level 0 with the switch** (J.6; ADR-030 H.3's R3, M.3): read, **not built, the refusal kept**.
What it takes, by the argument that spares `InAttempt` a twin (RV-Y2's four conditions): (a) a
freeze by marking at every way into Level 0 — a candidate's issue in the on twin's send path, a
chain's open (broad) — so that what the owner's continuation and its shells may read is escaped or
global, the operands handed to a shell among it (ADR-030 M.3's "escape of the operands"); (b) the
route global while the owner has live slots (today it tests a shell and an open chain, not the
slots; the rows' `ByFlag` allocations in `Level0` mode would otherwise go local); (c) the three
Level 0 modes then needing no twin, their `Unengaged` stores asserted by the verifying binary; (d)
the issue's freeze in the reference executor's deterministic form at exact points; (e) the gates'
Level 0 legs and the stage-7 and stage-8 differential forms with the switch, and
`tools/level0_diff.py`'s workloads under it. It touches WS-L2's files (`level0.rs`, the predictor's
issue, `run_for`'s order of tests), the send path of the on twin and the gates; a slice of size M of
its own, not this one's. Recorded for the administrator's word.

**5. The off form's leftovers.** (a) *`Interpreter::alloc`'s test* (the reviews RV-Y3's F7 and
RV-Y4's N3): `basicNew`, `basicNew:` and `shallowCopy` allocate in their mode's form — the rows'
`::<Plain>` call `alloc_instance_unengaged` (`alloc_unengaged` for `shallowCopy`), the global path
with no test of the switch (main's `alloc_instance`, its request built in place as main's), and
`shallowCopy` fills its copy through `fill_slot_unengaged`, main's `fill_slot`; the on twin's table
lists their `::<PlainLowLatency>`, the local route and the engaged stores with no test. The number
boxes allocate through `mt_values` (`Values::alloc_float`, `alloc_integer`) and never through
`Interpreter::alloc`: no test of the switch without it, and **global under it** — B.2's D.1 list
names them local; an open point, not taken here. There is no `PushConsArray` path: brace arrays
compile to sends. *Left testing the switch with it off* (one load and a branch an allocation or a
store), for the holds' five placements to weigh: `Interpreter::new_object` and `new_array` (48
calls, the reflective and diagnostic primitives' results: `method_literals`, `behavior_subclasses`,
the process and actor records), `copy_array`, a safe callable's environment contexts built at each
invocation (`build_environment`, its `alloc` and its stores) and `shallowCopy`'s copy of a shared
receiver (`copy_shared`, a region-0 or shared region's object). *The listings* (WS-Y2's tool, with
the renames `alloc_unengaged`, `alloc_instance_unengaged`, `fill_slot_unengaged` and the generic
rows under main's names): against main deb0ea59, `step::<Plain>` and `send_at::<Plain>` identical at
L0 and L1; `basic_new`, `basic_new_size` and `new_instance` identical at both, `alloc_instance`
main's but for alignment `nop`s after its last instruction, `alloc` identical (depth 3);
`shallow_copy::<Plain>` main's 472 instructions (m3's 486), but for WS-Y3's span check (`cmp`/`b.hi`
to `lsr`/`cbnz`) and the argument registers of its call to `copy_shared`, whose own code the
switch's test changed (WS-Y2); the hot store primitives' listings against m3 2f304e05 identical but
`write_slot_trusted` and `indexed_size` by alignment `nop`s. `__TEXT,__text` 4 971 928 bytes (m3) to
5 003 992 (+0.6 %; main deb0ea59 4 824 600). (b) *The escaped bit in the inline test*: C.3 (ii) as
amended — cheap (a second compare and a bitmap load on the LX path alone) and sound (an LX
granule's object is plain exactly when its escaped bit is clear) —, in the interpreter's on-twin
form and both architectures' compiled predicates (the JIT context's `local_escaped`, appended last;
ADR-036's notes of WS-Y4: x86-64 24 instructions of (ii) to arm64's 25, the model tests with the LX
rule, eleven mutations; the off emission's digests unchanged). The suite with
`--low-latency --gc-compact always`, untimed: the out-of-line path's entries 18.1 M to 0.51 M under
the reference executor, 15.6 M to 0.49 M interpreted, 15.4 M to 0.49 M with the JIT on arm64, below
WS-Y3's 8.6 M before the orphans.

**6. The review RV-Y4's other points.** *The rule's reading of a compaction* (N2): the carved words
a compaction hands the rule (`Readings::carved_to`) are the semispace's at its start, as a copy
hands its from-space's — not the tail carved for space 3 above them, which is not the mutator's
allocation of the semispace; without the switch the two are one. *The gate* (S1): the interpreter's
`--low-latency` leg copies as before, and a fifth leg compacts (`scripts/check.sh`), which shows
that it did: `MANYTALK_LOCAL_REPORT`'s `compactions`, counted under the switch alone (not among
`localSpace`'s keys), and its `stop_words` above 0 (the review's delta). *The ceiling's true peak*
(N5): a stop empties space 3 (`local_after_stop`: its top 0, its tables cleared) but decommits none
of its pages, so the memory held after a stop is what the rule accounts — the semispaces, the side
tables, the region — plus space 3's committed pages, at most its high-water carved words since the
heap began, which A.3 kept within the allocation bound at the stop before. On Windows' reservation
arm that is commit charge past `--heap-limit`'s figure; elsewhere it is resident pages the system
may reclaim. *Recommended, not built*: on Windows' reservation arm the stop that empties space 3
decommits its pages above a floor of a budget per worker (the words the next quanta carve again at
once), so that the charge returns to the accounted figure plus that floor; elsewhere the pages stay,
as the semispaces' do.

**Open points for the holds** (read by slice WS-Y6, K.7): the off form's five placements against
main (D195 (4), D196) with `basic_new`'s and `shallowCopy`'s rows in it and the paths item 5 (a)
lists. Open after them: the number boxes global under the switch; the compaction's evacuation
serial on the leader (space 3's live words at a stop: 0.6 M in all over the suite's 165 stops);
the decommit of N5 on Windows.

## Note (slice WS-E11: the local space's global stop as a trigger, 2026-12-17)

The counters' plan reserved a trigger slot "local space full" for this build's group B. It is real:
a refill refused with space 3 carved out to the allocation bound (A.3; build notes 1) asks a global
stop, which `alloc_low_latency` leads through `Heap::collect_for_local_space` since WS-E11 — a
requested collection to the heap rule as before, counted under `Trigger::LocalSpaceFull` in
`RuntimeDiagnostics collections` (ADR-032 E's amendment). The System view shows it among the
collections by trigger; `localSpace`'s `spaceFull` keeps counting the refusals, one each such stop.

## Implementation notes of slice WS-Y7 (the on form toward the prototype's cost; 2026-12-17)

On branch ws-y7 from main 86601f54 (the young space merged; the administrator's decision D197 (3)).
The code is two commits, 53c3d1d2 and bb9ac76c, and the review's fixes after the records (item 2,
`KeyHasher`'s finish); the holds' arms are `git archive`s of bb9ac76c. Untimed throughout but K.8's
readings; the instruction counts are `/usr/bin/time -l`'s instructions retired over two loop sizes
(their difference over the iterations), the medians of three runs, on the release machine shared,
±10.

**1. The store test.** *The finding*: storeRef's stores never reach compiled code's predicate. In
the row (`a at: i \\ 16 + 1 put: o`) `at:put:` is a send that no inline cache records — its method
is a primitive's — so compiled code calls the send helper for every store (`MANYTALK_JIT_STATS`:
`helper_sends` 4 000 119 of 4 000 000 stores; `local_stores` counts the stores compiled under the
switch, a static count, 43), and the helper runs `send_at::<PlainLowLatency>`, whose primitive
stores through the on twin's Rust predicate. So storeRef's 3.3 ns a store under the JIT were not
C.3's inline (ii) but **the on twin's primitive call**: `local_before_row` (out of line, its `Safe`
arm doing nothing) and the retention check (`local_retention_before`, out of line, its setting
behind a `OnceLock`) called at every row, and the engaged store one call level deeper than the off
twin's (`set_slot_in::<Engaged>` kept out of line by the compiler, the predicate making it larger
than its inlining threshold). storeOld (a class, (i) alone) and an `at:put:` of SmallIntegers paid
the same: instructions a store, the switch on over off, under the JIT +108, +105 and +110. The
prototype's predicate (WS-Y0's `local_test`, ws-y0-proto) ran in the same Rust store site behind a
global knob, without a twin's call overhead: +81 there. *Built*: `send_at`'s on twin reads the row's
class inline and calls `local_before_row` for the other classes alone; the retention setting is read
inline (`retention_set`), the check out of line where it is set; `Heap::set_slot_as::<Engaged>`
inlines the store whole (`set_slot_inlined`, the other forms calling `set_slot_in` as before). Under
the JIT storeRef +108 to +54 instructions a store, storeOld +105 to +38; under the reference
executor +154 to +85 and +146 to +57. *Compiled code's predicate* (arm64, `compile.rs`'s
`local_predicate`), met by a method's instance-variable stores, a materialised context's and an
outer context's: compared instruction by instruction with the prototype's — the prototype's 20
instructions on a local value's path (a tag test, its granule table's load for the value and for the
holder, two compares), the build's 18 ((i) in four, (ii) in fourteen to an L entry's answer: space
3's base, the holder's offset, the top through its pointer — a dependent load —, the owner
entry, the running domain) — so the compiled predicate was no larger than the prototype's.
Shortened anyway, its answer the same for every store (the model test over `local_cases`): first
(53c3d1d2) the holder's offset kept, the top compared shifted (`cmp x2, x16, lsl #3`) and the owner
entry loaded by a scaled index, then (bb9ac76c, after main made ivarRef a gate and an untimed look
read it near 1.046) space 3's base with its top's address and the owner table's address with the
running domain, adjacent in the context, each loaded by one `ldp`: (ii) ten instructions to an L
entry's answer where fourteen, 21 to an LX entry's where 25. x86-64's (eleven and 24, its memory
operands) is unchanged, so the two keep one predicate; the x86-64 emission did not change and its
golden listing holds. A row of its own reads it: **ivarRef**, `DeepCopyNode >> label:` storing a
local Message into a local node (one `storeReceiverVariable`, C.3's inline (ii)), and **ivarOld**
storing a class ((i) alone): ivarRef +18.5 to +13.6 instructions a store under the JIT, +7.2 to +3.6
cycles (the medians of five, main against bb9ac76c side by side).

**2. The allocation's route.** *What it cost* (instructions an object, on over off, WS-Y6's build):
`basicNew` +256 under the JIT and +274 under the reference executor, `new:` +132 and +127 — B.1's
route (`local_route`, five well-known classes, the process's fields), `local_due` and `alloc_local`
(an `Arc` clone and drop of the shared heap, four accesses to the thread's slot, two `RefCell`
borrows, the epoch's load) on every object, besides the primitive call's of item 1. *Built*: **the
fast frame**. `alloc_local` opens it for the attached process once it placed an object with the
domain attached, no stretch blocked and no stress setting (`Slot::fast_pid`), up to the due point
(`fast_due`: the bump pointer at which the words since the domain's last local collection reach the
budget; `since` and the bump pointer advance together within a frame); an attach, a detach, a block,
a local collection, a freeze, a domain's end and every frame reset close it. `alloc_low_latency`
first tests B.1's conditions on the request and the process inline (`local_route_holds`: every
condition of `local_route` but the slot's, which the frame holds) and bumps through
`Heap::alloc_local_fast` — one access to the slot, the stops' count compared, no lock, no shared
counter written, nothing changed where it answers `None` —, else the route with its reasons, the
due collection and the refill out of line (`alloc_low_latency_slow`), which open the frame again.
B.1's conditions are exact on both paths since the review's fix: the fast path's size cut first
missed the header words (`request.len` alone, where `alloc_local` cuts at 1 024 words headers
included), so that with a frame open objects of 1 023 and 1 024 slots went local where the slow path
sends them global (review RV-Y7: `Array new: 1024` 2 000 times beside a `Message basicNew` under the
reference executor, 324 of them local, two local collections, where main kept every one global); the
fix cuts at the total, the test `the_fast_path_bumps_where_the_slow_path_would` reads 1 022, 1 023
and 1 024 slots, and `alloc_low_latency` asserts, in debug builds, that every object the fast path
places passes `local_route` and the cut. With it every local collection falls where the slow path
alone puts it — the frame stops below the due point (the test
`the_fast_path_stops_at_the_due_point`: the same collection point, most allocations fast), and
RV-Y7's five programs give main's counts exactly. The counts and the holds' rows (objects of at most
1 000 slots) were taken before the fix and do not meet the cut. Compiled code allocates through the
helpers (B.1), so through the same path. `basicNew` +256 to +3 an object under the JIT, +274 to +5
under the reference executor; `new:` +132 to −96 and +127 to −136 — below the off form, whose
global path tests leases and the TLAB's state.

**3. An actor's turn** (15–17 % in WS-Y6's Hold B). *Where it goes* (untimed, the actor row's 80
000 turns under the reference executor, `MANYTALK_LOCAL_REPORT` and `sample`'s profile): a turn
begins and ends a domain (80 006 domains), takes a pooled chunk (78 640) and returns it, escapes one
three-word object (the request's, at its crossing; 80 011 walks), and runs about 2.8 quanta of the
on twin, each attaching and detaching its domain; the profile put the switch's share on the domain's
end (`end_dom`: a bit test for each of a chunk's 256 lines to count its pinned ones), the local
space's locks and SipHash over its registry, number and publication maps, a domain's record and
vectors allocated and freed each turn, and the attach and detach. *Built* (small and sound):
`end_dom` counts the pinned lines by the bitmap's words (`pinned_lines`, a population count, the
chunk granule-aligned); the maps hash their dense keys multiplicatively (`KeyHasher`, as
`mt_authority`'s `IdHasher`, the product's high half folded into the low one since the review: a
registry shard's keys share `pid % 64`, and the table indexes by the low bits); an ended domain's
record is kept as the thread's spare and taken by its next new domain (`Dom::recycle`, the vectors'
room kept up to 256 entries). +11 257 to +6 179 instructions a turn under the JIT, +12 191 to +7 506
under the reference executor. *Left*, for a later slice: the attach and detach of a quantum (a
registry's lock and two map operations, the tally's flush, an atomic count), about 3 000
instructions a quantum under the reference executor by the `loop` row (+33 instructions an iteration
at 93 iterations a quantum); the domain's life of one turn (departure F3), which a domain living
across an actor's turns would end.

**4. The off form.** Unchanged: release builds of main 86601f54 and of 53c3d1d2 from `git archive`s
in trees of one path length, at L0 and L1, compared by WS-Y2's tool with WS-Y4's roots:
`step::<Plain>`, `send_at::<Plain>` and the hot primitives, 112 functions with their callees,
identical but `write_slot_trusted`, whose five trailing alignment `nop`s after its last instruction
are gone — padding, not code of the off form. The JIT's off emission's digest test passes
unchanged. `__TEXT,__text` 5 004 184 to 5 010 072 bytes at L0 (+5 888, the fast path and the inlined
engaged stores). Hold (b) reads the off form under `--parallel --jit on` (K.8).

**The counts** (instructions an iteration, the switch on over off; main 86601f54, whose code is m3's
that WS-Y6 timed, against ws-y7 53c3d1d2 at L0, release builds of `git archive`s; the ivar rows
under the JIT against bb9ac76c, five runs, ivarOld's within its runs' spread of ±22 to ±46):

| row | JIT, main | JIT, ws-y7 | `--reference`, main | `--reference`, ws-y7 |
|---|---:|---:|---:|---:|
| storeRef (a store) | +108 | +54 | +154 | +85 |
| storeOld | +105 | +38 | +146 | +57 |
| object (an object) | +256 | +3 | +274 | +5 |
| Array | +132 | −96 | +127 | −136 |
| garbage (an `Array new: 1000`) | −4 278 | −4 486 | −4 492 | −5 053 |
| actor (a turn) | +11 257 | +6 179 | +12 191 | +7 506 |
| ivarRef (a compiled store) | +18.5 | +13.6 | +64 | +46 |
| ivarOld | +5.6 | +12.3 | +41 | +37 |

**The checks** (untimed, on the Mac): mt-heap's local tests (21, three new:
`the_fast_path_bumps_where_the_slow_path_would`, `the_fast_path_stops_at_the_due_point`,
`an_ended_domains_record_starts_the_next_one_afresh`), mt-jit's (the model test, the off digest, the
golden listings and encodings), mt-interp's `low_latency.rs` and `jit.rs`, manytalk's
`young_space_audit.rs` and `young_space_stops.rs`; the image suite's `--low-latency` legs, each
paired with the reference executor's run without the switch: the reference executor, the parallel
interpreter and the JIT with `MANYTALK_LOCAL_VERIFY`, the reference executor at
`MANYTALK_LOCAL_STRESS=7` with poisoned lines, and the three executors at
`MANYTALK_LOCAL_STRESS=1000` with poisoned lines, `MANYTALK_LOCAL_VERIFY` and
`MANYTALK_LOCAL_RETAIN=97` — 17 234 outcomes the oracle's, no violation, `foreign=0`.

## Note (a changed class layout and space 3, 2027-01-01)

The walk of a change's stop (ADR-032's amendment of the same day) can't see space 3: its chunks are in
the domains' hands, and only they can parse them. So under `--low-latency` a change that gives
instances another shape collects even where the walk finds none. The stop's copy takes space 3 as
always (E.3 (a)) and reshapes its instances on the way. The room counts space 3 as if every object in it grew by the
proportion of the class that grows most. Compiled code would be missed by that walk as well; the local
route refuses it, and the test builds assert that none is allocated there.

## Note (what the checks read, 2027-01-01)

H's main clause is checked at every local collection and so at every process's end: no global and no escaped object names a plain
object of the domain. Under the reference executor it reads the active space and every escaped object that a
record or an orphan names. A single test of waiting evaluations has 3 700 such ends. In a fresh process each of them read 0.3 M words; late in a shard of
the suite it read 5.9 M words of the active space and 2.5 M words of orphans, in 340 000 ranges. Both
grow until a global stop, and none came for 40 000 collections, since nearly everything was allocated locally. Seven tests took 181 s
together, and some three minutes each on a loaded Linux machine.

- **What can't be had.** A check of what has been written since the last one alone, which would be proportional to the
  work of the process, would have to trust the store sites, which are what it checks. So each check goes on reading everything that
  is global.
- **What grew was garbage.** The first scan after a global stop says how large the world is that a stop leaves. Once the scans
  since have read 16 times that much beyond it, the checks ask for a stop (`Heap::local_scan_wants_stop`). That is about what a
  stop costs in scans. A large live heap asks for none.
- **Such a stop hides nothing.** After a stop nothing is local, and a wrong reference between two objects that were local
  or not is an ordinary one. So every domain is checked before it: the running one by a local collection of its own, with every check; the
  others at once (`Heap::local_verify_every_domain`), for every kind of violation that their own next collections would
  have looked for: a global, an escaped or a foreign object's slot, a process's, the world's, the ledger's and the authority tables', an
  object in a hole that the collection would hand out (a lost pin), the same in the chunk of an ended domain, which the next domain takes, and a
  plain object below a process's stack mark. So each parked domain is marked and its line map made as its own collection
  does it, by the same code, and nothing is recycled. The stops that the program's allocation brings stay as they were, without
  these checks.
- **Checks and collection are one stop** (`Heap::stop_for_the_checks`, `WorldStop::collect_local_space`). Otherwise a second worker could
  attach after the stop was wanted, and the collection would follow with the active space unread. So in the stop it is asked again
  whether it is still wanted, and with a second worker attached it is not.
- **What is different.** An object that lives over such a stop is global afterwards, in this checking setting alone. In shard 1 that
  is 428 stops for 130 000 local collections, where there were 169; as many objects are allocated locally.
- **Several workers.** With more than one attached, the active space is not read (see the delta review of WS-Y3b), and the rule doesn't count.

Shard 1 of the suite took 503 s on the Mac and takes 168 s, the seven tests 18 s together (untimed runs on a machine in use).

Tests: `the_scans_ask_for_a_stop_where_garbage_grows_and_not_where_objects_live` and
`every_domain_is_read_before_the_stop_that_the_checks_ask_for` in mt-heap, each kind of violation planted by itself,
`a_lost_pin_is_found_with_the_stop_as_without_it` and `a_second_worker_keeps_the_stop_of_the_checks_away`;
`a_stop_that_the_checks_ask_for_comes_after_every_domain_was_read` in mt-interp's `low_latency.rs`.
