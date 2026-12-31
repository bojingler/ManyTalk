"The tests of F-34.3-192, 'borrow revocation racing an in-flight speculative access' (spec §34.3,
§4.15.5–4.15.6, §4.16.1–4.16.2, §10.5; ADR-022 F.5, K.2; docs/maintain/conformance.md 'Stage 7 plan'),
three legs, each a test (F.5's (a) to (c)), with the stance of the plan's ambiguity entry: the
restricted form reads no borrowed storage (B.2; ADR-015 §4), so a revocation can meet a
speculative access only as a send with a lent operand or as an attempt of the holder in flight
while its grant is revoked, and the row is tested at those boundaries — borrowed storage in, under
validation, is M9's.

- (a) order revocationDuringAttempt — testARevocationDropsTheInFlightAttemptBeforeTheLeaseReturns:
  a borrower holding a read-only borrow of the test's Array has its pure send on values held at
  #level0Completed while it waits on it; a sibling's failure cancels it there (§10.5), so the
  attempt is dropped with the cause cancellation (#level0Dropped) and the frame rewound
  (#level0Rewound) before the cancellation unwinds the borrower, and so before the mandatory
  return gives the lease back (#leaseReturned; §4.16.1 step 3: a return settles or discards
  affected speculative accesses). The test then writes its Array, as the reference execution
  leaves it.
- (b) sunit, both executors — testASendWithALentOperandIsNeverAccepted: a pure method taking the
  lent Array as its argument is never accepted — not a candidate, or its attempt dropped by the
  guard at its read of the borrowed Array — and reads the datum inline under the grant.
- (c) order grantAfterInFlightAttempt — testAGrantResolvesTheOwnersInFlightAttemptFirst: an owner's
  pure send in flight while it forks a child under an exclusive borrow: the fork resolves first —
  the owner waits for the attempt and accepts it (#level0Accepted) before the fork's acceptance
  (#scopeForkBeforeAcceptance), so no speculative work of the owner is live when the grant takes
  effect (§4.15.6: such work must not publish conflicting effects after a grant takes effect).

F.5 (b) writes 'never a candidate'; C.1 as the review revised it admits an argument of any kind,
the guard catching a read of mutable storage, so leg (b) asserts what both give: no attempt of the
send is accepted, and the datum is read inline (the plan's ambiguity entry). F.5 (c) names
#leaseGranted, which a sequential-lending grant's invocation passes (ADR-018 I) and a fork under an
exclusive borrow never does: the fork's grant takes effect at its acceptance, and the owner
arrives at #scopeForkBeforeAcceptance just before it, which leg (c) binds (a departure of slice
WS-D8.1, the stage-7 vocabulary gaining the name). Written by WS-D8.1 as skeletons (ADR-022 K.2):
each skips until the slices it names have merged — WS-L1.1's attempt, its cancellation path and
the barriers; WS-L1.2's holds on a helper's checkpoint for (a) and (c)."
Class {
	#name : #LevelZeroRevocationTest,
	#superclass : #Level0Case,
	#category : 'Conformance-LevelZero'
}

{ #category : #bodies }
LevelZeroRevocationTest class >> heldBorrowAs: aRole reading: anArray [
	"The borrower of leg (a), holding a read-only borrow of anArray, which it reads first, computing
	its operand before it names itself, so that its first send under its role is the candidate:
	named for its role, it issues a pure send on values — never on the borrowed Array, which no
	attempt reads (ADR-022 B.2) — whose result its block returns, so that the block's return
	observes it and waits on the attempt the script holds; it is cancelled there. Its ensure: block,
	established before the send, notes #borrowerUnwinds192 as the cancellation unwinds it, after
	the rewind (C.8) and before the mandatory return of its lease. Its result, were it ever
	answered, would be the sum, a value."
	| datum count |
	datum := anArray at: 1.
	count := 1000 + datum size.
	self named: aRole.
	^ [ Level0Fixture sumTo: count ] ensure: [ Level0Case note: #borrowerUnwinds192 ]
]

{ #category : #bodies }
LevelZeroRevocationTest class >> failAs: aRole [
	"The sibling of leg (a): named for its role, it fails once the borrower waits on its attempt —
	an established child failure cancels the unfinished children (§10.5)."
	self named: aRole.
	Checkpoint reach: #siblingFails192.
	^ Error signal: 'the sibling fails (F-34.3-192)'
]

{ #category : #bodies }
LevelZeroRevocationTest class >> firstOfLent: anArray as: aRole [
	"The borrower of leg (b), holding a read-only borrow of anArray: named for its role, it sends
	the pure Level0Fixture firstOf: with the lent Array as its argument between two readings of
	the counts — the second a barrier that resolves the send first — and answers { the first
	element. the counts before. the counts after }."
	| before first after |
	self named: aRole.
	before := RuntimeDiagnostics levelZero.
	first := Level0Fixture firstOf: anArray.
	after := RuntimeDiagnostics levelZero.
	^ (Array with: first with: before with: after) asReadOnlyCopy
]

{ #category : #bodies }
LevelZeroRevocationTest class >> lendAfterAttemptAs: aRole [
	"The owner of leg (c): it lends an Array of its own region exclusively to a fork right after
	issuing a pure send on values whose result it does not observe — the fork, an operation of
	authority and independent creation, is the barrier — and answers the read-only { the sum. the
	Array's first element after the join. the child's result }. It names itself for its role just
	before the send, so that the role's first resolution is the one the fork makes."
	| region data part |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 2 ].
	data at: 1 put: #owner.
	part := region registerSubregionContaining: (Array with: data).
	^ TaskScope run: [ :scope |
		| sum child |
		LevelZeroRevocationTest named: aRole.
		sum := Level0Fixture sumTo: 1000.
		child := scope
			fork: [ LevelZeroRevocationTest write: #child into: data as: 'child192c' ]
			under: (BorrowRequest exclusive: part).
		scope join.
		(Array with: sum with: (data at: 1) with: child value) asReadOnlyCopy ]
]

{ #category : #bodies }
LevelZeroRevocationTest class >> write: aSymbol into: anArray as: aRole [
	"The child of leg (c), holding an exclusive borrow of anArray: it writes aSymbol into it."
	self named: aRole.
	anArray at: 1 put: aSymbol.
	^ aSymbol
]

{ #category : #tests }
LevelZeroRevocationTest >> testARevocationDropsTheInFlightAttemptBeforeTheLeaseReturns [
	<conforms: 'F-34.3-192'>
	| region data cells baseline before script after |
	"§34.3 F-34.3-192, leg (a), order revocationDuringAttempt (§4.16.1 step 3, §4.16.2, §10.5;
	ADR-022 F.5 (a), C.5, C.8): the test lends its Array read-only to a TaskScope fork,
	borrower192a, whose pure send on values is held at #level0Completed — in flight — while the
	borrower observes it (#level0Resolving) and waits. A sibling, failer192a, then fails, so the
	scope cancels the borrower while it waits on its attempt, a cancellation point: the borrower
	marks the attempt dropped with the cause cancellation (#level0Dropped), rewinds its frame to the
	send (#level0Rewound) and only then delivers the cancellation, whose unwind runs its ensure:
	block (#borrowerUnwinds192; ordered after the rewind, the same process arriving at both) and
	ends in the mandatory return of its lease (#leaseReturned). The held attempt is released only
	once the scope has delivered its outcome (#joined192), so it is in flight throughout and never
	publishes. The join answers the sibling's failure, the borrower has no result — it was
	cancelled —, no lease is left, the counters count a drop by cancellation, and the test writes
	its Array again, finding it as the reference execution leaves it: the borrower only read. The
	fork asks for private allocation besides its borrow (AllocationRequest private, §4.21.2): a
	structured child allocating under the default allocation lease has no home region of its own
	and is never a candidate (ADR-022 C.1 item 3, as slice WS-L1.1 built it), so a borrow holder
	speculates only with private allocation — slice WS-L1.2's adjustment of the skeleton, which
	also orders the attempt's (held) arrival at #level0Completed before the sibling's failure:
	an attempt the borrower helps may be preempted and the cancellation then abandon it before it
	completes (C.8), a legal execution in which the hold never comes."
	self requireLevelZero.
	self forgetPredictions.
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 2 ].
	data at: 1 put: #lent.
	cells := region registerRangeOf: data from: 1 length: 2.
	baseline := self liveLeases.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #revocationDuringAttempt.
	script checkpoint: #level0Resolving for: 'borrower192a' occurrence: 1.
	script checkpoint: #level0Completed for: 'borrower192a' occurrence: 1.
	script checkpoint: #siblingFails192 for: 'failer192a'.
	script checkpoint: #level0Dropped for: 'borrower192a' occurrence: 1.
	script checkpoint: #level0Rewound for: 'borrower192a' occurrence: 1.
	script checkpoint: #borrowerUnwinds192.
	script checkpoint: #leaseReturned for: 'borrower192a' occurrence: 1.
	script checkpoint: #joined192.
	script order: #level0Resolving before: #siblingFails192.
	script order: #level0Completed before: #siblingFails192.
	script order: #level0Dropped before: #level0Rewound.
	script order: #level0Rewound before: #borrowerUnwinds192.
	script order: #joined192 before: #level0Completed.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| borrower failure |
			borrower := scope
				fork: [ LevelZeroRevocationTest heldBorrowAs: 'borrower192a' reading: data ]
				under: (BorrowRequest readOnly: cells) , AllocationRequest private.
			scope fork: [ LevelZeroRevocationTest failAs: 'failer192a' ].
			failure := [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ].
			Checkpoint reach: #joined192.
			self assert: (failure isKindOf: ScopeFailure).
			self assert: 1 equals: failure failures size.
			self assert: 'the sibling fails (F-34.3-192)' equals: failure failures first messageText.
			self assert: ([ borrower value. false ] on: NoResult do: [ :e | e return: e isCancelled ]) ] ].
	after := RuntimeDiagnostics levelZero.
	self assertPassOf: #borrowerUnwinds192 occurrence: 1 before: #leaseReturned occurrence: 1.
	self assert: 1 equals: (self arrivalsAt: #borrowerUnwinds192).
	self assert: (self delta: #droppedByCancellation from: before to: after) >= 1.
	self assert: (self delta: #rewinds from: before to: after) >= 1.
	self assert: baseline equals: self liveLeases.
	data at: 2 put: #owner.
	self assert: #(#lent #owner) asArray equals: data
]

{ #category : #tests }
LevelZeroRevocationTest >> testASendWithALentOperandIsNeverAccepted [
	<conforms: 'F-34.3-192'>
	| region data cells answer |
	"§34.3 F-34.3-192, leg (b), both executors (§4.15.5; ADR-022 F.5 (b), B.2, C.1): a borrower
	holding a read-only borrow of the test's Array sends Level0Fixture firstOf: with the lent Array
	as its argument, a pure method whose one access is a read of its argument through a send. No
	attempt of the send is accepted between the borrower's two readings of the counts: the send is
	not a candidate, a lent operand, or its attempt meets the guard at its first read of the
	borrowed Array and is dropped and re-executed inline (the plan's ambiguity entry) — a
	speculative read of borrowed storage is never part of the execution. The datum is read inline
	under the grant: the borrower answers #lent."
	self requireLevelZero.
	self forgetPredictions.
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 2 ].
	data at: 1 put: #lent.
	cells := region registerRangeOf: data from: 1 length: 2.
	answer := TaskScope run: [ :scope |
		| borrower |
		borrower := scope
			fork: [ LevelZeroRevocationTest firstOfLent: data as: 'borrower192b' ]
			under: (BorrowRequest readOnly: cells).
		scope join.
		borrower value ].
	self assert: #lent equals: (answer at: 1).
	self assert: 0 equals: (self delta: #accepted from: (answer at: 2) to: (answer at: 3)).
	self assert: #lent equals: (data at: 1)
]

{ #category : #tests }
LevelZeroRevocationTest >> testAGrantResolvesTheOwnersInFlightAttemptFirst [
	<conforms: 'F-34.3-192'>
	| before script var answer after |
	"§34.3 F-34.3-192, leg (c), order grantAfterInFlightAttempt (§4.15.6: 'such work must not
	publish conflicting effects after a grant takes effect'; ADR-022 F.5 (c), E.1 rows 1 and 5): the
	task owner192c issues a pure send on values and, without observing it, forks a child under an
	exclusive borrow of an Array of its own region. Its attempt is held at #level0Completed until
	the owner has begun to resolve (#level0Resolving), so it is in flight when the owner reaches the
	barrier; the owner waits for it and accepts it (#level0Accepted) before it arrives at the fork's
	#scopeForkBeforeAcceptance (ordered so, the same process arriving at both: a fork accepted with
	the attempt live would hold there for ever). No speculative work of the owner is live when the
	grant takes effect; the child writes the lent Array, and after the join the owner reads the
	child's write and its sum."
	self requireLevelZero.
	self forgetPredictions.
	before := RuntimeDiagnostics levelZero.
	script := ScheduleScript named: #grantAfterInFlightAttempt.
	script checkpoint: #level0Resolving for: 'owner192c' occurrence: 1.
	script checkpoint: #level0Completed for: 'owner192c' occurrence: 1.
	script checkpoint: #level0Accepted for: 'owner192c' occurrence: 1.
	script checkpoint: #scopeForkBeforeAcceptance for: 'owner192c' occurrence: 1.
	script order: #level0Resolving before: #level0Completed.
	script order: #level0Accepted before: #scopeForkBeforeAcceptance.
	self runSchedule: script during: [
		answer := (Task execute: [ LevelZeroRevocationTest lendAfterAttemptAs: 'owner192c' ]) observation value ].
	after := RuntimeDiagnostics levelZero.
	self assert: #(500500 #child #child) asArray equals: answer.
	self assert: (self delta: #accepted from: before to: after) >= 1
]
