"The rows of §34.3 on how an offer ends without an answer, or with one that comes too late (§19.12.8 to
§19.12.11; ADR-041 I.3, I.4, J.3): the child is cancelled (F-34.3-684, F-34.3-687, F-34.3-738,
F-34.3-739), a supervised collection is left through a handler (F-34.3-685, F-34.3-686, F-34.3-736),
the channel closes (F-34.3-737, F-34.3-740). Then the default action, which runs once and before the
offer, what an offer has to do with transactions (F-34.3-749, F-34.3-750), and that an answered
re-execution is a new one (F-34.3-751).

Where an offer waits decides how a cancellation ends it. askIn: of ConformanceOfferTest waits outside every
cleanup block, and the offer is withdrawn. cleanUpAskingIn: waits inside one, where no request is
delivered, and the offer is abandoned."
Class {
	#name : #ConformanceOfferEndingTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceOfferEndingTest class >> cleanUpAskingIn: aLog [
	"A body whose cleanup block signals a failure with #skip on offer, between two more cleanup blocks.
	aLog says #asked before the signal, and #inner and #outer as the other two run."
	^ [ [ #body ]
			ensure: [
				[ [ self logEntry: #asked in: aLog. Error signal: 'cleanup' ]
					withRestart: #skip offering: #() do: [ self logEntry: #skipped in: aLog ] ]
						ensure: [ self logEntry: #inner in: aLog ] ] ]
		ensure: [ self logEntry: #outer in: aLog ]
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> curtailAskingIn: aLog [
	"A body whose ifCurtailed: block signals a failure with #skip on offer, while a handler leaves the body."
	^ [ [ ZeroDivide signal ] ifCurtailed: [
		[ self logEntry: #asked in: aLog. Error signal: 'cleanup' ]
			withRestart: #skip offering: #() do: [ self logEntry: #skipped in: aLog ].
		self logEntry: #wentOn in: aLog ] ]
			on: ZeroDivide
			do: [ :e | e return: #handled ]
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> spinThenCleanUpAskingIn: aLog [
	"Run until cancelled; the cleanup block then does as cleanUpAskingIn:'s."
	^ [ self logEntry: #running in: aLog. self spinUntilCancelled ]
		ensure: [ self cleanUpAskingIn: aLog ]
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> waitForOfferOf: aString [
	"Yield until the process named aString waits for an answer."
	ConformanceOfferWakeTest waitUntil: aString waitsOn: #offer
]

{ #category : #fixtures }
ConformanceOfferEndingTest >> lapsedOfferOf: anOutcome [
	self assert: anOutcome isFailed.
	^ anOutcome failureDescription lapsedOffer
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> invocation: anInteger asking: aSymbol after: aFlag in: aLog [
	"The body of a supervised collection's callback, whose offers the handler leaves by. The first
	invocation asks at once, the second when aFlag is set, inside a cleanup block when aSymbol is
	#inCleanup, and the third runs until it is cancelled. aLog is the invocation's own."
	Processor activeProcess name: 'invocation', anInteger printString.
	anInteger = 1 ifTrue: [ ^ ConformanceOfferTest askIn: aLog ].
	anInteger = 3 ifTrue: [
		^ [ self spinUntilCancelled ] ensure: [ self logEntry: #unwound in: aLog ] ].
	self waitForFlag: aFlag.
	^ aSymbol == #inCleanup
		ifTrue: [ self cleanUpAskingIn: aLog ]
		ifFalse: [ ConformanceOfferTest askIn: aLog ]
]

{ #category : #fixtures }
ConformanceOfferEndingTest >> leaveWhileAnotherAsks: aSymbol logs: logs [
	"Leave a supervised collection by the handler of its first invocation's offer, with #left, once the
	second waits for an answer as aSymbol says. Answer #left, or the failure that took its place."
	| second |
	second := self newFlag.
	^ [ [ #(1 2 3) parallelCollectSupervised: [ :each |
				ConformanceOfferEndingTest
					invocation: each
					asking: aSymbol
					after: second
					in: (logs at: each) ] ]
			on: RestartOffered
			do: [ :offer |
				second at: 1 put: 1.
				ConformanceOfferEndingTest waitForOfferOf: 'invocation2'.
				offer return: #left ] ]
		on: CollectionFailure
		do: [ :failure | failure return: failure ]
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> run: anOperation telling: flags [
	"A supervised operation of two invocations. The first asks once the other has begun, which runs until it is
	cancelled. It sets the first flag as it begins and the second as it has ended. If there is a third one, its
	cleanup block then signals a failure."
	| plan |
	plan := CapturePlan supervised.
	anOperation == #reduction ifTrue: [ ^ #(1 2 3)
		parallelReduceFixed: [ :left :right | self askIf: left = 0 telling: flags ] initial: 0 under: plan ].
	anOperation == #transfers ifTrue: [
		^ #(0 1) parallelCollectTransfer: [ :each | self askIf: each = 0 telling: flags ] under: plan ].
	^ #(0 1) parallelCollect: [ :each | self askIf: each = 0 telling: flags ] under: plan
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> askIf: aBoolean telling: flags [
	aBoolean ifTrue: [
		self waitForFlag: (flags at: 1).
		^ [ Error signal: 'asking' ] withRestart: #skip offering: #() do: [ 0 ] ].
	^ [ (flags at: 1) at: 1 put: 1. self spinUntilCancelled ] ensure: [
		(flags at: 2) at: 1 put: 1.
		flags size = 3 ifTrue: [ Error signal: 'the cleanup of an invocation' ] ]
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> sees: aFlag [
	"Whether aFlag is set within many turns. A request that was not made shows as false and not as a wait for
	ever. The turns take some 300 ms: on a busy machine the one that sets the flag can lose its worker's core for
	more than the few that 20,000 turns took."
	1 to: 2000000 do: [ :turn |
		(aFlag at: 1) = 0 ifFalse: [ ^ true ].
		Processor yield ].
	^ false
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> end: aWay inTheHandlerOf: anOperation log: aLog started: aFlag [
	"In the body of a scope with a running child, the invoker of a supervised operation handles the offer of
	one invocation, and there it is cancelled or signals what nobody handles. aLog gets whether the handler's
	cleanup block sees the other invocation end, and the child."
	^ TaskScope run: [ :scope | | invocation child |
		invocation := { SharedStorage size: 1 initial: 0. SharedStorage size: 1 initial: 0 } asReadOnlyCopy.
		child := { SharedStorage size: 1 initial: 0. SharedStorage size: 1 initial: 0 } asReadOnlyCopy.
		scope fork: [ self askIf: false telling: child ].
		self waitForFlag: (child at: 1).
		[ self run: anOperation telling: invocation ] on: RestartOffered do: [ :offered |
			[ aFlag at: 1 put: 1.
			aWay == #error ifTrue: [ ZeroDivide signal ].
			aWay == #noError ifTrue: [ TestFailure new signal ].
			self spinUntilCancelled ] ensure: [
				self logEntry: (self sees: (invocation at: 2)) in: aLog.
				self logEntry: (self sees: (child at: 2)) in: aLog ] ] ]
]

{ #category : #fixtures }
ConformanceOfferEndingTest >> threeLogs [
	^ { self newLog. self newLog. self newLog } asReadOnlyCopy
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> supervise: aLog future: aCell thenEnd: aSymbol [
	"A supervising process: leave its supervised future in aCell and end once that waits for an answer, by
	returning (#returns), by a failure (#fails), or when it is cancelled (#cancelled)."
	aCell at: 1 put: [ ConformanceOfferTest ask: 'asking740' in: aLog ] futureSupervised.
	self waitForOfferOf: 'asking740'.
	aSymbol == #fails ifTrue: [ Error signal: 'the supervising process fails' ].
	aSymbol == #cancelled ifTrue: [ self spinUntilCancelled ].
	^ #returned
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> handleUntilCancelledLoggingIn: aLog future: aCell [
	"A supervising process whose offer handler runs until it is cancelled, and whose cleanup block there
	waits for the same future."
	| future |
	future := [ ConformanceOfferTest askIn: (SharedStorage size: 8 initial: 0) ] futureSupervised.
	aCell at: 1 put: future.
	[ future value ]
		on: RestartOffered
		do: [ :outer |
			[ self logEntry: #handling in: aLog. self spinUntilCancelled ]
				ensure: [
					[ future value ]
						on: RestartOffered
						do: [ :inner |
							self logEntry: #again in: aLog.
							inner answer: #skip ].
					self logEntry: #answered in: aLog ] ]
]

{ #category : #fixtures }
ConformanceOfferEndingTest >> leaveByReturning: aBlock [
	aBlock value: [ :offer | ^ #left ].
	^ #stayed
]

{ #category : #fixtures }
ConformanceOfferEndingTest >> assertSettled: logs since: aFootprint [
	"Every invocation has run its cleanup, and nothing of the operation is left in the ledger."
	| now asking |
	now := self ledgerFootprint.
	self assert: (self childrenOf: aFootprint) equals: (self childrenOf: now).
	self assert: (self scopesOf: aFootprint) equals: (self scopesOf: now).
	self assert: (self liveLeasesOf: aFootprint) equals: (self liveLeasesOf: now).
	asking := self entriesOf: (logs at: 1).
	self assert: (asking occurrencesOf: #asked) equals: (asking occurrencesOf: #unwound)
]

{ #category : #'tests - cancellation' }
ConformanceOfferEndingTest >> testACancellationAbandonsTheOfferOfACleanupBlock [
	<conforms: 'F-34.3-684'>
	"§19.12.10: 'No request is delivered to an offer wait inside a cleanup block (§8.4). The request abandons
	the offer there ... no answer or decline is accepted after it, and the signal proceeds as unhandled'."
	| log task offer outcome |
	log := self newLog.
	task := Task executeSupervised: [ ConformanceOfferEndingTest cleanUpAskingIn: log ].
	offer := task awaitOutcomeOrOffer.
	task cancel.
	self assert: #OfferStateError equals: (ConformanceStructuredCase faultOf: [ offer answer: #skip ]).
	self assert: #OfferStateError equals: (ConformanceStructuredCase faultOf: [ offer decline ]).
	outcome := task awaitOutcome.
	self assert: #abandoned equals: (self lapsedOfferOf: outcome) disposition.
	self assert: 'cleanup' equals: outcome failureDescription messageText.
	self assert: #(#asked #inner #outer) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - cancellation' }
ConformanceOfferEndingTest >> testTheBlockOfIfCurtailedOffersAsACleanupBlock [
	"§8.4: 'A cleanup block is the argument of ensure: or of ifCurtailed:'. Its offer is posted and answered,
	and a request that is recorded meanwhile abandons it and is not delivered in the block."
	| log var task offer outcome |
	log := self newLog.
	task := Task executeSupervised: [ ConformanceOfferEndingTest curtailAskingIn: log ].
	task awaitOutcomeOrOffer answer: #skip.
	self assert: #handled equals: task awaitOutcome value.
	self assert: #(#asked #skipped #wentOn) asArray equals: (self entriesOf: log).
	task := Task executeSupervised: [ ConformanceOfferEndingTest curtailAskingIn: log ].
	offer := task awaitOutcomeOrOffer.
	task cancel.
	self assert: #OfferStateError equals: (ConformanceStructuredCase faultOf: [ offer answer: #skip ]).
	outcome := task awaitOutcome.
	self assert: #abandoned equals: (self lapsedOfferOf: outcome) disposition.
	self assert: 'cleanup' equals: outcome failureDescription messageText
]

{ #category : #fixtures }
ConformanceOfferEndingTest >> assertACancellationBeforeTheAnswerWithdrawsTheOffer [
	"§19.12.10: 'Cancellation delivered to a process in an offer wait withdraws its offer. ... An answer
	racing with that delivery is ordered against it. Exactly one takes effect.' Order cancelThenAnswer: the
	answer fails, no restart is invoked, and the child ends as cancelled."
	| log task capability offer script |
	log := self newLog.
	task := Task executeSupervised: [ ConformanceOfferTest askIn: log ].
	capability := task cancellation.
	offer := task awaitOutcomeOrOffer.
	script := ScheduleScript named: #cancelThenAnswer.
	script checkpoint: #cancelled for: 'canceller738'.
	script checkpoint: #answering.
	script order: #cancelled before: #answering.
	self runSchedule: script during: [
		Task execute: [
			Processor activeProcess name: 'canceller738'.
			capability cancel.
			Checkpoint reach: #cancelled ].
		Checkpoint reach: #answering.
		self assert: #OfferStateError equals: (ConformanceStructuredCase faultOf: [ offer answer: #skip ]) ].
	self assert: task awaitOutcome isCancelled.
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - cancellation' }
ConformanceOfferEndingTest >> testAnAnswerAndACancellationAreOrdered [
	<conforms: 'F-34.3-738'>
	"Either the answer takes effect or it fails, never both."
	self assertACancellationBeforeTheAnswerWithdrawsTheOffer.
	self assertAnAnswerBeforeTheCancellationTakesEffect
]

{ #category : #fixtures }
ConformanceOfferEndingTest >> assertAnAnswerBeforeTheCancellationTakesEffect [
	"The other order. An answer that was accepted first is applied (§19.12.9: 'When it next runs, the
	offering process applies the answer'), and the request that follows finds no offer to withdraw. The
	child gets it at its next cancellation point: inside the restart's block here, or before the block has
	begun when the request follows at once (§8.2)."
	#(#inTheBlock #atOnce) do: [ :moment |
		| log task offer |
		log := self newLog.
		task := Task executeSupervised: [
			[ Error signal: 'no entry' ]
				withRestart: #skip
				offering: #()
				do: [
					ConformanceStructuredCase logEntry: #skipped in: log.
					ConformanceStructuredCase spinUntilCancelled ] ].
		offer := task awaitOutcomeOrOffer.
		offer answer: #skip.
		moment == #inTheBlock ifTrue: [ self waitUntil: [ (log at: 1) = 1 ] ].
		task cancel.
		self assert: #OfferStateError equals: (ConformanceStructuredCase faultOf: [ offer decline ]).
		self assert: task awaitOutcome isCancelled.
		moment == #inTheBlock ifTrue: [
			self assert: #(#skipped) asArray equals: (self entriesOf: log) ] ]
]

{ #category : #'tests - cancellation' }
ConformanceOfferEndingTest >> testARequestBeforeThePostingLeavesNothingToPost [
	"ADR-041 I.2, order cancelBeforePosting: the child has built its offer when the request comes. Outside
	every cleanup block the offer wait is a cancellation point, and the child ends as cancelled; inside one
	the offer lapses (§19.12.4: 'Step 2 is omitted ... inside a cleanup block for a process with a deferred
	cancellation request'). The supervising process gets an outcome in both cases."
	#(#outside #inCleanup) do: [ :place |
		| log var task script |
		log := self newLog.
		script := ScheduleScript named: #cancelBeforePosting.
		script checkpoint: #offerPosting for: 'asking738'.
		script checkpoint: #requested.
		script order: #requested before: #offerPosting.
		self runSchedule: script during: [
			| outcome |
			task := Task executeSupervised: [
				Processor activeProcess name: 'asking738'.
				place == #inCleanup
					ifTrue: [ ConformanceOfferEndingTest cleanUpAskingIn: log ]
					ifFalse: [ ConformanceOfferTest askIn: log ] ].
			self waitUntil: [ self isProcessNamed: 'asking738' waitingOn: #checkpoint ].
			task cancel.
			Checkpoint reach: #requested.
			outcome := task awaitOutcomeOrOffer.
			place == #inCleanup
				ifTrue: [ self assert: #unanswered equals: (self lapsedOfferOf: outcome) disposition ]
				ifFalse: [ self assert: outcome isCancelled ] ] ]
]

{ #category : #'tests - cancellation' }
ConformanceOfferEndingTest >> testACleanupBlockOfACancelledChildMakesNoLiveOffer [
	<conforms: 'F-34.3-687'>
	"§19.12.4: 'Step 2 is omitted for a process whose cancellation control transfer is under way'. Step 1 is
	not: an applicable plan entry is applied, the cleanup goes on, and the cancellation completes. Without
	one the offer lapses as unanswered, though the channel is open."
	| supervised var outcome |
	supervised := [ :plan :log |
		| task |
		task := Task
			execute: [ ConformanceOfferEndingTest spinThenCleanUpAskingIn: log ]
			under: plan.
		self waitUntil: [ (log at: 1) > 0 ].
		task cancel.
		outcome := task awaitOutcomeOrOffer.
		self assert: (outcome isKindOf: Outcome).
		self entriesOf: log ].
	self
		assert: #(#running #asked #inner #outer) asArray
		equals: (supervised value: CapturePlan supervised value: self newLog).
	self assert: #unanswered equals: (self lapsedOfferOf: outcome) disposition.
	self
		assert: #(#running #asked #skipped #inner #outer) asArray
		equals: (supervised
			value: CapturePlan supervised , (AnswerPlan on: Error choose: #skip with: #())
			value: self newLog).
	self assert: outcome isCancelled
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> forkLateIn: aScope log: aLog [
	"Fork the child of whileOneArrives: in aScope, and wait until it is held."
	aScope forkSupervised: [ ConformanceOfferTest ask: 'late' in: aLog ].
	ConformanceOfferWakeTest waitUntil: 'late' waitsOn: #checkpoint
]

{ #category : #fixtures }
ConformanceOfferEndingTest >> whileOneArrives: aBlock [
	"Evaluate aBlock with a log, and answer its value. The child that it forks with forkLateIn:log: is held
	where it has arrived at its offer point, past its last cancellation point, and has not looked at its
	channel. The script never releases it: the request for its cancellation ends the hold."
	| var result log script |
	log := self newLog.
	script := ScheduleScript named: #lateChild.
	script checkpoint: #offerPoint for: 'late'.
	script checkpoint: #afterTheEnd.
	script order: #afterTheEnd before: #offerPoint.
	self runSchedule: script during: [
		result := aBlock value: log.
		Checkpoint reach: #afterTheEnd ].
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: log).
	^ result
]

{ #category : #'tests - cancellation' }
ConformanceOfferEndingTest >> testAChildThatArrivesAfterItsScopeWasCancelledIsCancelled [
	"The scope's cancellation is requested, and its body ends and closes the channel, before the child looks
	at it. It ends as one whose offer was pending does (§19.12.10): as cancelled, not as a failure, which
	would take the place of the scope's own outcome. After the owner's cancel (§10.5), after its own
	cancellation, and after the failure of the body."
	self assert: #left equals: (self whileOneArrives: [ :log |
		TaskScope run: [ :scope |
			ConformanceOfferEndingTest forkLateIn: scope log: log.
			scope cancel.
			#left ] ]).
	self assert: (self whileOneArrives: [ :log |
		| owner |
		owner := Task execute: [
			TaskScope run: [ :scope |
				ConformanceOfferEndingTest forkLateIn: scope log: log.
				ConformanceStructuredCase spinUntilCancelled ] ].
		self waitUntil: [ self isProcessNamed: 'late' waitingOn: #checkpoint ].
		owner cancel.
		owner awaitOutcome ]) isCancelled.
	self assert: #('the body') asArray equals: (self whileOneArrives: [ :log |
		[ TaskScope run: [ :scope |
			ConformanceOfferEndingTest forkLateIn: scope log: log.
			Error signal: 'the body' ] ]
				on: ScopeFailure
				do: [ :failure |
					failure return: { failure cause messageText } , (failure failures collect: [ :each | each messageText ]) ] ])
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> threeAskingIn: aScope after: anInteger [
	"Fork three supervised children of aScope that give way anInteger times and then ask."
	3 timesRepeat: [
		aScope forkSupervised: [
			anInteger timesRepeat: [ Processor yield ].
			[ Error signal: 'no entry' ] withRestart: #skip offering: #() do: [ #skipped ] ] ]
]

{ #category : #'tests - cancellation' }
ConformanceOfferEndingTest >> testChildrenThatAskAsTheirScopeEnds [
	"The same without a script. The owner and its children give way a few times before the one cancels its
	scope, or is cancelled, and the others ask, so that the rounds meet the end of the scope at different
	places. Whichever comes first, no child fails: a cancelled scope ends without a failure (§10.5)."
	1 to: 30 do: [ :round |
		| ready owner |
		self assert: #left equals: (TaskScope run: [ :scope |
			ConformanceOfferEndingTest threeAskingIn: scope after: round \\ 3.
			round \\ 7 timesRepeat: [ Processor yield ].
			scope cancel.
			#left ]).
		ready := self newFlag.
		owner := Task execute: [
			TaskScope run: [ :scope |
				ConformanceOfferEndingTest threeAskingIn: scope after: round \\ 3.
				ready at: 1 put: 1.
				ConformanceStructuredCase spinUntilCancelled ] ].
		ConformanceStructuredCase waitForFlag: ready.
		round \\ 7 timesRepeat: [ Processor yield ].
		owner cancel.
		self assert: owner awaitOutcome isCancelled ]
]

{ #category : #'tests - cancellation' }
ConformanceOfferEndingTest >> testAnAnswerAfterTheScopesCancellationHasNoEffect [
	"§19.12.9: 'If the offer is no longer pending when the handler answers or declines through the condition,
	the operation has no effect and the condition resumes. The observation then reports the facility's
	outcome.' The owner cancels its scope in the handler (§10.5): the join returns when the child waited
	outside every cleanup block, and signals the child's failure when it waited inside one."
	{ #outside -> #joined. #inCleanup -> #cleanup } do: [ :each |
		| log place offered result |
		log := self newLog.
		place := each key.
		offered := OrderedCollection new.
		result := [ TaskScope run: [ :scope |
				scope forkSupervised: [
					place == #inCleanup
						ifTrue: [ ConformanceOfferEndingTest cleanUpAskingIn: log ]
						ifFalse: [ ConformanceOfferTest askIn: log ] ].
				[ scope join. #joined ]
					on: RestartOffered
					do: [ :offer |
						offered add: offer.
						scope cancel.
						offer answer: #skip ] ] ]
			on: ScopeFailure
			do: [ :failure |
				self assert: #abandoned equals: failure failures first lapsedOffer disposition.
				failure return: failure failures first messageText asSymbol ].
		self assert: each value equals: result.
		self assert: 1 equals: offered size.
		self deny: ((self entriesOf: log) includes: #skipped) ]
]

{ #category : #'tests - cancellation' }
ConformanceOfferEndingTest >> testAFailedSiblingCancelsAWaitingChild [
	<conforms: 'F-34.3-739'>
	"§19.12.10: 'an established sibling failure ... cancels a waiting child and withdraws its offer'. The
	owner is at no delivery point: the child settles without it, as cancelled."
	| log failing failure |
	log := self newLog.
	failing := self newFlag.
	failure := [ TaskScope run: [ :scope |
			| waiting |
			waiting := scope forkSupervised: [ ConformanceOfferTest ask: 'waiting739' in: log ].
			scope fork: [
				ConformanceStructuredCase waitForFlag: failing.
				Error signal: 'the sibling' ].
			ConformanceOfferEndingTest waitForOfferOf: 'waiting739'.
			failing at: 1 put: 1.
			self waitUntil: [ waiting isSettled ].
			self assert: waiting outcome isCancelled.
			scope join ] ]
		on: ScopeFailure
		do: [ :e | e return: e ].
	self assert: { 'the sibling' } equals: (failure failures collect: [ :each | each messageText ]) asArray.
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - leaving a collection' }
ConformanceOfferEndingTest >> testLeavingACollectionSettlesEveryInvocationFirst [
	<conforms: 'F-34.3-736'>
	"§19.12.9: 'Leaving a collection or reduction operation from an offer handler is exit from that
	operation. Unfinished invocations are cancelled, every accepted invocation settles, and authority returns
	before the transfer completes.' For a return, a non-local return and a retry; the retried operation is a
	new one, whose invocations start again."
	| before logs leave tries |
	before := self ledgerFootprint.
	logs := self threeLogs.
	leave := [ :exit |
		[ #(1 3) parallelCollectSupervised: [ :each |
				ConformanceOfferEndingTest
					invocation: each
					asking: #outside
					after: nil
					in: (logs at: each) ] ]
			on: RestartOffered
			do: exit ].
	self assert: #left equals: (leave value: [ :offer | offer return: #left ]).
	self assertSettled: logs since: before.
	self assert: #left equals: (self leaveByReturning: leave).
	self assertSettled: logs since: before.
	tries := OrderedCollection new.
	self
		assert: #left
		equals: (leave value: [ :offer |
			tries add: ((self entriesOf: (logs at: 1)) occurrencesOf: #asked).
			tries size < 3 ifTrue: [ offer retry ].
			offer return: #left ]).
	self assert: { 3. 4. 5 } equals: tries asArray.
	self assertSettled: logs since: before
]

{ #category : #'tests - leaving a collection' }
ConformanceOfferEndingTest >> testAnInvocationAboutToAskDoesNotReplaceTheTransfer [
	"The channel of a collection closes when 'its owning collection or reduction operation settles'
	(§19.12.10), not when the handler leaves. The second invocation stands at its offer point, past its last
	cancellation point, when the handler leaves and requests its cancellation. It finds the channel open
	and its request at the posting, and ends as cancelled. A closed channel would make it fail, and the
	failure would take the place of the handler's transfer. The script never releases the hold; the request
	ends it."
	| before logs second script |
	before := self ledgerFootprint.
	logs := self threeLogs.
	second := self newFlag.
	script := ScheduleScript named: #handlerLeavesBeforeTheOffer.
	script checkpoint: #offerPoint for: 'invocation2'.
	script checkpoint: #afterTheExit.
	script order: #afterTheExit before: #offerPoint.
	self runSchedule: script during: [
		self
			assert: #left
			equals: ([ #(1 2 3) parallelCollectSupervised: [ :each |
					ConformanceOfferEndingTest
						invocation: each
						asking: #outside
						after: second
						in: (logs at: each) ] ]
				on: RestartOffered
				do: [ :offer |
					second at: 1 put: 1.
					self waitUntil: [ self isProcessNamed: 'invocation2' waitingOn: #checkpoint ].
					offer return: #left ]).
		Checkpoint reach: #afterTheExit ].
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: (logs at: 2)).
	self assertSettled: logs since: before
]

{ #category : #'tests - leaving a collection' }
ConformanceOfferEndingTest >> testLeavingWithdrawsAnotherOffer [
	<conforms: 'F-34.3-686'>
	"§19.12.9, 'Offers that the exit ends', the first row: 'Withdrawn by the cancellation'; the invocation's
	outcome is 'Cancelled', and the handler's transfer 'Completes'."
	| before logs |
	before := self ledgerFootprint.
	logs := self threeLogs.
	self assert: #left equals: (self leaveWhileAnotherAsks: #outside logs: logs).
	self assertSettled: logs since: before.
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: (logs at: 2))
]

{ #category : #'tests - leaving a collection' }
ConformanceOfferEndingTest >> testAnotherOfferInACleanupBlockReplacesTheTransfer [
	<conforms: 'F-34.3-685'>
	"§19.12.9, the second row: 'Abandoned, because no request is delivered there (§8.4). The signal proceeds
	as unhandled'; the outcome is 'A failure, with the offer recorded as abandoned', and the transfer is
	'Replaced by the failure of the operation'."
	| before logs failure |
	before := self ledgerFootprint.
	logs := self threeLogs.
	failure := self leaveWhileAnotherAsks: #inCleanup logs: logs.
	self assert: (failure isKindOf: CollectionFailure).
	self assert: 1 equals: failure failures size.
	self assert: 'cleanup' equals: failure failures first messageText.
	self assert: #abandoned equals: failure failures first lapsedOffer disposition.
	self assertSettled: logs since: before.
	self assert: #(#asked #inner #outer) asArray equals: (self entriesOf: (logs at: 2))
]

{ #category : #'tests - leaving a collection' }
ConformanceOfferEndingTest >> testWhatEndsTheInvokerInItsHandlerCancelsTheOtherInvocations [
	"§8.6, §11.9.8 ('enclosing cancellation is accepted'), §19.12.9 ('Unfinished invocations are cancelled'): a
	cancellation that the invoker accepts in the handler of an offer, and a failure there that nobody handles,
	leave the operation and the body around it for certain. Both are asked before the handler's cleanup
	blocks run, which may wait for an invocation, or for a child of the scope."
	#(#collection #reduction #transfers) do: [ :operation |
		{ #cancelled -> nil. #error -> #ZeroDivide. #noError -> #TestFailure } do: [ :row |
			| log started owner outcome |
			log := self newLog.
			started := self newFlag.
			owner := Task execute: [
				ConformanceOfferEndingTest end: row key inTheHandlerOf: operation log: log started: started ].
			self class waitForFlag: started.
			row key == #cancelled ifTrue: [ owner cancel ].
			outcome := owner observation awaitOutcome.
			self assert: #(true true) asArray equals: (self entriesOf: log).
			row key == #cancelled
				ifTrue: [ self assert: outcome isCancelled ]
				ifFalse: [
					self assert: #ScopeFailure equals: outcome failureDescription className.
					self assert: row value equals: outcome failureDescription causes first className ] ] ]
]

{ #category : #'tests - closing' }
ConformanceOfferEndingTest >> testTheExitOfAScopesBodyAbandonsTheOffer [
	<conforms: 'F-34.3-737'>
	"§19.12.9: 'Implicit join is not a delivery point. Task-scope body exit closes the offer channels of the
	scope's children, so an offer still pending is then abandoned, and exit proceeds under §10.8'."
	| log offered failure |
	log := self newLog.
	offered := OrderedCollection new.
	failure := [ [ TaskScope run: [ :scope |
				scope forkSupervised: [ ConformanceOfferTest ask: 'asking737' in: log ].
				ConformanceOfferEndingTest waitForOfferOf: 'asking737'.
				#body ] ]
			on: RestartOffered
			do: [ :offer | offered add: offer. offer answer: #skip ] ]
		on: ScopeFailure
		do: [ :e | e return: e ].
	self assert: offered isEmpty.
	self assert: 1 equals: failure failures size.
	self assert: #abandoned equals: failure failures first lapsedOffer disposition.
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - closing' }
ConformanceOfferEndingTest >> testAfterTheExitOfAScopesBodyNoOfferIsMade [
	"§19.12.10: 'A child whose channel has closed makes no further live offers, and its later offer points
	lapse at once.' The child asks when its owner has parked in the exit; the offer was never pending, so
	it lapses as unanswered (§19.12.11)."
	| log script |
	log := self newLog.
	script := ScheduleScript named: #exitThenAsk.
	script checkpoint: #scopeJoinParked for: 'owner737' occurrence: 1.
	script checkpoint: #asks for: 'asking737'.
	script order: #scopeJoinParked before: #asks.
	self runSchedule: script during: [
		| owner outcome |
		owner := Task execute: [
			Processor activeProcess name: 'owner737'.
			TaskScope run: [ :scope |
				scope forkSupervised: [
					Processor activeProcess name: 'asking737'.
					Checkpoint reach: #asks.
					ConformanceOfferTest askIn: log ].
				#body ] ].
		outcome := owner awaitOutcome.
		self assert: outcome isFailed.
		self
			assert: #unanswered
			equals: outcome failureDescription causes first lapsedOffer disposition ]
]

{ #category : #'tests - closing' }
ConformanceOfferEndingTest >> testAFailureOfTheBodyWithdrawsTheOffer [
	<conforms: 'F-34.3-737'>
	"§19.12.10: 'a failure of the owning scope's body ... cancels a waiting child and withdraws its offer'.
	The cancellation comes before the closing (ADR-041, question 1), so the scope's failure has its cause
	and no failure of the child. The owner gets no offer on its way out."
	| log children offered failure |
	log := self newLog.
	children := OrderedCollection new.
	offered := OrderedCollection new.
	failure := [ [ TaskScope run: [ :scope |
				children add: (scope forkSupervised: [ ConformanceOfferTest ask: 'asking737' in: log ]).
				ConformanceOfferEndingTest waitForOfferOf: 'asking737'.
				Error signal: 'the body' ] ]
			on: RestartOffered
			do: [ :offer | offered add: offer. offer answer: #skip ] ]
		on: ScopeFailure
		do: [ :e | e return: e ].
	self assert: offered isEmpty.
	self assert: 'the body' equals: failure cause messageText.
	self assert: failure failures isEmpty.
	self assert: children first outcome isCancelled.
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - closing' }
ConformanceOfferEndingTest >> testAFailureOfTheBodyAbandonsTheOfferOfACleanupBlock [
	"§19.12.10, §8.4: no request is delivered inside a cleanup block. The child waits there when the body
	fails, so its offer is abandoned and not withdrawn, and the child fails beside the body."
	| log failure |
	log := self newLog.
	failure := [ TaskScope run: [ :scope |
			scope forkSupervised: [
				Processor activeProcess name: 'cleaning737'.
				ConformanceOfferEndingTest cleanUpAskingIn: log ].
			ConformanceOfferEndingTest waitForOfferOf: 'cleaning737'.
			Error signal: 'the body' ] ]
		on: ScopeFailure
		do: [ :e | e return: e ].
	self assert: 'the body' equals: failure cause messageText.
	self assert: { 'cleanup' } equals: (failure failures collect: [ :each | each messageText ]) asArray.
	self assert: #abandoned equals: failure failures first lapsedOffer disposition.
	self assert: #(#asked #inner #outer) asArray equals: (self entriesOf: log)
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> failIn: aLog [
	"A failure whose default action says #default in aLog, with #skip on offer."
	^ [ (ConformanceCountedFailure log: aLog) signal: 'counted' ]
		withRestart: #skip offering: #() do: [ #skipped ]
]

{ #category : #'tests - the default action' }
ConformanceOfferEndingTest >> testTheDefaultActionRunsOnceAndBeforeTheOffer [
	"§5.5.5, §19.12.4, §19.12.10: in a process the default action comes first, and the offer arises where it
	would end the process. It does not run again when the offer is declined, when it is abandoned in a
	cleanup block, or when the scope's body returns. An answer comes after it too, a plan's as well."
	| after |
	after := [ :aCase | | log |
		log := self newLog.
		aCase value: log.
		self assert: #(#default) asArray equals: (self entriesOf: log) ].
	after value: [ :log | | task offer |
		task := Task executeSupervised: [ ConformanceOfferEndingTest failIn: log ].
		offer := task awaitOutcomeOrOffer.
		self assert: #(#default) asArray equals: (self entriesOf: log).
		offer decline.
		self assert: #declined equals: (self lapsedOfferOf: task awaitOutcome) disposition ].
	after value: [ :log | | task |
		task := Task executeSupervised: [ [ #body ] ensure: [ ConformanceOfferEndingTest failIn: log ] ].
		self assert: (task awaitOutcomeOrOffer isKindOf: LiveOffer).
		task cancel.
		self assert: #abandoned equals: (self lapsedOfferOf: task awaitOutcome) disposition ].
	after value: [ :log |
		self
			assert: #abandoned
			equals: ([ TaskScope run: [ :scope |
					scope forkSupervised: [
						Processor activeProcess name: 'counted737'.
						ConformanceOfferEndingTest failIn: log ].
					ConformanceOfferEndingTest waitForOfferOf: 'counted737' ] ]
				on: ScopeFailure
				do: [ :e | e return: e failures first lapsedOffer disposition ]) ].
	after value: [ :log | | task |
		task := Task executeSupervised: [ ConformanceOfferEndingTest failIn: log ].
		task awaitOutcomeOrOffer answer: #skip.
		self assert: #skipped equals: task value ].
	after value: [ :log |
		self
			assert: #skipped
			equals: ([ ConformanceOfferEndingTest failIn: log ]
				futureAnswering: (AnswerPlan on: Error choose: #skip with: #())) value ].
	self assert: 5 equals: (RuntimeDiagnostics checkpointTrace count: [ :each | each == #defaultRan ])
]

{ #category : #'tests - the default action' }
ConformanceOfferEndingTest >> testAnErrorCrossesATransactionWithoutItsDefaultAction [
	"§18.1, §19.12.4: an Error that no handler takes inside a transaction or a closed child leaves it, and its
	default action does not run there, with a plan or without. The signal would have its value, and it would
	arrive at a checkpoint, which no abort takes back."
	#(#transaction #child) do: [ :way |
		{ nil. AnswerPlan on: Error choose: #skip with: #() } do: [ :plan | | body result |
			body := [ [ (ConformanceCountedFailure log: nil) signal: 'counted' ]
				withRestart: #skip offering: #() do: [ #skipped ] ].
			result := [ way == #child
					ifTrue: [ Transaction atomic: [ plan isNil
						ifTrue: [ Transaction atomicNested: body ]
						ifFalse: [ Transaction atomicNested: body answering: plan ] ] ]
					ifFalse: [ plan isNil
						ifTrue: [ Transaction atomic: body ]
						ifFalse: [ Transaction atomic: body answering: plan ] ] ]
				on: ConformanceCountedFailure
				do: [ :e | e return: #crossed ].
			self assert: (plan isNil ifTrue: [ #crossed ] ifFalse: [ #skipped ]) equals: result ] ].
	self assert: 0 equals: (RuntimeDiagnostics checkpointTrace count: [ :each | each == #defaultRan ])
]

{ #category : #'tests - closing' }
ConformanceOfferEndingTest >> testTheEndOfTheSupervisingProcessAbandonsTheOffer [
	<conforms: 'F-34.3-740'>
	"§19.12.10: 'Before a supervising process's termination is established, the runtime closes every offer
	channel that process supervises. ... It is independent of the reachability of any handle.' The process
	returns, fails or is cancelled; the test holds the future and is no supervisor."
	#(#returns #fails #cancelled) do: [ :ending |
		| log cell supervisor |
		log := self newLog.
		cell := SharedStorage size: 1 initial: nil.
		supervisor := Task execute: [
			ConformanceOfferEndingTest supervise: log future: cell thenEnd: ending ].
		ending == #cancelled ifTrue: [
			ConformanceOfferEndingTest waitForOfferOf: 'asking740'.
			supervisor cancel ].
		supervisor awaitOutcome.
		self assert: #abandoned equals: (self lapsedOfferOf: (cell at: 1) awaitOutcome) disposition.
		self assert: #(#asked #unwound) asArray equals: (self entriesOf: log) ]
]

{ #category : #'tests - closing' }
ConformanceOfferEndingTest >> testASupervisorCancelledInItsHandlerGetsTheOfferAgain [
	"ADR-041 J.2: the handler that the cancellation leaves is running no longer, so the cleanup block's wait
	for the same future is delivered the offer. Were it not, both processes would wait for ever."
	| log cell supervisor |
	log := self newLog.
	cell := SharedStorage size: 1 initial: nil.
	supervisor := Task execute: [
		ConformanceOfferEndingTest handleUntilCancelledLoggingIn: log future: cell ].
	self waitUntil: [ (log at: 1) = 1 ].
	supervisor cancel.
	self assert: supervisor awaitOutcome isCancelled.
	self assert: #skipped equals: (cell at: 1) value.
	self assert: #(#handling #again #answered) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - transactions' }
ConformanceOfferEndingTest >> testNothingIsAnsweredInsideATransaction [
	<conforms: 'F-34.3-749'>
	"§19.12.9: 'Answering, declining, and waiting for an offer ... are forbidden inside a transaction, where
	they signal TransactionEffectError before effect (§16.6).' That comes before every other check, and the
	offer is still pending afterwards."
	| log future offer refused |
	log := self newLog.
	future := [ ConformanceOfferTest askIn: log ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	refused := [ :action |
		self
			assert: #refused
			equals: (Transaction atomic: [
				[ action value. #allowed ] on: TransactionEffectError do: [ :e | e return: #refused ] ]).
		self assert: future isPending ].
	{ [ offer answer: #skip ]. [ offer answer: #useValue with: 1 ]. [ offer answer: #unlisted ].
		[ offer decline ]. [ future awaitOutcomeOrOffer ]. [ future awaitOutcome ] } do: refused.
	self
		assert: #skipped
		equals: ([ future value ]
			on: RestartOffered
			do: [ :condition |
				{ [ condition answer: #skip ]. [ condition decline ] } do: refused.
				condition answer: #skip ])
]

{ #category : #'tests - transactions' }
ConformanceOfferEndingTest >> testATransactionsCollectionTakesNoChannel [
	<conforms: 'F-34.3-750'>
	"§19.12.13: a request for an offer channel on a closed child transaction is rejected before acceptance,
	here with TransactionEffectError. No callback runs, and an empty collection is refused as well."
	| log before |
	log := self newLog.
	before := self ledgerFootprint.
	{ [ #(1 2) parallelCollectSupervised: [ :each | ConformanceStructuredCase logEntry: each in: log ] ].
		[ #(1 2)
			parallelDo: [ :each | ConformanceStructuredCase logEntry: each in: log ]
			under: CapturePlan supervised ].
		[ #(1 2) parallelReduce: [ :a :b | a + b ] initial: 0 under: CapturePlan supervised ].
		[ #() parallelCollectSupervised: [ :each | each ] ] } do: [ :each |
			self
				assert: #refused
				equals: (Transaction atomic: [
					[ each value. #allowed ] on: TransactionEffectError do: [ :e | e return: #refused ] ]) ].
	self assert: 0 equals: (log at: 1).
	self assert: (self childrenOf: before) equals: (self childrenOf: self ledgerFootprint)
]

{ #category : #fixtures }
ConformanceOfferEndingTest class >> increment: aCell thenAsk: aName [
	"A transaction's body: one more in aCell, then a failure with aName on offer."
	aCell at: 1 put: (aCell at: 1) + 1.
	^ [ Error signal: 'no entry' ] withRestart: aName offering: #() do: [ #skipped ]
]

{ #category : #'tests - transactions' }
ConformanceOfferEndingTest >> testAnAnsweredReExecutionIsANewExecution [
	<conforms: 'F-34.3-751'>
	"§19.12.11, 'Answered re-execution': 'Re-execution is a new execution: a new transaction, a new child, or
	a new request. ... It is not resumption (§18.3). The earlier signal point is gone'. The first child has
	unwound before the second begins, and the first transaction's store is not there for the second."
	| log first second cell seen |
	log := self newLog.
	first := [ ConformanceOfferTest askIn: log ] futureSupervised.
	first awaitOutcomeOrOffer decline.
	second := [ ConformanceOfferTest askIn: log ]
		futureAnswering: ((self lapsedOfferOf: first awaitOutcome) planChoosing: #skip).
	self assert: #skipped equals: second value.
	self assert: first isFailed.
	self assert: #(#asked #unwound #asked #unwound) asArray equals: (self entriesOf: log).
	cell := SharedStorage size: 1 initial: 0.
	seen := OrderedCollection new.
	self
		assert: #skipped
		equals: ([ Transaction atomic: [ ConformanceOfferEndingTest increment: cell thenAsk: #skip ] ]
			on: Error
			do: [ :failure |
				seen add: (cell at: 1).
				failure return: (Transaction
					atomic: [ ConformanceOfferEndingTest increment: cell thenAsk: #skip ]
					answering: (failure lapsedOffer planChoosing: #skip)) ]).
	self assert: { 0 } equals: seen asArray.
	self assert: 1 equals: (cell at: 1)
]
