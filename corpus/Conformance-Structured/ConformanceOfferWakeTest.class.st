"Who wakes a process that waits for an answer, and one that waits for a child which may ask (ADR-041 I.3,
the table of wakes; §19.12.8, §19.12.9). A wake ends one park. It may find the process parked for another
reason, at a checkpoint for example, and is spent there. Each test puts the event into such a park, by a
ScheduleScript, and then ends the park: the process must find what has happened without a second wake.
Were it lost, the test would not end."
Class {
	#name : #ConformanceOfferWakeTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceOfferWakeTest class >> askWhenHeld: aString in: aLog [
	"askIn: of ConformanceOfferTest in a process named 'asking', as soon as the process named aString is
	held at a checkpoint."
	Processor activeProcess name: 'asking'.
	self waitUntil: aString waitsOn: #checkpoint.
	^ ConformanceOfferTest askIn: aLog
]

{ #category : #fixtures }
ConformanceOfferWakeTest class >> waitUntil: aString waitsOn: aKind [
	"Yield until the process named aString is parked on a wait of aKind."
	[ RuntimeDiagnostics processes anySatisfy: [ :row |
		(row at: 2) = aString and: [ (row at: 4) == #waiting and: [ (row at: 5) == aKind ] ] ] ]
			whileFalse: [ Processor yield ]
]

{ #category : #fixtures }
ConformanceOfferWakeTest class >> claimIn: aLog [
	"In a process that takes the name 'owner', claim from a producer that asks once this process is parked
	in the claim, and that builds its result, after the answer, once it is parked there again. Answer what
	the result holds."
	| receiver flag |
	Processor activeProcess name: 'owner'.
	receiver := TransferReceiver new.
	flag := SharedStorage size: 1 initial: 0.
	[ ConformanceOfferWakeTest waitUntil: 'owner' waitsOn: #claim.
	  ConformanceSupervisedProducerTest ask: 'asking' in: aLog thenWaitFor: flag ]
		futureTransferTo: receiver
		under: CapturePlan supervised.
	[ [ (aLog at: 4) == #ran ] whileFalse: [ Processor yield ].
	  ConformanceOfferWakeTest waitUntil: 'owner' waitsOn: #claim.
	  flag at: 1 put: 1 ] future.
	^ ([ receiver claim ] on: RestartOffered do: [ :offer | offer answer: #useItem with: 20 ]) first
]

{ #category : #fixtures }
ConformanceOfferWakeTest class >> ownerWaitingAt: aSymbol in: aLog [
	"In a process that takes the name 'owner', wait for a child that asks once this process is held at the
	checkpoint aSymbol: of a scope's join or of the wait for a future. Answer the child's value."
	Processor activeProcess name: 'owner'.
	aSymbol == #scopeJoinParked ifTrue: [
		^ TaskScope run: [ :scope |
			| result |
			result := scope forkSupervised: [ self askWhenHeld: 'owner' in: aLog ].
			[ scope join ] on: RestartOffered do: [ :offer | offer answer: #skip ].
			result value ] ].
	^ [ [ self askWhenHeld: 'owner' in: aLog ] futureSupervised value ]
		on: RestartOffered
		do: [ :offer | offer answer: #skip ]
]

{ #category : #tests }
ConformanceOfferWakeTest >> testAnOfferPostedWhileTheOwnerIsHeldBeforeItParks [
	"The owner has looked for an offer and found none, and is held at the checkpoint before its park until
	the child has posted one. The posting's wake is spent on the hold. At a join and at the wait for a
	future."
	#(#scopeJoinParked #awaitOutcomeParked) do: [ :point |
		| log script |
		log := self newLog.
		script := ScheduleScript named: point.
		script checkpoint: #offerPosted for: 'asking'.
		script checkpoint: point for: 'owner'.
		script order: #offerPosted before: point.
		self runSchedule: script during: [
			self
				assert: #skipped
				equals: (Task execute: [ ConformanceOfferWakeTest ownerWaitingAt: point in: log ]) value ].
		self assert: #(#asked #unwound) asArray equals: (self entriesOf: log) ]
]

{ #category : #tests }
ConformanceOfferWakeTest >> testAPostingAndAPublicationWakeAClaim [
	"The recipient waits in one claim for two things, one after the other (§19.12.12)."
	| log |
	log := self newLog.
	self assert: 20 equals: (Task execute: [ ConformanceOfferWakeTest claimIn: log ]) value.
	self assert: #(#asked #unwound #ran) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceOfferWakeTest >> testAnAnswerWhileTheChildIsHeldAfterItsPosting [
	"The answer's wake is spent on the child's hold at #offerPosted, and so is that of a decline. The child is
	held first: one that finds its answer as soon as it has posted waits for nothing and comes to no hold."
	{ [ :offer | offer answer: #skip ] -> #skipped. [ :offer | offer decline ] -> #declined } do: [ :each |
		| log script |
		log := self newLog.
		script := ScheduleScript named: #answerDuringTheHold.
		script checkpoint: #offerPosted for: 'asking'.
		script checkpoint: #ended.
		script order: #ended before: #offerPosted.
		self runSchedule: script during: [
			| future offer outcome |
			future := [ ConformanceOfferTest ask: 'asking' in: log ] futureSupervised.
			offer := future awaitOutcomeOrOffer.
			self waitUntil: [ self isProcessNamed: 'asking' waitingOn: #checkpoint ].
			each key value: offer.
			self assert: future isPending.
			Checkpoint reach: #ended.
			outcome := future awaitOutcome.
			self
				assert: each value
				equals: (outcome isFailed
					ifTrue: [ outcome failureDescription lapsedOffer disposition ]
					ifFalse: [ outcome value ]) ] ]
]

{ #category : #tests }
ConformanceOfferWakeTest >> testACancellationEndsTheHoldOfAnOfferingChild [
	"A cancellation that can be delivered ends the hold at each checkpoint. The script never releases it."
	#(#offerPoint #offerPosting #offerPosted) do: [ :point |
		| log script |
		log := self newLog.
		script := ScheduleScript named: point.
		script checkpoint: point for: 'asking'.
		script checkpoint: #afterTheEnd.
		script order: #afterTheEnd before: point.
		self runSchedule: script during: [
			| task |
			task := Task executeSupervised: [ ConformanceOfferTest ask: 'asking' in: log ].
			self waitUntil: [ self isProcessNamed: 'asking' waitingOn: #checkpoint ].
			task cancel.
			self assert: task awaitOutcome isCancelled.
			Checkpoint reach: #afterTheEnd ].
		self assert: #(#asked #unwound) asArray equals: (self entriesOf: log) ]
]

{ #category : #tests }
ConformanceOfferWakeTest >> testAnOfferPostedWhileAHandlerWaitsForSomethingElse [
	"The owner handles the first offer and waits, inside the handler, for an independent future. The second
	offer is posted meanwhile, when nothing waits for one. The join finds it when the handler has returned."
	| log texts go |
	log := self newLog.
	texts := OrderedCollection new.
	go := self newFlag.
	TaskScope run: [ :scope |
		| second |
		scope forkSupervised: [
			[ Error signal: 'first' ] withRestart: #skip offering: #() do: [ #first ] ].
		second := scope forkSupervised: [
			ConformanceStructuredCase waitForFlag: go.
			Processor activeProcess name: 'second'.
			[ Error signal: 'second' ] withRestart: #skip offering: #() do: [ #second ] ].
		[ scope join ]
			on: RestartOffered
			do: [ :offer |
				texts add: offer description summary messageText.
				texts size = 1 ifTrue: [
					go at: 1 put: 1.
					[ ConformanceOfferEndingTest waitForOfferOf: 'second' ] future value ].
				offer answer: #skip ].
		self assert: #second equals: second value ].
	self assert: #('first' 'second') asArray equals: texts asArray
]

{ #category : #tests }
ConformanceOfferWakeTest >> testAnOwnerThatCancelsItsScopeInTheHandler [
	"The request ends both offers, the one being handled and the one that waits, and wakes both children;
	nobody else would. The answer after it does nothing (§19.12.9). The scope is cancelled by its owner,
	whose join returns (§10.5)."
	| logs |
	logs := { self newLog. self newLog }.
	TaskScope run: [ :scope |
		| children |
		children := #(1 2) collect: [ :each |
			| log |
			log := logs at: each.
			scope forkSupervised: [ ConformanceOfferTest ask: 'child', each printString in: log ] ].
		self waitUntil: [
			(self isProcessNamed: 'child1' waitingOn: #offer)
				and: [ self isProcessNamed: 'child2' waitingOn: #offer ] ].
		[ scope join ]
			on: RestartOffered
			do: [ :offer |
				scope cancel.
				offer answer: #skip ].
		self assert: #cancelledByOwner equals: scope recordedOutcome.
		children do: [ :each | self assert: each outcome isCancelled ] ].
	logs do: [ :log | self assert: #(#asked #unwound) asArray equals: (self entriesOf: log) ]
]

{ #category : #fixtures }
ConformanceOfferWakeTest >> outcomeOf: aFuture [
	"The outcome of aFuture, whose offer may be seen before it: no answer is given to it."
	| var found |
	[ (found := aFuture awaitOutcomeOrOffer) isKindOf: Outcome ] whileFalse: [ Processor yield ].
	^ found
]

{ #category : #tests }
ConformanceOfferWakeTest >> testTheSignalGoesOnAfterAnErrorOfTheScript [
	"What the handler of the script's error leaves behind. It may put an exception in its place that is
	resumed: then the first signal goes on, with its own exception and its own offer, which has lapsed. And
	it may signal in its turn and choose a restart itself. The error of the script has been allocated in the
	meantime, so nothing of the waiting signal may be held in the runtime alone."
	#(#offerPoint #offerPosting #offerPosted) do: [ :point |
		| log script other |
		log := self newLog.
		other := self newLog.
		script := ScheduleScript named: point.
		script checkpoint: point.
		self runSchedule: script during: [
			| first var second description |
			first := [ ConformanceOfferTest ask: 'asking' in: log ] futureSupervised.
			self waitUntil: [ self isProcessNamed: 'asking' waitingOn: #offer ].
			second := [ [ ConformanceOfferTest askIn: other ]
				on: InvalidSchedule , Warning
				do: [ :e |
					(e isKindOf: Warning) ifTrue: [ e resume: nil ].
					e resignalAs: (Warning new messageText: 'instead') ] ] futureSupervised.
			description := (self outcomeOf: second) failureDescription.
			self assert: #Error equals: description className.
			self assert: 'no entry' equals: description messageText.
			self assert: #unanswered equals: description lapsedOffer disposition.
			self
				assert: #(#useValue #skip) asArray
				equals: (description lapsedOffer restarts collect: [ :each | each name ]) asArray.
			second := [ [ ConformanceOfferTest askIn: other ]
				on: InvalidSchedule
				do: [ :e |
					e return: ([ ConformanceOfferTest askIn: other ]
						on: Error
						do: [ :inner | inner invokeRestart: #skip ]) ] ] futureSupervised.
			self assert: #skipped equals: (self outcomeOf: second) value.
			first awaitOutcomeOrOffer answer: #skip.
			self assert: #skipped equals: first value ] ]
]

{ #category : #tests }
ConformanceOfferWakeTest >> testAnErrorOfTheScriptAtTheOfferPointIsNotOffered [
	"A script that names a checkpoint once constrains one process, and the next that arrives there fails
	with InvalidSchedule. At the checkpoints of an offer the error ends the offer and is not offered in
	turn: it would arrive there again, without end. The child fails with it, or its handler takes it; the
	offer that came first is still there."
	#(#offerPoint #offerPosting #offerPosted) do: [ :point |
		| log script before |
		log := self newLog.
		before := self ledgerFootprint.
		script := ScheduleScript named: point.
		script checkpoint: point.
		self runSchedule: script during: [
			| first var second outcome other |
			first := [ ConformanceOfferTest ask: 'asking' in: log ] futureSupervised.
			self waitUntil: [ self isProcessNamed: 'asking' waitingOn: #offer ].
			other := self newLog.
			second := [ ConformanceOfferTest askIn: other ] futureSupervised.
			outcome := self outcomeOf: second.
			self assert: #InvalidSchedule equals: outcome failureDescription className.
			self assert: outcome failureDescription lapsedOffer isNil.
			second := [ [ ConformanceOfferTest askIn: other ]
				on: InvalidSchedule
				do: [ :e | e return: #handled ] ] futureSupervised.
			self assert: #handled equals: (self outcomeOf: second) value.
			first awaitOutcomeOrOffer answer: #skip.
			self assert: #skipped equals: first value ].
		self assert: #(#asked #unwound) asArray equals: (self entriesOf: log).
		self assert: before last equals: self ledgerFootprint last ]
]
