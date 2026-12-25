"The rows of §34.3 on live offers (§19.12.8, §19.12.9; ADR-041 I, J): a supervised child waits at its
signal point (F-34.3-731), what its offer shows and to whom (F-34.3-704, F-34.3-741, F-34.3-742), what an
answer may be (F-34.3-692, F-34.3-693, F-34.3-708, F-34.3-732, F-34.3-733), and what the supervising
process's handler does to it (F-34.3-734, F-34.3-735). How an offer ends otherwise is
ConformanceOfferEndingTest's.

askIn: is the usual body of a child: a failure where #useValue takes a completed value and #skip nothing.
Its log says #asked before the signal and #unwound when the protected block is left."
Class {
	#name : #ConformanceOfferTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceOfferTest class >> askIn: aLog [
	"See the class comment. Class-side, so that a child need not capture the test case."
	^ [ [ [ self logEntry: #asked in: aLog.
				Error signal: 'no entry'.
				#wentOn ]
			ensure: [ self logEntry: #unwound in: aLog ] ]
		withRestart: #useValue offering: { #value -> #completedValue } do: [ :value | value ] ]
			withRestart: #skip offering: #() do: [ #skipped ]
]

{ #category : #fixtures }
ConformanceOfferTest class >> ask: aString in: aLog [
	"askIn: in a process that takes the name aString."
	Processor activeProcess name: aString.
	^ self askIn: aLog
]

{ #category : #fixtures }
ConformanceOfferTest class >> askWithin: aSymbol in: aLog [
	"A signal in a nest of two restarts named #useValue, one offerable and one not, beside an offerable
	#other. The outer block logs #outer, the inner #inner. aSymbol says which is local and where the
	signal is: #localInside and #localAfter have a local inner restart, with the signal in its extent or
	after it; #localOutside has a local outer one; #none has two offerable ones."
	| inner outer |
	inner := [ :body |
		(aSymbol == #localInside or: [ aSymbol == #localAfter ])
			ifTrue: [ body withRestart: #useValue do: [ :value | self logEntry: #inner in: aLog. value ] ]
			ifFalse: [ body
				withRestart: #useValue
				offering: { #value -> #scalar }
				do: [ :value | self logEntry: #inner in: aLog. value ] ] ].
	outer := [ :body |
		aSymbol == #localOutside
			ifTrue: [ body withRestart: #useValue do: [ :value | self logEntry: #outer in: aLog. value ] ]
			ifFalse: [ body
				withRestart: #useValue
				offering: { #value -> #scalar }
				do: [ :value | self logEntry: #outer in: aLog. value ] ] ].
	^ [ outer value: [
			aSymbol == #localAfter
				ifTrue: [ inner value: [ #parsed ]. Error signal: 'after the inner extent' ]
				ifFalse: [ inner value: [ Error signal: 'in the inner extent' ] ] ] ]
		withRestart: #other offering: #() do: [ #other ]
]

{ #category : #fixtures }
ConformanceOfferTest >> namesOf: anOffer [
	^ (anOffer description restarts collect: [ :each | each name ]) asArray
]

{ #category : #fixtures }
ConformanceOfferTest >> dispositionOf: aFuture [
	"How the offer of aFuture's failure lapsed; #noOffer when there is none."
	| outcome lapsed |
	outcome := aFuture awaitOutcome.
	self assert: outcome isFailed.
	lapsed := outcome failureDescription lapsedOffer.
	^ lapsed isNil ifTrue: [ #noOffer ] ifFalse: [ lapsed disposition ]
]

{ #category : #'tests - waiting' }
ConformanceOfferTest >> testAChildWaitsAtItsSignalPointUntilItIsAnswered [
	<conforms: 'F-34.3-731'>
	"§19.12.8: 'it remains suspended at its signal point, and nothing has unwound'; 'it has not settled,
	and its facility's outcome is not established'. The answer then evaluates the restart's block."
	| log future offer |
	log := self newLog.
	future := [ ConformanceOfferTest askIn: log ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	self assert: (offer isKindOf: LiveOffer).
	self assert: #(#useValue #skip) asArray equals: (self namesOf: offer).
	self assert: #(#asked) asArray equals: (self entriesOf: log).
	self assert: future isPending.
	offer answer: #useValue with: 42.
	self assert: 42 equals: future value.
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - waiting' }
ConformanceOfferTest >> testEveryFacilityDeliversAtItsWait [
	"§19.12.8, 'Delivery points', and §19.12.12: 'Every observation wait that the supervising execution
	performs on the producer is a delivery point'. Each is left with the child's answered value."
	| log answered |
	log := self newLog.
	answered := [ :wait |
		wait on: RestartOffered do: [ :offer | offer answer: #useValue with: 7 ] ].
	{ [ :future | future value ]. [ :future | future join ]. [ :future | future result ].
		[ :future | future awaitOutcome value ]. [ :future | future exception. future value ] } do: [ :wait |
			| future |
			future := [ ConformanceOfferTest askIn: log ] futureSupervised.
			self assert: 7 equals: (answered value: [ wait value: future ]) ].
	{ [ :task | task value ]. [ :task | task join ]. [ :task | task awaitOutcome value ] } do: [ :wait |
		| task |
		task := Task executeSupervised: [ ConformanceOfferTest askIn: log ].
		self assert: 7 equals: (answered value: [ wait value: task ]) ].
	{ [ :scope :result | scope join. result value ]. [ :scope :result | result value ].
		[ :scope :result | result outcome value ] } do: [ :wait |
			self
				assert: 7
				equals: (TaskScope run: [ :scope |
					| result |
					result := scope forkSupervised: [ ConformanceOfferTest askIn: log ].
					answered value: [ wait value: scope value: result ] ]) ].
	self
		assert: #(7 7 7) asArray
		equals: (answered value: [ #(1 2 3) parallelCollectSupervised: [ :each | ConformanceOfferTest askIn: log ] ])
]

{ #category : #fixtures }
ConformanceOfferTest >> twoOffersThen: aBlock [
	"Evaluate aBlock with a scope and the results of two children that both wait for an answer: the child
	forked second has posted first, and its body answers #early, the other's #late."
	| script |
	script := ScheduleScript named: #theSecondForkPostsFirst.
	script checkpoint: #offerPosted for: 'early735'.
	script checkpoint: #lateAsks for: 'late735'.
	script order: #offerPosted before: #lateAsks.
	^ self runSchedule: script during: [
		TaskScope run: [ :scope |
			| late early |
			late := scope forkSupervised: [
				Processor activeProcess name: 'late735'.
				Checkpoint reach: #lateAsks.
				[ Error signal: 'late' ] withRestart: #skip offering: #() do: [ #late ] ].
			early := scope forkSupervised: [
				Processor activeProcess name: 'early735'.
				[ Error signal: 'early' ] withRestart: #skip offering: #() do: [ #early ] ].
			self waitUntil: [ self isProcessNamed: 'late735' waitingOn: #offer ].
			aBlock value: scope value: early value: late ] ]
]

{ #category : #'tests - waiting' }
ConformanceOfferTest >> testOffersComeOneAtATimeInTheOrderOfTheirPosting [
	"§19.12.9: 'A delivery point delivers the earliest posted offer of its facility that is pending and is
	not already being handled. Offers are delivered one at a time.'"
	self twoOffersThen: [ :scope :early :late |
		| texts |
		texts := OrderedCollection new.
		[ scope join ]
			on: RestartOffered
			do: [ :offer |
				texts add: offer description summary messageText.
				self assert: late state equals: #pending.
				offer answer: #skip ].
		self assert: #('early' 'late') asArray equals: texts asArray.
		self assert: #early equals: early value.
		self assert: #late equals: late value ]
]

{ #category : #'tests - waiting' }
ConformanceOfferTest >> testAWaitInsideAHandlerDeliversTheNextOffer [
	"§19.12.9: an offer 'is not delivered again while its handler is running'. The wait that the handler
	performs on the same scope is a delivery point and gets the other one."
	self twoOffersThen: [ :scope :early :late |
		| texts |
		texts := OrderedCollection new.
		[ scope join ]
			on: RestartOffered
			do: [ :outer |
				texts add: outer description summary messageText.
				self
					assert: #late
					equals: ([ late value ]
						on: RestartOffered
						do: [ :inner |
							texts add: inner description summary messageText.
							inner answer: #skip ]).
				outer answer: #skip ].
		self assert: #('early' 'late') asArray equals: texts asArray.
		self assert: #early equals: early value ]
]

{ #category : #'tests - waiting' }
ConformanceOfferTest >> testTheResultOfASettledForkDeliversNothing [
	"§19.12.8: the delivery points of a scope are 'the owner's explicit join and result-request waits on that
	scope'. The request for an unsupervised fork's result is one while that fork runs; where the fork has
	settled there is no wait, and the sibling's offer stays pending."
	| go |
	go := self newFlag.
	TaskScope run: [ :scope |
		| asking running settled |
		asking := scope forkSupervised: [
			Processor activeProcess name: 'asking731'.
			[ Error signal: 'no entry' ] withRestart: #skip offering: #() do: [ go at: 1 put: 1. #skipped ] ].
		settled := scope fork: [ #settled ].
		running := scope fork: [ ConformanceStructuredCase waitForFlag: go. #ran ].
		self waitUntil: [
			settled isSettled and: [ self isProcessNamed: 'asking731' waitingOn: #offer ] ].
		self
			assert: #settled
			equals: ([ settled value ] on: RestartOffered do: [ :offer | offer return: #offered ]).
		self assert: #pending equals: asking state.
		"The running fork waits for what the answer's restart does."
		self
			assert: #ran
			equals: ([ running value ] on: RestartOffered do: [ :offer | offer answer: #skip ]).
		self assert: #skipped equals: asking value ]
]

{ #category : #'tests - delivery' }
ConformanceOfferTest >> testAnAnswerThroughTheDataInsideTheHandler [
	"§19.12.9: that an offer 'is not delivered again while its handler is running' is said of the
	condition. awaitOutcomeOrOffer answers 'a pending offer' there too, the same one. Once it is answered
	so, the condition's answer: 'has no effect and the condition resumes'."
	| future |
	future := [ ConformanceOfferTest askIn: (SharedStorage size: 8 initial: 0) ] futureSupervised.
	self
		assert: 1
		equals: ([ future value ]
			on: RestartOffered
			do: [ :condition |
				| offer |
				offer := future awaitOutcomeOrOffer.
				self assert: (offer description isSameOfferAs: condition description).
				offer answer: #useValue with: 1.
				condition answer: #useValue with: 2 ])
]

{ #category : #'tests - delivery' }
ConformanceOfferTest >> testAnOfferNobodyHandlesIsDeclined [
	<conforms: 'F-34.3-734'>
	"§19.12.9: 'A decline, resumption without an answer, or no accepting handler' declines, and the
	observation continues; §19.12.10: 'the facility establishes its failure outcome with the offer recorded
	as declined'."
	| log observe |
	log := self newLog.
	observe := [ :wait |
		| future |
		future := [ ConformanceOfferTest askIn: log ] futureSupervised.
		wait value: future.
		self assert: #declined equals: (self dispositionOf: future) ].
	observe value: [ :future | future awaitOutcome ].
	observe value: [ :future | self should: [ future value ] raise: Error ].
	observe value: [ :future | [ future awaitOutcome ] on: RestartOffered do: [ :offer | offer resume: 3 ] ].
	observe value: [ :future | [ future awaitOutcome ] on: RestartOffered do: [ :offer | offer decline ] ].
	observe value: [ :future | [ future awaitOutcome ] on: RestartOffered do: [ :offer | offer pass ] ].
	self assert: 10 equals: (self entriesOf: log) size
]

{ #category : #'tests - delivery' }
ConformanceOfferTest >> testAHandlerThatLeavesLeavesTheOfferPending [
	<conforms: 'F-34.3-735'>
	"§19.12.9: 'Return, retry, or another transfer out of the observation' leaves the offer pending, and it
	'is delivered again at the supervising execution's next delivery point for that channel'."
	| log future first tries |
	log := self newLog.
	future := [ ConformanceOfferTest askIn: log ] futureSupervised.
	first := [ future value ] on: RestartOffered do: [ :offer | offer return: offer description ].
	self assert: future isPending.
	self assert: #(#asked) asArray equals: (self entriesOf: log).
	tries := OrderedCollection new.
	self
		assert: #skipped
		equals: ([ future value ]
			on: RestartOffered
			do: [ :offer |
				tries add: offer description.
				tries size < 3 ifTrue: [ offer retry ].
				offer answer: #skip ]).
	self assert: 3 equals: tries size.
	tries do: [ :each | self assert: (each isSameOfferAs: first) ].
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - delivery' }
ConformanceOfferTest >> testAnOfferAsDataSignalsNothing [
	<conforms: 'F-34.3-742'>
	"§19.12.9, 'Data delivery': it 'returns either the outcome description of §9.8.2 or the live offer, as
	data. It signals neither the producer's failure nor the offer condition.' Asked again, it answers the
	same pending offer; answering or declining 'returns to the caller'."
	| log signalled |
	log := self newLog.
	signalled := OrderedCollection new.
	[ { [ [ ConformanceOfferTest askIn: log ] futureSupervised ].
		[ Task executeSupervised: [ ConformanceOfferTest askIn: log ] ] } do: [ :start |
			| var producer var offer |
			producer := start value.
			offer := producer awaitOutcomeOrOffer.
			self assert: (offer isKindOf: LiveOffer).
			self assert: (producer awaitOutcomeOrOffer description isSameOfferAs: offer description).
			offer answer: #skip.
			self assert: #skipped equals: producer awaitOutcomeOrOffer value.
			producer := start value.
			producer awaitOutcomeOrOffer decline.
			offer := producer awaitOutcomeOrOffer.
			self assert: (offer isKindOf: Outcome).
			self assert: offer isFailed.
			self assert: #declined equals: offer failureDescription lapsedOffer disposition ] ]
		on: Exception
		do: [ :e | signalled add: e class. e resume: nil ].
	self assert: signalled isEmpty
]

{ #category : #'tests - delivery' }
ConformanceOfferTest >> testOtherObserversGetNoOffer [
	<conforms: 'F-34.3-741'>
	"§19.12.12: 'Other observers are delivered no offer. They wait for the terminal outcome'; §19.12.9:
	'Only the supervising execution may invoke' awaitOutcomeOrOffer, and 'Another caller receives
	OwnershipError before observation'."
	| log offered future observer |
	log := self newLog.
	offered := self newFlag.
	future := [ ConformanceOfferTest askIn: log ] futureSupervised.
	observer := Task execute: [
		Processor activeProcess name: 'observer741'.
		{ [ future awaitOutcomeOrOffer. #allowed ] on: OwnershipError do: [ :e | e return: #refused ].
			[ future value ]
				on: RestartOffered
				do: [ :offer | offered at: 1 put: 1. offer return: #offered ] } asReadOnlyCopy ].
	self waitUntil: [ self isProcessNamed: 'observer741' waitingOn: #future ].
	self assert: future isPending.
	self assert: #skipped equals: ([ future value ] on: RestartOffered do: [ :offer | offer answer: #skip ]).
	self assert: #(#refused #skipped) asArray equals: observer value asArray.
	self assert: 0 equals: (offered at: 1)
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testAnInvalidAnswerLeavesTheOfferPending [
	<conforms: 'F-34.3-732'>
	"§19.12.9: 'Failure before acceptance leaves the offer pending and the offering execution unaffected',
	with InvalidAnswer for 'a restart name the offer does not list, or arguments that do not satisfy the
	declaration' and BoundaryViolation for 'an argument inadmissible for the offering execution'."
	| offer refused future |
	future := [
		[ [ Error signal: 'no entry' ]
			withRestart: #useNumber offering: { #number -> #scalar } do: [ :number | number ] ]
			withRestart: #useCell
			offering: { #cell -> #admissibleReference }
			do: [ :cell | cell at: 1 ] ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	refused := [ :expected :answer |
		self assert: expected equals: (ConformanceStructuredCase faultOf: answer).
		self assert: future isPending.
		self assert: (future awaitOutcomeOrOffer description isSameOfferAs: offer description) ].
	refused value: #InvalidAnswer value: [ offer answer: #useOther with: 1 ].
	refused value: #InvalidAnswer value: [ offer answer: 'useNumber' with: 1 ].
	refused value: #InvalidAnswer value: [ offer answer: #useNumber ].
	refused value: #InvalidAnswer value: [ offer answer: #useNumber withArguments: { 1. 2 } ].
	refused value: #InvalidAnswer value: [ offer answer: #useNumber with: 'one' ].
	refused value: #BoundaryViolation value: [ offer answer: #useCell with: (Array new: 1) ].
	refused value: #BoundaryViolation value: [ offer answer: #useCell with: offer ].
	"The same through the condition, whose handler goes on."
	self
		assert: 5
		equals: ([ future value ]
			on: RestartOffered
			do: [ :condition |
				self assert: #InvalidAnswer equals: (ConformanceStructuredCase faultOf: [ condition answer: #useNumber with: 'one' ]).
				self
					assert: #BoundaryViolation
					equals: (ConformanceStructuredCase faultOf: [ condition answer: #useCell with: (Array new: 1) ]).
				condition answer: #useCell with: (SharedStorage size: 1 initial: 5) ])
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testOnlyTheSupervisingProcessAnswers [
	<conforms: 'F-34.3-733'>
	"§19.12.9: 'A live offer is owner-bound to the supervising execution', 'An alias held by another
	execution conveys the description only', and OwnershipError when 'the caller is not the supervising
	execution'. No boundary passes the handle; a child reads it out of storage that was lent to it."
	| log region buffer footprint future offer |
	log := self newLog.
	region := OwnedRegion create.
	buffer := region allocateDuring: [ Array new: 1 ].
	footprint := region registerSubregionContaining: (Array with: buffer).
	future := [ ConformanceOfferTest askIn: (SharedStorage size: 8 initial: 0) ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	self should: [ [ offer decline ] future ] raise: BoundaryViolation.
	buffer at: 1 put: offer.
	TaskScope run: [ :scope |
		scope
			fork: [
				| alias |
				alias := buffer at: 1.
				{ [ alias answer: #skip ]. [ alias answer: #useValue with: 1 ]. [ alias answer: #unlisted ].
					[ alias decline ] } do: [ :each |
						ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: each) in: log ].
				ConformanceStructuredCase logEntry: (alias description includes: #skip) in: log ]
			under: (BorrowRequest exclusive: footprint).
		scope join ].
	self
		assert: { #OwnershipError. #OwnershipError. #OwnershipError. #OwnershipError. true }
		equals: (self entriesOf: log).
	self assert: future isPending.
	offer answer: #skip.
	self assert: #skipped equals: future value
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testAnAnswerPassesACapabilityAndNothingElse [
	<conforms: 'F-34.3-708'>
	"§19.12.5: an argument reference 'conveys exactly what the reference's own protocol conveys to a
	holder: ... a cancellation capability its cancellation permission (§8.11.4)'. 'Answering conveys
	nothing beyond it': the child cancels the task and can neither observe nor answer anything."
	| target capability future |
	target := Task execute: [ ConformanceStructuredCase spinUntilCancelled ].
	capability := target cancellation.
	future := [
		[ Error signal: 'who is in the way?' ]
			withRestart: #cancel
			offering: { #capability -> #admissibleReference }
			do: [ :granted |
				granted cancel.
				{ granted class name asSymbol. granted respondsTo: #value. granted respondsTo: #awaitOutcome.
					granted respondsTo: #observation. granted respondsTo: #cancellation } asReadOnlyCopy ] ] futureSupervised.
	self
		assert: { #CancellationCapability. false. false. false. false }
		equals: ([ future value ] on: RestartOffered do: [ :offer | offer answer: #cancel with: capability ]) asArray.
	self assert: target awaitOutcome isCancelled
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testALocalInnerRestartHidesAnOfferableOuterOne [
	<conforms: 'F-34.3-691'>
	"§19.12.3, 'Shadowing, filtering, and binding': 'a local restart hides its name from the offer, even
	when an outer restart with that name is offerable'; §19.12.5: 'A name the offer does not list is
	invalid, even when a restart with that name is live in the offering process'."
	| log var future offer |
	log := self newLog.
	future := [ ConformanceOfferTest askWithin: #localInside in: log ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	self assert: #(#other) asArray equals: (self namesOf: offer).
	self deny: (offer includes: #useValue).
	self assert: #InvalidAnswer equals: (ConformanceStructuredCase faultOf: [ offer answer: #useValue with: 1 ]).
	offer decline.
	self assert: #declined equals: (self dispositionOf: future).
	future := [ ConformanceOfferTest askWithin: #localInside in: log ]
		futureAnswering: (AnswerPlan on: Error choose: #useValue with: { 1 }).
	self assert: #unanswered equals: (self dispositionOf: future).
	self assert: #() asArray equals: (self entriesOf: log)
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testAfterTheInnerExtentTheOuterRestartIsOffered [
	<conforms: 'F-34.3-692'>
	"§19.12.3: 'For a signal raised by the validation, the inner extent has ended. #useValue denotes the
	outer restart, the offer lists it, and an accepted answer evaluates the outer block.'"
	| log future offer |
	log := self newLog.
	future := [ ConformanceOfferTest askWithin: #localAfter in: log ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	self assert: #(#useValue #other) asArray equals: (self namesOf: offer).
	offer answer: #useValue with: 1.
	self assert: 1 equals: future value.
	self assert: #(#outer) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testAnOfferableInnerRestartHidesALocalOuterOne [
	<conforms: 'F-34.3-693'>
	"§19.12.3: 'an offerable restart is the one offered under its name, whether an outer restart with that
	name is local or offerable'."
	| log future offer |
	log := self newLog.
	future := [ ConformanceOfferTest askWithin: #localOutside in: log ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	self assert: #(#useValue #other) asArray equals: (self namesOf: offer).
	offer answer: #useValue with: 1.
	self assert: 1 equals: future value.
	self assert: #(#inner) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testOfTwoOfferableRestartsTheInnerIsBound [
	<conforms: 'F-34.3-694'>
	"§19.12.3: 'An answer reaches that same establishment and no other.'"
	| log var future offer |
	log := self newLog.
	future := [ ConformanceOfferTest askWithin: #none in: log ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	self assert: #(#useValue #other) asArray equals: (self namesOf: offer).
	offer answer: #useValue with: 1.
	self assert: 1 equals: future value.
	future := [ ConformanceOfferTest askWithin: #none in: log ]
		futureAnswering: (AnswerPlan on: Error choose: #useValue with: { 2 }).
	self assert: 2 equals: future value.
	self assert: #(#inner #inner) asArray equals: (self entriesOf: log)
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testAPendingOfferShowsTheSummaryOnly [
	<conforms: 'F-34.3-704'>
	"§19.12.9: 'While an offer is pending, no failure has been delivered. The supervising execution sees the
	failure summary of the description, not a failure validated for it as recipient.' The cell goes to the
	recipient of the failure and not into the summary (§19.12.3)."
	| cell future offer summary failure |
	cell := SharedStorage size: 1 initial: 7.
	future := [
		[ (ConformanceOfferFailure number: 3 resource: cell) signal: 'in use' ]
			withRestart: #skip offering: #() do: [ #skipped ] ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	summary := offer description summary.
	self assert: (summary isKindOf: FailureDescription).
	self assert: ConformanceOfferFailure == summary exceptionClass.
	self assert: 'in use' equals: summary messageText.
	self assert: 3 equals: (summary fieldAt: #number ifAbsent: [ nil ]).
	self assert: (summary fieldAt: #resource ifAbsent: [ nil ]) isNil.
	self assert: #(#resource) asArray equals: summary withheld asArray.
	self deny: (offer respondsTo: #exception).
	self
		assert: true
		equals: ([ future value ]
			on: RestartOffered
			do: [ :condition | condition return: (condition description summary isKindOf: FailureDescription) ]).
	"The failure that is delivered afterwards has the cell."
	offer decline.
	failure := [ future value ] on: ConformanceOfferFailure do: [ :e | e return: e ].
	self assert: cell == failure resource.
	self assert: failure lapsedOffer summary withheld asArray equals: #(#resource) asArray
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testTheDescriptionOfAPendingOfferIsNotAnswered [
	"§19.12.11: a description is never the answer endpoint, that of a pending offer neither. The offer has
	not lapsed, so the error does not say so but names who takes the answer. The offer stays pending."
	| log future offer |
	log := self newLog.
	future := [ ConformanceOfferTest askIn: log ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	{ [ offer description answer: #skip ].
		[ offer description answer: #useValue with: 1 ].
		[ offer description answer: #useValue withArguments: { 1 } ].
		[ offer description decline ] } do: [ :each | | text |
			text := [ each value. 'no error' ] on: OfferStateError do: [ :e | e return: e messageText ].
			self assert: (text includesSubstring: 'LiveOffer').
			self deny: (text includesSubstring: 'lapse').
			self deny: (text includesSubstring: 'ended').
			self assert: future isPending ].
	offer answer: #skip.
	self assert: #skipped equals: future value
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testTheSupervisingProcessChoosesFromTheDescription [
	"§19.12.3, §19.12.9: of 40 restarts the description lists the 32 innermost, and an answer names one of
	these. Another name is InvalidAnswer, though a plan would find it, and the offer stays pending."
	| future offer |
	future := [ ConformanceAnswerPlanTest beneath: 40 evaluate: [ Error signal: 'no entry' ] ] futureSupervised.
	offer := future awaitOutcomeOrOffer.
	self assert: 32 equals: offer description restarts size.
	self assert: offer description isTruncated.
	self assert: #InvalidAnswer equals: (ConformanceStructuredCase faultOf: [ offer answer: #r8 ]).
	self assert: future isPending.
	offer answer: #r9.
	self assert: #r9 equals: future value
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testAConditionKeptBeyondItsHandlerTakesNoAnswer [
	"§19.12.9: 'Answering or declining through the offer condition also resumes the condition', and a signal
	that has ended cannot be resumed (§5.5.6): CannotReturn before any effect. The offer is delivered again,
	and the live offer takes the later answer."
	{ [ :kept | kept answer: #useValue with: 1 ]. [ :kept | kept answer: #skip ]. [ :kept | kept decline ] }
		do: [ :attempt |
			| log start var future var kept |
			log := self newLog.
			start := [
				future := [ ConformanceOfferTest askIn: log ] futureSupervised.
				[ future value ] on: RestartOffered do: [ :offer | kept := offer. offer return: nil ].
				self should: [ attempt value: kept ] raise: CannotReturn ].
			start value.
			self
				assert: 2
				equals: ([ future value ]
					on: RestartOffered
					do: [ :offer |
						self assert: (offer description isSameOfferAs: kept description).
						offer answer: #useValue with: 2 ]).
			start value.
			kept offer answer: #useValue with: 3.
			self assert: 3 equals: future value ]
]

{ #category : #'tests - answers' }
ConformanceOfferTest >> testAPlanComesBeforeTheChannel [
	"§19.12.4, the order of the steps: an applicable plan entry is applied and nothing is posted; without one
	the process posts its offer. The entry applies once, so the plan answers the first of two failures and
	the creator the second. An entry for another class applies to none."
	| log future seen |
	log := self newLog.
	seen := OrderedCollection new.
	future := [ { ConformanceOfferTest askIn: log. ConformanceOfferTest askIn: log } asReadOnlyCopy ]
		futureUnder: CapturePlan supervised , (AnswerPlan on: Error choose: #skip with: #() times: 1).
	self
		assert: #(#skipped 7) asArray
		equals: ([ future value ]
			on: RestartOffered
			do: [ :offer |
				seen add: (self entriesOf: log).
				offer answer: #useValue with: 7 ]) asArray.
	self assert: { #(#asked #unwound #asked) asArray } equals: seen asArray.
	self assert: 8 equals: ([ ([ ConformanceOfferTest askIn: log ]
			futureUnder: CapturePlan supervised , (AnswerPlan on: ZeroDivide choose: #skip with: #())) value ]
				on: RestartOffered
				do: [ :offer | offer answer: #useValue with: 8 ])
]
