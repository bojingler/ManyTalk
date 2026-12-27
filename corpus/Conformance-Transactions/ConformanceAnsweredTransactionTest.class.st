"The rows of §34.3 on the answer plan of a transaction (spec §19.12.6, §19.12.7): at its abort boundary
(F-34.3-723, F-34.3-726, F-34.3-727), around a flattened inner atomic: (F-34.3-728, F-34.3-729), and for
an exception that a handler forwards from inside (§18.5; F-34.3-400 to F-34.3-403). governed:by:in: is
Transaction atomic:answering: or atomicNested:answering: in a transaction, whose boundary the plan
governs in the same way. A failure has the offer of the last boundary it crossed (§19.12.11), so a test
that looks at it stands in failureOf:in:, which receives a child's failure in the transaction around.
A plan that does not apply brings no handler back that an exit has ended (§8.3, §18.4; F-34.3-665).

What a plan is made of and selects, and the plans of children, are ConformanceAnswerPlanTest's."
Class {
	#name : #ConformanceAnsweredTransactionTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #fixtures }
ConformanceAnsweredTransactionTest class >> spinInAFlattenedBlock: aCell layered: aBoolean [
	"In a task: a transaction that waits for its cancellation in an inner atomic: with a plan, and there in a
	layer if aBoolean. The cleanup block signals. The plan names a restart of the cleanup block, #inside, and
	one from before the cancellation, #around."
	| body |
	body := [
		[ self note: #spinning. self spinUntilCancelled ] ensure: [
			[ ZeroDivide signal ] withRestart: #inside offering: #() do: [ self note: #inside ].
			self note: #cleanupEnded ] ].
	Transaction atomic: [
		aCell at: 1 put: #tentative.
		Transaction
			atomic: [
				[ aBoolean ifTrue: [ Transaction atomicNested: body ] ifFalse: [ body value ] ]
					withRestart: #around offering: #() do: [ self note: #around ] ]
			answering: (AnswerPlan on: ZeroDivide choose: #inside with: #() times: 9)
				, (AnswerPlan on: ZeroDivide choose: #around with: #() times: 9) ].
	self note: #returned
]

{ #category : #fixtures }
ConformanceAnsweredTransactionTest class >> spinUnderAHandler: aCell answered: aBoolean [
	"In a task: a transaction that waits for its cancellation in an inner atomic: whose plan has no
	applicable entry. The cleanup block signals. Around the block lie a handler from before the
	cancellation and another inner atomic:, whose plan names the cleanup block's restart if aBoolean."
	Transaction atomic: [
		aCell at: 1 put: #tentative.
		Transaction
			atomic: [
				[ Transaction
					atomic: [
						[ self note: #spinning. self spinUntilCancelled ] ensure: [
							[ ZeroDivide signal ] withRestart: #inside offering: #() do: [ self note: #inside ].
							self note: #cleanupEnded ] ]
					answering: (AnswerPlan on: ZeroDivide choose: #other with: #()) ]
						on: ZeroDivide
						do: [ :e | self note: #scopeHandler. #handled ] ]
			answering: (AnswerPlan on: ZeroDivide choose: (aBoolean ifTrue: [ #inside ] ifFalse: [ #other ]) with: #()) ].
	self note: #returned
]

{ #category : #fixtures }
ConformanceAnsweredTransactionTest >> governed: aBlock by: aPlan in: aSymbol [
	^ self around: [ self enter: aBlock by: aPlan in: aSymbol ] in: aSymbol
]

{ #category : #fixtures }
ConformanceAnsweredTransactionTest >> around: aBlock in: aSymbol [
	"Evaluate aBlock where one whose boundary is aSymbol's can be entered: a child in a transaction."
	^ aSymbol == #child ifTrue: [ Transaction atomic: aBlock ] ifFalse: [ aBlock value ]
]

{ #category : #fixtures }
ConformanceAnsweredTransactionTest >> enter: aBlock by: aPlan in: aSymbol [
	"Evaluate aBlock as a transaction or as a closed child, under aPlan unless that is nil."
	aSymbol == #child ifTrue: [
		^ aPlan isNil
			ifTrue: [ Transaction atomicNested: aBlock ]
			ifFalse: [ Transaction atomicNested: aBlock answering: aPlan ] ].
	^ aPlan isNil
		ifTrue: [ Transaction atomic: aBlock ]
		ifFalse: [ Transaction atomic: aBlock answering: aPlan ]
]

{ #category : #fixtures }
ConformanceAnsweredTransactionTest >> failureOf: aBlock in: aSymbol [
	"The exception that a handler receives from aBlock, which enters a boundary of aSymbol's; #none when
	none does."
	^ self around: [ [ aBlock value. #none ] on: Exception do: [ :e | e return: e ] ] in: aSymbol
]

{ #category : #fixtures }
ConformanceAnsweredTransactionTest >> planSkipping: aClass [
	^ AnswerPlan on: aClass choose: #skip with: #()
]

{ #category : #'tests - the boundary' }
ConformanceAnsweredTransactionTest >> testAnInScopeRestartLetsTheTransactionCommit [
	<conforms: 'F-34.3-726'>
	"§19.12.7: 'If an entry applies, the restart bound to its name is invoked at the signal point.
	Propagation ends, the transaction continues, and nothing is aborted.' No handler outside is asked, and
	what ran before the signal and in the restart's block is published."
	#(#transaction #child) do: [ :way | | pair shared answer |
		pair := self pair.
		shared := SharedStorage size: 1 initial: #entry.
		answer := [ self
				governed: [ | given |
					pair left: #before.
					given := [ [ ZeroDivide signal ] ensure: [ self class note: #unwound ] ]
						withRestart: #use
						offering: { #replacement -> #completedValue }
						do: [ :value |
							shared at: 1 put: value.
							{ value. Transaction isActive } ].
					pair right: #after.
					given ]
				by: (AnswerPlan on: ZeroDivide choose: #use with: { 1 -> 2 })
				in: way ]
			on: Exception
			do: [ :e | self class note: #asked. e return: #handled ].
		self assert: { 1 -> 2. true } equals: answer.
		self assert: { #before. #after. 1 -> 2 } equals: { pair left. pair right. shared at: 1 } ].
	self assert: 2 equals: (self arrivalsAt: #unwound).
	self assert: 0 equals: (self arrivalsAt: #asked).
	"§18.2: 'An answer plan governing the boundary is consulted after step 1 and before step 2.'"
	self assert: 2 equals: (self arrivalsAt: #atomicAbortIntercepted).
	self assert: 0 equals: (self arrivalsAt: #atomicRolledBack).
	self assert: 0 equals: (self arrivalsAt: #nestedRolledBack)
]

{ #category : #'tests - the boundary' }
ConformanceAnsweredTransactionTest >> testAPlanFindsARestartThatTheDescriptionLeavesOut [
	"§19.12.3, §19.12.6, §19.12.7: as for a child's plan, at both boundaries and around a flattened block.
	The transaction goes on and commits. The search ends at the edge of the block that the plan governs:
	#around, beyond the 40 restarts inside, was established directly outside that block, for a child and a
	flattened block in the transaction around them, and is not on offer."
	#(#transaction #child #flattened) do: [ :way | | enter cell |
		cell := SharedStorage size: 1 initial: nil.
		enter := [ :aName | | plan body block |
			plan := AnswerPlan on: ZeroDivide choose: aName with: #().
			body := [ | chosen |
				chosen := ConformanceAnswerPlanTest beneath: 40 evaluate: [ ZeroDivide signal ].
				cell at: 1 put: chosen.
				chosen ].
			block := [ [ self enter: body by: plan in: way ]
				withRestart: #around offering: #() do: [ #around ] ].
			way == #transaction ifTrue: [ block value ] ifFalse: [ Transaction atomic: block ] ].
		self assert: #r1 equals: (enter value: #r1).
		self assert: #r1 equals: (cell at: 1).
		cell at: 1 put: #untouched.
		self
			assert: #left
			equals: ([ enter value: #around ] on: ZeroDivide do: [ :e | e return: #left ]).
		self assert: #untouched equals: (cell at: 1) ]
]

{ #category : #'tests - the boundary' }
ConformanceAnsweredTransactionTest >> testAPlanWithoutAnApplicableEntryChangesNothing [
	<conforms: 'F-34.3-727'>
	"§19.12.7: 'Otherwise the crossing proceeds under §18.2, and the reconstructed failure retains the
	lapsed offer.' Under a plan for another class, for a name that is not on offer and for a restart that
	is only local, everything is as without a plan."
	| crossing |
	crossing := [ :plan :way | | pair body failure |
		pair := self pair.
		body := [
			[ pair left: #tentative.
				[ [ InvalidArgument new signal: 'the reason' ] ensure: [ self class note: #cleanup ] ]
					withRestart: #skip offering: #() do: [ self class note: #blockRan ] ]
						withRestart: #local do: [ self class note: #blockRan ] ].
		failure := self failureOf: [ self enter: body by: plan in: way ] in: way.
		{ failure class.
			failure messageText.
			(failure lapsedOffer restarts collect: [ :each | each name ]) asArray.
			failure lapsedOffer disposition.
			pair left } ].
	#(#transaction #child) do: [ :way | | plain |
		plain := crossing value: nil value: way.
		self assert: { InvalidArgument. 'the reason'. { #skip }. #unanswered. #entry } equals: plain.
		{ self planSkipping: KeyNotFound.
			AnswerPlan on: InvalidArgument choose: #other with: #().
			AnswerPlan on: InvalidArgument choose: #local with: #().
			AnswerPlan on: InvalidArgument choose: #skip with: { 1 } } do: [ :plan |
				self assert: plain equals: (crossing value: plan value: way) ] ].
	self assert: 10 equals: (self arrivalsAt: #cleanup).
	self assert: 0 equals: (self arrivalsAt: #blockRan)
]

{ #category : #tasks }
ConformanceAnsweredTransactionTest class >> skipOnceReading: aCell named: aString [
	"A transaction whose plan answers one signal, between what it reads of aCell and what it writes there."
	Processor activeProcess name: aString.
	^ Transaction
		atomic: [ | read answer |
			read := aCell at: 1.
			answer := [ ZeroDivide signal ] withRestart: #skip offering: #() do: [
				self note: #applied723.
				#skipped ].
			self note: #conflictPoint723.
			aCell at: 1 put: read -> answer ]
		answering: (AnswerPlan on: ZeroDivide choose: #skip with: #())
]

{ #category : #'tests - the boundary' }
ConformanceAnsweredTransactionTest >> testARetryRestoresTheCount [
	<conforms: 'F-34.3-723'>
	"§19.12.6: 'Rollback or retry of the evaluation restores the count'. The first attempt has used the one
	application when another process writes what it read. The second attempt has it again: without it the
	signal would leave the transaction."
	| cell script |
	cell := SharedStorage size: 1 initial: #first.
	script := ScheduleScript named: #retry723.
	script checkpoint: #conflictPoint723 for: 'attempt723' occurrence: 1.
	script checkpoint: #conflictWritten723.
	script order: #conflictWritten723 before: #conflictPoint723.
	self runSchedule: script during: [ | task |
		task := Task execute: [ ConformanceAnsweredTransactionTest skipOnceReading: cell named: 'attempt723' ].
		Checkpoint await: #conflictPoint723.
		cell at: 1 put: #second.
		Checkpoint reach: #conflictWritten723.
		self assert: #second -> #skipped equals: task value ].
	self assert: #second -> #skipped equals: (cell at: 1).
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: 2 equals: (self arrivalsAt: #applied723)
]

{ #category : #'tests - the boundary' }
ConformanceAnsweredTransactionTest >> testAPlanInTheCleanupOfAnAbortiveExit [
	"§19.12.7: 'A signal that a cleanup block raises during an abortive exit of the scope is offered only
	the restarts established within that cleanup block (§18.4). An entry that applies continues the
	cleanup block, and the exit continues when the cleanup block completes. The scope is discarded all
	the same.' Where none applies, the cleanup's failure takes the place of the first."
	#(#inside #outside) with: { KeyNotFound. ZeroDivide } do: [ :name :delivered | | pair failure |
		pair := self pair.
		failure := [ Transaction
				atomic: [
					pair left: #tentative.
					[ [ KeyNotFound signal ] ensure: [
						[ ZeroDivide signal ] withRestart: #inside offering: #() do: [ self class note: #inside ].
						self class note: #cleanupEnded ] ]
							withRestart: #outside offering: #() do: [ self class note: #outside ] ]
				answering: (AnswerPlan on: ZeroDivide choose: name with: #()).
			nil ]
				on: Error
				do: [ :e | e return: e ].
		self assert: delivered equals: failure class.
		self assert: #entry equals: pair left ].
	self assert: 1 equals: (self arrivalsAt: #inside).
	self assert: 1 equals: (self arrivalsAt: #cleanupEnded).
	self assert: 0 equals: (self arrivalsAt: #outside)
]

{ #category : #'tests - a flattened block' }
ConformanceAnsweredTransactionTest >> testThePlanOfAFlattenedBlock [
	<conforms: 'F-34.3-728'>
	"§19.12.6: the plan of an inner atomic: 'is consulted when a signal leaves the block with no accepting
	handler inside it, before handler search continues in the enclosing transaction, and its entries apply
	as in-scope choices of that transaction.' The enclosing one has a handler, which is not asked, and
	a plan of its own, which chooses otherwise."
	| pair answer |
	pair := self pair.
	answer := Transaction
		atomic: [ | inner |
			pair left: #outer.
			inner := [ Transaction
					atomic: [
						[ [ ZeroDivide signal ] on: KeyNotFound do: [ :e | self class note: #asked ] ]
							withRestart: #skip offering: #() do: [
								pair right: #inner.
								#skipped ] ]
					answering: (self planSkipping: ZeroDivide) ]
				on: ZeroDivide
				do: [ :e | self class note: #asked. e return: #handled ].
			{ inner. Transaction isActive. pair left } ]
		answering: (AnswerPlan on: ZeroDivide choose: #other with: #()).
	self assert: { #skipped. true. #outer } equals: answer.
	self assert: { #outer. #inner } equals: { pair left. pair right }.
	self assert: 0 equals: (self arrivalsAt: #asked).
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: 0 equals: (self arrivalsAt: #atomicAbortIntercepted).
	self assert: 0 equals: (self arrivalsAt: #atomicRolledBack)
]

{ #category : #'tests - a flattened block' }
ConformanceAnsweredTransactionTest >> testAFlattenedBlockWithoutAnApplicableEntry [
	<conforms: 'F-34.3-729'>
	"§19.12.4: 'Without an applicable entry nothing lapses and no failure description is built. Handler
	search continues in the enclosing transaction with the signal unchanged, including its identity and
	resumability'. If nobody there accepts it either, the offer is the enclosing transaction's, with the
	restarts of both."
	| pair signalled failure |
	pair := self pair.
	signalled := ConformanceResumableSignal new.
	self
		assert: { 7. true. true. true }
		equals: (Transaction atomic: [ | seen given |
			seen := OrderedCollection new.
			given := [ Transaction
					atomic: [
						pair left: #tentative.
						[ signalled signal ] withRestart: #skip offering: #() do: [ #skipped ] ]
					answering: (self planSkipping: InvalidArgument) ]
				on: ConformanceResumableSignal
				do: [ :e |
					seen add: e == signalled; add: e lapsedOffer isNil; add: e isResumable.
					e resume: 7 ].
			{ given } , seen asArray ]).
	self assert: #tentative equals: pair left.
	failure := [ Transaction atomic: [
			[ Transaction
				atomic: [ [ InvalidArgument signal ] withRestart: #inner offering: #() do: [ #inner ] ]
				answering: (self planSkipping: InvalidArgument) ]
					withRestart: #outer offering: #() do: [ #outer ] ] ]
		on: InvalidArgument
		do: [ :e | e return: e ].
	self
		assert: #(#inner #outer) asArray
		equals: (failure lapsedOffer restarts collect: [ :each | each name ])
]

{ #category : #'tests - a flattened block' }
ConformanceAnsweredTransactionTest >> testAWarningOfAFlattenedBlockRunsItsDefaultAction [
	"§19.12.4: 'A Warning or Notification whose default action continues execution reaches no offer point
	(§18.1).' The plan of a flattened block is not asked for it, as that of a boundary is not. A handler
	that forwards one from inside makes it cross, and there the plan is asked; so does one in a layer,
	which the forwarding aborts."
	| plan answer |
	plan := AnswerPlan onEveryExceptionChoose: #skip with: #() times: 9.
	answer := Transaction
		atomic: [
			{ [ Warning signal: 'inner'. #wentOn ] withRestart: #skip offering: #() do: [ #skipped ].
				Transaction
					atomic: [ [ Warning signal: 'inner'. #wentOn ] withRestart: #skip offering: #() do: [ #skipped ] ]
					answering: plan.
				Transaction
					atomic: [
						[ [ Warning signal: 'inner'. #wentOn ] on: Warning do: [ :e | e pass ] ]
							withRestart: #skip offering: #() do: [ #skipped ] ]
					answering: plan.
				Transaction
					atomic: [
						[ Transaction atomicNested: [
							[ Warning signal: 'inner'. #wentOn ] on: Warning do: [ :e | e pass ] ] ]
								withRestart: #skip offering: #() do: [ #skipped ] ]
					answering: plan } ]
		answering: plan.
	self assert: #(#wentOn #wentOn #skipped #skipped) asArray equals: answer
]

{ #category : #'tests - a flattened block' }
ConformanceAnsweredTransactionTest >> testThePlanOfAFlattenedBlockInACancellationsCleanup [
	"§19.12.6, §8.3, §8.4: the plan of an inner atomic: answers a signal of a cleanup block that a
	cancellation runs there. The block goes on, and the cancellation discards the transaction all the same.
	Where the boundary of a layer lies between, the failure crosses it first (§18.2): the plan does not
	reach into the layer, and outside it nothing is on offer, as the cancellation has ended #around."
	| cell cancelled |
	cell := SharedStorage size: 1 initial: #entry.
	cancelled := [ :layered | | task |
		task := Task execute: [
			ConformanceAnsweredTransactionTest spinInAFlattenedBlock: cell layered: layered ].
		self waitForArrivals: (layered ifTrue: [ 2 ] ifFalse: [ 1 ]) at: #spinning.
		task cancel.
		task observation awaitOutcome ].
	self assert: (cancelled value: false) isCancelled.
	self assert: 1 equals: (self arrivalsAt: #inside).
	self assert: 1 equals: (self arrivalsAt: #cleanupEnded).
	self assert: 0 equals: (self arrivalsAt: #nestedRolledBack).
	self assert: #ZeroDivide equals: (cancelled value: true) failureDescription className.
	self assert: 1 equals: (self arrivalsAt: #inside).
	self assert: 1 equals: (self arrivalsAt: #cleanupEnded).
	self assert: 1 equals: (self arrivalsAt: #nestedRolledBack).
	self assert: #entry equals: (cell at: 1).
	self assert: 0 equals: (self arrivalsAt: #around).
	self assert: 0 equals: (self arrivalsAt: #returned)
]

{ #category : #'tests - a flattened block' }
ConformanceAnsweredTransactionTest >> testAPlanThatDoesNotApplyLetsNoTransactionCommit [
	<conforms: 'F-34.3-665'>
	"§18.4: the handlers of a scope end as its abortive exit begins. A cleanup block's signal reaches none
	of them, whether or not the plan of an inner atomic: around that block has been asked before (§19.12.4:
	without an applicable entry 'handler search continues in the enclosing transaction'). The signal
	crosses the boundary in the first failure's place, and nothing is published."
	| outcome |
	outcome := [ :plan :way | | shared caught |
		shared := SharedStorage size: 1 initial: #entry.
		caught := [ self
				run: [
					shared at: 1 put: #tentative.
					[ self
						enter: [
							[ Error signal: 'the first' ]
								ensure: [ ConformanceCleanupFailure signal: 'the cleanup' ] ]
						by: plan
						in: #transaction ]
							on: Error
							do: [ :e |
								self class note: #scopeHandler.
								e messageText = 'the first' ifTrue: [ e pass ].
								#handled ] ]
				in: way ]
			on: Error
			do: [ :e | e return: { e class. e messageText } ].
		{ caught. shared at: 1 } ].
	#(#transaction #child) do: [ :way |
		{ nil.
			self planSkipping: KeyNotFound.
			AnswerPlan onEveryExceptionChoose: #other with: #() } do: [ :plan |
				self
					assert: { { ConformanceCleanupFailure. 'the cleanup' }. #entry }
					equals: (outcome value: plan value: way) ] ].
	self assert: 6 equals: (self arrivalsAt: #scopeHandler)
]

{ #category : #'tests - a flattened block' }
ConformanceAnsweredTransactionTest >> testAPlanBeyondAnEndedHandlerAnswersACleanupsSignal [
	"§18.4, §19.12.7: a handler of the scope lies between two inner atomic: blocks. The plan of the inner one
	does not apply to a cleanup block's signal, that of the outer one does: the handler, which has ended, is
	not asked, the cleanup block goes on, and the exit with the first failure."
	| shared caught |
	shared := SharedStorage size: 1 initial: #entry.
	caught := [ Transaction atomic: [
			shared at: 1 put: #tentative.
			Transaction
				atomic: [
					[ Transaction
						atomic: [
							[ Error signal: 'the first' ] ensure: [
								[ ZeroDivide signal ]
									withRestart: #inside offering: #() do: [ self class note: #inside ].
								self class note: #cleanupEnded ] ]
						answering: (AnswerPlan on: ZeroDivide choose: #other with: #()) ]
							on: ZeroDivide
							do: [ :e | self class note: #scopeHandler. #handled ] ]
				answering: (AnswerPlan on: ZeroDivide choose: #inside with: #()) ] ]
		on: Error
		do: [ :e | e return: e messageText ].
	self assert: 'the first' equals: caught.
	self assert: #entry equals: (shared at: 1).
	self assert: 0 equals: (self arrivalsAt: #scopeHandler).
	self assert: 1 equals: (self arrivalsAt: #inside).
	self assert: 1 equals: (self arrivalsAt: #cleanupEnded)
]

{ #category : #'tests - a flattened block' }
ConformanceAnsweredTransactionTest >> testASecondExitWithinTheCleanupUnderPlans [
	"§18.4: the cleanup block of a transaction's exit enters a closed child, whose own exit begins with a second
	failure and runs a cleanup block that signals as well. Around each cleanup block lies an inner atomic:
	whose plan does not apply. The child's handler has ended with the child's exit, the transaction's with
	that of the transaction; the one that the first cleanup block established is live. Where it takes the
	exception, the first failure goes on; without it the last one leaves."
	| none caught |
	none := AnswerPlan onEveryExceptionChoose: #other with: #() times: 9.
	caught := [ :handled | | shared child |
		shared := SharedStorage size: 1 initial: #entry.
		child := [ Transaction atomicNested: [
				[ Transaction
					atomic: [ [ Error signal: 'the second' ] ensure: [ Error signal: 'the last' ] ]
					answering: none ]
						on: Error
						do: [ :e |
							self class note: 'child: ' , e messageText.
							e messageText = 'the second' ifTrue: [ e pass ].
							#handled ] ] ].
		{ [ Transaction atomic: [
				shared at: 1 put: #tentative.
				[ Transaction
					atomic: [
						[ Error signal: 'the first' ] ensure: [
							handled
								ifTrue: [ child on: Error do: [ :e | self class note: 'cleanup: ' , e messageText ] ]
								ifFalse: [ child value ].
							self class note: #cleanupEnded ] ]
					answering: none ]
						on: Error
						do: [ :e |
							self class note: 'scope: ' , e messageText.
							e messageText = 'the first' ifTrue: [ e pass ].
							#handled ] ] ]
			on: Error
			do: [ :e | e return: e messageText ].
			shared at: 1 } ].
	self assert: { 'the first'. #entry } equals: (caught value: true).
	self assert: 1 equals: (self arrivalsAt: #'cleanup: the last').
	self assert: 1 equals: (self arrivalsAt: #cleanupEnded).
	self assert: { 'the last'. #entry } equals: (caught value: false).
	self assert: 1 equals: (self arrivalsAt: #cleanupEnded).
	self assert: 2 equals: (self arrivalsAt: #'scope: the first').
	self assert: 2 equals: (self arrivalsAt: #'child: the second').
	self assert: 0 equals: (self arrivalsAt: #'scope: the last').
	self assert: 0 equals: (self arrivalsAt: #'child: the last')
]

{ #category : #'tests - a flattened block' }
ConformanceAnsweredTransactionTest >> testNoPlanBringsAHandlerBackInACancellationsCleanup [
	"§8.3: the handlers of a process end as its cancellation transfer begins. The signal of a cleanup block that
	the cancellation runs leaves an inner atomic: whose plan does not apply, and the handler around that is
	not asked. Beyond it lies the plan of another. Where that applies, the cleanup block goes on and the
	process ends as cancelled; otherwise the failure takes the outcome's place (§8.5)."
	| cell outcome |
	cell := SharedStorage size: 1 initial: #entry.
	outcome := [ :answered :spinning | | task |
		task := Task execute: [
			ConformanceAnsweredTransactionTest spinUnderAHandler: cell answered: answered ].
		self waitForArrivals: spinning at: #spinning.
		task cancel.
		task observation awaitOutcome ].
	self assert: (outcome value: true value: 1) isCancelled.
	self assert: 1 equals: (self arrivalsAt: #inside).
	self assert: 1 equals: (self arrivalsAt: #cleanupEnded).
	self assert: #ZeroDivide equals: (outcome value: false value: 2) failureDescription className.
	self assert: 1 equals: (self arrivalsAt: #inside).
	self assert: 1 equals: (self arrivalsAt: #cleanupEnded).
	self assert: 0 equals: (self arrivalsAt: #scopeHandler).
	self assert: 0 equals: (self arrivalsAt: #returned).
	self assert: #entry equals: (cell at: 1)
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testOuterHasTheAnsweredValue [
	<conforms: 'F-34.3-400'>
	"§18.5, 'The offer point of a forwarded exception': outer signals a resumable exception again, inside
	the transaction, and the plan resumes that signal: 'the outer expression having the answered value, the
	handler continuing inside the transaction, and the transaction committing with its writes published'."
	#(#transaction #child) do: [ :way | | pair answer |
		pair := self pair.
		answer := [ ConformanceResumableSignal signal. #late ]
			on: ConformanceResumableSignal
			do: [ :e |
				e return: (self
					governed: [ | given |
						pair left: #before.
						given := e outer.
						pair right: given.
						{ given. Transaction isActive } ]
					by: (AnswerPlan on: ConformanceResumableSignal choose: #resume with: { 5 })
					in: way) ].
		self assert: { 5. true } equals: answer.
		self assert: { #before. 5 } equals: { pair left. pair right } ].
	self assert: 0 equals: (self arrivalsAt: #atomicRolledBack)
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testARestartAroundOuterIsChosen [
	<conforms: 'F-34.3-401'>
	"§18.5: 'Offered are the restarts visible to the outer signal'; the one that the handler has
	established inside the transaction is in scope, and the transaction goes on."
	#(#transaction #child) do: [ :way | | pair answer |
		pair := self pair.
		answer := [ ConformanceResumableSignal signal. #late ]
			on: ConformanceResumableSignal
			do: [ :e |
				e return: (self
					governed: [ | given |
						given := [ e outer. self class note: #outerReturned ]
							withRestart: #use
							offering: { #value -> #completedValue }
							do: [ :value | pair left: value. { value. Transaction isActive } ].
						pair right: #after.
						given ]
					by: (AnswerPlan on: ConformanceResumableSignal choose: #use with: { 5 })
					in: way) ].
		self assert: { 5. true } equals: answer.
		self assert: { 5. #after } equals: { pair left. pair right } ].
	self assert: 0 equals: (self arrivalsAt: #outerReturned).
	self assert: 0 equals: (self arrivalsAt: #atomicRolledBack)
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testASignalFromOutsideHasNoOfferInside [
	<conforms: 'F-34.3-402'>
	"§19.12.4: 'A signal that was raised outside the block, and that a handler forwards after it has
	entered the block, has none there'. pass forwards that signal, and so does outer of an exception
	which is not resumable; the restart around the expression is no matter of theirs."
	{ #pass -> ConformanceResumableSignal. #pass -> Error. #outer -> Error } do: [ :row |
		#(#transaction #child) do: [ :way | | pair failure |
			pair := self pair.
			failure := self
				failureOf: [
					[ row value signal ]
						on: row value
						do: [ :e |
							self
								enter: [
									pair left: #tentative.
									[ self forward: e with: row key. self class note: #returned ]
										withRestart: #skip offering: #() do: [ self class note: #blockRan ] ]
								by: (AnswerPlan onEveryExceptionChoose: #skip with: #())
								in: way ] ]
				in: way.
			self assert: failure class == row value.
			self assert: failure lapsedOffer isNil.
			self assert: #entry equals: pair left ] ].
	self assert: 0 equals: (self arrivalsAt: #blockRan).
	self assert: 0 equals: (self arrivalsAt: #returned)
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testOuterWithoutAnApplicableEntry [
	<conforms: 'F-34.3-403'>
	"§18.5: without an entry that applies, 'the transaction discarded, outer not returning, and the
	reconstruction carrying that restart in a lapsed offer'."
	#(#transaction #child) do: [ :way | | pair failure offer |
		pair := self pair.
		failure := self
			failureOf: [
				[ ConformanceResumableSignal signal ]
					on: ConformanceResumableSignal
					do: [ :e |
						self
							enter: [
								pair left: #tentative.
								[ e outer. self class note: #outerReturned ]
									withRestart: #skip offering: #() do: [ self class note: #blockRan ] ]
							by: (self planSkipping: ZeroDivide)
							in: way ] ]
			in: way.
		self assert: failure class == ConformanceResumableSignal.
		offer := failure lapsedOffer.
		self assert: (offer includes: #skip).
		self assert: #unanswered equals: offer disposition.
		self assert: #entry equals: pair left ].
	self assert: 0 equals: (self arrivalsAt: #outerReturned).
	self assert: 0 equals: (self arrivalsAt: #blockRan)
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testOuterInAFlattenedBlock [
	"§19.12.4, 'Forwarded exceptions': for outer the offer point 'Arises where the outer expression lies in
	the block, wherever the forwarding handler was established', though the search goes on below that
	handler. pass signals nothing in the block. An outer that has first left a layer in the block, which
	is discarded, is still a signal of the block."
	| plan answer pair |
	plan := AnswerPlan on: ConformanceResumableSignal choose: #skip with: #().
	answer := [ :aBlock |
		Transaction atomic: [
			[ [ ConformanceResumableSignal signal. #late ]
				on: ConformanceResumableSignal
				do: [ :e |
					e return: (Transaction
						atomic: [
							[ aBlock value: e ] withRestart: #skip offering: #() do: [ #skipped ] ]
						answering: plan) ] ]
							on: ConformanceResumableSignal
							do: [ :e | e return: #enclosing ] ] ].
	self assert: #skipped equals: (answer value: [ :e | e outer ]).
	self assert: #enclosing equals: (answer value: [ :e | e pass ]).
	pair := self pair.
	self
		assert: #skipped
		equals: (answer value: [ :e |
			Transaction atomicNested: [
				pair left: #tentative.
				e outer ] ]).
	self assert: #entry equals: pair left
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testAnExceptionPassedOutOfAChildInAFlattenedBlock [
	<conforms: 'F-34.3-830'>
	"The reconstruction that leaves a child is a signal at the entry of the child, in the blocks around it
	(§18.5, 'After a crossing'). After outer the plan of each block between the child and the forwarding
	handler is asked; after pass that of a block in which the exception was signalled, and no other: for one
	that the handler has entered 'Forwarding raises none' (§19.12.4). An outer that pass stands in for, the
	exception not being resumable, is as pass."
	| forward skip |
	skip := [ :aSymbol | AnswerPlan onEveryExceptionChoose: aSymbol with: #() ].
	forward := [ :class :how :raisedIn :entered |
		Transaction atomic: [
			[ [ Transaction atomic: [ class signal. #late ] answering: (skip value: raisedIn) ]
				on: class
				do: [ :e |
					e return: (Transaction
						atomic: [
							[ [ Transaction atomicNested: [ self forward: e with: how ] ]
								withRestart: #near offering: #() do: [ #entered ] ]
									withRestart: #far offering: #() do: [ #raised ] ]
						answering: (skip value: entered)) ] ]
							on: class
							do: [ :e | e return: #enclosing ] ] ].
	{ ConformanceResumableSignal -> #outer. ConformanceResumableSignal -> #pass. Error -> #outer. Error -> #pass }
		do: [ :row | | byEntered |
			byEntered := row key == ConformanceResumableSignal and: [ row value == #outer ].
			#(#(#none #none) #(#far #none) #(#none #near) #(#far #near))
				with: { #enclosing. #raised. byEntered ifTrue: [ #entered ] ifFalse: [ #enclosing ].
					byEntered ifTrue: [ #entered ] ifFalse: [ #raised ] }
				do: [ :plans :expected |
					self
						assert: expected
						equals: (forward
							value: row key
							value: row value
							value: (plans at: 1)
							value: (plans at: 2)) ] ]
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testAnExceptionPassedOutOfTwoChildrenInAFlattenedBlock [
	"§18.5: at the entry of the outer child the plan of the block around both finds the restart around that
	child, and none in it, 'which ended with the scope'. The outer child is discarded before the plan is
	asked."
	#(#outer #pass) do: [ :how |
		#(#around #between) with: #(#answered #enclosing) do: [ :place :expected | | pair answer |
			pair := self pair.
			answer := Transaction atomic: [
				[ [ Transaction
					atomic: [ ConformanceResumableSignal signal. #late ]
					answering: (AnswerPlan onEveryExceptionChoose: place with: #()) ]
						on: ConformanceResumableSignal
						do: [ :e |
							e return: ([ Transaction atomicNested: [
								pair left: #tentative.
								[ Transaction atomicNested: [ self forward: e with: how ] ]
									withRestart: #between offering: #() do: [ #kept ] ] ]
								withRestart: #around offering: #() do: [ #answered ]) ] ]
						on: ConformanceResumableSignal
						do: [ :e | e return: #enclosing ] ].
			self assert: expected equals: answer.
			self assert: #entry equals: pair left ] ]
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testAnExceptionPassedOutOfAChildInAGovernedChild [
	<conforms: 'F-34.3-830'>
	"§19.12.4: a closed child that the forwarding handler has entered has no offer point after pass, out of a
	child in it either: its plan is not asked, 'The reconstructed failure carries no offer of the scope'
	(§18.5). After outer the plan is asked, and one that does not apply leaves a lapsed offer."
	| forward |
	forward := [ :how :aPlan |
		Transaction atomic: [
			[ [ ConformanceResumableSignal signal. #late ]
				on: ConformanceResumableSignal
				do: [ :e |
					e return: (Transaction
						atomicNested: [
							[ Transaction atomicNested: [ self forward: e with: how ] ]
								withRestart: #skip offering: #() do: [ #skipped ] ]
						answering: aPlan) ] ]
							on: ConformanceResumableSignal
							do: [ :e | e return: e lapsedOffer ] ] ].
	self assert: #skipped equals: (forward value: #outer value: (self planSkipping: ConformanceResumableSignal)).
	self assert: (forward value: #pass value: (self planSkipping: ConformanceResumableSignal)) isNil.
	self assert: ((forward value: #outer value: (self planSkipping: ZeroDivide)) includes: #skip).
	self assert: (forward value: #pass value: (self planSkipping: ZeroDivide)) isNil
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testAnExceptionPassedFromChildToChildUnderThreePlans [
	"§19.12.4: an exception signalled in a child with a plan, handled in the transaction around it and passed
	out of another child with a plan, straight or out of a child in that one, is by then a signal of the
	transaction alone. Its plan is asked, once: the one application of its entry answers the first of two.
	The plan of the first child was asked for the first signal, that of the second is not asked. outer is
	pass here: what has left a child cannot be resumed. signal raises a signal in the second child."
	| names plan attempt forward |
	names := #(#inChild #inTransaction) asArray.
	plan := (AnswerPlan on: ConformanceResumableSignal choose: names first with: #())
		, (AnswerPlan on: ConformanceResumableSignal choose: names last with: #()).
	attempt := [ :how :straight |
		[ Transaction atomicNested: [ ConformanceResumableSignal signal. #late ] answering: plan ]
			on: ConformanceResumableSignal
			do: [ :e | | leave |
				leave := [ self forward: e with: how ].
				e return: ([ Transaction
					atomicNested: [
						[ straight ifTrue: leave ifFalse: [ Transaction atomicNested: leave ] ]
							withRestart: names first offering: #() do: [ #byChild ] ]
					answering: plan ]
						withRestart: names last offering: #() do: [ #byTransaction ]) ] ].
	forward := [ :how :straight :times |
		[ Transaction
			atomic: [ | var last |
				times timesRepeat: [ last := attempt value: how value: straight ].
				last ]
			answering: plan ]
				on: ConformanceResumableSignal
				do: [ :e | e return: #left ] ].
	#(true false) do: [ :straight |
		#(#pass #outer) do: [ :how |
			self assert: #byTransaction equals: (forward value: how value: straight value: 1).
			self assert: #left equals: (forward value: how value: straight value: 2) ].
		self assert: #byChild equals: (forward value: #signal value: straight value: 2) ]
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testAnExceptionPassedOnByTwoHandlersInAFlattenedBlock [
	"§19.12.4: 'Forwarding raises none', by one handler or by two. The inner handler hands the exception out
	of one child, the outer one hands on what it receives, out of another. The plan of the block around both
	children is asked if the exception was signalled in the block, or if one of the two has raised a signal
	there: outer, while the exception can be resumed, or signal."
	| forward |
	forward := [ :within :first :second | | body |
		body := [ :aBlock |
			Transaction
				atomic: [ Transaction atomicNested: aBlock ]
				answering: (self planSkipping: ConformanceResumableSignal) ].
		Transaction atomic: [
			[ [ | hand |
				hand := [ :e | self forward: e with: first ].
				within
					ifTrue: [ body value: [ [ ConformanceResumableSignal signal. #late ] on: ConformanceResumableSignal do: hand ] ]
					ifFalse: [
						[ ConformanceResumableSignal signal. #late ]
							on: ConformanceResumableSignal
							do: [ :e | body value: [ hand value: e ] ] ] ]
								on: ConformanceResumableSignal
								do: [ :e |
									[ Transaction atomicNested: [ self forward: e with: second ] ]
										withRestart: #skip offering: #() do: [ #skipped ] ] ]
											on: ConformanceResumableSignal
											do: [ :e | e return: #enclosing ] ] ].
	#(#(#pass #pass #enclosing) #(#pass #outer #enclosing) #(#pass #signal #skipped)
		#(#outer #pass #skipped) #(#outer #outer #skipped) #(#signal #pass #skipped))
		do: [ :row |
			self assert: (row at: 3) equals: (forward value: false value: (row at: 1) value: (row at: 2)).
			self assert: #skipped equals: (forward value: true value: (row at: 1) value: (row at: 2)) ]
]

{ #category : #'tests - forwarding' }
ConformanceAnsweredTransactionTest >> testAWarningThatItsDefaultActionPassesOutOfAGovernedChild [
	"§19.12.4: the handler, which has entered the child, signals its warning again there. That signal is
	raised in the child and finds no handler there; its default action passes it. The plan of the child is
	asked, and if it does not apply, the failure carries the offer. The first signal was raised outside the
	child: when the handler passes that one, neither."
	| leave |
	leave := [ :how :aPlan |
		Transaction atomic: [
			[ [ ConformancePassingWarning signal: 'passed'. #late ]
				on: ConformancePassingWarning
				do: [ :e |
					e return: (Transaction
						atomicNested: [
							[ self forward: e with: how ] withRestart: #skip offering: #() do: [ #skipped ] ]
						answering: aPlan) ] ]
							on: ConformancePassingWarning
							do: [ :e | e return: (e lapsedOffer isNil ifTrue: [ #none ] ifFalse: [ e lapsedOffer includes: #skip ]) ] ] ].
	self assert: #skipped equals: (leave value: #signal value: (self planSkipping: ConformancePassingWarning)).
	self assert: true equals: (leave value: #signal value: (self planSkipping: ZeroDivide)).
	self assert: #none equals: (leave value: #pass value: (self planSkipping: ConformancePassingWarning))
]

{ #category : #'tests - the boundary' }
ConformanceAnsweredTransactionTest >> testAPassedSignalThatHasEndedWasRaisedInTheBlock [
	"§19.12.4, 'Out of a child in the block': after pass the block has the offer point 'only if the signal that is
	forwarded was raised in the block'. That asks where, and not whether it lasts. A cleanup block of the body of a
	failing scope signals. The handler outside passes that out of a transaction with a restart around it: at once, or
	in a cleanup block, when the body has failed again and the signal has ended (§10.8). The plan of the scope answers
	both, as it answers a new signal there. It is not asked for a signal that was raised outside the scope."
	| run passing offering |
	run := [ :aBlock |
		[ TaskScope run: [ :scope | aBlock value ] answering: (self planSkipping: ConformanceSignallingException) ]
			on: ScopeFailure
			do: [ :e | e return: #failed ] ].
	offering := [ :aBlock |
		aBlock withRestart: #skip offering: #() do: [ self class note: #skipped. #skipped ] ].
	passing := [ :e | offering value: [ Transaction atomic: [ e pass ] ] ].
	{ (Array with: #skipped with: 1 with: [ run value: [
		[ KeyNotFound signal ] ensure: [ ConformanceSignallingException new signal ] ] ] with: passing).
	(Array with: #failed with: 1 with: [ run value: [
		[ KeyNotFound signal ] ensure: [ ConformanceSignallingException new signal ] ] ]
		with: [ :e | [ ZeroDivide signal ] ensure: [ passing value: e ] ]).
	(Array with: #failed with: 1 with: [ run value: [
		[ KeyNotFound signal ] ensure: [ offering value: [ ConformanceSignallingException new signal ] ] ] ] with: passing).
	(Array with: #outside with: 0 with: [ ConformanceSignallingException new signal ]
		with: [ :e | run value: [ [ ZeroDivide signal ] ensure: [ passing value: e ] ] ]) } do: [ :row | | start |
			start := self markTraceStart.
			self
				assert: (row at: 1)
				equals: ([ (row at: 3) on: ConformanceSignallingException do: (row at: 4) ]
					on: ConformanceSignallingException
					do: [ :e | e return: #outside ]).
			self assert: (row at: 2) equals: (self arrivalsAt: #skipped since: start) ]
]

{ #category : #'tests - re-execution' }
ConformanceAnsweredTransactionTest >> testATransactionExecutedAgainUnderADerivedPlan [
	"§19.12.11, 'Answered re-execution': the handler of the failure derives a plan from the lapsed offer and
	executes the operation again. The plan carries a name; in the new execution it reaches the restart
	that this one establishes."
	| pair post |
	pair := self pair.
	post := [ :offered |
		pair left: #posted.
		[ ZeroDivide signal ] withRestart: #useOverdraft offering: #() do: [ pair right: offered. #overdraft ] ].
	self
		assert: #overdraft
		equals: ([ Transaction atomic: [ post value: #first ] ]
			on: ZeroDivide
			do: [ :failure |
				self assert: #entry equals: pair left.
				failure return: (Transaction
					atomic: [ post value: #second ]
					answering: (failure lapsedOffer planChoosing: #useOverdraft)) ]).
	self assert: { #posted. #second } equals: { pair left. pair right }
]
