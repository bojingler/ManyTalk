"The rows of §34.3 on a restart that lies beyond an abort boundary and is chosen from inside (spec
§18.5, 'Abortive invocation', 'Crossing several boundaries', 'Failure during an abortive transfer';
§18.4; ADR-040 F). The choice abandons every scope it leaves, innermost first, before the restart's
block runs (F-34.3-648, F-34.3-651, F-34.3-654). Its arguments are fixed at the point of call or refused
there (F-34.3-649, F-34.3-652). A cleanup block on the way cannot keep a scope, and only a failure that
leaves it, or another choice, takes the transfer's place (F-34.3-653, F-34.3-658 to F-34.3-661). What the
abandoned scopes read stays the evidence of the transaction that goes on (F-34.3-655 to F-34.3-657).

Restarts that lie in the scope, and those of other processes, are ConformanceRestartExitTest's."
Class {
	#name : #ConformanceRestartTransferTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #'tests - the choice' }
ConformanceRestartTransferTest >> testAChoiceBeyondTheBoundaryAbandonsTheScope [
	<conforms: 'F-34.3-648'>
	"§18.5: a handler of the scope sees the restart outside, is told what choosing it abandons, and
	chooses. No write is left when the restart's block runs, which is outside every transaction; each
	cleanup block of the scope has run once."
	#(#transaction #child) do: [ :way | | pair shared var cell answer |
		pair := self pair.
		shared := SharedStorage size: 1 initial: #entry.
		cell := #entry.
		answer := [ { #from. self
				run: [
					[ [ pair left: #tentative.
						shared at: 1 put: #tentative.
						cell := #tentative.
						Error signal ] ensure: [ self class note: #cleanup ] ]
							on: Error
							do: [ :e |
								self assert: (e restarts at: 1) abandonsTransaction.
								e invokeRestart: #use with: 5.
								self class note: #wentOn ].
					self class note: #wentOn ]
				in: way } ]
			withRestart: #use
			do: [ :given | { given. pair left. shared at: 1. cell. Transaction isActive } ].
		self assert: { 5. #entry. #entry. #entry. false } equals: answer ].
	self assert: 2 equals: (self arrivalsAt: #cleanup).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #'tests - the choice' }
ConformanceRestartTransferTest >> testAHandlerOutsideChoosesFromInsideATransaction [
	"§18.5, 'Handler completion from inside a transaction': here the signal and its handler lie outside
	too, and the handler has entered the transaction. The descriptions do not count that one, and every
	choice abandons it, with no argument, one or several."
	#(#transaction #child) do: [ :way |
		#(#none #one #two) with: #(#() #(1) #(1 2)) do: [ :name :arguments | | pair answer |
			pair := self pair.
			answer := [ [ [ [ Warning signal: 'outside' ] on: Warning do: [ :w |
					w restarts do: [ :each | self deny: each abandonsTransaction ].
					self
						run: [
							pair left: #tentative.
							w invokeRestart: name withArguments: arguments.
							self class note: #wentOn ]
						in: way.
					self class note: #wentOn ] ]
					withRestart: #none do: [ { pair left } ] ]
					withRestart: #one do: [ :a | { pair left. a } ] ]
					withRestart: #two do: [ :a :b | { pair left. a. b } ].
			self assert: { #entry } , arguments equals: answer ] ].
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #'tests - the choice' }
ConformanceRestartTransferTest >> testWhatAChoiceCarriesOutlivesTheScope [
	"§18.5: a cleanup block outside the scope runs between the rollback and the restart's block. It
	collects the garbage, which takes what the scope allocated: the arguments and the list of them must
	not be among it."
	#(#transaction #child) do: [ :way | | text answer |
		text := 'made '.
		answer := [ [ self
			run: [ [ Error signal ] on: Error do: [ :e |
				e invokeRestart: #use withArguments: { text , 'inside'. 1 -> (text , 'beside') } ] ]
			in: way ]
				ensure: [ RuntimeDiagnostics collectGarbage. (Array new: 1000) at: 1 put: #another ] ]
			withRestart: #use
			do: [ :given :other | { given. other key. other value } ].
		self assert: { 'made inside'. 1. 'made beside' } equals: answer ]
]

{ #category : #'tests - the choice' }
ConformanceRestartTransferTest >> testARestartOfTheTransactionChosenInAChild [
	<conforms: 'F-34.3-654'>
	"§18.5, 'Nested scopes': the restart lies beyond the child's boundary and in the transaction. Its
	block runs in the transaction, on a state without the child's writes and with the argument that the
	child made, and the transaction publishes what the block writes."
	| pair answer |
	pair := self pair.
	answer := Transaction atomic: [
		pair left: #parent.
		[ Transaction atomicNested: [
			[ pair right: #child. Error signal ] on: Error do: [ :e |
				self assert: (e restarts at: 1) abandonsTransaction.
				e invokeRestart: #use with: 'made ' , 'in the child' ].
			self class note: #wentOn ] ]
			withRestart: #use
			do: [ :given |
				self assert: Transaction isActive.
				self assert: #parent equals: pair left.
				self assert: #entry equals: pair right.
				pair left: given.
				#fromTheBlock ] ].
	self assert: #fromTheBlock equals: answer.
	self assert: 'made in the child' equals: pair left.
	self assert: #entry equals: pair right.
	self assert: 1 equals: (self arrivalsAt: #atomicEntered).
	self assert: 1 equals: (self arrivalsAt: #nestedRolledBack).
	self assert: 0 equals: (self arrivalsAt: #atomicRolledBack).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #'tests - the choice' }
ConformanceRestartTransferTest >> testATransferThroughAChildAndItsTransaction [
	<conforms: 'F-34.3-651'>
	"§18.5, 'Crossing several boundaries': the child's cleanup block sees the child's state, the
	transaction's cleanup block the state without the child, and the restart's block neither."
	| pair answer |
	pair := self pair.
	answer := [ Transaction atomic: [
			[ pair left: #parent.
				Transaction atomicNested: [
					[ [ pair right: #child. Error signal ] ensure: [
						self class note: (#inner , pair left , pair right) asSymbol.
						pair left: #cleanup ] ]
							on: Error
							do: [ :e | e invokeRestart: #use with: 'made ' , 'inside' ] ] ]
				ensure: [ self class note: (#outer , pair left , pair right) asSymbol ] ] ]
		withRestart: #use
		do: [ :given | { given. pair left. pair right } ].
	self assert: { 'made inside'. #entry. #entry } equals: answer.
	self assert: #(#innerparentchild #outerparententry) asArray
		equals: (self notesBeginningWith: 'inner') , (self notesBeginningWith: 'outer').
	self assert: (self trace indexOf: #innerparentchild) < (self trace indexOf: #outerparententry).
	self assert: (self trace indexOf: #nestedRolledBack) < (self trace indexOf: #outerparententry).
	self assert: (self trace indexOf: #outerparententry) < (self trace indexOf: #atomicRolledBack)
]

{ #category : #'tests - the arguments' }
ConformanceRestartTransferTest >> testTheArgumentsAreFixedAtTheChoice [
	<conforms: 'F-34.3-652'>
	"§18.5, 'Crossing several boundaries': the arguments are extracted once, for both scopes, before
	anything unwinds. The cleanup blocks change the Array that the program gave and the object that
	one refers to; the Array is no longer looked at, and the change of the object is discarded with
	the scopes. A value that the child made and two arguments hold arrives as one object, and the
	restart's block runs once."
	| older answer |
	older := self pair.
	answer := [ Transaction atomic: [ | arguments |
			arguments := Array new: 3.
			[ Transaction atomicNested: [
				[ [ Error signal ] ensure: [
					arguments at: 1 put: #inner.
					arguments at: 2 put: nil.
					older left: #inner ] ]
						on: Error
						do: [ :e | | text |
							text := 'made ' , 'inside'.
							arguments at: 1 put: text.
							arguments at: 2 put: text -> (1 -> older).
							arguments at: 3 put: older.
							e invokeRestart: #use withArguments: arguments ] ] ]
				ensure: [ arguments at: 3 put: #outer. older right: #outer ] ] ]
		withRestart: #use
		do: [ :text :pair :given |
			self class note: #blockRan.
			RuntimeDiagnostics collectGarbage.
			{ text. pair. given } ].
	self assert: 'made inside' equals: (answer at: 1).
	self assert: (answer at: 1) == (answer at: 2) key.
	self assert: 1 equals: (answer at: 2) value key.
	self assert: (answer at: 2) value value == older.
	self assert: (answer at: 3) == older.
	self assert: #entry equals: older left.
	self assert: #entry equals: older right.
	self assert: 1 equals: (self arrivalsAt: #blockRan)
]

{ #category : #'tests - the arguments' }
ConformanceRestartTransferTest >> testAnArgumentThatCannotLeaveIsRefused [
	<conforms: 'F-34.3-649'>
	"§18.5, §19.5: an identity object that the scope allocated, alone, beside another argument or in a
	value. The choice signals TransactionBoundaryError at the point of call with nothing unwound,
	and the handler chooses otherwise; so for the standard restart of a signal outside."
	#(#transaction #child) do: [ :way | | pair answer |
		pair := self pair.
		answer := [ [ [ Warning signal: 'outside' ] on: Warning do: [ :outside |
				self
					run: [ | fresh |
						fresh := self pair.
						[ pair left: #tentative. Error signal ] on: Error do: [ :e |
							{ [ e invokeRestart: #one with: fresh ].
								[ e invokeRestart: #two withArguments: { 1. fresh } ].
								[ e invokeRestart: #one with: 1 -> (2 -> fresh) ].
								[ outside invokeRestart: #resume with: fresh ] }
									do: [ :each | self class note: (self refusalOf: each) printString ].
							self assert: #tentative equals: pair left.
							e invokeRestart: #one with: 7 ] ]
					in: way ] ]
				withRestart: #one do: [ :given | given ] ]
				withRestart: #two do: [ :a :b | #two ].
		self assert: 7 equals: answer.
		self assert: #entry equals: pair left ].
	self assert: 8 equals: (self arrivalsAt: { #TransactionBoundaryError. false } printString asSymbol)
]

{ #category : #fixtures }
ConformanceRestartTransferTest >> leave: aPair in: aSymbol cleanup: aBlock [
	"A handler of the scope chooses #use, which lies outside. The first cleanup block evaluates aBlock,
	the second notes that it ran. Answer what the restart's block got and what it saw of aPair."
	^ [ self
			run: [
				aPair left: #tentative.
				[ [ [ Error signal: 'chosen for' ] ensure: [ aBlock value. self class note: #cleanupEnded ] ]
					ensure: [ self class note: #second ] ]
						on: Error
						do: [ :e | e invokeRestart: #use with: 'made ' , 'inside' ] ]
			in: aSymbol ]
		withRestart: #use
		do: [ :given | self class note: #blockRan. { given. aPair left } ]
]

{ #category : #'tests - cleanup' }
ConformanceRestartTransferTest >> testACleanupThatHandlesItsSignalLeavesTheTransfer [
	<conforms: 'F-34.3-653'>
	"§18.5, 'Failure during an abortive transfer', second row: with a handler or with a restart of the
	cleanup block."
	#(#transaction #child) do: [ :way | | pair answer |
		pair := self pair.
		answer := self leave: pair in: way cleanup: [
			self class note: ([ ConformanceCleanupFailure signal. #late ]
				on: ConformanceCleanupFailure
				do: [ :e | e return: #handled ]).
			self class note: ([ [ ConformanceCleanupFailure signal ] withRestart: #within do: [ #recovered ] ]
				on: ConformanceCleanupFailure
				do: [ :e | e invokeRestart: #within ]) ].
		self assert: { 'made inside'. #entry } equals: answer ].
	#(#handled #recovered #cleanupEnded #second #blockRan)
		do: [ :each | self assert: 2 equals: (self arrivalsAt: each) ]
]

{ #category : #'tests - cleanup' }
ConformanceRestartTransferTest >> testAChoiceInACleanupReplacesTheTransfer [
	"§18.4, §18.5: a handler within a cleanup block sees the restarts beyond the boundary and chooses
	another one. That transfer leaves in the place of the first, whose restart's block does not run."
	#(#transaction #child) do: [ :way | | pair answer |
		pair := self pair.
		answer := [ self leave: pair in: way cleanup: [
				[ ConformanceCleanupFailure signal ] on: ConformanceCleanupFailure do: [ :e |
					self assert: #(#use #other) asArray equals: (e restarts collect: [ :each | each name ]).
					e invokeRestart: #other with: 'the ' , 'second' ] ] ]
			withRestart: #other
			do: [ :given | { given. pair left } ].
		self assert: { 'the second'. #entry } equals: answer ].
	self assert: 2 equals: (self arrivalsAt: #second).
	self assert: 0 equals: (self arrivalsAt: #cleanupEnded).
	self assert: 0 equals: (self arrivalsAt: #blockRan)
]

{ #category : #'tests - cleanup' }
ConformanceRestartTransferTest >> testAFailingCleanupOfTheChildIsTheTransactions [
	<conforms: 'F-34.3-658'>
	"§18.5, 'Cleanup failure': the failure leaves the child in the transfer's place. A handler of the
	transaction, whose exit has not begun, takes it, and the transaction publishes. The restart's block
	does not run."
	| pair answer |
	pair := self pair.
	answer := [ Transaction atomic: [
			pair left: #parent.
			[ Transaction atomicNested: [
				[ [ pair right: #child. Error signal ] ensure: [ ConformanceCleanupFailure signal: 'the cleanup' ] ]
					on: Error
					do: [ :e | self class note: #chosen. e invokeRestart: #use with: 1 ] ] ]
				on: ConformanceCleanupFailure
				do: [ :e | e return: e messageText ] ] ]
		withRestart: #use
		do: [ :given | self class note: #blockRan ].
	self assert: 'the cleanup' equals: answer.
	self assert: #parent equals: pair left.
	self assert: #entry equals: pair right.
	self assert: 1 equals: (self arrivalsAt: #chosen).
	self assert: 0 equals: (self arrivalsAt: #blockRan)
]

{ #category : #'tests - cleanup' }
ConformanceRestartTransferTest >> testAFailingCleanupOfTheTransactionLeavesTheRestart [
	<conforms: 'F-34.3-659'>
	"§18.5, 'Cleanup failure': the transaction is discarded with the cleanup block's failure, which a
	handler outside receives. The restart is still there, its block has not run, and the handler can
	choose it."
	| pair answer |
	pair := self pair.
	answer := [ [ Transaction atomic: [
			[ pair left: #parent.
				Transaction atomicNested: [
					[ pair right: #child. Error signal ] on: Error do: [ :e | e invokeRestart: #use with: 1 ] ] ]
				ensure: [ ConformanceCleanupFailure signal: 'the cleanup' ] ] ]
			withRestart: #use
			do: [ :given | self class note: #blockRan. given ] ]
		on: ConformanceCleanupFailure
		do: [ :e |
			self assert: 'the cleanup' equals: e messageText.
			self assert: #entry equals: pair left.
			self assert: #entry equals: pair right.
			self assert: (e hasRestart: #use).
			self assert: 0 equals: (self arrivalsAt: #blockRan).
			e invokeRestart: #use with: 2 ].
	self assert: 2 equals: answer.
	self assert: 1 equals: (self arrivalsAt: #blockRan)
]

{ #category : #fixtures }
ConformanceRestartTransferTest >> leave: aPair returningFrom: aSymbol [
	"A transfer through a child and its transaction. The cleanup block of #inner or #outer returns from
	this method."
	^ [ Transaction atomic: [
			[ aPair left: #parent.
				Transaction atomicNested: [
					[ [ aPair right: #child. Error signal ] ensure: [
						self class note: #inner.
						aSymbol == #inner ifTrue: [ ^ #returned ] ] ]
							on: Error
							do: [ :e | e invokeRestart: #use with: 'made ' , 'inside' ] ] ]
				ensure: [
					self class note: #outer.
					aSymbol == #outer ifTrue: [ ^ #returned ] ] ] ]
		withRestart: #use
		do: [ :given | { given. aPair left. aPair right } ]
]

{ #category : #'tests - cleanup' }
ConformanceRestartTransferTest >> testAReturnOutOfTheTransactionsCleanupIsNotPerformed [
	<conforms: 'F-34.3-660'>
	"§18.4, 'Enclosing scopes': the return would commit the transaction. The cleanup block ends there,
	both scopes are discarded, and the restart's block runs with its argument."
	| pair |
	pair := self pair.
	self
		assert: { 'made inside'. #entry. #entry }
		equals: (self leave: pair returningFrom: #outer).
	self assert: #entry equals: pair left.
	self assert: 1 equals: (self arrivalsAt: #inner).
	self assert: 1 equals: (self arrivalsAt: #outer)
]

{ #category : #'tests - cleanup' }
ConformanceRestartTransferTest >> testAReturnOutOfTheChildsCleanupIsNotPerformed [
	<conforms: 'F-34.3-661'>
	"§18.4, 'Enclosing scopes': as when the transaction's cleanup block returns, which here runs once."
	| pair |
	pair := self pair.
	self
		assert: { 'made inside'. #entry. #entry }
		equals: (self leave: pair returningFrom: #inner).
	self assert: #entry equals: pair left.
	self assert: 1 equals: (self arrivalsAt: #inner).
	self assert: 1 equals: (self arrivalsAt: #outer)
]

{ #category : #tasks }
ConformanceRestartTransferTest class >> choose: aPlace reading: aCell marking: aMarker [
	"A transaction whose child chooses a restart of the transaction because of what it reads in aCell:
	in the protected block, which signals then, or in the handler, which chooses then. The restart's
	block writes aMarker."
	Processor activeProcess name: 'chooser'.
	^ Transaction atomic: [
		[ Transaction atomicNested: [
			[ (aPlace == #handler or: [ (aCell at: 1) == #stale ]) ifTrue: [ Error signal ]. #notChosen ]
				on: Error
				do: [ :e |
					(aPlace == #signal or: [ (aCell at: 1) == #stale ])
						ifTrue: [ e invokeRestart: #use with: #marked ].
					e return: #notChosen ] ] ]
			withRestart: #use
			do: [ :given |
				ConformanceTransactionCase note: #blockRan.
				aMarker at: 1 put: given.
				#chosen ] ]
]

{ #category : #tasks }
ConformanceRestartTransferTest class >> failWhileChoosingBy: aCell marking: aMarker [
	"The restart's transfer leaves the inner child, and an ensure: block of the child around it fails
	then. A handler of the transaction takes that failure and writes aMarker."
	Processor activeProcess name: 'chooser'.
	^ [ Transaction atomic: [
			[ Transaction atomicNested: [ | var left |
				left := true.
				[ Transaction atomicNested: [
					[ (aCell at: 1) == #stale ifTrue: [ Error signal ] ]
						on: Error
						do: [ :e | e invokeRestart: #use with: 1 ] ].
					left := false ]
						ensure: [ left ifTrue: [ ConformanceCleanupFailure signal ] ].
				#notChosen ] ]
				on: ConformanceCleanupFailure
				do: [ :e |
					ConformanceTransactionCase note: #handlerRan.
					aMarker at: 1 put: #marked.
					e return: #handled ] ] ]
		withRestart: #use
		do: [ :given | ConformanceTransactionCase note: #blockRan. #chosen ]
]

{ #category : #fixtures }
ConformanceRestartTransferTest >> invalidate: aCell before: aTask named: aSymbol [
	"Evaluate aTask, which answers a task named 'chooser'; hold its first transaction before the commit
	and write aCell meanwhile. Answer the task's value."
	| script var answer |
	script := ScheduleScript named: aSymbol.
	script checkpoint: #atomicBeforeCommit for: 'chooser' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #atomicBeforeCommit.
	self runSchedule: script during: [ | task |
		task := aTask value.
		self waitUntil: [ self isProcessNamed: 'chooser' waitingOn: #checkpoint ].
		aCell at: 1 put: #current.
		Checkpoint reach: #cellWritten.
		answer := task value ].
	^ answer
]

{ #category : #'tests - evidence' }
ConformanceRestartTransferTest >> testWhatTheChildReadIsEvidenceForTheRestartsBlock [
	<conforms: 'F-34.3-655'>
	<conforms: 'F-34.3-656'>
	"§16.7.15, order writeBeforeCommit: the child read #stale and its handler chose therefore; the
	child is gone and the restart's block has written the marker when the cell gets #current. The commit
	finds the child's read invalid. The whole attempt is discarded, the block's write with it, and the
	next one, in which nobody chooses, is published: as if the write had come first."
	#(#signal #handler) do: [ :place | | cell marker |
		cell := SharedStorage size: 1 initial: #stale.
		marker := SharedStorage size: 1 initial: #entry.
		self assert: #notChosen equals: (self
			invalidate: cell
			before: [ Task execute: [ ConformanceRestartTransferTest choose: place reading: cell marking: marker ] ]
			named: (#writeBeforeCommit , place) asSymbol).
		self assert: #entry equals: (marker at: 1).
		self assert: 1 equals: (self arrivalsAt: #blockRan).
		self assert: 2 equals: (self arrivalsAt: #atomicEntered).
		self assert: 1 equals: (self arrivalsAt: #atomicCommitted) ]
]

{ #category : #'tests - evidence' }
ConformanceRestartTransferTest >> testWhatTheInnerChildReadIsEvidenceForAReplacedTransfer [
	<conforms: 'F-34.3-657'>
	"§16.7.15, §18.5, order writeBeforeCommit657: the inner child read #stale and chose. The ensure:
	block of the child around it fails in the transfer's place, and the transaction's handler takes the
	failure and writes. That write depends on the inner child's read, so it is discarded when the read
	turns out invalid."
	| cell marker |
	cell := SharedStorage size: 1 initial: #stale.
	marker := SharedStorage size: 1 initial: #entry.
	self assert: #notChosen equals: (self
		invalidate: cell
		before: [ Task execute: [ ConformanceRestartTransferTest failWhileChoosingBy: cell marking: marker ] ]
		named: #writeBeforeCommit657).
	self assert: #entry equals: (marker at: 1).
	self assert: 1 equals: (self arrivalsAt: #handlerRan).
	self assert: 0 equals: (self arrivalsAt: #blockRan).
	self assert: 2 equals: (self arrivalsAt: #atomicEntered)
]

{ #category : #tasks }
ConformanceRestartTransferTest class >> chooseWithWhatIsReadIn: aCell log: aLog [
	"The transaction reads aCell, is held at #heldTransfer, and leaves by a restart with what it read."
	| answer |
	Processor activeProcess name: 'chooser'.
	answer := [ Transaction atomic: [
			[ Error signal ] on: Error do: [ :e | | read |
				read := aCell at: 1.
				Checkpoint reach: #heldTransfer.
				e invokeRestart: #use with: read ] ] ]
		withRestart: #use
		do: [ :given | ConformanceTransactionCase note: #blockRan. given ].
	ConformanceTransactionCase logEntry: answer in: aLog.
	^ #done
]

{ #category : #'tests - evidence' }
ConformanceRestartTransferTest >> testATransferOutOfAnInvalidAttemptIsRetried [
	"§18.5, §16.7.13, order choiceOfAnInvalidAttempt: the cell is written between the read and the choice,
	so the argument has no valid execution behind it. The attempt is retried at its boundary and the
	transfer goes with it; the restart's block runs once, for the second attempt's choice."
	| cell log script var task |
	cell := SharedStorage size: 1 initial: #stale.
	log := self newLog.
	script := ScheduleScript named: #choiceOfAnInvalidAttempt.
	script checkpoint: #heldTransfer for: 'chooser' occurrence: 1.
	script checkpoint: #cellWritten.
	script order: #cellWritten before: #heldTransfer.
	self runSchedule: script during: [
		task := Task execute: [ ConformanceRestartTransferTest chooseWithWhatIsReadIn: cell log: log ].
		self waitUntil: [ self isProcessNamed: 'chooser' waitingOn: #checkpoint ].
		cell at: 1 put: #current.
		Checkpoint reach: #cellWritten.
		self assert: #done equals: task observation value ].
	self assert: { #current } equals: (self entriesOf: log).
	self assert: 1 equals: (self arrivalsAt: #blockRan).
	self assert: 2 equals: (self arrivalsAt: #atomicEntered).
	self assert: 1 equals: (self arrivalsAt: #atomicRetrying).
	self assert: 1 equals: (self arrivalsAt: #atomicRolledBack)
]
