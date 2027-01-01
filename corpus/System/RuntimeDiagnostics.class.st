"I am the diagnostics namespace of spec §31, not a lifecycle API. Implementation diagnostics
(physical workers, attempts and retries, conflict metadata, queue state, grant tables, admission
ledger occupancy) are exposed here, as class-side messages added by the runtime crates when the
corresponding machinery exists. Everything answered here is an implementation observation
outside the logical lifecycle APIs and outside the Level 0 refinement guarantee (§21.6, §33.1
last distinction): it must not be used to make application decisions that are meant to have
reference semantics. Diagnostic grant observations are distinct from ordinary authority
inspection (§4.16.7). I have no instances.

Stage 2 (ADR-011 A.1, C.4): processes answers one read-only record { pid. name. band. state.
waitKind. steps. pool. inTransaction } per process the scheduler knows — pids, never worker
identities or ledger record indices; state is #runnable, #running, #waiting or #terminal,
waitKind the logical kind of a wait (#future, #checkpoint, #service, #sleep, #access, ...; #change,
an element of a SharedQueue or room in one; from
M6 #turn, a closed child waiting for its establishment, ADR-020 A.2, declared by slice M6.0;
#precedence, a process that a transaction holds back which conflicts kept discarding, or one that
waits for its turn to do so, §16.8.2) or nil, pool the pool the process is eligible for, #default or #secondary (the logical association
of §6.6, not a worker; ADR-011 H.1), and inTransaction whether the process runs a transaction —
inside one of its attempts or at its retry point — as attempts lists it (ADR-019 N, appended in
M5 so that the earlier indices keep their meaning). ledgerCounts answers the footprint
snapshot of the admission ledger as Integers, ten of M2 { children. childrenCapacity. endpoints.
endpointsCapacity. pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits. regions.
sharedStorages } and seven after them (its comment), comparable before and after an operation (X-27.6.10-01 is one equality).
checkpointTrace answers the checkpoint names passed since the last script install (or clear), in
pass order: the oracle a seed replays. collectGarbage runs a stop-the-world collection led by the
calling worker and answers the collection count (M2 slice 2, ADR-011 A.2). classTableIncludes:
answers whether the runtime's class table holds a class and its metaclass at their indices (the
M2 exit: a class declared at run time enters it as a code modification).

Code modification (ADR-014): codeModificationEpoch answers the code-modification epoch of §28.3,
which advances with every method installation and removal and every Smalltalk at:put:; isSealed:
answers whether the class side of a class, or the global binding a Symbol names, is sealed. layoutEpoch
answers the epoch that the last change of a class's instance variables made (§28.3).

Stage 4 (ADR-018 K): leases answers the live leases by kind and grant class, the range-granted
subdivisions, temporary footprints and lease-tree depths, scopes the live scopes, collections and
reductions by kind and state with their unsettled counts — counts and pids, never contents. Slice
M4.0 registered both primitives failing into their bodies; they answer since WS-A6 and WS-F3, and
the web tools' region and lease inspector shows them (diag.grants).

Stage 5 (ADR-019 N): attempts answers the live transactions of the processes the scheduler holds,
oldest first, at most 1024 of them (attempts: aLimit asks for fewer), one read-only record { pid.
name. retries. state. waitKind. reads. redo. undo ... } each: retries the attempts the transaction
discarded so far, state #running, #parked, #committing (held before its commit) or #retrying (at
its retry point between two attempts, no log), waitKind the kind of a parked process's wait or
nil, and the sizes of the read set, the redo buffer and the undo log — the read set holds the state
of the grants too, over what the attempt wrote or was refused; counts and pids, never
contents, locations or versions. A process another worker runs at that moment (the parallel
executor) is not listed. Built by WS-T1.3; the web tools' provisional-attempts view (WS-E6)
reads it.

Stage 6 (ADR-020 N.1; WS-E7.1): each record goes on { ... grants. layers. parent. position. mode.
member. outcome. reexecutions. family }, the first eight keeping their indices: grants the
transaction-local grants the process holds (I.8; a member's per-position grants, for a family's
parent the operation's own), layers the depth of its open atomicNested: layers. The members of a
closed-child family — the invocations of a parallelCollect:, parallelDo: or reduction inside a
transaction — are listed too, under their transaction's age, a member whose candidate outcome is
handed in and waits on #turn for its establishment included: parent the pid of the family's parent
(the attempt that admitted the operation), position its logical position (0 for the first, ADR-020's
C0), mode #head or #candidate (since WS-F4.2 a member started ahead of its predecessors'
establishment is a #candidate until its turn, when it is promoted to #head or runs again as the
head), member its state — #running, #complete (its candidate outcome complete: held at
#childCompleted or waiting for its turn), #awaitingTurn (M6b: a candidate waiting for its turn
before a nested admission or an access, or to run again as the head after its witness log passed its
bound), #reexecuting or #abandoning (its transaction doomed) —, outcome a complete member's
candidate outcome kind (#succeeded, #failed, #cancelled, #exhausted), provisional until established
(spec 20.12.1), when the member settles and is listed no more, and reexecutions its re-executions so
far; all six nil for an outer attempt. family is nil but in the record of a family's parent, where
it is the family's read-only entry { owner. positions. frontier. succeeded. failed. cancelled.
invalidations. reexecutions. window. unstarted. doomed }: the owner's pid, the positions, the
frontier (the positions established so far, in logical order), the established successes, failures
and cancellations, the invalid contributions discarded and the members' re-executions, the window
(positions that may run past the frontier as candidates: speculationWindow, the session's
--speculation-window, 16 by default, or 0 for an operation a sequential lending chains; M6b,
WS-F4.2), the positions not started and whether the transaction is doomed — one entry per family, a
nested family's in the record of the member that admitted it, so the parent pids make the families a
tree under their parents' attempts. Counts and pids only, never contents, locations or versions; a
family is read under its own lock or from its atomics. Here and in processes a process's String name
is answered as a copy: a name set inside an attempt or a member lives in its provisional storage. No
lifecycle operation shows a member or a transaction-local grant (section 4.16.7; the web tools'
diag.attempts and diag.grants show them as diagnostics).

M7 (ADR-021 D.3, D.7, E.1, E.4 h; slice WS-A11.1): ownerOf: answers an object's owning domain as
{ domain. pid. actor. referenceFree } — #process, #actor, #shared, #image, #value, #runtime,
#readOnly, #escrow, #discarded or #retired, never a tag, an address or a worker (the inspector's
diag.owner); collections the collector's counters { count. totalMillis. maxMillis. lastLiveWords.
lastRootsVisited }; tagBudget the tag budget { issued. retired. credits. remaining }, counting
only — since slice WS-A12.3 { ... reissued }, the retired tags a full collection's census
returned (ADR-022 J row 5) —; and each record of leases goes on { ... regionKind. regionId }, the
lease's region by its domain's kind and its diagnostic id (RegionDescriptor >> regionId), nil for
shared storage.

M8 (ADR-022 N.1, N.3, A.3; §21.1, §21.6, §31; slice M8.0): levelZeroMode answers the
session's Level 0 mode, #restricted when it runs restricted Level 0 (manytalk --level0, the one
entry point, off by default) and #disabled otherwise — the one fact of the staged-conformance
statement that is the session's rather than the image's, which StagedConformance current reads
—, and levelZero the session's record { mode. candidates. attempts. accepted. dropped.
droppedByGuard. droppedByException. droppedByEpoch. droppedByCancellation. droppedByPressure.
helped. waited. rewinds. suppressed. liveAttempts }: the mode, then counts only, never a value or
a location. Since WS-L1.1 the attempts run and the counts move: a send whose method may speculate
is a candidate, an attempt is issued for it on a helper worker and its result accepted at the
first observation, or the attempt is dropped — by a guard, a signal, a moved code epoch, a
cancellation or a resource refusal — and its issuing frame rewound to the send, which executes
inline; a session without --level0 counts nothing, every count 0. The third reader,
withoutLevelZeroDo:, turns candidacy off for a block's extent in the calling process (F.2;
WS-L1.2 built it with its primitive). Since WS-L1.2 attempts lists the live speculative attempts
of the processes beside their transactions: each record holds #level0 among its values — see
attempts —, the owner's pid and name, the attempt's state, the method's class and selector and
the slot; and processes marks a process waiting on its own attempt with the waitKind #level0. Like
everything here, they are implementation observations outside the Level 0 refinement guarantee
(§21.6): an application that reads them, or turns candidacy off with the third, is outside the
whole-execution refinement guarantee and must not make decisions meant to have reference
semantics from them; turning candidacy off changes no reference semantics, since both runs are
reference executions.

M9 (ADR-028 A.2, R.1, R.3; slices M9.0 and WS-L2.1): under manytalk --level0=broad, broader Level
0's flag beside --level0, levelZeroMode answers #broad — the session runs restricted Level 0 whose
continuation runs on past stores as a chain of segments, released or recovered at resolution —,
and levelZero's
record goes on after liveAttempts with the chain's counts { ... segments. released. recovered.
recoveredByInterference. recoveredByDrop. recoveredByEpoch. recoveredByAuthority.
recoveredByCancellation. recoveredByExhaustion. storesLogged. sharedReads. sharedWrites.
writesReleased. resolvedByStepBound. resolvedAtPickEnd }, 30 fields in all, counted since slice
WS-L2.1 (the last two apart since slice WS-K13, ADR-029 K row 10) and 0 without
--level0=broad — recoveredByExhaustion since slice WS-L2.4, the recoveries of the fault-injection
build's exhaustion after a release (ADR-028 F.2). They are implementation observations under this
comment's rule as the others are (§21.6, §31). Since slice WS-L2.3 (ADR-028 J.4, R.1) the
predictor's lessons last until their method changes, a site whose segments keep recovering is
suppressed apart from the method's other sites, and the workers share their lessons;
resetLevelZeroPredictor starts the predictor afresh on every worker and answers nil, a diagnostic
that changes no reference semantics, as Conformance-LevelZero's tests and the test runner's seeds
use it.

M8, the workers (ADR-021 D.7, ADR-022 J row 9 and L.5 as amended by the owner's decision D43;
slice WS-E9.2): each worker publishes the process it runs, a relaxed word read by these
diagnostics only, never by a scheduling decision. workers counts them — { executor. total. busy.
attempts. spinning. sleeping. pools }, a pool's record { pool. workers. busy. attempts.
spinning. sleeping } —, physical workers by number only, never which runs what (§31 allows them;
ADR-006 hook 10). Each record of processes goes on { ... workers. workerParts }: the workers
active for the process — the one running it, those running its speculative attempts' shells
(under its pid) and those running the members of its structured operations, a member of a
member's operation included — and the read-only { running. attempts. members } they sum, so that
an evaluation running a parallelCollect: over fifteen workers counts fifteen; and under the
parallel executor a process another worker runs, which its worker holds, is listed with its name
and steps (the snapshot is read inside a world stop whenever another worker runs anything, each
worker publishing its process's object and steps as it parks), where before it showed neither.
Now and then it still shows neither: the comment of processes says when.

Weak references (ADR-023 D.5; slice WS-W2.1): weakReferences answers the session's record
{ cleared. ephemeronsCleared. symbolsDropped. actorsCollected } — the weak slots the collections
cleared, the runtime's tables included; the ephemerons cleared (since slice WS-W2.2); since slice
WS-W2.3 the Symbols the collections dropped from the symbol table, which nothing else reached
(D.3), and the idle actors they reclaimed because nothing reached their reference (D.4), counted
among actorCounts' reclaimed too. Like collections, a count of what the collector did, never of
what an application may rely on: when a collection clears an entry nothing else reaches is not
promised (ADR-023 A.4).

The copy threads (ADR-032 B, D.3 to D.6; slice WS-R1P.4): copyThreads answers the read-only
{ knee. breakEvenWords. placement. countUpMicros. ended. steps. lastThreads. lastPlanned.
observed. lastSlowdownPermille. mismatch } — the most threads a collection copies with (the
count-up's knee at the session's start, --gc-threads' count, one under the reference executor
with a Level 0 form), the volume below which one thread copies alone (V0, in words; 0 without a
count-up), where the copy threads go (#compact, #spread or #none), the count-up's time in
microseconds and why it ended (nil without one), its steps { threads. words. nanos }, the threads
that copied the last collection and those it was offered, and the observer's comparison of the
full collections over 64 MiB live with the count-up. Like collections, counts of what the
collector did, never a worker or an address.

The sliding compaction (ADR-034 B.4; slice WS-RC2): under manytalk --gc-compact auto, the
default, a full collection compacts the heap in place where its copy would not fit under the
heap's ceiling (--heap-limit), so that a live set up to about 0.98 of the ceiling runs where a
copy needs twice it. collectGarbageCompacting runs one on request and gives memory back (a copy
under --gc-compact never), and answers the collection count as collectGarbage does; compactions
answers the read-only { compactions. lastMillis. maxMillis. lastLiveWords. lastMovedWords.
densePrefixWords. lastThreads. setting. switches. sideTableWords }. collections is unchanged.

The System reporter (§31; slice WS-E10.2, the web tools' System view): heap answers the heap now,
the read-only { ceilingWords. fixedWords. thresholdWords. carvedWords. touchedWords. lastMillis.
elapsedMillis. copyThreads. breakEvenWords. switched. copyThreadsMaximum } — the ceiling or the
fixed heap, the threshold, the carved and the touched words, the last pause, the session's wall
time, the copy threads and V0 in force, auto's switch, the most copy threads a run-time setting
takes —, and seed the scheduler's seed (manytalk --seed). Two settings of the collector change at
run time, each inside a world stop, so that no collection is under way, and from the next
collection on: copyThreads: anInteger, --gc-threads N's meaning (V0's rule off; at most the
processors the process may use less one, but the start's count; refused under the reference
executor with a Level 0 form, where every copy stays at one thread so that a seed repeats, ADR-032
question 2's scope), and compactionSetting: aSymbol, --gc-compact's (#auto and #always both ways,
#never where the heap holds what never from the start would hold; ADR-034 B.1 as amended). After
either, auto's switch is decided again by one rule. Each answers what it replaced; a refusal is
InvalidArgument naming why, before any change. Any code of the image may send them — a test, an
evaluation, a server's session —, and their effect is the session's, process-wide and not rolled
back: SECURITY.md says so. copyThreads keeps the knee and V0 the start found; compactions reports the setting in
force. Like everything here they are implementation observations and controls of the
implementation, outside the logical lifecycle APIs and the refinement guarantee (§21.6): no
decision meant to have reference semantics may read them, and setting them changes no reference
semantics, only where and how fast the collector works.

The frozen code region (ADR-033 stage C, H.1; slice WS-FC1): under manytalk --gc-frozen-code on
the session's load lays the image's code — its methods and blocks, their inner objects and
read-only literals, the Symbols and the completed values — out in a region of its own that no
collection copies or traces, its slots that refer out of it visited as roots. frozenCode answers
the read-only { setting. words. objects. outwardSlots. formMillis. loadMillis. reforms. declined.
reclaimedWords. foldedWords. lastReform }: #on or #off, the region's words, objects and outward
slots, what the region itself cost the load and what the whole load took, and its re-forms
(ADR-033 G.7, H.9; slice WS-FC3). collectCodeGarbage re-forms it on request: in one stop the
methods replaced since the load or the last re-form, and what only they reached, are reclaimed,
and the code installed since is folded into the region, so that later collections copy neither;
then the collection copies as collectGarbage does. A ceiling's pressure re-forms it too, where
the region's garbage would make the heap compact. collections, heap and compactions count the
semispaces alone.

The idle trigger (ADR-032 E.10; slice WS-K92, the administrator's decision D189): a served image
(manytalk serve, manytalk mcp; --gc-idle elsewhere) collects once when it has been quiet for a
while, so that the next request does not meet the stop. idleTrigger answers its counts, the
read-only { on. collections. waits. backstops. backstopWaits. unworthy. unfit. pendingTurns.
deferred. lastPredictedMicros. lastMicros. longestPredictedMicros. longestMicros }: whether it is
on, its collections and those a process waited for, the memory backstop's compactions and their
waits, the quiet gaps it declined (not worthwhile, the predicted pause past the bound, an actor's
turn pending), the decisions a timer put off, and the last and the longest idle collection's
predicted pause and pause in microseconds. Counts only; collections counts its collections too.

The pressure counters (slice WS-E11; the web tools' System view, groups A, C and D): collections
goes on, its first five elements in their places, with the collections by what asked for them —
byThreshold, byRequest, byIdle, bySave, byBackstop, byLocalSpaceFull, byLayoutChange: the heap rule's
threshold, a request (collectGarbage and its siblings, the test runner's, GC stress), the idle
trigger, an image's save, the idle trigger's memory backstop, the process-local young space's refill
refused with space 3 carved out to the allocation bound (only under manytalk --low-latency), and a
change of a class's variables, which the objects that exist get in a collection (§28.3) — and
by their pause — pausesBelow1Ms, pauses1To10Ms, pauses10To50Ms, pauses50To100Ms, pausesFrom100Ms;
50 ms and more are the holds' hiccups —, both counted at each collection's end and each summing to
count (ADR-032 E). transactions answers the session's totals of transactions { commits. retries.
conflicts. waits. aborts. abortsByException. abortsByCancellation. abortsByExhaustion }, counted
where an outer attempt ends (ADR-019 N as amended), and jit the JIT's reading { setting. entries.
compiled. compiledBytes. usedBytes. budgetBytes. limitBytes. flushes. grows. full. exits }, the
code region's counts as they stand and the exits from compiled code by cause only where
MANYTALK_JIT_STATS merges them already (ADR-036 as amended). Like everything here, counts only,
counted on slow paths, never per store, allocation, send or exit.

Low space, the almost-out-of-memory signal (ADR-032 E.11; the administrator's decision D200; slice
WS-LS1): under a ceiling (--heap-limit, or the default of a quarter of memory) or --heap-fixed the
heap reads, at the end of every global collection, its live words against its bound. It enters
low space at a collection that leaves 3/4 of the bound or more live and leaves it at one that
leaves 0.6 or less; while low it becomes critical after 5 allocation-driven collections in a row
each leaving under 2 % of the bound free, and returns to low at one that leaves 5 % or more.
lowSpace answers the read-only { state. signals. episodes. criticals. liveWords. boundWords.
roomWords. lowestRoomWords. inRow. sinceMillis. waiting. changes. enteredAt. criticalAt }: #normal,
#low or #critical, the entries into either level, the episodes, the entries into critical, the
last collection's words, the least room of the episode, the critical row's length, the episode's
age in milliseconds, the processes waiting for a signal, the level changes, and the collection
count at the last entry into each level. manytalk run, test, serve and mcp write one line on
standard error at each entry, at most one a minute per level. A signal, never an error: the out of
memory of a request that does not fit stays as it was (ADR-032 E.8, D199). A process watches for
it (slice WS-LS2): awaitLowSpaceAfter: answers the signal count at once when it moved past the
count given, and otherwise waits (#lowSpace) until the executor wakes it after the signal's
collection; watchLowSpace registers the process's events with every level change, entries and
exits, which lowSpaceChanges counts; unwatchLowSpace (and Processor unwatchAll) withdraws it."
Class {
	#name : #RuntimeDiagnostics,
	#superclass : #IdentityObject,
	#category : 'System'
}

{ #category : #'instance creation' }
RuntimeDiagnostics class >> new [
	^ self shouldNotImplement
]

{ #category : #scheduling }
RuntimeDiagnostics class >> processes [
	"An Array of read-only records { pid. name. band. state. waitKind. steps. pool.
	inTransaction. workers. workerParts }, one per process the scheduler knows (§31; ADR-011
	C.4; ADR-019 N); since slice WS-E9.2 (ADR-022 L.5 as amended by D43) workers counts the
	workers active for the process — the one running it, those running its speculative attempts
	and those running the members of its structured operations at any depth — and workerParts is
	the read-only { running. attempts. members } it is the sum of; and a process another worker
	runs under the parallel executor is listed with its name and steps (the class comment). Since
	slice WS-Y4 (ADR-037) two more: localWords and localFreezes, the process's local domain's
	chunk words and freezes under manytalk --low-latency (nil without it, 0 without a domain).
	Under the parallel executor a running process can be listed without its name and its steps, as nil
	and 0: for a moment, while a worker takes it up or waits to stop the others, and for as long as
	it waits in the operating system, such as for output that nobody reads. Its pid is always there."
	<primitive: #processesSnapshot>
	self primitiveFailed
]

{ #category : #scheduling }
RuntimeDiagnostics class >> workers [
	"The scheduler's workers, counts only (§31; ADR-021 D.7, ADR-022 J row 9; slice WS-E9.2): a
	read-only { executor. total. busy. attempts. spinning. sleeping. pools } — #reference or
	#parallel, the worker threads, those running a process or a speculative attempt now, those of
	them running an attempt, the idle ones polling for work and asleep —, pools an Array of
	read-only { pool. workers. busy. attempts. spinning. sleeping }, one per pool (#default, and
	#secondary under --secondary-pool N). Never which worker runs what."
	<primitive: #workersSnapshot>
	self primitiveFailed
]

{ #category : #actors }
RuntimeDiagnostics class >> actors [
	"An Array of read-only records { name. state. activeTurn. queued. capacity. pendingSenders.
	turns. failures. referenceHash }, one per actor that exists — accepting, closing, or
	terminated and not yet reclaimed — in spawn order (§31.1; ADR-017 F.1): counts and pids only,
	never actor contents; activeTurn is the active turn's pid or nil, referenceHash the identity
	hash of the actor's reference (no table index is exposed). A terminated actor's record is
	reclaimed once nothing refers to it any more (ADR-017, M4 slice 0), and since slice WS-W2.3 an
	idle actor's once a collection finds nothing reaching its reference (ADR-023 D.4): it is then
	counted by actorCounts, not listed, and its reference still answers #terminated."
	<primitive: #actorsSnapshot>
	self primitiveFailed
]

{ #category : #actors }
RuntimeDiagnostics class >> actorCounts [
	"A read-only { existing. reclaimed. capacity }: how many actor records exist now (the records
	actors lists), how many were reclaimed in this session — the idle actors a collection reclaimed
	included (ADR-023 D.4; weakReferences counts those apart) —, and how many may exist at once
	(the actor table's capacity, manytalk --ledger-actors; ADR-017 F.1, M4 slice 0). Counts only."
	<primitive: #actorCounts>
	self primitiveFailed
]

{ #category : #actors }
RuntimeDiagnostics class >> waitChains [
	"An Array of the known wait chains, each { edges. cycle } with edges an Array of { pid. actor.
	waitKind. request. target. targetPid. known } (§31.1; ADR-017 F.2): which process — the turn
	of which actor — waits on what, a request's destination actor and whether that request is
	#queued or #active (#pending: a sender waiting for mailbox capacity), the process the wait
	depends on, and whether the chain returns to a process or actor already on it. Edges the
	runtime cannot follow (services, sleeps, checkpoints, leases) are marked known: false and end
	their chain. Diagnostics only: it grants no access to actor contents and resolves nothing."
	<primitive: #waitChainsSnapshot>
	self primitiveFailed
]

{ #category : #transactions }
RuntimeDiagnostics class >> speculationWindow [
	"How many positions past a closed-child family's frontier may run ahead of their turn as
	candidates inside a transaction — the session's manytalk --speculation-window, 16 by default;
	0 runs every member after its predecessors (ADR-020 J.2; spec 27.5: the runtime may limit
	speculative depth). A family's entry in attempts repeats it (0 for an operation whose
	positions a sequential lending chains). An implementation observation, for a test that
	asserts what a window decides; nothing of an application should depend on it."
	<primitive: #speculationWindow>
	self primitiveFailed
]

{ #category : #levelZero }
RuntimeDiagnostics class >> levelZeroMode [
	"The session's Level 0 mode (ADR-022 A.3, N.1; §21.1): #restricted when the session runs
	restricted Level 0 (manytalk --level0), #broad when it runs broader Level 0 (manytalk
	--level0=broad; ADR-028 A.2, R.1, since slice M9.0), #disabled otherwise — the one fact of the
	staged-conformance statement that is the session's, which StagedConformance current reads.
	An implementation observation outside the Level 0 refinement guarantee (§21.6): no application
	decision meant to have reference semantics may depend on it."
	<primitive: #level0Mode>
	self primitiveFailed
]

{ #category : #levelZero }
RuntimeDiagnostics class >> levelZero [
	"The session's restricted Level 0 record (ADR-022 N.1, N.3, B.4; §31): a read-only
	{ mode. candidates. attempts. accepted. dropped. droppedByGuard. droppedByException.
	droppedByEpoch. droppedByCancellation. droppedByPressure. helped. waited. rewinds. suppressed.
	liveAttempts } — the mode as levelZeroMode answers it, then session-wide counts: the sends
	considered for an attempt (a method that may speculate, its cost hint met), the attempts
	issued, accepted and dropped, the drops by cause (a guard, a signal, a moved code epoch, a
	cancellation or a rewind past the attempt, a resource refusal), the observations that ran an
	attempt on their own worker or waited for one, the rewinds of an issuing frame to its send, the
	candidacies the predictor suppressed and the attempts live now. Counts only, never a value or a
	location; counted since WS-L1.1, every count 0 without manytalk --level0. Since slice M9.0
	(ADR-028 R.1) the record goes on with broader Level 0's chain counts — segments, released,
	recovered, recoveredByInterference, recoveredByDrop, recoveredByEpoch, recoveredByAuthority,
	recoveredByCancellation, recoveredByExhaustion, storesLogged, sharedReads, sharedWrites,
	writesReleased, resolvedByStepBound, resolvedAtPickEnd: the segments opened, released and
	recovered, the recoveries by cause, the owned stores logged, the shared reads recorded and writes
	buffered, the writes released, the chains B.7's step bound resolved and those resolved at a
	pick's end with a write buffered (apart since slice WS-K13, ADR-029 K row 10) —, counted since
	slice WS-L2.1
	(recoveredByExhaustion since WS-L2.4: the fault-injection build's exhaustion after a release,
	ADR-028 F.2), each 0 without manytalk --level0=broad.
	Read while other processes go on: liveAttempts may be off by the attempts that began or ended
	meanwhile, and is never below 0.
	Outside the Level 0 refinement guarantee (§21.6)."
	<primitive: #level0Stats>
	self primitiveFailed
]

{ #category : #levelZero }
RuntimeDiagnostics class >> withoutLevelZeroDo: aBlock [
	"Evaluate aBlock, a block without arguments, with restricted Level 0's candidacy off for its
	extent in the calling process, and answer its value (ADR-022 N.1, F.2): no send of the
	extent is considered for a speculative attempt — a count on the process, raised here and
	lowered however the block ends: its return, a non-local return, an exception's unwinding, a
	cancellation —, and the attempts the caller had live are resolved before the block runs (the
	primitive is a diagnostics barrier). Other processes, the block's children included, keep
	their candidacy. Both executions, with candidacy and without, are reference executions, so it
	changes no reference semantics; it is how Level0WorkloadTest computes the oracle's digest in
	the same process. Like every reader here it is outside the Level 0 refinement guarantee
	(§21.6): an application that turns candidacy off with it must not decide anything meant to
	have reference semantics by it. Without manytalk --level0 it evaluates the block all the
	same. Anything but a block without arguments is refused with InvalidArgument before effect.
	Built by WS-L1.2."
	<primitive: #level0WithoutDo>
	^ InvalidArgument signal: 'RuntimeDiagnostics withoutLevelZeroDo: takes a block without arguments'
]

{ #category : #levelZero }
RuntimeDiagnostics class >> resetLevelZeroPredictor [
	"Start Level 0's predictor afresh and answer nil (ADR-028 R.1, J.4 item 3; corpus choice):
	every worker forgets the lessons its predictor kept — a method a drop or a refusal suppressed,
	a run of attempts that overlapped nothing, a site whose segments kept recovering — and the
	table the workers share is emptied, so that a method a lesson suppressed is a candidate again;
	the calling worker forgets at once, every other one at its next quantum under Level 0. A
	lesson lasts until its method changes, a code modification elsewhere keeping it, so this is how
	Conformance-LevelZero's tests and the test runner's seeds start without an earlier one's
	lessons. The live attempts of the caller are resolved first (the primitive is a diagnostics
	barrier). Candidacy is no part of the reference language, so it changes no reference semantics;
	like every reader here it is an implementation observation outside the Level 0 refinement
	guarantee (§21.6). Without manytalk --level0 it forgets what nothing consults. Built by
	WS-L2.3."
	<primitive: #level0ResetPredictor>
	self primitiveFailed
]

{ #category : #ledger }
RuntimeDiagnostics class >> ledgerCounts [
	"The footprint snapshot of the admission ledger: { children. childrenCapacity. endpoints.
	endpointsCapacity. pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits.
	regions. sharedStorages. leases. leasesCapacity. scopes. aggregatesCapacity.
	temporaryFootprints. offerChannels. offers } (harness requirement 10; X-27.6.10-01/02, C-6-004;
	the elements 11 to 15 are ADR-018 J's: the live leases and the lease capacity, the live structured
	operations and the aggregate capacity, the temporary footprints; the last two ADR-041 I.1's: the
	channels of the children and operations that a process supervises, and their offers)."
	<primitive: #ledgerCounts>
	self primitiveFailed
]

{ #category : #classes }
RuntimeDiagnostics class >> classTableIncludes: aClass [
	"Whether the runtime's class table — the table the test runner and the image tools
	enumerate — holds aClass and its metaclass at their class indices. A class declared at run
	time enters it by a code modification with the world stopped (ADR-015 H7); RuntimeTablesTest
	checks that concurrent definitions keep every entry."
	<primitive: #classTableIncludes>
	self primitiveFailed
]

{ #category : #values }
RuntimeDiagnostics class >> isReferenceFree: anObject [
	"Whether anObject is reference-free (ADR-016 §2): an immediate, nil, or a completed value
	whose representation holds no identity reference at any depth — the mark completion records
	in the header (FORMAT bit 14) and the boundary engine and the failure encoder read, admitting
	such a value in O(1). An implementation observation for tests (§31): equality, hashing and
	the value's protocol never observe the mark, and no application primitive answers it."
	<primitive: #valueIsReferenceFree>
	self primitiveFailed
]

{ #category : #values }
RuntimeDiagnostics class >> isAscii: anObject [
	"Whether anObject is a byte value of the ASCII kind (ADR-021 E.4 b): a String, Symbol or
	ByteArray whose bytes completion found all ASCII, which it records in the header's format
	kind (variableByteAscii), so that String >> at: and size answer it in constant time. False
	for anything else — a value with other bytes, one completed before the kind existed, an
	identity object, an immediate. The kind is set at completion only, never by a reader. An
	implementation observation for tests and the bootstrap fixpoint (§31): equality,
	hashing and the value's protocol never observe it, and no application primitive answers it."
	<primitive: #valueIsAscii>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> collectGarbage [
	"Runs a stop-the-world collection led by the calling worker and answers the number of
	collections so far (§29; ADR-011 A.2). Every other worker parks at a safepoint while the
	collector moves their processes' objects: the hand-over H2 of ADR-015 that
	HandOverTest checks word by word."
	<primitive: #collectGarbage>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> collectGarbageCompacting [
	"Runs a full collection led by the calling worker that compacts the heap in place and gives
	memory back, and answers the number of collections so far (ADR-034 B.4; §29; slice WS-RC2):
	under every setting of manytalk --gc-compact but never, where it copies, so that code that
	sends it runs on every build. In its pause the idle semispace's pages are given back before
	the compaction's side tables are touched, and after it the active one's above the threshold
	and the side tables'; nothing is touched ahead until the next collection: an application about
	to go idle returns memory. Its price is the next copy's first touch of the pages given back,
	about 52 ms per GiB live on the release machine. It never fails; inside an open attempt it is a
	diagnostic, not rolled back, as collectGarbage is. VisualWorks' ObjectMemory compactingGC is
	the familiar name."
	<primitive: #collectGarbageCompacting>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> collectLocalGarbage [
	"Runs a local collection of the sender's allocation domain and answers the number of local
	collections so far (ADR-037 D, E.3; the administrator's decision D193 (3); slice WS-Y3): under
	manytalk --low-latency the objects the sending process allocated in its local space and no
	longer reaches are recycled in place, only that process waiting and nothing moving; the
	collector's global stops take the local spaces as they take everything (collectGarbage).
	Without the switch it collects nothing. It never fails."
	<primitive: #collectLocalGarbage>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> collectCodeGarbage [
	"Runs a full collection led by the calling worker that first re-forms the frozen code region,
	and answers the number of collections so far (ADR-033 G.7, H.9; §29; slice WS-FC3): where the
	session's load formed the region (manytalk --gc-frozen-code on), in one stop the methods
	replaced since the load or the last re-form, and what only they reached, are reclaimed, and
	the methods installed since — with their blocks, literals and the Symbols they name — are
	folded into the region, so that later collections copy neither; then the collection copies as
	collectGarbage does. Without a region, or where the copy would not fit a ceiling even with the
	region's garbage counted, it is a requested collection. frozenCode reports the re-forms. It
	never fails; inside an open attempt it is a diagnostic, not rolled back, as collectGarbage is,
	and the attempt's objects are never folded. A long session that recompiles much sends it
	after its recompiles, as VisualWorks' perm save rebuilds perm space."
	<primitive: #collectCodeGarbage>
	self primitiveFailed
]

{ #category : #'code modification' }
RuntimeDiagnostics class >> codeModificationEpoch [
	"The code-modification epoch of §28.3 as an Integer: it advances with every method
	installation or removal and every Smalltalk at:put: (ADR-014 §3), so two readings around an
	operation tell whether it was code modification."
	<primitive: #codeModificationState>
	self primitiveFailed
]

{ #category : #'code modification' }
RuntimeDiagnostics class >> layoutEpoch [
	"The code-modification epoch that the last change of a class's instance variables made (§28.3),
	0 before the first. Read it before you read a class's variables to change them or to compile
	for them: Behavior class >> privateReshape: refuses a change made up before the latest."
	<primitive: #layoutEpoch>
	self primitiveFailed
]

{ #category : #'code modification' }
RuntimeDiagnostics class >> isSealed: aClassOrSymbol [
	"Whether the class side of a class (its class variables and class-side instance variables not
	declared var), or the global binding a Symbol names, is sealed (ADR-014): read-only to
	ordinary execution, rebound only by code modification."
	<primitive: #codeModificationState>
	aClassOrSymbol isSymbol ifTrue: [ ^ KeyNotFound signalFor: aClassOrSymbol ].
	^ InvalidArgument signal: 'isSealed: takes a class or the name of a global'
]

{ #category : #scheduling }
RuntimeDiagnostics class >> checkpointTrace [
	"The checkpoint names passed since the last script install (or clear), in pass order."
	^ ScheduleScript checkpointTrace
]

{ #category : #structured }
RuntimeDiagnostics class >> leases [
	"Diagnostics of the live leases (spec §31, §4.16.7; ADR-018 K): an Array of read-only
	records { kind. class. state. holderPid. depth. coverage. transaction. regionKind. regionId },
	one per live lease —
	kind #exclusive, #readOnly or #allocation; class #ordinary, or #transactionLocal for a grant of
	a plan admitted inside a transaction (ADR-020 I.8); state #active, #returning or #returned (a
	sequential lending's record between grants); depth the lease's distance from the root of its
	lease tree; coverage #subtree, #range, #union, #fresh, #sharedStorage, or #none without a live
	grant; transaction the age of a transaction-local lease's transaction (the id of its first
	attempt), nil for an ordinary one; regionKind and regionId (ADR-021 D.7, slice WS-A11.1) the
	lease's region — a borrow's footprint's, an allocation lease's destination — by its domain's
	kind (#process, #actor, #shared, #image for region 0, #escrow, #discarded, #runtime, or
	#retired once it is gone) and its diagnostic id, the number RegionDescriptor >> regionId
	answers, both nil for a borrow of shared storage, which has no region. Counts, pids and ids
	only, never contents, addresses or another
	process's storage; being diagnostics, it reports grants of every class (§4.16.7), which the
	ordinary inspection (OwnedRegion >> grants, SharedRegion >> grants) never does. A structured
	child's default allocation lease has no lease record and is not listed (ADR-018 A9.1)."
	<primitive: #leasesSnapshot>
	self primitiveFailed
]

{ #category : #values }
RuntimeDiagnostics class >> unicodeVersion [
	"The version of Unicode by which Character and String tell letters and upper and lower case, such as
	'18.0.0': that of the toolchain that built this program. Two programs of one ManyTalk version may differ
	in a letter that only the newer Unicode has."
	<primitive: #unicodeVersion>
	^ self primitiveFailed
]

{ #category : #structured }
RuntimeDiagnostics class >> leasesIssued [
	"How many leases, borrows and allocation leases, of what it owns the active process has lent and not
	got back (§31): each keeps its own access, and everybody else's but the holder's, suspended (§4.15.6).
	What a holder lends on from its lease is not counted. An evaluation that waits at its error tells its
	count to whoever decides how it goes on (ToolSession; ADR-035)."
	<primitive: #leasesIssued>
	^ self primitiveFailed
]

{ #category : #structured }
RuntimeDiagnostics class >> scopes [
	"Diagnostics of the live structured operations (spec §31; ADR-018 K): a read-only Array of
	read-only rows { kind. state. ownerPid. positions. unsettled. cancelled }, one per live task
	scope, collection or reduction — kind #scope, #collect, #do, #collectTransfer, #fixedTree
	or #associative; state #open, #settling, #settled or #exited; the owner's pid; the
	positions, the members not settled yet, and whether the operation was cancelled. Counts and
	pids only, never contents (WS-F3; the web tools show it under diag.grants)."
	<primitive: #scopesSnapshot>
	^ self error: 'RuntimeDiagnostics scopes is not available yet (primitive #scopesSnapshot)'
]

{ #category : #transactions }
RuntimeDiagnostics class >> attempts [
	"Diagnostics of the live transactions (spec §31; ADR-019 N, ADR-020 N.1): a read-only Array of
	read-only records { pid. name. retries. state. waitKind. reads. redo. undo. grants. layers.
	parent. position. mode. member. outcome. reexecutions. family }, one per process that runs a
	transaction and one per closed-child family member, oldest first by the transaction's age,
	then by pid, at most 1024 — the process's pid and name, the attempts the transaction discarded
	so far, the state (#running, #parked, #committing, #retrying), the wait kind of a parked
	process or nil, the sizes of the read set (the shared locations read, and one entry more for each
	storage written, the state of its grants), the redo buffer and the undo log, the
	transaction-local grants held, the open atomicNested: layers; a member's parent pid,
	position, mode (#head, #candidate), state (#running, #complete, #awaitingTurn, #reexecuting,
	#abandoning), candidate outcome kind (provisional until established) and re-executions, nil
	for an outer attempt; and in a family's parent's record the family's entry { owner.
	positions. frontier. succeeded. failed. cancelled. invalidations. reexecutions. window.
	unstarted. doomed }, nil otherwise (the class comment). Since WS-L1.2 (ADR-022 N.1) the live
	speculative attempts of restricted Level 0 are listed among them, ordered by their attempt ids,
	each a record of twenty-one elements whose first seventeen keep the meaning above — its owner's
	pid and name (an attempt runs under its owner's), retries 0, the state #issued (a preempted or
	held attempt too), #running, #done or #dropped, the waitKind nil, the counts 0, the family's
	elements nil — followed by { kind. class. selector. slot }: #level0, the name of the method's
	class as a String, its selector and the slot of the owner's table; a process lists another's,
	its own being resolved before the snapshot. Counts, names and pids only, never contents,
	locations or versions. The selector and its fields are corpus choices (§31 asks for
	diagnostics, not this protocol)."
	<primitive: #attemptsSnapshot>
	^ self error: 'RuntimeDiagnostics attempts is not available in this runtime (primitive #attemptsSnapshot)'
]

{ #category : #transactions }
RuntimeDiagnostics class >> attempts: aLimit [
	"As attempts, the oldest aLimit records at most: aLimit an Integer from 1 to 1024 (the web
	tools pass their own bound). ADR-019 N."
	<primitive: #attemptsSnapshot>
	(aLimit isInteger and: [ aLimit between: 1 and: 1024 ])
		ifFalse: [ ^ InvalidArgument signal: 'RuntimeDiagnostics attempts: takes an Integer from 1 to 1024' ].
	^ self error: 'RuntimeDiagnostics attempts: is not available in this runtime (primitive #attemptsSnapshot)'
]

{ #category : #ownership }
RuntimeDiagnostics class >> ownerOf: anObject [
	"The owning domain of anObject as a read-only record { domain. pid. actor. referenceFree }
	(ADR-021 D.3; §31: a diagnostic, never a lifecycle fact): domain is #value for an immediate or a
	completed value (no owner, §4.3), #process with the owning process's pid, #actor with the
	identity hash of the owning actor's reference (what actors shows as referenceHash), #image for
	the boot's shared storage (region 0: the sealed bindings, the forms' facilities), #shared for
	a shared region of ordinary objects (§4.14.5), #runtime for runtime-protected metadata (a
	class, a method), #readOnly for a read-only identity object (a read-only Array, a descriptor),
	#escrow or #discarded for a unit in escrow or discarded, #retired for an object whose region
	went with its owner; never a tag, an address, a record index or a worker. referenceFree is
	isReferenceFree:. Reading the domain reads none of the object's contents. The inspector's
	diag.owner shows it."
	<primitive: #ownerOf>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> collections [
	"The collection counters the collector keeps always, as a read-only record { count.
	totalMillis. maxMillis. lastLiveWords. lastRootsVisited } (ADR-021 E.1, D.7; §29.1, §31): the
	collections so far, the wall-clock time of all of them and of the longest one in milliseconds
	(Floats: a pause is a fraction of a millisecond), the words the survivors of the last one
	occupy — the live heap it left — and the root slots it visited. gc_costs and the web tools'
	diag.collections read the same numbers. Since slice WS-E11 (ADR-032 E, E.10; the System view's
	group C) the record goes on, the first five in their places, with the collections by what asked
	for them { ... byThreshold. byRequest. byIdle. bySave. byBackstop. byLocalSpaceFull.
	byLayoutChange } — the heap rule's threshold, a request, the idle trigger, a save, the idle
	trigger's memory backstop, the young space's refill refused at the allocation bound under
	manytalk --low-latency, a change of a class's variables (§28.3) — and by their pause { ... pausesBelow1Ms. pauses1To10Ms. pauses10To50Ms. pauses50To100Ms. pausesFrom100Ms },
	each set counted at every collection's end, each summing to count."
	<primitive: #collectionStats>
	self primitiveFailed
]

{ #category : #ownership }
RuntimeDiagnostics class >> tagBudget [
	"The tag budget as a read-only record { issued. retired. credits. remaining. reissued }
	(ADR-021 E.4 h; ADR-018 A.7, D.2, G.3; ADR-022 J row 5): the subdivision tags this image
	lineage has issued, a reissued tag counted again at each issue; the issues whose subdivision
	retired with its region; the tag credits admissions hold; the tags still available to new
	credits and creations — fewer by the tags the workers' batches of reserved subdivision records
	hold unused, at most the workers times 64 (E.4 f); and the tags the session's full collections
	returned to the budget, the retired tags their census proved no live object carries (slice
	WS-A12.3), which are issued again before the lineage's high-water mark grows. Counting only:
	the baseline computes a workload's horizon from it (D37, question 10) — since the reissue, the
	longest interval between two full collections that the workload's rate of issue allows."
	<primitive: #tagBudget>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> copyThreads [
	"The copy threads as the session's start chose them and the collections used them, a
	read-only record { knee. breakEvenWords. placement. countUpMicros. ended. steps. lastThreads.
	lastPlanned. observed. lastSlowdownPermille. mismatch. refusedClaims } (ADR-032 B, D.3 to D.6; §31; slice
	WS-R1P.4): the most threads a collection copies with, the leader included — the count-up's
	knee, the count --gc-threads gives, or one under the reference executor with a Level 0 form —;
	the break-even volume V0 in words, below which one thread copies alone and above which a
	collection copies with the knee's threads at most and one per V0 of the last live words (0
	without a count-up: every collection at the knee); the copy threads' placement, #compact,
	#spread or #none; the count-up's wall time in microseconds and why it ended (#knee, #cores,
	#budget, #noBreakEven, #oneCore or #refused), both nil without one; its steps, an Array of
	read-only { threads. words. nanos }, the scratch heap's copy beyond the caches at each count,
	two threads first (V0 found first, on smaller copies; D95);
	the threads that copied the last collection and those it was offered; and the observer's (D.5):
	the full collections over 64 MiB live it compared with the count-up, the last one's time per
	live word over the count-up's in per mille (nil before one) and whether it reports a mismatch,
	at least 4 of the last 8 past its factor of 2.5 times (the release machine's reading, WS-P9.1);
	since slice WS-LS2 the jobs that found the copy threads' job slot holding another job's — a
	second heap sharing the threads — and ran without helpers (ADR-032 A.3; RV-K99's nit).
	Counts only."
	<primitive: #copyThreadStats>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> transferStops [
	"The stops in which a transfer has asked who holds something of its unit, as a read-only record
	{ count. totalMicros. maxMicros } (§4.17.4; §29.1, §31): how many there were, what they took together
	and the longest, in microseconds. Meanwhile all processes stand still. Most transfers take none. One
	does if something in the unit may not go along and others can hold it: a unit that had another
	owner before, or a weak reference in it to a read-only or a shared object. Then the runtime looks
	through what all processes and actors hold, and for a shared object through shared storage too, and
	after a collection through the heap. collections counts none of them."
	<primitive: #transferStopStats>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> compactions [
	"The sliding compaction's readings, a read-only record { compactions. lastMillis. maxMillis.
	lastLiveWords. lastMovedWords. densePrefixWords. lastThreads. setting. switches.
	sideTableWords } (ADR-034 B.4; §29.1, §31; slice WS-RC2): the collections that compacted the
	heap in place so far, counted in collections' count too; the last one's and the longest one's
	pause in milliseconds (Floats, 0.0 before the first); the last one's live words, the words it
	moved and its dense prefix, the words below its first dead word that it left in place; the
	threads that did any of its work, the leader included (0 before the first); the setting in
	force, #never, #auto (the default) or #always — the session's, or what compactionSetting: set
	since (slice WS-E10.2) —; auto's switches so far, the collections after
	which the heap compacts because its next threshold, or a request, passed what a copy fits under
	the ceiling (ADR-034 B.2, D116), one for a heap loaded so, and since slice WS-E10.2 one for each
	change of compactionSetting: or copyThreads: that switched the heap (a switch that a change to
	#always ended counts no return); and the words of the side
	tables' pages the heap holds now (0 before the first compaction and after they are given
	back). collections stays as it is: its count and longest pause span both methods. Counts only,
	never an address."
	<primitive: #compactionStats>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> heap [
	"The heap now, a read-only record { ceilingWords. fixedWords. thresholdWords. carvedWords.
	touchedWords. lastMillis. elapsedMillis. copyThreads. breakEvenWords. switched.
	copyThreadsMaximum } (ADR-032 C.3,
	E.8, B, D.4; ADR-034 B.2; §29.1, §31; slice WS-E10.2): the ceiling in words (manytalk
	--heap-limit, or the default; nil under --heap-fixed), the fixed heap (--heap-fixed; nil
	otherwise), the logical threshold — the live words and the budget the heap rule placed above
	them —, the active semispace's carved words, the words both semispaces have had touched or are
	planned to be touched ahead, as B.2's test counts them (the side tables apart, in compactions),
	the last collection's pause in
	milliseconds (a Float), the session's wall time so far in milliseconds, against which the
	pauses' share is read, the most threads a collection copies with now and V0 in force (the
	start's, or what copyThreads: set), whether --gc-compact auto has switched to a compacting
	heap's pages (B.2), and the most copy threads copyThreads: takes, the processors the process may
	use less one. Counts only, never an address."
	<primitive: #heapStats>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> idleTrigger [
	"The idle trigger's counts, a read-only record { on. collections. waits. backstops.
	backstopWaits. unworthy. unfit. pendingTurns. deferred. lastPredictedMicros. lastMicros.
	longestPredictedMicros. longestMicros } (ADR-032 E.10; §29.1, §31; slice WS-K92): whether the
	trigger is on (manytalk --gc-idle, MANYTALK_GC_IDLE, or the command's default: on under serve
	and mcp); its collections, and those a process waited for — it became runnable, its sleep's
	deadline passed or its worker took it, during the stop —; the memory backstop's compactions and
	their waits; the quiet gaps it declined because they were not worthwhile, because the predicted
	pause passed the bound, or because an actor's turn was pending; the decisions a timer due
	within the predicted pause put off; and the last idle collection's predicted pause and pause,
	and the longest one's, in microseconds (Integers). All 0 with the trigger off. Counts only."
	<primitive: #idleTriggerStats>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> lowSpace [
	"The heap's low-space levels, a read-only record { state. signals. episodes. criticals.
	liveWords. boundWords. roomWords. lowestRoomWords. inRow. sinceMillis. waiting. changes.
	enteredAt. criticalAt } (ADR-032 E.11.4; §29.1, §31; slice WS-LS1): #normal, #low (the last
	global collection left 3/4 of the bound or more live, until one leaves 0.6 or less) or
	#critical (while low, 5 allocation-driven collections in a row left under 2 % free, until one
	leaves 5 %); the signals, entries into either level, so far; the episodes and the entries into
	critical; the last collection's live words, the bound it read and the room between them; the
	least room since the episode began; the critical row's length; the episode's age in wall-clock
	milliseconds (0 when normal; it differs between runs of a seed); the processes waiting for a
	signal; the level changes, entries and exits; the collection count at the last entry into low
	space and into critical (0 for none). Without a ceiling or a fixed heap there is no bound:
	#normal and zeros. Counts only, a diagnostic: when an episode begins depends on the
	implementation's collection points (§31)."
	<primitive: #lowSpaceStats>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> awaitLowSpaceAfter: aCount [
	"The heap's low-space signal count, a SmallInteger — its entries into low space and into
	critical so far — at once when it is not aCount; otherwise the active process waits (wait kind
	#lowSpace) until it moves (ADR-032 E.11.4 part 2; slice WS-LS2). The watcher's loop: answer
	:= RuntimeDiagnostics awaitLowSpaceAfter: answer, then read lowSpace and act — free what it
	owns or ask its owner to, stop accepting work, request a compacting collection, save. A
	signal between one answer and the next send is never lost, since the send passes the count it
	last saw; the executor wakes the waiters after the collection's stop, under the reference
	executor at the same step of every run of a seed. A cancellation point; a process waiting for
	low space waits for allocation alone, so with every process parked it is a deadlock. Forbidden
	inside a transaction; fails outside the scheduler."
	<primitive: #lowSpaceAwait>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> watchLowSpace [
	"Registers the active process as a low-space watcher (ADR-032 E.11.10; slice WS-LS2), as
	SharedReference >> watchAt: registers a cell's: every later level change — an entry into low
	space or critical, or an exit — raises its event count and ends its Processor
	awaitEventAfter:forMillis:. lowSpaceChanges counts the changes. unwatchLowSpace and Processor
	unwatchAll withdraw it, as the process's end does. Forbidden inside a transaction; fails
	outside the scheduler. Answers the receiver."
	<primitive: #lowSpaceWatch>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> unwatchLowSpace [
	"Withdraws the active process's low-space registration (watchLowSpace), if any (ADR-032
	E.11.10; slice WS-LS2). Answers the receiver."
	<primitive: #lowSpaceUnwatch>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> lowSpaceChanges [
	"The heap's count of low-space level changes, entries and exits, a SmallInteger read without
	allocating (ADR-032 E.11.10; slice WS-LS2): a watcher compares it with the count it handled
	last and, when it moved, reads lowSpace."
	<primitive: #lowSpaceChanges>
	self primitiveFailed
]

{ #category : #transactions }
RuntimeDiagnostics class >> transactions [
	"The session's transaction totals, a read-only record { commits. retries. conflicts. waits.
	aborts. abortsByException. abortsByCancellation. abortsByExhaustion } (ADR-019 N as amended by
	slice WS-E11; §31: attempts and retries, conflict metadata): the transactions committed; the
	attempts rolled back to their retry point, and of them those that waited for nothing beyond the
	backoff — a conflict: a read that could not be made consistent, a failed commit, code changed —
	and those that waited for a grant or a pending state to clear; the transactions aborted, and by
	cause an exception that crossed the boundary, a cancellation (inside an attempt, or delivered at
	its retry point) and a witness exhaustion; the retries and the aborts are their parts' sums.
	Counted where an outer transaction's attempt ends, never per access; a family member's
	re-execution is not a transaction's end (attempts lists those). Read inside a transaction, its
	own attempt is in no count yet. Counts only, beside attempts' live ones."
	<primitive: #transactionStats>
	self primitiveFailed
]

{ #category : #compiler }
RuntimeDiagnostics class >> jit [
	"The JIT's reading, a read-only record { setting. entries. compiled. compiledBytes. usedBytes.
	budgetBytes. limitBytes. flushes. grows. full. exits } (ADR-036 A.4, B.1 as amended by slice
	WS-E11; §31): the session's setting, #off, #on or #stress (manytalk --jit); the code table's
	entries now — a method in a mode each, compiled, refused or waiting —, those with code and that
	code's bytes; the bytes the region published, its size now and the size it grows up to
	(--jit-code-limit); its flushes and growths so far; whether it is full, waiting for its code to
	pay back; and the exits from compiled code to the interpreter by cause, an Array of read-only
	{ cause. count } (the cause a Symbol), only while MANYTALK_JIT_STATS merges the workers' counts —
	nil otherwise: an exit is counted on its worker alone, and this reading adds no count to the exit
	path. Without a code region (--jit off, the reference executor, a Level 0 form) every count 0.
	Counts only, never an address or a method."
	<primitive: #jitStats>
	self primitiveFailed
]

{ #category : #compiler }
RuntimeDiagnostics class >> methodCache [
	"The method cache of the worker that asks, a read-only record { sets. fixed. methods } (ADR-039
	C.2, I; §31; slice WS-M2): its sets of two entries in force; whether the session fixed them
	(manytalk --method-cache-sets, or MANYTALK_METHOD_CACHE_SETS); and the image's methods as the
	session counts them, from which the size follows otherwise — a set per 8 methods, a power of two
	from 1024 to 16384, taken again after a collection once the methods have doubled. The methods of
	a class since redefined or removed stay in the image and stay counted; only the removal of a
	method lowers the count. Counts only."
	<primitive: #methodCacheStats>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> localSpace [
	"The process-local young space's counters, a read-only record { on. budgetWords. objects.
	words. collections. collectionNanos. longestNanos. markedWords. walks. escapedObjects.
	escapedWords. largestWalk. crossings. freezeBound. freezeFootprint. freezeAttempt.
	freezePrimitive. freezeNative. freezeOverflow. freezeReflection. frozenWords. chunksCarved.
	chunkWordsCarved. chunksReused. domains. domainsEnded. stops. stopChunkWords. spaceFull.
	foreign. violations. carvedWords } (ADR-037; §29.1, §31; slice WS-Y3): whether the session
	engaged it (manytalk --low-latency), the budget (--gc-local-budget), the objects and words
	allocated locally, the local collections with their summed and longest time in nanoseconds and
	the words they marked, the escape walks with the objects and words they escaped and the largest
	walk, the escapes at the runtime's crossings, the freezes by cause — the live bound, the
	footprint bound (fragmentation pressure, D193 (6)), an attempt's entry, an unaudited
	primitive, a native step, the walk's overflow, reflection — and the words frozen whole, the
	chunks carved and reused, the domains begun and ended, the global stops that took the space
	and its words, the stops its exhaustion asked, and the checks' counts. All 0 without the
	switch. Counts only. Since slice WS-Y4 (the System view's group B; the earlier elements in
	their places) the record goes on with { stopWords. slowCollections. framesRead.
	liveBoundWords. footprintBoundWords. sizeCutWords. frozenPendingWords. poolWords.
	globalAttempt. globalExecution. globalTag. globalDetached. globalBlocked. globalFormat.
	globalClass. globalSize. globalFull. topRows }: the live words the global stops took from the
	space (copied out, or evacuated by a compaction), the local collections over 1 ms, the frames
	their roots read (bounded by the stack's low-water mark), the live and footprint bounds and
	the size cut in words, the frozen words awaiting the next global stop, the free pool's words,
	the words the local route left global by reason, and the Freeze rows that froze the most, an
	Array of read-only { row. freezes } (the row's name a Symbol), most first."
	<primitive: #localSpaceStats>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> frozenCode [
	"The frozen code region the session's load formed, a read-only record { setting. words.
	objects. outwardSlots. formMillis. loadMillis. reforms. declined. reclaimedWords. foldedWords.
	lastReform } (ADR-033 stage C, G.1 to G.3, G.7, H.1, H.9; §29.1, §31; slices WS-FC1, WS-FC3):
	#on where the load laid the image's code out in a region of its own that no collection copies
	or traces (manytalk --gc-frozen-code on, or MANYTALK_GC_FROZEN_CODE=on, on macOS and Linux),
	#off otherwise (the option off, the default for now, and on Windows for now); the region's
	words and objects as they stand — the image's methods and blocks, their inner objects and
	read-only literals, the Symbols and the completed values, and the code each re-form folded in;
	the outward slots, the region's slots that refer out of it, which every collection visits as
	roots; the milliseconds the region itself cost the load — the rule's walk, the layout, the
	outward list and the region's IDs —; and the milliseconds the whole image load took, its
	reservation and relocation copy among them, at either setting (both Floats). Then the
	re-forms (collectCodeGarbage, a ceiling's pressure): how many ran, how many a trigger asked for
	and the ceiling's test declined, the words they reclaimed and folded in all, and the last one's
	read-only { pauseMillis. markMillis. selectMillis. slideMillis. foldMillis. copyMillis }
	(Floats, 0.0 before the first). Under #off every count 0 and formMillis 0.0; on Windows
	loadMillis 0.0 too, for now. collections, heap and compactions count the semispaces alone.
	Counts only, never an address."
	<primitive: #frozenCodeStats>
	self primitiveFailed
]

{ #category : #scheduling }
RuntimeDiagnostics class >> seed [
	"The scheduler's seed (ADR-011 A.1; §31; slice WS-E10.2): manytalk --seed N, 1 by default, the
	current repetition's under --seeds, from which the reference executor draws every scheduling
	decision; under the parallel executor only a label of the repetition. An Integer, a
	LargeInteger beyond the SmallIntegers (since slice WS-L1a; it failed there)."
	<primitive: #schedulerSeed>
	self primitiveFailed
]

{ #category : #memory }
RuntimeDiagnostics class >> copyThreads: anInteger [
	"Set the most threads a collection copies with, the leader included, to anInteger, from 1 to
	4096, and answer the count it replaced (ADR-032 B, D.4 as amended by slice WS-E10.2; §31):
	manytalk --gc-threads N's meaning at run time — V0's rule off, every collection at most
	anInteger threads — from the next collection on, never inside one: the world is stopped for
	the change. A higher count's copy threads are made after the stop, where the heap makes copy
	threads at all (past 32 MiB live, B.4); a lower count leaves those beyond it parked; auto's
	switch is decided again, the copying bound moving with the count. The knee and V0 the start
	found stay in copyThreads; heap reports the count in force and the most a setting takes, the
	processors the process may use less one (the start's count is always taken). Refused with
	InvalidArgument, before any change, above that most, under the reference executor with a
	Level 0 form, where every copy stays at one thread so that a seed repeats (ADR-032 question 2's
	scope), and for anything but an Integer from 1 to 4096. A control of the implementation, outside the
	refinement guarantee (§21.6): it changes no reference semantics."
	<primitive: #copyThreadsSet>
	^ InvalidArgument signal: 'RuntimeDiagnostics copyThreads: takes an Integer from 1 to 4096'
]

{ #category : #memory }
RuntimeDiagnostics class >> compactionSetting: aSymbol [
	"Set which full collections compact — #auto, #always or #never, manytalk --gc-compact's words —
	and answer the setting it replaced (ADR-034 B.1 as amended by slice WS-E10.2; §31), from the
	next collection's start on, never in a pause: the world is stopped for the change. #auto and
	#always are taken both ways; after any change auto's switch is decided again by one rule — a
	heap whose threshold, carved words or touched or planned pages lie past the copying bound is
	switched, as a heap loaded so, counted in compactions' switches, and leaves the switch only by
	B.2's return in a pause; entering #always ends a switch with no return counted —; #never where
	the heap holds what never from the start would hold: refused with InvalidArgument naming why
	while auto has switched, with the ceiling below twice the live words (C.3), with the threshold
	past half the ceiling or with pages a compaction touched, before any change. compactions
	reports the setting in force. A control of the implementation, outside the refinement guarantee
	(§21.6): it changes no reference semantics."
	<primitive: #compactionSet>
	^ InvalidArgument signal: 'RuntimeDiagnostics compactionSetting: takes #auto, #always or #never'
]

{ #category : #memory }
RuntimeDiagnostics class >> weakReferences [
	"The session's weak-reference counts as a read-only record { cleared. ephemeronsCleared.
	symbolsDropped. actorsCollected } (ADR-023 D.5; §31; slice WS-W2.1): the weak slots the
	collections cleared because nothing else reached their referent — the runtime's own tables'
	and the application's alike —; the ephemerons cleared, key and value part together, because
	nothing but ephemerons' value parts reached their key (since slice WS-W2.2, D.1); and since
	slice WS-W2.3 the Symbols the collections dropped from the symbol table because nothing else
	reached them (D.3) and the idle actors they reclaimed because nothing reached their reference
	(D.4; actorCounts' reclaimed counts them too). Counts only, never a referent: an
	implementation observation outside replay (§32.6) and outside the refinement guarantee
	(§21.6), which no decision meant to have reference semantics may read — when and whether a
	collection clears an entry is not promised (ADR-023 A.4 item 2)."
	<primitive: #weakStats>
	self primitiveFailed
]
