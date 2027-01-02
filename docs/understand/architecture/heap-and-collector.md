# 5. The heap and the collector

**Modules:** `crates/mt-heap` · `crates/mt-heap/src/ids.rs` · `crates/mt-heap/src/image.rs` ·
`crates/mt-sched/src/quiet.rs` · `corpus/System/RuntimeDiagnostics.class.st`

One `SharedHeap` serves every worker. Its collector is one stop-the-world collector whose copy the
stopped workers and the heap's copy threads run together (D93; ADR-032, decided by D94; WS-R1P.1;
ManyTalk 0.4), under ADR-032 E's heap rule and ceiling (WS-R1P.3). Sliding compaction (ADR-034;
WS-RC0 to WS-RC4; ManyTalk 0.5, F.3) and the frozen code region (ADR-033 stage C; D135, D136;
WS-FC1 onwards; ManyTalk 0.6, H.3) are built and on by default; both came before the JIT's design
round (D99, D102; the engine plan's rows RZ and RC).

The heap's spaces are two semispaces of atomic words, reserved at their maximum size, and the
frozen code region, in which a session's load lays the code out and which no collection touches.
Beside the heap rule, the idle trigger runs one collection when the image has been quiet
(ADR-032 E.10; D189; WS-K92). The copy itself clears the weak structures.
[ADR-032](../../maintain/adr/ADR-032-parallel-copying.md), [ADR-033](../../maintain/adr/ADR-033-zoning.md) and
[ADR-034](../../maintain/adr/ADR-034-sliding-compaction.md) govern the collector, and
[ADR-023](../../maintain/adr/ADR-023-weak-references.md) the weak references.

**Designed, not built** (the collector work stream R): a concurrent collector (ADR-030, parked by
D84) — a non-moving one with a level one in an execution context and a global, partial level two,
recycling garbage in place, the forced collection the only stop — and its alternative, concurrent
marking (ADR-030A, parked by D93). Zoning by age and by provenance (ADR-033) is Proposed, its
prototypes read on a branch that never merges; only its stage C, the frozen code region, is built.
[ADR-037](../../maintain/adr/ADR-037-process-local-young-space.md), the process-local young space (D191's design
round), was accepted by D193 and is being built under D195: its switch, `--low-latency`, and the
store site's post-write half (WS-Y2; [below](#semispaces-handles-and-the-store-site)), and space 3
with its domains, local allocation, escapes and local collections (WS-Y3;
[below](#the-process-local-young-space)).

## Semispaces, handles and the store site

- **Semispaces.** Two semispaces of atomic words are reserved at their maximum size, so a word never
  moves and every access is a single-word atomic (§3.2). Their virtual bases lie `SPACE_STRIDE`,
  4 TiB, apart (ADR-032 E.9; WS-R1P.3), and a session's heap reserves its ceiling per semispace
  ([below](#the-heap-rule-and-the-ceiling)); a refused reservation is answered, never an abort.
- **Mappings on macOS and Linux.** Each semispace is a fresh anonymous mapping
  (`mt_platform::Mapping`: `mmap` and `munmap`; D130; WS-K30), backed as its pages are touched and
  returned whole when the heap is dropped, so that a heap made after another pays the first touch
  of what it touches alone. The loader's from-space, which the image is decoded into and copied from
  once, is one too; the heap's other blocks (the class table among them) stay the allocator's.
- **The class table** has for each class, besides its record, what a program may do to an instance without the class's
  protocol: `RawRule`, two bits (§28.2). A class has the rule of the one above it from its definition on. An image doesn't say them; the session sets them
  when it begins ([part 3](ownership-and-authority.md#protected-classes)).
- **On Windows** the semispaces are the reservation [below](#the-heap-on-windows).
- **Shared cells and region 0** (`var` class variables, class-side cells, region-0 objects) run the
  versioned protocol over their orecs, every access of it SeqCst (§3.3; ADR-019 D.2; WS-T2.2 for
  region 0; [part 6](transactions.md#shared-locations)).
- **Worker handles.** Each worker holds a `Heap` handle with its own TLAB, attempt chunks,
  identity-hash stream and ID block. A TLAB's chunk is a sixteenth of the threshold per worker
  and a sixty-fourth of the bound (`space::chunk_words_for`), and since WS-LS0 at most a quarter
  of the room the last collection left, divided among the workers (`room_chunk_words`; ADR-032
  E.11.7's F2): under a fixed heap or a ceiling near the live words a few workers' first refills
  no longer take the whole room while the others' chunks are dropped nearly empty. Where that
  bound binds, a request above half the chunk gets a chunk of its own; one worker's chunk is
  bounded only under `--low-latency` (F3 (c)), and the default heap's sizes are unchanged.
- **The limit of a run** (`mt_heap::Heap::limit_allocation`; ADR-019 B.12, "a limit on what a run allocates"). Whoever runs
  a process may set the words that the worker still allocates for it, and takes the count back afterwards. An allocation that
  finds room in its chunk asks nothing. `Heap::reserve` compares before it opens a chunk, a large object's own among them,
  and `Heap::could_hold_bytes` before a primitive builds a long answer beside the heap. Past the limit the request is
  refused with `AllocError::RunLimit`, and no collection is led, since what was allocated counts, alive or not.
- **Stretches** (`mt_heap::Stretches`; ADR-011's amendment "what lies in the region first"): where the objects lie that one owner
  has allocated, so that they are found again without a walk from a root. An object is noted right after its allocation
  (`Heap::note_in`), and lengthens the last stretch if it lies close behind the one before in the same chunk. After a
  collection the stretches know nothing, until one walk through the heap in a stop finds all objects of the asked owners again
  (`WorldStop::find_again`), or until a transfer knows what somebody still holds there
  (`Heap::note_all`). The regions of a program use them ([part 3](ownership-and-authority.md)).
- **Checked reads in one locate** (WS-PF6; round PF's C1). `slot_checked`, `slot_checked_unless`
  (the ownership tag handed to a predicate before the load: a shared location is read through its
  mode instead), `byte_checked`, `word_checked` and `bytes_checked` answer an element, or `None`,
  with the format and bounds checks over one locate and one header read — the authority's trusted
  reads, which located the object three times (about a fifth of the reference suite's CPU).
- **Logical lengths** (WS-PF6; D205; round PF's C2). `logical_len` tests H0's RESIZED
  ([part 2](object-header.md#the-two-header-words)) in the header it reads for the length and,
  where set, reads the length a resized object's dropped tail holds; `set_logical_len`
  (`basicResize:`) writes it, the dropped elements `nil` or zero, its oop stores through the store
  site; `resized_len` decodes a tail only when it is valid, so a corrupt one is never read as a
  wrapped length (a debug build panics), and the image loader refuses an image whose RESIZED object
  is a value or holds no valid length (the review RV-PF6). The copy, the compaction, the local space
  and the image move the bit and the tail with the object, so nothing keys a resized object by its
  address: the world's table of them is gone, and the object no longer escapes for it (its row stays
  `Freeze`, ADR-037 B.2). H0 bits written outside a stop — HAS_ID, RESIZED — are set and cleared by
  atomic read-modify-writes, so that neither loses the other.

**The store site** (ADR-033 B; D101; WS-Z0). Every store of an oop slot passes one function,
`SharedHeap::store_site`, which the three physical stores call — `set_slot`, `set_slot_seqcst` and
a `compare_exchange_slot` that takes — and through them the interpreter's, the primitives', the
shared protocol's, a commit's and a rollback's stores. It is the contract that a young zone's check
and a concurrent marker's half would fill and that the JIT takes (B.9). It ships as a no-op: its
body is behind features no shipped build enables (the census's store hook, and `barrier-verify`,
the test in `scripts/check.sh` that no store bypasses it — the active space's stores, which its
interval snapshot covers; a holder in space 3 is not recorded since WS-Y3b, whose stores filled
the log of a `--low-latency` run past its end, and a log a quarter full asks its interval's end —
the threshold lowered, the local space's next refill refused into a global stop —, since under
the switch the global stops are few), so the shipped machine code is the same as without it.

**The post-write half** (ADR-037 C.3, F.3; D193, D195; WS-Y2; `mt_heap::local`). Since D195 the
site has one shipped body: the process-local young space's escape test, which a session engages
with `--low-latency` (`HeapConfig::low_latency`, fixed for the heap's life). Its inline part is
C.3's (i): the stored value's bits outside space 3, `base + 3·SPACE_STRIDE` (A.4, ADR-033 G.2), go
on to the store; in the on twin's form (ii) follows, the holder's granule entry compared with the
running domain's — and since WS-Y4, where it is the domain's LX (a granule holding an escaped
object, an adopted orphan's among them), the holder's own escaped bit read, a plain holder going on
to the store (the suite's out-of-line entries 18.1 M to 0.51 M under the reference executor,
untimed) —; anything else takes the cold out-of-line path (`local_store_slow`), which escapes
the value's closure where it is a plain local object and the holder is not one of its domain's
([below](#the-process-local-young-space)). It runs before the physical store (a
compare-exchange's before the exchange), so that an escape is complete before the store publishes
the value. A store path names its **form** by a type (`StoreForm`): `Unengaged`, no half at all —
the interpreter's off twins, whose instructions are those before D195 —; `Engaged`, the predicate
with no test of the switch — `Plain`'s on twin —; and `ByFlag`, one test of the switch first —
`set_slot`, `set_slot_seqcst` and `compare_exchange_slot` themselves, so every primitive's and the
runtime's store. `Heap::set_slot_as::<F>` is the handle's store in form `F`. The handle carries the
running domain (`Heap::running_domain`, C.3's last bullet), set where a quantum of the on twin
attaches its process's domain and none outside one.

## The process-local young space

Under `--low-latency` a heap reserves **space 3** at `base + 3·SPACE_STRIDE` (ADR-037 A.4; D193,
D195; WS-Y3; `mt_heap::local`): a domain's chunks, carved back to back off its bump pointer in
granules of 32 KiB, the reservation sized by 1 024 domains at the footprint bound (build notes 1)
and, on Windows, committed as it is carved like a semispace. Beside it, as spaces carved in step:

- **the owner table**, a word a granule: the chunk's domain (L), with an LX bit where the granule
  holds an escaped object's header, or F alone (global in place);
- **the escaped and mark bitmaps** (a bit per two words) and **the pinned-line bitmap** (a bit per
  line of 16 words), which the escape walk sets for every line an escaped object touches.

**Domains.** A process's domain is keyed by its pid while it lives and numbered for the owner
table; it ends at the process's settlement. The worker running the process's on-twin quantum
attaches it (`Heap::local_attach`: the record into the thread's slot, its bump frame into cells,
the running domain set) and detaches it at the quantum's end, so a migration moves the record.
`Heap::alloc_local` bumps through the current hole, the next hole that fits, a pooled chunk or a
fresh one (the first a granule, doubling to the budget, `--gc-local-budget`, 1 MiB by default); an
object above 8 KiB goes global. A domain that finds space 3 carved out asks a global stop, and
leads it only while still refused after any stop it parked through (`Heap::collect_for_local_space`
answers whether it led; ADR-032 E.11.7's F3 (a), WS-LS0); a chunk larger than the room left takes
the room's whole granules first (`local_chunk`; F3 (b)). **The
ceiling** (A.3; WS-Y3b, RV-Y3's F1): space 3's carved words and the active space's top stay within
the allocation bound together — both carves under the chunk table's lock, `local_chunk` refusing
past it (the allocation then takes the global route, its collection or its orderly out-of-memory
failure), `open_chunk` limiting the global carve by what space 3 holds —, so that a stop's copy,
which takes both, never passes the to-space's reservation; on Windows the carves commit ahead
within that room and the side tables exactly what they cover. **A domain's end** (C.4 as amended
by WS-Y3b): its chunks without a pinned line go to the pool; a chunk with one becomes an
**orphan**, global in place (F, its granules' LX bits kept) until the next domain that needs a
chunk adopts it — its granules that domain's, its free line runs (the ended domain's plain
objects, dead by I1) that domain's holes, filled or poisoned as a collection's, its escaped
objects pinned where they are; the heap rule is debited only for the orphans' dead words past
sixteen budgets.

**The fast frame** (WS-Y7; D197 (3)). Once `alloc_local` placed an object with the domain attached,
no stretch blocked and no stress setting, the thread's slot holds the frame open for that process
(`fast_pid`) up to the due point (`fast_due`: the bump pointer at which the words since the last
local collection reach the budget, the two advancing together within a frame), and
`Heap::alloc_local_fast` bumps there: one access to the slot, the stops' count compared, no lock, no
shared counter written, nothing changed when it answers `None`. An attach, a detach, a block, a
collection, a freeze, a domain's end and every frame reset close it, the next slow allocation opens
it again, and its size cut counts the header words as `alloc_local`'s does (review RV-Y7's fix: it
first cut at the slots alone), so every local collection falls where the slow path alone puts it
(the reference executor's exact counts; debug builds assert, in `alloc_low_latency`, that every fast
object passes the route and the cut). A domain's end counts a chunk's pinned lines by the bitmap's
words (`pinned_lines`), the local space's maps (the registry, the numbers, the publications) hash
their dense keys multiplicatively (`KeyHasher`, the product's high half folded into its low one),
and an ended domain's record becomes the thread's spare for its next new domain (`Dom::recycle`), so
that an actor's turn — a domain begun and ended — allocates no record (ADR-037's notes of WS-Y7,
item 3).

**Escapes** happen in place (C.2): the store's out-of-line path, and the runtime's crossings
(`SharedHeap::local_escape`), walk the value's closure through the domain's plain objects with a
stack of the thread's (reserved at its first attach; the walk never nests; RV-Y3's F2), setting
each escaped bit, its header's granule LX and its lines pinned, and lower the global threshold by
the words escaped (build notes 3); an overflow freezes the domain whole.

**A local collection** (D.2) marks from the roots the interpreter hands it, read-only, enters no
escaped, foreign or global object, and recycles in place: each chunk's line map is its pinned lines
and the survivors' lines, the free runs the holes the allocator bumps through next (a filler header
each, or poisoned under `MANYTALK_LOCAL_POISON`), a wholly free chunk to the pool. **Freezes**:
survivors and escaped words past four budgets escape the survivors in place (and freeze the domain
whole past it in escaped words); chunk words past the footprint bound (8 budgets, a knob) freeze it
whole, counted apart; a freeze by marking — an attempt's entry, an unaudited primitive, a native
step — escapes every survivor in place unless nothing was allocated locally since the last.

**Global stops.** Every global stop takes space 3 and then empties the space, its tables and the
pool (`SharedHeap::local_after_stop`); a domain finds its record stale by the stops' count. A copy
treats space 3 as one more from-space whose objects are never labelled; since WS-Y4 a compaction
marks space 3 in place and evacuates it to the semispace's tail ([below](#sliding-compaction)), and
a re-form's mark traces space 3, the copy that follows taking it ([the re-form](#the-re-form)), so
that every `--gc-compact` setting and the ceiling's `auto` hold under the switch. B.2's test counts
space 3's carved words in the copy's need. The idle trigger's reading (ADR-032 E.10) counts the
words the local space debited from the threshold since the last stop as allocated (WS-Y3b), so a
quiet gap collects the escapes before they bring the threshold into a request.
`SharedHeap::local_counters` answers the counters (local collections and their time, escapes,
freezes by cause, chunks, stops), `RuntimeDiagnostics localSpace` reads them, and
`RuntimeDiagnostics collectLocalGarbage` runs the sender's local collection (D193 (3)). Since WS-Y4
(the System view's group B; counts only, on slow paths only, nothing without the switch) also what
is in force (the live and footprint bounds, the size cut), the words the route left global by reason
(`Heap::local_note_global`), the local collections over 1 ms, the frames their roots read, the
frozen words awaiting the next stop, the free pool's words, the live words the stops took from space
3 (a copy's lanes and a compaction's evacuation count them), the `Freeze` rows that froze the most
by name (`Heap::local_note_freeze`), and per live domain its chunk words and freezes, published at
its refills, collections and freezes for the Processes view (`local_process_counts`). What is
counted at every allocation — the objects and words allocated locally, the words left global —
is the worker's (`LocalTally` in the handle, plain), added into the heap's counters at the worker's
slow points (a refill, a local collection, the quantum's detach, a park, a managed wait, the
handle's drop, a read through it; the review RV-Y4's S2). A compaction hands the rule the
semispace's carved words without space 3's tail, as a copy hands its from-space's.

**The interpreter's side** (`mt_interp::local_route`). `Interpreter::alloc` routes under the switch
(one test of it; the mode's paths allocate through `alloc_as::<Mode::Store>`, the off twins' and the
attempts' form global with no test, the on twin's local with none) by ADR-037 B.1 — outside an
attempt (the process's open attempt read, not the frame's mode, C.6), no lease, region or chain, no
default lease beneath a quota (the global path alone charges one), not a weak format, `Ephemeron`, a
Symbol or code, the process's own tag or a frame's environment or its `Context` under the runtime tag (WS-Y3b: the
suite's 67 M words the tag rule kept global were these) — and runs a local
collection when the domain's words since the last pass the budget (or the stress count,
`MANYTALK_LOCAL_STRESS`), its roots D.2's: the process, the interpreter's scratch, pinned, exported
and parked. A row's `EscapeClass` decides around its call (B.2): `EscapeArgs` escapes the receiver's and
arguments' closures first, `Handover` (WS-Y3b) those and the process's dynamic bindings and blocks
local allocation while it runs, `Freeze` freezes by marking and blocks local allocation while it
runs, as a native step of the kinds that hand something over does (a scope's exit, a structured
join, the transactions' and Level 0's frames; the handler, unwind, fault, `allocateDuring:`, resend
and re-execute steps move their own process's frames and run as the bytecodes do). Every way into an
attempt freezes first (`run_in_attempt`, the `InAttempt` step and `run_low_latency`'s quantum that
opened one; RV-Y2's (a)). The crossings escape: the boundary engine's validations (C.4: a
reference-free root in O(1)), the ledger's accepted messages and records, a spawned process's roots,
a settled process's value, `objectId`. Under `MANYTALK_LOCAL_VERIFY` each local collection first
checks I1 over the holders outside its roots (the world, the authority tables, the ledger, the
scheduler) and the escaped objects' referents, and H's main clause (WS-Y3b, RV-Y3's F5 (a)): no
survivor names another domain's plain object, no escaped object a registry's record or an orphan
names (an adopter takes its orphan's) and — the reference executor's one worker attached — no
global object of the active space names one of the domain's. That scan reads all that is global. Where
it has read mostly what waits for a global stop (garbage, and the escaped objects of ended domains),
the checks ask for one (`Heap::local_scan_wants_stop`, with one worker attached). In that stop
(`stop_for_the_checks`) every domain is checked first, by the parts of its own collection that
recycle nothing (`local_verify_every_domain`: `mark_dom`, `line_map`, `check_holes`), and then it
collects (`WorldStop::collect_local_space`; ADR-037's note of 2027-01-01). `MANYTALK_LOCAL_RETAIN=N` checks every
N-th safe row's call (B.2's retention); the test build `heap-verify` asserts every `Unengaged`
store's value is no plain local object (RV-Y2's (d)). Compiled code under the switch locates space 3
(a span of four spaces) and, on arm64, tests (ii) inline from the context's owner table and running
domain, since WS-Y4 the holder's escaped bit too for an LX entry (`JitView::local_escaped`).

**A stand-in's header** (ADR-T01 D.1, the decision T10; ADR-001's amendment).
`SharedHeap::seal_stand_in`, the `standInNew` primitive's last step, sets H0's `REMOTE` on a fresh
identity byte object of the stand-in's size and writes its H1 with the OID's hash and tag 1,
before any other worker reaches it; `SharedHeap::is_remote` reads the bit. Nothing clears it: a
copy keeps H0 but for the GC bits, a sliding compaction moves the words as they are, and the image
saves and restores them. The heap verifier checks after every collection that the bit marks a
stand-in's shape alone, as the loader does
([part 7](syntax-sources-image.md#packages-declarations-and-the-image-format)). `Heap::set_fresh_hash`,
`residentNew`'s last step, writes the OID's hash over the one that the allocation of a resident drew,
before anybody has the object (ADR-T01 B.4).

## Collection rounds

An allocation that finds the space above the threshold leads a round of the safepoint handshake
(`mt_heap::handshake`):

1. the leader sets every other worker's attention word;
2. it waits until each slot is `PARKED`, or takes an `IDLE` slot to `HELD`;
3. it copies the live graph, tracing the roots the parked workers *lent* in place;
4. it releases the round.

- **The tag census.** The copy also takes the tag census the heap's collection hooks ask for
  (`mt_heap::CollectionHooks`: every survivor's tag noted where the copy reads its header, the
  authority tables reading the bitmap before the release; ADR-022 J row 5; WS-A12.3;
  [part 3](ownership-and-authority.md#the-authority-tables-and-the-tag-budget)).
- **Waiting.** Every wait of a round spins 256 looks and then yields its thread between looks, so
  a worker the system has descheduled gets a core back (ADR-011 amendment at M4's close).
- **Whose turn it is** (ADR-011 A.2 as amended on 2027-01-01). All rounds share one lead, which a worker takes by a
  compare-and-swap. One that waits for it notes that in its slot, and a worker that has led meanwhile leaves it the turn: each of
  the others leads once more at most. Without that, on a machine with one processor, one worker could take every round and the
  other wait for ever.
- **Sleeping through a long stop** (WS-PF7; ADR-011 A.2 and ADR-032 B.1 as amended). A stopped
  worker's wait for the release — a parked one's at its safepoint, a held one's in its managed wait
  — sleeps after 64 yields more (`WorkerSlot::sleep`): it raises its slot's `sleeping` flag,
  fences, looks at the release and the job slot's offer again and parks when neither holds. The
  release (`Handshake::close`) and every seat offer (`WorkerSlot::wake_for_seats`) store first,
  fence, look at each slot's flag and unpark the sleepers one after another, taking the flag down;
  so no wake is lost, which `copy_model.rs`' sleepers' model checks with three seeded lost wakes.
  The park's 50 ms timeout is a backstop only: the release marks each slot it passed, a sleeper
  that wakes with its flag still raised after the mark counts a lost wake, as does a waker that
  sends its unpark to a thread other than the sleeper's (a seat offer's lost wake is a test's)
  (`SharedHeap::stop_sleeps`' `timeout_wakes`, 0 in a healthy run), and `gc-log` records each
  collection's whole stop, the wakes included (`stop_ns`), beside its pause.
- **Other rounds.** Authority quiescence is the same round without a copy. A code modification
  (§28.3) rewrites its method dictionary or the globals table inside such a round, a *world stop*
  (ADR-015 H7). No collection or compaction rehashes a method dictionary: a Symbol's hash never
  changes ([part 7](syntax-sources-image.md#packages-declarations-and-the-image-format)).
- **What a holder holds** (`mt_heap::Held`; ADR-011's amendment "who else holds an object of a unit"). Beside the visit of the
  collector, `Roots` has a question for the established state of a program: `Roots::held`. A transfer asks it in a stop, and
  the leader passes it on to what the stopped workers have lent (`WorldStop::each_lent`). Who doesn't answer it counts as
  holding everything that the collector visits. `Roots::recall` has the attempts run again that have an object which nobody holds.
- **Clean stops** (ADR-011 A.2 as amended; WS-LY1). A worker may stop inside an operation, where it waits
  to lead a collection for an allocation, say, with a length or a slot number in a local that no
  root visit reaches. So each park says where it stands: the executor's own safepoint
  (`Heap::safepoint_between`) and every managed wait are between two instructions, every other place
  is inside. `Heap::stop_world_clean` takes a stop only with all others between; else it releases
  the round and opens another. Meanwhile the others stay at the gate: an attention bit
  (`ATTN_GATE`) ends a worker's quantum, and its safepoint between two instructions keeps it until
  the stop has come. The asker opens the next round when all stand there, or lets them go on for a step
  where that takes longer than 10 to 80 ms, and longer yet after a long wait, for an operation may wait for one
  of them. So each finishes the operation that it is in and begins no other. An asker that finds another
  worker leading waits at the gate too, and never runs against a worker for the lead: one that collects without
  pause would win each time. `Heap::hold_the_gate` keeps the others there while an asker prepares anew what it
  found out of date. Its answer
  says how many operations the others can have done since, one each and one more for each opening, by which the asker knows that it comes to an end. Whoever waits
  for a clean stop counts as between, and checks inside it what it prepared. A worker at the gate parks
  through several rounds without running between them, and one of them may collect: what it has made
  known for other workers to read and holds an oop has to be a root, as the process that it runs is
  (`Scheduler::publish_parked`).
- **What asked for it, and its pause** (ADR-032 E as amended; WS-E11, the System view's group C). At
  a collection's end, inside its round, the leader counts it once under its trigger
  (`mt_heap::Trigger`) and once in its pause's bucket (`PAUSE_BOUNDS`: below 1 ms, 1 to 10, 10 to
  50, 50 to 100, 100 ms and more), so both sum to the collections (`SharedHeap::collection_counts`;
  the counts kept in the rule's box, `TriggerCounts`, so that `SharedHeap`'s fields keep their
  offsets). The trigger is a counter's, never the collector's input: a cause (`gc::Cause`) still
  decides how the collection runs and what the rule reads, and a leader that knows more names its
  trigger (`Heap::lead_as`) — the idle trigger's collection and its backstop's compaction
  (`Heap::collect_idle`), the young space's stop when space 3 is carved out
  (`Heap::collect_for_local_space`, the local route's `LocalRefused::Full`) —, every other leader
  its cause's (`Trigger::of`: a full space the threshold, a save the save, every request a request).
  `RuntimeDiagnostics collections` appends both sets after its first five elements, a change of a
  class's layout (`Trigger::Reshape`) among them as `byLayoutChange`.

## The parallel copy

The copy is `mt_heap`'s `gc_par` (ADR-032 A to C; D94; WS-R1P.1). The leader offers a collection's
seats — k − 1 for k copying threads, chosen per collection by the count-up
([below](#the-count-up); WS-R1P.4) — through the heap's job slot:

- **Seats.** The stopped workers take them first, a parked one from its safepoint's wait and a held
  idle one from its managed wait, whose thread the leader unparks, as it unparks a stopped worker
  that sleeps (WS-PF7). Then come the heap's **copy
  threads**, parked between collections and woken by the leader before it waits for the workers to
  park. The count-up makes them at the session's start, or `--gc-threads` after the round of the
  first collection past 32 MiB live.
- **No waiting for seats.** The copy never waits for a seat, so under the reference executor, whose
  only worker leads, the copy threads are its helpers.
- **The job slot** (`JobSlot`, one cache line; ADR-032 A.3). It holds the job's address, its entry
  (`join::<H>`, how a helper takes part in a job of type `H`), the helpers inside and the seats
  left. The leader writes its job, then calls `publish`, never inlined, which claims the slot by a
  compare-and-swap of the entry from null and stores the seats and the address; a helper raises
  `users`, loads the address, takes a seat, loads the entry and calls it with the address; the
  retract clears the address, waits until `users` is zero, and clears the seats and the entry. The
  copy, the compaction, the re-form's mark and the verifiers' scans publish through it, one job at
  a time — a job that finds the slot claimed (a second heap sharing the copy threads) runs without
  helpers, counted (`JobSlot::refused`, `RuntimeDiagnostics copyThreads`' `refusedClaims`; RV-K99's
  nit, WS-LS2). A helper reads nothing of the leader's frame but the job itself (WS-K98, WS-K99: the
  slot held the address of a fat reference on that frame, one of whose words AArch64's store-pair
  optimizer moved past the publish's release store in the heap verifier's build).
- **Work.** Threads claim objects by a compare-and-swap of their header, scan from private stacks,
  hand work to idle threads through donation deques, and end each scan phase on one busy count. An
  attempt label's open chunk is shared by the threads, so its ranges stay as few as the serial
  copy's.
- **Only the stops change.** Allocation, stores and the safepoint poll are as without it (A.1).
- **Where collections fall.** The threshold, the TLAB size and `RuntimeDiagnostics collections`'
  `lastLiveWords` read the words the copy counted, not the to-space's top with its chunk tails, so
  a collection falls at the same word of a program at any thread count (C.3).

**One-thread copies.** An image's save and its load copy at one thread, the same code with no
helper, so a heap and its restored image lay their objects out alike.

**Serial copies under Level 0.** Under the reference executor with a Level 0 form every copy runs at
one thread, so that a seed repeats: a copy's layout reaches Level 0's decisions
(`HeapConfig::serial_copies`; ADR-032 question 2's scope as amended on 2026-11-12). A run-time
change of the copy threads is refused there (`SettingRefused::SerialCopies`), while a compaction
takes the collection's threads, its layout being its one-thread layout at any count (ADR-034 A.8,
question 7). The method cache, which Level 0's candidacy reads, chooses a set by the selector's
identity hash, two ways a set, so which entries it holds does not depend on where objects lie
(ADR-026 B.5 as amended, D153), nor does its size, which follows the count of the image's methods
(ADR-039 C.2).

**Oracles and verifiers:**

- the serial copy, `Copier`, stays in the tests as the oracle the copy is checked against and is
  not shipped; Windows' reservation arm runs the same parallel copy, each copying thread reading the
  to-space through a view of its own (ADR-032 F item 4; WS-R1P.2);
- the tests and the never-shipped build `heap-verify` run a heap verifier after every collection
  (WS-RC0);
- they hold the layout oracle of sliding compaction (ADR-034 E.4; `mt_heap::slide_oracle`): a
  serial compaction in place, the roots visited twice in its stop and the two visits' records
  compared, the survivors slid down in address order, whose heap ADR-034's parallel compaction must
  equal.

## Sliding compaction

Under `--gc-compact always` every full and requested collection compacts the active semispace in
place, in the copy's round and on its job, its stopped workers and copy threads helping (ADR-034 A,
B.1; WS-RC1; `mt_heap::compact`):

1. **a parallel mark** into a bitmap of live words: an object claimed by an atomic or of its first
   word's bit, a deferred ephemeron key's header settled at its claim, bounded marking stacks with
   a rescan after an overflow;
2. **a summary** that gives each region of 2 048 words its destination by a prefix sum and each
   block of 64 its offset, so that new(A) is three loads and a popcount, with no forwarding word;
3. **the roots visited twice** in the stop — to mark, then to rewrite — their records compared in
   every build;
4. **the slide**: the regions slid in the order their waits allow, each object's references
   rewritten as it moves; the dense prefix below the first dead word moves nothing.

The survivors lie from the base in address order with no gap, the layout oracle's at any thread
count, and the collections fall where the copy's fall. The side tables, 2.2 % of the semispace, are
made at the first compaction. An image's save copies.

**With space 3** (`--low-latency`; ADR-037 H, ADR-034's amendment of WS-Y4). The compaction carves
a tail of space 3's carved words above the semispace's top before its mark (A.3 keeps the two
carves within the allocation bound together, so the tail fits the reservation; a refused carve
leaves the collection to the copy, as refused side tables do). The mark marks space 3's objects
where they lie, in a bitmap of its own (a bit a word), and scans them as any object, pushing them
past the stack's bound so that no rescan walks space 3; an ephemeron whose key is an unmarked
local object waits in a list the leader releases between marking phases, and the weak pass reads
a local referent's bit. After the weak pass the leader **evacuates** the marked objects, in space
3's address order, to the tail — each copy's words marked, its end recorded for the regions it
spans, its old header a forwarding one —, so that the summary, the plan and the slide take them as
the semispace's last objects; the slide's rewrite, the roots' second visit, the ephemeron roots
and the `IdTable`'s rekey map a reference into space 3 through its forwarding header to new(copy).
The tail's order is space 3's, so the layout stays one at any thread count. The layout oracle is
not taken under the switch.

**Shadow slides** bound the chains of those waits (ADR-034 A.4 as amended; D132; WS-RC6):

- **The plan**, one sweep, makes a region whose chain would pass 256 regions a shadow where its
  write range fits two regions.
- **The shadow pool** holds a buffer of two regions for each copy thread the heap may run with (the
  start's count or the machine's most for a run-time setting, whichever is more), at most a 128th
  of its memory, made and counted with the side tables.
- **Sliding a shadow.** A thread with no other work takes a shadow, lowest first, with a buffer of
  the pool, slides it into the buffer waiting for none, and once its own waits are done copies it
  back and returns the buffer. A shadow whose waits end first slides in place.
- **Bounds.** The cap bounds the plan's chains; the pool's buffer a thread bounds the run's, about
  n ÷ T + 256 regions for n regions slid at T threads, where too few buffers would leave about
  n ÷ (B + 1). A heap that slides nearly whole does not wait in one chain, and the layout is
  unchanged. Regions of objects larger than two regions are never shadowed and still chain.

## When the heap compacts

See: ADR-034 B, C; WS-RC2.

| `--gc-compact` | Behaviour |
|---|---|
| `auto` (the default) | compacts the full collections whose copy would not fit under the ceiling |
| `never` | keeps the copy under half the ceiling |
| `always` | compacts every full collection under C′ |

- **`--gc-compact auto`'s test** is B.2's, at the collection's start, in touched pages: the active
  semispace's, the larger of the idle one's and the carved words with the copy's tails, and the side
  tables'.
- **C′** is the ceiling less the side tables, about 0.978 of it. The threshold under `auto` is
  bounded by C′ from the start (D116; WS-RC2d), so that a heap whose live words pass about a
  quarter of the ceiling compacts at E's floor of twice them instead of collecting more often.
- **Copying, switching, returning.** A heap copies while its threshold stays within the copying
  bound (half the ceiling less the chunks' tails, an open label's chunk among them), its pages
  ADR-032's. The pause that places E's threshold, or the live words and the leading request, past
  it **switches** the heap's pages: the idle semispace's are given back in every pause while the
  heap compacts, the side tables kept. A full collection that copies with E's threshold and its
  request back within the copying bound **returns**.
- **Side tables.** They are given back on the return and whenever a collection leaves the heap
  copying. Where they are refused, the collection copies within its reservation, its round at the
  copying bound.

**On request and at run time:**

- `RuntimeDiagnostics collectGarbageCompacting` compacts on request and gives the idle semispace's
  pages, the active one's above the threshold and the side tables' back;
  `RuntimeDiagnostics compactions` reports the compactions (B.4).
- The setting and the copy threads' count change while the session runs
  (`RuntimeDiagnostics compactionSetting:` and `copyThreads:`, the web tools' System reporter;
  WS-E10.2). Each is kept in force beside the heap rule, changed inside a world stop and read by
  the next collection from its start (`mt_heap::WorldStop::set_compaction`, `set_copy_threads`;
  ADR-034 B.1 and ADR-032 B, D.4 as amended).

## The frozen code region

Under `--gc-frozen-code on` (or `MANYTALK_GC_FROZEN_CODE=on`; on by default since WS-FC4) a
session's load lays the code out in a region no collection touches (ADR-033 stage C, G.1 to G.8, H;
D133, D135, D136; WS-FC1; `mt_heap::frozen`):

- **Selection.** The load runs G.1's rule over the saved words: every compiled method and block,
  their inner objects and read-only literals that are no binding, every Symbol, `nil`, `true`,
  `false` and every completed value — about 27 MiB of the kernel image. The loader
  refuses an image whose symbol table is a value (ADR-038 B): in the region it would be weak no
  longer.
- **Placement.** It lays the selection out at `base + 2·SPACE_STRIDE`, a mapping of exactly its
  words (`mt_platform::Mapping`) filled once, each selected object's from-space header forwarding
  there, so that the load's copy answers it at its region address.
- **Untouched.** No collection copies, marks or traces the region, requested ones and compactions
  included. Wherever the collector meets a reference it first asks whether it lies in the region's
  stride (`space::in_region_range`, a precise range) and leaves it as it is.
- **Alignment.** The stride is found by masking a semispace's base down to `2·SPACE_STRIDE`, so a
  heap that forms the region has its base aligned so, as the default base is, and no heap's
  semispace reaches past that boundary (both asserted; the review of WS-FC1, m1).

**The outward list.** The region's slots that refer out of it — the methods' `CLASS` slots and the
bindings, about 40 800 on the kernel image — form the outward list, made at the load and roots of
every collection. The copy forwards them and stores the new address back (the collector's own
store, inside the stop); the compaction marks and rewrites them.

- **Reachability.** A referent or key in the region counts as reached, a Symbol in it is kept, and
  its objects' `IdTable` entries are carried over unchanged.
- **No barrier.** Nothing else stores into it (G.4;
  [part 3](ownership-and-authority.md#the-rule-for-future-writers)), so it needs no barrier and the
  list changes only at a re-form — and where `WorldStop::patch_region` gives a method the new
  bytecodes of a changed class layout and lists the slot (G.4's amendment; WS-LY2).
- **`locate`** masks four spaces (`SharedHeap` declared `repr(C)` so that `active` stays within an
  acquire load's reach), and the count-up's scratch heap lies four strides up, whether a session
  forms the region or not.
- **The heap rule's floor** counts the region's words with the live ones, so that collections fall
  where they fall without it. A ceiling and a fixed heap count them once, B.2's test and `never`'s
  twice-live check on the ceiling less them, as they stand (G.2).

**Garbage in the region.** Code compiled after the load lives in the ordinary heap until a re-form
folds it in. A replaced method stays in the region as floating garbage, bounded by the region's
words (G.6). **What only dead region code names** — a removed global's value, a class no table
names — stays reached through the outward list until a re-form or the next load (the review's m3;
read as none on G.6's workloads).

## The re-form

`RuntimeDiagnostics collectCodeGarbage` asks for a re-form, and a collection under a ceiling tries
one where an estimate of the region's garbage — the words of the region's methods replaced or
removed at an install since — covers the copy's shortfall in B.2's test (G.7, H.9; D136; WS-FC3;
`mt_heap::reform`). It runs in one stop before the collection's copy:

1. **a full mark** from the roots at the collection's threads (the leader and the helpers that take
   the seats of the heap's job slot), the region traced and the outward list no root, every object
   that holds oops traced strongly but the symbol table's array, so that the mark is a superset of
   what the copy reaches — under `--low-latency` space 3's objects too, in a bitmap of their own,
   so that a region object only a local object names is reached (WS-Y4; the copy that follows
   takes space 3 and maps its references into the region as any other's);
2. **the fold-in's selection**: G.1's rule run from the methods the class table's method
   dictionaries hold over the marked semispace (never a binding, an object of a tag above 1 or an
   open attempt's), what fits the reservation;
3. **the region's slide** by ADR-034 A.3's formula over its range (64-word blocks, a dense prefix)
   in A.4's one-thread order;
4. **the selection copied** above the slid top, its semispace headers forwarding there;
5. **the copy**, its `fwd`, batched claims, weak pass and symbol table mapping every reference into
   the region through the slide (`Region::map`, held for that copy alone), its roots the new
   region's slots that refer out of it; the symbol table rebuilt by its entries' hashes, without
   tombstones and as short as the Symbols the mark found live allow (ADR-038 H; WS-S1);
6. **after it**: the `IdTable`'s region entries at their new keys, the outward list remade, the
   floor and the bounds on the region's new words, the pages above its new top given back.

- **Declining.** Under a ceiling the copy must pass B.2's test with the region's garbage counted,
  else the re-form is declined and the collection runs as it would have.
- **Size.** The region is reserved at four times its load's words, at least 64 MiB of address
  space; a fold-in past it folds what fits.
- **Saving.** A heap with the region does not save (`ImageError::FrozenRegion`, G.5): only
  `manytalk build` saves, from a heap no load gave a region, and a running image's save, which
  would thaw it, is M10's.
- **Diagnostics.** `RuntimeDiagnostics frozenCode` reads the region (`{ setting. words. objects.
  outwardSlots. formMillis. loadMillis. reforms. declined. reclaimedWords. foldedWords. lastReform
  }`: the region's own cost at the load, the whole load's time, the re-forms); `collections`, `heap`
  and `compactions` count the semispaces alone.
- **On Windows** the region is a reservation of its own on the reservation arm, committed up to its
  words as the load and each re-form's fold fill it and given back above a re-form's new top, its
  commit counted once in the heap's commit charge under the ceiling (ADR-024 B.6, ADR-034 C.6;
  D124, D125; WS-FC2).

**Builds and gates** (G.8, H.9):

- the measuring build `frozen-knobs` reports the region (`MANYTALK_FROZEN_REPORT`; the floor's
  alternative read on the semispace's own L retired by D138) and re-forms every n-th collection for
  the checks (`MANYTALK_FROZEN_REFORM`);
- the test build `frozen-verify` runs its verifier — a write guard in every physical store, the
  region against its load's or its last re-form's snapshot, the outward list's exactness, the
  symbol table's count — and seeded defects of the region and of the re-form; since WS-K87 its
  bitmaps are kept with the snapshot, and both verifiers' scans are spread over the collection's
  threads through the heap's job slot (the stopped workers and the woken copy threads);
- as a gate (WS-FC4), `scripts/check.sh`'s verifying binary runs the image suite under GC stress
  with the region formed, and the release gate's step 1d at the machine's counts;
- the serial oracles know the region: `Copier` (`copier-oracle`) and the layout oracle
  (`MANYTALK_SLIDE_ORACLE`) leave it in place and take its outward list among the roots, and after a
  re-form `Copier` maps its references through the slide as the parallel copy does, so the release
  gate's aligned comparisons and determinism tests run at both settings.

## The copy that reshapes instances

When the instance variables of a class change, its instances have to follow (§28.3). An object can't
grow in place, for its size is in its header and the next object lies behind it; but a collection's
copy gives each object another place anyway, and here it gives the instances their new shape on the
way (`mt_heap::reshape`; WS-LY1; ADR-032 and ADR-033 as amended). The event of a changed class asks
for it ([part 8](bootstrap-and-corpus.md#a-changed-class-layout); WS-LY3). All of it happens in one clean stop ([above](#collection-rounds)), by a plan
(`mt_core::reshape`) that says for each affected class which old slot each new one takes:

1. **The walk** (`WorldStop::walk`) goes through the semispace's chunks, whose objects lie back to
   back, on the stop's threads: the instances by class, the words that all would take afterwards, and
   the objects that the asker looks for. `walk_region` finds objects in the frozen region by its list
   of first words. The process-local young space can be walked by its domains alone, so under
   `--low-latency` a change always collects.
2. **The room** (`room_for`) is tested before anything changes, for a copy can't stop half way:
   - the objects and the chunks of the copy fit the reservation;
   - what stays fits the heap's bound, or the next allocation would fail;
   - a ceiling that the user gave holds both semispaces during the stop. One that is only the default
     (`HeapConfig::ceiling_is_default`) may be passed for that long; a heap that large compacts from
     there on, and gives the idle semispace back in the same stop;
   - on Windows the system commits the memory now.

   Otherwise the answer says which limit and how much is missing. The walk counts dead instances
   too, so the asker then collects and asks once more.
3. **The asker's stores**: class records, names, code.
4. **The visit** (`visit_with`): every root once with the plan open on the leader's thread
   (`mt_heap::open_plan`), for a holder that keeps a slot number beside an object.
5. **The collection** (`collect_with`; `Cause::Reshape`) is always a copy, never a compaction or a
   re-form. Named slots follow the plan, an added one holds `nil`, the indexed ones follow behind;
   identity, hash, ID, tag and attempt label stay. A resized object keeps its dropped tail, a
   stand-in of a remote object its body.

The copy is compiled in two forms, with a plan and without, so an ordinary collection asks nothing
more. It pays its chunks' tails from the room that was tested and gets back what a full chunk was
filled with, so no interleaving of its threads carves beyond it, which the collection asserts in the
debug builds. The serial copy knows the plan too and is the oracle of its tests. The heap verifier
holds every instance to the number of named slots that its class's record tells, and finds as many
reshaped instances as the copy counted, by class, and none in the frozen region. A class doesn't
record whether it has an indexed part, so more slots are no fault.

## The heap rule and the ceiling

Each collection places the next as a budget B above the copy's top, read from its own readings,
nothing counted on the allocation path (ADR-032 E, F item 3; D92, D94; WS-R1P.3; `mt_heap::rule`):

- **The budget.** The full collections' allocation rate (the words carved over the mutators' time,
  the mean of three intervals) and every collection's pause per live word (the median of three)
  give the budget that keeps the pauses at 2.5 % of the time. It is at least the floor of twice the
  live words and the initial threshold, and at most the threshold's bound. A smaller budget waits
  for four quiet intervals and halves at most. Requested collections never grow it.
- **Time.** Under the reference executor time is counts — the steps the executor adds once a
  quantum, κ = 0.11 steps per copied word for the pause — so its collection points repeat per seed
  at any copy-thread count. The parallel executor's rule reads the wall clock.
- **The ceiling** is the heap's memory over both semispaces, a quarter of physical memory by
  default (`--heap-limit` sets it, above the quarter or below). Each semispace reserves the
  ceiling. The threshold's bound is half of it under `--gc-compact never` and C′ under `auto` and
  `always` (ADR-034 B.1, B.3, C.1; D116), the pause per live word read per method (C.2).
- **Out of memory.** At the bound, a request that still does not fit after a collection is out of
  memory, counted from the copy's top.
- **A fixed heap.** `--heap-fixed` holds the heap at a size instead, the rule inert, for runs whose
  collection points must not depend on it.

- **The idle trigger** (ADR-032 E.10; D189; WS-K92). Beside the rule, one collection when the
  image has been quiet for T (0.5 s): no worker stepping a process, no runnable process, no request
  in progress (the host's count; under `manytalk mcp` the supervisor's word), no pending actor turn.
  It runs when the words allocated since the last collection reach half the budget, or a tenth of
  the live words where a pause of 10 ms or more is predicted, and the predicted pause (the live
  words times the idle collections' pause per word, or the fastest recent collection's where that
  is less; before the first idle collection an idle copy's default per copy thread) fits within
  100 ms, once a quiet gap; after 180 s quiet since the last gap that followed allocation or a
  request, a requested compaction gives a large idle semispace back. `RuntimeDiagnostics
  idleTrigger` answers its counts. The scheduler keeps the quiet (a worker busy from
  a decision that found work to one that found none, read with one load a decision), and the idle
  worker that claims a gap leads an ordinary stop, a requested collection to the rule, counted
  under its own trigger (`Trigger::Idle`, the backstop's `Trigger::Backstop`; WS-E11). On by
  default under `serve` and `mcp` (`--gc-idle`), off under `run`, `test` and `verify --fixpoint`.

**Touching ahead and giving back:**

- Between rounds copy thread 0 touches the idle semispace ahead of the copy that will fill it — up
  to the live words, their growth since the last collection and the copy's tails, no growth
  expected after a requested collection (F item 3 as amended by D138; WS-FC6) — and gives its
  pages back after a shrink (`madvise`, Windows' decommit). A collection's leader cancels and joins
  that work before it opens the round.
- While the heap compacts nothing is touched ahead of the idle semispace; the side tables are
  touched ahead instead. A shrink's give-back runs inside the pause, as it does in every pause of a
  switched heap whose threshold lies within the copying bound, for the return (ADR-034 C.5; D113).
- On the return, after a requested compaction and after any collection that leaves the heap
  copying, the side tables' pages are given back and the tables kept, so that the next compaction
  pays the first touch of its share alone (WS-RC2c). That holds on macOS and Linux, and on Windows'
  reservation arm, whose tables are reservations of their own committed ahead of the mark and
  decommitted (WS-RC3); elsewhere they are freed.

**Low space** (ADR-032 E.11; D200; WS-LS1; `mt_heap::low_space`). At the end of every global
collection, inside its leader's round (`Heap::lead_as`, after the trigger's count), the heap steps
two levels from words alone — never on the allocation path: L, the live words the collection left,
against the **bound** the rule step placed (`Placed::bound`, noted beside the threshold:
`SharedHeap::note_low_space_bound`), the copying bound or C′ under a ceiling, the fixed heap less
the region under `--heap-fixed`; a heap with neither has no bound and no signal. **Low** is entered
at x = L ÷ bound ≥ 3/4 and left at ≤ 0.6; while low, **critical** follows 5 allocation-driven
collections in a row each under 2 % of the bound free and is left at 5 % (the constants `LOW_ENTER`,
`LOW_LEAVE`, `CRITICAL_ROW`, `CRITICAL_FREE`, `CRITICAL_LEAVE`). Allocation-driven are a full space
(`Trigger::Threshold`) and the young space's stop where its leader finds space 3 carved out at the
round's start (`SharedHeap::local_carved_out`; E.11.7's F1); every request neither counts nor breaks
the row. The state lives in the rule's box (`RuleCell::low`), so `SharedHeap`'s fields keep their
offsets; two counts — signals (entries) and changes (entries and exits) — are atomics for one
relaxed load at the executor's scheduling points. `SharedHeap::low_space` answers the reading
(`RuntimeDiagnostics lowSpace`), `gc-log` marks the collection (`low_space=enter|leave|critical`),
and the leader writes the reporter's lines after the round's release, at most one a minute per
level, when the session turned the reporter on (`set_low_space_reporter`).

## The count-up

At every start of `run`, `test`, `serve` and `verify --fixpoint`, before the image loads, the
session counts its copy threads up on a scratch heap of its own (`mt_heap::count_up`), copied by the
shipped copy (ADR-032 D.3 to D.6; D95; WS-R1P.4):

1. a doubling sweep from 64 KiB to 4 MiB at one and at two threads finds V₀, the smallest copy two
   threads do faster than one;
2. a copy beyond the largest cache the machine reports (`Topology::cache_bytes` and a quarter more,
   at least V₀), so that the knee reflects memory rather than cache, runs at 2, 4, 8 threads and on
   to the cores less one;
3. it stops at the first step that gains less than 5 %, the knee, within a budget of 100 ms looked
   at before each step (D97; the start waits for it, D96).

- **Footprint.** On Linux the scratch heap alone is advised for huge pages
  (`madvise(MADV_HUGEPAGE)`), which cuts its first touches. Its footprint stays under the session's
  own heap ceiling and its copy at most 256 MiB.
- **Fallback.** Where the copy beyond the cache does not fit, or the count-up cannot count (one
  core, a refused scratch heap, the budget spent before the knee's first step), the knee is D.6's
  count, placed `spread`.
- **Placement.** Each step creates its copy threads, placed as `--gc-placement` says: `compact`
  with the count-up, a slice's cores, then the next slice's, by affinity on Linux and Windows and by
  the QoS class on macOS; on both around the start thread's processor, whose core no copy thread
  takes. Those of the knee stay and are lent to the session's heap (`CopyPool`).
- **Per collection.** Each collection copies with one thread below V₀ of the last live words L and
  with min(knee, ⌊L ÷ V₀⌋) above it. L is an exact count, so the count follows the program and
  moves no collection point. It leaves out the symbol table's array, which no thread copies
  (`SharedHeap::note_live`; WS-S3c): the live words reported and the heap rule's hold it.
- **No memory.** Nothing is kept between starts. `--gc-threads` replaces the count-up, and the
  reference executor with a Level 0 form copies at one thread without one. Windows' reservation arm
  counts up and places alike (WS-R1P.2).

**When to override it.** `--gc-threads <n>` (or `MANYTALK_GC_THREADS`) sets the count and skips the
count-up:

- **A start on a busy machine** counts up as it finds the machine, and nothing counts again later
  (D107: "a busy machine results in a different tune-in as the machine can well also stay busy. So
  a CLI override would be a better idea to handle this.").
  On the release machine a start beside 15 busy threads chose one thread, and its collections of a
  256 MB heap took 103 to 116 ms, where 15 copy threads beside the same load took 34.5 ms (9.2 ms on
  a quiet machine; RESULTS.md, WS-P9.1's `oversubscribed` row).
- **Large live heaps** (D108, D109). The knee is read on a copy of some tens of MiB and stopped
  mostly at 8 to 32 on the three machines read, while a churn over 1 GiB live (rung 10) paused far
  less at the cores less one than under the default (WS-P9.1, WS-P9.2; RESULTS.md's sections on the
  collector's build on each machine). So the documents advise `--gc-threads` with the cores less
  one from about half a GiB live: a reading of three machines, not a default. Rung 10's churn over
  1 GiB live paused 74.52, 96.43 and 84.29 ms on the release machine and the Windows and the Linux
  machine under the default, and 44.31, 18.83 and 26.85 ms at the cores less one (the reference
  executor); over 512 MiB the default passed the 50 ms on each (32.87, 29.39 and 22.57 ms).

**A reading explained.** `RuntimeDiagnostics copyThreads` on the release machine answered

```
#(8 18367 #compact 10927 #knee #(#(2 2623356 3084166) #(4 2623356 1769750) #(8 2623356 1094583) #(15 2623356 1307875)) 0 0 0 nil false 0)
```

The knee is 8 threads, V₀ 18 367 words (143 KiB), the placement `compact`; the count-up took
10 927 µs and ended at the knee. Then come its steps as `{ threads. words. nanos }`: 20 MiB took
1.09 ms at 8 threads and 1.31 ms at 15. No collection had run yet, so the last six fields — the
threads of the last collection and those it was offered, and the observer's comparison — are empty.
The count-up adds about 11 ms and 3.5 MiB to a start there, about 27 and 34 ms and 50 and 57 MiB on
the Windows and the Linux machine with 64 cores.

**The scratch graph and the measuring builds:**

- The scratch graph is trees of small objects with pages of 1 000 slots among their leaves, and a
  share of its words in salt, very small objects of 0 to 3 slots scattered among the pages and
  leaves (`count_up::SALT_PERMILLE`, 0 as shipped; D105, D108; WS-R1P.7, WS-R1P.8). The measuring
  build sets the share at run time with `MANYTALK_COUNT_UP_SALT`.
- A probe that tries the next count up on a session's own full collections stays in the measuring
  build `count-up-knobs` (`MANYTALK_GC_PROBE=1`) and is not shipped (D108, D109; WS-R1P.9): its
  one-collection comparison was flattered by a heap's growth and deflated by a collection's place
  in a loop.

**The observer** compares every full collection over 64 MiB live with the count-up's rate and
reports a mismatch when 4 of the last 8 read past 2.5 times the count-up's prediction
(`count_up::OBSERVER_FACTOR`, set from WS-P9.1's readings; `RuntimeDiagnostics copyThreads`,
`gc-log`). It changes nothing during a run, and a count chosen too low reads as on time to it.

## Weak references

The corpus's weak structures are cleared by the copy itself (ADR-023; WS-W1.1, WS-W2.1, WS-W2.2,
WS-W2.3; runtime layout version 10):

| Structure | Over | Format |
|---|---|---|
| `WeakIdentitySet` | `WeakArray` (`#type : #weak`) | the weak format, kind 4 |
| `WeakIdentityKeyDictionary` | `Ephemeron` (`#type : #ephemeron`) | kind 5 |

The copier records every weak object and ephemeron it moves and leaves their slots. Once the roots
are traced and the scan has drained, it asks the collection's **weak policy** for the treatment of
each one's own H1 tag (ADR-023 B.2; `mt_heap::weak`, the tables' `AuthorityTables::weak_treatment`
behind the hooks' `weak_policy`):

| H1 tag | Treatment |
|---|---|
| the runtime's own tables (tag 0) | allocation-weak |
| region 0, every shared region | strong |
| a process's or an actor's region, while lent or inside an attempt | strong |
| any other process's or actor's region | application-weak |

- **Lent or inside an attempt** means while a grant or a structured operation's default allocation
  lease lends the region, or while its domain is inside a transaction attempt; the processes the
  collection traces report it themselves.
- **Application-weak** clears an identity referent nothing else reaches to `nil`, a value never (a
  store refuses one, decided by the referent's header branch: D47).
- **Strong** forwards the slots as a pointer object's, so the referents live exactly as they would.
- **No access cost.** The policy is computed afresh at every collection, and no access path,
  barrier or cache changes.

**Ephemerons** (D.1). An ephemeron whose key the copy has not reached waits — the first deferral on
a key sets the GC mark of its from-space header and threads the waiters through its H1 — and is
released when the copy reaches the key, each at most once. Those still waiting when the scan drains
are cleared, key and value part together, so a value that reaches its own key keeps nothing alive.
The weak pass then clears the weak slots whose referents did not survive.

**The runtime's own weak structures** (WS-W2.3):

- the symbol table
  ([part 4](processes-and-scheduler.md#hand-overs-shared-state-and-code-modification); D.3), its
  array untraced and settled after the fixpoint: a Symbol nothing else reached
  leaves a tombstone in its slot, one in the frozen region is kept by its address before any load,
  every empty slot takes the new `nil`, and no entry moves, since its hash places it (ADR-038 B, H;
  WS-S1; `gc-log`'s `symbols_ns` and `symbol_slots` count the pass). No slot depends on another, so
  a large table's pass is a phase of the collection's job, the copy's and the compaction's, its
  threads sharing the slots (`gc::SymbolPass`; WS-S3); a small table's, a collection's at one thread
  and a re-form's rebuild run on the leader, in the copy while the helpers leave the job
  (`Leader::settle_alone`; WS-S3c). The copy reserves the array's place as its first step
  and copies no slot (`gc_par`'s `Job::reserve`; WS-S3b): the pass reads each slot in from-space and
  stores the settled word in to-space, and until then nothing reads the slots there;
- the actor table, whose idle, unheld records the ledger names to the copy as **ephemeron roots**:
  each record's reference the key, its behaviour, name, reporter and environment the value part
  (`mt_heap::EphemeronRoots`, settled after the fixpoint). The collection that finds an idle actor
  unreached passes it to `#terminated` and reclaims its record (D.4), and a spawn that finds the
  table full collects once before it refuses.

Nothing is finalized (Companion §1.4). An image's load holds every weak object but tag 0's, and
every ephemeron, strongly (D.6). A heap without weak objects pays no measurable cost for them; the
costs of weak arrays, ephemerons and the symbol table's pass are in ADR-023's notes of slices W2.1,
W2.2 and W2.3.

## The heap on Windows

The heap's semispaces are reserved and committed ahead of use, since
Windows' process heap would charge a heap's whole reservation at once (ADR-011 A.2's note):

- The reservation carves, committing up to a carve's end and beyond before it moves its own bump
  pointer. Every heap operation borrows the words carved below that pointer once, through a view
  that is `&Space` off Windows, so that no word access calls into `mt-platform` (ADR-024 B.6's
  note, ADR-027 B.1).
- The collector's copy keeps a view per copying thread, taken again whenever an index another
  thread carved reaches it, and commits its to-space ahead by a chunk's tail a thread and a label
  (ADR-032 F item 4; WS-R1P.2).
- On the reservation's arm the heap's commit charge is held within its ceiling: a pause past it
  gives back the excess alone, and a copy commits ahead only within the room left (ADR-034 C.6,
  D124; WS-RC4).
- The Windows build's run-time option `--zeroed-semispaces`, off by default, gives a process
  zeroed semispaces instead, half the ceiling each, the ceiling's commit from the heap's creation
  (ADR-027 B.2; ADR-034 C.6, D125).
