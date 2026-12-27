"The default action of an exception that has crossed an abort boundary (spec §18.2, 'cannot continue the program as
if nothing had been lost'; ADR-019 L.1). It runs where no handler beyond takes the exception and no transaction
remains to be crossed. Where it returns, its value is discarded, and the expression of the outermost transaction
signals a TransactionFailure with the exception as its cause: a signal of its own. Where it ends the process, the
process ends with the exception itself. What a handler that has entered the transaction gets is
ConformanceHandlerTransferTest's.

Up to 0.10.0 atomic: answered the value of the default action, mostly nil, and the program went on."
Class {
	#name : #ConformanceCrossedDefaultActionTest,
	#superclass : #ConformanceTransactionCase,
	#category : 'Conformance-Transactions'
}

{ #category : #fixtures }
ConformanceCrossedDefaultActionTest class >> forward: anException inLayers: anInteger [
	"Signal anException in so many atomicNested: blocks, one in the other. A handler there passes it on."
	^ anInteger = 0
		ifTrue: [ [ anException signal ] on: anException class do: [ :e | e pass ] ]
		ifFalse: [ Transaction atomicNested: [ self forward: anException inLayers: anInteger - 1 ] ]
]

{ #category : #fixtures }
ConformanceCrossedDefaultActionTest class >> waitForever [
	"Until the task is cancelled."
	self note: #waiting.
	[ true ] whileTrue: [ Processor yield ]
]

{ #category : #fixtures }
ConformanceCrossedDefaultActionTest class >> warn: aText [
	^ (Warning new) messageText: aText; yourself
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testNothingGoesOnAfterALostTransaction [
	"The most ordinary case. An Exception of the class itself has no schema and arrives as a TransactionFailure."
	| cell run failure outcome |
	cell := SharedStorage size: 1 initial: 0.
	run := [ Transaction atomic: [ cell at: 1 put: 1. Exception new signal. 5 ]. self class note: #wentOn ].
	failure := run on: TransactionFailure do: [ :e | e return: e ].
	self assert: #(#Exception #descriptive #nonError) asArray equals: { failure tag. failure reason. failure origin }.
	self assert: 0 equals: (cell at: 1).
	outcome := [
		Transaction atomic: [ cell at: 1 put: 1. Exception new signal. 5 ].
		ConformanceCrossedDefaultActionTest note: #wentOn ] future.
	self assert: #TransactionFailure equals: outcome awaitOutcome failureDescription className.
	self assert: #TransactionFailure equals: ([ outcome value ] on: Error do: [ :e | e return: e class name asSymbol ]).
	self assert: 0 equals: (self arrivalsAt: #wentOn)
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testAForwardedWarningShowsItsMessageFirst [
	"The action runs, and the abort stays visible. An on: Error that did not match the Warning takes the failure,
	which cannot be resumed."
	| token failure |
	token := 'lost ' , (Array new: 1) identityHash printString , '-' , self identityHash printString.
	failure := [ Transaction atomic: [
		ConformanceCrossedDefaultActionTest forward: (ConformanceCrossedDefaultActionTest warn: token) inLayers: 0 ] ]
			on: Error
			do: [ :e |
				self assert: (Transcript contents includesSubstring: 'Warning: ' , token).
				self deny: e isResumable.
				self should: [ e resume: 1 ] raise: TransactionBoundaryError.
				e return: e ].
	self assert: TransactionFailure equals: failure class.
	self assert: #defaultActionReturned equals: failure reason.
	self assert: #Warning equals: failure tag.
	self assert: #nonError equals: failure origin.
	self assert: nil equals: failure description.
	self assert: Warning equals: failure cause class.
	self assert: token equals: failure cause messageText
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testOnlyTheOutermostTransactionRunsItAndFails [
	"'An enclosing transaction does not run it, and the exception crosses that boundary as well.' What the action
	signals is searched from the outermost expression."
	0 to: 3 do: [ :layers | | start failure |
		start := self markTraceStart.
		failure := [ [
			Transaction atomic: [
				[ ConformanceCrossedDefaultActionTest forward: ConformanceSignallingException new inLayers: layers ]
					on: TransactionFailure
					do: [ :e | self class note: #within. e return: nil ].
				self class note: #within ] ]
				on: Notification
				do: [ :e | self class note: (Transaction isActive ifTrue: [ #within ] ifFalse: [ #action ]). e resume: nil ] ]
					on: TransactionFailure
					do: [ :e | e return: e ].
		self assert: ConformanceSignallingException equals: failure cause class.
		self assert: 1 equals: (self arrivalsAt: #action since: start).
		self assert: 0 equals: (self arrivalsAt: #within since: start) ]
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testAHandlerInTheOuterTransactionTakesIt [
	"§18.1: 'and that no handler here accepts'. With one, only the nested transaction is lost."
	| cell |
	cell := SharedStorage size: 2 initial: 0.
	self assert: #taken equals: (Transaction atomic: [
		cell at: 1 put: 1.
		[ Transaction atomicNested: [
			cell at: 2 put: 2.
			ConformanceCrossedDefaultActionTest forward: (ConformanceCrossedDefaultActionTest warn: 'taken') inLayers: 1 ] ]
				on: Warning
				do: [ :e | e return: #taken ] ]).
	self assert: #(1 0) asArray equals: { cell at: 1. cell at: 2 }
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testAnActionThatEndsTheProcessEndsItWithTheExceptionItself [
	#(0 1) do: [ :layers |
		self assert: #ZeroDivide equals: [ Transaction atomic: [
			ConformanceCrossedDefaultActionTest forward: ZeroDivide new inLayers: layers ] ]
				future awaitOutcome failureDescription className ]
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testAnExceptionThatTakesItselfOutside [
	"Its own signal has a handler, which accepts it beyond the boundary: no default action runs, and the
	transaction's expression has the handler's value."
	self assert: #taken equals: (Transaction atomic: [ ConformanceGuardedSignal signal: 'taken outside'. 5 ]).
	self assert: #ConformanceGuardedSignal equals: ([ Transaction atomic: [ ConformanceGuardedSignal signal: 'passed'. 5 ] ]
		on: TransactionFailure
		do: [ :e | e return: e tag ])
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testAnActionThatIsLeftLosesNothing [
	"'Where the default action returns, its value is discarded.' A handler in the exception's own signal leaves the
	action, by a completion or by a restart, and the value of the transaction's expression is its own. Where the
	action has returned, the expression fails, whatever that signal answers."
	#('' 'passes ') do: [ :before |
		#('returns' 'restarts') do: [ :way |
			self assert: #taken equals: (Transaction atomic: [ ConformanceLeavingSignal signal: before , way. 5 ]) ].
		self assert: #ConformanceLeavingSignal equals: ([ Transaction atomic: [ ConformanceLeavingSignal signal: before , 'goes on'. 5 ] ]
			on: TransactionFailure
			do: [ :e | e return: e cause class name asSymbol ]) ]
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testAPassDuringOrAfterASecondSignalLosesItToo [
	"§5.5.5, §18.2: the handler signals the exception again, and then passes it: in a cleanup block, when a failing
	task scope has ended that signal with its handler; or in a handler of what the default action of that signal
	signals. The pass is of the first signal, by which the exception has left the transaction, and nobody takes
	that one."
	| inCleanup inHandler |
	inCleanup := [ :e | TaskScope run: [ :scope |
		[ e signal ] on: e class do: [ :again | [ KeyNotFound signal ] ensure: [ e pass ] ] ] ].
	inHandler := [ :e | [ e signal ] on: Notification do: [ :other | e pass ] ].
	{ Notification -> inCleanup.
	Warning -> inCleanup.
	ConformanceSignallingException -> inCleanup.
	ConformanceSignallingException -> inHandler } do: [ :row | | cell failure |
		cell := SharedStorage size: 1 initial: 0.
		failure := [
			[ Transaction atomic: [
				cell at: 1 put: 1.
				ConformanceCrossedDefaultActionTest forward: row key new inLayers: 0 ] ]
				on: row key
				do: [ :e | row value value: e. #wentOn ] ]
					on: TransactionFailure
					do: [ :e | e return: e ].
		self assert: TransactionFailure equals: failure class.
		self assert: { #defaultActionReturned. row key } equals: { failure reason. failure cause class }.
		self assert: 0 equals: (cell at: 1) ]
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testAPassInACleanupBlockOfTheExceptionsOwnSignal [
	"The same by a handler that the class establishes in its signal. With 'signals' the cleanup block signals the
	exception anew: a signal of its own, which loses nothing, and the handler takes the exception then. Where another
	handler has forwarded it out of the transaction, the pass does not ask what that one has set up around, but the
	new signal does (§18.5)."
	| run |
	run := [ :text | ConformanceInsistingSignal signal: text. 5 ].
	#('passes' 'signals') do: [ :text | | answers |
		answers := {
			[ Transaction atomic: [ run value: text ] ].
			[ [ run value: text ]
				on: ConformanceInsistingSignal
				do: [ :e | e return: ([ Transaction atomic: [ e pass ] ]
					on: ConformanceInsistingSignal
					do: [ :between | between return: #between ]) ] ] }
				collect: [ :each | each on: TransactionFailure do: [ :e | e return: e tag ] ].
		self
			assert: (text = 'passes'
				ifTrue: [ { #ConformanceInsistingSignal. #ConformanceInsistingSignal } ]
				ifFalse: [ { #taken. #between } ])
			equals: answers ]
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testASecondSignalOfTheHandlerLosesNothing [
	"§5.5.5: the handler has taken the exception and signals it again. The value of the default action is that of this
	signal, and the handler goes on, also after a pass by the second handler: at once, or in a cleanup block of its
	block, where a return: that leaves no failing scope ends no handler."
	{ [ :e | e signal ].
	[ :e | [ e signal ] on: Notification do: [ :again | again pass ] ].
	[ :e | [ e signal ] on: Notification do: [ :again | [ again return: 1 ] ensure: [ e pass ] ] ].
	[ :e | [ TaskScope run: [ :scope |
		[ e signal ] on: Notification do: [ :again | [ KeyNotFound signal ] ensure: [ e signal ] ] ] ]
			on: ScopeFailure
			do: [ :failure | failure return: nil ] ] } do: [ :again |
				self assert: #wentOn equals: ([
					Transaction atomic: [ ConformanceCrossedDefaultActionTest forward: Notification new inLayers: 0 ] ]
						on: Notification
						do: [ :e | again value: e. e return: #wentOn ]) ]
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testANewSignalAfterTheEndOfTheFirstStaysInTheTransaction [
	"§18.1, §18.4: the exception has left the nested transaction, and its handler fails. That ends its signal with all
	else in the transaction. In a cleanup block the exception is signalled anew, the only signal that is live there.
	It is none that has left a transaction: its default action runs inside, and the failure goes on."
	| failure |
	failure := [
		Transaction atomic: [
			[ Transaction atomicNested: [ ConformanceCrossedDefaultActionTest forward: Notification new inLayers: 0 ] ]
				on: Notification
				do: [ :e | [ KeyNotFound signal: 'the first' ] ensure: [ self class note: #anew. e signal. self class note: #after ] ] ] ]
					on: Exception
					do: [ :e | e return: e ].
	self assert: KeyNotFound equals: failure class.
	self assert: { 1. 1 } equals: { self arrivalsAt: #anew. self arrivalsAt: #after }
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testTheFailureAcrossAProcess [
	"§19.8: the outcome of a future has the exception among the causes. Whoever asks for the value receives a
	failure whose tag names it; as with every exception, the reconstruction has no cause."
	| future cause |
	future := [ Transaction atomic: [
		ConformanceCrossedDefaultActionTest forward: (ConformanceCrossedDefaultActionTest warn: 'lost') inLayers: 1 ] ] future.
	cause := future awaitOutcome failureDescription causes first.
	self assert: { #Warning. 'lost' } equals: { cause className. cause messageText }.
	self
		assert: #(#defaultActionReturned #Warning nil) asArray
		equals: ([ future value ] on: TransactionFailure do: [ :e | e return: { e reason. e tag. e cause } ])
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testItReplacesACancellation [
	"§8.9: a cleanup block of a cancelled task fails, and with it the task, as after any other error there. The
	transaction lies in the cleanup block, or around it."
	{ [ [ ConformanceCrossedDefaultActionTest waitForever ] ensure: [
		Transaction atomic: [ ConformanceCrossedDefaultActionTest forward: Notification new inLayers: 0 ] ] ].
	[ Transaction atomic: [ [ ConformanceCrossedDefaultActionTest waitForever ] ensure: [
		ConformanceCrossedDefaultActionTest forward: Notification new inLayers: 0 ] ] ] } do: [ :run |
		| start task description |
		start := self markTraceStart.
		task := Task execute: run.
		[ (self arrivalsAt: #waiting since: start) > 0 ] whileFalse: [ Processor yield ].
		task cancel.
		description := task observation awaitOutcome failureDescription.
		self assert: #TransactionFailure equals: description className.
		self assert: #Notification equals: description causes first className ]
]

{ #category : #tests }
ConformanceCrossedDefaultActionTest >> testTheOfferIsThatOfTheFailure [
	"§19.12.4: the Warning reaches no offer point, for its default action returns. The TransactionFailure has one of
	its own, with the restarts around the transaction: for a plan that names it, and for the supervising process."
	| run answered task offer |
	run := [ [ Transaction atomic: [
		ConformanceCrossedDefaultActionTest forward: (ConformanceCrossedDefaultActionTest warn: 'offered') inLayers: 0 ] ]
			withRestart: #skip offering: #() do: [ #skipped ] ].
	answered := { TransactionFailure. Warning } collect: [ :class |
		(Task execute: run answering: (AnswerPlan on: class choose: #skip with: #())) observation awaitOutcome ].
	self assert: #skipped equals: answered first value.
	self assert: #TransactionFailure equals: answered last failureDescription className.
	task := Task executeSupervised: run.
	offer := task awaitOutcomeOrOffer.
	self assert: #TransactionFailure equals: offer description summary className.
	offer answer: #skip.
	self assert: #skipped equals: task awaitOutcomeOrOffer value
]
