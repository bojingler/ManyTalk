"The offer point of a signal that is about to end the body of a task scope (spec §10.8, §19.12.4; ADR-041 A):
'Before the body fails, the signal has the offer point that it would have if it ended the process. An answer or
a plan entry that is applied there continues the body. The scope failure is a signal of its own, with its own
offer point.' The supervising process, or the plan, of the process that runs the scope is asked, before a handler
outside the scope that takes the ScopeFailure.

failingScopeIn: is the usual body: a restart in the scope, #inside, and one around it, #outside. declineAll: tells
what a supervised task has asked in turn, each offer by the class of its exception and the names it lists, as in
'InvalidArgument inside outside'."
Class {
	#name : #ConformanceScopeBodyOfferTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceScopeBodyOfferTest class >> failingScopeIn: aLog [
	"See the class comment. aLog says #asked before the signal, #unwound when the protected block is left, and
	#wentOn when the body goes on. Class-side, so that a task need not capture the test case."
	^ [ TaskScope run: [ :scope |
			| given |
			given := [ [ self logEntry: #asked in: aLog. InvalidArgument signal: 'the body' ]
				ensure: [ self logEntry: #unwound in: aLog ] ]
					withRestart: #inside
					offering: { #value -> #completedValue }
					do: [ :value | value ].
			self logEntry: #wentOn in: aLog.
			given ] ]
				withRestart: #outside
				offering: #()
				do: [ #outside ]
]

{ #category : #fixtures }
ConformanceScopeBodyOfferTest class >> asking: aName do: aBlock [
	"aBlock's value, or aName where the restart of that name around it is chosen."
	^ aBlock withRestart: aName offering: #() do: [ aName ]
]

{ #category : #fixtures }
ConformanceScopeBodyOfferTest >> namesOf: anOffer [
	^ (anOffer description restarts collect: [ :each | each name ]) asArray
]

{ #category : #fixtures }
ConformanceScopeBodyOfferTest >> declineAll: aTask [
	"See the class comment."
	| seen var next |
	seen := OrderedCollection new.
	next := aTask awaitOutcomeOrOffer.
	[ next isKindOf: LiveOffer ] whileTrue: [
		seen add: ((self namesOf: next)
			inject: next description summary className asString
			into: [ :text :each | text , ' ' , each ]).
		next decline.
		next := aTask awaitOutcomeOrOffer ].
	^ seen asArray
]

{ #category : #fixtures }
ConformanceScopeBodyOfferTest >> offerOf: aTask [
	| offer |
	offer := aTask awaitOutcomeOrOffer.
	self assert: (offer isKindOf: LiveOffer).
	^ offer
]

{ #category : #tests }
ConformanceScopeBodyOfferTest >> testTheSupervisingProcessIsAskedBeforeTheBodyFails [
	<conforms: 'F-34.3-839'>
	"The restarts are those that the signal sees in the process, one around the scope included. Nothing has unwound
	while the offer waits, and the handler outside the scope has not been asked. An answer with the restart inside
	continues the body, and the scope answers its value. After a decline the body fails: the handler outside takes the
	scope failure, and nobody is asked again."
	{ [ :offer | offer answer: #inside with: 42 ] -> { 42. #(#asked #unwound #wentOn) }.
		[ :offer | offer decline ] -> { 'the body'. #(#asked #unwound #handled) } } do: [ :row |
			| log task offer |
			log := self newLog.
			task := Task executeSupervised: [
				[ ConformanceScopeBodyOfferTest failingScopeIn: log ]
					on: ScopeFailure
					do: [ :e |
						ConformanceStructuredCase logEntry: #handled in: log.
						e return: e cause messageText ] ].
			offer := self offerOf: task.
			self assert: #InvalidArgument equals: offer description summary className.
			self assert: #(#inside #outside) asArray equals: (self namesOf: offer).
			self assert: #(#asked) asArray equals: (self entriesOf: log).
			self assert: task observation isPending.
			row key value: offer.
			self assert: (row value at: 1) equals: task value.
			self assert: (row value at: 2) asArray equals: (self entriesOf: log) ]
]

{ #category : #tests }
ConformanceScopeBodyOfferTest >> testAPlanLetsTheBodyGoOn [
	"The plan of a task, a future, a callback and another scope's child, with the restart in the scope, and the one
	around it, which leaves the scope."
	{ (AnswerPlan on: InvalidArgument choose: #inside with: { 42 }) -> 42.
		(AnswerPlan on: InvalidArgument choose: #outside with: #()) -> #outside } do: [ :row |
			{ [ :plan :log | (Task execute: [ ConformanceScopeBodyOfferTest failingScopeIn: log ] answering: plan) value ].
				[ :plan :log | ([ ConformanceScopeBodyOfferTest failingScopeIn: log ] futureAnswering: plan) value ].
				[ :plan :log |
					(#(1) parallelCollect: [ :each | ConformanceScopeBodyOfferTest failingScopeIn: log ] answering: plan) at: 1 ].
				[ :plan :log | TaskScope run: [ :scope |
					(scope fork: [ ConformanceScopeBodyOfferTest failingScopeIn: log ] answering: plan) value ] ] } do: [ :way |
						| log |
						log := self newLog.
						self assert: row value equals: (way value: row key value: log).
						self
							assert: (row value == #outside ifTrue: [ #(#asked #unwound) ] ifFalse: [ #(#asked #unwound #wentOn) ]) asArray
							equals: (self entriesOf: log) ] ]
]

{ #category : #tests }
ConformanceScopeBodyOfferTest >> testARestartAroundTheScopeLeavesIt [
	"§5.5.4, §10.8: a transfer that leaves the body 'is treated as a valid non-local return'. The scope's child is not
	cancelled, and the transfer completes when it has settled."
	| flag done task |
	flag := self newFlag.
	done := self newLog.
	task := Task executeSupervised: [
		ConformanceScopeBodyOfferTest asking: #outside do: [
			TaskScope run: [ :scope |
				scope fork: [
					ConformanceStructuredCase waitForFlag: flag.
					ConformanceStructuredCase logEntry: #childDone in: done ].
				InvalidArgument signal ] ] ].
	(self offerOf: task) answer: #outside.
	10 timesRepeat: [ Processor yield ].
	self assert: task observation isPending.
	flag at: 1 put: 1.
	self assert: #outside equals: task value.
	self assert: #(#childDone) asArray equals: (self entriesOf: done)
]

{ #category : #tests }
ConformanceScopeBodyOfferTest >> testWithoutAnAnswererNothingChanges [
	"Neither supervised nor under a plan with an entry that applies: the scope fails with the error as its cause, and
	a handler outside the scope is not offered the error itself (§10.8)."
	{ nil.
		AnswerPlan on: KeyNotFound choose: #inside with: { 1 }.
		AnswerPlan on: InvalidArgument choose: #inside with: #().
		AnswerPlan on: InvalidArgument choose: #nowhere with: #() } do: [ :plan |
			| log body future |
			log := self newLog.
			body := [
				[ ConformanceScopeBodyOfferTest failingScopeIn: log ]
					on: Error
					do: [ :e | e return: e class name asSymbol -> e cause messageText ] ].
			future := plan isNil ifTrue: [ body future ] ifFalse: [ body futureAnswering: plan ].
			self assert: #ScopeFailure -> 'the body' equals: future value.
			self assert: #(#asked #unwound) asArray equals: (self entriesOf: log) ]
]

{ #category : #'tests - several signals' }
ConformanceScopeBodyOfferTest class >> scopeInAScope [
	^ self asking: #outside do: [
		TaskScope run: [ :outer |
			self asking: #between do: [
				TaskScope run: [ :inner | self asking: #inside do: [ InvalidArgument signal ] ] ] ] ]
]

{ #category : #'tests - several signals' }
ConformanceScopeBodyOfferTest >> testEachScopeFailureHasItsOwnOfferPoint [
	"A scope in a scope: the error, the inner scope's failure in the body of the outer one, and the outer's. Each is
	offered once, with the restarts that it sees."
	| body task |
	body := [ ConformanceScopeBodyOfferTest scopeInAScope ].
	task := Task executeSupervised: body.
	self
		assert: {
			'InvalidArgument inside between outside'.
			'ScopeFailure between outside'.
			'ScopeFailure outside' }
		equals: (self declineAll: task).
	self assert: #ScopeFailure equals: task observation awaitOutcome failureDescription className.
	#(#inside #between #outside) do: [ :name |
		self assert: name equals: (Task execute: body answering: (AnswerPlan on: InvalidArgument choose: name with: #())) value ].
	#(#between #outside) do: [ :name |
		self assert: name equals: (Task execute: body answering: (AnswerPlan on: ScopeFailure choose: name with: #())) value ]
]

{ #category : #'tests - several signals' }
ConformanceScopeBodyOfferTest >> testTheFailureOfAJoinHasOneOfferPointInTheBodyAndOneOutside [
	"§10.8: the failure that the scope's join has delivered leaves the body as itself. It is a signal in the body, and
	another one where the scope was run."
	| task |
	task := Task executeSupervised: [
		ConformanceScopeBodyOfferTest asking: #outside do: [
			TaskScope run: [ :scope |
				scope fork: [ InvalidArgument signal ].
				ConformanceScopeBodyOfferTest asking: #inside do: [ scope join ] ] ] ].
	self
		assert: { 'ScopeFailure inside outside'. 'ScopeFailure outside' }
		equals: (self declineAll: task).
	"'exit must not duplicate it as both a body failure and a second copy of the same child aggregate.'"
	self
		assert: #(#InvalidArgument) asArray
		equals: (task observation awaitOutcome failureDescription causes collect: [ :each | each className ]) asArray
]

{ #category : #'tests - several signals' }
ConformanceScopeBodyOfferTest >> testASupervisorThatDeclinedIsAskedAgainForTheScopeFailure [
	"§10.8: 'with the restarts that are then still live', the one around the scope. An answer to the second offer leaves
	the failure there."
	| log task |
	log := self newLog.
	self
		assert: { 'InvalidArgument inside outside'. 'ScopeFailure outside' }
		equals: (self declineAll: (Task executeSupervised: [ ConformanceScopeBodyOfferTest failingScopeIn: log ])).
	task := Task executeSupervised: [ ConformanceScopeBodyOfferTest failingScopeIn: log ].
	(self offerOf: task) decline.
	(self offerOf: task) answer: #outside.
	self assert: #outside equals: task value
]

{ #category : #'tests - several signals' }
ConformanceScopeBodyOfferTest class >> skip: anInteger [
	"The body of a scope signals anInteger times, each time with #skip on offer. So is one around the scope."
	^ self asking: #skip do: [
		TaskScope run: [ :scope |
			((1 to: anInteger) collect: [ :each | self asking: #skip do: [ InvalidArgument signal ] ]) asArray size ] ]
]

{ #category : #'tests - several signals' }
ConformanceScopeBodyOfferTest >> testAnEntryIsCountedOnce [
	"§19.12.6: an entry with the bound 2 answers two signals of the body. The third ends it, and for the scope failure
	the entry is used up as well, though it selects every Error."
	| plan |
	plan := AnswerPlan on: Error choose: #skip with: #() times: 2.
	self assert: 2 equals: ([ ConformanceScopeBodyOfferTest skip: 2 ] futureAnswering: plan) value.
	self
		assert: #ScopeFailure
		equals: ([ ConformanceScopeBodyOfferTest skip: 3 ] futureAnswering: plan) awaitOutcome failureDescription className
]

{ #category : #'tests - several signals' }
ConformanceScopeBodyOfferTest class >> signalInAScope: aClass [
	^ self asking: #outside do: [
		TaskScope run: [ :scope | self asking: #inside do: [ aClass new signal. #wentOn ] ] ]
]

{ #category : #'tests - several signals' }
ConformanceScopeBodyOfferTest >> testAnExceptionThatIsNoErrorIsNotOfferedTwice [
	"§10.8: such an exception is offered to the handlers outside the scope, and its default action decides. Where that
	gives up, the signal has reached its offer point; the scope failure that follows has another. Where it goes on,
	there is none."
	self
		assert: { 'TestFailure inside outside'. 'ScopeFailure outside' }
		equals: (self declineAll: (Task executeSupervised: [ ConformanceScopeBodyOfferTest signalInAScope: TestFailure ])).
	self
		assert: #taken
		equals: (Task executeSupervised: [
			[ ConformanceScopeBodyOfferTest signalInAScope: TestFailure ]
				on: TestFailure
				do: [ :e | e return: #taken ] ]) value.
	self assert: #wentOn equals: (Task executeSupervised: [ ConformanceScopeBodyOfferTest signalInAScope: Warning ]) value
]

{ #category : #'tests - forwarding' }
ConformanceScopeBodyOfferTest class >> forward: how [
	"A handler in the body of a scope forwards the body's error, with #near on offer around that."
	^ TaskScope run: [ :scope |
		self asking: #around do: [
			[ self asking: #at do: [ ZeroDivide signal ] ]
				on: ZeroDivide
				do: [ :e |
					e return: (self asking: #near do: [
						how == #pass ifTrue: [ e pass ] ifFalse: [
							how == #outer ifTrue: [ e outer ] ifFalse: [ e signal ] ] ]) ] ] ]
]

{ #category : #'tests - forwarding' }
ConformanceScopeBodyOfferTest >> testAHandlerInTheBodyForwardsTheError [
	"§19.12.4, the table: after pass the signal that the handler was handling is offered, with the restarts of its
	signal point; after outer, for a resumable error, and after signal the new one, with #near around it.
	The first is always the #resume of a ZeroDivide."
	{ #pass -> #(#at #around). #outer -> #(#near #at #around). #signal -> #(#near #at #around) } do: [ :row |
		| how |
		how := row key.
		self
			assert: { row value inject: 'ZeroDivide resume' into: [ :text :each | text , ' ' , each ] }
			equals: (self declineAll: (Task executeSupervised: [ ConformanceScopeBodyOfferTest forward: how ])).
		row value do: [ :name |
			self
				assert: name
				equals: (Task
					execute: [ ConformanceScopeBodyOfferTest forward: how ]
					answering: (AnswerPlan on: ZeroDivide choose: name with: #())) value ] ]
]

{ #category : #'tests - forwarding' }
ConformanceScopeBodyOfferTest class >> passOutOfAScope [
	^ [ self asking: #at do: [ InvalidArgument signal ] ]
		on: InvalidArgument
		do: [ :e | e return: (self asking: #near do: [ TaskScope run: [ :scope | e pass ] ]) ]
]

{ #category : #'tests - forwarding' }
ConformanceScopeBodyOfferTest >> testAHandlerForwardsOutOfAScopeThatItHasOpened [
	"The error ends the body of the scope that it unwinds first, the one that the handler has opened. It is offered
	once all the same, and then the failure of that scope is: in the process, whose default action comes first, and
	in the body of another scope."
	{ [ ConformanceScopeBodyOfferTest passOutOfAScope ].
		[ TaskScope run: [ :outer | ConformanceScopeBodyOfferTest passOutOfAScope ] ] } do: [ :body |
			self
				assert: { 'InvalidArgument at'. 'ScopeFailure near at' }
				equals: (self declineAll: (Task executeSupervised: body)) ]
]

{ #category : #'tests - cleanup blocks' }
ConformanceScopeBodyOfferTest class >> failWithACleanupBlock [
	"The cleanup block of a failing body signals too, with #tidy on offer."
	^ self asking: #outside do: [
		TaskScope run: [ :scope |
			self asking: #inside do: [
				[ InvalidArgument signal: 'the body' ]
					ensure: [ self asking: #tidy do: [ KeyNotFound signal: 'the cleanup' ] ] ] ] ]
]

{ #category : #'tests - cleanup blocks' }
ConformanceScopeBodyOfferTest >> testAnErrorInACleanupBlockOfTheFailingBody [
	"§10.8: the restarts of the body have ended when its exit has begun, those outside the scope 'stay in force'. An
	answer continues the cleanup block, and the body fails with the first error; without one the second takes its
	place."
	| causeOf |
	self
		assert: {
			'InvalidArgument inside outside'.
			'KeyNotFound tidy outside'.
			'ScopeFailure outside' }
		equals: (self declineAll: (Task executeSupervised: [ ConformanceScopeBodyOfferTest failWithACleanupBlock ])).
	causeOf := [
		[ ConformanceScopeBodyOfferTest failWithACleanupBlock ]
			on: ScopeFailure
			do: [ :e | e return: e cause messageText ] ].
	self assert: 'the cleanup' equals: causeOf future value.
	{ #tidy -> 'the body'. #outside -> #outside } do: [ :row |
		self
			assert: row value
			equals: (causeOf futureAnswering: (AnswerPlan on: KeyNotFound choose: row key with: #())) value ]
]

{ #category : #'tests - cleanup blocks' }
ConformanceScopeBodyOfferTest class >> cleanUpInAScope: aFlag log: aLog [
	"Run until cancelled. The cleanup block runs a scope whose body fails with #skip on offer."
	^ [ aFlag at: 1 put: 1. self spinUntilCancelled ] ensure: [
		TaskScope run: [ :scope |
			self logEntry: (self asking: #skip do: [ InvalidArgument signal ]) in: aLog ] ]
]

{ #category : #'tests - cleanup blocks' }
ConformanceScopeBodyOfferTest >> testAScopeInTheCleanupOfACancellation [
	"§19.12.4: 'Step 2 is omitted for a process whose cancellation control transfer is under way'; a plan is asked."
	| log start var task |
	log := self newLog.
	start := [ :aPlan | | flag started |
		flag := self newFlag.
		started := aPlan isNil
			ifTrue: [ Task executeSupervised: [ ConformanceScopeBodyOfferTest cleanUpInAScope: flag log: log ] ]
			ifFalse: [ Task execute: [ ConformanceScopeBodyOfferTest cleanUpInAScope: flag log: log ] answering: aPlan ].
		ConformanceStructuredCase waitForFlag: flag.
		started cancel.
		started ].
	task := start value: nil.
	self assert: #() asArray equals: (self declineAll: task).
	self assert: #ScopeFailure equals: task observation awaitOutcome failureDescription className.
	self assert: #() asArray equals: (self entriesOf: log).
	task := start value: (AnswerPlan on: InvalidArgument choose: #skip with: #()).
	self assert: task observation awaitOutcome isCancelled.
	self assert: #(#skip) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest class >> failBesideAChild: flags log: aLog [
	"A scope whose child runs on when the first of flags is set, and fails then if the second is. The body fails with
	#inside on offer, and asks for the child's result if it goes on. aLog is the child's: #running, then #finished or
	#unwound."
	^ TaskScope run: [ :scope |
		| child |
		child := scope fork: [
			[ self logEntry: #running in: aLog.
				self waitForFlag: (flags at: 1).
				((flags at: 2) at: 1) = 1 ifTrue: [ KeyNotFound signal: 'the child' ].
				self logEntry: #finished in: aLog.
				#ofTheChild ] ifCurtailed: [ self logEntry: #unwound in: aLog ] ].
		[ (aLog at: 1) = 0 ] whileTrue: [ Processor yield ].
		self asking: #inside do: [ InvalidArgument signal: 'the body' ].
		child value ]
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest >> newFlags [
	^ { SharedStorage size: 1 initial: 0. SharedStorage size: 1 initial: 0 } asReadOnlyCopy
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest >> testTheChildrenRunOnWhileTheOfferWaits [
	"§10.8: 'A body failure … requests cancellation of unfinished children', and the body has not failed yet. A child
	finishes meanwhile, and the body that goes on has its result."
	| flags log task offer |
	flags := self newFlags.
	log := self newLog.
	task := Task executeSupervised: [ ConformanceScopeBodyOfferTest failBesideAChild: flags log: log ].
	offer := self offerOf: task.
	(flags at: 1) at: 1 put: 1.
	self waitUntil: [ (self entriesOf: log) = #(#running #finished) asArray ].
	offer answer: #inside.
	self assert: #ofTheChild equals: task value
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest >> testADeclineCancelsTheChildren [
	| flags log task failure |
	flags := self newFlags.
	log := self newLog.
	task := Task executeSupervised: [ ConformanceScopeBodyOfferTest failBesideAChild: flags log: log ].
	self assert: { 'InvalidArgument inside' } equals: (self declineAll: task).
	failure := task observation awaitOutcome failureDescription.
	self assert: #ScopeFailure equals: failure className.
	self assert: #InvalidArgument equals: failure causes first className.
	self assert: #(#running #unwound) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest >> testAChildFailsWhileTheOfferWaits [
	"The offer stays: the child's failure ends the scope and not its body. The body goes on with the answer and meets the
	failure at the end of the scope at the latest; after a decline the scope failure has both."
	#(true false) do: [ :answered | | flags log task offer failure texts |
		flags := self newFlags.
		log := self newLog.
		task := Task executeSupervised: [ ConformanceScopeBodyOfferTest failBesideAChild: flags log: log ].
		offer := self offerOf: task.
		(flags at: 2) at: 1 put: 1.
		(flags at: 1) at: 1 put: 1.
		self waitUntil: [ (self entriesOf: log) = #(#running #unwound) asArray ].
		self assert: task observation isPending.
		answered ifTrue: [ offer answer: #inside ] ifFalse: [ offer decline ].
		failure := task observation awaitOutcome failureDescription.
		self assert: #ScopeFailure equals: failure className.
		texts := failure causes collect: [ :each | each messageText ].
		self assert: (texts includes: 'the child').
		self assert: answered not equals: (texts includes: 'the body') ]
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest >> testACancellationOfTheOwnerWithdrawsTheOffer [
	"§19.12.10, §8.3: the request is delivered at the offer wait. The owner ends as cancelled, and its scope's child
	with it. An answer comes too late."
	| flags log task offer |
	flags := self newFlags.
	log := self newLog.
	task := Task executeSupervised: [ ConformanceScopeBodyOfferTest failBesideAChild: flags log: log ].
	offer := self offerOf: task.
	task cancel.
	self assert: task observation awaitOutcome isCancelled.
	self assert: #(#running #unwound) asArray equals: (self entriesOf: log).
	self assert: #OfferStateError equals: (ConformanceStructuredCase faultOf: [ offer answer: #inside ])
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest class >> answerAChildIn: aLog [
	"The owner of a scope answers its child's offer with a value that it fails to compute, #inTheHandler on offer."
	^ TaskScope run: [ :scope |
		| child |
		child := scope forkSupervised: [ ConformanceOfferTest askIn: aLog ].
		[ child value ] on: RestartOffered do: [ :offered |
			offered answer: #useValue with: (self asking: #inTheHandler do: [ InvalidArgument signal ]) ] ]
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest >> testAnErrorInTheHandlerOfAChildsOffer [
	"The owner of the scope answers its child, and fails there. The signal is one of the body: it is offered to the
	process that supervises the owner. The handler goes on with the answer, and the child's offer still waits."
	| log task offer |
	log := self newLog.
	task := Task executeSupervised: [ ConformanceScopeBodyOfferTest answerAChildIn: log ].
	offer := self offerOf: task.
	self assert: #(#inTheHandler) asArray equals: (self namesOf: offer).
	self assert: #(#asked) asArray equals: (self entriesOf: log).
	offer answer: #inTheHandler.
	self assert: #inTheHandler equals: task value
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest >> testAnErrorOfTheScriptAtTheOfferPointEndsTheBody [
	"An error at a checkpoint of the offer ends it and is not offered in its turn, as at the end of a process: the body
	fails with it. Where a handler in the body puts a signal in its place that goes on, the body fails with its own
	error. Nobody observes the process before it has ended: that would decline the offer, and a process that finds
	its offer declined as soon as it has posted it does not come to #offerPosted."
	#(#offerPoint #offerPosting #offerPosted) do: [ :point | | log script |
		log := self newLog.
		script := ScheduleScript named: point.
		script checkpoint: point.
		self runSchedule: script during: [ | first |
			first := [ ConformanceOfferTest ask: 'asking' in: log ] futureSupervised.
			self waitUntil: [ self isProcessNamed: 'asking' waitingOn: #offer ].
			{ false -> #InvalidSchedule. true -> #InvalidArgument } do: [ :row | | handled second |
				handled := row key.
				second := [ ConformanceScopeBodyOfferTest failHandlingTheScript: handled ] futureSupervised.
				self settle: second.
				self assert: row value equals: second value ].
			first awaitOutcomeOrOffer answer: #skip.
			self assert: #skipped equals: first value ] ]
]

{ #category : #'tests - while the offer waits' }
ConformanceScopeBodyOfferTest class >> failHandlingTheScript: aBoolean [
	"The class of the error that ends the body of a scope. If aBoolean, a handler in the body signals a Warning in the
	place of an InvalidSchedule and resumes that."
	^ [ TaskScope run: [ :scope |
			[ self asking: #inside do: [ InvalidArgument signal ] ]
				on: (aBoolean ifTrue: [ InvalidSchedule , Warning ] ifFalse: [ Warning ])
				do: [ :e |
					(e isKindOf: Warning) ifTrue: [ e resume: nil ].
					e resignalAs: (Warning new messageText: 'instead') ] ] ]
						on: ScopeFailure
						do: [ :e | e return: e cause class name asSymbol ]
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest class >> offerLeftBy: aBlock [
	"What the cause of the ScopeFailure that aBlock ends with has as its lapsed offer."
	^ [ aBlock value. #noFailure ] on: ScopeFailure do: [ :e | e return: e cause lapsedOffer ]
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest >> testTheCauseOfTheScopeFailureKeepsTheLapsedOffer [
	"§10.8: 'The scope failure contains the failure of the body, with its lapsed offer where it made one'. The offer says
	how it ended (§19.12.11), and it is the one that was pending."
	| log offer task pending other failure |
	log := self newLog.
	offer := ConformanceScopeBodyOfferTest offerLeftBy: [ ConformanceScopeBodyOfferTest failingScopeIn: log ].
	self assert: #unanswered equals: offer disposition.
	self assert: #(#inside #outside) asArray equals: (offer restarts collect: [ :each | each name ]) asArray.
	self assert: #InvalidArgument equals: offer summary className.
	self assert: 'the body' equals: offer summary messageText.
	task := Task executeSupervised: [
		ConformanceScopeBodyOfferTest offerLeftBy: [ ConformanceScopeBodyOfferTest failingScopeIn: log ] ].
	pending := self offerOf: task.
	pending decline.
	self assert: #declined equals: task value disposition.
	self assert: (task value isSameOfferAs: pending description).
	"The end of the scope that supervises it closes the channel."
	other := self newLog.
	failure := [ TaskScope run: [ :scope |
			scope forkSupervised: [
				Processor activeProcess name: 'asking108'.
				ConformanceStructuredCase
					logEntry: (ConformanceScopeBodyOfferTest offerLeftBy: [
						TaskScope run: [ :inner | ConformanceScopeBodyOfferTest asking: #inside do: [ InvalidArgument signal ] ] ]) disposition
					in: other ].
			ConformanceOfferEndingTest waitForOfferOf: 'asking108' ].
		nil ] on: ScopeFailure do: [ :e | e return: e ].
	self assert: failure isNil.
	self assert: #(#abandoned) asArray equals: (self entriesOf: other)
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest >> testTheOfferBelongsToTheCauseAlone [
	"§10.8: 'The offer belongs to that entry, beside those of failed children.' The scope failure has none of its own, a
	child's failure has its own, and a body that had nothing on offer has left none."
	| failure |
	failure := [ TaskScope run: [ :scope |
			| child |
			child := scope fork: [ ConformanceScopeBodyOfferTest asking: #ofTheChild do: [ KeyNotFound signal ] ].
			[ child outcome isNil ] whileTrue: [ Processor yield ].
			ConformanceScopeBodyOfferTest asking: #ofTheBody do: [ InvalidArgument signal ] ] ]
				on: ScopeFailure
				do: [ :e | e return: e ].
	self assert: failure lapsedOffer isNil.
	self assert: #(#ofTheBody) asArray equals: (failure cause lapsedOffer restarts collect: [ :each | each name ]) asArray.
	self
		assert: #(#ofTheChild) asArray
		equals: (failure failures first lapsedOffer restarts collect: [ :each | each name ]) asArray.
	{ [ TaskScope run: [ :scope | InvalidArgument signal ] ].
		[ TaskScope run: [ :scope | [ InvalidArgument signal ] withRestart: #local do: [ nil ] ] ].
		[ [ TaskScope run: [ :scope | InvalidArgument signal ] ] withRestart: #local do: [ nil ] ] } do: [ :body | | cause |
			cause := [ body value ] on: ScopeFailure do: [ :e | e return: e cause ].
			self assert: cause lapsedOffer isNil.
			self deny: cause isOfferOmitted ]
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest >> testTheWorkIsDoneAgainUnderAPlanOfTheLapsedOffer [
	"§19.12.11, 'Answered re-execution': the handler outside the scope runs the work again in a new process, under a plan
	made of what the body's failure had on offer."
	| log |
	log := self newLog.
	self
		assert: 7
		equals: ([ ConformanceScopeBodyOfferTest failingScopeIn: log ]
			on: ScopeFailure
			do: [ :failure |
				failure return: ([ ConformanceScopeBodyOfferTest failingScopeIn: log ]
					futureAnswering: (failure bodyFailure lapsedOffer planChoosing: #inside with: { 7 })) value ]).
	self
		assert: #(#asked #unwound #asked #unwound #wentOn) asArray
		equals: (self entriesOf: log)
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest >> testARestartAroundTheFailedScopeIsStillLive [
	"§19.12.11: 'A restart that the owner established outside a failed scope may still be live. A handler of the scope
	failure chooses it by name through that failure (§5.5.4), not through the lapsed offer.'"
	| log |
	log := self newLog.
	self
		assert: #outside
		equals: ([ ConformanceScopeBodyOfferTest failingScopeIn: log ]
			on: ScopeFailure
			do: [ :failure | | offer |
				offer := failure cause lapsedOffer.
				self assert: (offer includes: #outside).
				self
					assert: #OfferStateError
					equals: (ConformanceStructuredCase faultOf: [ offer answer: #outside ]).
				self assert: (failure hasRestart: #outside).
				self deny: (failure hasRestart: #inside).
				failure invokeRestart: #outside ])
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest >> testTheOfferLeavesTheProcessWithTheCause [
	"§19.11.9: the description of the scope failure describes its cause with the offer. Its own is the offer that the
	scope failure made. An exception that brings the offer of a transaction as the cause of another keeps it, too."
	| failure |
	failure := ([ ConformanceScopeBodyOfferTest asking: #outside do: [
		TaskScope run: [ :scope | ConformanceScopeBodyOfferTest asking: #inside do: [ InvalidArgument signal ] ] ] ]
			future awaitOutcome) failureDescription.
	self assert: #ScopeFailure equals: failure className.
	self assert: #(#outside) asArray equals: (failure lapsedOffer restarts collect: [ :each | each name ]) asArray.
	self
		assert: #(#inside #outside) asArray
		equals: (failure causes first lapsedOffer restarts collect: [ :each | each name ]) asArray.
	self assert: #unanswered equals: failure causes first lapsedOffer disposition.
	{ [ ConformanceScopeBodyOfferTest signalWithACauseFrom: #transaction ] future awaitOutcome failureDescription.
		[ Transaction atomic: [ ConformanceScopeBodyOfferTest signalWithACauseFrom: #child ] ]
			on: TransactionFailure
			do: [ :e | e return: e description ] } do: [ :later |
				self assert: later lapsedOffer isNil.
				self
					assert: #(#ofTheTransaction) asArray
					equals: (later causes first lapsedOffer restarts collect: [ :each | each name ]) asArray ]
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest class >> signalWithACauseFrom: aSymbol [
	"Signal an exception whose cause has left a transaction, or a closed child of one, where #ofTheTransaction was on
	offer."
	| body |
	body := [ self asking: #ofTheTransaction do: [ InvalidArgument signal ] ].
	[ aSymbol == #child ifTrue: [ Transaction atomicNested: body ] ifFalse: [ Transaction atomic: body ] ]
		on: InvalidArgument
		do: [ :e | ConformanceSchemaless signal: 'later' cause: e ]
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest >> testTheOfferOfATransactionGivesWay [
	"§19.12.11: 'When a failure crosses a further boundary, its description there retains the offer made at that boundary',
	or none. So it is at the end of a process, and so the failure of a scope's body has the offer that it made there,
	not the one that it brought out of a transaction."
	| names |
	names := [ :offer | offer isNil ifTrue: [ #none ] ifFalse: [ (offer restarts at: 1) name ] ].
	self
		assert: #inTheTransaction
		equals: ([ ConformanceScopeBodyOfferTest failInATransaction: false ]
			on: InvalidArgument
			do: [ :e | e return: (names value: e lapsedOffer) ]).
	{ false -> #none. true -> #inTheBody } do: [ :row | | offering |
		offering := row key.
		self
			assert: row value
			equals: (names value: (ConformanceScopeBodyOfferTest offerLeftBy: [
				TaskScope run: [ :scope | ConformanceScopeBodyOfferTest failInATransaction: offering ] ])).
		self
			assert: row value
			equals: (names value: [ ConformanceScopeBodyOfferTest failInATransaction: offering ]
				future awaitOutcome failureDescription lapsedOffer) ]
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest class >> failInATransaction: aBoolean [
	"An error leaves a transaction where #inTheTransaction was on offer. Around it #inTheBody is, if aBoolean."
	| failing |
	failing := [ Transaction atomic: [ self asking: #inTheTransaction do: [ InvalidArgument signal ] ] ].
	^ aBoolean ifTrue: [ self asking: #inTheBody do: failing ] ifFalse: [ failing value ]
]

{ #category : #'tests - the lapsed offer' }
ConformanceScopeBodyOfferTest >> testANewSignalOfTheCauseHasNotMadeItsOffer [
	"Taken out of the scope failure and signalled again, the exception shows no offer: the one it had belongs to the signal
	that ended the body. A transaction that is discarded takes the new signal back, and the exception has its offer
	again. Another scope that it ends leaves the offer made there."
	| cause failing |
	failing := [ TaskScope run: [ :scope | ConformanceScopeBodyOfferTest asking: #inside do: [ InvalidArgument signal ] ] ].
	cause := [ failing value ] on: ScopeFailure do: [ :e | e return: e cause ].
	self assert: (cause lapsedOffer includes: #inside).
	[ Transaction atomic: [
		[ cause signal ] on: InvalidArgument do: [ :e |
			self assert: e lapsedOffer isNil.
			KeyNotFound signal ] ] ] on: KeyNotFound do: [ :e | e return: nil ].
	self assert: (cause lapsedOffer includes: #inside).
	[ cause signal ] on: InvalidArgument do: [ :e |
		self assert: cause == e.
		self assert: e lapsedOffer isNil.
		e return: nil ].
	self assert: cause lapsedOffer isNil.
	[ TaskScope run: [ :scope | ConformanceScopeBodyOfferTest asking: #again do: [ cause signal ] ] ]
		on: ScopeFailure
		do: [ :e | e return: nil ].
	self assert: #(#again) asArray equals: (cause lapsedOffer restarts collect: [ :each | each name ]) asArray.
	"What a boundary has made keeps its offer, as before."
	[ Transaction atomic: [ ConformanceScopeBodyOfferTest asking: #inside do: [ InvalidArgument signal ] ] ]
		on: InvalidArgument
		do: [ :e | [ e signal ] on: InvalidArgument do: [ :again |
			self assert: (again lapsedOffer includes: #inside).
			again return: nil ] ]
]

{ #category : #'tests - the failure of the body' }
ConformanceScopeBodyOfferTest >> testTheScopeFailureDescribesTheFailureOfItsBody [
	"§10.8: 'The scope failure contains the failure of the body, with its lapsed offer where it made one (§19.12.11). The
	offer belongs to that entry, beside those of failed children.' bodyFailure is that entry as a description. The cause
	is the exception itself, and a further signal of it clears the offer there."
	| failure body |
	failure := [ TaskScope run: [ :scope | | child |
			child := scope fork: [ ConformanceScopeBodyOfferTest asking: #ofTheChild do: [ KeyNotFound signal ] ].
			[ child outcome isNil ] whileTrue: [ Processor yield ].
			ConformanceScopeBodyOfferTest asking: #ofTheBody do: [ InvalidArgument signal: 'the body' ] ] ]
				on: ScopeFailure
				do: [ :e | e return: e ].
	body := failure bodyFailure.
	self assert: #InvalidArgument equals: body className.
	self assert: 'the body' equals: body messageText.
	self deny: failure isBodyFailureOmitted.
	self assert: (failure cause lapsedOffer isSameOfferAs: body lapsedOffer).
	self assert: #(#ofTheBody) asArray equals: (body lapsedOffer restarts collect: [ :each | each name ]) asArray.
	self assert: 1 equals: failure failures size.
	self
		assert: #(#ofTheChild) asArray
		equals: (failure failures first lapsedOffer restarts collect: [ :each | each name ]) asArray.
	[ failure cause signal ] on: InvalidArgument do: [ :e | e return: nil ].
	self assert: failure cause lapsedOffer isNil.
	self assert: body == failure bodyFailure.
	self assert: (failure bodyFailure lapsedOffer includes: #ofTheBody)
]

{ #category : #'tests - the failure of the body' }
ConformanceScopeBodyOfferTest class >> failureOfAScopeSignalling: anException offering: aNameOrNil [
	"The failure of a scope whose body signals anException, with the restart aNameOrNil on offer."
	^ [ TaskScope run: [ :scope |
		aNameOrNil isNil
			ifTrue: [ anException signal ]
			ifFalse: [ self asking: aNameOrNil do: [ anException signal ] ] ] ]
				on: ScopeFailure
				do: [ :e | e return: e ]
]

{ #category : #'tests - the failure of the body' }
ConformanceScopeBodyOfferTest >> offersToldOf: aFailure [
	"The names of what the causes of aFailure had on offer, as its process describes it. What leaves a transaction says the
	same, and tells the failed children behind them."
	| names here outside |
	names := [ :description | (description causes collect: [ :each |
		each lapsedOffer isNil ifTrue: [ #none ] ifFalse: [ (each lapsedOffer restarts at: 1) name ] ]) asArray ].
	here := names value: (FailureDescription of: aFailure).
	outside := [ Transaction atomic: [ aFailure signal ] ]
		on: TransactionFailure
		do: [ :e | e return: (names value: e description) ].
	self assert: here equals: (outside copyFrom: 1 to: here size).
	^ here
]

{ #category : #'tests - the failure of the body' }
ConformanceScopeBodyOfferTest >> testADescriptionHasTheOfferOfItsOwnScope [
	"§10.8: 'The offer belongs to that entry'. The same exception ends one scope after the other. It shows what the last one
	had on offer, and each scope failure what its own body had, or nothing."
	| exception failures |
	exception := InvalidArgument new messageText: 'the body'; yourself.
	failures := { #first. nil. #third } collect: [ :name |
		ConformanceScopeBodyOfferTest failureOfAScopeSignalling: exception offering: name ].
	failures do: [ :each | self assert: exception == each cause ].
	self assert: (exception lapsedOffer includes: #third).
	self assert: #(#first) asArray equals: (self offersToldOf: (failures at: 1)).
	self assert: #(#none) asArray equals: (self offersToldOf: (failures at: 2)).
	self assert: #(#third) asArray equals: (self offersToldOf: (failures at: 3)).
	[ exception signal ] on: InvalidArgument do: [ :e | e return: nil ].
	self assert: exception lapsedOffer isNil.
	self assert: #(#first) asArray equals: (self offersToldOf: (failures at: 1)).
	self assert: #(#third) asArray equals: (self offersToldOf: (failures at: 3))
]

{ #category : #'tests - the failure of the body' }
ConformanceScopeBodyOfferTest >> testEveryScopeFailureInAChainHasItsOffer [
	"The failure of a scope ends the body of the next, three times. The outermost describes the others, the nearest first."
	| exception innermost middle outermost |
	exception := InvalidArgument new messageText: 'the body'; yourself.
	innermost := ConformanceScopeBodyOfferTest failureOfAScopeSignalling: exception offering: #first.
	middle := ConformanceScopeBodyOfferTest failureOfAScopeSignalling: innermost offering: #second.
	outermost := ConformanceScopeBodyOfferTest failureOfAScopeSignalling: middle offering: #third.
	self assert: #(#third #second #first) asArray equals: (self offersToldOf: outermost).
	{ exception. innermost. middle } do: [ :each | [ each signal ] on: Error do: [ :e | e return: nil ] ].
	self assert: exception lapsedOffer isNil.
	self assert: #(#third #second #first) asArray equals: (self offersToldOf: outermost).
	self
		assert: #(#third #second #first) asArray
		equals: (ConformanceScopeBodyOfferTest namesToldByAChild)
]

{ #category : #'tests - the failure of the body' }
ConformanceScopeBodyOfferTest class >> namesToldByAChild [
	"The same chain in a process that ends with it, after another signal of each exception."
	^ ([ | exception innermost middle outermost |
		exception := InvalidArgument new messageText: 'the body'; yourself.
		innermost := ConformanceScopeBodyOfferTest failureOfAScopeSignalling: exception offering: #first.
		middle := ConformanceScopeBodyOfferTest failureOfAScopeSignalling: innermost offering: #second.
		outermost := ConformanceScopeBodyOfferTest failureOfAScopeSignalling: middle offering: #third.
		{ exception. innermost. middle } do: [ :each | [ each signal ] on: Error do: [ :e | e return: nil ] ].
		outermost signal ] future awaitOutcome failureDescription causes
			collect: [ :each | (each lapsedOffer restarts at: 1) name ]) asArray
]

{ #category : #'tests - the failure of the body' }
ConformanceScopeBodyOfferTest >> testACauseThatAProgramSetsHasItsOwnOffer [
	"It is no failure of the body, whoever has made the failure that gets it."
	| brought |
	brought := [ Transaction atomic: [ ConformanceScopeBodyOfferTest asking: #ofTheTransaction do: [ InvalidArgument signal ] ] ]
		on: InvalidArgument
		do: [ :e | e return: e ].
	{ [ ConformanceScopeBodyOfferTest failureOfAScopeSignalling: (InvalidArgument new) offering: #skip ].
		[ [ TaskScope run: [ :scope | scope fork: [ InvalidArgument signal ]. scope join ] ] on: ScopeFailure do: [ :e | e return: e ] ].
		[ [ #(1) parallelCollect: [ :each | InvalidArgument signal ] ] on: CollectionFailure do: [ :e | e return: e ] ].
		[ ScopeFailure new ] } do: [ :make | | failure |
			failure := make value.
			failure cause: brought.
			self assert: brought == failure cause.
			self
				assert: #(#ofTheTransaction) asArray
				equals: (self offersToldOf: failure).
			(failure isKindOf: ScopeFailure) ifTrue: [
				self assert: failure bodyFailure isNil.
				self deny: failure isBodyFailureOmitted ] ]
]

{ #category : #'tests - the failure of the body' }
ConformanceScopeBodyOfferTest >> testTheFailureOfABodyWithoutAnOfferIsDescribedWhenAskedFor [
	"The cause says it all then, and nothing is described at the scope's exit. What is made later says what the exception
	is by then. A scope that fails by its children alone has no failure of its body."
	| failure ofAChild |
	failure := [ TaskScope run: [ :scope | InvalidArgument signal: 'signaled' ] ] on: ScopeFailure do: [ :e | e return: e ].
	self assert: 'signaled' equals: failure bodyFailure messageText.
	self assert: failure bodyFailure lapsedOffer isNil.
	failure cause messageText: 'later'.
	self assert: 'later' equals: failure bodyFailure messageText.
	ofAChild := [ TaskScope run: [ :scope | scope fork: [ InvalidArgument signal ]. scope join ] ]
		on: ScopeFailure
		do: [ :e | e return: e ].
	self assert: ofAChild bodyFailure isNil.
	self deny: ofAChild isBodyFailureOmitted
]
