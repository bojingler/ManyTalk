"The rows of §34.3 on restarts where control meets another process, a cancellation or a transaction
(spec §5.5.3, §5.5.6 to §5.5.8, §8.3, §18.4; ADR-040 C to E): a restart belongs to the process that
established it (F-34.3-643 to F-34.3-645), one that an exit has ended is not there any more
(F-34.3-667, F-34.3-674, F-34.3-677), a cancellation waits for the cleanup blocks of a choice
(F-34.3-683), consults no restart and makes no offer (F-34.3-646), and a retry discards what the
attempt established and chose (F-34.3-647). Restarts in one process are ConformanceRestartTest's, choices that leave a transaction ConformanceRestartTransferTest's."
Class {
	#name : #ConformanceRestartExitTest,
	#superclass : #ConformanceBindingCase,
	#category : 'Conformance-Transactions'
}

{ #category : #fixtures }
ConformanceRestartExitTest class >> probe: aName [
	"In a process that has established no restart: whether a signal of its own sees aName, how many
	restarts it sees, what choosing aName signals, and what a restart of its own answers. One
	value, which crosses into a log or a result."
	^ [ [ Error signal ] on: Error do: [ :e |
		e return: { e hasRestart: aName.
			e restarts size.
			ConformanceTransactionCase faultOf: [ e invokeRestart: aName with: 1 ].
			[ [ Error signal ] withRestart: aName do: [ :given | given + 1 ] ]
				on: Error
				do: [ :own | own invokeRestart: aName with: 1 ] } asReadOnlyCopy ] ] value
]

{ #category : #fixtures }
ConformanceRestartExitTest >> nothingSeen [
	"What probe: answers where no restart is inherited."
	^ #(false 0 #RestartSelectionError 2) asArray
]

{ #category : #fixtures }
ConformanceRestartExitTest class >> cleanupNaming: aName [
	"In a cleanup block of an exit: note what a signal of the block sees of the restart aName
	established outside, and use one established here."
	[ Error signal ] on: Error do: [ :e |
		self note: ((e hasRestart: aName) ifTrue: [ #seen ] ifFalse: [ #notSeen ]).
		self note: (self faultOf: [ e invokeRestart: aName with: 1 ]).
		self note: #stillInTheHandler.
		e return: nil ].
	self note: ([ [ Error signal ] withRestart: #within do: [ :given | given ] ]
		on: Error
		do: [ :e | e invokeRestart: #within with: #chosenWithin ]).
	self note: #cleanupEnded
]

{ #category : #fixtures }
ConformanceRestartExitTest >> assertACleanupSawNoOuterRestart [
	#(#notSeen #RestartSelectionError #stillInTheHandler #chosenWithin #cleanupEnded)
		do: [ :each | self assert: 1 equals: (self arrivalsAt: each) ].
	self assert: 0 equals: (self arrivalsAt: #seen).
	self assert: 0 equals: (self arrivalsAt: #outsideRan)
]

{ #category : #fixtures }
ConformanceRestartExitTest class >> refusalsOf: anException [
	"What the four messages that reach a restart signal, sent to anException."
	^ ({ [ anException restarts ].
		[ anException hasRestart: #use ].
		[ anException invokeRestart: #use with: #foreign ].
		[ anException invokeRestart: #resume with: #foreign ] }
			collect: [ :each | ConformanceTransactionCase faultOf: each ]) asReadOnlyCopy
]

{ #category : #fixtures }
ConformanceRestartExitTest >> cancel: aTask at: aCheckpoint [
	"Cancel aTask, which spins once it has reached aCheckpoint, and answer its outcome."
	Checkpoint await: aCheckpoint.
	aTask cancel.
	^ aTask observation awaitOutcome
]

{ #category : #fixtures }
ConformanceRestartExitTest class >> choose: aPlace reading: aCell named: aString [
	"The task of F-34.3-647: a transaction in which a handler chooses a restart with what the attempt
	read. At aPlace, #protected before the signal or #restart in the restart's block, it reads the
	cell again, which the test has written meanwhile in the first attempt."
	Processor activeProcess name: aString.
	^ Transaction atomic: [ | first again |
		first := aCell at: 1.
		again := [ :place | place == aPlace ifTrue: [
			ConformanceTransactionCase note: #conflictPoint647.
			aCell at: 1 ] ].
		[ [ [ again value: #protected. Error signal ]
			ensure: [ ConformanceTransactionCase note: #betweenEnsure647 ] ]
				withRestart: #choose
				do: [ :given |
					[ again value: #restart ] ensure: [ ConformanceTransactionCase note: #restartEnsure647 ].
					given ] ]
			on: Error
			do: [ :e |
				ConformanceTransactionCase note: 'restarts647 ' , e restarts size printString.
				e invokeRestart: #choose with: first ] ]
]

{ #category : #'tests - other processes' }
ConformanceRestartExitTest >> testAChildSeesNoRestartOfItsCreator [
	<conforms: 'F-34.3-643'>
	"§5.5.2, §5.5.6: the child starts with an empty restart stack, though its creator has established
	the restart around the whole operation."
	| seen |
	seen := [ TaskScope run: [ :scope | (scope fork: [ ConformanceRestartExitTest probe: #ofTheCreator ]) value ] ]
		withRestart: #ofTheCreator
		do: [ :given | #ranInTheCreator ].
	self assert: self nothingSeen equals: seen
]

{ #category : #'tests - other processes' }
ConformanceRestartExitTest >> testACallbackSeesNoRestartOfItsCreator [
	<conforms: 'F-34.3-644'>
	"§5.5.6: also where the callbacks run on the worker of the process that waits for them, as under
	the reference executor, which has one."
	| var seen |
	seen := [ #(1 2 3) parallelCollect: [ :each | ConformanceRestartExitTest probe: #ofTheCreator ] ]
		withRestart: #ofTheCreator
		do: [ :given | #ranInTheCreator ].
	self assert: 3 equals: seen size.
	seen do: [ :each | self assert: self nothingSeen equals: each ].
	seen := [ #(1 2 3) parallelReduce: [ :a :b |
			(ConformanceRestartExitTest probe: #ofTheCreator) = #(false 0 #RestartSelectionError 2) asArray
				ifTrue: [ a + b ]
				ifFalse: [ 0 ] ] initial: 0 ]
		withRestart: #ofTheCreator
		do: [ :given | #ranInTheCreator ].
	self assert: 6 equals: seen
]

{ #category : #'tests - other processes' }
ConformanceRestartExitTest >> testTheRestartsOfAnotherProcessesExceptionAreNotReached [
	<conforms: 'F-34.3-645'>
	"§5.5.6: this process signals the exception and handles it, its restart established, while a child
	asks the exception through a borrowed slot that refers to it. CannotReturn, not OwnershipError:
	nothing of the exception is read. The handler chooses the restart afterwards."
	| exception holder footprint region var asked answer |
	exception := Warning new.
	region := OwnedRegion create.
	holder := region allocateDuring: [ Array with: exception ].
	footprint := region control registerRangeOf: holder from: 1 length: 1.
	answer := [ [ exception signal ] withRestart: #use do: [ :given | given ] ]
		on: Warning
		do: [ :w |
			asked := TaskScope run: [ :scope |
				(scope
					fork: [ ConformanceRestartExitTest refusalsOf: (holder at: 1) ]
					under: (BorrowRequest exclusive: footprint)) value ].
			w invokeRestart: #use with: #ownChoice ].
	self assert: #ownChoice equals: answer.
	self assert: 4 equals: asked size.
	asked do: [ :each | self assert: #CannotReturn equals: each ]
]

{ #category : #'tests - cancellation' }
ConformanceRestartExitTest >> testACancellationConsultsNoRestart [
	<conforms: 'F-34.3-646'>
	"§5.5.7, §19.12.4: cancellation is no signal, so nobody chooses, whatever the names, and restarts that
	may be offered are not: the process ends as cancelled. When a cleanup block fails on the way it ends
	with that failure, whose signal sees no restart from before: no offer either."
	| var task failing var outcome |
	task := Task execute: [
		[ [ [ ConformanceTransactionCase note: #running646.
			ConformanceTransactionCase spinUntilCancelled ]
				withRestart: #resume do: [ :given | ConformanceTransactionCase note: #restartRan ] ]
				withRestart: #use do: [ :given | ConformanceTransactionCase note: #restartRan ] ]
				on: Exception
				do: [ :e | ConformanceTransactionCase note: #handlerRan. e invokeRestart: #use with: 1 ] ].
	self assert: (self cancel: task at: #running646) isCancelled.
	task := Task execute: [
		[ [ ConformanceTransactionCase note: #offering646.
			ConformanceTransactionCase spinUntilCancelled ]
				withRestart: #resume offering: { #given -> #scalar } do: [ :given | ConformanceTransactionCase note: #restartRan ] ]
				withRestart: #use offering: { #given -> #scalar } do: [ :given | ConformanceTransactionCase note: #restartRan ] ].
	outcome := self cancel: task at: #offering646.
	self assert: outcome isCancelled.
	self assert: outcome failureDescription isNil.
	failing := Task execute: [
		[ [ ConformanceTransactionCase note: #failing646.
			ConformanceTransactionCase spinUntilCancelled ] ensure: [ Error signal: 'cleanup' ] ]
				withRestart: #use offering: { #given -> #scalar } do: [ :given | ConformanceTransactionCase note: #restartRan ] ].
	outcome := self cancel: failing at: #failing646.
	self assert: outcome failureDescription retainsCancellation.
	self assert: outcome failureDescription lapsedOffer isNil.
	self deny: outcome failureDescription isOfferOmitted.
	self assert: 0 equals: (self arrivalsAt: #restartRan).
	self assert: 0 equals: (self arrivalsAt: #handlerRan)
]

{ #category : #'tests - cancellation' }
ConformanceRestartExitTest >> testACancellationsCleanupSeesNoRestartFromBefore [
	<conforms: 'F-34.3-674'>
	"§5.5.7, §8.3: the restart ended when the transfer began, though its activation is still there.
	One that the cleanup establishes serves the cleanup."
	| task |
	task := Task execute: [
		[ [ ConformanceTransactionCase note: #running674.
			ConformanceTransactionCase spinUntilCancelled ]
				ensure: [ ConformanceRestartExitTest cleanupNaming: #outside ] ]
				withRestart: #outside
				do: [ :given | ConformanceTransactionCase note: #outsideRan ] ].
	self assert: (self cancel: task at: #running674) isCancelled.
	self assertACleanupSawNoOuterRestart
]

{ #category : #fixtures }
ConformanceRestartExitTest class >> failInACleanup [
	"The body of a cleanup block of an exit: a failure leaves it from inside the restart #outside, which
	this block has established, and runs a cleanup block of its own there."
	[ [ Error signal: 'the second' ] ensure: [ self cleanupNaming: #outside ] ]
		withRestart: #outside
		do: [ :given | self note: #outsideRan ]
]

{ #category : #tests }
ConformanceRestartExitTest >> testAFailureThatLeavesACleanupEndsItsRestarts [
	"§18.4, §5.5.3: the second failure has taken the first one's place when its own cleanup block runs.
	The restart that the first failure's cleanup block had established is not there any more."
	| caught |
	caught := [ Transaction atomic: [
		[ Error signal: 'the first' ] ensure: [ ConformanceRestartExitTest failInACleanup ] ] ]
			on: Error
			do: [ :e | e return: e messageText ].
	self assert: 'the second' equals: caught.
	self assertACleanupSawNoOuterRestart
]

{ #category : #'tests - cancellation' }
ConformanceRestartExitTest >> testAFailureThatLeavesACancellationsCleanupEndsItsRestarts [
	"§8.3, §8.5: the same in the cleanup block of a cancellation. The task ends as failed."
	| task outcome |
	task := Task execute: [
		[ ConformanceTransactionCase note: #runningCleanup.
			ConformanceTransactionCase spinUntilCancelled ]
				ensure: [ ConformanceRestartExitTest failInACleanup ] ].
	outcome := self cancel: task at: #runningCleanup.
	self assert: outcome isFailed.
	self assert: 'the second' equals: outcome failureDescription messageText.
	self assertACleanupSawNoOuterRestart
]

{ #category : #fixtures }
ConformanceRestartExitTest class >> chooseWithCleanup: aPlace [
	"The task of F-34.3-683: a choice with two cleanup blocks on its way, out of a transaction or not. The
	first is held at #inCleanup683, and both yield, which is a cancellation point outside cleanup."
	| choose |
	Processor activeProcess name: 'choosing683'.
	choose := [
		[ [ [ Error signal ] ensure: [
			Checkpoint reach: #inCleanup683.
			1 to: 5 do: [ :i | Processor yield ].
			self note: #firstEnded683 ] ]
				ensure: [
					1 to: 5 do: [ :i | Processor yield ].
					self note: #secondEnded683 ] ]
					on: Error
					do: [ :e | e invokeRestart: #use with: 1 ] ].
	^ [ aPlace == #transaction ifTrue: [ Transaction atomic: choose ] ifFalse: [ choose value ] ]
		withRestart: #use
		do: [ :given | self note: #blockBegan683. self spinUntilCancelled ]
]

{ #category : #'tests - cancellation' }
ConformanceRestartExitTest >> testACancellationDuringAChoiceWaitsForItsCleanup [
	<conforms: 'F-34.3-683'>
	"§5.5.7, §8.4, order requestInCleanup: the request comes while the first cleanup block of the
	transfer runs. That block completes, and so does the second one, whichever of the two transfers
	runs it: the cancellation takes the choice's place between the blocks, or is accepted in the
	restart's block. The task ends cancelled."
	#(#outside #transaction) do: [ :place | | script var task |
		script := ScheduleScript named: (#requestInCleanup , place) asSymbol.
		script checkpoint: #inCleanup683 for: 'choosing683' occurrence: 1.
		script checkpoint: #requested683.
		script order: #requested683 before: #inCleanup683.
		self runSchedule: script during: [
			task := Task execute: [ ConformanceRestartExitTest chooseWithCleanup: place ].
			self waitUntil: [ self isProcessNamed: 'choosing683' waitingOn: #checkpoint ].
			task cancel.
			Checkpoint reach: #requested683.
			self assert: task observation awaitOutcome isCancelled ].
		self assert: 1 equals: (self arrivalsAt: #firstEnded683).
		self assert: 1 equals: (self arrivalsAt: #secondEnded683).
		self assert: (self arrivalsAt: #blockBegan683) <= 1 ]
]

{ #category : #'tests - cancellation' }
ConformanceRestartExitTest >> testACancelledTransactionsCleanupSeesNoRestartBeyondIt [
	<conforms: 'F-34.3-677'>
	"§5.5.7, §8.7: the cancellation, not the transaction, ends the restart beyond the boundary.
	Nothing of the transaction is published, and the cancellation goes on outside it."
	| cell task |
	cell := self newFlag.
	task := Task execute: [
		[ [ Transaction atomic: [
			cell at: 1 put: #tentative.
			[ ConformanceTransactionCase note: #running677.
			  ConformanceTransactionCase spinUntilCancelled ]
				ensure: [ ConformanceRestartExitTest cleanupNaming: #outside ] ] ]
				ensure: [ ConformanceTransactionCase note: #receivingDomain ] ]
				withRestart: #outside
				do: [ :given | ConformanceTransactionCase note: #outsideRan ] ].
	self assert: (self cancel: task at: #running677) isCancelled.
	self assertACleanupSawNoOuterRestart.
	self assert: 1 equals: (self arrivalsAt: #receivingDomain).
	self assert: 0 equals: (cell at: 1)
]

{ #category : #'tests - transactions' }
ConformanceRestartExitTest >> testAnAbortiveExitsCleanupSeesNoRestartOfTheScope [
	<conforms: 'F-34.3-667'>
	"§5.5.3, §18.4: the failure crosses the boundary, so what the scope established has ended. The
	first failure reaches the handler outside."
	#(#transaction #child) do: [ :way | | body caught |
		body := [ [ [ Error signal: 'crossing' ]
				ensure: [ ConformanceRestartExitTest cleanupNaming: #ofTheScope ] ]
					withRestart: #ofTheScope
					do: [ :given | ConformanceTransactionCase note: #outsideRan ] ].
		caught := [ way == #child
				ifTrue: [ Transaction atomic: [ Transaction atomicNested: body ] ]
				ifFalse: [ Transaction atomic: body ] ]
			on: Error
			do: [ :e | e return: e messageText ].
		self assert: 'crossing' equals: caught ].
	#(#notSeen #RestartSelectionError #stillInTheHandler #chosenWithin #cleanupEnded)
		do: [ :each | self assert: 2 equals: (self arrivalsAt: each) ].
	self assert: 0 equals: (self arrivalsAt: #seen).
	self assert: 0 equals: (self arrivalsAt: #outsideRan)
]

{ #category : #'tests - transactions' }
ConformanceRestartExitTest >> testARestartOfTheTransactionIsOrdinaryControlFlow [
	"§18.1, §5.5.8: chosen within the scope, by a handler of it: the transaction goes on and commits
	what was written before and after."
	| pair |
	pair := ConformanceTransactionalPair left: #entry right: #entry.
	self assert: 5 equals: (Transaction atomic: [
		[ [ pair left: #before. Error signal ] withRestart: #use do: [ :given | pair right: #after. given ] ]
			on: Error
			do: [ :e |
				self deny: (e restarts at: 1) abandonsTransaction.
				e invokeRestart: #use with: 5 ] ]).
	self assert: #before equals: pair left.
	self assert: #after equals: pair right
]

{ #category : #'tests - transactions' }
ConformanceRestartExitTest >> testAReconstructionSeesTheRestartsAroundItsTransaction [
	"§18.3, §5.5.5: what crossed the boundary is signalled at the entry of the transaction. Nothing
	resumes it, so it has no standard restart; those of the aborted scope
	are gone, and one around the transaction can be chosen, with no transaction left to abandon."
	| pair result |
	pair := ConformanceTransactionalPair left: #entry right: #entry.
	result := [ [ Transaction atomic: [
			pair left: #tentative.
			[ [ Warning signal: 'crossing' ] on: Warning do: [ :w | w pass ] ]
				withRestart: #ofTheScope
				do: [ :given | #scopeRan ] ] ]
			withRestart: #outside
			do: [ :given | given ] ]
		on: Warning
		do: [ :w |
			self deny: w isResumable.
			self assert: 1 equals: w restarts size.
			self assert: #outside equals: (w restarts at: 1) name.
			self deny: (w restarts at: 1) abandonsTransaction.
			self assert: #RestartSelectionError
				equals: (ConformanceTransactionCase faultOf: [ w invokeRestart: #resume with: 1 ]).
			w invokeRestart: #outside with: #recovered ].
	self assert: #recovered equals: result.
	self assert: #entry equals: pair left
]

{ #category : #'tests - transactions' }
ConformanceRestartExitTest >> testARetryDiscardsEstablishmentsAndChoices [
	<conforms: 'F-34.3-647'>
	"§5.5.8, §16.5: the first attempt meets a conflict inside the protected block, or inside the block
	of the restart that its handler chose. No ensure: block of the attempt runs for it, and the
	second attempt starts with no restart: its signal sees the one it establishes itself, and the
	choice carries what this attempt read."
	#(#(#protected 1 1) #(#restart 2 2)) do: [ :row | | cell script name var task |
		name := 'attempt647' , (row at: 1).
		cell := SharedStorage size: 1 initial: #first.
		script := ScheduleScript named: ('retry647' , (row at: 1)) asSymbol.
		script checkpoint: #conflictPoint647 for: name occurrence: 1.
		script checkpoint: #conflictWritten647.
		script order: #conflictWritten647 before: #conflictPoint647.
		self runSchedule: script during: [
			task := Task execute: [ ConformanceRestartExitTest choose: (row at: 1) reading: cell named: name ].
			Checkpoint await: #conflictPoint647.
			cell at: 1 put: #second.
			Checkpoint reach: #conflictWritten647.
			self assert: #second equals: task value ].
		self assert: 2 equals: (self arrivalsAt: #atomicEntered).
		self assert: 1 equals: (self arrivalsAt: #restartEnsure647).
		self assert: (row at: 2) equals: (self arrivalsAt: #betweenEnsure647).
		self assert: (row at: 3) equals: (self arrivalsAt: #'restarts647 1').
		self assert: (row at: 3) equals: (self notesBeginningWith: 'restarts647') size ]
]

{ #category : #'tests - rules' }
ConformanceRestartExitTest >> testARestartAcrossAnInitializationRule [
	"§4.9.4, §4.9.5: a transfer to a restart outside the rule ends its evaluation, as any unwinding
	does: the binding stays unbound, what the rule may not do is allowed again, and a later read
	evaluates the rule anew. One chosen inside the rule gives it its value, and its block is still
	the rule's."
	| w |
	w := self once: [
		Checkpoint reach: #rule.
		[ Error signal ] withRestart: #inRule do: [ :given |
			{ given. ConformanceTransactionCase faultOf: [ OwnedRegion create ] } asReadOnlyCopy ] ].
	self assert: #ok equals: ([ [ w value ] withRestart: #outside do: [
			ConformanceTransactionCase faultOf: [ OwnedRegion create ] ] ]
		on: Error
		do: [ :e | e invokeRestart: #outside ]).
	self deny: w isBound.
	self assert: #(7 #TransactionEffectError) asArray equals: ([ w value ]
		on: Error
		do: [ :e | e invokeRestart: #inRule with: 7 ]).
	self assert: w isBound.
	self assert: 2 equals: (self arrivalsAt: #rule).
	self assert: #ok equals: (ConformanceTransactionCase faultOf: [ OwnedRegion create ])
]
