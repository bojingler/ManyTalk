"The rows of §34.3 on what an answer plan is made of (F-34.3-712, F-34.3-721; §19.12.6), and where one may
go. The failures are ConformancePlanFailure, ConformancePlanSubfailure below it and
ConformancePlanLeafFailure below that; only the first and the last have an escape schema."
Class {
	#name : #ConformanceAnswerPlanTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #fixtures }
ConformanceAnswerPlanTest >> isRefused: aBlock [
	"Whether aBlock signals InvalidArgument."
	^ [ aBlock value. false ] on: InvalidArgument do: [ :e | e return: true ]
]

{ #category : #fixtures }
ConformanceAnswerPlanTest >> plansOf: aSelector [
	"How the three constructors that take a class make a plan of aSelector."
	^ { [ AnswerPlan on: aSelector choose: #skip with: #() ].
		[ AnswerPlan onExactly: aSelector choose: #skip with: #() ].
		[ AnswerPlan onTagOf: aSelector choose: #skip with: #() ] }
]

{ #category : #'tests - construction' }
ConformanceAnswerPlanTest >> testABoundIsAnIntegerOfAtLeastOne [
	<conforms: 'F-34.3-712'>
	"§19.12.6: 'an integer of at least 1. Zero, a negative integer, and a number that is not an integer
	are rejected when the plan is constructed. 2.0 and a fraction with denominator 1 are not integers,
	although each is = to one.'"
	| two |
	two := Fraction numerator: 2 denominator: 1.
	self assert: Fraction equals: two class.
	self assert: 2 equals: two.
	{ 0. -1. SmallInteger minVal - 1. 2.0. two. 1 / 2. nil. $2. '2' } do: [ :bound |
		{ [ AnswerPlan on: ZeroDivide choose: #skip with: #() times: bound ].
			[ AnswerPlan onExactly: ZeroDivide choose: #skip with: #() times: bound ].
			[ AnswerPlan onTagOf: ZeroDivide choose: #skip with: #() times: bound ].
			[ AnswerPlan onEveryExceptionChoose: #skip with: #() times: bound ] } do: [ :each |
				self assert: (self isRefused: each) ] ].
	{ 1. 2. SmallInteger maxVal + 1 } do: [ :bound |
		self assert: bound equals: (AnswerPlan on: ZeroDivide choose: #skip with: #() times: bound) entries first bound ].
	self assert: 1 equals: (AnswerPlan on: ZeroDivide choose: #skip with: #()) entries first bound
]

{ #category : #'tests - construction' }
ConformanceAnswerPlanTest >> testASelectorIsOfOneOfFiveKinds [
	<conforms: 'F-34.3-721'>
	"§19.12.6: 'A selector that is none of these five kinds is rejected when the plan is constructed.'
	An object that answers handles: is none, nor is a set with such a member."
	{ nil. 3. #ZeroDivide. Object. ZeroDivide class. ZeroDivide new. { ZeroDivide }. [ :e | true ].
		ZeroDivide , Object. ZeroDivide , (KeyNotFound , nil). ExceptionSet new } do: [ :selector |
			(self plansOf: selector) do: [ :each | self assert: (self isRefused: each) ] ].
	"One class at a time where the entry records one."
	(self plansOf: ZeroDivide , KeyNotFound) allButFirst do: [ :each | self assert: (self isRefused: each) ].
	(self plansOf: ZeroDivide) do: [ :each | self assert: 1 equals: each value entries size ].
	self assert: 1 equals: (AnswerPlan onEveryExceptionChoose: #skip with: #()) entries size.
	"What else an entry is made of."
	self assert: (self isRefused: [ AnswerPlan on: ZeroDivide choose: 'skip' with: #() ]).
	self assert: (self isRefused: [ AnswerPlan on: ZeroDivide choose: #skip with: nil ]).
	self assert: (self isRefused: [ (AnswerPlan on: ZeroDivide choose: #skip with: #()) , ZeroDivide ])
]

{ #category : #'tests - construction' }
ConformanceAnswerPlanTest >> testAPlanPresentsItsEntries [
	"§19.12.6: 'A plan presents the selector of each entry for inspection: a class, a set of classes, an
	exact class, a tag, or every exception.' Composition keeps the order."
	| plan argument entries |
	argument := Array new: 1.
	plan := (AnswerPlan on: ZeroDivide choose: #a with: { argument. 2 } times: 3)
		, (AnswerPlan on: ZeroDivide , (KeyNotFound , InvalidArgument) choose: #b with: #())
		, (AnswerPlan onExactly: ZeroDivide choose: #c with: #())
		, ((AnswerPlan onTagOf: ZeroDivide choose: #d with: #() times: 2)
			, (AnswerPlan onEveryExceptionChoose: #e with: #())).
	entries := plan entries.
	self assert: #(#a #b #c #d #e) asArray equals: (entries collect: [ :each | each restartName ]).
	self assert: #(3 1 1 2 1) asArray equals: (entries collect: [ :each | each bound ]).
	self
		assert: #(#kindOf #kindOf #exactly #tag #every) asArray
		equals: (entries collect: [ :each | each selectorKind ]).
	self assert: (entries at: 1) selector == ZeroDivide.
	self assert: { ZeroDivide. KeyNotFound. InvalidArgument } equals: (entries at: 2) selector.
	self assert: (entries at: 3) selector == ZeroDivide.
	self assert: (entries at: 4) selector == (ExceptionEscapeSchema for: ZeroDivide).
	self assert: (entries at: 5) selector isNil.
	self assert: 2 equals: (entries at: 1) arguments size.
	self assert: ((entries at: 1) arguments at: 1) == argument
]

{ #category : #'tests - construction' }
ConformanceAnswerPlanTest >> testAPlanJoinsARequest [
	"ADR-041 G: with a request of another kind the two are one CapturePlan, in either order."
	| plan request |
	plan := AnswerPlan on: ZeroDivide choose: #skip with: #().
	request := AllocationRequest private.
	{ plan , request. request , plan. request asCapturePlan , plan } do: [ :both |
		self assert: CapturePlan equals: both class.
		self assert: both answering == plan.
		self assert: { request } equals: both allocating asArray ].
	self assert: AnswerPlan equals: (plan , plan) class
]

{ #category : #'tests - construction' }
ConformanceAnswerPlanTest >> testAPlanDoesNotFollowWhatItWasMadeOf [
	"§19.12.6: 'The entry records its classes and keeps no reference to the set object.' Its arguments are
	in an Array of its own, and nothing writes into the plan's."
	| set arguments plan entry |
	set := ZeroDivide , KeyNotFound.
	arguments := { 1. 2 }.
	plan := AnswerPlan on: set choose: #skip with: arguments.
	set setSelectors: { Object }.
	arguments at: 1 put: #changed.
	entry := plan entries first.
	self assert: { ZeroDivide. KeyNotFound } equals: entry selector.
	self assert: { 1. 2 } equals: entry arguments.
	self should: [ entry arguments at: 1 put: 3 ] raise: ImmutableError.
	self should: [ entry selector at: 1 put: Error ] raise: ImmutableError.
	self should: [ plan entries: #() ] raise: MessageNotUnderstood.
	self should: [ AnswerPlan new ] raise: Error
]

{ #category : #'tests - construction' }
ConformanceAnswerPlanTest >> testAnImitationIsNoPlan [
	"§28.2: an object that a program makes with the class is none of the runtime's. It neither goes
	where a plan goes nor becomes part of one."
	| plan imitation |
	plan := AnswerPlan on: ZeroDivide choose: #skip with: #().
	imitation := AnswerPlan basicNew.
	self assert: #inadmissible equals: (imitation boundaryAssessmentFor: #child mode: #repeatedSharing).
	self assert: (self isRefused: [ plan , imitation ]).
	self assert: (self isRefused: [ imitation , plan ])
]

{ #category : #'tests - passage' }
ConformanceAnswerPlanTest >> testAPlanGoesWhereItsArgumentsMay [
	"§19.12.14: 'Passage validates its arguments for the recipient'; its classes, a tag among them, pass
	everywhere (§4.9). A plan with an argument that may not go is made all the same."
	| shared owned cell |
	cell := SharedStorage size: 1 initial: nil.
	shared := (AnswerPlan on: ZeroDivide , KeyNotFound choose: #skip with: { 'text' , 's'. cell })
		, (AnswerPlan onTagOf: ZeroDivide choose: #skip with: { 1 -> 2 })
		, (AnswerPlan onExactly: ConformancePlanSubfailure choose: #skip with: #()).
	owned := shared , (AnswerPlan on: ZeroDivide choose: #skip with: { Array new: 1 }).
	#(#child #shared) do: [ :recipient |
		self assert: #admissible equals: (shared boundaryAssessmentFor: recipient mode: #repeatedSharing).
		self assert: #inadmissible equals: (owned boundaryAssessmentFor: recipient mode: #repeatedSharing) ].
	self assert: 3 equals: [ shared entries size ] future value.
	cell at: 1 put: shared.
	self assert: (cell at: 1) == shared.
	self should: [ cell at: 1 put: owned ] raise: BoundaryViolation.
	self should: [ [ owned entries size ] future ] raise: BoundaryViolation
]
