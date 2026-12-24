"Transaction atomicNested: inside a transaction (spec §20.14, §18.1, §16.7.9; ADR-020 B.2, G, F.5,
R.4; slice WS-T3.1): a layer of the attempt, entered with a fresh label, the marks of its logs,
its entry checkpoint and its own reservation; merged into the enclosing transaction on its
block's return and on every transfer whose target lies below it — a non-local return, a
handler's return: or retry —; discarded on a crossing exception, which reaches the enclosing
transaction's handlers as a fresh reconstruction that cannot be resumed, and on a cancellation,
which goes on outward. Outside a transaction it is atomic:.

The discard restores what the layer changed and nothing else: owned storage older than the
transaction, objects the enclosing transaction allocated — process-owned or in a shared region,
written in place and logged in the layer's segment (B.2's two ownership predicates) —, a unit the
enclosing transaction logged already (the undo filter cleared at every layer's entry and exit),
lexical cells, a context of an older frame reified inside the layer, shared writes (the layered
redo: a layer's write shadows the enclosing one), dynamic and process-local state, the process's
name, afterCommit: registrations and the quota the layer charged to a lease the enclosing
transaction charged as well (refunded, so the words are the enclosing transaction's again). A
discarded layer's reads stay its failure witness, validated by the outer commit. Construction
storage the enclosing transaction allocated is not completed inside a layer. The layer's
allocations follow its process across preemption and migration (its label attached above the
enclosing one), and the holds at #nestedEntered, #nestedMerged and #nestedRolledBack resume the
boundary after what it did. The paths that drop open layers without their exits — an internal
retry, a fatal end — drop them with the attempt, and the outer boundary keeps its own reservation,
which a later exhausted export still delivers. The fault-injection legs (an entry without its
reservation, an exhausted export at a layer, the outer reservation after a retry) skip without the
cargo feature fault-injection. A value the layer allocated crosses its boundary as a copy, the
export's recipient being the layer's own label. Since WS-X2.1 (ADR-020 F.5, G.4) the layer's
reservation, export and reconstruction lie in the enclosing label's chunks (ChildFailureExportTest
shows them refused by the enclosing transaction's abort), and outer and pass of an exception whose
handler lies below the layer's boundary are refused inside the layer, as ADR-019 L.1 refuses them
below a transaction's. Members of transaction-compatible collections, whose discard, re-execution
and doom drop open layers too, are WS-F4.1's (TransactionalCollectionTest)."
Class {
	#name : #NestedTransactionTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
NestedTransactionTest >> markTraceStart [
	"Pass a checkpoint named fresh for this run — an object ID in the name, never reused (§2.1)
	— and answer its name, from which arrivalsAt:since: counts: a composition that runs tests one
	after another in one image (TestRunner, as WS-P5.1's) clears no trace between them, as
	manytalk test does before every test (slice WS-K12's finding 2; slice WS-D9.2)."
	| marker |
	marker := ('traceStart' , (Array new: 1) objectId printString) asSymbol.
	Checkpoint reach: marker.
	^ marker
]

{ #category : #fixture }
NestedTransactionTest >> arrivalsAt: aSymbol since: aMarker [
	"How many times the checkpoint aSymbol was passed after aMarker, a name markTraceStart
	answered, by any process."
	| trace start |
	trace := RuntimeDiagnostics checkpointTrace.
	start := trace indexOf: aMarker.
	self assert: start > 0 description: 'the trace kept no pass of ' , aMarker printString.
	^ (trace copyFrom: start + 1 to: trace size) count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
NestedTransactionTest >> arrivalsAt: aSymbol [
	"How many times the checkpoint aSymbol was passed since the test began, by any process: an
	arrival is recorded and never rolled back (ADR-019 P, ADR-020 P)."
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #fixture }
NestedTransactionTest >> skipWithoutFaultInjection [
	"Skip the test in an image whose runtime has no fault hook (the governor answers
	#notAvailable): a production build."
	(RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 1 during: [ nil ]) == #notAvailable
		ifTrue: [ self skip: 'needs feature fault-injection' ]
]

{ #category : #fixture }
NestedTransactionTest >> returnFromALayerWriting: anArray [
	"A non-local return out of an atomicNested: layer to this method's activation, which lies
	below the layer, inside the enclosing transaction."
	Transaction atomicNested: [ anArray at: 1 put: #returned. ^ #returned ].
	^ #fellThrough
]

{ #category : #fixture }
NestedTransactionTest >> keepFrameAcrossALayerRunning: aBlock [
	"A method activation of the enclosing transaction that creates no block of its own, so nothing
	reifies its context before the layer: aBlock, run inside a layer that is then discarded, may
	reify it — walking its senders — and the activation lives on after the discard, collects
	garbage and reads its temporary again."
	| marker result |
	marker := #frame.
	result := self discardALayerRunning: aBlock.
	RuntimeDiagnostics collectGarbage.
	^ Array with: result with: marker
]

{ #category : #fixture }
NestedTransactionTest >> discardALayerRunning: aBlock [
	"Run aBlock in a layer that then signals ZeroDivide, handled below the layer: #discarded."
	^ [ Transaction atomicNested: [ aBlock value. 1 / 0 ] ] on: ZeroDivide do: [ :e | e return: #discarded ]
]

{ #category : #'tests - entry' }
NestedTransactionTest >> testABlockOfNoArgumentIsRequired [
	"ADR-020 O: atomicNested: takes a block of no argument, outside a transaction and inside one,
	where the refusal is an ordinary exception the enclosing transaction may handle."
	self should: [ Transaction atomicNested: [ :x | x ] ] raise: InvalidArgument.
	self should: [ Transaction atomicNested: 3 ] raise: InvalidArgument.
	self assert: #invalid equals: (Transaction atomic: [
		[ Transaction atomicNested: 3. #accepted ] on: InvalidArgument do: [ :e | e return: #invalid ] ])
]

{ #category : #'tests - entry' }
NestedTransactionTest >> testOutsideATransactionItIsAtomic [
	"§20.14, ADR-020 G.2 (F-34.3-223's legs): outside a transaction atomicNested: is atomic:'s
	entry — its block runs in a transaction, a return commits, an Error aborts it with a fresh
	reconstruction outside — and opens no layer."
	| owned received |
	owned := Array with: #entry.
	self assert: (Transaction atomicNested: [ Transaction isActive ]).
	self assert: #committed equals: (Transaction atomicNested: [ owned at: 1 put: #committed. #committed ]).
	self assert: #committed equals: (owned at: 1).
	received := [ Transaction atomicNested: [ owned at: 1 put: #tentative. Error signal: 'outside' ] ]
		on: Error do: [ :e | e ].
	self assert: Error equals: received class.
	self assert: 'outside' equals: received messageText.
	self assert: #committed equals: (owned at: 1).
	self deny: Transaction isActive.
	self assert: 3 equals: (self arrivalsAt: #atomicEntered).
	self assert: 0 equals: (self arrivalsAt: #nestedEntered)
]

{ #category : #'tests - merge' }
NestedTransactionTest >> testAMergedLayersWritesCommitWithTheEnclosingTransaction [
	"ADR-020 G.3, B.2 (§20.14): a layer reads the enclosing transaction's writes; its owned,
	lexical and shared writes and its allocations merge into the enclosing transaction when its
	block returns — the enclosing transaction reads them —, its value answers atomicNested:, and
	the outer commit publishes them all; the layer's allocation is whole after a collection."
	| older cell var lexical answer |
	older := Array new: 3.
	cell := SharedStorage size: 1 initial: 0.
	lexical := 0.
	answer := Transaction atomic: [ | fresh value |
		fresh := Array new: 1.
		cell at: 1 put: 1.
		value := Transaction atomicNested: [
			older at: 1 put: (cell at: 1).
			fresh at: 1 put: #layer.
			cell at: 1 put: 2.
			lexical := 2.
			older at: 2 put: (Array with: #allocatedInTheLayer).
			#merged ].
		older at: 3 put: (cell at: 1) -> lexical.
		Array with: value with: fresh ].
	self assert: #merged equals: (answer at: 1).
	self assert: #layer equals: ((answer at: 2) at: 1).
	self assert: 1 equals: (older at: 1).
	self assert: (2 -> 2) equals: (older at: 3).
	self assert: 2 equals: (cell at: 1).
	self assert: 2 equals: lexical.
	RuntimeDiagnostics collectGarbage.
	self assert: #(#allocatedInTheLayer) equals: (older at: 2)
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testADiscardedLayerLeavesTheStateAtItsEntry [
	"ADR-020 G.4, B.2 (§20.14, §20.4, §17.3; F-34.3-219's mechanism): a layer writes owned storage
	older than the transaction, an Array the enclosing transaction allocated, a shared cell, a
	lexical cell, a ProcessLocal, a DynamicBinding and the process's name, then signals an Error:
	the enclosing transaction's handler meets every one at its value at the layer's entry, the
	transaction commits its own earlier writes, and the handler received a reconstruction of the
	Error with its message."
	| older cell local binding name var lexical var received report |
	older := Array with: #before with: #before.
	cell := SharedStorage size: 1 initial: 0.
	local := ProcessLocal default: #entry.
	binding := DynamicBinding default: #unbound.
	name := Processor activeProcess name.
	lexical := 0.
	report := Transaction atomic: [ | fresh |
		fresh := Array with: #outer.
		older at: 1 put: #outer.
		cell at: 1 put: 1.
		lexical := 1.
		local value: #outer.
		received := [ Transaction atomicNested: [
				older at: 1 put: #layer; at: 2 put: (Array new: 2).
				fresh at: 1 put: #layer.
				cell at: 1 put: 2.
				lexical := 2.
				local value: #layer.
				binding privateBind: #layer.
				Processor activeProcess name: 'inside the layer'.
				Error signal: 'discarded' ] ]
			on: Error do: [ :e | e ].
		(Array new: 8)
			at: 1 put: (older at: 1); at: 2 put: (older at: 2); at: 3 put: (fresh at: 1);
			at: 4 put: (cell at: 1); at: 5 put: lexical; at: 6 put: local value;
			at: 7 put: binding isBound; at: 8 put: Processor activeProcess name = name;
			yourself ].
	self assert: #(#outer #before #outer 1 1 #outer false true) equals: report.
	self assert: Error equals: received class.
	self assert: 'discarded' equals: received messageText.
	self assert: #outer equals: (older at: 1).
	self assert: 1 equals: (cell at: 1).
	self assert: 1 equals: lexical.
	self assert: #outer equals: local value.
	self deny: binding isBound.
	self assert: name equals: Processor activeProcess name
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testTheReconstructionIsSignalledInTheEnclosingTransactionAndCannotBeResumed [
	"ADR-020 G.4 (§18.3, §20.8; F-34.3-222's text and resumption): the layer's failure reaches a
	handler of the enclosing transaction, inside it, as a fresh instance of the original class
	with the original's text; resuming it signals TransactionBoundaryError; the handler's write
	commits. A forwarded Warning crosses the same way: resuming it is refused too."
	| var resumed var inside received forwarded |
	received := Transaction atomic: [
		[ Transaction atomicNested: [ ZeroDivide new signal: 'divided' ] ]
			on: ZeroDivide
			do: [ :e |
				inside := Transaction isActive.
				resumed := [ e resume: 7 ] on: TransactionBoundaryError do: [ :b | b return: #boundary ].
				e return: e ] ].
	self assert: ZeroDivide equals: received class.
	self assert: 'divided' equals: received messageText.
	self assert: inside.
	self assert: #boundary equals: resumed.
	forwarded := Transaction atomic: [
		[ Transaction atomicNested: [ [ Warning signal: 'forwarded' ] on: Warning do: [ :w | w pass ] ] ]
			on: Warning
			do: [ :w | [ w resume: 5 ] on: TransactionBoundaryError do: [ :b | b return: #boundary ] ] ].
	self assert: #boundary equals: forwarded
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testAFlattenedAtomicKeepsTheExceptionAndTheEarlierWrites [
	"§18.1, ADR-019 B.2 (F-34.3-220's contrast with G.4): a nested atomic: runs in place — its
	handler receives the very exception, a resumable one is resumed where it was signalled, and
	the inner block's earlier writes commit with the outer transaction —, where atomicNested:
	discards them and reconstructs."
	| older var original received resumed |
	older := Array with: #before with: #before.
	received := Transaction atomic: [
		[ Transaction atomic: [ older at: 1 put: #inner. original := ZeroDivide new. original signal: 'kept' ] ]
			on: ZeroDivide do: [ :e | e ] ].
	self assert: received == original.
	self assert: #inner equals: (older at: 1).
	resumed := Transaction atomic: [
		[ Transaction atomic: [ (Warning signal: 'resumed') -> #goesOn ] ]
			on: Warning do: [ :w | w resume: #resumedValue ] ].
	self assert: (#resumedValue -> #goesOn) equals: resumed.
	Transaction atomic: [
		[ Transaction atomicNested: [ older at: 2 put: #inner. ZeroDivide new signal: 'discarded' ] ]
			on: ZeroDivide do: [ :e | e ] ].
	self assert: #before equals: (older at: 2)
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testAFailureNoEnclosingHandlerAcceptsAbortsTheTransaction [
	"ADR-020 G.4: the reconstruction is signalled inside the enclosing transaction; with no handler
	there it crosses the transaction's own boundary, which aborts it — the enclosing writes with
	the layer's — and the handler outside receives a reconstruction with the text."
	| older received |
	older := Array with: #before.
	received := [ Transaction atomic: [
			older at: 1 put: #outer.
			Transaction atomicNested: [ older at: 1 put: #layer. Error signal: 'twice' ] ] ]
		on: Error do: [ :e | e ].
	self assert: Error equals: received class.
	self assert: 'twice' equals: received messageText.
	self assert: #before equals: (older at: 1)
]

{ #category : #'tests - merge' }
NestedTransactionTest >> testTransfersOutOfALayerMergeIt [
	"ADR-020 G.3 (§18.4): a non-local return to an activation below the layer, an exception's
	return: and retry whose handler lies below it — the layer entered in a handler block — merge
	the layer before the transfer goes on; the transaction commits the merged writes."
	| older var count |
	older := Array new: 3.
	self assert: #returned equals: (Transaction atomic: [ self returnFromALayerWriting: older ]).
	self assert: #handled equals: (Transaction atomic: [
		[ ZeroDivide new signal ] on: ZeroDivide do: [ :e |
			Transaction atomicNested: [ older at: 2 put: #handler. e return: #handled ] ] ]).
	count := 0.
	self assert: 2 equals: (Transaction atomic: [
		[ count := count + 1. count < 2 ifTrue: [ ZeroDivide new signal ]. count ]
			on: ZeroDivide
			do: [ :e | Transaction atomicNested: [ older at: 3 put: #retried. e retry ] ] ]).
	self assert: #(#returned #handler #retried) equals: older
]

{ #category : #'tests - merge' }
NestedTransactionTest >> testNestedLayersMergeAndDiscardEachInTurn [
	"ADR-020 B.2 (§20.14: a layer may enter deeper layers): a layer's merge folds into the layer
	enclosing it, a discard drops the discarded layer's writes with those merged into it, and the
	enclosing layer reads its own values again."
	| owned cell |
	owned := Array new: 4.
	cell := SharedStorage size: 1 initial: 0.
	Transaction atomic: [
		Transaction atomicNested: [
			owned at: 1 put: 1.
			cell at: 1 put: 1.
			Transaction atomicNested: [ owned at: 2 put: 2. cell at: 1 put: 2 ].
			[ Transaction atomicNested: [
				owned at: 3 put: 3.
				cell at: 1 put: 3.
				Transaction atomicNested: [ owned at: 4 put: 4. cell at: 1 put: 4 ].
				1 / 0 ] ] on: ZeroDivide do: [ :e | owned at: 3 put: (cell at: 1) ] ] ].
	self assert: #(1 2 2 nil) equals: owned.
	self assert: 2 equals: (cell at: 1)
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testRegistrationsOfADiscardedLayerAreDropped [
	"ADR-020 L.2, B.2 (ADR-019 H.4): a layer's afterCommit: registrations are tentative state of
	the layer: a merge keeps them for the outer commit, in registration order; a discard drops
	them."
	| log |
	log := OrderedCollection new.
	Transaction atomic: [
		Transaction afterCommit: [ log add: #outer ].
		[ Transaction atomicNested: [ Transaction afterCommit: [ log add: #discarded ]. 1 / 0 ] ]
			on: ZeroDivide do: [ :e | nil ].
		Transaction atomicNested: [ Transaction afterCommit: [ log add: #merged ] ] ].
	self assert: #(#outer #merged) equals: log asArray
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testAWarningStaysInsideTheLayerUnlessForwarded [
	"ADR-020 G.4 with ADR-019 L.1 (§18.1 as revised): a Warning no handler inside the layer
	forwards stays inside — its default action answers nil there and the layer merges —; one a
	handler inside forwards crosses the layer's boundary to the enclosing transaction's handler."
	| answer forwarded |
	answer := Transaction atomic: [ Transaction atomicNested: [ (Warning signal: 'stays') -> #merged ] ].
	self assert: (nil -> #merged) equals: answer.
	forwarded := Transaction atomic: [
		[ Transaction atomicNested: [ [ Warning signal: 'crosses' ] on: Warning do: [ :w | w pass ] ] ]
			on: Warning do: [ :w | w return: #crossed ] ].
	self assert: #crossed equals: forwarded
]

{ #category : #support }
NestedTransactionTest >> forward: aBlock class: anExceptionClass layers: anInteger in: aCell [
	"Within anInteger layers, write 2 into aCell's second slot and signal an exception that a handler there forwards with aBlock."
	^ anInteger = 0
		ifTrue: [
			aCell at: 2 put: 2.
			[ anExceptionClass signal: 'forwarded' ] on: anExceptionClass do: aBlock ]
		ifFalse: [ Transaction atomicNested: [ self forward: aBlock class: anExceptionClass layers: anInteger - 1 in: aCell ] ]
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testAnExceptionForwardedInALayerCrossesTheTransactionToo [
	"§18.1: a handler in a layer is a handler within the enclosing transaction, so a Warning or
	Notification it forwards that no further handler there accepts crosses that transaction's
	boundary as well, whatever the number of layers: nothing is committed and the handler outside
	receives it, or the default action runs outside. The discard of the layer used to end the
	forwarding, and the transaction committed without the layer's part."
	| cell |
	cell := SharedStorage size: 2 initial: 0.
	{ Warning. Notification } do: [ :class |
		{ [ :e | e pass ]. [ :e | e outer ]. [ :e | e signal ] } do: [ :forward |
			0 to: 3 do: [ :layers | | answer |
				answer := [ Transaction atomic: [
					cell at: 1 put: 1.
					self forward: forward class: class layers: layers in: cell ] ] on: class do: [ :e | e return: #outside ].
				self assert: { #outside. 0. 0 } equals: { answer. cell at: 1. cell at: 2 } ] ] ].
	self assert: (Transaction atomic: [
		cell at: 1 put: 1.
		self forward: [ :e | e pass ] class: Notification layers: 1 in: cell.
		#committed ]) isNil.
	self assert: 0 equals: (cell at: 1)
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testAForwardedExceptionTakenBetweenKeepsTheTransaction [
	"The enclosing transaction's own handler takes what a layer forwards, and the transaction
	commits without the layer's part. The same exception signalled again by the program is
	forwarded by nobody: its default action runs inside, and the transaction commits."
	| cell answer |
	cell := SharedStorage size: 2 initial: 0.
	answer := Transaction atomic: [ | var kept |
		kept := nil.
		cell at: 1 put: 1.
		[ self forward: [ :e | e pass ] class: Notification layers: 2 in: cell ]
			on: Notification
			do: [ :e | kept := e. e return: nil ].
		{ kept class. kept signal } ].
	self assert: { Notification. nil } equals: answer.
	self assert: { 1. 0 } equals: { cell at: 1. cell at: 2 }
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testCancellationDiscardsTheLayerAndGoesOnOutward [
	"ADR-020 G.5 (§20.7, §8.7): a cancellation delivered inside a layer runs the layer's cleanups
	inside it, discards the layer — the cleanups' writes included —, goes on through the enclosing
	transaction, whose cleanup meets the state at the layer's entry, rolls the transaction back,
	and ends the task cancelled, its outermost cleanup meeting the state before the transaction.
	The layer's checkpoint is named fresh per run, an object ID in the name: an arrival is kept for
	the session (ADR-011 A.1), so a second run in one image would find a fixed name arrived
	(ADR-028 O.4 item 2); its arrivals are counted from the test's own start for the same reason
	(markTraceStart; slice WS-K12's finding 2)."
	| report task spinning start |
	start := self markTraceStart.
	report := SharedStorage size: 1 initial: nil.
	spinning := ('spinningInALayer' , (Array new: 1) objectId printString) asSymbol.
	task := Task execute: [ | owned |
		owned := Array with: #entry.
		[ Transaction atomic: [
			owned at: 1 put: #outer.
			[ Transaction atomicNested: [
				owned at: 1 put: #layer.
				[ Checkpoint reach: spinning.
				  [ true ] whileTrue: [ Processor yield ] ]
					ensure: [ owned at: 1 put: #layerCleanup ] ] ]
				ensure: [
					Checkpoint reach: ((owned at: 1) == #outer
						ifTrue: [ #enclosingCleanupMetTheDiscard ]
						ifFalse: [ #enclosingCleanupMetTheLayer ]) ] ] ]
			ensure: [ report at: 1 put: (owned at: 1) ] ].
	Checkpoint await: spinning.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #entry equals: (report at: 1).
	self assert: 1 equals: (self arrivalsAt: #enclosingCleanupMetTheDiscard since: start).
	self assert: 0 equals: (self arrivalsAt: #enclosingCleanupMetTheLayer since: start).
	self assert: 1 equals: (self arrivalsAt: #nestedRolledBack since: start).
	self assert: 1 equals: (self arrivalsAt: #atomicRolledBack since: start)
]

{ #category : #'tests - entry' }
NestedTransactionTest >> testHoldsAtTheLayersCheckpointsResumeAfterWhatItDid [
	"ADR-020 P, G.2-G.4: the layer's boundary arrives at #nestedEntered before the block,
	#nestedMerged after a merge and #nestedRolledBack after a discard; a hold at each parks with
	nothing locked and resumes the frame after what it did — each block runs once, each layer
	merges or is discarded once."
	| script var answer |
	script := ScheduleScript named: #nestedHolds.
	script checkpoint: #nestedEntered for: 'holder' occurrence: 1.
	script checkpoint: #nestedMerged for: 'holder'.
	script checkpoint: #nestedRolledBack for: 'holder'.
	script sequence: #(#releaseEntered #nestedEntered #releaseMerged #nestedMerged #releaseRolledBack #nestedRolledBack).
	self runSchedule: script during: [ | holder |
		holder := [ | owned |
			Processor activeProcess name: 'holder'.
			owned := Array with: 0 with: 0.
			Transaction atomic: [
				Transaction atomicNested: [ owned at: 1 put: (owned at: 1) + 1 ].
				[ Transaction atomicNested: [ owned at: 2 put: (owned at: 2) + 1. 1 / 0 ] ]
					on: ZeroDivide do: [ :e | owned at: 2 put: (owned at: 2) + 10 ] ].
			(owned at: 1) * 100 + (owned at: 2) ] future.
		Checkpoint reach: #releaseEntered.
		Checkpoint reach: #releaseMerged.
		Checkpoint reach: #releaseRolledBack.
		answer := holder value ].
	self assert: 110 equals: answer
]

{ #category : #'tests - handlers' }
NestedTransactionTest >> testOuterAndPassBelowALayerAreRefusedInsideIt [
	"ADR-019 L.1's rule at a layer's boundary (ADR-020 G.4; T3.1's open item 7, decided by WS-X2.1;
	§20.14: 'handlers outside it are across the child's abort boundary', §18.2, D33): a layer entered
	in a handler block of the enclosing transaction may not forward that handler's exception with
	outer or pass — the search would run the enclosing transaction's handlers, across the layer's
	boundary, on the layer's tentative state —, so both are refused before effect with
	TransactionEffectError inside the layer, where a handler may recover and the layer merges; an
	unhandled refusal crosses the layer's boundary as its failure, reconstructed in the enclosing
	transaction. The forwarding nowhere reached the outer handler, and the transaction commits."
	| owned outcome |
	owned := Array with: #entry with: #entry.
	outcome := Transaction atomic: [
		[ [ ZeroDivide new signal: 'handled below the layer' ]
			on: ZeroDivide
			do: [ :e |
				| refused crossed |
				refused := Transaction atomicNested: [
					owned at: 1 put: #merged.
					{ [ e outer. #forwarded ] on: TransactionEffectError do: [ :r | r return: #refused ].
					  [ e pass. #forwarded ] on: TransactionEffectError do: [ :r | r return: #refused ] } ].
				crossed := [ Transaction atomicNested: [ owned at: 2 put: #discarded. e pass. #forwarded ] ]
					on: TransactionEffectError
					do: [ :r | r return: #crossed ].
				e return: refused , { crossed } ] ]
			on: ZeroDivide
			do: [ :e | e return: #outerHandlerRan ] ].
	self assert: #(#refused #refused #crossed) equals: outcome.
	self assert: #(#merged #entry) equals: owned
]

{ #category : #'tests - reservation' }
NestedTransactionTest >> testAnEntryWithoutItsReservationIsRefusedBeforeEffect [
	"ADR-020 F.5, G.2 (the fault (#beforeCompoundAcceptance, #reporting, #nestedEntry)): a layer
	whose TransactionFailure cannot be reserved signals ResourceExhausted at the send before any
	effect — no layer, its block never ran —; the enclosing transaction handles it and goes on,
	its next layer reserves anew, and it commits."
	| owned var outcome fired |
	self skipWithoutFaultInjection.
	owned := Array with: #entry.
	fired := RuntimeFaultInjection failAt: #beforeCompoundAcceptance class: #reporting operation: #nestedEntry nth: 1 during: [
		outcome := Transaction atomic: [ | refused |
			owned at: 1 put: #outer.
			refused := [ Transaction atomicNested: [ owned at: 1 put: #layer. Checkpoint reach: #ranWithoutReservation. #ran ] ]
				on: ResourceExhausted do: [ :e | e return: #exhausted ].
			Array with: refused with: (owned at: 1) with: (Transaction atomicNested: [ #reservedAnew ]) ] ].
	self assert: fired.
	self assert: #(#exhausted #outer #reservedAnew) equals: outcome.
	self assert: 0 equals: (self arrivalsAt: #ranWithoutReservation).
	self assert: 1 equals: (self arrivalsAt: #nestedEntered).
	self assert: #outer equals: (owned at: 1)
]

{ #category : #'tests - reservation' }
NestedTransactionTest >> testAnExhaustedExportAtALayerDeliversTheLayersReservation [
	"ADR-020 F.5, G.4 (ADR-019 L.7; §27.6.4): the encoding of a layer's failure cannot allocate
	(the fault (#duringFailureEncoding, #reporting, #failureEncode)): the discard completes
	regardless and the enclosing transaction's handler receives the layer's reserved
	TransactionFailure, filled without allocating — the reason, the tag and origin of the Error,
	the minimal record, no description —; the transaction goes on and commits."
	| owned var outcome fired failure |
	self skipWithoutFaultInjection.
	owned := Array with: #entry.
	fired := RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 1 during: [
		outcome := Transaction atomic: [ | delivered |
			owned at: 1 put: #outer.
			delivered := [ Transaction atomicNested: [ owned at: 1 put: #layer. Error signal: 'exhausted' ] ]
				on: TransactionFailure do: [ :e | e return: e ].
			Array with: delivered with: (owned at: 1) with: Transaction isActive ] ].
	self assert: fired.
	failure := outcome at: 1.
	self assert: (failure isKindOf: TransactionFailure).
	self assert: #encodingExhaustion equals: failure reason.
	self assert: #Error equals: failure tag.
	self assert: #error equals: failure origin.
	self assert: failure description isNil.
	self assert: failure minimal notNil.
	self assert: #outer equals: (outcome at: 2).
	self assert: (outcome at: 3).
	self assert: #outer equals: (owned at: 1)
]

{ #category : #'tests - preemption' }
NestedTransactionTest >> testALayersAllocationsFollowItsProcess [
	"ADR-020 B.2, ADR-019 B.8 as amended: a process inside layers attaches the transaction's label
	and every open layer's, in order, wherever it runs, and detaches them whenever its run ends, so
	processes that yield inside layers — preempted and, under the parallel executor, taken by
	other workers — keep to their own chunks: the merged layers' allocations are whole after the
	commit and a collection, the discarded ones are gone."
	| futures |
	futures := (1 to: 4) collect: [ :k | [ | kept |
		kept := Transaction atomic: [ | collected |
			collected := OrderedCollection new.
			1 to: 12 do: [ :i |
				[ Transaction atomicNested: [
					Transaction atomicNested: [ collected add: ((1 to: 8) collect: [ :j | i ]). Processor yield ].
					Processor yield.
					i \\ 3 = 0 ifTrue: [ 1 / 0 ] ] ]
					on: ZeroDivide do: [ :e | nil ].
				Processor yield ].
			collected ].
		RuntimeDiagnostics collectGarbage.
		kept inject: 0 into: [ :sum :each | sum + (each inject: 0 into: [ :a :b | a + b ]) ] ] future ].
	futures do: [ :each | self assert: 8 * 48 equals: each value ]
]

{ #category : #'tests - filter and redo' }
NestedTransactionTest >> testAUnitTheEnclosingTransactionLoggedComesBackToItsValueAtTheLayersEntry [
	"ADR-020 B.2 (the undo filter cleared at every layer's entry and exit; C.8 leaves the filter to
	this suite): the enclosing transaction writes a slot of an older Array — logged once —, a layer
	writes it again — logged again in the layer's segment, as does a deeper layer merged into it —
	and is discarded: the enclosing transaction reads its own value, and commits it."
	| older seen |
	older := Array with: #before with: #before.
	seen := Transaction atomic: [
		older at: 1 put: #outer; at: 2 put: #outer.
		Transaction atomicNested: [ older at: 2 put: #merged ].
		[ Transaction atomicNested: [
			Transaction atomicNested: [ older at: 1 put: #inner ].
			older at: 1 put: #layer.
			older at: 2 put: #layer.
			1 / 0 ] ] on: ZeroDivide do: [ :e | Array with: (older at: 1) with: (older at: 2) ] ].
	self assert: #(#outer #merged) equals: seen.
	self assert: #(#outer #merged) equals: older
]

{ #category : #'tests - filter and redo' }
NestedTransactionTest >> testALayersSharedWritesShadowTheEnclosingOnes [
	"ADR-020 B.2 (the layered redo, WS-T4.1): a layer reads the enclosing transaction's tentative
	value of a cell and writes its own, which shadows it; a deeper layer's discarded writes leave
	the layer's values, the layer's merge folds its values in, and the outer commit publishes one
	value per cell — over more cells than the redo buffer searches without its index. A discarded
	layer's write of a cell the transaction never wrote leaves the cell unwritten."
	| cells var seen |
	cells := SharedStorage size: 24 initial: 0.
	seen := Transaction atomic: [
		1 to: 24 do: [ :i | cells at: i put: 1 ].
		Transaction atomicNested: [
			(cells at: 1) = 1 ifFalse: [ Error signal: 'the enclosing write is not visible' ].
			1 to: 24 do: [ :i | cells at: i put: 2 ].
			[ Transaction atomicNested: [ 1 to: 24 do: [ :i | cells at: i put: 3 ]. 1 / 0 ] ]
				on: ZeroDivide do: [ :e | nil ].
			(1 to: 24) collect: [ :i | cells at: i ] ] ].
	self assert: (seen allSatisfy: [ :each | each = 2 ]).
	self assert: ((1 to: 24) allSatisfy: [ :i | (cells at: i) = 2 ]).
	seen := SharedStorage size: 1 initial: #unwritten.
	self assert: #unwritten equals: (Transaction atomic: [
		[ Transaction atomicNested: [ seen at: 1 put: #layer. 1 / 0 ] ] on: ZeroDivide do: [ :e | seen at: 1 ] ]).
	self assert: #unwritten equals: (seen at: 1)
]

{ #category : #'tests - ownership' }
NestedTransactionTest >> testADiscardRestoresTheObjectsTheEnclosingTransactionAllocated [
	"ADR-020 B.2's two ownership predicates (C.8 leaves them to this suite): an object the
	enclosing transaction allocated is owner-only for it wherever it lives — written in place,
	process-owned or in a shared region, slots and bytes —, and a layer's store into it is logged
	in the layer's segment, so the layer's discard restores it; the layer's own allocation needs
	no entry."
	| shared seen |
	shared := SharedRegion create.
	seen := Transaction atomic: [ | owned region bytes |
		owned := Array with: #outer.
		region := shared allocateDuring: [ Array with: #outer ].
		bytes := shared allocateDuring: [ ByteBuffer new: 4 ].
		bytes at: 1 put: 7.
		[ Transaction atomicNested: [ | own |
			own := shared allocateDuring: [ Array with: #layer ].
			own at: 1 put: #layer2.
			owned at: 1 put: own.
			region at: 1 put: own.
			bytes at: 1 put: 9; at: 4 put: 9.
			1 / 0 ] ] on: ZeroDivide do: [ :e | nil ].
		Array with: (owned at: 1) with: (region at: 1) with: (bytes at: 1) with: (bytes at: 4) with: region ].
	self assert: #outer equals: (seen at: 1).
	self assert: #outer equals: (seen at: 2).
	self assert: 7 equals: (seen at: 3).
	self assert: 0 equals: (seen at: 4).
	RuntimeDiagnostics collectGarbage.
	self assert: #outer equals: ((seen at: 5) at: 1)
]

{ #category : #'tests - ownership' }
NestedTransactionTest >> testADiscardRefundsTheQuotaTheLayerCharged [
	"ADR-020 B.2 (quota charges coalesce only above the innermost layer's mark; ADR-019 C.6; C.8
	leaves the quota to this suite): inside a fork holding an allocation lease with a quota of 100
	words, a transaction charges 20, a layer charges 40 and is discarded, which refunds its 40 but
	not the transaction's 20: the transaction's later allocation of 80 words stays within the
	quota, and after the commit the lease has no word left."
	| destination log |
	destination := OwnedRegion create.
	log := SharedStorage size: 3 initial: nil.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority | | growth |
				growth := authority allocationNamed: #growth.
				Transaction atomic: [
					growth allocateDuring: [ Array new: 18 ].
					log at: 1 put: ([ Transaction atomicNested: [ growth allocateDuring: [ Array new: 38 ]. 1 / 0 ] ]
						on: ZeroDivide do: [ :e | e return: #discarded ]).
					log at: 2 put: ([ growth allocateDuring: [ Array new: 78 ]. #withinTheQuota ]
						on: ResourceExhausted do: [ :e | e return: #exhausted ]) ].
				log at: 3 put: ([ growth allocateDuring: [ Array new: 0 ]. #beyondTheQuota ]
					on: ResourceExhausted do: [ :e | e return: #exhausted ]) ]
			under: ((AllocationRequest into: destination named: #growth) withQuota: 100).
		scope join ].
	self assert: #discarded equals: (log at: 1).
	self assert: #withinTheQuota equals: (log at: 2).
	self assert: #exhausted equals: (log at: 3)
]

{ #category : #'tests - ownership' }
NestedTransactionTest >> testAContextReifiedInsideALayerOutlivesItsDiscard [
	"ADR-020 B.2 (Process.epoch is the layer's label; ADR-019 C.3): an activation of the enclosing
	transaction reified first inside a layer — a walk of the senders from the layer's block — has
	its context allocated outside the layer's chunks, so after the layer's discard and a
	collection the activation reads its temporary again."
	| outcome |
	outcome := Transaction atomic: [
		self keepFrameAcrossALayerRunning: [ | var context var depth |
			context := thisContext.
			depth := 0.
			[ context isNil ] whileFalse: [ depth := depth + 1. context := context sender ].
			depth ] ].
	self assert: #(#discarded #frame) equals: outcome
]

{ #category : #'tests - ownership' }
NestedTransactionTest >> testConstructionStorageOfTheEnclosingTransactionIsNotCompletedInsideALayer [
	"ADR-019 C.11 inside a layer (ADR-020 B.2: owns_innermost): completion rewrites a header no
	undo entry restores, so inside a layer only construction storage the layer allocated
	completes; the enclosing transaction's is refused with TransactionEffectError there, and
	completes in the enclosing transaction itself."
	| outcome |
	outcome := Transaction atomic: [ | storage refused completedInside built |
		storage := ReferenceFreeLinkFixture basicNew setPayload: #outer next: nil.
		refused := Transaction atomicNested: [
			[ storage complete. #completed ] on: TransactionEffectError do: [ :e | e return: #refused ] ].
		completedInside := storage isCompleted.
		built := Transaction atomicNested: [ ReferenceFreeLinkFixture payload: #layer next: nil ].
		storage complete.
		Array with: refused with: completedInside with: storage isCompleted with: built isCompleted with: built payload ].
	self assert: #(#refused false true true #layer) equals: outcome
]

{ #category : #'tests - witness' }
NestedTransactionTest >> testADiscardedLayersReadsStayItsWitness [
	"ADR-020 B.2 (§16.7.9, §16.7.13, §20.6): the read-set entries a discarded layer made stay the
	transaction's — its failure's witness —, so a write of a location only that layer read, made
	while the transaction holds at #atomicBeforeCommit, fails the commit's validation, and the
	transaction retries once and commits."
	| cell script var answer |
	cell := SharedStorage size: 2 initial: 0.
	script := ScheduleScript named: #layerWitness.
	script checkpoint: #atomicBeforeCommit for: 'witness' occurrence: 1.
	script checkpoint: #witnessWritten.
	script order: #witnessWritten before: #atomicBeforeCommit.
	self runSchedule: script during: [ | holder |
		holder := [
			Processor activeProcess name: 'witness'.
			Transaction atomic: [
				[ Transaction atomicNested: [ cell at: 1. 1 / 0 ] ]
					on: ZeroDivide do: [ :e | cell at: 2 put: (cell at: 2) + 1 ] ].
			cell at: 2 ] future.
		Checkpoint await: #atomicBeforeCommit.
		cell at: 1 put: 9.
		Checkpoint reach: #witnessWritten.
		answer := holder value ].
	self assert: 1 equals: answer.
	self assert: 2 equals: (self arrivalsAt: #nestedEntered).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying)
]

{ #category : #'tests - discard' }
NestedTransactionTest >> testAValueTheLayerAllocatedCrossesItsBoundaryAsACopy [
	"ADR-020 G.4, F.2 (§19.4, §19.11; ADR-019 L.3): a completed value the layer allocated — the
	LargeInteger dividend of its ZeroDivide — is copied out by the export at the layer's boundary,
	as at an attempt's, so the reconstruction the enclosing transaction receives keeps the value
	after the layer's discard and a collection. The export's recipient is the innermost open
	label, the layer's (ADR-020 F.5's first correction, made ahead of WS-X2.1): naming the
	attempt record's id instead left the value neither copied nor refused, and the reconstruction
	referred into the layer's discarded chunks."
	| dividend |
	dividend := Transaction atomic: [
		[ Transaction atomicNested: [ (ZeroDivide dividend: (2 raisedTo: 100)) signal ] ]
			on: ZeroDivide do: [ :e | e return: e dividend ] ].
	RuntimeDiagnostics collectGarbage.
	self assert: (2 raisedTo: 100) equals: dividend
]

{ #category : #'tests - dropping paths' }
NestedTransactionTest >> testAnInternalRetryDropsTheOpenLayers [
	"ADR-020 B.2, G.6, F.5 (ADR-019 B.6): a read inside two open layers that cannot be made
	consistent retries the whole transaction at once: the layers go with the attempt — their
	writes, their allocations, their reservations —, and the next attempt runs the block from its
	start, enters the layers again and commits."
	| cell script var answer |
	cell := SharedStorage size: 1 initial: 0.
	script := ScheduleScript named: #retryDropsLayers.
	script checkpoint: #readInsideTheLayers for: 'retrier' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #readInsideTheLayers.
	self runSchedule: script during: [ | holder |
		holder := [ | owned read |
			Processor activeProcess name: 'retrier'.
			owned := Array with: #entry.
			read := Transaction atomic: [
				owned at: 1 put: #outer.
				Transaction atomicNested: [
					owned at: 1 put: #layer.
					Transaction atomicNested: [
						cell at: 1.
						Checkpoint reach: #readInsideTheLayers.
						cell at: 1 ] ] ].
			(owned at: 1) == #layer ifTrue: [ read ] ifFalse: [ owned at: 1 ] ] future.
		Checkpoint await: #readInsideTheLayers.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWritten.
		answer := holder value ].
	self assert: 1 equals: answer.
	self assert: 2 equals: (self arrivalsAt: #readInsideTheLayers).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 4 equals: (self arrivalsAt: #nestedEntered).
	self assert: 0 equals: (self arrivalsAt: #nestedRolledBack)
]

{ #category : #'tests - dropping paths' }
NestedTransactionTest >> testTheOuterReservationOutlivesTheLayersARetryDropped [
	"ADR-020 F.5 (ADR-019 B.6, L.7): a retry drops open layers with their reservations and takes
	no new reservation for the transaction: the attempt after it aborts with an exhausted export
	(the fault (#duringFailureEncoding, #reporting, #failureEncode)) and its boundary delivers the
	reservation the transaction's entry made, filled without allocating."
	| cell log script |
	self skipWithoutFaultInjection.
	cell := SharedStorage size: 1 initial: 0.
	log := SharedStorage size: 3 initial: nil.
	script := ScheduleScript named: #reservationAfterRetry.
	script checkpoint: #readInsideALayer for: 'reserver' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #readInsideALayer.
	self runSchedule: script during: [ | holder |
		holder := [ | var failure fired |
			Processor activeProcess name: 'reserver'.
			fired := RuntimeFaultInjection failAt: #duringFailureEncoding class: #reporting operation: #failureEncode nth: 1 during: [
				failure := [ Transaction atomic: [
						Transaction atomicNested: [ cell at: 1. Checkpoint reach: #readInsideALayer. cell at: 1 ].
						Error signal: 'after the retry' ] ]
					on: TransactionFailure do: [ :e | e return: e ] ].
			log at: 1 put: fired; at: 2 put: failure reason; at: 3 put: failure tag.
			#reported ] future.
		Checkpoint await: #readInsideALayer.
		cell at: 1 put: 1.
		Checkpoint reach: #cellWritten.
		self assert: #reported equals: holder value ].
	self assert: (log at: 1).
	self assert: #encodingExhaustion equals: (log at: 2).
	self assert: #Error equals: (log at: 3).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: 2 equals: (self arrivalsAt: #nestedEntered)
]

{ #category : #'tests - dropping paths' }
NestedTransactionTest >> testAFatalEndInsideALayerRollsBackBeforeItsOutcomeIsPublished [
	"ADR-020 B.2, F.5 (ADR-019 B.7): a process that ends fatally inside a layer — an allocation the
	heap can never satisfy, outside any lease — is rolled back by its settlement with the layer
	open: the layer's and the transaction's writes to an Array the fork borrows exclusively are
	undone before the fork's minimal VmFault is delivered."
	| region data cells failure |
	region := OwnedRegion create.
	data := region allocateDuring: [ Array new: 1 ].
	cells := region registerRangeOf: data from: 1 length: 1.
	failure := [ TaskScope run: [ :scope |
			scope
				fork: [ Transaction atomic: [
					data at: 1 put: #outer.
					Transaction atomicNested: [ data at: 1 put: #layer. Array new: (1 bitShift: 41) ] ] ]
				under: (BorrowRequest exclusive: cells).
			scope join.
			nil ] ] on: ScopeFailure do: [ :e | e return: e failures first ].
	self assert: failure isMinimal.
	self assert: #vmFault equals: failure reason.
	self assert: (data at: 1) isNil
]
