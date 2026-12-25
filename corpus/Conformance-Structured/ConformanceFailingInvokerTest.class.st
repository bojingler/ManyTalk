"The invoker of a supervised collection or reduction handles the offer of one invocation, and fails there with
what nobody handles (spec §19.12.9, §5.4, §10.8; ADR-041 J.3). That leaves the operation, and it ends the body
around it, of the process or of a task scope. The operation's exit then lies in the middle of the end of that
body: its other invocations are settled there, and one of them may fail, which puts the operation's failure in
the place of the one that was leaving. The body has failed all the same. What it had established has ended, for
the operation's failure and for the cleanup blocks that remain.

ConformanceOfferEndingTest class >> run:telling: is the operation: one invocation asks, and the other runs until
it is cancelled, and fails then if there is a third flag."
Class {
	#name : #ConformanceFailingInvokerTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> flags: aBoolean [
	^ aBoolean
		ifTrue: [ {
			SharedStorage size: 1 initial: 0.
			SharedStorage size: 1 initial: 0.
			SharedStorage size: 1 initial: 0 } asReadOnlyCopy ]
		ifFalse: [ { SharedStorage size: 1 initial: 0. SharedStorage size: 1 initial: 0 } asReadOnlyCopy ]
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> failBy: aWay [
	"#passed: a handler here forwards it. #restart: a cleanup block on the way leaves the scope by a restart
	outside. #return: it signals what a handler outside takes, which leaves by ^. #inATransaction: a cleanup block on the way puts the failure of a transaction in its place, whose
	own collection has failed."
	aWay == #error ifTrue: [ ZeroDivide signal ].
	aWay == #noError ifTrue: [ TestFailure new signal ].
	aWay == #passed ifTrue: [ [ ZeroDivide signal ] on: ZeroDivide do: [ :e | e pass ] ].
	aWay == #restart ifTrue: [
		[ ZeroDivide signal ] ensure: [ [ Error signal ] on: Error do: [ :e | e invokeRestart: #outside ] ] ].
	aWay == #return ifTrue: [ [ ZeroDivide signal ] ensure: [ Notification signal ] ].
	[ ZeroDivide signal ] ensure: [
		Transaction atomic: [ #(1 2) parallelCollect: [ :each | KeyNotFound signal ] ] ]
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> body: anOperation by: aWay then: anEvent log: aLog [
	"The body that fails. Around the operation it has a handler for each failure that may follow, a restart, and
	two cleanup blocks, of which the first looks for the restart. anEvent: #invocationFails, the other
	invocation as it is cancelled; #cleanupFails, the second of these blocks; or #nothing. aLog gets what the
	first block finds, and #taken or #wentOn if the body comes back."
	| flags |
	flags := self flags: anEvent == #invocationFails.
	[ [ [ [ [ ConformanceOfferEndingTest run: anOperation telling: flags ] on: RestartOffered do: [ :offered |
		self failBy: aWay ] ]
			ensure: [ [ Error signal ] on: Error do: [ :e |
				self logEntry: ((e hasRestart: #within) ifTrue: [ #within ] ifFalse: [ #ended ]) in: aLog.
				e return: nil ] ] ]
			ensure: [ anEvent == #cleanupFails ifTrue: [ KeyNotFound signal ] ] ]
				on: StructuredFailure, KeyNotFound
				do: [ :e | self logEntry: #taken in: aLog. e return: nil ] ]
					withRestart: #within do: [ self logEntry: #within in: aLog ].
	self logEntry: #wentOn in: aLog.
	^ #wentOn
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> run: anOperation at: aPlace by: aWay then: anEvent log: aLog [
	"The body of a process, of a task scope, or of the handler of another collection's offer, which belongs to
	the body of the process."
	aPlace == #process ifTrue: [ ^ self body: anOperation by: aWay then: anEvent log: aLog ].
	aPlace == #scope ifTrue: [
		^ [ [ TaskScope run: [ :scope | self body: anOperation by: aWay then: anEvent log: aLog ] ]
			on: Notification do: [ :e | ^ #outside ] ]
				withRestart: #outside do: [ #outside ] ].
	^ [ ConformanceOfferEndingTest run: #collection telling: (self flags: false) ] on: RestartOffered do: [ :offered |
		self body: anOperation by: aWay then: anEvent log: aLog.
		offered answer: #skip ]
]

{ #category : #fixtures }
ConformanceFailingInvokerTest >> endOf: anOperation at: aPlace by: aWay then: anEvent log: aLog [
	"The classes of the failure that the process ends with and of its cause, or #value and what it answered."
	| outcome failure |
	outcome := [ ConformanceFailingInvokerTest
		run: anOperation at: aPlace by: aWay then: anEvent log: aLog ] future awaitOutcome.
	outcome isSucceeded ifTrue: [ ^ { #value. outcome value } ].
	outcome isCancelled ifTrue: [ ^ #cancelled ].
	failure := outcome failureDescription.
	^ { failure className. failure causes isEmpty ifFalse: [ failure causes first className ] }
]

{ #category : #fixtures }
ConformanceFailingInvokerTest >> assert: anOperation at: aPlace by: aWay then: anEvent endsWith: aSymbol [
	"The process ends with a failure of the class aSymbol, or with the scope's failure that contains it. The
	body's restart had ended for its cleanup block, and the body has not come back."
	| log ended |
	log := self newLog.
	ended := self endOf: anOperation at: aPlace by: aWay then: anEvent log: log.
	aPlace == #scope
		ifTrue: [ self assert: { #ScopeFailure. aSymbol } equals: ended ]
		ifFalse: [ self assert: aSymbol equals: ended first ].
	self assert: #(#ended) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceFailingInvokerTest >> testTheOperationsFailureTakesThePlaceAndTheBodyHasFailed [
	"§19.12.9: 'A failure established during that settlement replaces the transfer'. §5.4, §10.8: 'The handlers
	and restarts that were established in the body before the exit began have ended'."
	{ #collection -> #CollectionFailure. #reduction -> #ReductionFailure. #transfers -> #CollectionFailure } do: [ :row |
		#(#error #noError #passed #inATransaction) do: [ :way |
			#(#process #scope #handler) do: [ :place |
				self assert: row key at: place by: way then: #invocationFails endsWith: row value ] ] ]
]

{ #category : #tests }
ConformanceFailingInvokerTest >> testTheFailureGoesOnWhereNoInvocationFails [
	"It leaves the operation and ends the body. A cleanup block after the operation puts another failure in its
	place, which no handler of the body takes either."
	{ #error -> #ZeroDivide. #noError -> #TestFailure. #passed -> #ZeroDivide } do: [ :row |
		#(#process #scope #handler) do: [ :place |
			self assert: #collection at: place by: row key then: #nothing endsWith: row value.
			self assert: #collection at: place by: row key then: #cleanupFails endsWith: #KeyNotFound ] ]
]

{ #category : #tests }
ConformanceFailingInvokerTest >> testATransferInTheFailuresPlaceThroughTheOperation [
	"§10.8: a cleanup block in the handler leaves the scope by a restart outside, or a handler outside that has
	taken its signal by ^. That does not undo the end of the body, on the other side of the operation as well:
	neither for a cleanup block after it, nor for the operation's own failure."
	#(#restart #return) do: [ :way | | log |
		log := self newLog.
		self
			assert: { #value. #outside }
			equals: (self endOf: #collection at: #scope by: way then: #nothing log: log).
		self assert: #(#ended) asArray equals: (self entriesOf: log).
		self assert: #collection at: #scope by: way then: #cleanupFails endsWith: #KeyNotFound.
		self assert: #collection at: #scope by: way then: #invocationFails endsWith: #CollectionFailure ]
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> endInTheHandlerBy: aBlock whileAnotherWaitsFor: aFlag [
	"The other invocation is cancelled as aBlock leaves the handler, and its cleanup block waits for aFlag."
	| began |
	Processor activeProcess name: 'failingInvoker'.
	began := SharedStorage size: 1 initial: 0.
	^ [ #(0 1) parallelCollectSupervised: [ :each |
		each = 0
			ifTrue: [
				self waitForFlag: began.
				[ Error signal: 'asking' ] withRestart: #skip offering: #() do: [ 0 ] ]
			ifFalse: [ [ began at: 1 put: 1. self spinUntilCancelled ] ensure: [ self waitForFlag: aFlag ] ] ] ]
				on: RestartOffered
				do: [ :offered | aBlock value ]
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> cleanUpWithAWarningAfter: aBlock log: aLog [
	"The scope's body does aBlock and has a cleanup block whose Warning a handler outside the scope could take."
	^ [ TaskScope run: [ :scope |
		aBlock ensure: [ Warning signal. self logEntry: #cleanedUp in: aLog ] ] ]
			on: Warning
			do: [ :e | self logEntry: #asked in: aLog. e return: #asked ]
]

{ #category : #tests }
ConformanceFailingInvokerTest >> testACancellationDuringTheExitDoesNotReplaceTheFailure [
	"§8.9: 'An established failure takes precedence over cancellation accepted during the same structured
	operation'. The invoker has failed and waits in the operation's exit as it is cancelled. It ends by its
	failure, which retains the cancellation; from then on no handler of the process is asked."
	#(#process #scope) do: [ :place | | flag failing log owner failure |
		flag := self newFlag.
		failing := self newFlag.
		log := self newLog.
		owner := place == #process
			ifTrue: [ Task execute: [ ConformanceFailingInvokerTest
				endInTheHandlerBy: [ failing at: 1 put: 1. ZeroDivide signal ] whileAnotherWaitsFor: flag ] ]
			ifFalse: [ Task execute: [ ConformanceFailingInvokerTest
				cleanUpWithAWarningAfter: [ ConformanceFailingInvokerTest
					endInTheHandlerBy: [ failing at: 1 put: 1. ZeroDivide signal ] whileAnotherWaitsFor: flag ]
				log: log ] ].
		self class waitForFlag: failing.
		self waitUntil: [ self isProcessNamed: 'failingInvoker' waitingOn: #scope ].
		owner cancel.
		flag at: 1 put: 1.
		self settle: owner observation.
		failure := owner observation awaitOutcome failureDescription.
		self
			assert: (place == #process ifTrue: [ #ZeroDivide ] ifFalse: [ #ScopeFailure ])
			equals: failure className.
		self assert: failure retainsCancellation.
		self
			assert: (place == #process ifTrue: [ #() asArray ] ifFalse: [ #(#cleanedUp) asArray ])
			equals: (self entriesOf: log) ]
]

{ #category : #tests }
ConformanceFailingInvokerTest >> testAFailureInTheCancellationsPlaceThroughTheOperation [
	"§8.3, §8.5: the invoker is cancelled in the handler, whose cleanup block fails. The failure leaves the
	operation in the cancellation's place, and the handlers of the process have ended, for a cleanup block on
	the other side of the operation too."
	| flag started log owner failure |
	flag := self newFlag.
	started := self newFlag.
	log := self newLog.
	flag at: 1 put: 1.
	owner := Task execute: [ ConformanceFailingInvokerTest
		cleanUpWithAWarningAfter: [ ConformanceFailingInvokerTest
			endInTheHandlerBy: [
				[ started at: 1 put: 1. ConformanceFailingInvokerTest spinUntilCancelled ]
					ensure: [ ZeroDivide signal ] ]
			whileAnotherWaitsFor: flag ]
		log: log ].
	self class waitForFlag: started.
	owner cancel.
	self settle: owner observation.
	failure := owner observation awaitOutcome failureDescription.
	self assert: #ScopeFailure equals: failure className.
	self assert: failure retainsCancellation.
	self assert: #ZeroDivide equals: failure causes first className.
	self assert: #(#cleanedUp) asArray equals: (self entriesOf: log)
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> twoFlags [
	^ { SharedStorage size: 1 initial: 0. SharedStorage size: 1 initial: 0 } asReadOnlyCopy
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> invocation: isAsking flags: flags seeing: seen log: aLog failing: aBoolean [
	"One of two: it asks once the other has begun, or it is the other and runs until it is cancelled, between its
	two flags. Its cleanup block tells in aLog which of the flags seen are set within many turns, and then fails
	if aBoolean."
	isAsking ifTrue: [
		self waitForFlag: (flags at: 1).
		^ [ Error signal: 'asking' ] withRestart: #skip offering: #() do: [ 0 ] ].
	^ [ (flags at: 1) at: 1 put: 1. self spinUntilCancelled ] ensure: [
		(flags at: 2) at: 1 put: 1.
		seen do: [ :each | self logEntry: (ConformanceOfferEndingTest sees: each) in: aLog ].
		aBoolean ifTrue: [ KeyNotFound signal ] ]
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> run: anOperation flags: flags seeing: seen log: aLog failing: aBoolean [
	| plan |
	plan := CapturePlan supervised.
	anOperation == #reduction ifTrue: [ ^ #(1 2 3)
		parallelReduceFixed: [ :left :right |
			self invocation: left = 0 flags: flags seeing: seen log: aLog failing: aBoolean ]
		initial: 0
		under: plan ].
	anOperation == #transfers ifTrue: [ ^ #(0 1)
		parallelCollectTransfer: [ :each |
			self invocation: each = 0 flags: flags seeing: seen log: aLog failing: aBoolean ]
		under: plan ].
	^ #(0 1)
		parallelCollect: [ :each |
			self invocation: each = 0 flags: flags seeing: seen log: aLog failing: aBoolean ]
		under: plan
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> failInTheHandlerOf: anOperation by: aWay nested: isNested failing: aBoolean log: aLog child: childLog [
	"The body of a scope with a running child. The invoker of the operation fails in the handler of its offer,
	which has no cleanup block but with #errorWithCleanup. The operation's other invocation looks whether the scope's child ends. With
	isNested all that is in the handler of another collection's offer, and the invocation looks for the other
	one of that as well. The child would give up after many turns, and childLog says so."
	^ TaskScope run: [ :scope | | child around |
		child := self twoFlags.
		around := self twoFlags.
		scope fork: [
			[ (child at: 1) at: 1 put: 1.
			60000 timesRepeat: [ Processor yield ].
			self logEntry: #gaveUp in: childLog ] ensure: [ (child at: 2) at: 1 put: 1 ] ].
		self waitForFlag: (child at: 1).
		isNested
			ifFalse: [ self failInTheHandlerOf: anOperation by: aWay seeing: { child at: 2 } failing: aBoolean log: aLog ]
			ifTrue: [
				[ self run: #collection flags: around seeing: #() log: aLog failing: false ]
					on: RestartOffered
					do: [ :offered | self
						failInTheHandlerOf: anOperation
						by: aWay
						seeing: { child at: 2. around at: 2 }
						failing: aBoolean
						log: aLog ] ] ]
]

{ #category : #fixtures }
ConformanceFailingInvokerTest class >> failInTheHandlerOf: anOperation by: aWay seeing: seen failing: aBoolean log: aLog [
	^ [ self run: anOperation flags: self twoFlags seeing: seen asReadOnlyCopy log: aLog failing: aBoolean ]
		on: RestartOffered
		do: [ :offered |
			aWay == #noError ifTrue: [ TestFailure new signal ].
			aWay == #errorWithCleanup ifTrue: [ [ ZeroDivide signal ] ensure: [ nil ] ].
			ZeroDivide signal ]
]

{ #category : #tests }
ConformanceFailingInvokerTest >> testEverythingThatTheFailureLeavesIsAskedAsItBegins [
	"§10.8: 'A body failure ... requests cancellation of unfinished children', as the unwinding begins and
	whatever it meets first. Here that is the exit of an operation, which waits for an invocation, and that one
	for a child of the scope, or for an invocation of the operation around."
	#(#collection #reduction #transfers) do: [ :operation |
		#(#error #noError #errorWithCleanup) do: [ :way |
			#(false true) do: [ :nested | | log childLog outcome |
				log := self newLog.
				childLog := self newLog.
				outcome := [ ConformanceFailingInvokerTest
					failInTheHandlerOf: operation by: way nested: nested failing: false log: log child: childLog ]
						future awaitOutcome.
				self assert: #ScopeFailure equals: outcome failureDescription className.
				self
					assert: (nested ifTrue: [ #(true true) ] ifFalse: [ #(true) ]) asArray
					equals: (self entriesOf: log).
				self assert: 0 equals: (childLog at: 1) ] ] ]
]

{ #category : #tests }
ConformanceFailingInvokerTest >> testTheScopeAroundTheFailingOneIsNotAsked [
	"A handler between the two scopes takes the ScopeFailure, and the outer body goes on with its child."
	| log childLog |
	log := self newLog.
	childLog := self newLog.
	self assert: #(#taken false 42) asArray equals: (TaskScope run: [ :outer | | go child taken |
		go := self newFlag.
		child := outer fork: [ ConformanceFailingInvokerTest waitForFlag: go. 42 ].
		taken := [ self class
			failInTheHandlerOf: #collection by: #error nested: true failing: true log: log child: childLog ]
				on: ScopeFailure
				do: [ :e | e return: #taken ].
		go at: 1 put: 1.
		{ taken. outer isCancelled. child value } ]).
	self assert: #(true true) asArray equals: (self entriesOf: log).
	self assert: 0 equals: (childLog at: 1)
]

{ #category : #tests }
ConformanceFailingInvokerTest >> testAnAnswerForTheOperationsFailureFindsTheChildrenAsked [
	"The failure of an invocation takes the place of the invoker's and has an offer point of its own in the
	body, which has failed before (§10.8, §19.12.4). The supervisor chooses a restart around the scope for it,
	and the children have been asked all the same."
	| log childLog task var offer |
	log := self newLog.
	childLog := self newLog.
	task := Task executeSupervised: [
		[ ConformanceFailingInvokerTest
			failInTheHandlerOf: #collection by: #error nested: false failing: true log: log child: childLog ]
				withRestart: #outside offering: #() do: [ #outside ] ].
	offer := task awaitOutcomeOrOffer.
	self assert: #ZeroDivide equals: offer description summary className.
	offer decline.
	offer := task awaitOutcomeOrOffer.
	self assert: #CollectionFailure equals: offer description summary className.
	offer answer: #outside.
	self assert: #outside equals: task awaitOutcome value.
	self assert: #(true) asArray equals: (self entriesOf: log).
	self assert: 0 equals: (childLog at: 1)
]

{ #category : #tests }
ConformanceFailingInvokerTest >> testAPlanOfAnOuterScopeForTheOperationsFailureFindsThemAskedToo [
	"The same where the plan of a scope around chooses that restart (§19.12.4): its entry is for the operation's
	failure alone. The outer body goes on, its own scope not cancelled."
	| log childLog |
	log := self newLog.
	childLog := self newLog.
	self assert: #(#around false) asArray equals: (TaskScope
		run: [ :outer | | chosen |
			chosen := [ self class
				failInTheHandlerOf: #collection by: #error nested: false failing: true log: log child: childLog ]
					withRestart: #around offering: #() do: [ #around ].
			{ chosen. outer isCancelled } ]
		answering: (AnswerPlan on: CollectionFailure choose: #around with: #())).
	self assert: #(true) asArray equals: (self entriesOf: log).
	self assert: 0 equals: (childLog at: 1)
]
