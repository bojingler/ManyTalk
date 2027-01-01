"A division by zero offers #resume outside its process (§19.12.2, §19.12.3, §5.5.5; D244; ADR-041 C): the escape
schema of ZeroDivide names #scalar as the kind of the resumption value. An answer plan gives the division a value,
and a supervised child waits at it for an answer. What else a plan and an offer do is ConformanceAnswerPlanTest's and
ConformanceOfferTest's."
Class {
	#name : #ConformanceZeroDivideOfferTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceZeroDivideOfferTest class >> divideAs: aString [
	"In a process that takes the name aString."
	Processor activeProcess name: aString.
	^ 1 / 0 + 1
]

{ #category : #fixtures }
ConformanceZeroDivideOfferTest class >> quotientsUpTo: anInteger [
	"So many divisions by zero, one after another, and what they add up to."
	^ (1 to: anInteger) inject: 0 into: [ :sum :each | sum + (each // 0) ]
]

{ #category : #fixtures }
ConformanceZeroDivideOfferTest >> resuming: aValue [
	^ AnswerPlan on: ZeroDivide choose: #resume with: { aValue }
]

{ #category : #fixtures }
ConformanceZeroDivideOfferTest >> endOf: aBlock under: aPlan [
	"The value of the block as a future, or the class of its failure."
	| outcome |
	outcome := (aBlock futureAnswering: aPlan) awaitOutcome.
	^ outcome isSucceeded ifTrue: [ outcome value ] ifFalse: [ outcome failureDescription className ]
]

{ #category : #'tests - a plan' }
ConformanceZeroDivideOfferTest >> testAPlanGivesTheDivisionAValue [
	"Wherever a plan is taken: the block goes on, and nothing of it has unwound. In a transaction what it wrote is
	committed. The plan of an outer scope answers the body of an inner one."
	| plan cell |
	plan := self resuming: 41.
	cell := SharedStorage size: 1 initial: 0.
	{ [ ([ 1 / 0 + 1 ] futureAnswering: plan) value ].
	[ (Task execute: [ 1 / 0 + 1 ] answering: plan) value ].
	[ TaskScope run: [ :scope | (scope fork: [ 1 / 0 + 1 ] answering: plan) value ] ].
	[ TaskScope run: [ :scope | 1 / 0 + 1 ] answering: plan ].
	[ TaskScope run: [ :outer | TaskScope run: [ :inner | 1 / 0 + 1 ] ] answering: plan ].
	[ (#(1 0 2) parallelCollect: [ :each | 1 / each + 1 ] answering: plan) at: 2 ].
	[ Transaction atomic: [ cell at: 1 put: 3. 1 / 0 + 1 ] answering: plan ].
	[ Transaction atomic: [ Transaction atomicNested: [ 1 / 0 + 1 ] answering: plan ] ].
	[ Transaction atomic: [ Transaction atomic: [ 1 / 0 + 1 ] answering: plan ] ] } do: [ :each |
		self assert: 42 equals: each value ].
	self assert: 3 equals: (cell at: 1)
]

{ #category : #'tests - a plan' }
ConformanceZeroDivideOfferTest >> testEveryNumberIsAValueForEveryDivision [
	"#scalar takes a number of any representation and size, a character, and nil, true and false. The value arrives as a
	handler's resume: gives it."
	{ 5. 2 raisedTo: 100. 3/4. 2.5. 1.25s2. $a. nil. true } do: [ :value |
		{ 7. 2 raisedTo: 100. 1/2. 3.14s2 } do: [ :dividend |
			#(#/ #// #\\ #quo: #rem:) do: [ :selector | | answer |
				answer := self endOf: [ dividend perform: selector with: 0 ] under: (self resuming: value).
				self assert: { value class. value } equals: { answer class. answer } ] ] ].
	self
		assert: 600
		equals: (self
			endOf: [ ConformanceZeroDivideOfferTest quotientsUpTo: 300 ]
			under: (AnswerPlan on: ZeroDivide choose: #resume with: { 2 } times: 300))
]

{ #category : #'tests - a plan' }
ConformanceZeroDivideOfferTest >> testWhatIsNotResumed [
	"An entry applies once. One whose argument is no scalar does not apply, and the next is asked. A handler in the
	block comes first. A schema is not inherited, a reconstruction can't be resumed, and MessageNotUnderstood
	declares no value."
	self assert: #ZeroDivide equals: (self endOf: [ 1 / 0 + (1 / 0) ] under: (self resuming: 1)).
	self assert: #ZeroDivide equals: (self endOf: [ 1 / 0 ] under: (self resuming: 'one')).
	self assert: 1 equals: (self endOf: [ 1 / 0 ] under: (self resuming: 'one') , (self resuming: 1)).
	self assert: 2 equals: (self
		endOf: [ [ 1 / 0 ] on: ZeroDivide do: [ :e | e return: 2 ] ]
		under: (self resuming: 1)).
	self
		assert: #ConformanceInheritingZeroDivide
		equals: (self endOf: [ ConformanceInheritingZeroDivide new signal ] under: (self resuming: 1)).
	self assert: #ZeroDivide equals: (self endOf: [ [ 1 / 0 ] future value ] under: (self resuming: 1)).
	self assert: #MessageNotUnderstood equals: (self
		endOf: [ nil perform: #unknownToNil ]
		under: (AnswerPlan on: MessageNotUnderstood choose: #resume with: { 1 }))
]

{ #category : #'tests - a plan' }
ConformanceZeroDivideOfferTest >> testAnEntryForEveryExceptionAppliesToADivision [
	"The first entry that fits is taken. One that chooses #resume for every exception did not fit a ZeroDivide up to
	0.10.0, and the next one was asked."
	| every use dividing |
	every := AnswerPlan onEveryExceptionChoose: #resume with: { 41 }.
	use := AnswerPlan on: ZeroDivide choose: #useValue with: { 7 }.
	dividing := [ [ 1 / 0 + 1 ] withRestart: #useValue offering: { #value -> #scalar } do: [ :value | value ] ].
	self assert: 42 equals: (self endOf: dividing under: every , use).
	self assert: 7 equals: (self endOf: dividing under: use , every)
]

{ #category : #'tests - an offer' }
ConformanceZeroDivideOfferTest >> testTheOfferListsResumeFirst [
	"It is the innermost restart (§5.5.5). A failure has such an offer also where the program has established no restart.
	What has left a transaction cannot be resumed, and its offer still names it (§18.3)."
	| var offer |
	offer := [ [ 1 / 0 ] withRestart: #use offering: { #given -> #scalar } do: [ :given | given ] ] future
		awaitOutcome failureDescription lapsedOffer.
	self assert: #(#resume #use) asArray equals: (offer restarts collect: [ :each | each name ]) asArray.
	self assert: (offer restarts at: 1) isStandard.
	self assert: #(#(value scalar)) equals: (offer restarts at: 1) parameters.
	offer := [ 1 / 0 ] future awaitOutcome failureDescription lapsedOffer.
	self assert: #(#resume) asArray equals: (offer restarts collect: [ :each | each name ]) asArray.
	self assert: #unanswered equals: offer disposition.
	self assert: { true. false. #TransactionBoundaryError } equals: ([ Transaction atomic: [ 1 / 0 ] ]
		on: ZeroDivide
		do: [ :e | e return: {
			e lapsedOffer includes: #resume.
			e isResumable.
			[ e invokeRestart: #resume with: 1 ] on: Error do: [ :refused | refused return: refused class name asSymbol ] } ])
]

{ #category : #'tests - an offer' }
ConformanceZeroDivideOfferTest >> testASupervisedChildWaitsAtTheDivision [
	"The process that has created it is asked where it waits for the child, and the answer is the value of the division."
	{ [ [ 1 / 0 + 1 ] futureSupervised value ].
	[ (Task executeSupervised: [ 1 / 0 + 1 ]) value ].
	[ TaskScope run: [ :scope | | child | child := scope forkSupervised: [ 1 / 0 + 1 ]. scope join. child value ] ].
	[ (#(1 0) parallelCollectSupervised: [ :each | 1 / each + 1 ]) at: 2 ] } do: [ :each |
		self assert: 42 equals: (each on: RestartOffered do: [ :offered | offered answer: #resume with: 41 ]) ]
]

{ #category : #'tests - an offer' }
ConformanceZeroDivideOfferTest >> testWhereASupervisedChildDoesNotWait [
	"A handler of its own takes the error. The body of a scope that ends without a join asks nobody. And a division in
	a transaction leaves it first, as a reconstruction that can't be resumed. So nobody needs to wait for these."
	| handled left lost |
	handled := [ [ 1 / 0 ] on: ZeroDivide do: [ :e | e return: 0 ] ] futureSupervised.
	self assert: 0 equals: (self settle: handled) value.
	left := [ [ TaskScope run: [ :scope | scope forkSupervised: [ 1 / 0 ] ] ]
		on: ScopeFailure
		do: [ :e | e return: e failures first className ] ] future.
	self assert: #ZeroDivide equals: (self settle: left) value.
	lost := [ Transaction atomic: [ 1 / 0 ] ] futureSupervised.
	self assert: (self settle: lost) isPending not.
	self assert: #ZeroDivide equals: lost awaitOutcome failureDescription className
]

{ #category : #'tests - an offer' }
ConformanceZeroDivideOfferTest >> testAHandlerForEveryExceptionAroundTheWaitSeesTheOffer [
	"RestartOffered is an Exception and no Error. A handler for Exception around the creator's wait gets it in the place of
	the child's failure, and one for Error does not: there the child fails, as before."
	| child |
	child := [ 1 / 0 ] futureSupervised.
	self assert: RestartOffered equals: ([ child value ] on: Exception do: [ :e | e return: e class ]).
	"The child still waits for an answer. At the next wait nobody takes the offer, and the child fails."
	self assert: ZeroDivide equals: ([ child value ] on: Error do: [ :e | e return: e class ]).
	self assert: child isFailed.
	self assert: ZeroDivide equals: ([ [ 1 / 0 ] futureSupervised value ] on: Error do: [ :e | e return: e class ])
]

{ #category : #'tests - an offer' }
ConformanceZeroDivideOfferTest >> testAnAnswerThatIsNoScalarLeavesTheChildWaiting [
	| refused |
	refused := OrderedCollection new.
	self assert: 42 equals: ([ [ 1 / 0 + 1 ] futureSupervised value ]
		on: RestartOffered
		do: [ :offered |
			[ offered answer: #resume with: 'one' ] on: InvalidAnswer do: [ :e | refused add: e class. e return: nil ].
			offered answer: #resume with: 41 ]).
	self assert: { InvalidAnswer } equals: refused asArray
]

{ #category : #'tests - an offer' }
ConformanceZeroDivideOfferTest >> testWhoeverHasCreatedASupervisedChildWaitsForIt [
	"§19.12.8: the child is asked for where its creator waits for it, and nowhere else. Looking whether it is pending
	asks nobody, another process that waits learns of no offer, and a cleanup block of the child has not run. Until
	0.10.0 such a child had failed by itself. With the creator's wait all three come to their end: the first child is
	answered, the second, whose offer nobody handles, fails."
	| first other second flag |
	first := [ ConformanceZeroDivideOfferTest divideAs: 'first division' ] futureSupervised.
	other := [ first awaitOutcome value ] future.
	ConformanceOfferWakeTest waitUntil: 'first division' waitsOn: #offer.
	self assert: { true. true } equals: { first isPending. other isPending }.
	self assert: 42 equals: ([ first value ] on: RestartOffered do: [ :offered | offered answer: #resume with: 41 ]).
	self assert: 42 equals: other value.
	flag := self newFlag.
	second := [ [ ConformanceZeroDivideOfferTest divideAs: 'second division' ] ensure: [ flag at: 1 put: 1 ] ] futureSupervised.
	ConformanceOfferWakeTest waitUntil: 'second division' waitsOn: #offer.
	self assert: { true. 0 } equals: { second isPending. flag at: 1 }.
	self assert: second awaitOutcome isFailed.
	self assert: 1 equals: (flag at: 1).
	self assert: #declined equals: second awaitOutcome failureDescription lapsedOffer disposition
]
