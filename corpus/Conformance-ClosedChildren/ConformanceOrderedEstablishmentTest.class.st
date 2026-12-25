"The rows of closed children that need a member executed before its predecessor's establishment
(ADR-020 J.5: M6b), all scripted (spec §20.2, §20.5, §20.7, §20.10–20.12, §16.4, §16.7.12, §8.10;
ADR-020 C.3, D, E.1, E.4, F.1, F.4, F.7, J.3, K.2, R.1–R.2): a stale candidate failure discarded,
its member re-executed as the head (F-34.3-003, order staleCandidateFailure) and disappearing
without aggregation or sibling cancellation while a later member runs ahead (F-34.3-064, order
staleCandidateDisappears); a provisional cancellation determining nothing before its
establishment — no grant return, no further cancellation, no outcome (F-34.3-078, order
candidateCancellationDeterminesNothing, R.2's stance); no early sibling cancellation from a
candidate failure (F-34.3-138, order noEarlySiblingCancellation); a stable aggregation order while
the set of established failures varies with the schedule (F-34.3-139, orders
membershipWithLateFailure and membershipWithCancelledFailure); and §20.11's required stale-failure
example with C1 forced before C0, beside its contrasting valid failure (R-20.11-01, orders
staleFailureExample and contrastingValidFailure). C0 names itself and is held at a checkpoint it
reaches after its naming until the later members have done what the order needs; the scripts
bind #childCompleted (the member's), #childInvalidated (the owner's) and #collectionAdmitted by
role and occurrence, and the assertions read #childEstablished and #leaseReturned from the trace
(ADR-020 K.2, P). A later member that a derived decision must cancel works on until the
cancellation reaches it rather than holding at a checkpoint released by an establishment: an
establishment's step wakes what it releases before its own arrival, so such a hold raced the
decision under the parallel executor (WS-D6.2). The transaction runs in the test process, named
after its role, since every hold is released by another member's arrival.

Written by WS-D6's round 1; every test skipped until round 2's WS-T4.2 (a candidate's view without
the delta, its witness log, validation by datum) and WS-F4.2 (the window, candidates, promotion)
had merged — F-34.3-078's until WS-A10.2 too, its member holding a transaction-local grant.
WS-F4.2 removed the skips: each test now skips only under a speculation window smaller than the
members its order runs ahead (skipUnlessAhead:), and every one runs under the default window, 16."
Class {
	#name : #ConformanceOrderedEstablishmentTest,
	#superclass : #ConformanceClosedChildCase,
	#category : 'Conformance-ClosedChildren'
}

{ #category : #callbacks }
ConformanceOrderedEstablishmentTest class >> flagMemberAt: anInteger flag: aFlag tag: aString [
	"F-34.3-003's and F-34.3-064's callback. C0 is held at the checkpoint #c0Named<aString> until
	the later members have completed, then sets aFlag. C1 reads aFlag, notes what it read and fails
	with ConformanceConditionFailure when it is false. C2, when there is one, does work of its own,
	notes its run and completes ahead."
	| flag |
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [
		Checkpoint reach: ('c0Named' , aString) asSymbol.
		aFlag at: 1 put: true.
		^ #c0 ].
	anInteger = 2 ifTrue: [
		ConformanceClosedChildCase note: 'ran' , aString , ' C2'.
		ConformanceClosedChildCase note: 'c2Done' , aString.
		^ #c2 ].
	flag := aFlag at: 1.
	ConformanceClosedChildCase note: 'c1Read' , aString , ' ' , flag printString.
	flag ifFalse: [ ConformanceConditionFailure new signal: 'the flag is not set' ].
	^ #c1
]

{ #category : #running }
ConformanceOrderedEstablishmentTest >> collect: positions flag: aFlag tag: aString [
	"Run flagMemberAt:flag:tag: over positions inside Transaction atomic:, the parent's handler
	noting a delivered CollectionFailure; answer the results, or #failureDelivered."
	^ Transaction atomic: [
		[ (positions parallelCollect: [ :i | ConformanceOrderedEstablishmentTest flagMemberAt: i flag: aFlag tag: aString ]) asArray ]
			on: CollectionFailure
			do: [ :failure |
				ConformanceClosedChildCase note: 'failureDelivered' , aString.
				failure return: #failureDelivered ] ]
]

{ #category : #callbacks }
ConformanceOrderedEstablishmentTest class >> grantedMemberAt: anInteger cells: cells writer: aWriterRole [
	"F-34.3-078's callback, each member holding its own cell's storage under an exclusive
	transaction-local grant (the complete disjoint plan). C0 is held at #c0Named078. C1 fails
	validly — it reads nothing C0 writes. C2 waits until the ordinary writer is parked on its cell,
	notes it, and then waits for the derived cancellation; its ensure: block, run when it accepts
	the cancellation, notes whether the writer is still parked — the grant still held —: whether one
	of many looks finds it parked, since a parked process may be awake for nothing during one
	(ADR-011 B.2). C3 writes its cell and completes ahead, a success."
	| var tries |
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [
		Checkpoint reach: #c0Named078.
		^ #c0 ].
	anInteger = 1 ifTrue: [ (ConformanceChildFailure payload: 1) signal: 'C1 fails validly' ].
	anInteger = 3 ifTrue: [
		(cells at: 4) at: 1 put: #c3.
		ConformanceClosedChildCase note: #c3Done078.
		^ #c3 ].
	[ [ (RuntimeDiagnostics processes anySatisfy: [ :row |
			(row at: 2) = aWriterRole and: [ (row at: 4) == #waiting and: [ (row at: 5) == #access ] ] ]) ]
		whileFalse: [ Processor yield ].
	  (cells at: 3) at: 1 put: #c2.
	  ConformanceClosedChildCase note: #c2Holds078.
	  ConformanceClosedChildCase spinUntilCancelled ]
		ensure: [
			tries := 0.
			[ (RuntimeDiagnostics processes anySatisfy: [ :row |
				(row at: 2) = aWriterRole and: [ (row at: 4) == #waiting and: [ (row at: 5) == #access ] ] ])
					or: [ tries >= 10000 ] ] whileFalse: [
				tries := tries + 1.
				Processor yield ].
			ConformanceClosedChildCase note: 'c2Cleanup078 writerParked ' , (tries < 10000) printString ].
	^ #c2
]

{ #category : #callbacks }
ConformanceOrderedEstablishmentTest class >> earlyFailureMemberAt: anInteger cell: aCell [
	"F-34.3-138's callback. C0 is held at #c0Named138 until C1 has completed and C2 is done; an
	ifCurtailed: block notes a cancellation that would reach it. C1 fails at once. C2 keeps running
	for a while, writes aCell and completes, its own ifCurtailed: block noting a cancellation."
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 1 ifTrue: [ (ConformanceChildFailure payload: 1) signal: 'C1 fails at once' ].
	anInteger = 0
		ifTrue: [
			[ Checkpoint reach: #c0Named138.
			  ConformanceClosedChildCase note: #c0Done138 ]
				ifCurtailed: [ ConformanceClosedChildCase note: #c0Curtailed138 ] ]
		ifFalse: [
			[ 1 to: 50 do: [ :k | Processor yield ].
			  aCell at: 1 put: #c2.
			  ConformanceClosedChildCase note: #c2Done138 ]
				ifCurtailed: [ ConformanceClosedChildCase note: #c2Curtailed138 ] ].
	^ anInteger
]

{ #category : #callbacks }
ConformanceOrderedEstablishmentTest class >> membershipMemberAt: anInteger waiting: aBoolean [
	"F-34.3-139's callback. C0 is held at #c0Named139. C1 fails at once; C2 succeeds; C3 arrives at
	#c3Started139 — which the second order waits for before it releases C0, so that C3 runs ahead
	of C0's establishment —, then, when aBoolean (the second order), works on until a cancellation
	reaches it — the decision derived from C1's established failure —, and otherwise yields and
	fails. (WS-D6.2: a hold at a second checkpoint after the start note, released by C1's
	establishment, raced the derived decision under the parallel executor — C3 could be cancelled
	before it arrived there.)"
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [
		Checkpoint reach: #c0Named139.
		^ #c0 ].
	anInteger = 1 ifTrue: [ (ConformanceChildFailure payload: 1) signal: 'C1 fails' ].
	anInteger = 3 ifTrue: [
		Checkpoint reach: #c3Started139.
		aBoolean ifTrue: [ ConformanceClosedChildCase spinUntilCancelled ].
		Processor yield.
		(ConformanceChildFailure payload: 3) signal: 'C3 fails' ].
	^ #c2
]

{ #category : #callbacks }
ConformanceOrderedEstablishmentTest class >> staleExampleAt: anInteger condition: aCondition changes: aBoolean [
	"§20.11's children. C0, held at #c0Named2011 until C1 has completed, sets shared.condition :=
	true when aBoolean (the stale-failure example) and leaves it alone otherwise (the contrasting
	valid failure). C1 reads the condition, notes what it read and signals
	ConformanceConditionFailure when it is false. C2 performs other work: it notes its start
	(#c2Started2011) and, in the contrasting order, works on until a cancellation reaches it —
	the decision derived from C1's established failure —, its ifCurtailed: block, which covers its
	start note, noting the cancellation; in the stale-failure example it completes. (WS-D6.2: a hold
	at a second checkpoint after the start note, released by C1's establishment, raced the derived
	decision under the parallel executor — C2 could be cancelled before it arrived there.)"
	| condition |
	ConformanceClosedChildCase memberAt: anInteger.
	anInteger = 0 ifTrue: [
		Checkpoint reach: #c0Named2011.
		aBoolean ifTrue: [ aCondition at: 1 put: true ].
		^ #c0 ].
	anInteger = 2 ifTrue: [
		[ Checkpoint reach: #c2Started2011.
		  aBoolean ifFalse: [ ConformanceClosedChildCase spinUntilCancelled ].
		  Processor yield.
		  ConformanceClosedChildCase note: #c2Done2011 ]
			ifCurtailed: [ ConformanceClosedChildCase note: #c2Curtailed2011 ].
		^ #c2 ].
	condition := aCondition at: 1.
	ConformanceClosedChildCase note: 'c1Read2011 ' , condition printString.
	condition ifFalse: [ ConformanceConditionFailure new signal: 'shared.condition = false' ].
	^ #c1
]

{ #category : #running }
ConformanceOrderedEstablishmentTest >> staleExampleWithCondition: aCondition changes: aBoolean [
	"§20.11's operation inside Transaction atomic:, the parent's handler noting its run and
	answering the aggregate's positions, the failures' class names and whether a cancellation was
	retained; answers the results or that answer."
	^ Transaction atomic: [
		[ (#(0 1 2) parallelCollect: [ :i |
				ConformanceOrderedEstablishmentTest staleExampleAt: i condition: aCondition changes: aBoolean ]) asArray ]
			on: CollectionFailure
			do: [ :failure |
				ConformanceClosedChildCase note: #handler2011.
				failure return: {
					failure positions asArray.
					(failure failures collect: [ :each | each className ]) asArray.
					failure cancellation notNil } ] ]
]

{ #category : #tests }
ConformanceOrderedEstablishmentTest >> testAStaleCandidateFailureIsDiscarded [
	<conforms: 'F-34.3-003'>
	| flag script var outcome |
	"§34.3 'stale candidate child failure', order staleCandidateFailure (§20.5, §16.4, §16.7.7;
	ADR-020 C.3, D.2, E.1, F.1, F.4): C1 runs ahead of a held C0 as a candidate, reads the flag
	(false) and fails — a candidate failure (#childCompleted). C0, released, sets the flag and is
	established; C1's witness (flag, false) meets C0's true in the delta, so its candidate failure
	is discarded and C1 re-executed as the head (#childInvalidated): it reads true and succeeds. No
	failure is delivered — the parent's handler never runs — and the flag is committed."
	self skipUnlessAhead: 1.
	ConformanceClosedChildCase named: 'parent003'.
	flag := self newCell: false.
	script := ScheduleScript named: #staleCandidateFailure.
	script checkpoint: #c0Named003 for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C1' occurrence: 1.
	script order: #childCompleted before: #c0Named003.
	script checkpoint: #childInvalidated for: 'parent003' occurrence: 1.
	self runSchedule: script during: [ outcome := self collect: #(0 1) flag: flag tag: '003' ].
	self assert: #(#c0 #c1) asArray equals: outcome.
	self assert: (flag at: 1).
	self assert: #(#'c1Read003 false' #'c1Read003 true') asArray equals: (self notesBeginningWith: 'c1Read003 ').
	self assert: 0 equals: (self arrivalsAt: #failureDelivered003)
]

{ #category : #tests }
ConformanceOrderedEstablishmentTest >> testAStaleCandidateFailureDisappears [
	<conforms: 'F-34.3-064'>
	| flag script var outcome |
	"§34.3 'disappearance of stale candidate failure without aggregation or sibling cancellation',
	order staleCandidateDisappears (§20.5, §20.11.2–20.11.3, §16.7.12's last line; ADR-020 E.1,
	E.4, F.4): F-34.3-003's order with C2 running ahead too: C0 is held until C1's candidate
	failure and C2's work are complete. C1's failure is discarded at its turn and C1 re-executed;
	C2 is never cancelled — it ran once and completed —, the aggregate stays empty and no
	CollectionFailure is signalled."
	self skipUnlessAhead: 2.
	ConformanceClosedChildCase named: 'parent064'.
	flag := self newCell: false.
	script := ScheduleScript named: #staleCandidateDisappears.
	script checkpoint: #c0Named064 for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C1' occurrence: 1.
	script checkpoint: #c2Done064 for: 'C2' occurrence: 1.
	script order: #childCompleted before: #c0Named064.
	script order: #c2Done064 before: #c0Named064.
	script checkpoint: #childInvalidated for: 'parent064' occurrence: 1.
	self runSchedule: script during: [ outcome := self collect: #(0 1 2) flag: flag tag: '064' ].
	self assert: #(#c0 #c1 #c2) asArray equals: outcome.
	self assert: 1 equals: (self arrivalsAt: #'ran064 C2').
	self assert: #(#'c1Read064 false' #'c1Read064 true') asArray equals: (self notesBeginningWith: 'c1Read064 ').
	self assert: 0 equals: (self arrivalsAt: #failureDelivered064)
]

{ #category : #tests }
ConformanceOrderedEstablishmentTest >> testACandidateCancellationDeterminesNothing [
	<conforms: 'F-34.3-078'>
	| controls cells plan log script var outcome |
	"§34.3 'provisional transactional cancellation producing no established sibling-cancellation
	effect', order candidateCancellationDeterminesNothing (§20.10's last paragraphs, §8.10's last
	paragraph, §4.16.5 'A candidate failure cannot cause externally effective lease revocation or
	sibling cancellation before the validation required by §20.5'; ADR-020 R.2's stance, E.4, I.6):
	each member holds its own cell under an exclusive transaction-local grant of a complete
	disjoint plan. C0 is held; C1 fails validly; C2 runs ahead, and an ordinary writer — a task —
	waits on C2's cell; C3 writes its cell and completes ahead. Released, C0 is established, then
	C1's failure, whose derived decision reaches C2 while it still runs: C2 accepts it, and its
	cleanup — the provisional cancellation — finds the writer still waiting, the grant held. Nothing
	follows from it before C2's establishment: C3's completed success is established, not cancelled
	— its write is committed —; and only after C2's cancellation is established (the third
	#childEstablished) does its grant return and the writer write: the third #leaseReturned, which
	the owner passes as C2's grant returns, comes before the write (the arrival at
	#childEstablished, the establishment's last effect, may follow the woken writer's write under
	the parallel executor). The aggregate names C1 alone,
	the cancellation retained."
	self skipUnlessAhead: 3.
	ConformanceClosedChildCase named: 'parent078'.
	controls := (1 to: 4) collect: [ :i | SharedStorage managedSize: 1 initial: #entry ].
	cells := (controls collect: [ :each | each readWrite ]) asArray asReadOnlyCopy.
	plan := BorrowRequest exclusiveEach: (controls collect: [ :each | each footprint ]).
	log := self newLog.
	script := ScheduleScript named: #candidateCancellationDeterminesNothing.
	script checkpoint: #c0Named078 for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C1' occurrence: 1.
	script checkpoint: #c3Done078 for: 'C3' occurrence: 1.
	script checkpoint: #c2Holds078 for: 'C2' occurrence: 1.
	script order: #childCompleted before: #c0Named078.
	script order: #c3Done078 before: #c0Named078.
	script order: #c2Holds078 before: #c0Named078.
	script checkpoint: #collectionAdmitted for: 'parent078' occurrence: 1.
	script checkpoint: #writerBegins078 for: 'writer078'.
	script order: #collectionAdmitted before: #writerBegins078.
	self runSchedule: script during: [
		| writer |
		writer := Task execute: [
			ConformanceClosedChildCase named: 'writer078'.
			Checkpoint reach: #writerBegins078.
			ConformanceClosedChildCase logEntry: (ConformanceClosedChildCase faultOf: [ (cells at: 3) at: 1 put: #writer ]) in: log.
			ConformanceClosedChildCase note: #writerWrote078.
			#written ].
		outcome := Transaction atomic: [
			[ #(0 1 2 3) parallelCollect: [ :i | ConformanceOrderedEstablishmentTest grantedMemberAt: i cells: cells writer: 'writer078' ] under: plan.
			  #noFailure ]
				on: CollectionFailure
				do: [ :failure | failure return: { failure positions asArray. failure cancellation notNil } ] ].
		self assert: #written equals: writer observation value ].
	self assert: { #(2) asArray. true } equals: outcome.
	self assert: { #ok } equals: (self entriesOf: log).
	self assert: #c3 equals: ((cells at: 4) at: 1).
	self assert: #writer equals: ((cells at: 3) at: 1).
	self assert: #(#'c2Cleanup078 writerParked true') asArray equals: (self notesBeginningWith: 'c2Cleanup078 ').
	self assertPassOf: #'c2Cleanup078 writerParked true' occurrence: 1 before: #childEstablished occurrence: 3.
	self assertPassOf: #leaseReturned occurrence: 3 before: #writerWrote078 occurrence: 1
]

{ #category : #tests }
ConformanceOrderedEstablishmentTest >> testACandidateFailureCancelsNoSiblingEarly [
	<conforms: 'F-34.3-138'>
	| cell script var outcome |
	"§34.3 'transactional candidate failure not causing early sibling cancellation', order
	noEarlySiblingCancellation (§20.12.2: 'C1's physical detection of a signal does not authorize
	failure-derived cancellation of C0 or other siblings'; §20.5, §16.7.12; ADR-020 E.4, F.7): C0
	is held; C1 reaches a candidate failure at once (#childCompleted); C2 keeps running, writes its
	cell and completes. No cancellation reaches C0 or C2 before C0's establishment — neither
	ifCurtailed: block ran, and C2's write is committed —, and C1's failure is established after
	C0's completion: the aggregate names C1 alone."
	self skipUnlessAhead: 2.
	ConformanceClosedChildCase named: 'parent138'.
	cell := self newCell: #entry.
	script := ScheduleScript named: #noEarlySiblingCancellation.
	script checkpoint: #c0Named138 for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C1' occurrence: 1.
	script checkpoint: #c2Done138 for: 'C2' occurrence: 1.
	script order: #childCompleted before: #c0Named138.
	script order: #c2Done138 before: #c0Named138.
	self runSchedule: script during: [
		outcome := Transaction atomic: [
			[ #(0 1 2) parallelCollect: [ :i | ConformanceOrderedEstablishmentTest earlyFailureMemberAt: i cell: cell ].
			  #noFailure ]
				on: CollectionFailure
				do: [ :failure | failure return: failure positions asArray ] ] ].
	self assert: #(2) asArray equals: outcome.
	self assert: 0 equals: (self arrivalsAt: #c0Curtailed138).
	self assert: 0 equals: (self arrivalsAt: #c2Curtailed138).
	self assert: #c2 equals: (cell at: 1).
	self assertPassOf: #c0Done138 occurrence: 1 before: #childEstablished occurrence: 2
]

{ #category : #tests }
ConformanceOrderedEstablishmentTest >> testALateFailureJoinsTheAggregateInPositionOrder [
	<conforms: 'F-34.3-139'>
	| script var outcome |
	"§34.3 'aggregation order remaining stable while failure membership varies', order
	membershipWithLateFailure (§20.12.4: a schedule decides which failures exist, not how they are
	ordered; §20.7 'Already accepted successful children are not retroactively cancelled'; ADR-020
	E.4, H.4): C1 and C3 both fail validly. C0 is held until C1, C2 and C3 have all completed, so C3
	is finished before C1's failure is established and its own failure is established too: the
	aggregate holds input positions 2 and 4 — entries 1 and 3, 0-based — in position order."
	self skipUnlessAhead: 3.
	ConformanceClosedChildCase named: 'parent139a'.
	script := ScheduleScript named: #membershipWithLateFailure.
	script checkpoint: #c0Named139 for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: nil occurrence: 3.
	script order: #childCompleted before: #c0Named139.
	self runSchedule: script during: [
		outcome := Transaction atomic: [
			[ #(0 1 2 3) parallelCollect: [ :i | ConformanceOrderedEstablishmentTest membershipMemberAt: i waiting: false ].
			  #noFailure ]
				on: CollectionFailure
				do: [ :failure | failure return: { failure positions asArray. (failure failures collect: [ :each | each messageText ]) asArray } ] ] ].
	self assert: { #(2 4) asArray. #('C1 fails' 'C3 fails') asArray } equals: outcome
]

{ #category : #tests }
ConformanceOrderedEstablishmentTest >> testACancelledLaterFailureLeavesOneEntry [
	<conforms: 'F-34.3-139'>
	| script var outcome |
	"§34.3 F-34.3-139, order membershipWithCancelledFailure (§20.12.4: another child may 'accept
	cancellation before reaching its failure'; ADR-020 E.4, H.4): the same operation, with C3
	working on before its failure until a cancellation reaches it, and C0 held until C3 has started
	(#c3Started139), so that C3 runs ahead of C0's establishment: the decision derived from C1's
	established failure reaches C3 first and C3 is cancelled, so the aggregate holds input
	position 2 alone — entry 1 —, the cancellation retained: one schedule, another membership, the
	same order."
	self skipUnlessAhead: 3.
	ConformanceClosedChildCase named: 'parent139b'.
	script := ScheduleScript named: #membershipWithCancelledFailure.
	script checkpoint: #c0Named139 for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C1' occurrence: 1.
	script order: #childCompleted before: #c0Named139.
	script checkpoint: #c3Started139 for: 'C3' occurrence: 1.
	script order: #c3Started139 before: #c0Named139.
	self runSchedule: script during: [
		outcome := Transaction atomic: [
			[ #(0 1 2 3) parallelCollect: [ :i | ConformanceOrderedEstablishmentTest membershipMemberAt: i waiting: true ].
			  #noFailure ]
				on: CollectionFailure
				do: [ :failure | failure return: { failure positions asArray. (failure failures collect: [ :each | each messageText ]) asArray. failure cancellation notNil } ] ] ].
	self assert: { #(2) asArray. #('C1 fails') asArray. true } equals: outcome
]

{ #category : #tests }
ConformanceOrderedEstablishmentTest >> testTheStaleFailureExample [
	<conforms: 'R-20.11-01'>
	| condition script var outcome |
	"§20.11's required stale-failure example, order staleFailureExample, C1 forced before C0
	(§20.11.1–20.11.3; ADR-020 F.4, J.4, K.2): C0 is held until C1 has run ahead under C0's implicit
	summary ('success, empty delta, all locations unchanged'), read condition = false and signalled
	ConformanceConditionFailure — a candidate failure only. C0 then sets condition := true and is
	established; C1's witness fails, its candidate is discarded — internal recovery — and C1
	re-executed reads true and succeeds; C2 completes. No ConditionFailure in any aggregate, no
	parent handler ran, no cancellation of C2 attributed to the discarded signal (its ifCurtailed:
	block never ran)."
	self skipUnlessAhead: 1.
	ConformanceClosedChildCase named: 'parent2011a'.
	condition := self newCell: false.
	script := ScheduleScript named: #staleFailureExample.
	script checkpoint: #c0Named2011 for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C1' occurrence: 1.
	script order: #childCompleted before: #c0Named2011.
	script checkpoint: #childInvalidated for: 'parent2011a' occurrence: 1.
	self runSchedule: script during: [ outcome := self staleExampleWithCondition: condition changes: true ].
	self assert: #(#c0 #c1 #c2) asArray equals: outcome.
	self assert: 0 equals: (self arrivalsAt: #handler2011).
	self assert: #(#'c1Read2011 false' #'c1Read2011 true') asArray equals: (self notesBeginningWith: 'c1Read2011 ').
	self assert: 1 equals: (self arrivalsAt: #c2Done2011).
	self assert: 0 equals: (self arrivalsAt: #c2Curtailed2011).
	self assert: (condition at: 1)
]

{ #category : #tests }
ConformanceOrderedEstablishmentTest >> testTheContrastingValidFailure [
	<conforms: 'R-20.11-01'>
	| condition script var outcome |
	"§20.11.4's contrasting valid failure, order contrastingValidFailure (ADR-020 F.4, E.4): the same
	schedule, but C0 establishes success without changing the condition, so C1's candidate failure
	validates at its turn and is established after C0 — C1 ran once —; only then is C2, started
	ahead of C0's establishment (C0 is held until C2 has passed #c2Started2011) and working on
	until a cancellation reaches it, cancelled: its ifCurtailed: block runs after C0's
	establishment (the first #childEstablished), at which C1's turn came — its candidate failure,
	complete before C0 was released, cancelled nothing. The derived decision is taken in the
	second establishment's step, whose last effect is the owner's arrival at #childEstablished
	(ADR-020 P), so under the parallel executor C2's cleanup may pass before that arrival on another
	worker. The parent's handler receives the aggregate with ConditionFailure at input position 2
	and the cancellation retained."
	self skipUnlessAhead: 2.
	ConformanceClosedChildCase named: 'parent2011b'.
	condition := self newCell: false.
	script := ScheduleScript named: #contrastingValidFailure.
	script checkpoint: #c0Named2011 for: 'C0' occurrence: 1.
	script checkpoint: #childCompleted for: 'C1' occurrence: 1.
	script order: #childCompleted before: #c0Named2011.
	script checkpoint: #c2Started2011 for: 'C2' occurrence: 1.
	script order: #c2Started2011 before: #c0Named2011.
	self runSchedule: script during: [ outcome := self staleExampleWithCondition: condition changes: false ].
	self assert: { #(2) asArray. #(#ConformanceConditionFailure) asArray. true } equals: outcome.
	self assert: 1 equals: (self arrivalsAt: #handler2011).
	self assert: #(#'c1Read2011 false') asArray equals: (self notesBeginningWith: 'c1Read2011 ').
	self assert: 0 equals: (self arrivalsAt: #c2Done2011).
	self assertPassOf: #childEstablished occurrence: 1 before: #c2Curtailed2011 occurrence: 1.
	self deny: (condition at: 1)
]
