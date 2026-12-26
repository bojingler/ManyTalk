"The borrow rows of §34.3 (spec §4.14–4.16; ADR-018 B, M.1): read-only shared capabilities
against read-only borrows of shared storage (F-34.3-018), the owner's retained aliases faulting
while an exclusive borrow lives (F-34.3-019, scripted), no alias writing while a read-only
borrow lives (F-34.3-020, scripted), establishment refused before acceptance without a child or
a lease (F-34.3-021) and the mandatory return of a cancelled borrower and of one whose cleanup
fails (F-34.3-022, two scripted orders). Every child is a fork of a TaskScope the test owns (or,
for the cleanup order, a task owns) under one plan; whatever a child observes it logs through
ConformanceBorrowCase. The scripted orders bind the roles the children give themselves and the
runtime-internal checkpoints #leaseReturnBeforeAcceptance and #leaseReturned of the mandatory
return (ADR-018 I). Written by WS-D4 (round 1) as skeletons; every test runs since WS-F3.6."
Class {
	#name : #ConformanceBorrowTest,
	#superclass : #ConformanceBorrowCase,
	#category : 'Conformance-Borrowing'
}

{ #category : #tests }
ConformanceBorrowTest >> testReadOnlyCapabilityIsNotAReadOnlyBorrow [
	<conforms: 'F-34.3-018'>
	| control writer reader log flag |
	"§34.3 'read-only shared capabilities distinguished from read-only borrows' (§4.14.3,
	§4.15.2, §4.15.5; ADR-018 B.5): a read-only SharedReference restricts its holder only — the
	holder of a read-write reference, in this process or in another, keeps writing —, whereas a
	read-only borrow of the storage's footprint, which only its manager may issue, stops every
	writer: the borrower, the manager's own read-write reference and another process's, while
	reads proceed. Once the borrowing child has settled, writes work again, and the read-only
	capability still refuses its holder. The two refusals are told apart (§4.11.4, §4.14.2;
	ADR-019 I.1, WS-A9.1): a writer the borrow stops has its authority suspended and signals
	AccessSuspended, the refinement of OwnershipError; the read-only capability lacks the
	authority and signals OwnershipError itself."
	control := SharedStorage managedSize: 2 initial: 0.
	writer := control readWrite.
	reader := writer readOnly.
	log := self newLog.
	flag := self newFlag.
	self assert: #OwnershipError equals: (ConformanceBorrowCase faultOf: [ reader at: 1 put: 1 ]).
	writer at: 1 put: 1.
	self assert: 1 equals: (reader at: 1).
	self assert: #ok equals: [ ConformanceBorrowCase faultOf: [ writer at: 2 put: 2 ] ] future value.
	self assert: 2 equals: (reader at: 2).
	TaskScope run: [ :scope |
		| borrower |
		borrower := scope
			fork: [
				ConformanceBorrowCase logEntry: (writer at: 1) in: log.
				ConformanceBorrowCase logEntry: (ConformanceBorrowCase faultOf: [ writer at: 1 put: 9 ]) in: log.
				ConformanceBorrowCase logEntry: #holding in: log.
				[ (flag at: 1) = 1 ] whileFalse: [ Processor yield ].
				#settled ]
			under: (BorrowRequest readOnly: control footprint).
		self waitUntil: [ (self entriesOf: log) includes: #holding ].
		self should: [ writer at: 2 put: 3 ] raise: AccessSuspended.
		self assert: #AccessSuspended equals: [ ConformanceBorrowCase faultOf: [ writer at: 2 put: 4 ] ] future value.
		self assert: 1 equals: (writer at: 1).
		self assert: 2 equals: (reader at: 2).
		flag at: 1 put: 1.
		scope join.
		self assert: #settled equals: borrower value ].
	self assert: #(1 #AccessSuspended #holding) asArray equals: (self entriesOf: log).
	self assert: 2 equals: (writer at: 2).
	writer at: 2 put: 5.
	self assert: 5 equals: (reader at: 2).
	self assert: #OwnershipError equals: (ConformanceBorrowCase faultOf: [ reader at: 2 put: 6 ])
]

{ #category : #tests }
ConformanceBorrowTest >> testOwnerAliasFaultsDuringExclusiveBorrow [
	<conforms: 'F-34.3-019'>
	| region data spare holder part log script |
	"§34.3 'exclusive borrowing revoking access through retained aliases' (§4.15.4, §4.15.6;
	ADR-018 B.3–B.4, B.6), order ownerAliasDuringExclusiveBorrow: the owner lends the subregion
	holding data exclusively to a child. While the child holds the lease — the script holds it
	after its first write — every retained alias of the owner into the subregion faults before
	touching contents, for reads and writes, directly and through another object that refers to
	it, while the owner's storage outside the subregion stays usable. The fault is
	AccessSuspended, an OwnershipError: the owner's authority is present and the live grant
	suspends it (§4.11.4, §4.15.6; ADR-019 I.1). The owner reaches the subregion again once the
	child has settled and its lease is returned (#leaseReturned precedes the owner's next step),
	and finds the child's writes there."
	region := self newRegion.
	data := self arrayOf: 3 in: region.
	spare := self arrayOf: 1 in: region.
	holder := Array with: data.
	part := region registerSubregionContaining: (Array with: data).
	log := self newLog.
	script := ScheduleScript named: #ownerAliasDuringExclusiveBorrow.
	script thread: 'borrower019' sequence: #(#childWrote #childResumes).
	script sequence: #(#ownerProbes #ownerProbed).
	script checkpoint: #leaseReturned for: 'borrower019'.
	script checkpoint: #ownerJoined.
	script order: #childWrote before: #ownerProbes.
	script order: #ownerProbed before: #childResumes.
	script order: #leaseReturned before: #ownerJoined.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| borrower |
			borrower := scope
				fork: [
					Processor activeProcess name: 'borrower019'.
					data at: 1 put: #child.
					Checkpoint reach: #childWrote.
					Checkpoint reach: #childResumes.
					data at: 2 put: #childAgain.
					ConformanceBorrowCase logEntry: #childDone in: log.
					#done ]
				under: (BorrowRequest exclusive: part).
			Checkpoint reach: #ownerProbes.
			self should: [ data at: 1 ] raise: AccessSuspended.
			self should: [ data at: 3 put: #owner ] raise: AccessSuspended.
			self should: [ (holder at: 1) at: 1 ] raise: AccessSuspended.
			spare at: 1 put: #free.
			self assert: #free equals: (spare at: 1).
			Checkpoint reach: #ownerProbed.
			scope join.
			Checkpoint reach: #ownerJoined.
			self assert: #done equals: borrower value ] ].
	self assert: #child equals: (data at: 1).
	self assert: #childAgain equals: (data at: 2).
	data at: 3 put: #owner.
	self assert: #owner equals: ((holder at: 1) at: 3).
	self assert: #(#childDone) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceBorrowTest >> testNoAliasWritesDuringReadOnlyBorrow [
	<conforms: 'F-34.3-020'>
	| region data cells control shared log plan script |
	"§34.3 'read-only borrowing preventing mutation through every shared alias' (§4.15.5–4.15.6;
	ADR-018 B.4 step 4, B.5), order writersDuringReadOnlyBorrow: a child borrows a range of the
	owner's Array and the whole of a shared storage read-only, one plan; a sibling borrows the
	range read-only too (compatible read-only leases coexist). While the reader holds — the
	script holds it after its checks — nobody writes: the borrower's own writes, the owner's
	retained alias, the manager's read-write SharedReference and another process's all fail, the
	borrower checking its own before the owner checks the others; everybody reads. After the join
	the owner writes both again. Every refusal is an OwnershipError, and ADR-019 I.1 (§4.11.4,
	§4.15.6) tells them apart: the borrower's write into the owner's Array is OwnershipError — a
	read-only lease is all the authority it has there, and it never permitted a write —, while
	the owner's write and every write through a read-write SharedReference have their authority
	suspended by the read-only grants: AccessSuspended."
	region := self newRegion.
	data := region allocateDuring: [ Array with: 1 with: 2 ].
	cells := region registerRangeOf: data from: 1 length: 2.
	control := SharedStorage managedSize: 1 initial: 0.
	shared := control readWrite.
	log := self newLog.
	plan := CapturePlan
		snapshotting: nil
		borrowing: { BorrowRequest readOnly: cells. BorrowRequest readOnly: control footprint }
		allocating: nil.
	script := ScheduleScript named: #writersDuringReadOnlyBorrow.
	script thread: 'reader020' sequence: #(#readerChecked #readerResumes).
	script sequence: #(#ownerStarts #ownerChecked).
	script checkpoint: #leaseReturned for: 'reader020'.
	script checkpoint: #ownerJoined.
	script order: #readerChecked before: #ownerStarts.
	script order: #ownerChecked before: #readerResumes.
	script order: #leaseReturned before: #ownerJoined.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| reader sibling |
			reader := scope
				fork: [
					Processor activeProcess name: 'reader020'.
					ConformanceBorrowCase logEntry: (data at: 1) in: log.
					ConformanceBorrowCase logEntry: (shared at: 1) in: log.
					ConformanceBorrowCase logEntry: (ConformanceBorrowCase faultOf: [ data at: 1 put: #borrower ]) in: log.
					ConformanceBorrowCase logEntry: (ConformanceBorrowCase faultOf: [ shared at: 1 put: #borrower ]) in: log.
					Checkpoint reach: #readerChecked.
					Checkpoint reach: #readerResumes.
					#read ]
				under: plan.
			sibling := scope fork: [ data at: 2 ] under: (BorrowRequest readOnly: cells).
			Checkpoint reach: #ownerStarts.
			self assert: 1 equals: (data at: 1).
			self assert: 0 equals: (shared at: 1).
			self should: [ data at: 1 put: #owner ] raise: AccessSuspended.
			self should: [ shared at: 1 put: #owner ] raise: AccessSuspended.
			self assert: #AccessSuspended equals: [ ConformanceBorrowCase faultOf: [ shared at: 1 put: #holder ] ] future value.
			Checkpoint reach: #ownerChecked.
			scope join.
			Checkpoint reach: #ownerJoined.
			self assert: #read equals: reader value.
			self assert: 2 equals: sibling value ] ].
	self assert: #(1 0 #OwnershipError #AccessSuspended) asArray equals: (self entriesOf: log).
	data at: 1 put: #owner.
	shared at: 1 put: #owner.
	self assert: #owner equals: (data at: 1).
	self assert: #owner equals: (shared at: 1)
]

{ #category : #tests }
ConformanceBorrowTest >> testFailedEstablishmentLeavesNoChildAndNoLease [
	<conforms: 'F-34.3-021'>
	| region data first stale foreign owned log |
	"§34.3 'borrow establishment failing without partially accepting a child' (§4.15.2–4.15.3,
	§4.13.4, §4.16.3; ADR-018 B.3 step 1, in its order): a footprint of another process's region
	(OwnershipError: the issuer's authority is checked first), an unregistered and so invalid
	descriptor (InvalidFootprint), two overlapping exclusive requests in one plan — the whole
	region and a range in it (InvalidFootprint) — and a capture outside every lent footprint
	(BoundaryViolation) each refuse the fork before acceptance: no child runs, no child or lease
	record is added (the ledger counts are those before the attempt), and the owner keeps its
	authority over the storage it offered; the scope stays open and accepts a valid fork."
	region := self newRegion.
	data := self arrayOf: 4 in: region.
	first := region registerRangeOf: data from: 1 length: 2.
	stale := region registerRangeOf: data from: 3 length: 2.
	region unregister: stale.
	"A subregion's or range's descriptor holds objects of its region and does not cross a future's
	result boundary; the whole-region footprint of a region the future created does."
	foreign := [ OwnedRegion create control wholeRegionFootprint ] future value.
	owned := OrderedCollection with: #owned.
	log := self newLog.
	TaskScope run: [ :scope |
		| before accepted |
		before := self ledgerFootprint.
		self
			should: [ scope fork: [ ConformanceBorrowCase logEntry: #ran in: log ] under: (BorrowRequest exclusive: foreign) ]
			raise: OwnershipError.
		self assert: before equals: self ledgerFootprint.
		self
			should: [ scope fork: [ ConformanceBorrowCase logEntry: #ran in: log ] under: (BorrowRequest exclusive: stale) ]
			raise: InvalidFootprint.
		self assert: before equals: self ledgerFootprint.
		self
			should: [
				scope
					fork: [ ConformanceBorrowCase logEntry: #ran in: log ]
					under: (CapturePlan
						snapshotting: nil
						borrowing: { BorrowRequest exclusive: (self wholeOf: region). BorrowRequest exclusive: first }
						allocating: nil) ]
			raise: InvalidFootprint.
		self assert: before equals: self ledgerFootprint.
		self
			should: [ scope fork: [ ConformanceBorrowCase logEntry: owned size in: log ] under: (BorrowRequest exclusive: first) ]
			raise: BoundaryViolation.
		self assert: before equals: self ledgerFootprint.
		self assert: #() asArray equals: (self entriesOf: log).
		data at: 1 put: #owner.
		self assert: #owner equals: (data at: 1).
		self assert: #open equals: scope state.
		accepted := scope
			fork: [ data at: 2 put: #child. ConformanceBorrowCase logEntry: #ran in: log. #accepted ]
			under: (BorrowRequest exclusive: first).
		scope join.
		self assert: #accepted equals: accepted value ].
	self assert: #(#ran) asArray equals: (self entriesOf: log).
	self assert: #child equals: (data at: 2).
	self assert: 1 equals: owned size
]

{ #category : #tests }
ConformanceBorrowTest >> testLiveConflictingGrantRefusesTheForkWithoutWaiting [
	<conforms: 'F-34.3-021'>
	| region data cells log flag |
	"§34.3 'borrow establishment failing without partially accepting a child' (§4.15.3, §4.11.3:
	an ordinary grant is never waited for; ADR-018 B.3 step 1): while one child holds an
	exclusive borrow of a range, a second fork asking for the range — exclusively or read-only —
	is refused at once with BorrowConflict, before acceptance: its block never runs, no child or
	lease record is added and the holder keeps its lease. Once the holder has settled the
	read-only request is accepted and reads what the holder wrote."
	region := self newRegion.
	data := self arrayOf: 2 in: region.
	cells := region registerRangeOf: data from: 1 length: 2.
	log := self newLog.
	flag := self newFlag.
	TaskScope run: [ :scope |
		| holder before |
		holder := scope
			fork: [
				data at: 1 put: #holder.
				ConformanceBorrowCase logEntry: #holding in: log.
				[ (flag at: 1) = 1 ] whileFalse: [ Processor yield ].
				#held ]
			under: (BorrowRequest exclusive: cells).
		self waitUntil: [ (self entriesOf: log) includes: #holding ].
		before := self ledgerFootprint.
		self
			should: [ scope fork: [ ConformanceBorrowCase logEntry: #intruder in: log ] under: (BorrowRequest exclusive: cells) ]
			raise: BorrowConflict.
		self
			should: [ scope fork: [ ConformanceBorrowCase logEntry: #reader in: log ] under: (BorrowRequest readOnly: cells) ]
			raise: BorrowConflict.
		self assert: before equals: self ledgerFootprint.
		self assert: #(#holding) asArray equals: (self entriesOf: log).
		flag at: 1 put: 1.
		scope join.
		self assert: #held equals: holder value ].
	TaskScope run: [ :scope |
		| reader |
		reader := scope fork: [ data at: 1 ] under: (BorrowRequest readOnly: cells).
		scope join.
		self assert: #holder equals: reader value ].
	self assert: #(#holding) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceBorrowTest >> testCancelledBorrowersLeaseReturnsBeforeTheJoinAnswers [
	<conforms: 'F-34.3-022'>
	| region data log baseline script |
	"§34.3 'lease return under cancellation and cleanup failure' (§4.16.1–4.16.2, §10.5, §8.10;
	ADR-018 B.6, D.3, E.4, I), order cancelWhileBorrowing: a child holding an exclusive borrow of
	the whole region is cancelled because a sibling fails while it holds (§10.5: an established
	child failure cancels the unfinished children). Its cleanup runs and the mandatory return
	gives its lease back — #leaseReturnBeforeAcceptance and #leaseReturned pass for it — so that
	when the owner's join answers, with the sibling's failure and the cancellation incorporated,
	no lease is left; the cancelled child has no result, and the owner reaches its storage
	again, the child's write kept."
	region := self newRegion.
	data := self arrayOf: 2 in: region.
	log := self newLog.
	baseline := self liveLeases.
	script := ScheduleScript named: #cancelWhileBorrowing.
	script checkpoint: #borrowerHolds for: 'borrower022a'.
	script checkpoint: #siblingFails for: 'failer022a'.
	script checkpoint: #leaseReturnBeforeAcceptance for: 'borrower022a'.
	script checkpoint: #leaseReturned for: 'borrower022a'.
	script checkpoint: #ownerJoined.
	script order: #borrowerHolds before: #siblingFails.
	script order: #siblingFails before: #leaseReturnBeforeAcceptance.
	script order: #leaseReturnBeforeAcceptance before: #leaseReturned.
	script order: #leaseReturned before: #ownerJoined.
	self runSchedule: script during: [
		TaskScope run: [ :scope |
			| borrower failer failure leasesAtJoin |
			borrower := scope
				fork: [
					Processor activeProcess name: 'borrower022a'.
					[ data at: 1 put: #borrowed.
					  Checkpoint reach: #borrowerHolds.
					  [ true ] whileTrue: [ Processor yield ] ]
						ensure: [ ConformanceBorrowCase logEntry: #borrowerCleanup in: log ] ]
				under: (BorrowRequest exclusive: (self wholeOf: region)).
			failer := scope fork: [
				Processor activeProcess name: 'failer022a'.
				Checkpoint reach: #siblingFails.
				Error signal: 'the sibling fails' ].
			failure := [ scope join. nil ] on: ScopeFailure do: [ :e | e return: e ].
			leasesAtJoin := self liveLeases.
			Checkpoint reach: #ownerJoined.
			self assert: (failure isKindOf: ScopeFailure).
			self assert: 1 equals: failure failures size.
			self assert: 'the sibling fails' equals: failure failures first messageText.
			self assert: failure cancellation notNil.
			self assert: baseline equals: leasesAtJoin.
			self assert: ([ borrower value. false ] on: NoResult do: [ :e | e return: e isCancelled ]).
			self assert: ([ failer value. false ] on: NoResult do: [ :e | e return: e isFailed ]) ] ].
	self assert: #(#borrowerCleanup) asArray equals: (self entriesOf: log).
	self assert: #borrowed equals: (data at: 1).
	data at: 2 put: #owner.
	self assert: #owner equals: (data at: 2)
]

{ #category : #tests }
ConformanceBorrowTest >> testCleanupFailureDuringReturnIsReportedOnceAndKeepsNoLease [
	<conforms: 'F-34.3-022'>
	| log script var outcome failure |
	"§34.3 'lease return under cancellation and cleanup failure' (§4.16.1: 'An application
	failure arising during descendant cleanup is reported only after the required authority
	return. It does not leave the lease active'; §8.9, §10.7; ADR-018 B.6, D.3, E.5, I), order
	cleanupFailsDuringReturn: the owner, a task the test cancels while it joins, lends its whole
	region to a child whose cleanup fails when the cancellation the join accepted reaches it. The
	child's lease is returned all the same — #leaseReturned passes for it before the owner's join
	answers —, and the owner, whose own cancellation the join accepted, ends as one ScopeFailure
	carrying the cleanup failure exactly once, the cancellation retained: its handler is not asked
	(§8.9), and in its cleanup it holds no lease and reaches its storage. The test cancels the owner only once it
	waits in its join (#scopeJoinParked, then the #scope wait): a request delivered in the body
	before the join would be the body's accepted cancellation, which a failed child turns into a
	ScopeFailure signalled out of TaskScope run: (§10.8, last rows) — another order."
	log := self newLog.
	script := ScheduleScript named: #cleanupFailsDuringReturn.
	script checkpoint: #borrowerHolds for: 'borrower022b'.
	script checkpoint: #scopeJoinParked for: 'owner022b' occurrence: 1.
	script checkpoint: #cancelOwner.
	script checkpoint: #leaseReturnBeforeAcceptance for: 'borrower022b'.
	script checkpoint: #leaseReturned for: 'borrower022b'.
	script checkpoint: #ownerAnswered for: 'owner022b'.
	script order: #borrowerHolds before: #cancelOwner.
	script order: #scopeJoinParked before: #cancelOwner.
	script order: #cancelOwner before: #leaseReturnBeforeAcceptance.
	script order: #leaseReturnBeforeAcceptance before: #leaseReturned.
	script order: #leaseReturned before: #ownerAnswered.
	self runSchedule: script during: [
		| owner |
		owner := Task execute: [
			| region data baseline |
			Processor activeProcess name: 'owner022b'.
			region := OwnedRegion create.
			data := region allocateDuring: [ Array new: 2 ].
			baseline := RuntimeDiagnostics ledgerCounts at: 11.
			TaskScope run: [ :scope |
				| borrower |
				borrower := scope
					fork: [
						Processor activeProcess name: 'borrower022b'.
						[ data at: 1 put: #borrowed.
						  Checkpoint reach: #borrowerHolds.
						  [ true ] whileTrue: [ Processor yield ] ]
							ensure: [
								ConformanceBorrowCase logEntry: #cleanupRan in: log.
								Error signal: 'the cleanup fails' ] ]
					under: (BorrowRequest exclusive: region control wholeRegionFootprint).
				[ [ scope join ] ensure: [
					ConformanceBorrowCase logEntry: baseline = (RuntimeDiagnostics ledgerCounts at: 11) in: log.
					ConformanceBorrowCase
						logEntry: ([ borrower value. #value ] on: NoResult do: [ :e | e return: (e isFailed ifTrue: [ #failed ] ifFalse: [ #cancelled ]) ])
						in: log.
					ConformanceBorrowCase logEntry: (ConformanceBorrowCase faultOf: [ data at: 2 put: #owner ]) in: log.
					Checkpoint reach: #ownerAnswered ] ]
						on: ScopeFailure
						do: [ :e | ConformanceBorrowCase logEntry: #handled in: log. e return: nil ] ].
			ConformanceBorrowCase logEntry: #exited in: log ].
		Checkpoint reach: #cancelOwner.
		self waitUntil: [ self isProcessNamed: 'owner022b' waitingOn: #scope ].
		owner cancel.
		outcome := owner observation awaitOutcome ].
	self assert: { #cleanupRan. true. #failed. #ok } equals: (self entriesOf: log).
	self assert: outcome isFailed.
	failure := outcome failureDescription.
	self assert: #ScopeFailure equals: failure className.
	self assert: failure retainsCancellation.
	self assert: 1 equals: (failure causes count: [ :each | each messageText = 'the cleanup fails' ])
]

{ #category : #tests }
ConformanceBorrowTest >> testTheArgumentsOfARegistrationAreReadWithTheOwnersAuthority [
	"§4.11.4, §4.13.2, §4.13.3, §4.15.6: registerSubregionContaining: and registerDisjointRanges: read
	their Array, and each specification in it, as the owner reads them. While a child has one of them
	under an exclusive borrow, it may change it at any moment: the registration signals AccessSuspended,
	as at: does, and nothing is registered. Under a read-only borrow the owner reads it and registers.
	After the join the owner finds what the child has left there: 7, which is no member of a region, is
	InvalidFootprint."
	| region |
	region := OwnedRegion create.
	#(names specifications specification) do: [ :lent |
		#(exclusive readOnly) do: [ :mode |
			| member names specification specifications array footprint plan flag before register answers |
			member := region allocateDuring: [ Array with: #own with: 2 ].
			names := region allocateDuring: [ Array with: member ].
			specification := region allocateDuring: [ Array with: member with: 1 with: 1 ].
			specifications := region allocateDuring: [ Array with: specification ].
			array := lent == #names
				ifTrue: [ names ]
				ifFalse: [ lent == #specification ifTrue: [ specification ] ifFalse: [ specifications ] ].
			register := lent == #names
				ifTrue: [ [ region registerSubregionContaining: names ] ]
				ifFalse: [ [ region registerDisjointRanges: specifications ] ].
			footprint := region registerRangeOf: array from: 1 length: 1.
			plan := mode == #exclusive
				ifTrue: [ BorrowRequest exclusive: footprint ]
				ifFalse: [ BorrowRequest readOnly: footprint ].
			flag := self newFlag.
			before := region registeredFootprints size.
			answers := TaskScope run: [ :scope |
				| seen |
				scope
					fork: [
						flag at: 1 put: 1.
						ConformanceBorrowTest waitFor: 2 in: flag.
						mode == #exclusive ifTrue: [ array at: 1 put: 7 ].
						#done ]
					under: plan.
				ConformanceBorrowTest waitFor: 1 in: flag.
				seen := { ConformanceBorrowCase faultOf: [ array at: 1 ]. ConformanceBorrowCase faultOf: register }.
				flag at: 1 put: 2.
				scope join.
				seen ].
			mode == #exclusive
				ifTrue: [
					self assert: { #AccessSuspended. #AccessSuspended } equals: answers.
					self assert: before equals: region registeredFootprints size.
					self assert: #InvalidFootprint equals: (ConformanceBorrowCase faultOf: register).
					self assert: before equals: region registeredFootprints size ]
				ifFalse: [
					self assert: { #ok. #ok } equals: answers.
					self assert: before + 1 equals: region registeredFootprints size ] ] ]
]

{ #category : #tasks }
ConformanceBorrowTest class >> waitFor: anInteger in: aFlag [
	"Yield until cell 1 of aFlag holds anInteger."
	[ (aFlag at: 1) = anInteger ] whileFalse: [ Processor yield ].
	^ #done
]
