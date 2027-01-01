"The kernel's own unit tests, as opposed to the conformance rows of the Conformance-* packages:
the Iterable contract of ADR-010 and the stream behaviour built on it. IterableContractTest holds
the contract assertions, parameterised by fixture hooks (newIterable, elements, isOrdered,
fixtureKind, absentElement, collectBlock, selectBlock). It is concrete, with the read-only
array literal as its own fixture, and one small subclass per other concrete iterable
(OrderedCollection, Set, Dictionary, Interval, String, Symbol, ByteArray, ReadStream,
ReadWriteStream, CollectStream, SelectStream, Generator) overrides the hooks; this keeps every
TestCase subclass runnable, because manytalk test enumerates all of them whether or not
isAbstract says so. StreamTest covers what the contract leaves to streams: lazy collect:/select:,
the read protocol of Stream on the transformation streams, consuming detect:, and the WriteStream
decision; StringTest the substring search, and OrderedCollectionTest the order and the capacity
of a collection used as a queue (WS-K2). SchedulerTest covers the reference executor and the
slice-1 concurrency facades of ADR-011 (futures, scripted interleavings, cancellation at a park,
the diagnostics). The M2 corpus protocol of ADR-011 H has its tests here too: SharedQueueTest
and SharedDictionaryTest (H.2; since M5 also several writers, producers and consumers through
transactions, ADR-019 H.3, WS-C6.1), GeneratorTest (H.7), TestRunnerTest with its TestRunnerFixture (H.4; since
ADR-018 F.7 the isolated runner runs each test as the fork of a TaskScope, and
TestRunnerScopeFixture covers failures and skips inside scopes and a test that ends cancelled;
FailedChildrenTest with FailedChildrenFixture what a test's failed children say of the test, D245;
since slice WS-MC2, ADR-035 E.3, TestRunnerLimitFixture the runner's selection, limit, hooks and
hygiene, a cancelled run and a served image's skip of schedule scripts)
and AssertionOperandFixture (assert:equals: describes only a failure)
and ContextReflectionTest (tempNames and what identifies an activation, §28.1); CapturePlanTest covers the
plan value of ADR-013 and the rule that the under: façades of independent operations take
snapshot entries only. The memory-model tests of ADR-015 §6 run in the parallel soak:
HandOverTest checks owned words and bytes after each hand-over between workers (migration, a
collection led elsewhere, a claimed transfer unit, a published value), and SharedCellLitmusTest
runs the store-buffering, message-passing and IRIW shapes on shared cells. M2's exit added
TaskSchedulingTest (Task priority: and its band changes, the pool designators of Task
execute:on:) and RuntimeTablesTest (the symbol table and run-time value-class definitions changed
by several processes at once: symbol identity, subclasses and the class table). ADR-016 §2–3
added ReferenceFreeValueTest (reference-free values across futures, shared cells and the
encoder) and ExportProjectionTest (export projections and ProjectedDescriptions) with their
fixtures; ProjectionAtFurtherBoundariesTest takes such a description out of one transaction in another, and
ProjectedReportGraphTest does so with random graphs. PrimitiveBarrierTest, with its keeper actor PrimitiveBarrierTestKeeper, checks that
primitives receiving application storage meet the access barrier: a retained alias into a unit
an actor now owns is refused with OwnershipError before any effect (ADR-002, WS-K1).
ImitatedProtocolObjectTest checks that a protocol object a program made with basicNew crosses no
boundary, and that the runtime's own cross (§28.2; ADR-011 D.2). M3 also
added ActorTest with ActorTestRecorder and ActorTestFailingInit (ADR-017), M4's first slice
ActorReclamationTest (terminated actors' records reclaimed and their slots reused; ADR-017
amendment 'M4 slice 0'), and the system
services of ADR-017 J TranscriptServiceTest (the asynchronous Transcript, flush,
contents, subscriptions, the default reporter) and SystemChangeNotifierTest (the change records
of addSelector:withMethod:, removeSelector:, Smalltalk at:put: and ValueClass named:...) with the
fixtures ServiceSubscriberFixture and SystemChangeFixture. M4 adds BorrowTest (ADR-018 B:
footprints to lend, borrow requests and plans holding them, the lease handles and the
diagnostics of grants) and AllocationLeaseTest (ADR-018 C: allocation requests as values, leases
made by acceptance only; the runtime side of allocation leases runs over the kernel image in
mt-interp's tests); WS-C5 adds ParallelSortTest (SequenceableCollection >> parallelSort: and Array
>> asReadOnlyCopy, ADR-018 F.7). M5's slice WS-T1.1 adds TransactionTest (Transaction atomic: over
owner-only state: entry, flattening, commit and the transfers that commit, the abort of an Error
and of a cancellation, a fatal end, the rollback of owned, lexical, reflective, dynamic and
process-local state, holds at the boundary's checkpoints, round 1's refusal of region-0 writes;
ADR-019 B, C, R) and HandOverTest's attempt case (an attempt's chunks follow its process across
workers, B.8); WS-T1.2 adds to TransactionTest SharedStorage cells through TL2 inside
transactions and the internal retry — retries forced by scripts, the discarded attempt's frames
dropped without their cleanups, cancellation at the retry point (ADR-019 B.6, D.3-D.5) — and adds
TransactionLitmusTest (Q.4's memory-model exit tests over cells: ordinary readers never seeing a
commit in part, live attempts never seeing an inconsistent view — testZombieNeverRuns, scripted
and unscripted —, SB, MP and IRIW with transactional writers and readers). WS-T1.3 adds to
TransactionTest the effect gate per category, another process's observations refused, the
boundary's rule for Warning and Notification with their forwarding, a failed assertion and a
skip inside a transaction, a hold at
#atomicAbortIntercepted, afterCommit: and isActive, the Transcript's deferral to the commit,
retries forced by code changes at a send, a backward jump and a rebound constant, and
RuntimeDiagnostics attempts with the processes' mark (ADR-019 H, L.1, B.10, N), with the fixtures
TransactionCodeChangeFixture and TransactionSchemalessNotificationFixture; WS-K71 the read set's
one entry per location over 65 and 100 cells scanned again and again (ADR-019 D.3 as amended).
WS-A9.1 adds AwaitAccessTest (ADR-019 I.1: authority a live
grant suspends signals AccessSuspended, missing authority OwnershipError), and WS-A9.2 its tests
of the waiting forms (I.2, I.4: awaitAt: and awaitAt:put: performed at once without a borrow,
queued in order under one, revalidated when woken, AccessSuspended at once for the borrower and
its fork, a cancelled waiter passing the turn, the #access wait kind and waitChains); WS-A9.2b
adds their in-attempt form (I.3: at: and at:put: AccessSuspended inside a transaction, the
waiting forms performed in the attempt, AccessSuspended at once, or the attempt rolled back to
wait at its retry point outside the queue and re-executed at the return; cancellation there, a
retry that no longer awaits, the diagnostics). WS-T2.2 replaces TransactionTest's refusal of
region-0 writes with their commit and abort, their invisibility to another process before the
commit and a conflict's retry, and adds to TransactionLitmusTest isolation, opacity, SB, MP and
IRIW over var class variables, a region-0 Array's slots, class-side var slots and a mix with a
cell (ADR-019 D.1, D.2, D.7), with the fixtures TransactionRegionZeroBindings,
TransactionRegionZeroClassSide and TransactionRegionZeroMixed. WS-A9.4 adds SharedRegionTest
(ADR-019 J.1-J.8: creation and its manager, the control, allocation by selection without
conversion, every execution's slot, byte and bulk accesses, stores validated for repeated sharing,
compound updates under atomic:, lending a subregion and a range — the whole region is
Conformance-SharedAccess's F-34.3-226 —, the transfer unit's and basicResize:'s refusals, staged
lending inside a transaction) and the shared-region legs of
TransactionLitmusTest and SharedCellLitmusTest, with the fixture TransactionSharedRegionCells.
WS-X1.2 adds to ExportProjectionTest and TransactionFailureTest the failure export's reads in the
attempt's view (ADR-019 L.3): projections of region-0 and shared-region objects and a region-0
exception's own fields reporting the attempt's tentative writes at its abort boundary and in a
FailureDescription of: it runs, the committed values outside, references read out of them validated
against the discarded attempt, and a read a commit invalidated retrying the transaction instead of
exporting — with the fixtures ProjectionRegionZeroFixture and TransactionRegionZeroFailure. M6's
WS-T3.1 adds NestedTransactionTest (ADR-020 B.2, G, F.5, R.4: Transaction atomicNested: inside a
transaction — a layer merged on every valid exit, discarded with its failure reconstructed in the
enclosing transaction or on a cancellation that goes on outward; the undo filter and the shadowed
redo, the two ownership predicates and the quota marks, the reservation and its fault-injection
legs, the label stack across preemption and migration, the holds at the layers' checkpoints, and
the retry and the fatal end that drop open layers); WS-F4.1 adds TransactionalCollectionTest
(ADR-020 D, E, H: transaction-compatible collections and reductions), and WS-F4.2 its legs of
the window, candidates and promotion (ADR-020 J.2–J.3) with the fixture TransactionalBoxFixture
(a candidate's instance-variable access waiting for its turn). WS-X2.1 adds
ChildFailureExportTest with the fixture ChildFailureCarrierFixture (ADR-020 F.2, F.5, G.4: a
member's description, a layer's description and a layer's delivered reservation belong to the
enclosing transaction, whose abort refuses them as surviving references; and the failures below a
failed operation among the causes of its description, §19.11.9) and to
NestedTransactionTest outer and pass below a layer's boundary, refused inside the layer.
WS-A10.2 adds TransactionLocalGrantTest (ADR-020 H.5, H.7, I.5, I.6: a member's return of its
lease refused, in a re-execution and in a nested layer too, the grant kept (§4.16.1); temporary
footprints over an ordinary lease refused inside a transaction; the returns at an abandonment before the retry; a sequential
lending inside a transaction, its regrant waiting out an ordinary waiter and dooming a younger
holder), and SharedRegionTest's staged lending inside a transaction becomes a lending through a
collection's plan, granted transaction-locally. WS-E7.1 adds FamilyDiagnosticsTest (ADR-020 N.1:
RuntimeDiagnostics attempts over a closed-child family — a member held inside a layer under its
parent's family entry while the later positions wait, the counts after an establishment, a
failure and a re-execution, a failed member waiting on #turn provisionally with its per-position
transaction-local grant). WS-D6.2 adds FamilyLitmusTest, R.4's family opacity in the image, which
S gave to WS-T4 and no slice had written (ADR-020 C.3-C.5, E.1-E.3: a head and a candidate that
read x, are held while the pair moves and re-execute before they could see x + y ~= 0, and
families of four members checking the sum against two writers, unscripted, for the soak).
Slice M7.0 adds CompilerTest: Compiler compile:in:classified: (ADR-021 B.1) answers a method
installed nowhere, compiles class-side methods in the metaclass's scope, signals
CompilationError and is refused inside a transaction. Slice WS-B7.1 adds to ClassSideStateTest
the legs of the class-side forms of §4.9.1 (ADR-021 F.1) over the fixtures ClassSideFormsFixture
and ClassSideFormsFixtureChild — a local class variable per process, its store tentative inside a
transaction, a dynamic class variable's extent and refused store, a local class-side instance
variable per class of the hierarchy, the generated initializeDeclaredBindings running before
initialize, reflection respecting the forms; the once legs, which run since WS-C8.1's WriteOnce — and
PackageTest: Smalltalk packages, the read-only Array of Package values the image was built from
(ADR-021 C.1). Slice WS-C8.1 adds PackageManagerTest
(ADR-021 C.1, C.2, C.6, C.7: the one writer of compound code modification — a save, a class-side
save, a compile failure, a stale save — after a change through the manager or behind its back —,
a protected selector, a removal, a request inside a
transaction refused before effect, two processes' saves scripted so that the second is accepted
while the first is held inside the manager and never interleave, the package registry, the
changes and replies as values; with the fixtures PackageManagerFixture and the value class
PackageManagerValueFixture; slice WS-C8.2 adds the class kinds — their change records and epochs,
two processes' definitions of one name scripted never to interleave, the removal's refusals and
Smalltalk removeKey:'s announcements — and ClassDefinitionTest's corpus legs: the classifier's
table row by row and #noChange for every class's own header, an identity, a value, an abstract
value and an exception class defined through the manager, new versions of a value class and an
exception class retaining the old class, descriptor, values and schema, and the refusals before
effect), WriteOnceTest (ADR-019
K.1; ADR-021 F.1: the once facility binding once, nil bindable, the rule once in the reading
process, the first store winning under parallel readers and writers, the first store inside a
transaction published with the commit and a losing transaction retrying onto the winner, the
rule's failure and an inadmissible result leaving the cell unbound, the boot-bound standard form
on WriteOnceFixture) and SharedCacheTest (ADR-019 K.2; ADR-021 F.2: the cache's protocol, the
lost fill — scripted —, consistency under writers, the deferred fill published with the commit,
dropped by an abort and recorded again by a retried attempt; the stage-6 soak's selection takes it),
and to SystemChangeNotifierTest the notifier's record of each method's last change
(lastChangeEpochOf:side:selector:, the manager's staleness check).
Slice WS-A11.1 adds ClassDefinitionTest
(ADR-021 C.3, C.5, C.8, F.1: Behavior primDefine: for an identity, a value and an abstract value
class, the class-side initialize storing into unsealed bindings, privateSealDefined, primBind
last, the refusals before effect — Object and a privileged-domain superclass, a bound name, inside a
transaction —, the forms' facilities built into region 0 from literal and block rules, once
bindings served by WriteOnce facilities, the generated initializeDeclaredBindings equal to the
boot's for ClassSideFormsFixture's declarations and, on a subclass, for the inherited local slot,
the refused rules — an expression, a non-local return, a once rule with an argument —, a
hand-written initialize under ADR-011 E.3, an abandoned definition,
primRemoveKey:, classVariableBindingAt:, primUpdate: with the generated method regenerated, a new
version rebinding the name, concurrent binds of one class linking it once), BehaviorSnapshotTest (L.12: methodDictionary and subclasses read one
published version while a writer installs, removes, defines and binds — a parallel consistency
test the soak takes), InspectorPrimitivesTest (D.3, E.1, E.4 h: objectId lazy and stable across a
collection and refused on a value, ownerOf: naming a domain, collections and tagBudget counting)
and, to BorrowTest, the 10 000-registration bound of E.4 (e) and the lease record's region kind
and id of D.7.
Slice WS-A11.3 adds AsciiKindTest (ADR-021 E.4 b: the ASCII kind completion gives a String,
Symbol or ByteArray of ASCII bytes — literals of both compilers, every primitive's fresh byte
values —, never a reader; at: and size answering the same characters for either kind, ASCII
strings of 16 to 16384 characters in constant time; equality and hashing by the bytes).
M8's slice WS-W1.1 adds the weak collections' tests (ADR-023 F.2): WeakArrayTest,
WeakIdentitySetTest, EphemeronTest and WeakIdentityKeyDictionaryTest — the protocol, identity,
nil's cases, every store and constructor refusing a value (D47), the values and lookups taking
any object, the strong snapshots, simulated clears through every probe path, the refused
subclasses and shapes — with the fixture WeakElementFixture, and the three Iterable fixtures
WeakArrayIterableTest, WeakIdentitySetIterableTest and WeakIdentityKeyDictionaryIterableTest;
none asserts that an entry nothing else holds survives. Slice WS-W2.1 adds the array's and the
set's clearing legs (ADR-023 B.2, F.2): after RuntimeDiagnostics collectGarbage a referent only a
returned helper made is gone and every held one kept, every probe path of the set runs after a
real clear, the store primitives refuse a value by its branch, and the strong holds — region 0,
a shared region, a lent region and a lease's storage, inside Transaction atomic: — keep what
nothing else reaches; the fixture's class side keeps a region-0 WeakArray for them. Slice WS-W2.2
adds the ephemeron's and the dictionary's clearing legs (ADR-023 D.1, F.2): an ephemeron whose key
only its own value part reaches is cleared, key and value part together, chains live as long as
their first key, every probe path of the dictionary runs after real clears, a key's store refuses
a value by its branch, and region 0, a shared region and Transaction atomic: hold strongly; the
fixture's class side keeps a region-0 Ephemeron too.
Slice WS-MV1 (ADR-035 K.2, K.3) adds to SystemChangeNotifierTest the stream — seq, the ring and
its replay, packages and writers —, the primitives' own selectors announcing and the backstop's
gap, and CodeRegistryTest: the aspects a change touches, the deliveries to a queue and an actor
dependent (ServiceSubscriberFixture's update:with:from:), the owner's own change, a change between
a read and its registration, the bounds, a full queue's gap mark, the registrations' end.
Slice WS-L1c (the library audit's L1c table) adds BagTest, SortedCollectionTest and StackTest
with their contract fixtures (BagIterableTest, SortedCollectionIterableTest, StackIterableTest),
each new collection's updates rolled back by an aborted attempt; DictionaryTest (addAll: of a
dictionary, collect: with the same keys); CollectionProtocolTest and ValueSequenceProtocolTest,
the derived protocol on both branches; StringProtocolTest (asNumber over every numeric literal,
splitting, matching, formatting); ConcatenationTest (slice WS-K68's , on strings and byte arrays);
and TextStreamTest (text streams as StringBuilders, D174 (6), and the new stream selectors).
Slice WS-K73 added the deep copy in each kind of execution, which slice WS-K75 (D180: reading
suffices) renames DeepCopyContextTest, with the actor behaviour DeepCopyActorFixture and the
indexed object with a named slot DeepCopyNode: deepCopy in a process, an attempt, a TaskScope
fork, a parallel collection's callbacks, a transaction's family, an actor's turn and its fork,
under write and read-only leases, range and subregion leases, for an owner whose object is lent,
an issuer that lends on and a returned lease, and DeepCopyTest's cases under TestRunner isolated.
DeepCopyTest's DeepCopyDeferringFixture is a DeepCopies extended as a branch extends it: it defers
chosen referents in every role a record names and puts their copies in place in afterWalk;
DeepCopyIdentityBag and DeepCopyNotedSet are a Bag counting by identity and a Set with a slot of its
own, as a deep copy rebuilds them.
Slice WS-K72 (D178) adds SharedCopyTest with its fixtures SharedCopyFixture,
SharedCopyActorFixture, SharedCopyNodeFixture, SharedCopyDeepFixture and SharedCopySkippingFixture:
copies of shared objects read in one transaction — the stress, the scripted commit between a
copy's reads, the cheap path, the contexts a copy runs in and the Kernel-Shared facilities'
answers —; since slice WS-K75 (D180) its deep copies of shared graphs, one transaction each: an
invariant across two shared cells, sharing and cycles across owned and shared objects, a class's
own deepCopyInto: inside the transaction and its effect gate (SharedCopyEffectFixture).
Slice WS-K76 adds SystemDictionaryTest (the size audit's F7, F17): the globals table sorted by
name and searched, at:ifAbsent: in one lookup with its semantics, a key bound at run time at its
sorted place, boundClasses the walk of Smalltalk keys, allClasses and linkedClassNamed: the
hierarchy's walks — inside a transaction too — and again after a class's declaration, binding,
new version and removal, a global rebound to another class and a refused rename.
For TESSERA, slice tessera-hood-standin (ADR-T01 D.1-D.4, the decision T10) adds
RemoteStandInTest with the fixtures RemoteStandInFixture, RemoteStandInUnroutedFixture and RemoteAgreeingFixture: a
stand-in's own protocol, its forwards to remoteForward:arguments:to:, its identity by OID and
timeline, its crossings, the maker's refusals and basicNew's ordinary resident; slices
tessera-hood-deepcopy and tessera-hood-copy (D174 (3); ADR-T01 D.11, the decisions T53 to T57)
its copies: deepCopy, level1Copy and a local deep copy meeting it routed by its class
(remoteCopyOf:mode:in:), DeepCopyRefused and deepCopyIfRefused:, a resident's deepCopy and
level1Copy. Slice tessera-hood-bytes (ADR-T01 F row H11) adds ByteCopyTest: ByteBuffer >>
replaceFrom:to:with:startingAt: and ByteArray >> copyFrom:to: as primitives, each against the
inherited loop — every range, overlaps both ways, the refusals, a mebibyte, inside transactions
and a buffer another principal owns (PrimitiveBarrierTestKeeper's). Slice tessera-hood-readset
(ADR-T01 F row H14) adds TransactionReadObjectsTest with the fixtures
TransactionReadObjectsFixture and TransactionReadObjectsWords: Transaction recordReads and
readObjects, an attempt's owned reads — what is answered and what is not, the order, the layers,
a retry and an abort, a moving collection, twenty thousand objects, the family refusal and an
actor's turn.
Slice WS-K93 (D190, identity is the VM's) adds IdentityTest: the nil test of every kind of
operand, nil, true and false the one instance of their class each, and no subclass of the three
classes (the sends of == and ~~, and that no class defines either, are IdentityEqualityTest's in
Conformance-Values since the Foundation 0.10.0); it
replaces WS-K90's IdentityOverrideFixture, an override of == that the policy now refuses.
Slice WS-K100 (the size audit's F25) adds HashedWalkTest: the hash tables' one walk, the order of
every hashed collection's enumerations, of the parallel operations and of an exported description,
and changes during a walk; HashedFillFixture holds the fillings mt-interp's tests/image.rs counts.
Slices WS-EN, WS-CX and NF1 have CleanupCancellationTest, a cancellation and the cleanup of ensure:,
with CleanupCancellationActor, whose turn is cancelled, and PrimitiveValueFixture, a cleanup that is
no block.
Slice WS-RA adds AuthorityReturnTest, storage that comes back while a transaction's attempt runs,
with AuthorityReturnActor, whose turn runs such an attempt.
Slice WS-RG adds SelectedRegionTest: allocation under a selected owned region that is sealed or was
handed over; and TestRunnerRegionFixture, tests that end inside such a selection, for TestRunnerTest.
DynamicBindingTest holds that value:during: restores the binding on every exit; for it and for
SelectedRegionTest BindingCancelledFixture and SelectionCancelledFixture place a cancellation between
the binding, or the selection, and the block.
Slice WS-EQ adds ValueComparisonTest: = and == of values whose parts are shared on 200 levels or
nest 30000 deep, in children and as the keys of collections too.
SequentialRegrantTest holds for whom a lending in input order inside a transaction waits before it
grants its next member the footprint (ADR-020's amendment on whom a regrant waits for).
SelectorNameTest holds that a selector may begin with any letter: what counts its arguments, and what
asks for them.
PrimitiveArgumentsTest holds that a method with fewer arguments than its primitive takes runs its body.
SendMadeAgainTest, with SendMadeAgainFixture and SendMadeAgainError, follows chains of perform:withArguments: to their
end, and cancels one that has none.
CopyRangeTest copies ranges at the edges of every kind of sequence and far beyond them.
SharedStorageRangeTest registers ranges of a shared storage's slots (§4.14.1), with
SharedStorageManagerFixture, an actor that manages a storage from turn to turn (§4.14.4).
SharedStorageLoanTest lends them: which loans go together and who then reaches which slot.
SharedStorageLocalLoanTest lends them within a transaction, and has the strangers who wait meanwhile.
FootprintDescriptorTest asks what a descriptor tells to whom, and what it holds.
LargeCommitTest has a
small transaction beside a large commit (ADR-019 B.9), apart from ConformanceRetryTest because of its
many allocations.
BlockForAnotherProcessTest tries every operation that takes a block for another process with blocks of
0 to 4 arguments (ADR-011's amendment on the arguments of a child's block).
LayoutChangeTest asks what one change of a class's instance variables may carry, and that it is made whole
or not at all (§28.3); ConformanceLayoutChangeTest in Conformance-Schemas asks what the instances see.
LetterTest asks for letters and for upper and lower case beyond A to Z.
CollectionEqualityTest compares Sets, Bags and Stacks by what they hold, HashNotingFixture counting who
was asked.
Kernel packages never require SUnit; this
package does, so it loads after the kernel and the system."
Package { #name : #'Kernel-Tests', #requires : [ #SUnit, #'Kernel-Text' ] }
